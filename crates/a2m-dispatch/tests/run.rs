#![cfg(unix)]

use a2m_dispatch::{
    error::DispatchError,
    launch::{Launcher, LocalBash},
    layout::Layout,
    run::{PROMPT_HEAD, RunArgs, run_foreground},
    status::{State, Status},
};
use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

fn isolated(name: &str) -> bool {
    if std::env::var("A2M_RUN_TEST_CHILD").as_deref() == Ok(name) {
        return false;
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env("A2M_RUN_TEST_CHILD", name)
        .env_remove("BASH_ENV")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .unwrap();
    assert!(status.success(), "isolated test {name} failed");
    true
}

fn git(dir: &Path, args: &[&str]) -> String {
    let result = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout)
        .unwrap()
        .trim_end()
        .to_owned()
}

fn quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

struct TestLauncher {
    state: PathBuf,
}
impl Launcher for TestLauncher {
    fn run(
        &self,
        work: &Path,
        script: &str,
        args: &[String],
        timeout: Option<Duration>,
        log: &Path,
    ) -> io::Result<i32> {
        LocalBash.run(
            work,
            &format!("export AGENT2MIND_STATE={}\n{script}", quote(&self.state)),
            args,
            timeout,
            log,
        )
    }
}

struct Repo {
    _tmp: tempfile::TempDir,
    layout: Layout,
    launcher: TestLauncher,
    args: RunArgs,
}
impl Repo {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let main = tmp.path().join("main repo");
        let state = tmp.path().join("state");
        fs::create_dir_all(&main).unwrap();
        fs::create_dir_all(&state).unwrap();
        git(&main, &["init", "-q", "-b", "main"]);
        git(&main, &["config", "user.name", "Tester"]);
        git(&main, &["config", "user.email", "tester@localhost"]);
        git(&main, &["config", "commit.gpgsign", "false"]);
        fs::write(main.join("seed"), "initial\n").unwrap();
        git(&main, &["add", "."]);
        git(&main, &["commit", "-qm", "initial"]);
        let task = tmp.path().join("task.md");
        fs::write(&task, "Build 'it' $HOME `id` 100% ü\nsecond line\n\n").unwrap();
        let repo = Self {
            layout: Layout {
                common_dir: main.join(".git"),
                main_root: main,
                wt_root: tmp.path().join("work trees"),
            },
            launcher: TestLauncher { state },
            args: RunArgs {
                agent: "codex".into(),
                branch: "agent/test".into(),
                task,
                base: None,
                timeout: Duration::from_secs(60),
                setup: false,
            },
            _tmp: tmp,
        };
        repo.agent("printf 'partial\\n' > result.txt\nexit 0\n");
        repo
    }
    fn agent(&self, body: &str) {
        let bin = self.launcher.state.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("codex"), format!("#!/bin/bash\n{body}")).unwrap();
        fs::set_permissions(bin.join("codex"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            self.launcher.state.join("env.sh"),
            format!("unset CODEX_FLAGS\nexport PATH={}:\"$PATH\"\n", quote(&bin)),
        )
        .unwrap();
    }
    fn run(&self) -> (State, String) {
        let mut out = Vec::new();
        let state = run_foreground(&self.args, &self.layout, &self.launcher, &mut out).unwrap();
        (state, String::from_utf8(out).unwrap())
    }
    fn wt(&self) -> PathBuf {
        self.layout.wt_path(&self.args.branch)
    }
    fn status(&self) -> Status {
        Status::parse(&fs::read_to_string(self.wt().join(".agent-status")).unwrap()).unwrap()
    }
}

