//! Task 1 acceptance: the Rust launcher drives every agent exactly like the
//! reference `agent-dispatch.sh` does.
//!
//! Each test builds a temp worktree (holding `.agent-prompt`), a temp `PATH`
//! whose `bin` dir symlinks `fake-agent` under each agent binary name, and a
//! temp `AGENT2MIND_STATE` dir holding the test's `env.sh`.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use a2m_dispatch::launch::{Launcher, LocalBash};
use a2m_dispatch::recipes::{KNOWN_AGENTS, probe_script, worker_script};

/// Serialises the tests below: they share process-wide `PATH`,
/// `AGENT2MIND_STATE` and `FAKE_*` variables with the spawned workers.
/// The lock is recovered after a panic so one failing test cannot cascade
/// into the others.
fn lock_env() -> std::sync::MutexGuard<'static, ()> {
    ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

const ALL_BINS: &[&str] = &[
    "codex",
    "opencode",
    "pi",
    "dsh",
    "agy",
    "muse",
    "grok",
    "claude",
    "codebuddy",
    "hermes",
    "goose",
    "kimi",
    "cline",
    "qwen",
    "copilot",
    "aider",
    "omp",
];

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-agent")
}

struct Setup {
    _tmp: tempfile::TempDir,
    work: PathBuf,
    state: PathBuf,
}

fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path().join("work");
    let state = tmp.path().join("state");
    let bin = tmp.path().join("bin");
    fs::create_dir_all(&work).unwrap();
    fs::create_dir_all(&state).unwrap();
    fs::create_dir_all(&bin).unwrap();
    let fake = fixture();
    for name in ALL_BINS {
        symlink(&fake, bin.join(name)).unwrap();
    }
    fs::write(state.join("env.sh"), "").unwrap();
    let system_path = std::env::var("PATH").unwrap_or_default();
    // Scrub the host environment so defaults are hermetic: any inherited
    // `*_FLAGS`, `A2M_RUN_*` template or endpoint would leak into the worker
    // through the environment (the reference reads them the same way).
    let scrub: Vec<String> = std::env::vars()
        .map(|(key, _)| key)
        .filter(|key| key.ends_with("_FLAGS") || key.starts_with("A2M_RUN_"))
        .collect();
    unsafe {
        std::env::set_var("PATH", format!("{}:{system_path}", bin.display()));
        std::env::set_var("AGENT2MIND_STATE", &state);
        std::env::remove_var("FAKE_EXIT");
        std::env::remove_var("FAKE_SLEEP");
        std::env::remove_var("FAKE_ENV_PROBE");
        for key in scrub {
            std::env::remove_var(key);
        }
        // The verbatim goose recipe trims this variable, which `set -u`
        // rejects when unset; define it empty unless a test overrides it.
        std::env::set_var("AZURE_OPENAI_ENDPOINT", "");
    }
    Setup {
        _tmp: tmp,
        work,
        state,
    }
}

fn write_prompt(work: &Path, text: &str) {
    fs::write(work.join(".agent-prompt"), text).unwrap();
}

fn write_env(state: &Path, text: &str) {
    fs::write(state.join("env.sh"), text).unwrap();
}

fn set_fake(out: &Path, exit: Option<&str>, sleep: Option<&str>, probe: Option<&str>) {
    unsafe {
        std::env::set_var("FAKE_OUT", out);
        match exit {
            Some(code) => std::env::set_var("FAKE_EXIT", code),
            None => std::env::remove_var("FAKE_EXIT"),
        }
        match sleep {
            Some(secs) => std::env::set_var("FAKE_SLEEP", secs),
            None => std::env::remove_var("FAKE_SLEEP"),
        }
        match probe {
            Some(name) => std::env::set_var("FAKE_ENV_PROBE", name),
            None => std::env::remove_var("FAKE_ENV_PROBE"),
        }
    }
}

fn run_agent(agent: &str, setup: &Setup, log_name: &str) -> i32 {
    let log = setup.work.join(log_name);
    LocalBash
        .run(
            &setup.work,
            &worker_script(agent),
            &[agent.to_owned()],
            None,
            &log,
        )
        .unwrap()
}

fn read_argv(out: &Path) -> Vec<String> {
    let bytes = fs::read(out).unwrap();
    bytes
        .split(|b| *b == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8(part.to_vec()).unwrap())
        .collect()
}

fn read_env_file(out: &Path) -> Vec<String> {
    let text = fs::read_to_string(format!("{}.env", out.display())).unwrap();
    text.lines().map(str::to_owned).collect()
}

