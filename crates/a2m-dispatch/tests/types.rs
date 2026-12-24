use std::{collections::BTreeMap, fs, path::Path, process::Command, time::Duration};

use a2m_dispatch::{
    duration::parse_duration,
    env::Env,
    error::DispatchError,
    layout::{Layout, state_dir},
    status::{State, Status, now_is},
};

fn env(values: &[(&str, &str)]) -> Env {
    Env(values
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect())
}

fn status(state: State) -> Status {
    Status {
        state,
        exit: None,
        agent: "codex".to_owned(),
        base: "main".to_owned(),
        started: "2026-12-22T12:00:00+07:00".to_owned(),
        finished: None,
        commits: None,
    }
}

#[test]
fn status_lines_match_bash() {
    for (state, name) in [
        (State::Running, "running"),
        (State::SetupFailed, "setup-failed"),
    ] {
        let status = status(state);
        assert_eq!(status.state.as_str(), name);
        assert_eq!(
            status.to_line(),
            format!("state={name} agent=codex base=main started=2026-12-22T12:00:00+07:00")
        );
    }
    for (state, name, exit) in [
        (State::Done, "done", 0),
        (State::Failed, "failed", 3),
        (State::Timeout, "timeout", 124),
    ] {
        let mut status = status(state);
        status.exit = Some(exit);
        status.started = "S".to_owned();
        status.finished = Some("F".to_owned());
        status.commits = Some(1);
        assert_eq!(status.state.as_str(), name);
        assert_eq!(
            status.to_line(),
            format!(
                "state={name} exit={exit} agent=codex base=main started=S finished=F commits=1"
            )
        );
    }
}

#[test]
fn status_parse_round_trips() {
    for state in [
        State::Running,
        State::SetupFailed,
        State::Done,
        State::Failed,
        State::Timeout,
    ] {
        let mut status = status(state);
        if !matches!(status.state, State::Running | State::SetupFailed) {
            status.exit = Some(0);
            status.finished = Some("2026-12-22T12:01:00+07:00".to_owned());
            status.commits = Some(1);
        }
        let line = status.to_line();
        assert_eq!(Status::parse(&line), Some(status.clone()));
        assert_eq!(Status::parse(&format!("{line}\n")), Some(status.clone()));
        assert_eq!(
            Status::parse(&format!("unknown=value\t{line}")),
            Some(status)
        );
    }
    assert_eq!(Status::parse("garbage"), None);
    assert_eq!(Status::parse("state=unknown agent=codex"), None);
    let parsed =
        Status::parse("base=main\tstarted=S extra=ignored agent=codex state=running").unwrap();
    assert_eq!(parsed.agent, "codex");
    assert_eq!(parsed.started, "S");
}

#[test]
fn slug_replaces_slashes() {
    assert_eq!(Layout::slug("agent/codex/x"), "agent-codex-x");
    assert_eq!(Layout::slug("main"), "main");
}

fn git(cwd: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn wt_root_default_and_override() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("a/proj");
    fs::create_dir_all(&main).unwrap();
    git(&main, &["init", "-q"]);
    git(
        &main,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "initial",
        ],
    );
    // Git reports the resolved path: follow Unix temp-directory symlinks and
    // Windows 8.3 short names, without the verbatim prefix Git never prints.
    let main = main.canonicalize().unwrap();
    #[cfg(windows)]
    let main = std::path::PathBuf::from(main.to_str().unwrap().trim_start_matches(r"\\?\"));
    let default = main.parent().unwrap().join(".worktrees/proj");
    for env in [env(&[]), env(&[("AGENT_WT_ROOT", "")])] {
        let layout = Layout::discover(&main, &env).unwrap();
        assert_eq!(layout.main_root, main);
        assert_eq!(layout.common_dir, main.join(".git"));
        assert_eq!(layout.wt_root, default);
        assert_eq!(
            layout.wt_path("agent/codex/x"),
            default.join("agent-codex-x")
        );
        assert_eq!(
            layout.dispatch_log("agent/codex/x"),
            default.join("agent-codex-x.dispatch.log")
        );
    }
    assert_eq!(
        Layout::discover(&main, &env(&[("AGENT_WT_ROOT", "/w")]))
            .unwrap()
            .wt_root,
        Path::new("/w")
    );
    let linked = dir.path().join("linked worktree");
    git(
        &main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "linked",
            linked.to_str().unwrap(),
        ],
    );
    let nested = linked.join("nested");
    fs::create_dir(&nested).unwrap();
    let layout = Layout::discover(&nested, &env(&[])).unwrap();
    assert_eq!(layout.main_root, main);
    assert_eq!(layout.common_dir, main.join(".git"));
    assert_eq!(layout.wt_root, default);
    assert!(matches!(
        Layout::discover(dir.path(), &env(&[])),
        Err(DispatchError::NotGitRepo)
    ));
}

#[test]
fn durations() {
    for (text, seconds) in [
        ("15m", 900),
        ("45", 45),
        ("2h", 7200),
        ("1d", 86400),
        ("0s", 0),
        ("7s", 7),
    ] {
        assert_eq!(parse_duration(text).unwrap(), Duration::from_secs(seconds));
    }
    for text in [
        "1.5m",
        "",
        "m",
        "5x",
        "-1",
        "+1",
        " 1",
        "1 ",
        "18446744073709551616",
        "18446744073709551615d",
    ] {
        let error = parse_duration(text).unwrap_err();
        assert!(matches!(&error, DispatchError::BadDuration(value) if value == text));
        assert_eq!(error.to_string(), format!("invalid duration '{text}'"));
    }
}

#[test]
fn state_dir_rule() {
    let default = dirs::home_dir().unwrap().join(".config/agent2mind");
    assert_eq!(state_dir(&env(&[])), default);
    assert_eq!(state_dir(&env(&[("AGENT2MIND_STATE", "")])), default);
    assert_eq!(
        state_dir(&env(&[("AGENT2MIND_STATE", "/state")])),
        Path::new("/state")
    );
}

#[test]
fn env_get_treats_empty_as_unset() {
    let env = env(&[("EMPTY", ""), ("SET", "value"), ("SPACE", " ")]);
    assert_eq!(env.get("EMPTY"), None);
    assert_eq!(env.get("MISSING"), None);
    assert_eq!(env.get("SET"), Some("value"));
    assert_eq!(env.get("SPACE"), Some(" "));
    assert_eq!(Env(BTreeMap::new()).get("MISSING"), None);
}

#[test]
fn now_is_shape() {
    let timestamp = now_is();
    // Equivalent to ^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d\d:\d\d$,
    // without adding a regex dependency to the crate.
    let bytes = timestamp.as_bytes();
    assert_eq!(bytes.len(), 25, "{timestamp}");
    for (index, byte) in bytes.iter().enumerate() {
        match index {
            4 | 7 => assert_eq!(*byte, b'-'),
            10 => assert_eq!(*byte, b'T'),
            13 | 16 | 22 => assert_eq!(*byte, b':'),
            19 => assert!(matches!(*byte, b'+' | b'-')),
            _ => assert!(byte.is_ascii_digit()),
        }
    }
    chrono::DateTime::parse_from_rfc3339(&timestamp).unwrap();
}
