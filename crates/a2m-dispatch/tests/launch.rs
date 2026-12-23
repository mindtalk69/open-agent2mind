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

fn isolated(name: &str) -> bool {
    if std::env::var("A2M_LAUNCH_TEST_CHILD").as_deref() == Ok(name) {
        return false;
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env("A2M_LAUNCH_TEST_CHILD", name)
        .env_remove("BASH_ENV")
        .status()
        .unwrap();
    assert!(status.success(), "isolated test {name} failed");
    true
}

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
    let work = tmp.path().join("work with spaces");
    let state = work.join("state");
    let bin = work.join("bin");
    fs::create_dir_all(&work).unwrap();
    fs::create_dir_all(&state).unwrap();
    fs::create_dir_all(&bin).unwrap();
    let fake = fixture();
    for name in ALL_BINS {
        symlink(&fake, bin.join(name)).unwrap();
    }
    write_env(&state, "");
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
    // Configure only the worker shell; never mutate the test process's
    // environment while Rust's test harness has other threads running.
    let defaults = r#"for name in $(compgen -v); do
  case "$name" in *_FLAGS|A2M_RUN_*|FAKE_*) unset "$name" ;; esac
done
unset -f a2m_agent_env
export PATH="$PWD/bin:$PATH"
export AZURE_OPENAI_ENDPOINT=""
if [ -f .fake-env ]; then . .fake-env; fi
"#;
    fs::write(state.join("env.sh"), format!("{defaults}{text}")).unwrap();
}

fn set_fake(out: &Path, exit: Option<&str>, sleep: Option<&str>, probe: Option<&str>) {
    let quote = |value: &str| format!("'{}'", value.replace('\'', "'\\''"));
    let text = format!(
        "export FAKE_OUT={} FAKE_EXIT={} FAKE_SLEEP={} FAKE_ENV_PROBE={}\n",
        quote(out.to_str().unwrap()),
        quote(exit.unwrap_or("0")),
        quote(sleep.unwrap_or("")),
        quote(probe.unwrap_or("")),
    );
    fs::write(out.parent().unwrap().join(".fake-env"), text).unwrap();
}

fn test_script(script: &str) -> String {
    // A fixed bootstrap selects the test's state directory without putting
    // environment values into the generated script or argv.
    format!("export AGENT2MIND_STATE=\"$PWD/state\"\n{script}")
}

fn run_agent(agent: &str, setup: &Setup, log_name: &str) -> i32 {
    let log = setup.work.join(log_name);
    LocalBash
        .run(
            &setup.work,
            &test_script(&worker_script(agent)),
            &[agent.to_owned()],
            None,
            &log,
        )
        .unwrap()
}

fn read_argv(out: &Path) -> Vec<String> {
    let bytes = fs::read(out).unwrap();
    bytes
        .strip_suffix(b"\0")
        .expect("argv must end with NUL")
        .split(|b| *b == 0)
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
    if isolated("known_agents_match_reference") {
        return;
    }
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
    if isolated("argv_per_agent") {
        return;
    }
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

    for (agent, flags, expected) in [
        (
            "qwen",
            "QWEN_FLAGS",
            vec![
                "-p",
                prompt,
                "--permission-mode",
                "bypass_permissions",
                "--model",
                "m",
            ],
        ),
        (
            "copilot",
            "COPILOT_FLAGS",
            vec!["-s", "-p", prompt, "--yolo", "--model", "m"],
        ),
        (
            "aider",
            "AIDER_FLAGS",
            vec![
                "--yes-always",
                "--no-auto-commits",
                "--no-pretty",
                "--no-stream",
                "--model",
                "m",
                "--message",
                prompt,
            ],
        ),
    ] {
        write_env(&setup.state, &format!("export {flags}=\"--model m\"\n"));
        set_fake(&out, None, None, None);
        assert_eq!(run_agent(agent, &setup, "appended-flags.log"), 0);
        assert_eq!(read_argv(&out), expected, "{agent}");
    }
}

