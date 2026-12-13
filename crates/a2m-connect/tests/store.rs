use std::fs;

use a2m_connect::store::{MemStore, SERVER_FILE, Saved, SecretStore, forget, load, save};
use tempfile::tempdir;
use url::Url;

#[derive(Default)]
struct FailingStore {
    inner: MemStore,
    fail_set: bool,
    fail_clear: bool,
}

impl SecretStore for FailingStore {
    fn get(&self) -> Option<String> {
        self.inner.get()
    }

    fn set(&self, value: &str) -> Result<(), String> {
        if self.fail_set {
            Err("Could not save the token in the OS keychain".to_owned())
        } else {
            self.inner.set(value)
        }
    }

    fn clear(&self) -> Result<(), String> {
        if self.fail_clear {
            Err("Could not remove the token from the OS keychain".to_owned())
        } else {
            self.inner.clear()
        }
    }
}

#[test]
fn save_then_load_round_trips() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();
    let saved = Saved {
        server: Url::parse("https://h:3443/").unwrap(),
        token: "sekret".to_owned(),
    };

    save(dir.path(), &secrets, &saved).unwrap();

    assert_eq!(load(dir.path(), &secrets), Some(saved));
    assert!(!dir.path().join("server.json.tmp").exists());

    // Loading an edited settings file uses the same normalization as connecting.
    fs::write(
        dir.path().join(SERVER_FILE),
        r#"{"server":"https://user:password@h:3443/path?token=old#fragment"}"#,
    )
    .unwrap();
    let loaded = load(dir.path(), &secrets).unwrap();
    assert_eq!(loaded.server.as_str(), "https://h:3443/");
    assert_eq!(loaded.token, "sekret");
}

#[test]
fn load_returns_none_when_nothing_saved() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();
    secrets.set("orphaned-secret").unwrap();

    assert_eq!(load(dir.path(), &secrets), None);
}

#[test]
fn load_ignores_corrupt_server_json() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();

    for contents in ["not json", "{", "{}", r#"{"server":null}"#] {
        fs::write(dir.path().join(SERVER_FILE), contents).unwrap();
        assert_eq!(load(dir.path(), &secrets), None);
    }
}

#[test]
fn load_ignores_an_invalid_server_value() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join(SERVER_FILE), r#"{"server":"ftp://x"}"#).unwrap();

    assert_eq!(load(dir.path(), &MemStore::default()), None);
}

#[test]
fn server_json_never_contains_token() {
    let dir = tempdir().unwrap();
    let saved = Saved {
        server: Url::parse("https://user:sekret@h/path?token=sekret#sekret").unwrap(),
        token: "sekret".to_owned(),
    };

    save(dir.path(), &MemStore::default(), &saved).unwrap();

    let text = fs::read_to_string(dir.path().join(SERVER_FILE)).unwrap();
    assert!(!text.contains("sekret"));
    assert_eq!(text, r#"{"server":"https://h"}"#);
}

#[test]
fn server_json_has_exact_shape() {
    let dir = tempdir().unwrap();
    let saved = Saved {
        server: Url::parse("https://h:3443/").unwrap(),
        token: "sekret".to_owned(),
    };

    save(dir.path(), &MemStore::default(), &saved).unwrap();

    assert_eq!(
        fs::read_to_string(dir.path().join(SERVER_FILE)).unwrap(),
        r#"{"server":"https://h:3443"}"#
    );
}

#[test]
fn save_creates_missing_dir() {
    let root = tempdir().unwrap();
    let dir = root.path().join("nested").join("config");
    let secrets = MemStore::default();
    let saved = Saved {
        server: Url::parse("http://h:3000/").unwrap(),
        token: "sekret".to_owned(),
    };

    save(&dir, &secrets, &saved).unwrap();

    assert!(dir.join(SERVER_FILE).is_file());
    assert_eq!(load(&dir, &secrets), Some(saved));
}

#[test]
fn empty_token_clears_the_secret() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();
    let mut saved = Saved {
        server: Url::parse("https://h/").unwrap(),
        token: "old-secret".to_owned(),
    };
    save(dir.path(), &secrets, &saved).unwrap();
    assert_eq!(
        secrets.get().as_deref(),
        Some(r#"{"server":"https://h","token":"old-secret"}"#)
    );

    saved.token.clear();
    save(dir.path(), &secrets, &saved).unwrap();

    assert_eq!(secrets.get(), None);
    assert_eq!(load(dir.path(), &secrets), Some(saved));
}

#[test]
fn forget_clears_both() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();
    let saved = Saved {
        server: Url::parse("https://h/").unwrap(),
        token: "sekret".to_owned(),
    };
    save(dir.path(), &secrets, &saved).unwrap();

    forget(dir.path(), &secrets).unwrap();

    assert!(!dir.path().join(SERVER_FILE).exists());
    assert_eq!(secrets.get(), None);
    assert_eq!(load(dir.path(), &secrets), None);
}

