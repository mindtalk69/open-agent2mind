//! open-agent2mind desktop shell: a local connect page, then the agent2mind dashboard served by the server.

mod geometry;
mod window;

use a2m_connect::{
    connect::{ConnectError, ProbeOutcome, launch_url, normalize_server_url, probe},
    store::{self, KeyringStore, Saved, SecretStore},
    tunnel::{self, Tunnel, TunnelConfig},
    tunnel_settings::{self, TunnelSettings},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem, Submenu};
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_window_state::{StateFlags, WindowExt};

const NO_CONFIG_DIR: &str = "No config directory on this system";
const MAIN_WINDOW: &str = "main";
const WINDOW_STATE_FLAGS: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED);
const RELOAD_ID: &str = "reload";
const CHANGE_SERVER_ID: &str = "change-server";
const FORGET_TOKEN_ID: &str = "forget-saved-token";

fn initialization_script(platform: &str) -> String {
    let native_frame = matches!(platform, "windows" | "linux");
    format!(
        "window.__OA2M__ = {{ shell: true, platform: \"{platform}\", nativeFrame: {native_frame} }};"
    )
}

fn server_menu<R: tauri::Runtime>(app: &impl Manager<R>) -> tauri::Result<Submenu<R>> {
    let reload = MenuItem::with_id(app, RELOAD_ID, "Reload", true, Some("CmdOrCtrl+R"))?;
    let change_server =
        MenuItem::with_id(app, CHANGE_SERVER_ID, "Change server", true, None::<&str>)?;
    let forget_token = MenuItem::with_id(
        app,
        FORGET_TOKEN_ID,
        "Forget saved token",
        true,
        None::<&str>,
    )?;
    Submenu::with_items(
        app,
        "Server",
        true,
        &[&reload, &change_server, &forget_token],
    )
}

/// The bundled connect page URL, captured at setup before any navigation away.
struct ConnectPageUrl(url::Url);

#[derive(Default)]
struct ActiveTunnel(Mutex<Option<Tunnel>>);

// Keep ownership during startup and probing too: a menu action or exit can
// cancel a pending connection before it ever becomes the active tunnel.
#[derive(Default)]
struct PendingTunnel {
    cancelled: bool,
    tunnel: Option<Tunnel>,
}

impl PendingTunnel {
    fn cancel(&mut self) {
        self.cancelled = true;
        self.tunnel = None;
    }
}

#[derive(Default)]
struct ConnectionAttempts(Mutex<Option<Arc<Mutex<PendingTunnel>>>>);

struct PendingConnection(Arc<Mutex<PendingTunnel>>);

impl Drop for PendingConnection {
    fn drop(&mut self) {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .cancel();
    }
}

fn begin_connection(attempts: &ConnectionAttempts) -> PendingConnection {
    let mut current = attempts.0.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(previous) = current.take() {
        previous
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .cancel();
    }
    let pending = Arc::new(Mutex::new(PendingTunnel::default()));
    *current = Some(pending.clone());
    PendingConnection(pending)
}

fn disconnect<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<(), String> {
    let attempts = app.state::<ConnectionAttempts>();
    let mut current = attempts.0.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(pending) = current.take() {
        // Startup holds this lock until start returns (at most ten seconds).
        // Exiting must wait for ownership before killing the child process.
        pending
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .cancel();
    }
    app.state::<window::DashboardAccess>().clear();
    *app.state::<ActiveTunnel>()
        .0
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;
    Ok(())
}

fn tunnel_saved_identity(settings: &TunnelSettings) -> url::Url {
    // store::save retains only the origin, so the SSH destination must be in
    // the hostname, separate from both the live loopback URL and direct mode.
    let destination = format!(
        "{}\0{}\0{}",
        settings.host.to_ascii_lowercase(),
        settings.user,
        settings.ssh_port,
    );
    let hash = format!("{:x}", Sha256::digest(destination.as_bytes()));
    url::Url::parse(&format!(
        "http://ssh-{}.tunnel.invalid:{}",
        &hash[..16],
        settings.remote_port,
    ))
    .expect("valid tunnel identity URL")
}

fn config_dir_or_err() -> Result<std::path::PathBuf, String> {
    store::config_dir().ok_or_else(|| NO_CONFIG_DIR.to_owned())
}

