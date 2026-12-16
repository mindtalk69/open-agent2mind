use std::io;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus};
use std::time::Duration;

#[cfg(unix)]
#[path = "run_unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "run_windows.rs"]
mod platform;

/// Owns a child and its descendants (a Unix process group or Windows job).
/// Descendants must not deliberately escape the group by creating a new session.
/// Dropping a handle kills the tree; `stop` also reports errors and exit status.
#[derive(Debug)]
pub struct RunHandle {
    child: Child,
    tree: platform::ProcessTree,
}

impl RunHandle {
    pub fn spawn(cmd: Command) -> io::Result<Self> {
        let (child, tree) = platform::ProcessTree::spawn(cmd)?;
        Ok(Self { child, tree })
    }

    /// Unix: SIGTERM the group, wait `grace`, then SIGKILL any survivors.
    /// Windows: terminate the job immediately; there is no SIGTERM, so `grace`
    /// is unused. Both paths reap the direct child, even if it exited earlier.
    pub fn stop(mut self, grace: Duration) -> io::Result<ExitStatus> {
        self.tree.stop(&mut self.child, grace)
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.stdout.take()
    }

    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.child.stderr.take()
    }

    pub fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.child.stdin.take()
    }
}

impl Drop for RunHandle {
    fn drop(&mut self) {
        self.tree.cleanup(&mut self.child);
    }
}