fn expected_default(agent: &str, prompt: &str) -> Vec<String> {
    let argv: Vec<&str> = match agent {
        "codex" => vec!["exec", "--approve-for-me", prompt],
        "opencode" => vec!["run", "-m", "opencode/deepseek-v4.1-flash-free", prompt],
        "pi" => vec!["-p", prompt],
        "dsh" => vec!["--profile", "headless", prompt],
        "agy" => vec!["-p", prompt, "--dangerously-skip-permissions"],
        "muse" => vec!["exec", "--disable-approval", "--trust-workspace", prompt],
        "grok" => vec!["--always-approve", "-p", prompt],
        "claude" => vec!["-p", "--permission-mode", "acceptEdits", prompt],
        "codebuddy" => vec!["-p", "--dangerously-skip-permissions", prompt],
        "hermes" => vec!["--oneshot", prompt],
        "goose" => vec!["run", "-t", prompt],
        "kimi" => vec!["--auto", "-p", prompt],
        "cline" => vec!["-y", prompt],
        "qwen" => vec!["-p", prompt, "--permission-mode", "bypass_permissions"],
        "copilot" => vec!["-s", "-p", prompt, "--yolo"],
        "aider" => vec![
            "--yes-always",
            "--no-auto-commits",
            "--no-pretty",
            "--no-stream",
            "--message",
            prompt,
        ],
        other => panic!("no default argv for {other}"),
    };
    argv.into_iter().map(str::to_owned).collect()
}

fn have_script() -> bool {
    Command::new("script")
        .arg("--help")
        .output()
        .is_ok_and(|output| output.status.success())
}

#[test]
fn known_agents_match_reference() {
    assert_eq!(
        KNOWN_AGENTS,
        &[
            "codex",
            "opencode",
            "pi",
            "dsh",
            "agy",
            "muse",
            "grok",
            "claude",
            "codebuddy",
            "hermes",
            "goose",
            "kimi",
            "cline",
            "qwen",
            "copilot",
            "aider",
        ]
    );
}

#[test]
fn argv_per_agent() {
    let _guard = lock_env();
    let setup = setup();
    let prompt = "hello agent";
    write_prompt(&setup.work, &format!("{prompt}\n"));
    write_env(&setup.state, "");
    let script_ok = have_script();

    for agent in KNOWN_AGENTS {
        if *agent == "agy" && !script_ok {
            println!("note: `script` not found, skipping agy");
            continue;
        }
        let out = setup.work.join(format!("{agent}.argv"));
        set_fake(&out, None, None, None);
        let rc = run_agent(agent, &setup, &format!("{agent}.log"));
        assert_eq!(rc, 0, "{agent} exited {rc}");
        assert_eq!(read_argv(&out), expected_default(agent, prompt));
    }

    // *_FLAGS replace the default flags (codex form).
    write_env(&setup.state, "export CODEX_FLAGS=\"--model x\"\n");
    let out = setup.work.join("codex-flags.argv");
    set_fake(&out, None, None, None);
    assert_eq!(run_agent("codex", &setup, "codex-flags.log"), 0);
    assert_eq!(read_argv(&out), vec!["exec", "--model", "x", prompt]);

    // *_FLAGS are appended after the fixed headless flags (cline form).
    write_env(&setup.state, "export CLINE_FLAGS=\"--model m\"\n");
    let out = setup.work.join("cline-flags.argv");
    set_fake(&out, None, None, None);
    assert_eq!(run_agent("cline", &setup, "cline-flags.log"), 0);
    assert_eq!(read_argv(&out), vec!["-y", "--model", "m", prompt]);
}

#[test]
fn prompt_verbatim() {
    let _guard = lock_env();
    let setup = setup();
    let content = "a \"b\" 'c' $HOME `id` 100% \\n ünï\nsecond line\n";
    write_prompt(&setup.work, content);
    write_env(&setup.state, "");
    let out = setup.work.join("prompt.argv");
    set_fake(&out, None, None, None);
    assert_eq!(run_agent("codex", &setup, "prompt.log"), 0);
    let argv = read_argv(&out);
    assert_eq!(argv.len(), 3);
    assert_eq!(argv[2], content.trim_end_matches('\n'));
}

#[test]
fn stdin_closed() {
    let _guard = lock_env();
    let setup = setup();
    write_prompt(&setup.work, "hello\n");
    write_env(
        &setup.state,
        "export A2M_RUN_OMP=\"omp\"\nexport OMP_FLAGS=\"\"\n",
    );
    for agent in ["grok", "kimi", "cline", "copilot", "qwen", "aider", "omp"] {
        let out = setup.work.join(format!("{agent}.argv"));
        set_fake(&out, None, None, None);
        let rc = run_agent(agent, &setup, &format!("{agent}.log"));
        assert_eq!(rc, 0, "{agent} exited {rc}");
        assert_eq!(read_env_file(&out)[0], "stdin=closed", "{agent}");
    }
}