fn direct_server_url(server: &str) -> Result<url::Url, String> {
    let server = normalize_server_url(server).map_err(|error| error.to_string())?;
    if is_tunnel_identity(&server) {
        return Err("Saved SSH tunnel identities cannot be used as direct servers; enable SSH and provide the tunnel settings".to_owned());
    }
    Ok(server)
}

fn is_tunnel_identity(server: &url::Url) -> bool {
    server
        .host_str()
        .is_some_and(|host| host.trim_end_matches('.').ends_with(".tunnel.invalid"))
}

fn saved_token_for(
    server: &url::Url,
    tunnel: Option<&TunnelSettings>,
    saved: Option<Saved>,
) -> String {
    saved
        .filter(|saved| match tunnel {
            Some(settings) => saved.server == tunnel_saved_identity(settings),
            None => !is_tunnel_identity(&saved.server) && saved.server == *server,
        })
        .map(|saved| saved.token)
        .unwrap_or_default()
}

fn forget_saved_inner() -> Result<(), String> {
    let dir = config_dir_or_err()?;
    forget_saved_at(&dir, &KeyringStore)
}

fn forget_saved_at(dir: &std::path::Path, secrets: &dyn SecretStore) -> Result<(), String> {
    // Clear the non-secret settings even if the keychain is unavailable.
    let secret_result = store::forget(dir, secrets);
    let tunnel_result = tunnel_settings::forget(dir);
    secret_result.and(tunnel_result)
}

fn commit_saved(
    dir: &std::path::Path,
    secrets: &dyn SecretStore,
    saved: &Saved,
    tunnel: Option<&TunnelSettings>,
) -> Result<(), String> {
    let result = store::save(dir, secrets, saved).and_then(|()| {
        if let Some(settings) = tunnel {
            tunnel_settings::save(dir, settings)
        } else {
            tunnel_settings::forget(dir)
        }
    });
    if result.is_err() {
        // A token must never survive beside a stale or missing SSH route.
        // Preserve the original error even if best-effort rollback also fails.
        let _ = forget_saved_at(dir, secrets);
    }
    result
}

fn dashboard_url(server: &url::Url, token: &str, outcome: ProbeOutcome) -> url::Url {
    match outcome {
        ProbeOutcome::Authenticated => launch_url(server, token),
        ProbeOutcome::Open => launch_url(server, ""),
    }
}

#[derive(Serialize)]
struct SavedServer {
    server: String,
    tunnel: Option<TunnelSettings>,
}

/// Non-secret connection settings only. The token stays in the OS keychain.
#[tauri::command]
fn saved_server() -> Result<Option<SavedServer>, String> {
    let dir = config_dir_or_err()?;
    Ok(saved_server_at(&dir, &KeyringStore))
}

fn saved_server_at(dir: &std::path::Path, secrets: &dyn SecretStore) -> Option<SavedServer> {
    let saved = store::load(dir, secrets)?;
    if is_tunnel_identity(&saved.server) {
        let settings = tunnel_settings::load(dir)
            .filter(|settings| saved.server == tunnel_saved_identity(settings))?;
        Some(SavedServer {
            server: String::new(),
            tunnel: Some(settings),
        })
    } else {
        Some(SavedServer {
            server: saved.server.to_string(),
            tunnel: None,
        })
    }
}

