use super::*;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::{ChildExt, CommandExt};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation,
    QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, ResumeThread};

#[derive(Debug)]
pub(super) struct ProcessTree {
    job: OwnedHandle,
    stopped: bool,
}

impl ProcessTree {
    pub(super) fn spawn(mut cmd: Command) -> io::Result<(Child, Self)> {
        // SAFETY: Null security attributes/name create an unnamed,
        // non-inheritable job. The result is checked before taking ownership.
        let raw = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: raw is a fresh valid job handle, owned exactly once.
        let job = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: job is valid; the initialized structure and byte size match
        // JobObjectExtendedLimitInformation and outlive this call.
        if unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&limits) as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        // Suspend before assignment: a fast child cannot spawn outside the job.
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
        let mut child = cmd.spawn()?;
        // SAFETY: Both handles are live; child has not executed user code.
        if unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) } == 0 {
            let error = io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        let tree = Self {
            job,
            stopped: false,
        };
        // SAFETY: Rust owns the suspended primary thread; borrowing its handle
        // keeps it valid for the call. The workspace MSRV is Rust 1.100.
        if unsafe { ResumeThread(child.main_thread_handle().as_raw_handle()) } == u32::MAX {
            let error = io::Error::last_os_error();
            drop(tree);
            let _ = child.wait();
            return Err(error);
        }
        Ok((child, tree))
    }

    pub(super) fn stop(&mut self, child: &mut Child, _grace: Duration) -> io::Result<ExitStatus> {
        self.terminate()?;
        // Termination is asynchronous. Wait for the entire job, not only the
        // leader, before returning a successful stop.
        loop {
            let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            // SAFETY: Valid job and output buffer with matching size/class.
            if unsafe {
                QueryInformationJobObject(
                    self.job.as_raw_handle(),
                    JobObjectBasicAccountingInformation,
                    (&mut info as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                    std::mem::size_of_val(&info) as u32,
                    std::ptr::null_mut(),
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            if info.ActiveProcesses == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let status = child.wait()?;
        self.stopped = true;
        Ok(status)
    }

    fn terminate(&self) -> io::Result<()> {
        // SAFETY: This owned handle refers to our job and has terminate access.
        if unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    pub(super) fn cleanup(&mut self, child: &mut Child) {
        if !self.stopped {
            let _ = self.terminate();
            let _ = child.wait();
            self.stopped = true;
        }
    }
}
