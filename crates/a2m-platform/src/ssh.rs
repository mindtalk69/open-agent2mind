use std::path::{Path, PathBuf};

/// Prefer the Windows inbox OpenSSH client, then search PATH.
pub fn find_ssh() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let inbox = PathBuf::from(r"C:\Windows\System32\OpenSSH\ssh.exe");
        if inbox.is_file() {
            return Some(inbox);
        }
    }
    crate::resolve_program("ssh", None).ok()
}

/// Detect an existing SSH_AUTH_SOCK or Windows OpenSSH agent pipe.
/// This checks endpoint presence, not whether the agent holds an identity.
pub fn ssh_agent_available() -> bool {
    if std::env::var_os("SSH_AUTH_SOCK")
        .is_some_and(|path| !path.is_empty() && Path::new(&path).exists())
    {
        return true;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{ERROR_PIPE_BUSY, ERROR_SEM_TIMEOUT};
        use windows_sys::Win32::System::Pipes::WaitNamedPipeW;
        let pipe: Vec<_> = r"\\.\pipe\openssh-ssh-agent"
            .encode_utf16()
            .chain([0])
            .collect();
        // SAFETY: pipe is NUL-terminated and lives for the call. The 1 ms wait
        // observes availability without opening/consuming an agent connection.
        if unsafe { WaitNamedPipeW(pipe.as_ptr(), 1) } != 0 {
            return true;
        }
        // A busy pipe still exists.
        matches!(std::io::Error::last_os_error().raw_os_error(),
            Some(code) if code == ERROR_PIPE_BUSY as i32 || code == ERROR_SEM_TIMEOUT as i32)
    }
    #[cfg(not(windows))]
    {
        false
    }
}
