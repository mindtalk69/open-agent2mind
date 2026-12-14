//! The remote dashboard's complete IPC surface. ACL grants persist, so the
//! recorded origin is checked independently on every call and cleared on leave.
//!
//! Tauri 2.13.0 `ipc::CommandItem<'a, R>::acl` is
//! `&'a Option<Vec<tauri::utils::acl::resolved::ResolvedCommand>>`.
//! In tauri-utils 2.11.1 each entry's `context` is `ExecutionContext`, whose
//! `Remote { url }` holds `tauri::utils::url::UrlPattern` (compared by pattern).
//! The native-only CommandArg below reads that ACL, never a JS-supplied value.
//!
//! Linux residual risk: Tauri 2.13.0 / wry 0.58.2 expose no per-command switch
//! to disable/restrict the WebKitGTK postMessage fallback. Tauri installs the
//! native IPC handler unconditionally (manager/webview.rs); wry's
//! webkitgtk::attach_ipc_handler assigns webview.uri() to messages from any
//! frame. The command sees no trustworthy frame/transport discriminator.
//! Replacing JS invoke code does not disable that native receiver. A native
//! WebKitGTK handler replacement/unregistration needs integration outside these
//! APIs and this no-new-dependencies task. Thus a hostile embedded frame with
//! the invoke key may exercise these eight actions while a dashboard is active:
//! window controls/state, change server, forget saved access and chrome-ready.
//! This does not grant token reads or other connect-page/core/plugin commands.
//! The fallback risk remains for the orchestrator to assess; no page secret
//! repairs the lost native provenance.
//!
//! S3: debug-assertion builds expose allowed remote URL patterns in Tauri's own
//! ACL rejections, including earlier server origins and tunnel loopback ports.
//! Release builds use a generic rejection. Development builds must not visit
//! untrusted dashboards with a sensitive saved connection. Sanitized errors in
//! these command bodies cannot cover framework rejections before dispatch.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};
use tauri::utils::acl::{ExecutionContext, resolved::ResolvedCommand};
use tauri::{
    Manager, WebviewWindow,
    ipc::{CapabilityBuilder, CommandArg, CommandItem, InvokeError},
};
use url::{Origin, Url};

fn origin_pattern(origin: &Origin) -> String {
    format!("{}/*", origin.ascii_serialization())
}

fn acl_matches_origin(acl: Option<&[ResolvedCommand]>, recorded: Option<&Origin>) -> bool {
    let (Some(entries), Some(origin)) = (acl, recorded) else {
        return false;
    };
    let Ok(expected) = origin_pattern(origin).parse::<tauri::utils::url::UrlPattern>() else {
        return false;
    };
    !entries.is_empty()
        && entries.iter().all(
            |entry| matches!(&entry.context, ExecutionContext::Remote { url } if url == &expected),
        )
}

pub(super) struct CallerAcl(Option<Vec<ResolvedCommand>>);

impl<'de, R: tauri::Runtime> CommandArg<'de, R> for CallerAcl {
    fn from_command(command: CommandItem<'de, R>) -> Result<Self, InvokeError> {
        Ok(Self(command.acl.clone()))
    }
}

fn decorations_after(platform: &str, chrome_ready: bool) -> bool {
    !matches!(platform, "windows" | "linux") || !chrome_ready
}

pub(super) fn set_chrome_ready(window: &WebviewWindow, chrome_ready: bool) -> Result<(), String> {
    let platform = std::env::consts::OS;
    if matches!(platform, "windows" | "linux") {
        window
            .set_decorations(decorations_after(platform, chrome_ready))
            .map_err(|_| "Could not update the main window decorations".to_owned())?;
    }
    Ok(())
}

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

fn check_caller(window: &WebviewWindow, acl: &CallerAcl) -> Result<(), String> {
    let url = window.url().map_err(|_| "forbidden".to_owned())?;
    let access = window.state::<DashboardAccess>();
    let origin = access.origin.lock().map_err(|_| "forbidden".to_owned())?;
    caller_check(window.label(), &url, origin.as_ref())?;
    if acl_matches_origin(acl.0.as_deref(), origin.as_ref()) {
        Ok(())
    } else {
        Err("forbidden".to_owned())
    }
}