#[test]
fn happy_path() {
    if isolated("happy_path") {
        return;
    }
    let mut r = Repo::new();
    r.args.setup = true;
    r.agent(
        "cat .agent-status > /dev/null\nprintf 'partial\\n' > result.txt\nprintf 'worker log\\n'\n",
    );
    let (state, out) = r.run();
    assert_eq!(state, State::Done);
    let task = fs::read_to_string(&r.args.task).unwrap();
    assert_eq!(
        fs::read_to_string(r.wt().join(".agent-task.md")).unwrap(),
        task
    );
    let reference = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("reference/agent-dispatch.sh"),
    )
    .unwrap();
    let head = reference
        .split("prompt=\"")
        .nth(1)
        .unwrap()
        .split("\n\n$(cat")
        .next()
        .unwrap()
        .replace("$branch", "{branch}");
    assert_eq!(PROMPT_HEAD, head);
    assert_eq!(
        fs::read_to_string(r.wt().join(".agent-prompt")).unwrap(),
        format!(
            "{}\n\n{}",
            head.replace("{branch}", "agent/test"),
            task.trim_end_matches('\n')
        )
    );
    let status = r.status();
    assert_eq!(status.state, State::Done);
    assert_eq!(status.exit, Some(0));
    assert_eq!(status.base, "main");
    assert_eq!(status.commits, Some(1));
    assert!(status.finished.is_some());
    assert_eq!(
        git(&r.wt(), &["log", "-1", "--format=%B"]),
        "agent(codex): agent/test\n\nTask: Build 'it' $HOME `id` 100% ü"
    );
    assert_eq!(git(&r.wt(), &["status", "--porcelain"]), "");
    let log = fs::read_to_string(r.wt().join(".agent.log")).unwrap();
    assert!(log.starts_with("== setup ("));
    assert!(log.contains("no known dependency manifest; skipping setup\n== codex ("));
    assert!(log.ends_with("worker log\n"));
    assert!(out.starts_with("[done] codex on 'agent/test' (exit 0), 1 commit(s) ahead of main\n"));
    assert!(out.contains("result.txt | 1 +"));
    assert!(out.ends_with(&format!(
        "worktree: {}\nreview:   git diff main...agent/test\n",
        r.wt().display()
    )));
}

#[test]
fn excludes_written() {
    if isolated("excludes_written") {
        return;
    }
    let mut r = Repo::new();
    r.run();
    r.args.branch = "second".into();
    r.run();
    let excludes = fs::read_to_string(r.layout.common_dir.join("info/exclude")).unwrap();
    for name in [
        ".agent-task.md",
        ".agent.log",
        ".agent-status",
        ".agent-prompt",
    ] {
        assert_eq!(excludes.lines().filter(|l| *l == name).count(), 1);
    }
    assert_eq!(git(&r.wt(), &["ls-files"]), "result.txt\nseed");
}

#[test]
fn no_changes_no_commit() {
    if isolated("no_changes_no_commit") {
        return;
    }
    let r = Repo::new();
    r.agent("exit 0\n");
    r.run();
    assert_eq!(r.status().commits, Some(0));
    assert_eq!(
        git(&r.wt(), &["rev-parse", "HEAD"]),
        git(&r.layout.main_root, &["rev-parse", "HEAD"])
    );
}

#[test]
fn failure_and_timeout_states() {
    if isolated("failure_and_timeout_states") {
        return;
    }
    let mut r = Repo::new();
    r.agent("echo partial > result.txt\nexit 3\n");
    assert_eq!(r.run().0, State::Failed);
    assert_eq!(r.status().exit, Some(3));
    assert_eq!(r.status().commits, Some(1));
    r.args.branch = "timeout".into();
    r.args.timeout = Duration::from_secs(1);
    r.agent("trap '' TERM\necho partial > result.txt\nwhile :; do sleep 1; done\n");
    assert_eq!(r.run().0, State::Timeout);
    assert!(matches!(r.status().exit, Some(124 | 137)));
    assert_eq!(r.status().commits, Some(1));
    assert_eq!(git(&r.wt(), &["show", "HEAD:result.txt"]), "partial");
}

