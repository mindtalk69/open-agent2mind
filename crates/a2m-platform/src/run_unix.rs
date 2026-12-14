use super::*;
use std::os::unix::process::CommandExt;
use std::time::Instant;

#[derive(Debug)]
pub(super) struct ProcessTree {
    pgid: libc::pid_t,
    stopped: bool,
}

impl ProcessTree {
    pub(super) fn spawn(mut cmd: Command) -> io::Result<(Child, Self)> {
        cmd.process_group(0);
        let child = cmd.spawn()?;
        let pgid = child.id() as libc::pid_t;
        Ok((
            child,
            Self {
                pgid,
                stopped: false,
            },
        ))
    }

    pub(super) fn stop(&mut self, child: &mut Child, grace: Duration) -> io::Result<ExitStatus> {
        self.signal(libc::SIGTERM)?;
        // Do not reap the leader before the final group signal: retaining its
        // PID prevents reuse of the group id, even if it exits before its kids.
        let start = Instant::now();
        while let Some(remaining) = grace.checked_sub(start.elapsed()) {
            if remaining.is_zero() {
                break;
            }
            std::thread::sleep(remaining.min(Duration::from_millis(10)));
        }
        self.signal(libc::SIGKILL)?;
        let status = child.wait()?;
        self.stopped = true;
        Ok(status)
    }

    fn signal(&self, signal: libc::c_int) -> io::Result<()> {
        // SAFETY: pgid is the positive PID of our unreaped child, placed in a
        // new group at spawn. A negative PID targets that group, not our own.
        if unsafe { libc::kill(-self.pgid, signal) } == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            Ok(())
        } else {
            Err(error)
        }
    }

    pub(super) fn cleanup(&mut self, child: &mut Child) {
        if !self.stopped {
            let _ = self.signal(libc::SIGKILL);
            let _ = child.wait();
            self.stopped = true;
        }
    }
}
