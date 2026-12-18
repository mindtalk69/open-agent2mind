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
//! Contract r1.2 accepts this documented residual risk. The dashboard must serve
//! Content-Security-Policy: frame-src 'none'; frame-ancestors 'none' to prevent
//! embedded frames. No page secret repairs the lost native provenance. This is
//! not proof about queued messages crossing a return to the privileged page.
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

fn native_chrome_visible(platform: &str, chrome_ready: bool) -> bool {
    !matches!(platform, "windows" | "linux") || !chrome_ready
}

#[derive(Debug, PartialEq, Eq)]
enum MenuAction {
    Remove,
    Restore,
    Nothing,
}

fn menu_action(
    platform: &str,
    chrome_ready: bool,
    window_has_menu: bool,
    app_has_menu: bool,
) -> MenuAction {
    if !matches!(platform, "windows" | "linux") {
        MenuAction::Nothing
    } else if !native_chrome_visible(platform, chrome_ready) {
        MenuAction::Remove
    } else if !window_has_menu && app_has_menu {
        MenuAction::Restore
    } else {
        MenuAction::Nothing
    }
}

fn decoration_result(result: tauri::Result<()>) -> Result<(), String> {
    result.map_err(|_| {
        // Native errors can contain document details. Log only this fixed message.
        let message = "Could not update the main window decorations";
        eprintln!("{message}");
        message.to_owned()
    })
}

