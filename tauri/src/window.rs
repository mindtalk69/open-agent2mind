//! The remote dashboard's complete IPC surface. ACL grants persist, so the
//! recorded origin is checked independently on every call and cleared on leave.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};
use tauri::{Manager, WebviewWindow, ipc::CapabilityBuilder};
use url::{Origin, Url};

#[derive(Default)]
pub(super) struct DashboardAccess {
    origin: Arc<Mutex<Option<Origin>>>,
    added_capabilities: Mutex<HashSet<String>>,
}

impl DashboardAccess {
    pub(super) fn record(&self, origin: Origin) {
        *self
            .origin
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(origin);
    }

    pub(super) fn clear(&self) {
        *self
            .origin
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
    }
}

fn dashboard_origin(url: &Url) -> Option<Origin> {
    // URL origins omit userinfo. Reject it explicitly rather than accidentally
    // authorizing a credential-bearing URL with the same scheme/host/port.
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    match url.origin() {
        origin @ Origin::Tuple(..) => Some(origin),
        Origin::Opaque(_) => None,
    }
}

fn caller_check(label: &str, url: &Url, recorded: Option<&Origin>) -> Result<(), String> {
    if label == super::MAIN_WINDOW
        && recorded.is_some()
        && dashboard_origin(url).as_ref() == recorded
    {
        Ok(())
    } else {
        Err("forbidden".to_owned())
    }
}

fn check_caller(window: &WebviewWindow) -> Result<(), String> {
    let url = window.url().map_err(|_| "forbidden".to_owned())?;
    let access = window.state::<DashboardAccess>();
    let origin = access.origin.lock().map_err(|_| "forbidden".to_owned())?;
    caller_check(window.label(), &url, origin.as_ref())
}

fn dashboard_capability(origin: &Origin) -> CapabilityBuilder {
    let origin = origin.ascii_serialization();
    let hash = format!("{:x}", Sha256::digest(origin.as_bytes()));
    CapabilityBuilder::new(format!("remote-dashboard-{hash}"))
        .local(false)
        .remote(format!("{origin}/*"))
        .window(super::MAIN_WINDOW)
        .permission("allow-oa2m-window")
}

/// Grant only the seven commands, using the actual navigation URL (including
/// the ephemeral loopback port in tunnel mode). Record it only after navigation
/// succeeds; a grant by itself never makes a caller trusted.
pub(super) fn grant_dashboard(app: &tauri::AppHandle, url: &Url) -> Result<Origin, String> {
    let origin = dashboard_origin(url).ok_or_else(|| "Could not authorize dashboard".to_owned())?;
    let access = app.state::<DashboardAccess>();
    let mut added = access
        .added_capabilities
        .lock()
        .map_err(|_| "Could not authorize dashboard".to_owned())?;
    let key = origin.ascii_serialization();
    if !added.contains(&key) {
        app.add_capability(dashboard_capability(&origin))
            .map_err(|_| "Could not authorize dashboard".to_owned())?;
        added.insert(key);
    }
    Ok(origin)
}