#[tauri::command]
async fn connect(
    window: WebviewWindow,
    server: String,
    token: String,
    remember: bool,
    tunnel: Option<TunnelSettings>,
) -> Result<(), String> {
    let attempts = window.state::<ConnectionAttempts>();
    let pending = begin_connection(&attempts);
    let (server_url, saved_identity) = if let Some(settings) = &tunnel {
        let config = TunnelConfig::from(settings);
        let attempt = pending.0.clone();
        let local_port = tauri::async_runtime::spawn_blocking(move || {
            let mut pending = attempt.lock().unwrap_or_else(|error| error.into_inner());
            if pending.cancelled {
                return Err("Connection cancelled".to_owned());
            }
            let tunnel = tunnel::start(&config).map_err(|error| error.to_string())?;
            let port = tunnel.local_port();
            pending.tunnel = Some(tunnel);
            Ok(port)
        })
        .await
        .map_err(|_| "Could not start the SSH tunnel".to_owned())??;
        (
            url::Url::parse(&format!("http://127.0.0.1:{local_port}")).expect("valid loopback URL"),
            tunnel_saved_identity(settings),
        )
    } else {
        let server = direct_server_url(&server)?;
        (server.clone(), server)
    };
    let dir = if remember {
        Some(config_dir_or_err()?)
    } else {
        store::config_dir()
    };
    // An empty token means "use the saved one": the connect page sends an empty
    // token on auto-connect and the keychain supplies the secret on this side.
    let effective_token = if token.is_empty() {
        saved_token_for(
            &saved_identity,
            tunnel.as_ref(),
            dir.as_deref()
                .and_then(|dir| store::load(dir, &KeyringStore)),
        )
    } else {
        token
    };
    let outcome = probe(&server_url, &effective_token)
        .await
        .map_err(|error| error.to_string())?;
    // Serialize the successful commit with other connects and menu/exit cleanup.
    // A cancelled probe must never save settings or navigate later.
    let _current = attempts.0.lock().unwrap_or_else(|error| error.into_inner());
    let mut candidate = pending.0.lock().unwrap_or_else(|error| error.into_inner());
    if candidate.cancelled {
        return Err("Connection cancelled".to_owned());
    }
    if let Some(dir) = dir {
        if remember {
            commit_saved(
                &dir,
                &KeyringStore,
                &Saved {
                    server: saved_identity,
                    token: match outcome {
                        ProbeOutcome::Authenticated => effective_token.clone(),
                        ProbeOutcome::Open => String::new(),
                    },
                },
                tunnel.as_ref(),
            )?;
        } else {
            // Without `remember` there must be nothing to auto-connect with next launch.
            tunnel_settings::forget(&dir)?;
            store::forget(&dir, &KeyringStore)?;
        }
    }
    let url = dashboard_url(&server_url, &effective_token, outcome);
    let main = window.get_webview_window(MAIN_WINDOW).ok_or_else(|| {
        ConnectError::Unreachable("The main window is unavailable".to_owned()).to_string()
    })?;
    let origin = window::grant_dashboard(window.app_handle(), &url)?;
    // Native navigation errors may include the token-bearing URL. Never expose them.
    main.navigate(url).map_err(|_| {
        ConnectError::Unreachable("Could not open the server in the main window".to_owned())
            .to_string()
    })?;
    window.state::<window::DashboardAccess>().record(origin);
    *window
        .state::<ActiveTunnel>()
        .0
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = candidate.tunnel.take();
    Ok(())
}

#[tauri::command]
fn forget_saved(app: tauri::AppHandle) -> Result<(), String> {
    let disconnected = disconnect(&app);
    let forgotten = forget_saved_inner();
    disconnected.and(forgotten)
}

/// Navigate the main window back to the bundled connect page.
/// `?manual=1` prevents another automatic connection.
fn show_connect_page<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<(), String> {
    disconnect(app)?;
    let mut url = app.state::<ConnectPageUrl>().0.clone();
    url.set_query(Some("manual=1"));
    let window = app
        .get_webview_window(MAIN_WINDOW)
        .ok_or_else(|| "The main window is unavailable".to_owned())?;
    // Native navigation errors may include the token-bearing URL. Never expose them.
    window
        .navigate(url)
        .map_err(|_| "Could not open the connect page".to_owned())
}

fn titlebar_clamp_args(maximized: bool, outer_width: u32, scale: f64) -> Option<(u32, u32)> {
    if maximized {
        return None;
    }
    let height = tauri::LogicalSize::new(0.0, 40.0)
        .to_physical::<u32>(scale)
        .height;
    Some((height, outer_width))
}

