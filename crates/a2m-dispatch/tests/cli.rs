#![cfg(unix)]

use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{Duration, Instant},
};

struct Repo {
    tmp: tempfile::TempDir,
}
impl Repo {
    fn new() -> Self {
        let repo = Self {
            tmp: tempfile::tempdir().unwrap(),
        };
        fs::create_dir(repo.path().join("repo")).unwrap();
        fs::create_dir(repo.path().join("state")).unwrap();
        fs::create_dir(repo.path().join("home")).unwrap();
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "user.name", "Test"]);
        repo.git(&["config", "user.email", "test@localhost"]);
        repo.git(&["config", "commit.gpgsign", "false"]);
        fs::write(repo.path().join("repo/seed"), "seed").unwrap();
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "initial"]);
        fs::write(repo.path().join("task.md"), "Do a task\n").unwrap();
        repo.env_sh("");
        repo
    }
    fn path(&self) -> &Path {
        self.tmp.path()
    }
    fn command(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(self.path().join("repo"))
            .env("HOME", self.path().join("home"))
            .env("AGENT2MIND_STATE", self.path().join("state"))
            .env_remove("AGENT_WT_ROOT")
            .env_remove("AGENT_TIMEOUT")
            .env_remove("AGENT_TEMPLATE")
            .env_remove("BASH_ENV")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        cmd
    }
    fn cli_in(&self, dir: &Path, args: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_agent-dispatch"))
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap()
    }
    fn git(&self, args: &[&str]) -> Output {
        let out = self.command("git").args(args).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        out
    }
    fn cli(&self, args: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_agent-dispatch"))
            .args(args)
            .output()
            .unwrap()
    }
    fn env_sh(&self, extra: &str) {
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-agent");
        fs::write(self.path().join("state/env.sh"), format!(
            "export A2M_RUN_FAKE='bash {}'\nexport FAKE_OUT='{}'\nexport FAKE_EXIT=0\nunset FAKE_SLEEP\n{extra}\n",
            fake.display(), self.path().join("argv").display())).unwrap();
    }
    fn run(&self, branch: &str, options: &[&str]) -> Output {
        let task = self.path().join("task.md");
        let mut args = vec!["run", "fake", branch, task.to_str().unwrap(), "--no-setup"];
        args.extend(options);
        self.cli(&args)
    }
    fn wt(&self, branch: &str) -> std::path::PathBuf {
        self.path()
            .join(".worktrees/repo")
            .join(branch.replace('/', "-"))
    }
}
fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}
fn error(out: Output, message: &str) {
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        format!("agent-dispatch: {message}\n")
    );
}

#[test]
fn bg_returns_immediately() {
    let repo = Repo::new();
    repo.env_sh("export FAKE_SLEEP=2");
    let start = Instant::now();
    let out = repo.run("agent/bg", &["--bg"]);
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    assert!(text.starts_with("started fake on 'agent/bg' in background (pid "));
    assert!(text.ends_with(&format!(
        "worktree: {}\ncheck:    agent-dispatch list | agent-dispatch log agent/bg\n",
        repo.wt("agent/bg").display()
    )));
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let log = fs::read_to_string(repo.path().join(".worktrees/repo/agent-bg.dispatch.log"))
            .unwrap_or_default();
        if log.contains("[done] fake") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "background run did not finish: {log}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        fs::read_to_string(repo.wt("agent/bg").join(".agent-status"))
            .unwrap()
            .starts_with("state=done")
    );
    assert!(
        repo.cli(&["log", "agent/bg"])
            .stdout
            .windows(10)
            .any(|s| s == b"fake-agent")
    );
}

