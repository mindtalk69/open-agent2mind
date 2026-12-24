//! Command-line interface matching the reference dispatcher.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[cfg(any(unix, windows))]
use std::process::Stdio;

#[cfg(unix)]
use crate::launch::Launcher;
use crate::{
    duration::parse_duration, env::Env, error::DispatchError, layout::Layout, run::RunArgs,
};

const RUN_USAGE: &str = "usage: agent-dispatch run <agent> <branch> <task-file> [--base ref] [--timeout dur] [--no-setup] [--bg]";

#[cfg(any(windows, test))]
const WSL_ENV_SCRIPT: &str = r#"
if [[ -f ${AGENT2MIND_STATE:-$HOME/.config/agent2mind}/env.sh ]]; then
  source "${AGENT2MIND_STATE:-$HOME/.config/agent2mind}/env.sh" >/dev/null 2>&1
fi
windows_path() {
  if [[ $1 == /* ]]; then wslpath -w "$1" || exit; else printf '%s' "$1"; fi
}
root=$(windows_path "${AGENT_WT_ROOT:-}") || exit
template=$(windows_path "${AGENT_TEMPLATE:-}") || exit
printf '%s\0%s\0%s\0' "$root" "${AGENT_TIMEOUT:-}" "$template"
"#;

fn refused(message: impl Into<String>) -> DispatchError {
    DispatchError::Refused(message.into())
}

#[cfg(any(windows, test))]
fn wsl_launcher(env: &mut Env, paths: &[&Path]) -> Result<crate::wsl::Wsl, DispatchError> {
    let wsl = crate::wsl::Wsl::from_env(env);
    let distro = wsl.resolve_distro(paths)?;
    // Pin a UNC selection for probes, drive-based worktrees and background
    // re-execution, so they also use the distribution that supplied env.sh.
    if let Some(distro) = &distro {
        env.0.insert("A2M_WSL_DISTRO".into(), distro.clone());
    }
    Ok(crate::wsl::Wsl { distro })
}

/// Only these dispatcher settings may cross back from the credential shell.
fn environment() -> Result<Env, DispatchError> {
    let env = Env::from_process();
    #[cfg(any(unix, windows))]
    let mut env = env;
    #[cfg(unix)]
    {
        let output = Command::new("bash")
            .args([
                "-c",
                r#"
if [[ -f ${AGENT2MIND_STATE:-$HOME/.config/agent2mind}/env.sh ]]; then
  source "${AGENT2MIND_STATE:-$HOME/.config/agent2mind}/env.sh" >/dev/null 2>&1
fi
printf '%s\0%s\0%s\0' "${AGENT_WT_ROOT:-}" "${AGENT_TIMEOUT:-}" "${AGENT_TEMPLATE:-}"
"#,
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()?;
        if !output.status.success() {
            return Err(refused("could not load env.sh"));
        }
        let values: Vec<_> = output.stdout.split(|b| *b == 0).collect();
        if values.len() != 4 || !values[3].is_empty() {
            return Err(refused("could not load env.sh"));
        }
        for (name, value) in ["AGENT_WT_ROOT", "AGENT_TIMEOUT", "AGENT_TEMPLATE"]
            .iter()
            .zip(values)
        {
            env.0.insert(
                (*name).to_owned(),
                String::from_utf8(value.to_vec()).map_err(|_| refused("could not load env.sh"))?,
            );
        }
    }
    #[cfg(windows)]
    {
        // Only dispatcher settings return from WSL; credentials stay in its
        // env.sh. Convert absolute Linux setting paths for Windows consumers.
        // A repository inside WSL gets that distribution's env.sh.
        let cwd = std::env::current_dir()?;
        // Outside a repository (for example, `--help`) there is no gitdir.
        let git_dir = git(&cwd, &["rev-parse", "--absolute-git-dir"])
            .ok()
            .filter(|output| output.status.success())
            .map(|output| {
                PathBuf::from(
                    String::from_utf8_lossy(&output.stdout).trim_end_matches(['\r', '\n']),
                )
            });
        let mut paths = vec![cwd.as_path()];
        if let Some(git_dir) = &git_dir {
            paths.push(git_dir.as_path());
        }
        let wsl = wsl_launcher(&mut env, &paths)?;
        let output = wsl
            .command_for(wsl.distro.as_deref())
            .args(["--exec", "bash", "-c", WSL_ENV_SCRIPT])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()?;
        if !output.status.success() {
            return Err(refused("could not load WSL env.sh"));
        }
        let values: Vec<_> = output.stdout.split(|b| *b == 0).collect();
        if values.len() != 4 || !values[3].is_empty() {
            return Err(refused("could not load WSL env.sh"));
        }
        for (name, value) in ["AGENT_WT_ROOT", "AGENT_TIMEOUT", "AGENT_TEMPLATE"]
            .iter()
            .zip(values)
        {
            // Unset WSL settings preserve explicit Windows process overrides.
            if !value.is_empty() {
                env.0.insert(
                    (*name).into(),
                    String::from_utf8(value.to_vec())
                        .map_err(|_| refused("could not load WSL env.sh"))?,
                );
            }
        }
    }
    Ok(env)
}

fn git(root: &Path, args: &[&str]) -> Result<Output, DispatchError> {
    Ok(Command::new("git").current_dir(root).args(args).output()?)
}

/// Absolute worktree root for filesystem and Git arguments. A relative
/// `AGENT_WT_ROOT` resolves against the main checkout, matching the reference
/// which changes directory there before resolving it.
fn wt_root_abs(layout: &Layout) -> PathBuf {
    if layout.wt_root.is_absolute() {
        layout.wt_root.clone()
    } else {
        layout.main_root.join(&layout.wt_root)
    }
}

fn wt_path_abs(layout: &Layout, branch: &str) -> PathBuf {
    wt_root_abs(layout).join(Layout::slug(branch))
}

// Intentional difference from the reference shell script, which has the same hole: refuse invalid branch names before any filesystem or Git action.
fn reject_invalid_branch(layout: &Layout, branch: &str) -> Result<(), DispatchError> {
    let refname = format!("refs/heads/{branch}");
    let valid = git(&layout.main_root, &["check-ref-format", refname.as_str()])?
        .status
        .success();
    if !valid {
        return Err(refused(format!("invalid branch '{branch}'")));
    }
    Ok(())
}

fn dispatch_log_abs(layout: &Layout, branch: &str) -> PathBuf {
    wt_root_abs(layout).join(format!("{}.dispatch.log", Layout::slug(branch)))
}

/// Repository-independent agent and task checks, matching the reference order
/// (agent, then task file, both before `main_root` discovery).
fn prevalidate(agent: &str, task: &Path, _env: &Env) -> Result<(), DispatchError> {
    if !crate::recipes::KNOWN_AGENTS.contains(&agent) {
        #[cfg(unix)]
        {
            let launcher = crate::launch::LocalBash;
            let cwd = std::env::current_dir()?;
            let arg = agent.to_owned();
            let probed = launcher.run(
                &cwd,
                &crate::recipes::probe_script(agent),
                std::slice::from_ref(&arg),
                None,
                Path::new("/dev/null"),
            )?;
            if probed != 0 {
                return Err(refused(format!("unknown agent '{agent}'")));
            }
        }
        #[cfg(windows)]
        {
            // Probe in the same distribution the run would use.
            let wsl = crate::wsl::Wsl::from_env(_env);
            let status = wsl
                .command_for(wsl.distro.as_deref())
                .args([
                    "--exec",
                    "bash",
                    "-c",
                    &crate::recipes::probe_script(agent),
                    "_",
                    agent,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?;
            if !status.success() {
                return Err(refused(format!("unknown agent '{agent}'")));
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            return Err(refused(format!("unknown agent '{agent}'")));
        }
    }
    if !task.is_file() {
        return Err(refused(format!("task file not found: {}", task.display())));
    }
    Ok(())
}

fn checked(output: Output) -> Result<Output, DispatchError> {
    if output.status.success() {
        Ok(output)
    } else {
        Err(DispatchError::Git(
            String::from_utf8_lossy(&output.stderr)
                .trim_end()
                .to_owned(),
        ))
    }
}

pub fn main(argv: Vec<String>) -> i32 {
    match execute(&argv) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("agent-dispatch: {error}");
            1
        }
    }
}

fn execute(argv: &[String]) -> Result<i32, DispatchError> {
    let env = environment()?;
    let command = argv.get(1).map(String::as_str).unwrap_or("");
    let args = argv.get(2..).unwrap_or_default();
    if matches!(command, "" | "help" | "-h" | "--help") {
        for line in include_str!("../reference/agent-dispatch.sh")
            .lines()
            .skip_while(|line| !line.starts_with("# agent-dispatch —"))
            .take_while(|line| line.starts_with('#'))
        {
            println!(
                "{}",
                line.strip_prefix("# ")
                    .or_else(|| line.strip_prefix('#'))
                    .unwrap_or(line)
            );
        }
        return Ok(0);
    }
    if !matches!(command, "init" | "run" | "list" | "log" | "clean") {
        return Err(refused(format!(
            "unknown command '{command}' (init|run|list|log|clean)"
        )));
    }
    // Match the script's argument errors before attempting repository discovery.
    match command {
        "log" | "clean" if args.first().is_none_or(String::is_empty) => {
            return Err(refused(if command == "log" {
                "usage: agent-dispatch log <branch> [lines]"
            } else {
                "usage: agent-dispatch clean <branch> [--force]"
            }));
        }
        "run" => return run(args, &env),
        _ => {}
    }
    let cwd = std::env::current_dir()?;
    let layout = Layout::discover(&cwd, &env)?;
    match command {
        "init" => init(&cwd, &env)?,
        "list" => print!("{}", list(&layout)),
        "log" => return log(&layout, args),
        "clean" => clean(&layout, args)?,
        _ => unreachable!(),
    }
    Ok(0)
}

fn init(cwd: &Path, env: &Env) -> Result<(), DispatchError> {
    let output = checked(git(cwd, &["rev-parse", "--show-toplevel"])?)?;
    let root = String::from_utf8_lossy(&output.stdout);
    let root = Path::new(root.trim_end());
    fs::create_dir_all(root.join("tasks"))?;
    let template = root.join("tasks/TEMPLATE.md");
    if template.is_file() {
        println!("tasks/TEMPLATE.md already exists, kept");
    } else {
        if let Some(path) = env.get("AGENT_TEMPLATE") {
            let path = Path::new(path);
            let resolved = if path.is_absolute() {
                path.to_path_buf()
            } else {
                root.join(path)
            };
            if !resolved.is_file() {
                return Err(refused(format!("template not found: {}", path.display())));
            }
            fs::copy(resolved, template)?;
        } else {
            fs::write(template, include_str!("../reference/TEMPLATE.md"))?;
        }
        println!("created tasks/TEMPLATE.md");
    }
    let ignore = root.join(".gitignore");
    let mut file = OpenOptions::new().create(true).append(true).open(&ignore)?;
    if !fs::read_to_string(ignore)?
        .lines()
        .any(|line| line == "tasks/*")
    {
        file.write_all(b"\n# agent-dispatch task files\ntasks/*\n!tasks/TEMPLATE.md\n")?;
        println!("added tasks/ rules to .gitignore");
    }
    println!(
        "ready: write tasks/<branch>.md, then: agent-dispatch run <agent> <branch> tasks/<branch>.md --bg"
    );
    Ok(())
}

fn run(args: &[String], env: &Env) -> Result<i32, DispatchError> {
    if args.len() < 3 {
        return Err(refused(RUN_USAGE));
    }
    let mut run = RunArgs {
        agent: args[0].clone(),
        branch: args[1].clone(),
        task: args[2].clone().into(),
        base: None,
        timeout: std::time::Duration::ZERO,
        setup: true,
    };
    let mut timeout = env.get("AGENT_TIMEOUT").unwrap_or("30m").to_owned();
    let mut bg = false;
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--base" | "--timeout" => {
                let value = args.get(i + 1).ok_or_else(|| refused(RUN_USAGE))?;
                if args[i] == "--base" {
                    run.base = Some(value.clone());
                } else {
                    timeout.clone_from(value);
                }
                i += 2;
            }
            "--no-setup" => {
                run.setup = false;
                i += 1;
            }
            "--bg" => {
                bg = true;
                i += 1;
            }
            option => return Err(refused(format!("unknown option '{option}'"))),
        }
    }
    prevalidate(&run.agent, &run.task, env)?;
    run.timeout = parse_duration(&timeout)?;
    let layout = Layout::discover(&std::env::current_dir()?, env)?;
    run_platform(&run, &layout, &timeout, bg, env)
}

#[cfg(not(any(unix, windows)))]
fn run_platform(_: &RunArgs, _: &Layout, _: &str, _: bool, _: &Env) -> Result<i32, DispatchError> {
    Err(refused(
        "run requires the Unix bash launcher; WSL support is not available yet",
    ))
}

#[cfg(any(unix, windows))]
fn run_platform(
    args: &RunArgs,
    layout: &Layout,
    timeout: &str,
    bg: bool,
    _env: &Env,
) -> Result<i32, DispatchError> {
    #[cfg(unix)]
    let launcher = crate::launch::LocalBash;
    #[cfg(windows)]
    let launcher = crate::wsl::Wsl::from_env(_env);
    if bg {
        let (task, base) = crate::run::validate(args, layout, &launcher)?;
        fs::create_dir_all(wt_root_abs(layout))?;
        let log = fs::File::create(dispatch_log_abs(layout, &args.branch))?;
        let mut command = Command::new(std::env::current_exe()?);
        #[cfg(windows)]
        if let Some(distro) = _env.get("A2M_WSL_DISTRO") {
            command.env("A2M_WSL_DISTRO", distro);
        }
        command
            .arg("run")
            .arg(&args.agent)
            .arg(&args.branch)
            .arg(task)
            .args(["--base", &base, "--timeout", timeout]);
        if !args.setup {
            command.arg("--no-setup");
        }
        command
            .current_dir(&layout.main_root)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        detach(&mut command);
        let child = command.spawn()?;
        println!(
            "started {} on '{}' in background (pid {})",
            args.agent,
            args.branch,
            child.id()
        );
        println!("worktree: {}", layout.wt_path(&args.branch).display());
        println!(
            "check:    agent-dispatch list | agent-dispatch log {}",
            args.branch
        );
        Ok(0)
    } else {
        let state = crate::run::run_foreground(args, layout, &launcher, &mut io::stdout().lock())?;
        Ok(if state == crate::status::State::Done {
            0
        } else {
            1
        })
    }
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS);
}

pub fn list(layout: &Layout) -> String {
    let mut result = String::new();
    if let Ok(output) = git(&layout.main_root, &["worktree", "list", "--porcelain"]) {
        for path in String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.strip_prefix("worktree "))
        {
            let path = Path::new(path);
            if let Ok(status) = fs::read_to_string(path.join(".agent-status"))
                && let Ok(branch) = git(path, &["branch", "--show-current"])
            {
                result.push_str(&format!(
                    "{:<36} {}\n",
                    String::from_utf8_lossy(&branch.stdout).trim_end_matches('\n'),
                    status.trim_end_matches('\n')
                ));
            }
        }
    }
    let wt_abs = wt_root_abs(layout);
    if let Ok(entries) = fs::read_dir(&wt_abs) {
        let mut names: Vec<_> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.file_name())
            .collect();
        names.sort();
        for name in names {
            let Some(name_str) = name.to_str() else {
                continue;
            };
            let Some(slug) = name_str.strip_suffix(".dispatch.log") else {
                continue;
            };
            if wt_abs.join(slug).is_dir() {
                continue;
            }
            result.push_str(&format!(
                "{slug:<36} state=starting-or-failed (see {})\n",
                layout.wt_root.join(name_str).display()
            ));
        }
    }
    if result.is_empty() {
        result.push_str("no agent worktrees\n");
    }
    result
}

fn log(layout: &Layout, args: &[String]) -> Result<i32, DispatchError> {
    reject_invalid_branch(layout, &args[0])?;
    let worker = wt_path_abs(layout, &args[0]).join(".agent.log");
    let dispatch = dispatch_log_abs(layout, &args[0]);
    let path = if worker.is_file() {
        worker
    } else if dispatch.is_file() {
        dispatch
    } else {
        return Err(refused(format!("no log for '{}'", args[0])));
    };
    // Keep coreutils tail's byte handling and count syntax on Unix.
    #[cfg(unix)]
    {
        let status = Command::new("tail")
            .arg("-n")
            .arg(
                args.get(1)
                    .map(String::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("60"),
            )
            .arg(path)
            .status()?;
        Ok(status.code().unwrap_or(1))
    }
    #[cfg(not(unix))]
    {
        let count = args
            .get(1)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("60")
            .parse::<usize>()
            .map_err(|_| refused("invalid line count"))?;
        let bytes = fs::read(path)?;
        let lines: Vec<_> = bytes.split_inclusive(|b| *b == b'\n').collect();
        let mut out = io::stdout().lock();
        for line in &lines[lines.len().saturating_sub(count)..] {
            out.write_all(line)?;
        }
        Ok(0)
    }
}

fn clean(layout: &Layout, args: &[String]) -> Result<(), DispatchError> {
    let branch = &args[0];
    reject_invalid_branch(layout, branch)?;
    let force = args.get(1).is_some_and(|arg| arg == "--force");
    let worktree = wt_path_abs(layout, branch);
    if worktree.exists() {
        let mut command = Command::new("git");
        command
            .current_dir(&layout.main_root)
            .args(["worktree", "remove"]);
        if force {
            command.arg("--force");
        }
        let output = command.arg(&worktree).output()?;
        io::stdout().write_all(&output.stdout)?;
        io::stderr().write_all(&output.stderr)?;
        if !output.status.success() {
            return Err(refused(if force {
                "could not remove worktree"
            } else {
                "worktree has uncommitted changes; use --force"
            }));
        }
    }
    if git(
        &layout.main_root,
        &[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )?
    .status
    .success()
    {
        let output = git(
            &layout.main_root,
            &["branch", if force { "-D" } else { "-d" }, branch],
        )?;
        io::stdout().write_all(&output.stdout)?;
        io::stderr().write_all(&output.stderr)?;
        if !output.status.success() {
            return Err(refused(format!(
                "'{branch}' is not merged; use --force to delete anyway"
            )));
        }
    }
    match fs::remove_file(dispatch_log_abs(layout, branch)) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    println!("cleaned {branch}");
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn unc_distribution_is_retained_for_later_drive_worktrees() {
        for selector in [None, Some(""), Some("Ubuntu"), Some("UBUNTU")] {
            let mut env = Env::default();
            if let Some(selector) = selector {
                env.0.insert("A2M_WSL_DISTRO".into(), selector.into());
            }
            let initial = wsl_launcher(
                &mut env,
                &[Path::new(r"\\wsl.localhost\Ubuntu\home\ana\repo")],
            )
            .unwrap();
            let later = crate::wsl::Wsl::from_env(&env);
            let argv = later
                .wsl_argv(
                    Path::new("C:/wt/worker"),
                    Path::new("C:/repo/.git/worktrees/worker"),
                    "true",
                    &[],
                    None,
                )
                .unwrap();
            assert_eq!(
                &argv[..3],
                &["wsl.exe", "-d", initial.distro.as_deref().unwrap()]
            );
            let error = later
                .resolve_distro(&[Path::new(r"\\wsl.localhost\Debian\home\ana\worker")])
                .unwrap_err();
            assert!(error.to_string().contains("Ubuntu") || error.to_string().contains("UBUNTU"));
            assert!(error.to_string().contains("Debian"));
        }
    }

    #[test]
    fn cli_distribution_accounts_for_unc_gitdir() {
        let mut env = Env::default();
        let wsl = wsl_launcher(
            &mut env,
            &[
                Path::new("C:/wt/worker"),
                Path::new(r"\\wsl.localhost\Ubuntu\home\ana\repo\.git\worktrees\worker"),
            ],
        )
        .unwrap();
        assert_eq!(wsl.distro.as_deref(), Some("Ubuntu"));
        assert_eq!(env.get("A2M_WSL_DISTRO"), Some("Ubuntu"));
        let error = wsl_launcher(
            &mut Env::default(),
            &[
                Path::new(r"\\wsl.localhost\Debian\home\ana\worker"),
                Path::new(r"\\wsl.localhost\Ubuntu\home\ana\repo\.git\worktrees\worker"),
            ],
        )
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("Debian") && error.contains("Ubuntu"));
    }

    #[test]
    fn wsl_env_settings_come_from_linux_home() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join(".config/agent2mind");
        fs::create_dir_all(&state).unwrap();
        fs::write(
            state.join("env.sh"),
            r#"
echo 'sourcing noise and secret-marker'
export OPENAI_API_KEY=secret-marker
export AGENT_WT_ROOT='worktrees with spaces'
export AGENT_TIMEOUT=45m
export AGENT_TEMPLATE='tasks/Ünicode template.md'
"#,
        )
        .unwrap();
        let output = Command::new("bash")
            .args(["-c", WSL_ENV_SCRIPT])
            .env("HOME", tmp.path())
            .env_remove("AGENT2MIND_STATE")
            .env_remove("BASH_ENV")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            output.stdout,
            "worktrees with spaces\x0045m\0tasks/Ünicode template.md\0".as_bytes()
        );
    }
}