#[test]
fn goose_trims_openai_v1() {
    let _guard = lock_env();
    let setup = setup();
    write_prompt(&setup.work, "hello\n");
    write_env(
        &setup.state,
        "export AZURE_OPENAI_ENDPOINT=https://h/openai/v1\n",
    );
    let out = setup.work.join("goose.argv");
    set_fake(&out, None, None, Some("AZURE_OPENAI_ENDPOINT"));
    assert_eq!(run_agent("goose", &setup, "goose.log"), 0);
    let env_lines = read_env_file(&out);
    assert_eq!(env_lines[1], "https://h");
}

#[test]
fn template_agent() {
    let _guard = lock_env();
    let setup = setup();
    let prompt = "hello template";
    write_prompt(&setup.work, &format!("{prompt}\n"));
    write_env(
        &setup.state,
        "export A2M_RUN_OMP=\"omp\"\nexport OMP_FLAGS=\"-p --auto-approve\"\n",
    );
    let out = setup.work.join("omp.argv");
    set_fake(&out, None, None, None);
    assert_eq!(run_agent("omp", &setup, "omp.log"), 0);
    assert_eq!(read_argv(&out), vec!["-p", "--auto-approve", prompt]);

    let probe_status = |baked: &str, arg: &str| {
        Command::new("bash")
            .arg("-c")
            .arg(probe_script(baked))
            .arg("_")
            .arg(arg)
            .current_dir(&setup.work)
            .status()
            .unwrap()
            .code()
            .unwrap_or(1)
    };
    assert_eq!(probe_status("omp", "omp"), 0);
    assert_ne!(probe_status("nosuch", "nosuch"), 0);
    assert_eq!(probe_status("codex", "codex"), 0);
}

#[test]
fn a2m_agent_env_called_with_agent_id() {
    let _guard = lock_env();
    let setup = setup();
    write_prompt(&setup.work, "hello\n");
    write_env(&setup.state, "a2m_agent_env(){ export SEEN_ID=\"$1\"; }\n");
    let out = setup.work.join("codex.argv");
    set_fake(&out, None, None, Some("SEEN_ID"));
    assert_eq!(run_agent("codex", &setup, "codex.log"), 0);
    let env_lines = read_env_file(&out);
    assert_eq!(env_lines[1], "codex");
}

#[test]
fn timeout_kills_stubborn_agent() {
    let _guard = lock_env();
    let setup = setup();
    write_prompt(&setup.work, "hello\n");
    write_env(&setup.state, "");
    let out = setup.work.join("sleepy.argv");
    let log = setup.work.join("sleepy.log");
    set_fake(&out, None, Some("600"), None);
    let start = Instant::now();
    let rc = LocalBash
        .run(
            &setup.work,
            &worker_script("codex"),
            &["codex".to_owned()],
            Some(Duration::from_secs(1)),
            &log,
        )
        .unwrap();
    let elapsed = start.elapsed();
    assert!(
        rc == 124 || rc == 137,
        "expected timeout exit 124 or 137, got {rc}"
    );
    assert!(
        elapsed < Duration::from_secs(40),
        "took too long: {elapsed:?}"
    );
}

#[test]
fn exit_code_passes_through() {
    let _guard = lock_env();
    let setup = setup();
    write_prompt(&setup.work, "hello\n");
    write_env(&setup.state, "");
    let out = setup.work.join("failing.argv");
    set_fake(&out, Some("3"), None, None);
    assert_eq!(run_agent("codex", &setup, "failing.log"), 3);
}

#[test]
fn log_appended() {
    let _guard = lock_env();
    let setup = setup();
    write_env(&setup.state, "");
    let out = setup.work.join("log.argv");
    let log = setup.work.join("run.log");
    set_fake(&out, None, None, None);
    write_prompt(&setup.work, "first-prompt\n");
    assert_eq!(
        LocalBash
            .run(
                &setup.work,
                &worker_script("codex"),
                &["codex".to_owned()],
                None,
                &log,
            )
            .unwrap(),
        0
    );
    write_prompt(&setup.work, "second-prompt\n");
    assert_eq!(
        LocalBash
            .run(
                &setup.work,
                &worker_script("codex"),
                &["codex".to_owned()],
                None,
                &log,
            )
            .unwrap(),
        0
    );
    let text = fs::read_to_string(&log).unwrap();
    assert!(text.contains("first-prompt"), "missing first run:\n{text}");
    assert!(
        text.contains("second-prompt"),
        "missing second run:\n{text}"
    );
}