fn dashboard_capability(origin: &Origin) -> CapabilityBuilder {
    let hash = format!(
        "{:x}",
        Sha256::digest(origin.ascii_serialization().as_bytes())
    );
    CapabilityBuilder::new(format!("remote-dashboard-{hash}"))
        .local(false)
        .remote(origin_pattern(origin))
        .window(super::MAIN_WINDOW)
        .permission("allow-oa2m-window")
}

/// Grant only the eight commands, using the actual navigation URL (including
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
pub(super) fn oa2m_window_minimize(window: WebviewWindow, acl: CallerAcl) -> Result<(), String> {
    check_caller(&window, &acl)?;
    window
        .minimize()
        .map_err(|_| "Could not minimize the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_window_toggle_maximize(
    window: WebviewWindow,
    acl: CallerAcl,
) -> Result<(), String> {
    check_caller(&window, &acl)?;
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
pub(super) fn oa2m_window_close(window: WebviewWindow, acl: CallerAcl) -> Result<(), String> {
    check_caller(&window, &acl)?;
    window
        .close()
        .map_err(|_| "Could not close the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_window_start_drag(window: WebviewWindow, acl: CallerAcl) -> Result<(), String> {
    check_caller(&window, &acl)?;
    window
        .start_dragging()
        .map_err(|_| "Could not drag the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_chrome_ready(window: WebviewWindow, acl: CallerAcl) -> Result<(), String> {
    check_caller(&window, &acl)?;
    set_chrome_ready(&window, true)
}

#[derive(Serialize)]
pub(super) struct WindowState {
    maximized: bool,
    fullscreen: bool,
    focused: bool,
}

#[tauri::command]
pub(super) fn oa2m_window_state(
    window: WebviewWindow,
    acl: CallerAcl,
) -> Result<WindowState, String> {
    check_caller(&window, &acl)?;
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
pub(super) fn oa2m_change_server(window: WebviewWindow, acl: CallerAcl) -> Result<(), String> {
    check_caller(&window, &acl)?;
    super::show_connect_page(window.app_handle())
}

#[tauri::command]
pub(super) fn oa2m_forget_saved(window: WebviewWindow, acl: CallerAcl) -> Result<(), String> {
    check_caller(&window, &acl)?;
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

    fn remote(pattern: &str) -> ResolvedCommand {
        ResolvedCommand {
            context: ExecutionContext::Remote {
                url: pattern.parse().unwrap(),
            },
            ..Default::default()
        }
    }

    macro_rules! provenance_tests {
        ($($command:ident),+ $(,)?) => {$(
            #[test]
            fn $command() {
                let access = DashboardAccess::default();
                let a = remote("https://a.example/*");
                let b = remote("https://b.example/*");
                access.record(dashboard_origin(&url("https://a.example/")).unwrap());
                assert!(acl_matches_origin(Some(std::slice::from_ref(&a)), access.origin.lock().unwrap().as_ref()));
                access.record(dashboard_origin(&url("https://b.example/")).unwrap());
                let recorded = access.origin.lock().unwrap();
                assert!(!acl_matches_origin(Some(std::slice::from_ref(&a)), recorded.as_ref()));
                assert!(!acl_matches_origin(Some(&[b.clone(), a]), recorded.as_ref()));
                assert!(!acl_matches_origin(Some(&[ResolvedCommand::default()]), recorded.as_ref()));
                assert!(!acl_matches_origin(Some(&[b.clone(), ResolvedCommand::default()]), recorded.as_ref()));
                assert!(!acl_matches_origin(None, recorded.as_ref()));
                assert!(!acl_matches_origin(Some(&[]), recorded.as_ref()));
                assert!(!acl_matches_origin(Some(&[remote("https://*.example/*")]), recorded.as_ref()));
                assert!(acl_matches_origin(Some(&[b.clone(), b.clone()]), recorded.as_ref()));
                assert!(!acl_matches_origin(Some(&[b]), None));
            }
        )+};
    }

    provenance_tests!(
        oa2m_window_minimize,
        oa2m_window_toggle_maximize,
        oa2m_window_close,
        oa2m_window_start_drag,
        oa2m_window_state,
        oa2m_change_server,
        oa2m_forget_saved,
        oa2m_chrome_ready,
    );

    #[test]
    fn native_decorations_until_chrome_ready_and_again_on_connect_page() {
        for platform in ["windows", "linux"] {
            assert!(decorations_after(platform, false));
            assert!(!decorations_after(platform, true));
            assert!(decorations_after(platform, false));
        }
        assert!(decorations_after("macos", false));
        assert!(decorations_after("macos", true));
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