#[test]
fn list_format() {
    let repo = Repo::new();
    assert_eq!(stdout(&repo.cli(&["list"])), "no agent worktrees\n");
    assert!(repo.run("agent/list", &[]).status.success());
    let status = fs::read_to_string(repo.wt("agent/list").join(".agent-status")).unwrap();
    fs::write(
        repo.path().join(".worktrees/repo/orphan.dispatch.log"),
        "failed",
    )
    .unwrap();
    assert_eq!(
        stdout(&repo.cli(&["list"])),
        format!(
            "{:<36} {}{:<36} state=starting-or-failed (see {})\n",
            "agent/list",
            status,
            "orphan",
            repo.path()
                .join(".worktrees/repo/orphan.dispatch.log")
                .display()
        )
    );
}

#[test]
fn log_tail() {
    let repo = Repo::new();
    error(repo.cli(&["log", "absent"]), "no log for 'absent'");
    fs::create_dir_all(repo.wt("logs")).unwrap();
    let lines: String = (1..=75).map(|n| format!("{n}\n")).collect();
    let dlog = repo.path().join(".worktrees/repo/logs.dispatch.log");
    fs::write(&dlog, &lines).unwrap();
    assert_eq!(stdout(&repo.cli(&["log", "logs", "2"])), "74\n75\n");
    assert_eq!(
        stdout(&repo.cli(&["log", "logs"])),
        (16..=75).map(|n| format!("{n}\n")).collect::<String>()
    );
    fs::write(repo.wt("logs").join(".agent.log"), "worker\n").unwrap();
    assert_eq!(stdout(&repo.cli(&["log", "logs"])), "worker\n");
    let expected = repo
        .command("tail")
        .args(["-n", "bad"])
        .arg(repo.wt("logs").join(".agent.log"))
        .output()
        .unwrap();
    let actual = repo.cli(&["log", "logs", "bad"]);
    assert_eq!(actual.status.code(), expected.status.code());
    assert_eq!(actual.stderr, expected.stderr);
}

