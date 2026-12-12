//! open-agent2mind desktop shell: a local connect page, then the agent2mind dashboard served by the server.

use std::sync::Mutex;

use a2m_connect::{
    connect::{launch_url, normalize_server_url, probe},
    store::{self, KeyringStore, Saved},
};
use tauri::{
    Manager, WebviewWindow,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
};

const NO_CONFIG_DIR: &str = "No config directory on this system";
const MAIN_WINDOW: &str = "main";
const CHANGE_SERVER_ID: &str = "change-server";
const FORGET_TOKEN_ID: &str = "forget-saved-token";

/// The bundled connect page URL, captured at setup before any navigation away.
struct ConnectPageUrl(Mutex<Option<String>>);

fn config_dir_or_err() -> Result<std::path::PathBuf, String> {
    store::config_dir().ok_or_else(|| NO_CONFIG_DIR.to_owned())
}

fn load_saved() -> Option<Saved> {
    let dir = store::config_dir()?;
    store::load(&dir, &KeyringStore)
}

fn forget_saved_inner() -> Result<(), String> {
    let dir = config_dir_or_err()?;
    store::forget(&dir, &KeyringStore);
    Ok(())
}

/// The saved server URL only. The token stays in the OS keychain and is never exposed.
#[tauri::command]
fn saved_server() -> Option<String> {
    load_saved().map(|saved| saved.server.to_string())
}

#[tauri::command]
async fn connect(
    window: WebviewWindow,
    server: String,
    token: String,
    remember: bool,
) -> Result<(), String> {
    let server_url = normalize_server_url(&server).map_err(|error| error.to_string())?;
    // An empty token means "use the saved one": the connect page sends an empty
    // token on auto-connect and the keychain supplies the secret on this side.
    let effective_token = if token.is_empty() {
        load_saved().map(|saved| saved.token).unwrap_or_default()
    } else {
        token
    };
    probe(&server_url, &effective_token)
        .await
        .map_err(|error| error.to_string())?;
    if remember {
        let dir = config_dir_or_err()?;
        store::save(
            &dir,
            &KeyringStore,
            &Saved {
                server: server_url.clone(),
                token: effective_token.clone(),
            },
        )?;
    } else {
        // Without `remember` there must be nothing to auto-connect with next launch.
        if let Some(dir) = store::config_dir() {
            store::forget(&dir, &KeyringStore);
        }
    }
    let url = launch_url(&server_url, &effective_token);
    window.navigate(url).map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
fn forget_saved() -> Result<(), String> {
    forget_saved_inner()
}

/// Navigate the main window back to the bundled connect page.
/// `manual` appends `?manual=1` so the page does not auto-connect again.
fn show_connect_page(app: &tauri::AppHandle, manual: bool) {
    let initial = app
        .try_state::<ConnectPageUrl>()
        .and_then(|state| state.0.lock().ok().and_then(|slot| slot.clone()));
    let mut url = match initial.and_then(|raw| raw.parse::<url::Url>().ok()) {
        Some(url) => url,
        None => return,
    };
    if manual {
        url.set_query(Some("manual=1"));
    } else {
        url.set_query(None);
    }
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.navigate(url);
    }
}

/// Start the app with the `main` window on the bundled connect page.
pub fn run() {
    if let Err(error) = tauri::Builder::default()
        .manage(ConnectPageUrl(Mutex::new(None)))
        .menu(|app| {
            let change_server = MenuItem::with_id(
                app,
                CHANGE_SERVER_ID,
                "Change server",
                true,
                None::<&str>,
            )?;
            let forget_token = MenuItem::with_id(
                app,
                FORGET_TOKEN_ID,
                "Forget saved token",
                true,
                None::<&str>,
            )?;
            let server =
                Submenu::with_items(app, "Server", true, &[&change_server, &forget_token])?;
            let edit = Submenu::with_items(
                app,
                "Edit",
                true,
                &[
                    &PredefinedMenuItem::undo(app, None)?,
                    &PredefinedMenuItem::redo(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::cut(app, None)?,
                    &PredefinedMenuItem::copy(app, None)?,
                    &PredefinedMenuItem::paste(app, None)?,
                    &PredefinedMenuItem::select_all(app, None)?,
                ],
            )?;
            Menu::with_items(app, &[&server, &edit])
        })
        .on_menu_event(|app, event| {
            if event.id() == CHANGE_SERVER_ID {
                show_connect_page(app, true);
            } else if event.id() == FORGET_TOKEN_ID {
                let _ = forget_saved_inner();
                show_connect_page(app, true);
            }
        })
        .setup(|app| {
            // Remember the bundled page URL now: after navigating to the
            // dashboard the window URL is remote and no longer usable here.
            if let Some(main) = app.get_webview_window(MAIN_WINDOW) {
                if let Ok(url) = main.url() {
                    if let Some(state) = app.try_state::<ConnectPageUrl>() {
                        if let Ok(mut slot) = state.0.lock() {
                            *slot = Some(url.to_string());
                        }
                    }
                }
            }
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
