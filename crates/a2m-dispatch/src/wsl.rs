//! Task 5: WSL launcher for Windows.

use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use crate::{env::Env, error::DispatchError, launch::Launcher};

/// Translate Windows paths lexically, even when running the tests on Linux.
pub fn to_wsl_path(p: &Path) -> Result<String, DispatchError> {
    let invalid = || DispatchError::Refused(format!("unsupported WSL path: {}", p.display()));
    let normalized = p.to_str().ok_or_else(invalid)?.replace('\\', "/");
    let mut path = normalized.as_str();
    if let Some(rest) = path.strip_prefix("//?/") {
        path = rest;
    }
    let unc = path
        .strip_prefix("//")
        .or_else(|| path.strip_prefix("UNC/"));
    if let Some(unc) = unc {
        let mut parts = unc.splitn(3, '/');
        let host = parts.next().unwrap_or_default();
        let distro = parts.next().unwrap_or_default();
        if !(host.eq_ignore_ascii_case("wsl.localhost") || host.eq_ignore_ascii_case("wsl$"))
            || distro.is_empty()
        {
            return Err(invalid());
        }
        return Ok(format!("/{}", parts.next().unwrap_or_default()));
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":/" {
        return Ok(format!(
            "/mnt/{}/{}",
            (bytes[0] as char).to_ascii_lowercase(),
            &path[3..]
        ));
    }
    if path.starts_with('/') {
        return Ok(path.to_owned());
    }
    Err(invalid())
}

/// Distribution named by a WSL UNC path (`\\wsl.localhost\<distro>\...`).
/// Returns `None` for drive paths, plain Linux paths and non-WSL UNC paths.
pub fn unc_distro(p: &Path) -> Option<String> {
    let normalized = p.to_str()?.replace('\\', "/");
    let mut path = normalized.as_str();
    if let Some(rest) = path.strip_prefix("//?/") {
        path = rest;
    }
    let unc = path
        .strip_prefix("//")
        .or_else(|| path.strip_prefix("UNC/"))?;
    let mut parts = unc.splitn(3, '/');
    let host = parts.next().unwrap_or_default();
    let distro = parts.next().unwrap_or_default();
    if !(host.eq_ignore_ascii_case("wsl.localhost") || host.eq_ignore_ascii_case("wsl$"))
        || distro.is_empty()
    {
        return None;
    }
    Some(distro.to_owned())
}

pub struct Wsl {
    pub distro: Option<String>,
}

impl Wsl {
    pub fn from_env(env: &Env) -> Self {
        Self {
            distro: env.get("A2M_WSL_DISTRO").map(str::to_owned),
        }
    }

    fn prefix_for(distro: Option<&str>) -> Vec<String> {
        let mut argv = vec!["wsl.exe".into()];
        if let Some(distro) = distro {
            argv.extend(["-d".into(), distro.into()]);
        }
        argv
    }

    /// WSL owns credentials and state. Disable WSLENV forwarding so Windows
    /// settings (including secrets explicitly listed there) cannot leak in.
    pub(crate) fn command_for(&self, distro: Option<&str>) -> Command {
        let prefix = Self::prefix_for(distro);
        let mut command = Command::new(&prefix[0]);
        command
            .args(&prefix[1..])
            .env("WSLENV", "")
            .env_remove("AGENT2MIND_STATE");
        command
    }

    /// One distribution for every WSL call in a run. With no selector (unset
    /// or empty `A2M_WSL_DISTRO`) the UNC path names the distribution;
    /// otherwise the selector must agree with it (case-insensitive), and the
    /// worktree and gitdir must not name different distributions.
    pub fn resolve_distro(&self, paths: &[&Path]) -> Result<Option<String>, DispatchError> {
        let mut unc: Option<(String, String)> = None;
        for path in paths {
            let Some(distro) = unc_distro(path) else {
                continue;
            };
            if let Some((first_path, seen)) = unc.take() {
                if !seen.eq_ignore_ascii_case(&distro) {
                    return Err(DispatchError::Refused(format!(
                        "worktree distribution '{seen}' does not match gitdir distribution '{distro}' (from {first_path} and {})",
                        path.display(),
                    )));
                }
                unc = Some((first_path, seen));
                continue;
            }
            unc = Some((path.display().to_string(), distro));
        }
        let selector = self.distro.as_deref().filter(|d| !d.is_empty());
        match (selector, unc) {
            (Some(selector), Some((path, distro))) if !selector.eq_ignore_ascii_case(&distro) => {
                Err(DispatchError::Refused(format!(
                    "A2M_WSL_DISTRO '{selector}' does not match WSL distribution '{distro}' from {path}",
                )))
            }
            (Some(selector), _) => Ok(Some(selector.to_owned())),
            (None, unc) => Ok(unc.map(|(_, distro)| distro)),
        }
    }

    pub fn wsl_argv(
        &self,
        worktree: &Path,
        git_dir: &Path,
        script: &str,
        args: &[String],
        timeout: Option<Duration>,
    ) -> Result<Vec<String>, DispatchError> {
        let distro = self.resolve_distro(&[worktree, git_dir])?;
        let worktree = to_wsl_path(worktree)?;
        let git_dir = to_wsl_path(git_dir)?;
        let mut argv = Self::prefix_for(distro.as_deref());
        argv.extend([
            "--cd".into(),
            worktree.clone(),
            // Not `--`: that goes through the default Linux shell, which would
            // expand `$` in the script before bash sees it.
            "--exec".into(),
            "env".into(),
            format!("GIT_DIR={git_dir}"),
            format!("GIT_WORK_TREE={worktree}"),
        ]);
        if let Some(limit) = timeout {
            argv.extend([
                "timeout".into(),
                "-k".into(),
                "30s".into(),
                format!("{}s", limit.as_secs_f64()),
            ]);
        }
        argv.extend(["bash".into(), "-c".into(), script.into(), "_".into()]);
        argv.extend_from_slice(args);
        Ok(argv)
    }
}

/// Match the Windows checkout's conversion rules without modifying shared Git
/// config. Restrict values before embedding them in the fixed shell prelude.
fn git_config_script(autocrlf: &str, eol: &str, script: &str) -> io::Result<String> {
    if !matches!(autocrlf, "true" | "false" | "input") || !matches!(eol, "lf" | "crlf" | "native") {
        return Err(io::Error::other(
            "unsupported Git line-ending configuration",
        ));
    }
    let eol = if eol == "native" { "crlf" } else { eol };
    Ok(format!(
        "export GIT_CONFIG_COUNT=2 GIT_CONFIG_KEY_0=core.autocrlf GIT_CONFIG_VALUE_0={autocrlf} GIT_CONFIG_KEY_1=core.eol GIT_CONFIG_VALUE_1={eol}\n{script}"
    ))
}

fn git_value(worktree: &Path, args: &[&str], default: Option<&str>) -> io::Result<String> {
    let output = Command::new("git")
        .current_dir(worktree)
        .args(args)
        .output()?;
    if output.status.code() == Some(1)
        && let Some(default) = default
    {
        return Ok(default.to_owned());
    }
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr)
                .trim_end()
                .to_owned(),
        ));
    }
    String::from_utf8(output.stdout)
        .map(|value| value.trim_end_matches(['\r', '\n']).to_owned())
        .map_err(io::Error::other)
}