#[test]
fn clean() {
    let repo = Repo::new();
    assert!(repo.run("agent/clean", &[]).status.success());
    fs::write(repo.wt("agent/clean").join("changed"), "changed").unwrap();
    repo.command("git")
        .current_dir(repo.wt("agent/clean"))
        .args(["add", "."])
        .output()
        .unwrap();
    assert!(
        repo.command("git")
            .current_dir(repo.wt("agent/clean"))
            .args(["commit", "-qm", "change"])
            .status()
            .unwrap()
            .success()
    );
    fs::write(
        repo.path().join(".worktrees/repo/agent-clean.dispatch.log"),
        "log",
    )
    .unwrap();
    let out = repo.cli(&["clean", "agent/clean"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("agent-dispatch: 'agent/clean' is not merged; use --force to delete anyway")
    );
    let out = repo.cli(&["clean", "agent/clean", "--force"]);
    assert!(out.status.success());
    assert!(stdout(&out).ends_with("cleaned agent/clean\n"));
    assert!(!repo.wt("agent/clean").exists());
    assert!(
        !repo
            .path()
            .join(".worktrees/repo/agent-clean.dispatch.log")
            .exists()
    );
    assert!(
        repo.git(&["branch", "--list", "agent/clean"])
            .stdout
            .is_empty()
    );
    // Only the second argument enables force.
    assert!(repo.run("dirty", &[]).status.success());
    fs::write(repo.wt("dirty").join("dirty"), "dirty").unwrap();
    assert_eq!(
        repo.cli(&["clean", "dirty", "ignored", "--force"])
            .status
            .code(),
        Some(1)
    );
    assert!(repo.cli(&["clean", "dirty", "--force"]).status.success());
}

#[test]
fn init() {
    let repo = Repo::new();
    let out = repo.cli(&["init"]);
    assert!(out.status.success());
    assert_eq!(
        fs::read_to_string(repo.path().join("repo/tasks/TEMPLATE.md")).unwrap(),
        include_str!("../reference/TEMPLATE.md")
    );
    let ignore = fs::read_to_string(repo.path().join("repo/.gitignore")).unwrap();
    assert_eq!(
        ignore,
        "\n# agent-dispatch task files\ntasks/*\n!tasks/TEMPLATE.md\n"
    );
    assert!(stdout(&repo.cli(&["init"])).starts_with("tasks/TEMPLATE.md already exists, kept\n"));
    assert_eq!(
        fs::read_to_string(repo.path().join("repo/.gitignore")).unwrap(),
        ignore
    );
    fs::remove_file(repo.path().join("repo/tasks/TEMPLATE.md")).unwrap();
    repo.env_sh("export AGENT_TEMPLATE=missing");
    error(repo.cli(&["init"]), "template not found: missing");
    fs::write(repo.path().join("custom"), "custom template").unwrap();
    repo.env_sh(&format!(
        "export AGENT_TEMPLATE='{}'",
        repo.path().join("custom").display()
    ));
    assert!(repo.cli(&["init"]).status.success());
    assert_eq!(
        fs::read_to_string(repo.path().join("repo/tasks/TEMPLATE.md")).unwrap(),
        "custom template"
    );
}

#[test]
fn usage_errors() {
    let repo = Repo::new();
    let reference = include_str!("../reference/agent-dispatch.sh");
    let expected: String = reference
        .lines()
        .skip_while(|l| !l.starts_with("# agent-dispatch —"))
        .take_while(|l| l.starts_with('#'))
        .map(|l| {
            format!(
                "{}\n",
                l.strip_prefix("# ")
                    .or_else(|| l.strip_prefix('#'))
                    .unwrap()
            )
        })
        .collect();
    for args in [vec![], vec!["help"], vec!["-h"], vec!["--help"]] {
        let out = repo.cli(&args);
        assert!(out.status.success());
        assert_eq!(stdout(&out), expected);
    }
    error(
        repo.cli(&["unknown"]),
        "unknown command 'unknown' (init|run|list|log|clean)",
    );
    let usage = "usage: agent-dispatch run <agent> <branch> <task-file> [--base ref] [--timeout dur] [--no-setup] [--bg]";
    error(repo.cli(&["run"]), usage);
    error(repo.cli(&["run", "fake", "x", "task", "--base"]), usage);
    error(
        repo.cli(&["log"]),
        "usage: agent-dispatch log <branch> [lines]",
    );
    error(
        repo.cli(&["clean"]),
        "usage: agent-dispatch clean <branch> [--force]",
    );
    error(repo.run("x", &["--what"]), "unknown option '--what'");
    error(
        repo.run("x", &["--base", "missing", "--bg"]),
        "base 'missing' not found",
    );
    assert!(!repo.path().join(".worktrees").exists());
    error(
        repo.run("x", &["--timeout", "bad"]),
        "invalid duration 'bad'",
    );
}

#[test]
fn run_exit_code() {
    let repo = Repo::new();
    assert!(repo.run("success", &[]).status.success());
    repo.env_sh("export FAKE_EXIT=3");
    assert_eq!(repo.run("failure", &[]).status.code(), Some(1));
    repo.env_sh("export FAKE_SLEEP=2");
    // The fake ignores TERM but exits during the timeout's grace period.
    assert_eq!(
        repo.run("timeout", &["--timeout", "1s"]).status.code(),
        Some(1)
    );
    assert!(
        fs::read_to_string(repo.wt("timeout").join(".agent-status"))
            .unwrap()
            .starts_with("state=timeout exit=124")
    );
    fs::write(
        repo.path().join("repo/.agent-setup.sh"),
        "#!/bin/sh\nexit 1\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(
        repo.path().join("repo/.agent-setup.sh"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    repo.git(&["add", ".agent-setup.sh"]);
    repo.git(&["commit", "-qm", "setup"]);
    let task = repo.path().join("task.md");
    assert_eq!(
        repo.cli(&["run", "fake", "setup-failure", task.to_str().unwrap()])
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn bg_validates_before_spawning() {
    let repo = Repo::new();
    error(
        repo.cli(&["run", "nosuch", "x", "missing", "--bg"]),
        "unknown agent 'nosuch'",
    );
    error(
        repo.cli(&["run", "fake", "x", "missing", "--bg"]),
        "task file not found: missing",
    );
    assert!(!repo.path().join(".worktrees").exists());
    repo.git(&["branch", "existing"]);
    error(
        repo.run("existing", &["--bg"]),
        "branch 'existing' already exists",
    );
    assert!(!repo.path().join(".worktrees").exists());
    fs::create_dir_all(repo.wt("x")).unwrap();
    error(
        repo.run("x", &["--bg"]),
        &format!(
            "worktree already exists: {} (agent-dispatch clean x)",
            repo.wt("x").display()
        ),
    );
    assert!(!repo.path().join(".worktrees/repo/x.dispatch.log").exists());
}

#[test]
fn relative_wt_root_from_subdir() {
    let repo = Repo::new();
    repo.env_sh("export AGENT_WT_ROOT=workers");
    assert!(repo.run("agent/rel", &[]).status.success());
    fs::write(
        repo.path().join("repo/workers/orphan.dispatch.log"),
        "failed",
    )
    .unwrap();
    let sub = repo.path().join("repo/sub");
    fs::create_dir_all(&sub).unwrap();
    let out = repo.cli_in(&sub, &["list"]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    assert!(text.contains("agent/rel"), "{text}");
    assert!(text.contains("orphan"), "{text}");
    assert!(text.contains("workers/orphan.dispatch.log"), "{text}");
    assert!(!text.contains("no agent worktrees"), "{text}");
    let out = repo.cli_in(&sub, &["clean", "agent/rel", "--force"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stdout(&out).ends_with("cleaned agent/rel\n"), "{out:?}");
    assert!(!repo.path().join("repo/workers/agent-rel").exists());
    assert!(
        repo.git(&["branch", "--list", "agent/rel"])
            .stdout
            .is_empty()
    );
}

#[test]
fn relative_wt_root_from_linked_worktree() {
    let repo = Repo::new();
    repo.env_sh("export AGENT_WT_ROOT=workers");
    assert!(repo.run("agent/rel", &[]).status.success());
    fs::write(
        repo.path().join("repo/workers/orphan.dispatch.log"),
        "failed",
    )
    .unwrap();
    let linked = repo.path().join("linked");
    assert!(
        repo.command("git")
            .args(["worktree", "add", "--detach", linked.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    let out = repo.cli_in(&linked, &["list"]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    assert!(text.contains("agent/rel"), "{text}");
    assert!(text.contains("workers/orphan.dispatch.log"), "{text}");
    assert!(!text.contains("no agent worktrees"), "{text}");
    let out = repo.cli_in(&linked, &["clean", "agent/rel", "--force"]);
    assert!(out.status.success(), "{out:?}");
    assert!(!repo.path().join("repo/workers/agent-rel").exists());
    assert!(
        repo.git(&["branch", "--list", "agent/rel"])
            .stdout
            .is_empty()
    );
}

#[test]
fn run_errors_outside_repo() {
    let tmp = tempfile::tempdir().unwrap();
    let state = tmp.path().join("state");
    let home = tmp.path().join("home");
    let work = tmp.path().join("work");
    fs::create_dir_all(&state).unwrap();
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&work).unwrap();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_agent-dispatch"))
            .current_dir(&work)
            .env("HOME", &home)
            .env("AGENT2MIND_STATE", &state)
            .env_remove("AGENT_WT_ROOT")
            .env_remove("AGENT_TIMEOUT")
            .env_remove("AGENT_TEMPLATE")
            .env_remove("BASH_ENV")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(args)
            .output()
            .unwrap()
    };
    let out = cli(&["run", "codex", "review", "missing-task.md"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "agent-dispatch: task file not found: missing-task.md\n"
    );
    let out = cli(&["run", "nosuch", "review", "missing-task.md"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "agent-dispatch: unknown agent 'nosuch'\n"
    );
}

#[test]
fn env_sh_overrides() {
    let repo = Repo::new();
    let custom = repo.path().join("custom worktrees");
    repo.env_sh(&format!("echo discarded\necho discarded >&2\nexport AGENT_WT_ROOT='{}'\nexport AGENT_TIMEOUT=bad\nexport SECRET_TEST_VALUE=must-not-appear", custom.display()));
    error(repo.run("override", &[]), "invalid duration 'bad'");
    let out = repo.run("override", &["--timeout", "30s"]);
    assert!(out.status.success(), "{out:?}");
    assert!(custom.join("override/.agent-status").exists());
    assert!(out.stderr.is_empty());
    assert!(!stdout(&out).contains("discarded"));
    assert!(!stdout(&out).contains("must-not-appear"));
    assert!(stdout(&repo.cli(&["list"])).starts_with("override "));
    assert!(stdout(&repo.cli(&["log", "override"])).contains("fake-agent:"));
    assert!(repo.cli(&["clean", "override", "--force"]).status.success());
    assert!(!custom.join("override").exists());
}

#[test]
fn clean_dotdot_force_keeps_linked_worktree() {
    let repo = Repo::new();
    let linked = repo.path().join("linked");
    assert!(
        repo.command("git")
            .args(["worktree", "add", "--detach", linked.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    fs::write(linked.join("keep"), "keep").unwrap();
    let workers = linked.join("workers");
    fs::create_dir_all(&workers).unwrap();
    repo.env_sh(&format!("export AGENT_WT_ROOT='{}'", workers.display()));
    let out = repo.cli(&["clean", "..", "--force"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "agent-dispatch: invalid branch '..'\n"
    );
    assert!(linked.exists(), "linked worktree was removed");
    assert_eq!(fs::read_to_string(linked.join("keep")).unwrap(), "keep");
    assert!(
        String::from_utf8(repo.git(&["worktree", "list", "--porcelain"]).stdout)
            .unwrap()
            .contains(linked.to_str().unwrap())
    );
    error(repo.cli(&["log", ".."]), "invalid branch '..'");
    assert!(linked.exists(), "linked worktree was removed");
}

#[test]
fn clean_dot_and_empty_are_refused() {
    let repo = Repo::new();
    assert!(repo.run("agent/keep", &[]).status.success());
    let wt = repo.wt("agent/keep");
    assert!(wt.exists());
    error(repo.cli(&["clean", "."]), "invalid branch '.'");
    assert!(wt.exists());
    assert!(repo.path().join(".worktrees/repo").exists());
    error(
        repo.cli(&["clean", ""]),
        "usage: agent-dispatch clean <branch> [--force]",
    );
    assert!(wt.exists());
    error(repo.cli(&["log", "."]), "invalid branch '.'");
    assert!(wt.exists());
}

#[test]
fn clean_and_log_refuse_backslash_and_dotdot_traversal() {
    let repo = Repo::new();
    assert!(repo.run("agent/keep", &[]).status.success());
    let wt = repo.wt("agent/keep");
    assert!(wt.exists());
    let wt_root = repo.path().join(".worktrees/repo");
    assert!(wt_root.exists());
    for branch in ["..\\.", "C:\\x", "a/../b"] {
        let expected = format!("invalid branch '{branch}'");
        error(repo.cli(&["clean", branch]), &expected);
        error(repo.cli(&["clean", branch, "--force"]), &expected);
        error(repo.cli(&["log", branch]), &expected);
        // Nothing was removed: the valid worktree, its branch and the
        // worktree root all survive the refused clean/log.
        assert!(wt.exists(), "worktree removed by clean '{branch}'");
        assert!(
            wt_root.exists(),
            "worktree root removed by clean '{branch}'"
        );
        assert!(
            !repo
                .git(&["branch", "--list", "agent/keep"])
                .stdout
                .is_empty(),
            "branch removed by clean '{branch}'"
        );
    }
}