fn clamp_main_geometry(window: &WebviewWindow) -> tauri::Result<()> {
    let outer = window.outer_size()?;
    // window-state 2.5.1 restores MAXIMIZED before returning. Skip that native
    // rectangle: its invisible borders can extend outside the work area, and
    // Windows size/position setters would clear maximization.
    let Some((titlebar_h, min_visible_w)) =
        titlebar_clamp_args(window.is_maximized()?, outer.width, window.scale_factor()?)
    else {
        return Ok(());
    };
    let position = window.outer_position()?;
    let before = geometry::Rect {
        x: position.x,
        y: position.y,
        w: outer.width,
        h: outer.height,
    };
    let mut monitors = window.available_monitors()?;
    // The geometry contract uses the first area as the fallback primary.
    if let Some(primary) = window.primary_monitor()?
        && let Some(index) = monitors.iter().position(|monitor| {
            monitor.position() == primary.position() && monitor.size() == primary.size()
        })
    {
        monitors.swap(0, index);
    }
    // Verified in Tauri 2.13.0: Monitor::work_area() returns
    // &PhysicalRect<i32, u32>, rather than the full monitor bounds.
    let work_areas: Vec<_> = monitors
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            geometry::Rect {
                x: area.position.x,
                y: area.position.y,
                w: area.size.width,
                h: area.size.height,
            }
        })
        .collect();
    let after = geometry::clamp_titlebar_visible(before, &work_areas, titlebar_h, min_visible_w);
    if (after.w, after.h) != (before.w, before.h) {
        // Geometry includes native borders; set_size takes a client-area size.
        let inner = window.inner_size()?;
        window.set_size(tauri::PhysicalSize::new(
            after
                .w
                .saturating_sub(outer.width.saturating_sub(inner.width))
                .max(1),
            after
                .h
                .saturating_sub(outer.height.saturating_sub(inner.height))
                .max(1),
        ))?;
    }
    if (after.x, after.y) != (before.x, before.y) {
        window.set_position(tauri::PhysicalPosition::new(after.x, after.y))?;
    }
    Ok(())
}

pub(crate) fn app_context<R: tauri::Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

