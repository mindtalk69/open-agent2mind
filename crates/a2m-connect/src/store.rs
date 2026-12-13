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
    fn clear(&self) -> Result<(), String>;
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

    fn clear(&self) -> Result<(), String> {
        match Self::entry().and_then(|entry| entry.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("Could not remove the token from the OS keychain".to_owned()),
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

    fn clear(&self) -> Result<(), String> {
        if let Ok(mut secret) = self.0.lock() {
            *secret = None;
        }
        Ok(())
    }
}

pub const SERVER_FILE: &str = "server.json";

// Deliberately separate from Saved so a token cannot be serialized to disk.
#[derive(Serialize, Deserialize)]
struct ServerFile {
    server: String,
}

#[derive(Serialize, Deserialize)]
struct BoundToken {
    server: String,
    token: String,
}

pub fn config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("open-agent2mind"))
}

pub fn load(dir: &Path, secrets: &dyn SecretStore) -> Option<Saved> {
    let contents = fs::read(dir.join(SERVER_FILE)).ok()?;
    let settings: ServerFile = serde_json::from_slice(&contents).ok()?;
    let server = normalize_server_url(&settings.server).ok()?;
    let token = secrets
        .get()
        .and_then(|value| serde_json::from_str::<BoundToken>(&value).ok())
        .filter(|bound| bound.server == server.origin().ascii_serialization())
        .map(|bound| bound.token)
        .unwrap_or_default();
    Some(Saved { server, token })
}

pub fn save(dir: &Path, secrets: &dyn SecretStore, s: &Saved) -> Result<(), String> {
    let server = normalize_server_url(s.server.as_str()).map_err(|error| error.to_string())?;
    let settings = ServerFile {
        server: server.origin().ascii_serialization(),
    };
    let contents = serde_json::to_vec(&settings).map_err(|error| error.to_string())?;

    // Update the bound secret first: a failed keychain operation must leave the
    // previous server file intact. A later file failure leaves a mismatched
    // binding, which load rejects rather than returning another server's token.
    if s.token.is_empty() {
        secrets.clear()?;
    } else {
        let bound = BoundToken {
            server: settings.server,
            token: s.token.clone(),
        };
        let value = serde_json::to_string(&bound)
            .map_err(|_| "Could not encode the token for the OS keychain".to_owned())?;
        secrets.set(&value)?;
    }

    fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let temporary = dir.join("server.json.tmp");
    fs::write(&temporary, contents).map_err(|error| error.to_string())?;
    fs::rename(&temporary, dir.join(SERVER_FILE)).map_err(|error| error.to_string())?;

    Ok(())
}

pub fn forget(dir: &Path, secrets: &dyn SecretStore) -> Result<(), String> {
    let secret_result = secrets.clear();
    // Without the server identity, a token left in the keychain is inert.
    let server_result = match fs::remove_file(dir.join(SERVER_FILE)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    };
    secret_result.and(server_result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_secret_clear_still_removes_server_file() {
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

        let dir = tempfile::tempdir().unwrap();
        let secrets = FailingClear(MemStore::default());
        save(
            dir.path(),
            &secrets,
            &Saved {
                server: Url::parse("https://direct.example/").unwrap(),
                token: "saved-secret".to_owned(),
            },
        )
        .unwrap();
        assert_eq!(
            forget(dir.path(), &secrets),
            Err("secret clear failed".to_owned()),
        );
        assert!(!dir.path().join(SERVER_FILE).exists());
        assert_eq!(load(dir.path(), &secrets), None);
        assert!(secrets.get().is_some());

        // Even if removing server.json fails too, return the first error.
        fs::create_dir(dir.path().join(SERVER_FILE)).unwrap();
        assert_eq!(
            forget(dir.path(), &secrets),
            Err("secret clear failed".to_owned()),
        );
    }
}