impl Launcher for Wsl {
    fn run(
        &self,
        worktree: &Path,
        script: &str,
        args: &[String],
        timeout: Option<Duration>,
        log: &Path,
    ) -> io::Result<i32> {
        // Ask Windows Git for the actual gitdir: linked worktree names can
        // acquire numeric suffixes, and validation also probes the main repo.
        let git_dir = git_value(worktree, &["rev-parse", "--absolute-git-dir"], None)?;
        let autocrlf = git_value(
            worktree,
            &["config", "--type=bool-or-str", "--get", "core.autocrlf"],
            Some("false"),
        )?;
        let eol = git_value(worktree, &["config", "--get", "core.eol"], Some("native"))?;
        let script = git_config_script(&autocrlf, &eol, script)?;
        let git_dir_path = Path::new(&git_dir);
        let distro = self
            .resolve_distro(&[worktree, git_dir_path])
            .map_err(io::Error::other)?;
        let mut argv = self
            .wsl_argv(worktree, git_dir_path, &script, args, timeout)
            .map_err(io::Error::other)?;
        // Tag every process in this run after GIT_WORK_TREE, so cleanup finds
        // even descendants that left timeout's process group or rewrote argv.
        let token = new_run_id();
        let env_pos = argv
            .iter()
            .position(|arg| arg.starts_with("GIT_WORK_TREE="))
            .ok_or_else(|| io::Error::other("missing GIT_WORK_TREE in WSL argv"))?;
        argv.insert(env_pos + 1, format!("A2M_RUN_ID={token}"));
        let stdout = OpenOptions::new().create(true).append(true).open(log)?;
        let mut command = self.command_for(distro.as_deref());
        // wsl_argv starts with wsl.exe and the resolved distribution selector.
        let cd_pos = argv
            .iter()
            .position(|arg| arg == "--cd")
            .ok_or_else(|| io::Error::other("missing --cd in WSL argv"))?;
        command.args(&argv[cd_pos..]);
        let mut child = command
            .current_dir(worktree)
            .stdin(Stdio::null())
            .stdout(stdout.try_clone()?)
            .stderr(stdout)
            .spawn()?;
        let Some(limit) = timeout else {
            return child.wait().map(|status| status.code().unwrap_or(137));
        };
        let mut cleanup = self.command_for(distro.as_deref());
        cleanup
            .args(["--exec", "bash", "-c", CLEANUP_SCRIPT, "_", &token])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let log_path = log.to_path_buf();
        std::thread::spawn(move || {
            watch_worker(
                &mut child,
                &mut cleanup,
                &token,
                &log_path,
                limit.saturating_add(Duration::from_secs(60)),
            )
        })
        .join()
        .map_err(|_| io::Error::other("launcher watchdog panicked"))?
    }
}