/// Start the app with the `main` window on the bundled connect page.
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(main) = app.get_webview_window(MAIN_WINDOW) {
                let _ = main.show();
                let _ = main.unminimize();
                let _ = main.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(WINDOW_STATE_FLAGS)
                // 2.5.1 normally restores in on_window_ready, which Tauri can
                // queue on the main thread. Restore main explicitly below so
                // the clamp always follows it and no queued restore undoes it.
                .skip_initial_state(MAIN_WINDOW)
                .build(),
        )
        .manage(window::DashboardAccess::default())
        .manage(ActiveTunnel::default())
        .manage(ConnectionAttempts::default())
        .menu(|app| {
            let server = server_menu(app)?;
            let menu = Menu::default(app)?;
            menu.append(&server)?;
            Ok(menu)
        })
        .on_menu_event(|app, event| {
            if event.id() == RELOAD_ID {
                if let Some(main) = app.get_webview_window(MAIN_WINDOW)
                    && let Err(error) = main.reload()
                {
                    eprintln!("Could not reload page: {error}");
                }
            } else if event.id() == CHANGE_SERVER_ID {
                if let Err(error) = show_connect_page(app) {
                    eprintln!("Could not change server: {error}");
                }
            } else if event.id() == FORGET_TOKEN_ID {
                let _ = disconnect(app);
                if let Err(error) = forget_saved_inner() {
                    eprintln!("Could not forget saved token: {error}");
                }
                if let Err(error) = show_connect_page(app) {
                    eprintln!("Could not change server: {error}");
                }
            }
        });
    let app = builder
        .setup(|app| {
            let platform = match std::env::consts::OS {
                "windows" => "windows",
                "macos" => "macos",
                "linux" => "linux",
                _ => return Err(std::io::Error::other("Unsupported shell platform").into()),
            };
            // Config sets create:false so this script is installed before the
            // first bundled page, and runs again on every remote navigation.
            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == MAIN_WINDOW)
                .ok_or_else(|| std::io::Error::other("The main window is not configured"))?;
            let main = WebviewWindowBuilder::from_config(app, config)?
                .initialization_script(initialization_script(platform))
                .build()?;
            main.restore_state(WINDOW_STATE_FLAGS)?;
            clamp_main_geometry(&main)?;
            // Remember the bundled page URL now: after navigating to the
            // dashboard the window URL is remote and no longer usable here.
            app.manage(ConnectPageUrl(main.url()?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            saved_server,
            connect,
            forget_saved,
            window::oa2m_window_minimize,
            window::oa2m_window_toggle_maximize,
            window::oa2m_window_close,
            window::oa2m_window_start_drag,
            window::oa2m_window_state,
            window::oa2m_change_server,
            window::oa2m_forget_saved,
            window::oa2m_chrome_ready
        ])
        .build(app_context());
    match app {
        Ok(app) => app.run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                let _ = disconnect(app);
            }
        }),
        Err(error) => {
            eprintln!("open-agent2mind failed to start: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use a2m_connect::store::MemStore;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    #[test]
    fn initialization_script_selects_native_frame_for_each_platform() {
        for (platform, native_frame) in [("windows", true), ("linux", true), ("macos", false)] {
            assert_eq!(
                initialization_script(platform),
                format!(
                    "window.__OA2M__ = {{ shell: true, platform: \"{platform}\", nativeFrame: {native_frame} }};"
                )
            );
        }
    }

    #[test]
    fn server_menu_items_have_expected_ids_and_labels() {
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let server = server_menu(&app).unwrap();
        assert_eq!(server.text().unwrap(), "Server");
        let items = server.items().unwrap();
        assert_eq!(items.len(), 3);
        for (item, (id, label)) in items.iter().zip([
            ("reload", "Reload"),
            ("change-server", "Change server"),
            ("forget-saved-token", "Forget saved token"),
        ]) {
            let item = item.as_menuitem().unwrap();
            assert_eq!(item.id().as_ref(), id);
            assert_eq!(item.text().unwrap(), label);
        }
    }

    #[test]
    fn maximized_borders_are_not_clamped_at_any_dpi() {
        for (width, scale) in [(1936, 1.0), (2904, 1.5), (3872, 2.0)] {
            assert_eq!(titlebar_clamp_args(true, width, scale), None);
        }
    }

    #[test]
    fn clamp_requests_full_outer_width_and_physical_titlebar_height() {
        assert_eq!(titlebar_clamp_args(false, 1440, 1.0), Some((40, 1440)));
        assert_eq!(titlebar_clamp_args(false, 2160, 1.5), Some((60, 2160)));
        let before = geometry::Rect {
            x: 1800,
            y: 0,
            w: 1440,
            h: 900,
        };
        let work = geometry::Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1040,
        };
        let (height, width) = titlebar_clamp_args(false, before.w, 1.0).unwrap();
        assert_eq!(
            geometry::clamp_titlebar_visible(before, &[work], height, width),
            geometry::Rect { x: 480, ..before }
        );
        // After a subsequent normal restore, account for a top taskbar and DPI.
        let before = geometry::Rect {
            x: -8,
            y: -8,
            w: 1936,
            h: 1056,
        };
        let work = geometry::Rect {
            x: 0,
            y: 60,
            w: 1920,
            h: 980,
        };
        let (height, width) = titlebar_clamp_args(false, before.w, 1.5).unwrap();
        assert_eq!(
            geometry::clamp_titlebar_visible(before, &[work], height, width),
            work
        );
    }

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "a2m-shell-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn settings() -> TunnelSettings {
        TunnelSettings {
            host: "host-a.example".to_owned(),
            user: "alice".to_owned(),
            key_path: None,
            remote_port: 3000,
            ssh_port: 22,
        }
    }

    fn saved_tunnel() -> Saved {
        Saved {
            server: tunnel_saved_identity(&settings()),
            token: "saved-secret".to_owned(),
        }
    }

    #[test]
    fn direct_mode_rejects_tunnel_identities_before_probing() {
        for server in [
            saved_tunnel().server.to_string(),
            "https://SSH-0123456789ABCDEF.TUNNEL.INVALID:3000/".to_owned(),
            "http://ssh-0123456789abcdef.tunnel.invalid.:3000/".to_owned(),
        ] {
            // This synchronous validation is the direct-mode gate in connect,
            // before credential lookup or the first async network operation.
            let error = direct_server_url(&server).unwrap_err();
            assert!(error.contains("SSH"));
        }
        for server in [
            "https://direct.example:3000/",
            "http://127.0.0.1:3000/",
            "https://tunnel.invalid.example/",
        ] {
            assert!(direct_server_url(server).is_ok());
        }
    }

    #[test]
    fn saved_token_mode_matrix() {
        let settings = settings();
        let other_settings = TunnelSettings {
            host: "host-b.example".to_owned(),
            ..settings.clone()
        };
        let direct = normalize_server_url("http://127.0.0.1:3000").unwrap();
        let other_direct = normalize_server_url("http://other.example:3000").unwrap();
        let tunnel = saved_tunnel();
        let direct_saved = Saved {
            server: direct.clone(),
            token: "direct-secret".to_owned(),
        };
        for (server, request_tunnel, saved, expected) in [
            (&direct, None, &direct_saved, "direct-secret"),
            (&other_direct, None, &direct_saved, ""),
            (&tunnel.server, None, &tunnel, ""),
            (&direct, None, &tunnel, ""),
            (&direct, Some(&settings), &tunnel, "saved-secret"),
            (&direct, Some(&other_settings), &tunnel, ""),
            (&direct, Some(&settings), &direct_saved, ""),
            (&other_direct, Some(&other_settings), &direct_saved, ""),
        ] {
            assert_eq!(
                saved_token_for(server, request_tunnel, Some(saved.clone())),
                expected,
                "server={server}, tunnel={request_tunnel:?}, saved={}",
                saved.server,
            );
        }
    }

    #[test]
    fn saved_server_hides_tunnel_identity_and_requires_matching_settings() {
        let dir = TestDir::new();
        let secrets = MemStore::default();
        assert!(saved_server_at(&dir.0, &secrets).is_none());
        store::save(&dir.0, &secrets, &saved_tunnel()).unwrap();
        assert!(saved_server_at(&dir.0, &secrets).is_none());
        fs::write(dir.0.join("tunnel.json"), "not json").unwrap();
        assert!(saved_server_at(&dir.0, &secrets).is_none());
        let other = TunnelSettings {
            host: "host-b.example".to_owned(),
            ..settings()
        };
        tunnel_settings::save(&dir.0, &other).unwrap();
        assert!(saved_server_at(&dir.0, &secrets).is_none());
        tunnel_settings::save(&dir.0, &settings()).unwrap();
        let saved = saved_server_at(&dir.0, &secrets).unwrap();
        assert_eq!(saved.server, "");
        assert_eq!(saved.tunnel, Some(settings()));
    }

    #[test]
    fn saved_server_keeps_direct_mode_with_or_without_stale_tunnel_settings() {
        let dir = TestDir::new();
        let secrets = MemStore::default();
        let direct = Saved {
            server: normalize_server_url("https://direct.example:3443").unwrap(),
            token: "direct-secret".to_owned(),
        };
        store::save(&dir.0, &secrets, &direct).unwrap();
        for stale_tunnel in [false, true] {
            if stale_tunnel {
                tunnel_settings::save(&dir.0, &settings()).unwrap();
            }
            let saved = saved_server_at(&dir.0, &secrets).unwrap();
            assert_eq!(saved.server, "https://direct.example:3443/");
            assert_eq!(saved.tunnel, None);
        }
    }

    #[test]
    fn failed_tunnel_commit_with_failed_secret_clear_leaves_nothing_loadable() {
        struct FailingClear(MemStore);

        impl SecretStore for FailingClear {
            fn get(&self) -> Option<String> {
                self.0.get()
            }

            fn set(&self, value: &str) -> Result<(), String> {
                self.0.set(value)
            }

            fn clear(&self) -> Result<(), String> {
                Err("secret clear failed".to_owned())
            }
        }

        for previously_saved in [false, true] {
            let dir = TestDir::new();
            let secrets = FailingClear(MemStore::default());
            if previously_saved {
                commit_saved(&dir.0, &secrets, &saved_tunnel(), Some(&settings())).unwrap();
            }
            fs::create_dir(dir.0.join("tunnel.json.tmp")).unwrap();
            let original_error = tunnel_settings::save(&dir.0, &settings()).unwrap_err();
            assert_eq!(
                commit_saved(&dir.0, &secrets, &saved_tunnel(), Some(&settings())),
                Err(original_error),
            );
            assert!(secrets.get().is_some(), "the keychain clear really failed");
            assert_eq!(store::load(&dir.0, &secrets), None);
            assert!(!dir.0.join("server.json").exists());
            assert!(!dir.0.join("tunnel.json").exists());
        }
    }

    #[test]
    fn replacement_cancels_only_the_previous_attempt() {
        let attempts = ConnectionAttempts::default();
        let first = begin_connection(&attempts);
        let second = begin_connection(&attempts);
        assert!(first.0.lock().unwrap().cancelled);
        assert!(!second.0.lock().unwrap().cancelled);
        drop(first);
        assert!(!second.0.lock().unwrap().cancelled);
    }

    #[test]
    fn failed_attempt_cancels_even_a_queued_startup() {
        let attempts = ConnectionAttempts::default();
        let pending = begin_connection(&attempts);
        // The blocking task can still own this clone after the command returns.
        let queued = pending.0.clone();
        drop(pending);
        assert!(queued.lock().unwrap().cancelled);
    }

    #[test]
    fn tunnel_identity_binds_every_destination_field() {
        let settings = settings();
        let identity = tunnel_saved_identity(&settings);
        assert_eq!(identity, tunnel_saved_identity(&settings));
        assert_eq!(
            identity,
            tunnel_saved_identity(&TunnelSettings {
                host: "HOST-A.EXAMPLE".to_owned(),
                ..settings.clone()
            })
        );
        for other in [
            TunnelSettings {
                host: "host-b.example".to_owned(),
                ..settings.clone()
            },
            TunnelSettings {
                user: "bob".to_owned(),
                ..settings.clone()
            },
            TunnelSettings {
                ssh_port: 2222,
                ..settings.clone()
            },
            TunnelSettings {
                remote_port: 4000,
                ..settings.clone()
            },
        ] {
            assert_ne!(identity, tunnel_saved_identity(&other));
        }
        assert_eq!(normalize_server_url(identity.as_str()).unwrap(), identity);
        assert_ne!(
            identity,
            normalize_server_url("http://127.0.0.1:3000").unwrap()
        );
    }

    #[test]
    fn saved_tunnel_token_survives_origin_only_persistence() {
        let dir = TestDir::new();
        let secrets = MemStore::default();
        // HTTP's default port is removed by URL normalization too.
        for remote_port in [80, 3000] {
            let settings = TunnelSettings {
                remote_port,
                ..settings()
            };
            let saved = Saved {
                server: tunnel_saved_identity(&settings),
                ..saved_tunnel()
            };
            commit_saved(&dir.0, &secrets, &saved, Some(&settings)).unwrap();
            let loaded = store::load(&dir.0, &secrets).unwrap();
            assert_eq!(loaded, saved);
            assert_eq!(
                loaded.server,
                tunnel_saved_identity(&tunnel_settings::load(&dir.0).unwrap())
            );
        }
    }

    #[test]
    fn saved_token_never_crosses_tunnel_destinations_or_direct_mode() {
        let saved = saved_tunnel();
        assert_eq!(
            saved_token_for(
                &tunnel_saved_identity(&settings()),
                Some(&settings()),
                Some(saved.clone())
            ),
            "saved-secret"
        );
        let other = TunnelSettings {
            host: "host-b.example".to_owned(),
            ..settings()
        };
        assert_eq!(
            saved_token_for(
                &tunnel_saved_identity(&other),
                Some(&other),
                Some(saved.clone())
            ),
            ""
        );
        let direct = normalize_server_url("http://127.0.0.1:3000").unwrap();
        assert_eq!(saved_token_for(&direct, None, Some(saved.clone())), "");
        assert_eq!(
            saved_token_for(
                &saved.server,
                Some(&settings()),
                Some(Saved {
                    server: direct,
                    token: "direct-secret".to_owned(),
                })
            ),
            ""
        );
    }

    #[test]
    fn failed_tunnel_commit_rolls_back_credentials_and_route() {
        for previously_saved in [false, true] {
            let dir = TestDir::new();
            let secrets = MemStore::default();
            if previously_saved {
                commit_saved(&dir.0, &secrets, &saved_tunnel(), Some(&settings())).unwrap();
            }
            fs::create_dir(dir.0.join("tunnel.json.tmp")).unwrap();
            let error =
                commit_saved(&dir.0, &secrets, &saved_tunnel(), Some(&settings())).unwrap_err();
            assert_eq!(
                error,
                tunnel_settings::save(&dir.0, &settings()).unwrap_err()
            );
            assert_eq!(secrets.get(), None);
            assert!(!dir.0.join("server.json").exists());
            assert!(!dir.0.join("tunnel.json").exists());
        }
    }

    #[test]
    fn failed_credential_commit_also_clears_the_old_route() {
        let dir = TestDir::new();
        let secrets = MemStore::default();
        tunnel_settings::save(&dir.0, &settings()).unwrap();
        fs::create_dir(dir.0.join("server.json.tmp")).unwrap();
        assert!(commit_saved(&dir.0, &secrets, &saved_tunnel(), Some(&settings())).is_err());
        assert_eq!(secrets.get(), None);
        assert!(!dir.0.join("server.json").exists());
        assert!(!dir.0.join("tunnel.json").exists());
    }

    #[test]
    fn direct_commit_clears_the_previous_tunnel_route() {
        let dir = TestDir::new();
        let secrets = MemStore::default();
        commit_saved(&dir.0, &secrets, &saved_tunnel(), Some(&settings())).unwrap();
        let direct = Saved {
            server: normalize_server_url("http://127.0.0.1:3000").unwrap(),
            token: "direct-secret".to_owned(),
        };
        commit_saved(&dir.0, &secrets, &direct, None).unwrap();
        assert_eq!(store::load(&dir.0, &secrets), Some(direct));
        assert!(!dir.0.join("tunnel.json").exists());
    }

    #[test]
    fn failed_direct_commit_rolls_back_credentials() {
        let dir = TestDir::new();
        let secrets = MemStore::default();
        fs::create_dir(dir.0.join("tunnel.json")).unwrap();
        let direct = Saved {
            server: normalize_server_url("http://127.0.0.1:3000").unwrap(),
            token: "direct-secret".to_owned(),
        };
        assert!(commit_saved(&dir.0, &secrets, &direct, None).is_err());
        assert_eq!(secrets.get(), None);
        assert!(!dir.0.join("server.json").exists());
    }

    #[test]
    fn forget_attempts_both_clears_and_returns_the_first_error() {
        struct FailingClear<'a>(&'a std::path::Path);

        impl SecretStore for FailingClear<'_> {
            fn get(&self) -> Option<String> {
                unreachable!()
            }

            fn set(&self, _: &str) -> Result<(), String> {
                unreachable!()
            }

            fn clear(&self) -> Result<(), String> {
                assert!(
                    self.0.join("tunnel.json").exists(),
                    "secret must clear first"
                );
                Err("secret clear failed".to_owned())
            }
        }

        let dir = TestDir::new();
        tunnel_settings::save(&dir.0, &settings()).unwrap();
        assert_eq!(
            forget_saved_at(&dir.0, &FailingClear(&dir.0)),
            Err("secret clear failed".to_owned())
        );
        assert!(!dir.0.join("tunnel.json").exists());
        // If both clears fail, the secret error still takes precedence.
        fs::create_dir(dir.0.join("tunnel.json")).unwrap();
        assert_eq!(
            forget_saved_at(&dir.0, &FailingClear(&dir.0)),
            Err("secret clear failed".to_owned())
        );
    }

    #[test]
    fn forget_clears_credentials_even_when_route_removal_fails() {
        let dir = TestDir::new();
        let secrets = MemStore::default();
        store::save(&dir.0, &secrets, &saved_tunnel()).unwrap();
        fs::create_dir(dir.0.join("tunnel.json")).unwrap();
        assert!(forget_saved_at(&dir.0, &secrets).is_err());
        assert_eq!(secrets.get(), None);
        assert!(!dir.0.join("server.json").exists());
    }

    #[test]
    fn open_server_gets_no_token_in_url() {
        let server = normalize_server_url("https://h:3443/path?token=old#fragment").unwrap();
        let saved = Saved {
            server: server.clone(),
            token: "saved-secret".to_owned(),
        };
        for token in [
            "supplied-secret".to_owned(),
            saved_token_for(&server, None, Some(saved)),
        ] {
            let url = dashboard_url(&server, &token, ProbeOutcome::Open);
            assert_eq!(url.as_str(), "https://h:3443/");
            assert_eq!(url.query(), None);
        }
    }

    #[test]
    fn authenticated_server_gets_launch_url() {
        let server = normalize_server_url("https://h:3443/").unwrap();
        assert_eq!(
            dashboard_url(&server, "a b&c", ProbeOutcome::Authenticated).as_str(),
            "https://h:3443/?token=a+b%26c"
        );
    }

    #[test]
    fn saved_token_is_only_used_for_its_server() {
        let server = normalize_server_url("http://saved:3000").unwrap();
        let saved = Saved {
            server: server.clone(),
            token: "secret".to_owned(),
        };
        assert_eq!(
            saved_token_for(&server, None, Some(saved.clone())),
            "secret"
        );
        for address in [
            "http://other:3000",
            "https://saved:3000",
            "http://saved:4000",
        ] {
            let other = normalize_server_url(address).unwrap();
            assert_eq!(saved_token_for(&other, None, Some(saved.clone())), "");
        }
    }

    #[test]
    fn missing_saved_connection_uses_an_empty_token() {
        let server = normalize_server_url("http://saved:3000").unwrap();
        assert_eq!(saved_token_for(&server, None, None), "");
    }
}