pub(super) fn set_chrome_ready<R: tauri::Runtime>(
    window: &WebviewWindow<R>,
    chrome_ready: bool,
) -> Result<(), String> {
    let platform = std::env::consts::OS;
    if matches!(platform, "windows" | "linux") {
        decoration_result(window.set_decorations(native_chrome_visible(platform, chrome_ready)))?;
        // Removing a window menu leaves the app-wide menu available for reuse.
        let app_menu = window.app_handle().menu();
        let menu_result = match menu_action(
            platform,
            chrome_ready,
            window.menu().is_some(),
            app_menu.is_some(),
        ) {
            MenuAction::Remove => window.remove_menu().map(|_| ()),
            MenuAction::Restore => window.set_menu(app_menu.unwrap()).map(|_| ()),
            MenuAction::Nothing => Ok(()),
        };
        menu_result.map_err(|_| {
            let message = "Could not update the main window menu";
            eprintln!("{message}");
            message.to_owned()
        })?;
    }
    // MockRuntime neither tracks decorations nor implements native menu handles.
    // Observe the real setter so disconnect wiring can still be regression-tested.
    #[cfg(test)]
    if let Some(access) = window.try_state::<DashboardAccess>() {
        access
            .chrome_ready
            .store(chrome_ready, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}

fn should_restore_chrome(
    label: &str,
    url: &Url,
    recorded: Option<&Origin>,
    new_document: bool,
) -> bool {
    label == super::MAIN_WINDOW
        && (new_document || recorded.is_none() || dashboard_origin(url).as_ref() != recorded)
}

pub(super) fn document_chrome<R: tauri::Runtime>(
    window: &WebviewWindow<R>,
    url: &Url,
    new_document: bool,
) -> Result<(), String> {
    let access = window.state::<DashboardAccess>();
    // Poisoning must fail safe: without trusted origin evidence, restore chrome.
    let recorded = access.origin.lock().ok().and_then(|origin| origin.clone());
    if should_restore_chrome(window.label(), url, recorded.as_ref(), new_document) {
        set_chrome_ready(window, false)?;
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct DashboardAccess {
    #[cfg(test)]
    chrome_ready: std::sync::atomic::AtomicBool,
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

fn check_caller<R: tauri::Runtime>(
    window: &WebviewWindow<R>,
    acl: &CallerAcl,
) -> Result<(), String> {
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
pub(super) fn oa2m_window_minimize<R: tauri::Runtime>(
    window: WebviewWindow<R>,
    acl: CallerAcl,
) -> Result<(), String> {
    check_caller(&window, &acl)?;
    window
        .minimize()
        .map_err(|_| "Could not minimize the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_window_toggle_maximize<R: tauri::Runtime>(
    window: WebviewWindow<R>,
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
pub(super) fn oa2m_window_close<R: tauri::Runtime>(
    window: WebviewWindow<R>,
    acl: CallerAcl,
) -> Result<(), String> {
    check_caller(&window, &acl)?;
    window
        .close()
        .map_err(|_| "Could not close the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_window_start_drag<R: tauri::Runtime>(
    window: WebviewWindow<R>,
    acl: CallerAcl,
) -> Result<(), String> {
    check_caller(&window, &acl)?;
    window
        .start_dragging()
        .map_err(|_| "Could not drag the main window".to_owned())
}

#[tauri::command]
pub(super) fn oa2m_chrome_ready<R: tauri::Runtime>(
    window: WebviewWindow<R>,
    acl: CallerAcl,
) -> Result<(), String> {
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
pub(super) fn oa2m_window_state<R: tauri::Runtime>(
    window: WebviewWindow<R>,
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
pub(super) fn oa2m_change_server<R: tauri::Runtime>(
    window: WebviewWindow<R>,
    acl: CallerAcl,
) -> Result<(), String> {
    check_caller(&window, &acl)?;
    super::show_connect_page(window.app_handle())
}

#[tauri::command]
pub(super) fn oa2m_forget_saved<R: tauri::Runtime>(
    window: WebviewWindow<R>,
    acl: CallerAcl,
) -> Result<(), String> {
    check_caller(&window, &acl)?;
    let app = window.app_handle();
    let disconnected = super::disconnect(app);
    let forgotten =
        super::forget_saved_inner().map_err(|_| "Could not forget saved token".to_owned());
    // Like the native menu, return to connect even if credential removal fails.
    let navigated = super::show_connect_page(app);
    disconnected.and(forgotten).and(navigated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tauri::{
        ipc::RuntimeCapability,
        ipc::{CallbackFn, InvokeBody},
        test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
        utils::acl::capability::{CapabilityFile, PermissionEntry},
        webview::InvokeRequest,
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

    const COMMANDS: [&str; 8] = [
        "oa2m_window_minimize",
        "oa2m_window_toggle_maximize",
        "oa2m_window_close",
        "oa2m_window_start_drag",
        "oa2m_window_state",
        "oa2m_change_server",
        "oa2m_forget_saved",
        "oa2m_chrome_ready",
    ];

    fn request(command: &str, origin: Url) -> InvokeRequest {
        InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: origin,
            body: InvokeBody::default(),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        }
    }

    fn snapshot(window: &WebviewWindow<MockRuntime>) -> (Url, Option<Origin>, [bool; 5]) {
        (
            window.url().unwrap(),
            window
                .state::<DashboardAccess>()
                .origin
                .lock()
                .unwrap()
                .clone(),
            [
                window.is_minimized().unwrap(),
                window.is_maximized().unwrap(),
                window.is_fullscreen().unwrap(),
                window.is_focused().unwrap(),
                window.is_decorated().unwrap(),
            ],
        )
    }

    #[test]
    fn every_handler_rejects_untrusted_provenance_without_effects() {
        for scenario in ["stale", "local", "missing", "cleared"] {
            let calls = Arc::new(AtomicUsize::new(0));
            let observed = calls.clone();
            // Omit connection/keyring prerequisites deliberately: a removed
            // guard must fail before it can reach real credential storage.
            let app = mock_builder()
                .manage(DashboardAccess::default())
                .invoke_handler(move |invoke| {
                    observed.fetch_add(1, Ordering::SeqCst);
                    // A manifest rejects absent ACLs before dispatch. Use a
                    // manifest-free mock context + local request in that case
                    // to reach the real extractor with naturally missing ACL.
                    // No test substitutes the resolved metadata.
                    if scenario == "missing" {
                        assert!(invoke.acl.is_none());
                    } else if scenario == "local" {
                        assert!(invoke.acl.as_ref().unwrap().iter().all(|entry|
                            matches!(entry.context, ExecutionContext::Local)));
                    } else {
                        let expected = if scenario == "stale" {
                            url("https://a.example/").origin()
                        } else {
                            url("https://b.example/").origin()
                        };
                        assert!(acl_matches_origin(invoke.acl.as_deref(), Some(&expected)));
                    }
                    let handler: fn(tauri::ipc::Invoke<MockRuntime>) -> bool = tauri::generate_handler![
                        super::oa2m_window_minimize, super::oa2m_window_toggle_maximize,
                        super::oa2m_window_close, super::oa2m_window_start_drag,
                        super::oa2m_window_state, super::oa2m_change_server,
                        super::oa2m_forget_saved, super::oa2m_chrome_ready,
                    ];
                    handler(invoke)
                })
                .build(if scenario == "missing" {
                    tauri::test::mock_context(tauri::test::noop_assets())
                } else {
                    crate::app_context()
                })
                .unwrap();
            let data_dir = std::env::temp_dir().join(format!(
                "oa2m-window-handler-{}-{scenario}",
                std::process::id()
            ));
            let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
                .data_directory(data_dir.clone())
                .build()
                .unwrap();
            let local_url = window.url().unwrap();
            let access = app.state::<DashboardAccess>();
            for origin in [
                url("https://a.example/").origin(),
                url("https://b.example/").origin(),
            ] {
                if scenario != "missing" {
                    app.add_capability(dashboard_capability(&origin)).unwrap();
                }
                access.record(origin);
            }
            if scenario != "missing" {
                app.add_capability(
                    CapabilityBuilder::new("test-local")
                        .local(true)
                        .window("main")
                        .permission("allow-oa2m-window"),
                )
                .unwrap();
            }
            window.navigate(url("https://b.example/")).unwrap();
            if scenario == "cleared" {
                access.clear();
            }
            let before = snapshot(&window);
            let caller = match scenario {
                "stale" => url("https://a.example/"),
                "local" | "missing" => local_url,
                _ => url("https://b.example/"),
            };
            for command in COMMANDS {
                let result = get_ipc_response(&window, request(command, caller.clone()));
                assert_eq!(
                    result.unwrap_err().as_str(),
                    Some("forbidden"),
                    "{command}: {scenario}"
                );
                assert_eq!(snapshot(&window), before, "{command}: {scenario}");
                assert!(app.get_webview_window("main").is_some());
            }
            assert_eq!(calls.load(Ordering::SeqCst), COMMANDS.len());
            // Without any grant the framework itself rejects before our
            // handler. Its diagnostic is intentionally not our "forbidden".
            for command in COMMANDS {
                assert!(
                    get_ipc_response(&window, request(command, url("https://ungranted.example/")))
                        .is_err()
                );
            }
            assert_eq!(calls.load(Ordering::SeqCst), COMMANDS.len());
            assert_eq!(snapshot(&window), before);
            drop(app);
            let _ = std::fs::remove_dir_all(data_dir);
        }
    }

    #[test]
    fn navigation_hooks_reset_each_document_but_preserve_completed_handshake() {
        let recorded = url("https://b.example/").origin();
        for target in [
            "tauri://localhost/index.html",
            "tauri://localhost/index.html?manual=1",
            "http://tauri.localhost/index.html?manual=1",
            "https://a.example/",
            "about:blank",
        ] {
            for new_document in [true, false] {
                assert!(should_restore_chrome(
                    "main",
                    &url(target),
                    Some(&recorded),
                    new_document
                ));
            }
        }
        let current = url("https://b.example/dashboard");
        assert!(should_restore_chrome(
            "main",
            &current,
            Some(&recorded),
            true
        ));
        assert!(!should_restore_chrome(
            "main",
            &current,
            Some(&recorded),
            false
        ));
        assert!(should_restore_chrome("main", &current, None, false));
        assert!(!should_restore_chrome("other", &current, None, true));
        // MockRuntime does not deliver native navigation/page-load callbacks.
        // Exercise the exact hook body with its URL + event inputs directly.
        let app = mock_builder()
            .manage(DashboardAccess::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        app.state::<DashboardAccess>().record(recorded.clone());
        for target in [
            "https://b.example/",
            "tauri://localhost/index.html?manual=1",
        ] {
            document_chrome(&window, &url(target), true).unwrap();
            document_chrome(&window, &url(target), false).unwrap();
        }
        assert_eq!(
            app.state::<DashboardAccess>()
                .origin
                .lock()
                .unwrap()
                .as_ref(),
            Some(&recorded)
        );
    }

    #[test]
    fn decoration_failure_is_sanitized_and_never_success() {
        assert_eq!(decoration_result(Ok(())), Ok(()));
        assert_eq!(
            decoration_result(Err(tauri::Error::AssetNotFound("sensitive-url".into()))),
            Err("Could not update the main window decorations".into())
        );
    }

    #[test]
    fn explicit_disconnect_and_show_connect_page_revoke_origin() {
        let app = mock_builder()
            .manage(DashboardAccess::default())
            .manage(crate::ConnectionAttempts::default())
            .manage(crate::ActiveTunnel::default())
            .manage(crate::ConnectPageUrl(url("tauri://localhost/index.html")))
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let dashboard = url("https://b.example/");
        window.navigate(dashboard.clone()).unwrap();
        app.state::<DashboardAccess>().record(dashboard.origin());
        crate::disconnect(app.handle()).unwrap();
        assert!(
            app.state::<DashboardAccess>()
                .origin
                .lock()
                .unwrap()
                .is_none()
        );
        app.state::<DashboardAccess>().record(dashboard.origin());
        crate::show_connect_page(app.handle()).unwrap();
        assert!(
            app.state::<DashboardAccess>()
                .origin
                .lock()
                .unwrap()
                .is_none()
        );
        assert_eq!(
            window.url().unwrap(),
            url("tauri://localhost/index.html?manual=1")
        );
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
            assert!(native_chrome_visible(platform, false));
            assert!(!native_chrome_visible(platform, true));
            assert!(native_chrome_visible(platform, false));
        }
        assert!(native_chrome_visible("macos", false));
        assert!(native_chrome_visible("macos", true));
    }

    #[test]
    fn native_menu_visible_before_chrome_ready_on_every_platform() {
        for platform in ["windows", "linux", "macos"] {
            assert!(native_chrome_visible(platform, false), "{platform}");
        }
    }

    #[test]
    fn native_menu_hidden_after_chrome_ready_except_on_macos() {
        assert!(!native_chrome_visible("windows", true));
        assert!(!native_chrome_visible("linux", true));
        assert!(native_chrome_visible("macos", true));
    }

    #[test]
    fn native_menu_restored_on_connect_page_on_every_platform() {
        for (platform, expected) in [
            ("windows", [true, false, true]),
            ("linux", [true, false, true]),
            ("macos", [true, true, true]),
        ] {
            // Connect page -> dashboard ready -> connect page again.
            let visible = [false, true, false].map(|ready| native_chrome_visible(platform, ready));
            assert_eq!(visible, expected, "{platform}");
        }
    }

    #[test]
    fn menu_decision_restores_only_a_missing_window_menu() {
        for platform in ["windows", "linux", "macos"] {
            for ready in [false, true] {
                for window_has_menu in [false, true] {
                    for app_has_menu in [false, true] {
                        let expected = match (platform, ready, window_has_menu, app_has_menu) {
                            ("macos", _, _, _) => MenuAction::Nothing,
                            (_, true, _, _) => MenuAction::Remove,
                            (_, false, false, true) => MenuAction::Restore,
                            _ => MenuAction::Nothing,
                        };
                        assert_eq!(
                            menu_action(platform, ready, window_has_menu, app_has_menu),
                            expected,
                            "{platform}: ready={ready}, window={window_has_menu}, app={app_has_menu}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn disconnect_and_connect_page_reset_the_real_chrome_setter() {
        let app = mock_builder()
            .manage(DashboardAccess::default())
            .manage(crate::ConnectionAttempts::default())
            .manage(crate::ActiveTunnel::default())
            .manage(crate::ConnectPageUrl(url("tauri://localhost/index.html")))
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let access = app.state::<DashboardAccess>();
        for show_connect_page in [false, true] {
            window.navigate(url("https://b.example/")).unwrap();
            access.record(url("https://b.example/").origin());
            set_chrome_ready(&window, true).unwrap();
            assert!(access.chrome_ready.load(Ordering::Relaxed));

            // No mock navigation hooks: only disconnect can reset the setter.
            if show_connect_page {
                crate::show_connect_page(app.handle()).unwrap();
                assert_eq!(
                    window.url().unwrap(),
                    url("tauri://localhost/index.html?manual=1")
                );
            } else {
                crate::disconnect(app.handle()).unwrap();
            }
            assert!(
                !access.chrome_ready.load(Ordering::Relaxed),
                "disconnect must restore chrome (show_connect_page={show_connect_page})"
            );
        }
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
