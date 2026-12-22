//! Task 1: bash launcher.
//!
//! Runs the [`crate::recipes::worker_script`] text the same way the reference
//! `cmd_run` does: `timeout -k 30s <secs>s bash -c <script> _ <args..>` with
//! the worktree as cwd, null stdin and stdout/stderr appended to the log.

use std::{io, path::Path, time::Duration};

/// Starts an agent worker and waits for it, returning its exit code.
pub trait Launcher {
    /// Run `script` with `bash -c <script> _ <args..>` in `worktree`, append
    /// stdout and stderr to `log` (created if missing), and kill the child at
    /// `timeout` when given. Returns the child's exit code unchanged, or 137
    /// when the outer watchdog kills a child that is still alive at
    /// timeout + 60 s.
    fn run(
        &self,
        worktree: &Path,
        script: &str,
        args: &[String],
        timeout: Option<Duration>,
        log: &Path,
    ) -> io::Result<i32>;
}

/// Launcher that runs the worker through the local `bash` and coreutils
/// `timeout`, mirroring the reference `cmd_run`.
pub struct LocalBash;

#[cfg(unix)]
impl Launcher for LocalBash {
    fn run(
        &self,
        worktree: &Path,
        script: &str,
        args: &[String],
        timeout: Option<Duration>,
        log: &Path,
    ) -> io::Result<i32> {
        use std::fs::OpenOptions;
        use std::os::unix::process::ExitStatusExt;
        use std::process::{Command, Stdio};

        let stdout_log = OpenOptions::new().create(true).append(true).open(log)?;
        let stderr_log = stdout_log.try_clone()?;

        let mut command = match timeout {
            Some(limit) => {
                let mut command = Command::new("timeout");
                command
                    .arg("-k")
                    .arg("30s")
                    .arg(format!("{}s", limit.as_secs()))
                    .arg("bash")
                    .arg("-c")
                    .arg(script)
                    .arg("_");
                command
            }
            None => {
                let mut command = Command::new("bash");
                command.arg("-c").arg(script).arg("_");
                command
            }
        };
        for arg in args {
            command.arg(arg);
        }

        let mut child = command
            .current_dir(worktree)
            .stdin(Stdio::null())
            .stdout(stdout_log)
            .stderr(stderr_log)
            .spawn()?;

        if let Some(limit) = timeout {
            let pid = child.id();
            let grace = limit + Duration::from_secs(60);
            std::thread::spawn(move || {
                std::thread::sleep(grace);
                let _ = Command::new("kill")
                    .arg("-9")
                    .arg(pid.to_string())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            });
        }

        let status = child.wait()?;
        if let Some(code) = status.code() {
            Ok(code)
        } else {
            Ok(status.signal().map_or(137, |signal| 128 + signal))
        }
    }
}