#[test]
fn forget_is_fine_when_nothing_saved() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();

    forget(dir.path(), &secrets).unwrap();
    secrets.set("orphaned-secret").unwrap();
    forget(&dir.path().join("missing"), &secrets).unwrap();

    assert_eq!(secrets.get(), None);
    assert_eq!(load(dir.path(), &secrets), None);
}

#[test]
fn token_for_other_server_is_not_returned() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();
    let saved = Saved {
        server: Url::parse("https://a/").unwrap(),
        token: "secret-a".to_owned(),
    };
    save(dir.path(), &secrets, &saved).unwrap();
    fs::write(dir.path().join(SERVER_FILE), r#"{"server":"https://b"}"#).unwrap();

    let loaded = load(dir.path(), &secrets).unwrap();
    assert_eq!(loaded.server.as_str(), "https://b/");
    assert_eq!(loaded.token, "");
}

#[test]
fn legacy_plain_keychain_value_is_ignored() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();
    fs::write(dir.path().join(SERVER_FILE), r#"{"server":"https://h"}"#).unwrap();
    secrets.set("legacy-secret").unwrap();

    assert_eq!(load(dir.path(), &secrets).unwrap().token, "");
}

#[test]
fn failed_set_keeps_previous_server_file() {
    let dir = tempdir().unwrap();
    let mut secrets = FailingStore::default();
    let previous = Saved {
        server: Url::parse("https://a/").unwrap(),
        token: "secret-a".to_owned(),
    };
    save(dir.path(), &secrets, &previous).unwrap();
    let before = fs::read(dir.path().join(SERVER_FILE)).unwrap();
    secrets.fail_set = true;
    let replacement = Saved {
        server: Url::parse("https://b/").unwrap(),
        token: "secret-b".to_owned(),
    };

    assert!(save(dir.path(), &secrets, &replacement).is_err());
    assert_eq!(fs::read(dir.path().join(SERVER_FILE)).unwrap(), before);
    assert_eq!(load(dir.path(), &secrets), Some(previous));
}

#[test]
fn failed_clear_on_empty_token_keeps_previous_server_file() {
    let dir = tempdir().unwrap();
    let mut secrets = FailingStore::default();
    let previous = Saved {
        server: Url::parse("https://a/").unwrap(),
        token: "secret-a".to_owned(),
    };
    save(dir.path(), &secrets, &previous).unwrap();
    let before = fs::read(dir.path().join(SERVER_FILE)).unwrap();
    secrets.fail_clear = true;
    let replacement = Saved {
        server: Url::parse("https://b/").unwrap(),
        token: String::new(),
    };

    assert!(save(dir.path(), &secrets, &replacement).is_err());
    assert_eq!(fs::read(dir.path().join(SERVER_FILE)).unwrap(), before);
    assert_eq!(load(dir.path(), &secrets), Some(previous));
}

#[test]
fn forget_reports_keychain_failure() {
    let dir = tempdir().unwrap();
    let mut secrets = FailingStore::default();
    let saved = Saved {
        server: Url::parse("https://a/").unwrap(),
        token: "secret-a".to_owned(),
    };
    save(dir.path(), &secrets, &saved).unwrap();
    secrets.fail_clear = true;

    assert_eq!(
        forget(dir.path(), &secrets),
        Err("Could not remove the token from the OS keychain".to_owned())
    );
    // A failed keychain delete must still drop the server identity, so the
    // orphaned token is inert: nothing is loadable and server.json is gone.
    assert_eq!(load(dir.path(), &secrets), None);
    assert!(!dir.path().join("server.json").exists());
    assert!(secrets.get().is_some());
}

#[test]
fn failed_server_file_write_does_not_return_replacement_token() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();
    let previous = Saved {
        server: Url::parse("https://a/").unwrap(),
        token: "secret-a".to_owned(),
    };
    save(dir.path(), &secrets, &previous).unwrap();
    // A directory at the temporary file path forces the disk write to fail
    // after the replacement secret has been stored successfully.
    fs::create_dir(dir.path().join("server.json.tmp")).unwrap();
    let replacement = Saved {
        server: Url::parse("https://b/").unwrap(),
        token: "secret-b".to_owned(),
    };

    assert!(save(dir.path(), &secrets, &replacement).is_err());
    let loaded = load(dir.path(), &secrets).unwrap();
    assert_eq!(loaded.server, previous.server);
    assert_eq!(loaded.token, "");
}

#[test]
fn malformed_bound_keychain_value_is_ignored() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();
    fs::write(dir.path().join(SERVER_FILE), r#"{"server":"https://h"}"#).unwrap();
    for value in [
        "{",
        r#"{"token":"secret"}"#,
        r#"{"server":"https://h","token":null}"#,
    ] {
        secrets.set(value).unwrap();
        assert_eq!(load(dir.path(), &secrets).unwrap().token, "");
    }
}
