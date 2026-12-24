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
        use std::time::Instant;

        let stdout_log = OpenOptions::new().create(true).append(true).open(log)?;
        let stderr_log = stdout_log.try_clone()?;

        let mut command = match timeout {
            Some(limit) => {
                let mut command = Command::new("timeout");
                command
                    .arg("-k")
                    .arg("30s")
                    .arg(format!("{}s", limit.as_secs_f64()))
                    .arg("bash");
                command
            }
            None => Command::new("bash"),
        };
        command.arg("-c").arg(script).arg("_").args(args);

        let mut child = command
            .current_dir(worktree)
            .stdin(Stdio::null())
            .stdout(stdout_log)
            .stderr(stderr_log)
            .spawn()?;

        let exit_code = |status: std::process::ExitStatus| {
            status
                .code()
                .unwrap_or_else(|| status.signal().map_or(137, |signal| 128 + signal))
        };
        let Some(limit) = timeout else {
            return child.wait().map(exit_code);
        };

        // The watchdog owns the unreaped Child, so it cannot kill a reused
        // PID and stops immediately when the child exits. Never wait while
        // holding a lock that would prevent the watchdog from killing it.
        std::thread::spawn(move || {
            let started = Instant::now();
            let deadline = limit.saturating_add(Duration::from_secs(60));
            loop {
                if let Some(status) = child.try_wait()? {
                    return Ok(exit_code(status));
                }
                if started.elapsed() >= deadline {
                    child.kill()?;
                    child.wait()?;
                    return Ok(137);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        })
        .join()
        .map_err(|_| io::Error::other("launcher watchdog panicked"))?
    }
}