fn watch_worker(
    child: &mut Child,
    cleanup: &mut Command,
    token: &str,
    log: &Path,
    deadline: Duration,
) -> io::Result<i32> {
    let started = Instant::now();
    loop {
        let status = match child.try_wait() {
            Ok(status) => status,
            Err(error) => {
                run_cleanup(cleanup, token, log)?;
                return Err(error);
            }
        };
        if let Some(status) = status {
            let code = status.code().unwrap_or(137);
            if code == 124 || code == 137 {
                // A descendant may have left timeout's process group.
                run_cleanup(cleanup, token, log)?;
            }
            return Ok(code);
        }
        if started.elapsed() >= deadline {
            let stopped = child.kill();
            // Cleanup must still run if terminating the Windows transport
            // fails. Do not introduce an unbounded wait after the watchdog.
            let _ = child.try_wait();
            run_cleanup(cleanup, token, log)?;
            stopped?;
            return Ok(137);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Tag for the processes of one run: owning pid, wall clock and a counter.
static RUN_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn new_run_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let count = RUN_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{nanos}-{count}", std::process::id())
}

/// One fixed cleanup script, run as `wsl.exe [-d d] --exec bash -c <script>
/// _ <token>`. It finds processes whose `/proc/<pid>/environ` holds exactly
/// the NUL-delimited entry `A2M_RUN_ID=<token>` (never argv, so a detached
/// worker that rewrote its command line is still found, and a bystander
/// whose argv merely contains the path is not), sends TERM, waits a bounded
/// time, sends KILL, and exits 0 only when none remain. The script's own
/// environment never carries the tag, and it also skips its own pid, so it
/// cannot match itself. Processes that exit during the scan are fine.
pub(crate) const CLEANUP_SCRIPT: &str = r#"token=$1
self=$$
# The scanner's children must not inherit a tag from its caller either.
unset A2M_RUN_ID
[[ -d /proc/self ]] || exit 1
command -v grep >/dev/null || exit 1
trap 'kill -KILL "$control" 2>/dev/null || true; wait "$control" 2>/dev/null || true' EXIT
trap 'exit 1' HUP INT TERM
env A2M_RUN_ID="$token" sleep 60 &
control=$!
match() {
  local scanner=$BASHPID
  # grep scans binary environments in one pass; -z and -x match a complete
  # NUL-delimited entry. Exits and protected system environments are normal.
  # Same-user non-dumpable processes also have unreadable environ and are
  # not detected: an accepted limit (ssh-agent and gpg-agent are normally unreadable).
  grep -l -z -x -F -e "A2M_RUN_ID=$token" /proc/[0-9]*/environ 2>/dev/null | {
    local found=0
    while IFS= read -r f; do
      pid=${f#/proc/}
      pid=${pid%/environ}
      if [[ $pid == "$control" ]]; then found=1; continue; fi
      if [[ $pid == "$self" || $pid == "$scanner" || $pid == "$BASHPID" ]]; then continue; fi
      printf '%s\n' "$pid"
    done
    [[ $found == 1 ]]
  }
}
i=0
until pids=$(match); do
  if [ $i -ge 20 ]; then exit 1; fi
  sleep 0.1 || exit 1
  i=$((i + 1))
done
if [ -z "$pids" ]; then exit 0; fi
kill -TERM $pids 2>/dev/null || true
i=0
while [ $i -lt 20 ]; do
  sleep 0.1 || exit 1
  pids=$(match) || exit 1
  if [ -z "$pids" ]; then exit 0; fi
  i=$((i + 1))
done
kill -KILL $pids 2>/dev/null || true
sleep 0.5 || exit 1
pids=$(match) || exit 1
if [ -z "$pids" ]; then exit 0; fi
exit 1
"#;

/// Run the fixed cleanup script and confirm nothing with this run's tag is
/// left. The wait is bounded on the Windows side as well. On failure a clear
/// line is appended to the worker log and an error is returned, so
/// `run_foreground` refuses to commit a tree that may still be changing.
fn run_cleanup(cleanup: &mut Command, token: &str, log: &Path) -> io::Result<()> {
    let result = (|| {
        let mut killer = cleanup.spawn()?;
        let started = Instant::now();
        loop {
            match killer.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(status)) => {
                    return Err(io::Error::other(format!("cleanup exited {status}")));
                }
                Ok(None) if started.elapsed() < Duration::from_secs(15) => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                outcome => {
                    let _ = killer.kill();
                    // Do not block past the Windows-side deadline on a failed
                    // termination. A failed wait must use the same log path.
                    let _ = killer.try_wait();
                    return match outcome {
                        Err(error) => Err(error),
                        _ => Err(io::Error::new(io::ErrorKind::TimedOut, "cleanup timed out")),
                    };
                }
            }
        }
    })();
    let Err(error) = result else { return Ok(()) };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
        let _ = writeln!(
            file,
            "agent-dispatch: WSL cleanup could not confirm all worker processes stopped (A2M_RUN_ID={token}): {error}; refusing to commit a tree that may still be changing"
        );
    }
    Err(io::Error::other(format!(
        "WSL cleanup could not confirm all worker processes stopped: {error}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_spawn_failure_returns_err_and_logs() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("worker.log");
        let mut cleanup = Command::new(tmp.path().join("missing-wsl.exe"));
        assert!(run_cleanup(&mut cleanup, "spawn-failure", &log).is_err());
        let text = std::fs::read_to_string(log).expect("cleanup failure must be logged");
        assert!(text.contains("could not confirm all worker processes stopped"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn cleanup_does_not_match_itself_or_its_scanner() {
        let token = new_run_id();
        let _sweep = Sweep(token.clone());
        let mut cleanup = TestChild(
            Command::new("bash")
                .args(["-c", CLEANUP_SCRIPT, "_", &token])
                .env("A2M_RUN_ID", &token)
                .env_remove("BASH_ENV")
                .spawn()
                .unwrap(),
        );
        let status = wait_for_exit(&mut cleanup, Duration::from_secs(10));
        assert!(status.success(), "{status:?}");
        assert!(token_pids(&token).is_empty(), "control leaked");
    }

    #[cfg(unix)]
    #[test]
    fn watchdog_cleans_up_and_refuses_failed_cleanup() {
        let tmp = tempfile::tempdir().unwrap();
        let marker = tmp.path().join("cleaned");
        let log = tmp.path().join("worker.log");
        for cleanup_code in ["0", "1"] {
            let mut worker = TestChild(Command::new("sleep").arg("60").spawn().unwrap());
            let mut cleanup = Command::new("bash");
            cleanup.args([
                "-c",
                "printf cleaned > \"$1\"; exit \"$2\"",
                "_",
                marker.to_str().unwrap(),
                cleanup_code,
            ]);
            let result = watch_worker(
                &mut worker.0,
                &mut cleanup,
                "watchdog-test",
                &log,
                Duration::ZERO,
            );
            assert_eq!(std::fs::read_to_string(&marker).unwrap(), "cleaned");
            std::fs::remove_file(&marker).unwrap();
            if cleanup_code == "0" {
                assert_eq!(result.unwrap(), 137);
            } else {
                assert!(result.is_err());
                assert!(
                    std::fs::read_to_string(&log)
                        .unwrap()
                        .contains("could not confirm")
                );
            }
        }
    }

    #[test]
    fn windows_environment_is_not_forwarded() {
        let launcher = Wsl { distro: None };
        let command = launcher.command_for(None);
        let overrides: std::collections::BTreeMap<_, _> = command.get_envs().collect();
        assert_eq!(
            overrides.get(std::ffi::OsStr::new("WSLENV")),
            Some(&Some(std::ffi::OsStr::new("")))
        );
        assert_eq!(
            overrides.get(std::ffi::OsStr::new("AGENT2MIND_STATE")),
            Some(&None)
        );
        assert_eq!(command.get_args().count(), 0);
    }

    #[test]
    fn windows_git_line_endings() {
        let script = git_config_script("true", "native", "git config core.autocrlf").unwrap();
        assert!(script.contains("GIT_CONFIG_VALUE_0=true"));
        assert!(script.contains("GIT_CONFIG_VALUE_1=crlf"));
        assert!(
            git_config_script("input", "lf", "true")
                .unwrap()
                .contains("GIT_CONFIG_VALUE_1=lf")
        );
        assert!(git_config_script("false; echo unsafe", "lf", "true").is_err());
        assert!(git_config_script("false", "$(unsafe)", "true").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn wsl_git_sees_clean_windows_worktree() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let git = |args: &[&str]| {
            let output = Command::new("git")
                .current_dir(root)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8(output.stdout).unwrap()
        };
        git(&["init", "-q"]);
        git(&["config", "user.name", "Test"]);
        git(&["config", "user.email", "test@localhost"]);
        git(&["config", "commit.gpgsign", "false"]);
        git(&["config", "core.autocrlf", "false"]);
        std::fs::write(root.join("text.txt"), "first\nsecond\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "initial"]);
        let worktree = root.join("worktree with spaces");
        git(&[
            "-c",
            "core.autocrlf=true",
            "worktree",
            "add",
            "-qb",
            "worker",
            worktree.to_str().unwrap(),
        ]);
        assert_eq!(
            std::fs::read(worktree.join("text.txt")).unwrap(),
            b"first\r\nsecond\r\n"
        );
        let git_dir = git_value(&worktree, &["rev-parse", "--absolute-git-dir"], None).unwrap();
        // Linux's unaligned setting really does report this checkout dirty.
        assert!(
            !git_value(&worktree, &["status", "--porcelain"], None)
                .unwrap()
                .is_empty()
        );
        let script = git_config_script("true", "native", "git status --porcelain").unwrap();
        let output = Command::new("bash")
            .args(["-c", &script])
            .current_dir(&worktree)
            .env("GIT_DIR", &git_dir)
            .env("GIT_WORK_TREE", &worktree)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env_remove("BASH_ENV")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        assert!(git_dir.ends_with(".git/worktrees/worktree-with-spaces"));
    }

    #[cfg(unix)]
    #[test]
    fn launcher_runs_and_preserves_exit_code() {
        // Isolate PATH changes in a child test process, as in tests/launch.rs.
        const NAME: &str = "wsl::tests::launcher_runs_and_preserves_exit_code";
        if std::env::var("A2M_WSL_TEST_CHILD").as_deref() != Ok(NAME) {
            use std::os::unix::fs::PermissionsExt;
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path();
            let fake = root.join("wsl.exe");
            std::fs::write(
                &fake,
                r#"#!/bin/bash
set -eu
[[ -z ${WSLENV:-} && ! -v AGENT2MIND_STATE ]]
if [[ ${1:-} == -d ]]; then [[ $2 == 'Test Distro' ]]; shift 2; fi
[[ $1 == --cd ]]; cd "$2"; shift 2
[[ $1 == --exec ]]; shift
exec "$@"
"#,
            )
            .unwrap();
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
            let paths = std::env::join_paths(
                std::iter::once(root.to_path_buf())
                    .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
            )
            .unwrap();
            let status = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", NAME, "--nocapture"])
                .env("A2M_WSL_TEST_CHILD", NAME)
                .env("PATH", paths)
                .env("WSLENV", "OPENAI_API_KEY:AGENT2MIND_STATE/p")
                .env("OPENAI_API_KEY", "windows-secret-marker")
                .env("AGENT2MIND_STATE", "windows-private-state")
                .env_remove("BASH_ENV")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert!(
            Command::new("git")
                .current_dir(root)
                .args(["init", "-q"])
                .status()
                .unwrap()
                .success()
        );
        assert!(
            Command::new("git")
                .current_dir(root)
                .args(["config", "core.autocrlf", "YES"])
                .status()
                .unwrap()
                .success()
        );
        for distro in [None, Some("Test Distro".into())] {
            for timeout in [None, Some(Duration::from_secs(5))] {
                let log = root.join("worker.log");
                std::fs::write(&log, "existing\n").unwrap();
                let rc = Wsl {
                    distro: distro.clone(),
                }
                .run(
                    root,
                    "printf '%s' \"$1\"; printf 'stderr-marker' >&2; exit 3",
                    &["a 'quote' $value\nünï".into()],
                    timeout,
                    &log,
                )
                .unwrap();
                assert_eq!(rc, 3);
                assert_eq!(
                    std::fs::read_to_string(log).unwrap(),
                    "existing\na 'quote' $value\nünïstderr-marker"
                );
            }
        }
    }

    #[test]
    fn drive_paths() {
        for path in [r"C:\a b\c", "C:/a b/c", r"C:/a b\c", r"\\?\C:\a b\c"] {
            assert_eq!(to_wsl_path(Path::new(path)).unwrap(), "/mnt/c/a b/c");
        }
        assert_eq!(to_wsl_path(Path::new("D:/")).unwrap(), "/mnt/d/");
        for path in ["", "relative/path", "C:relative", r"\\?\UNC\server\share"] {
            assert!(to_wsl_path(Path::new(path)).is_err(), "{path}");
        }
    }

    #[test]
    fn lowercases_drive_letter() {
        assert_eq!(to_wsl_path(Path::new("Z:/repo")).unwrap(), "/mnt/z/repo");
        assert_eq!(to_wsl_path(Path::new("z:/repo")).unwrap(), "/mnt/z/repo");
    }

    #[test]
    fn wsl_unc_path() {
        for path in [
            r"\\wsl.localhost\Ubuntu\home\ana\x",
            "//wsl.localhost/Ubuntu/home/ana/x",
            r"\\wsl$\Ubuntu\home/ana\x",
            r"\\?\UNC\wsl.localhost\Ubuntu\home\ana\x",
        ] {
            assert_eq!(to_wsl_path(Path::new(path)).unwrap(), "/home/ana/x");
        }
        assert_eq!(
            to_wsl_path(Path::new(r"\\wsl.localhost\Ubuntu")).unwrap(),
            "/"
        );
        assert!(to_wsl_path(Path::new(r"\\wsl.localhost\")).is_err());
    }

    #[test]
    fn other_unc_rejected() {
        assert!(to_wsl_path(Path::new(r"\\server\share\x")).is_err());
        assert!(to_wsl_path(Path::new("//server/share/x")).is_err());
    }

    #[test]
    fn spaces_stay_one_arg() {
        let argv = Wsl {
            distro: Some("Ubuntu Test".into()),
        }
        .wsl_argv(
            Path::new(r"C:\Users\Ana Maria\src\x"),
            Path::new(r"C:\Users\Ana Maria\src\main\.git\worktrees\x"),
            "printf '%s' \"$1\"",
            &["a 'quoted' $value\nünï".into()],
            None,
        )
        .unwrap();
        assert_eq!(argv[2], "Ubuntu Test");
        assert_eq!(argv[4], "/mnt/c/Users/Ana Maria/src/x");
        assert_eq!(
            argv[7],
            "GIT_DIR=/mnt/c/Users/Ana Maria/src/main/.git/worktrees/x"
        );
        assert_eq!(argv.last().unwrap(), "a 'quoted' $value\nünï");
    }

    #[test]
    fn argv_shape() {
        for distro in [None, Some("Ubuntu".to_owned())] {
            for timeout in [None, Some(Duration::from_millis(1500))] {
                let launcher = Wsl {
                    distro: distro.clone(),
                };
                let argv = launcher
                    .wsl_argv(
                        Path::new(r"C:\wt\x"),
                        Path::new(r"C:\repo\.git\worktrees\x"),
                        "echo \"$1\"",
                        &["agent".into()],
                        timeout,
                    )
                    .unwrap();
                let mut expected = vec!["wsl.exe"];
                if distro.is_some() {
                    expected.extend(["-d", "Ubuntu"]);
                }
                expected.extend([
                    "--cd",
                    "/mnt/c/wt/x",
                    "--exec",
                    "env",
                    "GIT_DIR=/mnt/c/repo/.git/worktrees/x",
                    "GIT_WORK_TREE=/mnt/c/wt/x",
                ]);
                if timeout.is_some() {
                    expected.extend(["timeout", "-k", "30s", "1.5s"]);
                }
                expected.extend(["bash", "-c", "echo \"$1\"", "_", "agent"]);
                assert_eq!(argv, expected);
            }
        }
    }

    #[test]
    fn no_secrets_in_argv() {
        let mut env = Env::default();
        env.0
            .insert("OPENAI_API_KEY".into(), "secret-marker".into());
        env.0
            .insert("AGENT2MIND_STATE".into(), r"C:\private-state".into());
        for distro in [None, Some(""), Some("Debian")] {
            env.0.remove("A2M_WSL_DISTRO");
            if let Some(value) = distro {
                env.0.insert("A2M_WSL_DISTRO".into(), value.into());
            }
            let launcher = Wsl::from_env(&env);
            assert_eq!(launcher.distro.as_deref(), distro.filter(|v| !v.is_empty()));
            let argv = launcher
                .wsl_argv(
                    Path::new("C:/wt"),
                    Path::new("C:/repo/.git"),
                    "true",
                    &[],
                    None,
                )
                .unwrap();
            assert!(
                !argv
                    .iter()
                    .any(|arg| arg.contains("secret-marker") || arg.contains("private-state"))
            );
        }
    }

    fn wsl_with(selector: Option<&str>) -> Wsl {
        Wsl {
            distro: selector.map(str::to_owned),
        }
    }

    #[test]
    fn unc_distro_cases() {
        for path in [
            r"C:\a\b",
            "C:/a/b",
            "/mnt/c/a",
            "/home/ana/repo",
            r"\\server\share\x",
            "//server/share/x",
            r"\\wsl.localhost\",
            "relative/path",
        ] {
            assert_eq!(unc_distro(Path::new(path)), None, "{path}");
        }
        for path in [
            r"\\wsl.localhost\Ubuntu\home\ana\repo",
            "//wsl.localhost/Ubuntu/home/ana/repo",
            r"\\wsl$\Ubuntu\home/ana\repo",
            r"\\?\UNC\wsl.localhost\Ubuntu\home\ana\repo",
        ] {
            assert_eq!(
                unc_distro(Path::new(path)),
                Some("Ubuntu".to_owned()),
                "{path}"
            );
        }
        assert_eq!(
            unc_distro(Path::new(r"\\WSl.LOCALHOST\Debian\home\ana")),
            Some("Debian".to_owned())
        );
    }

    #[test]
    fn resolve_distro_cases() {
        let unc = Path::new(r"\\wsl.localhost\Ubuntu\home\ana\repo");
        let unc_git = Path::new(r"\\wsl.localhost\Ubuntu\home\ana\repo\.git");
        let unc_upper = Path::new(r"\\wsl.localhost\UBUNTU\home\ana\repo\.git");
        let unc_other = Path::new(r"\\wsl.localhost\Debian\home\ana\repo\.git");
        let drive = Path::new(r"C:\wt\x");
        let drive_git = Path::new(r"C:\repo\.git\worktrees\x");
        // No selector: the UNC path names the distribution.
        assert_eq!(
            wsl_with(None).resolve_distro(&[unc, unc_git]).unwrap(),
            Some("Ubuntu".to_owned())
        );
        // An empty selector counts as unset.
        assert_eq!(
            wsl_with(Some("")).resolve_distro(&[unc, unc_git]).unwrap(),
            Some("Ubuntu".to_owned())
        );
        // A matching selector wins, case-insensitively, keeping its spelling.
        assert_eq!(
            wsl_with(Some("Ubuntu"))
                .resolve_distro(&[unc, unc_git])
                .unwrap(),
            Some("Ubuntu".to_owned())
        );
        assert_eq!(
            wsl_with(Some("ubuntu"))
                .resolve_distro(&[unc, unc_git])
                .unwrap(),
            Some("ubuntu".to_owned())
        );
        // Drive paths stay on the default distribution; a selector applies.
        assert_eq!(
            wsl_with(None).resolve_distro(&[drive, drive_git]).unwrap(),
            None
        );
        assert_eq!(
            wsl_with(Some("Debian"))
                .resolve_distro(&[drive, drive_git])
                .unwrap(),
            Some("Debian".to_owned())
        );
        // Worktree and gitdir agreeing case-insensitively is fine.
        assert_eq!(
            wsl_with(None).resolve_distro(&[unc, unc_upper]).unwrap(),
            Some("Ubuntu".to_owned())
        );
        // Both mismatches name both distributions.
        let err = wsl_with(Some("Debian"))
            .resolve_distro(&[unc, unc_git])
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("Debian") && msg.contains("Ubuntu"), "{msg}");
        let err = wsl_with(None)
            .resolve_distro(&[unc, unc_other])
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("Ubuntu") && msg.contains("Debian"), "{msg}");
    }

    #[test]
    fn wsl_argv_uses_unc_distro() {
        let unc = r"\\wsl.localhost\Ubuntu\home\ana\repo";
        let unc_git = r"\\wsl.localhost\Ubuntu\home\ana\repo\.git";
        for selector in [None, Some(""), Some("Ubuntu"), Some("UBUNTU")] {
            let argv = wsl_with(selector)
                .wsl_argv(Path::new(unc), Path::new(unc_git), "true", &[], None)
                .unwrap();
            let expected = selector.filter(|s| !s.is_empty()).unwrap_or("Ubuntu");
            assert_eq!(argv[0], "wsl.exe");
            assert_eq!(argv[1], "-d");
            assert_eq!(argv[2], expected);
            assert_eq!(argv[3], "--cd");
            assert_eq!(argv[4], "/home/ana/repo");
            assert_eq!(argv[5], "--exec");
            // Still --exec, never the default shell; no run tag here.
            assert!(!argv.contains(&"--".to_owned()));
            assert!(!argv.iter().any(|arg| arg.starts_with("A2M_RUN_ID=")));
        }
        let err = wsl_with(Some("Debian"))
            .wsl_argv(Path::new(unc), Path::new(unc_git), "true", &[], None)
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("Debian") && msg.contains("Ubuntu"), "{msg}");
        let err = wsl_with(None)
            .wsl_argv(
                Path::new(unc),
                Path::new(r"\\wsl.localhost\Debian\home\ana\repo\.git"),
                "true",
                &[],
                None,
            )
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("Ubuntu") && msg.contains("Debian"), "{msg}");
    }

    #[cfg(unix)]
    fn token_pids(token: &str) -> Vec<u32> {
        let needle = format!("A2M_RUN_ID={token}");
        let mut found = Vec::new();
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return found;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid): Option<u32> = name.to_str().and_then(|s| s.parse().ok()) else {
                continue;
            };
            if pid == std::process::id() {
                continue;
            }
            let Ok(bytes) = std::fs::read(entry.path().join("environ")) else {
                continue;
            };
            if bytes
                .split(|byte| *byte == 0)
                .any(|field| field == needle.as_bytes())
            {
                found.push(pid);
            }
        }
        found
    }

    /// Kill every process carrying `token`, so a failed assertion cannot leak
    /// sleepers into later tests.
    #[cfg(unix)]
    struct Sweep(String);

    #[cfg(unix)]
    impl Drop for Sweep {
        fn drop(&mut self) {
            for pid in token_pids(&self.0) {
                let _ = Command::new("sh")
                    .args(["-c", &format!("kill -KILL {pid} 2>/dev/null")])
                    .status();
            }
        }
    }

    #[cfg(unix)]
    struct TestChild(std::process::Child);

    #[cfg(unix)]
    impl Drop for TestChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[cfg(unix)]
    fn wait_for_exit(child: &mut TestChild, deadline: Duration) -> std::process::ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                return status;
            }
            assert!(
                start.elapsed() < deadline,
                "child did not exit before deadline"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn cleanup_script_rejects_broken_scans() {
        use std::os::unix::fs::PermissionsExt;

        let real_grep = Command::new("bash")
            .args(["-c", "command -v grep"])
            .env_remove("BASH_ENV")
            .output()
            .unwrap();
        assert!(real_grep.status.success());
        let real_grep = String::from_utf8(real_grep.stdout).unwrap();
        // Fail immediately, or after cleanup has already used healthy scans.
        for healthy_scans in [0, 2] {
            let tmp = tempfile::tempdir().unwrap();
            let token = new_run_id();
            let _sweep = Sweep(token.clone());
            let ready = tmp.path().join("ready");
            let mut worker = TestChild(
                Command::new("bash")
                    .args(["-c", "trap '' TERM; : > \"$1\"; exec sleep 60", "_"])
                    .arg(&ready)
                    .env("A2M_RUN_ID", &token)
                    .env_remove("BASH_ENV")
                    .spawn()
                    .unwrap(),
            );
            let start = Instant::now();
            while !ready.exists() {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(20));
            }
            let grep = tmp.path().join("grep");
            std::fs::write(
                &grep,
                "#!/bin/bash\nread -r remaining < \"$GREP_STATE\"\n\
                 (( remaining > 0 )) || exit 2\n\
                 printf '%s\\n' \"$((remaining - 1))\" > \"$GREP_STATE\"\n\
                 exec \"$REAL_GREP\" \"$@\"\n",
            )
            .unwrap();
            std::fs::set_permissions(&grep, std::fs::Permissions::from_mode(0o755)).unwrap();
            let state = tmp.path().join("scans");
            std::fs::write(&state, healthy_scans.to_string()).unwrap();
            let paths = std::env::join_paths(
                std::iter::once(tmp.path().to_path_buf())
                    .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
            )
            .unwrap();
            let mut cleanup = TestChild(
                Command::new("bash")
                    .args(["-c", CLEANUP_SCRIPT, "_", &token])
                    .env("PATH", paths)
                    .env("GREP_STATE", &state)
                    .env("REAL_GREP", real_grep.trim())
                    .env_remove("BASH_ENV")
                    .spawn()
                    .unwrap(),
            );
            let status = wait_for_exit(&mut cleanup, Duration::from_secs(10));
            assert!(worker.0.try_wait().unwrap().is_none(), "worker exited");
            assert!(
                !status.success(),
                "broken scan reported success ({healthy_scans})"
            );
            assert_eq!(token_pids(&token), vec![worker.0.id()], "control leaked");
        }
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_script_kills_tagged_leaves_bystanders() {
        let token = format!("wsl-cleanup-{}", new_run_id());
        let other = format!("{token}-other");
        assert_ne!(token, other);
        let _sweep_tagged = Sweep(token.clone());
        let _sweep_other = Sweep(other.clone());
        let marker = format!("/tmp/wsl-cleanup-marker-{}", std::process::id());

        // Detached grandchild whose argv carries no path. Retain its parent
        // to reap it rather than leaving a zombie with the host's PID 1.
        let mut detached = TestChild(
            Command::new("bash")
                .args([
                    "-c",
                    &format!("setsid env A2M_RUN_ID={token} sleep 60 & wait"),
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        // TERM ignorer under the same tag: only KILL stops it.
        let tmp = tempfile::tempdir().unwrap();
        let ready = tmp.path().join("ready");
        let mut ignorer = TestChild(
            Command::new("env")
                .args([
                    format!("A2M_RUN_ID={token}"),
                    "bash".into(),
                    "-c".into(),
                    "trap '' TERM; : > \"$1\"; exec sleep 60".into(),
                    "_".into(),
                    ready.to_str().unwrap().into(),
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        // Same tag, already exited: fine.
        assert!(
            Command::new("env")
                .args([format!("A2M_RUN_ID={token}"), "true".into()])
                .status()
                .unwrap()
                .success()
        );
        // Bystanders: a different tag, an argv containing a worktree-like
        // path, and a near-miss variable name. All must survive.
        let mut bystander = TestChild(
            Command::new("env")
                .args([format!("A2M_RUN_ID={other}"), "sleep".into(), "60".into()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let mut decoy = TestChild(
            Command::new("bash")
                .args(["-c", &format!("exec -a '{marker} sleep' sleep 60")])
                .env("A2M_RUN_ID", &other)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let mut similar = TestChild(
            Command::new("env")
                .args([format!("A2M_RUN_ID2={token}"), "sleep".into(), "60".into()])
                .env("UNRELATED", format!("value\nA2M_RUN_ID={token}"))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        // Wait for the detached grandchild to appear.
        let start = Instant::now();
        while token_pids(&token).len() < 2 || !ready.exists() || token_pids(&other).len() < 2 {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "detached worker never appeared"
            );
            std::thread::sleep(Duration::from_millis(20));
        }

        let start = Instant::now();
        let mut cleanup = TestChild(
            Command::new("bash")
                .args(["-c", CLEANUP_SCRIPT, "_", &token])
                .env_remove("BASH_ENV")
                .stdin(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let status = wait_for_exit(&mut cleanup, Duration::from_secs(10));
        let elapsed = start.elapsed();
        assert!(status.success(), "cleanup failed: {status:?}");
        assert!(
            elapsed < Duration::from_secs(10),
            "cleanup took too long: {elapsed:?}"
        );
        assert!(token_pids(&token).is_empty());
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            wait_for_exit(&mut ignorer, Duration::from_secs(10)).signal(),
            Some(9)
        );
        assert!(wait_for_exit(&mut detached, Duration::from_secs(10)).success());
        // Bystanders are untouched.
        assert_eq!(token_pids(&other).len(), 2);
        for child in [&mut bystander, &mut decoy, &mut similar] {
            assert!(child.0.try_wait().unwrap().is_none(), "bystander exited");
        }
    }

    #[cfg(unix)]
    fn write_fake_wsl(root: &std::path::Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let fake = root.join("wsl.exe");
        std::fs::write(&fake, body).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    fn spawn_isolated_child(name: &str, root: &std::path::Path, extra_env: &[(&str, String)]) {
        let paths = std::env::join_paths(
            std::iter::once(root.to_path_buf())
                .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
        )
        .unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", name, "--nocapture"])
            .env("A2M_WSL_TEST_CHILD", name)
            .env("PATH", paths)
            .env("WSLENV", "")
            .env("AGENT2MIND_STATE", "/nonexistent")
            .env_remove("BASH_ENV")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
        for (key, value) in extra_env {
            command.env(key, value);
        }
        let status = command.status().unwrap();
        assert!(status.success(), "isolated test {name} failed");
    }

    #[cfg(unix)]
    fn init_git_repo(root: &std::path::Path) {
        for args in [
            vec!["init", "-q"],
            vec!["config", "user.name", "Test"],
            vec!["config", "user.email", "test@localhost"],
            vec!["config", "commit.gpgsign", "false"],
            vec!["config", "core.autocrlf", "false"],
        ] {
            assert!(
                Command::new("git")
                    .current_dir(root)
                    .args(&args)
                    .status()
                    .unwrap()
                    .success()
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn run_inserts_unique_run_id_after_git_work_tree() {
        const NAME: &str = "wsl::tests::run_inserts_unique_run_id_after_git_work_tree";
        if std::env::var("A2M_WSL_TEST_CHILD").as_deref() != Ok(NAME) {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path();
            write_fake_wsl(
                root,
                r#"#!/bin/bash
set -eu
if [[ ${1:-} == -d ]]; then shift 2; fi
[[ ${1:-} == --cd ]]
cd "$2"; shift 2
printf '%s\0' "$@" > "$FAKE_ARGV_DIR/capture-$BASHPID.bin"
[[ ${1:-} == --exec ]]; shift
exec "$@"
"#,
            );
            let argv_dir = root.join("argv");
            std::fs::create_dir(&argv_dir).unwrap();
            spawn_isolated_child(
                NAME,
                root,
                &[("FAKE_ARGV_DIR", argv_dir.to_str().unwrap().to_owned())],
            );
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        init_git_repo(root);
        let argv_dir_string = std::env::var("FAKE_ARGV_DIR").unwrap();
        let argv_dir = std::path::Path::new(&argv_dir_string);
        let mut tags = Vec::new();
        for _ in 0..2 {
            let log = root.join("worker.log");
            let rc = Wsl { distro: None }
                .run(root, "exit \"$1\"", &["0".into()], None, &log)
                .unwrap();
            assert_eq!(rc, 0);
        }
        let mut captures: Vec<_> = std::fs::read_dir(argv_dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        captures.sort();
        assert_eq!(captures.len(), 2);
        for capture in captures {
            let bytes = std::fs::read(&capture).unwrap();
            let argv: Vec<String> = bytes
                .split(|byte| *byte == 0)
                .filter(|field| !field.is_empty())
                .map(|field| String::from_utf8(field.to_vec()).unwrap())
                .collect();
            // --exec, never the default shell.
            assert!(argv.contains(&"--exec".to_owned()));
            assert!(!argv.contains(&"--".to_owned()));
            // wsl_argv itself carries no tag; run() inserts exactly one.
            let tag_count = argv
                .iter()
                .filter(|arg| arg.starts_with("A2M_RUN_ID="))
                .count();
            assert_eq!(tag_count, 1);
            let tag_pos = argv
                .iter()
                .position(|arg| arg.starts_with("A2M_RUN_ID="))
                .unwrap();
            let tree_pos = argv
                .iter()
                .position(|arg| arg.starts_with("GIT_WORK_TREE="))
                .unwrap();
            assert_eq!(tag_pos, tree_pos + 1);
            let tag = argv[tag_pos].clone();
            assert!(!tags.contains(&tag), "run id reused: {tag}");
            tags.push(tag);
        }
    }

    #[cfg(unix)]
    #[test]
    fn failed_cleanup_returns_err_and_logs() {
        const NAME: &str = "wsl::tests::failed_cleanup_returns_err_and_logs";
        if std::env::var("A2M_WSL_TEST_CHILD").as_deref() != Ok(NAME) {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path();
            write_fake_wsl(
                root,
                r#"#!/bin/bash
set -eu
if [[ ${1:-} == -d ]]; then shift 2; fi
# Worker calls always carry --cd; the cleanup call never does.
if [[ ${1:-} != --cd ]]; then exit 1; fi
cd "$2"; shift 2
[[ ${1:-} == --exec ]]; shift
exec "$@"
"#,
            );
            spawn_isolated_child(NAME, root, &[]);
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        init_git_repo(root);
        let log = root.join("worker.log");
        for code in ["124", "137"] {
            std::fs::write(&log, "").unwrap();
            let err = Wsl { distro: None }
                .run(
                    root,
                    "exit \"$1\"",
                    &[code.into()],
                    Some(Duration::from_secs(5)),
                    &log,
                )
                .unwrap_err();
            assert!(
                err.to_string().contains("could not confirm"),
                "unexpected error: {err}"
            );
            let log_text = std::fs::read_to_string(&log).unwrap();
            assert!(
                log_text.contains("WSL cleanup could not confirm all worker processes stopped"),
                "log lacks cleanup line: {log_text:?}"
            );
        }
    }
}