#[test]
fn prompt_verbatim() {
    if isolated("prompt_verbatim") {
        return;
    }
    let setup = setup();
    let content = "a \"b\" 'c' $HOME `id` 100% \\n ünï\nsecond line\n";
    write_prompt(&setup.work, content);
    write_env(&setup.state, "");
    for agent in KNOWN_AGENTS.iter().copied().chain(["omp"]) {
        if agent == "agy" && !have_script() {
            println!("note: `script` not found, skipping agy");
            continue;
        }
        write_env(&setup.state, "export A2M_RUN_OMP=omp\n");
        let out = setup.work.join("prompt.argv");
        set_fake(&out, None, None, None);
        assert_eq!(run_agent(agent, &setup, "prompt.log"), 0, "{agent}");
        let expected = content.trim_end_matches('\n');
        let argv = read_argv(&out);
        assert_eq!(
            argv.iter().filter(|arg| *arg == expected).count(),
            1,
            "{agent}: {argv:?}"
        );
    }

    // An empty prompt remains a real, empty argv element.
    write_prompt(&setup.work, "\n\n");
    assert_eq!(run_agent("codex", &setup, "prompt.log"), 0);
    assert_eq!(
        read_argv(&setup.work.join("prompt.argv")),
        ["exec", "--approve-for-me", ""]
    );
}

#[test]
fn stdin_closed() {
    if isolated("stdin_closed") {
        return;
    }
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
    if isolated("goose_trims_openai_v1") {
        return;
    }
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
    if isolated("template_agent") {
        return;
    }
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
            .arg(test_script(&probe_script(baked)))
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
    assert_ne!(probe_status("codex", "nosuch"), 0);
    assert_eq!(probe_status("nosuch", "codex"), 0);
    for invalid in ["x", "bad.id", "$(touch injected)", "-bad"] {
        assert_ne!(probe_status(invalid, invalid), 0);
    }
    assert!(!setup.work.join("injected").exists());

    // The template and flags are split, never evaluated or glob-expanded.
    fs::write(setup.work.join("expanded.txt"), "").unwrap();
    write_env(
        &setup.state,
        "export A2M_RUN_OMP='omp --fixed *'\nexport OMP_FLAGS='--value * $HOME `id`'\n",
    );
    assert_eq!(run_agent("omp", &setup, "omp.log"), 0);
    assert_eq!(
        read_argv(&out),
        ["--fixed", "*", "--value", "*", "$HOME", "`id`", prompt]
    );

    assert_eq!(run_agent("nosuch", &setup, "unknown.log"), 1);
    assert!(
        fs::read_to_string(setup.work.join("unknown.log"))
            .unwrap()
            .contains("unknown agent 'nosuch'")
    );
}

#[test]
fn a2m_agent_env_called_with_agent_id() {
    if isolated("a2m_agent_env_called_with_agent_id") {
        return;
    }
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
    if isolated("timeout_kills_stubborn_agent") {
        return;
    }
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
            &test_script(&worker_script("codex")),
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
    if isolated("exit_code_passes_through") {
        return;
    }
    let setup = setup();
    write_prompt(&setup.work, "hello\n");
    write_env(&setup.state, "");
    let out = setup.work.join("failing.argv");
    set_fake(&out, Some("3"), None, None);
    assert_eq!(run_agent("codex", &setup, "failing.log"), 3);
}

#[test]
fn log_appended() {
    if isolated("log_appended") {
        return;
    }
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
                &test_script(&worker_script("codex")),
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
                &test_script(&worker_script("codex")),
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
    assert!(text.contains("fake-agent stderr: exec --approve-for-me first-prompt"));
    assert!(text.contains("fake-agent stderr: exec --approve-for-me second-prompt"));
}

#[test]
fn timed_launcher_preserves_exit_and_fractional_timeout() {
    if isolated("timed_launcher_preserves_exit_and_fractional_timeout") {
        return;
    }
    let setup = setup();
    let log = setup.work.join("timed.log");
    let started = Instant::now();
    assert_eq!(
        LocalBash
            .run(
                &setup.work,
                "exit 3",
                &[],
                Some(Duration::from_secs(600)),
                &log
            )
            .unwrap(),
        3
    );
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(
        LocalBash
            .run(
                &setup.work,
                "sleep 5",
                &[],
                Some(Duration::from_millis(100)),
                &log
            )
            .unwrap(),
        124
    );
}
