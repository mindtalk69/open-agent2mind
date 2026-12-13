//! open-agent2mind desktop shell: a local connect page, then the agent2mind dashboard served by the server.

use a2m_connect::{
    connect::{ConnectError, ProbeOutcome, launch_url, normalize_server_url, probe},
    store::{self, KeyringStore, Saved},
    tunnel::{self, Tunnel, TunnelConfig},
    tunnel_settings::{self, TunnelSettings},
};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{
    Manager, WebviewWindow,
    menu::{Menu, MenuItem, Submenu},
};

const NO_CONFIG_DIR: &str = "No config directory on this system";
const MAIN_WINDOW: &str = "main";
const CHANGE_SERVER_ID: &str = "change-server";
const FORGET_TOKEN_ID: &str = "forget-saved-token";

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

fn disconnect(app: &tauri::AppHandle) {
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
    *app.state::<ActiveTunnel>()
        .0
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;
}

fn tunnel_saved_identity(remote_port: u16) -> url::Url {
    url::Url::parse(&format!("http://127.0.0.1:{remote_port}")).expect("valid loopback URL")
}

fn config_dir_or_err() -> Result<std::path::PathBuf, String> {
    store::config_dir().ok_or_else(|| NO_CONFIG_DIR.to_owned())
}

fn saved_token_for(server: &url::Url, saved: Option<Saved>) -> String {
    saved
        .filter(|saved| saved.server == *server)
        .map(|saved| saved.token)
        .unwrap_or_default()
}

fn forget_saved_inner() -> Result<(), String> {
    let dir = config_dir_or_err()?;
    // Clear the non-secret settings even if the keychain is unavailable.
    let tunnel_result = tunnel_settings::forget(&dir);
    store::forget(&dir, &KeyringStore)?;
    tunnel_result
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
    Ok(store::load(&dir, &KeyringStore).map(|saved| SavedServer {
        tunnel: tunnel_settings::load(&dir)
            .filter(|settings| saved.server == tunnel_saved_identity(settings.remote_port)),
        server: saved.server.to_string(),
    }))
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
            tunnel_saved_identity(local_port),
            tunnel_saved_identity(settings.remote_port),
        )
    } else {
        let server = normalize_server_url(&server).map_err(|error| error.to_string())?;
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
            store::save(
                &dir,
                &KeyringStore,
                &Saved {
                    server: saved_identity,
                    token: match outcome {
                        ProbeOutcome::Authenticated => effective_token.clone(),
                        ProbeOutcome::Open => String::new(),
                    },
                },
            )?;
            if let Some(settings) = &tunnel {
                tunnel_settings::save(&dir, settings)?;
            } else {
                tunnel_settings::forget(&dir)?;
            }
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
    // Native navigation errors may include the token-bearing URL. Never expose them.
    main.navigate(url).map_err(|_| {
        ConnectError::Unreachable("Could not open the server in the main window".to_owned())
            .to_string()
    })?;
    *window
        .state::<ActiveTunnel>()
        .0
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = candidate.tunnel.take();
    Ok(())
}

#[tauri::command]
fn forget_saved() -> Result<(), String> {
    forget_saved_inner()
}

/// Navigate the main window back to the bundled connect page.
/// `?manual=1` prevents another automatic connection.
fn show_connect_page(app: &tauri::AppHandle) -> Result<(), String> {
    disconnect(app);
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

/// Start the app with the `main` window on the bundled connect page.
pub fn run() {
    let app = tauri::Builder::default()
        .manage(ActiveTunnel::default())
        .manage(ConnectionAttempts::default())
        .menu(|app| {
            let change_server =
                MenuItem::with_id(app, CHANGE_SERVER_ID, "Change server", true, None::<&str>)?;
            let forget_token = MenuItem::with_id(
                app,
                FORGET_TOKEN_ID,
                "Forget saved token",
                true,
                None::<&str>,
            )?;
            let server =
                Submenu::with_items(app, "Server", true, &[&change_server, &forget_token])?;
            let menu = Menu::default(app)?;
            menu.append(&server)?;
            Ok(menu)
        })
        .on_menu_event(|app, event| {
            if event.id() == CHANGE_SERVER_ID {
                if let Err(error) = show_connect_page(app) {
                    eprintln!("Could not change server: {error}");
                }
            } else if event.id() == FORGET_TOKEN_ID {
                disconnect(app);
                if let Err(error) = forget_saved_inner() {
                    eprintln!("Could not forget saved token: {error}");
                }
                if let Err(error) = show_connect_page(app) {
                    eprintln!("Could not change server: {error}");
                }
            }
        })
        .setup(|app| {
            // Remember the bundled page URL now: after navigating to the
            // dashboard the window URL is remote and no longer usable here.
            let main = app
                .get_webview_window(MAIN_WINDOW)
                .ok_or_else(|| std::io::Error::other("The main window is unavailable"))?;
            app.manage(ConnectPageUrl(main.url()?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            saved_server,
            connect,
            forget_saved
        ])
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                disconnect(app);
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
    fn tunnel_identity_uses_remote_port_for_saved_token() {
        let identity = tunnel_saved_identity(3000);
        assert_eq!(identity.as_str(), "http://127.0.0.1:3000/");
        let saved = Saved {
            server: identity.clone(),
            token: "saved-secret".to_owned(),
        };
        assert_eq!(
            saved_token_for(&tunnel_saved_identity(3000), Some(saved.clone())),
            "saved-secret"
        );
        assert_eq!(
            saved_token_for(&tunnel_saved_identity(4000), Some(saved)),
            ""
        );
        assert_eq!(tunnel_saved_identity(80).as_str(), "http://127.0.0.1/");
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
            saved_token_for(&server, Some(saved)),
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
        assert_eq!(saved_token_for(&server, Some(saved.clone())), "secret");
        for address in [
            "http://other:3000",
            "https://saved:3000",
            "http://saved:4000",
        ] {
            let other = normalize_server_url(address).unwrap();
            assert_eq!(saved_token_for(&other, Some(saved.clone())), "");
        }
    }

    #[test]
    fn missing_saved_connection_uses_an_empty_token() {
        let server = normalize_server_url("http://saved:3000").unwrap();
        assert_eq!(saved_token_for(&server, None), "");
    }
}
