//! Save the server origin in a config file and keep its token in the OS keychain.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::connect::normalize_server_url;

#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub server: Url,
    pub token: String,
}

pub trait SecretStore {
    fn get(&self) -> Option<String>;
    fn set(&self, token: &str) -> Result<(), String>;
    fn clear(&self);
}

pub struct KeyringStore;

impl KeyringStore {
    fn entry() -> keyring::Result<keyring::Entry> {
        keyring::Entry::new("open-agent2mind", "server-token")
    }
}

impl SecretStore for KeyringStore {
    fn get(&self) -> Option<String> {
        Self::entry().ok()?.get_password().ok()
    }

    fn set(&self, token: &str) -> Result<(), String> {
        Self::entry()
            .and_then(|entry| entry.set_password(token))
            // Backend diagnostics may contain secret data; never forward them.
            .map_err(|_| "Could not save the token in the OS keychain".to_owned())
    }

    fn clear(&self) {
        if let Ok(entry) = Self::entry() {
            let _ = entry.delete_credential();
        }
    }
}

#[derive(Default)]
pub struct MemStore(Mutex<Option<String>>);

impl SecretStore for MemStore {
    fn get(&self) -> Option<String> {
        self.0.lock().ok()?.clone()
    }

    fn set(&self, token: &str) -> Result<(), String> {
        let mut secret = self
            .0
            .lock()
            .map_err(|_| "Could not lock the secret store".to_owned())?;
        *secret = Some(token.to_owned());
        Ok(())
    }

    fn clear(&self) {
        if let Ok(mut secret) = self.0.lock() {
            *secret = None;
        }
    }
}

pub const SERVER_FILE: &str = "server.json";

// Deliberately separate from Saved so a token cannot be serialized to disk.
#[derive(Serialize, Deserialize)]
struct ServerFile {
    server: String,
}

pub fn config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("open-agent2mind"))
}

pub fn load(dir: &Path, secrets: &dyn SecretStore) -> Option<Saved> {
    let contents = fs::read(dir.join(SERVER_FILE)).ok()?;
    let settings: ServerFile = serde_json::from_slice(&contents).ok()?;
    let server = normalize_server_url(&settings.server).ok()?;
    Some(Saved {
        server,
        token: secrets.get().unwrap_or_default(),
    })
}

pub fn save(dir: &Path, secrets: &dyn SecretStore, s: &Saved) -> Result<(), String> {
    let server = normalize_server_url(s.server.as_str()).map_err(|error| error.to_string())?;
    let settings = ServerFile {
        server: server.origin().ascii_serialization(),
    };
    let contents = serde_json::to_vec(&settings).map_err(|error| error.to_string())?;
    fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let temporary = dir.join("server.json.tmp");
    fs::write(&temporary, contents).map_err(|error| error.to_string())?;
    fs::rename(&temporary, dir.join(SERVER_FILE)).map_err(|error| error.to_string())?;

    if s.token.is_empty() {
        secrets.clear();
        Ok(())
    } else {
        secrets.set(&s.token)
    }
}

pub fn forget(dir: &Path, secrets: &dyn SecretStore) {
    let _ = fs::remove_file(dir.join(SERVER_FILE));
    secrets.clear();
}
