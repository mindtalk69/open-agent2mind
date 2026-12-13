//! Non-secret SSH tunnel settings for the desktop shell.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::tunnel::TunnelConfig;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TunnelSettings {
    pub host: String,
    pub user: String,
    pub key_path: Option<PathBuf>,
    pub remote_port: u16,
    pub ssh_port: u16,
}

pub fn load(dir: &Path) -> Option<TunnelSettings> {
    let contents = fs::read(dir.join("tunnel.json")).ok()?;
    serde_json::from_slice(&contents).ok()
}

pub fn save(dir: &Path, settings: &TunnelSettings) -> Result<(), String> {
    let contents = serde_json::to_vec(settings).map_err(|error| error.to_string())?;
    fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let temporary = dir.join("tunnel.json.tmp");
    fs::write(&temporary, contents).map_err(|error| error.to_string())?;
    fs::rename(&temporary, dir.join("tunnel.json")).map_err(|error| error.to_string())
}

pub fn forget(dir: &Path) -> Result<(), String> {
    match fs::remove_file(dir.join("tunnel.json")) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

impl From<&TunnelSettings> for TunnelConfig {
    fn from(settings: &TunnelSettings) -> Self {
        Self {
            host: settings.host.clone(),
            user: settings.user.clone(),
            key_path: settings.key_path.clone(),
            remote_port: settings.remote_port,
            ssh_port: settings.ssh_port,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "a2m-tunnel-settings-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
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
            host: "server.example.com".to_owned(),
            user: "alice".to_owned(),
            key_path: Some(PathBuf::from("keys/my identity")),
            remote_port: 3000,
            ssh_port: 2222,
        }
    }

    #[test]
    fn round_trip_and_forget() {
        let dir = TestDir::new();
        for key_path in [settings().key_path, None] {
            let settings = TunnelSettings {
                key_path,
                ..settings()
            };
            save(&dir.0, &settings).unwrap();
            assert_eq!(load(&dir.0), Some(settings));
            let json: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.0.join("tunnel.json")).unwrap()).unwrap();
            assert_eq!(json.as_object().unwrap().len(), 5);
            assert!(json.get("token").is_none());
        }
        forget(&dir.0).unwrap();
        assert!(!dir.0.join("tunnel.json").exists());
        assert_eq!(load(&dir.0), None);
        forget(&dir.0).unwrap();
    }

    #[test]
    fn missing_file() {
        let dir = TestDir::new();
        assert_eq!(load(&dir.0), None);
        assert!(forget(&dir.0).is_ok());
    }

    #[test]
    fn corrupt_file_returns_none() {
        let dir = TestDir::new();
        fs::create_dir_all(&dir.0).unwrap();
        for contents in ["not json", r#"{"host":"server"}"#] {
            fs::write(dir.0.join("tunnel.json"), contents).unwrap();
            assert_eq!(load(&dir.0), None);
        }
    }

    #[test]
    fn config_preserves_all_fields() {
        let settings = settings();
        let config = TunnelConfig::from(&settings);
        assert_eq!(config.host, "server.example.com");
        assert_eq!(config.user, "alice");
        assert_eq!(config.key_path, Some(PathBuf::from("keys/my identity")));
        assert_eq!(config.remote_port, 3000);
        assert_eq!(config.ssh_port, 2222);
        assert!(
            TunnelConfig::from(&TunnelSettings {
                key_path: None,
                ..settings
            })
            .key_path
            .is_none()
        );
    }
}