#[tauri::command]
pub(super) fn oa2m_window_minimize(window: WebviewWindow) -> Result<(), String> {
    check_caller(&window)?;
    window
        .minimize()
        .map_err(|_| "Could not minimize the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_window_toggle_maximize(window: WebviewWindow) -> Result<(), String> {
    check_caller(&window)?;
    let maximized = window
        .is_maximized()
        .map_err(|_| "Could not query the main window".to_owned())?;
    if maximized {
        window.unmaximize()
    } else {
        window.maximize()
    }
    .map_err(|_| "Could not resize the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_window_close(window: WebviewWindow) -> Result<(), String> {
    check_caller(&window)?;
    window
        .close()
        .map_err(|_| "Could not close the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_window_start_drag(window: WebviewWindow) -> Result<(), String> {
    check_caller(&window)?;
    window
        .start_dragging()
        .map_err(|_| "Could not drag the main window".to_owned())
}

#[derive(Serialize)]
pub(super) struct WindowState {
    maximized: bool,
    fullscreen: bool,
    focused: bool,
}

#[tauri::command]
pub(super) fn oa2m_window_state(window: WebviewWindow) -> Result<WindowState, String> {
    check_caller(&window)?;
    let state = || -> tauri::Result<WindowState> {
        Ok(WindowState {
            maximized: window.is_maximized()?,
            fullscreen: window.is_fullscreen()?,
            focused: window.is_focused()?,
        })
    };
    state().map_err(|_| "Could not query the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_change_server(window: WebviewWindow) -> Result<(), String> {
    check_caller(&window)?;
    super::show_connect_page(window.app_handle())
}

#[tauri::command]
pub(super) fn oa2m_forget_saved(window: WebviewWindow) -> Result<(), String> {
    check_caller(&window)?;
    let app = window.app_handle();
    super::disconnect(app);
    let forgotten =
        super::forget_saved_inner().map_err(|_| "Could not forget saved token".to_owned());
    // Like the native menu, return to connect even if credential removal fails.
    let navigated = super::show_connect_page(app);
    forgotten.and(navigated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::{
        ipc::RuntimeCapability,
        utils::acl::capability::{CapabilityFile, PermissionEntry},
    };

    fn url(value: &str) -> Url {
        Url::parse(value).unwrap()
    }

    #[test]
    fn same_origin_allows_paths_queries_fragments_and_default_port() {
        let origin = dashboard_origin(&url("https://server.example/")).unwrap();
        for value in [
            "https://server.example/",
            "https://server.example:443/dashboard?x=1#section",
        ] {
            assert_eq!(caller_check("main", &url(value), Some(&origin)), Ok(()));
        }
    }

    #[test]
    fn rejects_other_origins_and_userinfo() {
        let origin = dashboard_origin(&url("https://server.example:3443/")).unwrap();
        for value in [
            "https://server.example:3444/",
            "http://server.example:3443/",
            "https://other.example:3443/",
            "https://user@server.example:3443/",
            "https://user:password@server.example:3443/",
            "https://:password@server.example:3443/",
            "tauri://localhost/",
            "about:blank",
            "blob:https://server.example:3443/id",
        ] {
            assert_eq!(
                caller_check("main", &url(value), Some(&origin)),
                Err("forbidden".to_owned())
            );
        }
    }

    #[test]
    fn requires_main_label_and_recorded_origin() {
        let current = url("https://server.example/");
        let origin = dashboard_origin(&current).unwrap();
        assert_eq!(
            caller_check("main", &current, None),
            Err("forbidden".into())
        );
        assert_eq!(
            caller_check("other", &current, Some(&origin)),
            Err("forbidden".into())
        );
    }

    #[test]
    fn tunnel_ports_are_distinct_origins() {
        let current = url("http://127.0.0.1:1234/");
        let origin = dashboard_origin(&current).unwrap();
        assert_eq!(caller_check("main", &current, Some(&origin)), Ok(()));
        for value in ["http://127.0.0.1:1235/", "http://localhost:1234/"] {
            assert_eq!(
                caller_check("main", &url(value), Some(&origin)),
                Err("forbidden".into())
            );
        }
    }

    #[test]
    fn remote_capabilities_grant_only_window_actions_for_one_origin() {
        for value in ["http://127.0.0.1:1234", "https://server.example"] {
            let origin = dashboard_origin(&url(value)).unwrap();
            let CapabilityFile::Capability(capability) = dashboard_capability(&origin).build()
            else {
                panic!("expected a single capability");
            };
            assert_eq!(capability.remote.unwrap().urls, [format!("{value}/*")]);
            assert_eq!(capability.windows, ["main"]);
            assert!(capability.webviews.is_empty());
            assert!(!capability.local);
            assert!(capability.platforms.is_none());
            assert_eq!(
                capability.permissions,
                [PermissionEntry::PermissionRef(
                    "allow-oa2m-window".to_owned().try_into().unwrap()
                )]
            );
            assert!(capability.identifier.starts_with("remote-dashboard-"));
        }
    }

    #[test]
    fn capability_identifier_binds_origin_not_navigation_path_or_token() {
        let identifier = |value| {
            let origin = dashboard_origin(&url(value)).unwrap();
            let CapabilityFile::Capability(capability) = dashboard_capability(&origin).build()
            else {
                panic!("expected a single capability");
            };
            capability.identifier
        };
        assert_eq!(
            identifier("https://server.example/"),
            identifier("https://server.example:443/path?token=secret")
        );
        assert_ne!(
            identifier("http://127.0.0.1:1234/"),
            identifier("http://127.0.0.1:1235/")
        );
    }

    #[test]
    fn clearing_origin_revokes_a_previously_allowed_caller() {
        let access = DashboardAccess::default();
        let current = url("http://127.0.0.1:1234/");
        access.record(dashboard_origin(&current).unwrap());
        assert_eq!(
            caller_check("main", &current, access.origin.lock().unwrap().as_ref()),
            Ok(())
        );
        access.clear();
        assert_eq!(
            caller_check("main", &current, access.origin.lock().unwrap().as_ref()),
            Err("forbidden".into())
        );
    }
}
