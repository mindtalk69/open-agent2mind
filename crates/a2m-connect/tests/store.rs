use std::fs;

use a2m_connect::store::{MemStore, SERVER_FILE, Saved, SecretStore, forget, load, save};
use tempfile::tempdir;
use url::Url;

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
    assert_eq!(secrets.get().as_deref(), Some("old-secret"));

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

    forget(dir.path(), &secrets);

    assert!(!dir.path().join(SERVER_FILE).exists());
    assert_eq!(secrets.get(), None);
    assert_eq!(load(dir.path(), &secrets), None);
}

#[test]
fn forget_is_fine_when_nothing_saved() {
    let dir = tempdir().unwrap();
    let secrets = MemStore::default();

    forget(dir.path(), &secrets);
    secrets.set("orphaned-secret").unwrap();
    forget(&dir.path().join("missing"), &secrets);

    assert_eq!(secrets.get(), None);
    assert_eq!(load(dir.path(), &secrets), None);
}