#[test]
fn setup_failed() {
    if isolated("setup_failed") {
        return;
    }
    let mut r = Repo::new();
    let hook = r.layout.main_root.join(".agent-setup.sh");
    fs::write(&hook, "#!/bin/bash\necho setup broke\nexit 1\n").unwrap();
    fs::set_permissions(hook, fs::Permissions::from_mode(0o755)).unwrap();
    git(&r.layout.main_root, &["add", "."]);
    git(&r.layout.main_root, &["commit", "-qm", "setup"]);
    r.args.setup = true;
    let mut out = Vec::new();
    let err = run_foreground(&r.args, &r.layout, &r.launcher, &mut out).unwrap_err();
    assert!(matches!(err, DispatchError::Refused(_)));
    assert_eq!(
        err.to_string(),
        format!(
            "dependency setup failed, see {}/.agent.log",
            r.wt().display()
        )
    );
    assert_eq!(r.status().state, State::SetupFailed);
    assert!(!r.wt().join(".agent-prompt").exists());
    assert!(!r.wt().join("result.txt").exists());
    assert!(out.is_empty());
    assert!(
        fs::read_to_string(r.wt().join(".agent.log"))
            .unwrap()
            .contains("setup broke")
    );
}

#[test]
fn refusals() {
    if isolated("refusals") {
        return;
    }
    for case in 0..5 {
        let mut r = Repo::new();
        let expected = match case {
            0 => {
                r.args.agent = "nosuch".into();
                "unknown agent 'nosuch'".to_owned()
            }
            1 => {
                r.args.task = r.args.task.with_file_name("missing");
                format!("task file not found: {}", r.args.task.display())
            }
            2 => {
                r.args.base = Some("missing".into());
                "base 'missing' not found".to_owned()
            }
            3 => {
                fs::create_dir_all(r.wt()).unwrap();
                format!(
                    "worktree already exists: {} (agent-dispatch clean agent/test)",
                    r.wt().display()
                )
            }
            _ => {
                git(&r.layout.main_root, &["branch", "agent/test"]);
                "branch 'agent/test' already exists".to_owned()
            }
        };
        let exclude = fs::read(r.layout.common_dir.join("info/exclude")).unwrap();
        let mut out = Vec::new();
        let err = run_foreground(&r.args, &r.layout, &r.launcher, &mut out).unwrap_err();
        assert!(matches!(err, DispatchError::Refused(_)));
        assert_eq!(err.to_string(), expected);
        assert_eq!(
            fs::read(r.layout.common_dir.join("info/exclude")).unwrap(),
            exclude
        );
        assert!(!r.layout.common_dir.join("agent-dispatch.lock").exists());
        assert!(out.is_empty());
        if case != 3 {
            assert!(!r.layout.wt_root.exists());
        } else {
            assert_eq!(fs::read_dir(r.wt()).unwrap().count(), 0);
        }
    }
}

#[test]
fn identity_fallback() {
    if isolated("identity_fallback") {
        return;
    }
    let r = Repo::new();
    git(&r.layout.main_root, &["config", "--unset", "user.email"]);
    git(&r.layout.main_root, &["config", "--unset", "user.name"]);
    r.run();
    assert_eq!(
        git(&r.wt(), &["log", "-1", "--format=%an <%ae>"]),
        "agent-codex <agent-codex@localhost>"
    );
}

#[test]
fn parallel_runs() {
    if isolated("parallel_runs") {
        return;
    }
    let r = Repo::new();
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|s| {
        let handles: Vec<_> = ["one", "two"]
            .into_iter()
            .map(|branch| {
                let r = &r;
                let barrier = &barrier;
                s.spawn(move || {
                    let args = RunArgs {
                        branch: branch.into(),
                        agent: r.args.agent.clone(),
                        task: r.args.task.clone(),
                        base: None,
                        timeout: Duration::from_secs(10),
                        setup: false,
                    };
                    barrier.wait();
                    run_foreground(&args, &r.layout, &r.launcher, &mut Vec::new()).unwrap()
                })
            })
            .collect();
        for h in handles {
            assert_eq!(h.join().unwrap(), State::Done);
        }
    });
    let excludes = fs::read_to_string(r.layout.common_dir.join("info/exclude")).unwrap();
    for name in [
        ".agent-task.md",
        ".agent.log",
        ".agent-status",
        ".agent-prompt",
    ] {
        assert_eq!(excludes.lines().filter(|l| *l == name).count(), 1);
    }
}
