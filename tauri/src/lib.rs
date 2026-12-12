//! open-agent2mind desktop shell: a local connect page, then the agent2mind dashboard served by the server.

use a2m_connect::{
    connect::{ConnectError, ProbeOutcome, launch_url, normalize_server_url, probe},
    store::{self, KeyringStore, Saved},
};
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
    store::forget(&dir, &KeyringStore)
}

fn dashboard_url(server: &url::Url, token: &str, outcome: ProbeOutcome) -> url::Url {
    match outcome {
        ProbeOutcome::Authenticated => launch_url(server, token),
        ProbeOutcome::Open => launch_url(server, ""),
    }
}

/// The saved server URL only. The token stays in the OS keychain and is never exposed.
#[tauri::command]
fn saved_server() -> Result<Option<String>, String> {
    let dir = config_dir_or_err()?;
    Ok(store::load(&dir, &KeyringStore).map(|saved| saved.server.to_string()))
}

#[tauri::command]
async fn connect(
    window: WebviewWindow,
    server: String,
    token: String,
    remember: bool,
) -> Result<(), String> {
    let server_url = normalize_server_url(&server).map_err(|error| error.to_string())?;
    let dir = if remember {
        Some(config_dir_or_err()?)
    } else {
        store::config_dir()
    };
    // An empty token means "use the saved one": the connect page sends an empty
    // token on auto-connect and the keychain supplies the secret on this side.
    let effective_token = if token.is_empty() {
        saved_token_for(
            &server_url,
            dir.as_deref()
                .and_then(|dir| store::load(dir, &KeyringStore)),
        )
    } else {
        token
    };
    let outcome = probe(&server_url, &effective_token)
        .await
        .map_err(|error| error.to_string())?;
    if let Some(dir) = dir {
        if remember {
            store::save(
                &dir,
                &KeyringStore,
                &Saved {
                    server: server_url.clone(),
                    token: match outcome {
                        ProbeOutcome::Authenticated => effective_token.clone(),
                        ProbeOutcome::Open => String::new(),
                    },
                },
            )?;
        } else {
            // Without `remember` there must be nothing to auto-connect with next launch.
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
    Ok(())
}

#[tauri::command]
fn forget_saved() -> Result<(), String> {
    forget_saved_inner()
}

/// Navigate the main window back to the bundled connect page.
/// `?manual=1` prevents another automatic connection.
fn show_connect_page(app: &tauri::AppHandle) -> Result<(), String> {
    let mut url = app.state::<ConnectPageUrl>().0.clone();
    url.set_query(Some("manual=1"));
    let window = app
        .get_webview_window(MAIN_WINDOW)
        .ok_or_else(|| "The main window is unavailable".to_owned())?;
    window.navigate(url).map_err(|error| error.to_string())
}

/// Start the app with the `main` window on the bundled connect page.
pub fn run() {
    if let Err(error) = tauri::Builder::default()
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
        .run(tauri::generate_context!())
    {
        eprintln!("open-agent2mind failed to start: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
