//! A Tauri-free, key-authenticated SSH forward to the server's loopback interface.

use std::{
    io::{self, BufRead, BufReader, Read},
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone)]
pub struct TunnelConfig {
    pub host: String,
    pub user: String,
    pub key_path: Option<PathBuf>,
    pub remote_port: u16,
    pub ssh_port: u16,
}

#[derive(Debug, thiserror::Error)]
pub enum TunnelError {
    #[error("Invalid SSH tunnel configuration: {0}")]
    Invalid(String),
    #[error("Cannot start SSH tunnel: {0}")]
    Spawn(#[from] io::Error),
    #[error("SSH exited: {0}")]
    SshExited(String),
    #[error("SSH tunnel did not become ready within 10 seconds")]
    Timeout,
}

/// Reject destinations and identity paths that could be interpreted as SSH options.
pub fn validate(cfg: &TunnelConfig) -> Result<(), TunnelError> {
    if cfg.host.is_empty()
        || cfg.host.starts_with('-')
        || !cfg
            .host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
    {
        return Err(TunnelError::Invalid("Invalid host".to_owned()));
    }
    if cfg.user.is_empty()
        || cfg.user.starts_with('-')
        || !cfg
            .user
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(TunnelError::Invalid("Invalid user".to_owned()));
    }
    if cfg.remote_port == 0 || cfg.ssh_port == 0 {
        return Err(TunnelError::Invalid("Ports must be nonzero".to_owned()));
    }
    if let Some(key) = &cfg.key_path {
        // ssh_args returns strings, so do not silently change a non-UTF-8 identity path.
        let key = key
            .to_str()
            .ok_or_else(|| TunnelError::Invalid("Key path must be valid UTF-8".to_owned()))?;
        if key.starts_with('-') {
            return Err(TunnelError::Invalid("Invalid key path".to_owned()));
        }
    }
    Ok(())
}

/// Build SSH arguments with the validated destination last.
/// `ForkAfterAuthentication=no` requires OpenSSH >= 9.6.
///
/// # Panics
/// Panics if `cfg` fails [`validate`]. [`start`] returns that error instead.
pub fn ssh_args(cfg: &TunnelConfig, local_port: u16) -> Vec<String> {
    assert!(validate(cfg).is_ok(), "Invalid SSH tunnel configuration");
    let mut args: Vec<String> = [
        "-N",
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "ExitOnForwardFailure=yes",
        "-o",
        "ServerAliveInterval=15",
        "-o",
        "StrictHostKeyChecking=accept-new",
        "-o",
        "ForkAfterAuthentication=no",
        "-o",
        "ControlMaster=no",
        "-o",
        "ControlPath=none",
        "-v",
        "-p",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    args.push(cfg.ssh_port.to_string());
    if let Some(key) = &cfg.key_path {
        args.push("-i".to_owned());
        args.push(key.to_str().expect("validated key path").to_owned());
    }
    args.push("-L".to_owned());
    args.push(format!(
        "127.0.0.1:{local_port}:127.0.0.1:{}",
        cfg.remote_port
    ));
    args.push(format!("{}@{}", cfg.user, cfg.host));
    args
}

/// Owns the SSH process; dropping the handle stops and reaps it.
#[derive(Debug)]
pub struct Tunnel {
    child: Child,
    local_port: u16,
}

impl Tunnel {
    pub fn local_port(&self) -> u16 {
        self.local_port
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Start SSH and wait at most ten seconds for it to report binding its forward.
pub fn start(cfg: &TunnelConfig) -> Result<Tunnel, TunnelError> {
    validate(cfg)?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let local_port = listener.local_addr()?.port();
    // SSH must bind the port itself. ExitOnForwardFailure handles a competing bind.
    drop(listener);

    let mut command = Command::new("ssh");
    command
        .args(ssh_args(cfg, local_port))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    hide_console_window(&mut command);
    let child = command.spawn()?;
    // Establish ownership before any further fallible operation, including thread creation.
    let mut tunnel = Tunnel { child, local_port };
    let deadline = Instant::now() + Duration::from_secs(10);
    let stderr = tunnel.child.stderr.take().expect("piped SSH stderr");
    let (sender, receiver) = mpsc::sync_channel(1);
    let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("ssh-stderr".to_owned())
        .spawn(move || {
            // Keep draining after readiness, even once start drops its receivers.
            let last = last_stderr_line(stderr, |line| {
                if is_forward_ready(line) {
                    let _ = ready_sender.try_send(());
                }
            });
            let _ = sender.send(last);
        })?;

    loop {
        if tunnel.child.try_wait()?.is_some() {
            // Bound the read too: a configured SSH helper could inherit the stderr pipe.
            let line = receiver
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_default();
            return Err(TunnelError::SshExited(line));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(TunnelError::Timeout);
        }
        if ready_receiver.try_recv().is_ok() {
            // A readiness message does not override an already exited child.
            if tunnel.child.try_wait()?.is_none() {
                return Ok(tunnel);
            }
            continue;
        }
        thread::sleep(
            Duration::from_millis(50).min(deadline.saturating_duration_since(Instant::now())),
        );
    }
}

/// The app is a GUI program (`windows_subsystem = "windows"`), so a console
/// program such as `ssh` would otherwise get a console window of its own.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Start `command` without a console window, so a console program does not
/// open a black window over the dashboard.
#[cfg(windows)]
fn hide_console_window(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW);
}

/// Other systems start the child in the parent's session without a console.
#[cfg(not(windows))]
fn hide_console_window(_command: &mut Command) {}

fn last_stderr_line(stderr: impl Read, mut on_line: impl FnMut(&str)) -> String {
    let mut last = String::new();
    for line in BufReader::new(stderr).split(b'\n') {
        let Ok(line) = line else { break };
        let line = String::from_utf8_lossy(&line)
            .trim_end_matches('\r')
            .to_owned();
        on_line(&line);
        if !["debug1:", "debug2:", "debug3:", "OpenSSH_"]
            .iter()
            .any(|prefix| line.starts_with(prefix))
        {
            last = line;
        }
    }
    last
}

/// Recognize channel creation after the forward's socket has bound and is listening.
/// OpenSSH V_9_6_P1 `channels.c`: `channel_setup_fwd_listener_tcpip` binds/listens
/// at lines 3858/3874 before calling `channel_new` at lines 3895-3897:
/// <https://github.com/openssh/openssh-portable/blob/V_9_6_P1/channels.c#L3858-L3897>.
/// `channel_new` logs `channel %d: new %s [%s] (inactive timeout: %u)` at lines
/// 503-504; accept that suffix as well as older messages ending at `[port listener]`:
/// <https://github.com/openssh/openssh-portable/blob/V_9_6_P1/channels.c#L503-L504>.
fn is_forward_ready(line: &str) -> bool {
    let line = line.trim_end();
    let line = line.strip_prefix("debug1: ").unwrap_or(line);
    let Some(channel) = line.strip_prefix("channel ") else {
        return false;
    };
    let Some((number, message)) = channel.split_once(": new ") else {
        return false;
    };
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let message = match message.rsplit_once(" (inactive timeout: ") {
        Some((message, timeout))
            if timeout.strip_suffix(')').is_some_and(|value| {
                !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
            }) =>
        {
            message
        }
        _ => message,
    };
    message.ends_with("[port listener]")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> TunnelConfig {
        TunnelConfig {
            host: "mlk-server.example.com".to_owned(),
            user: "a2m.user_1-admin".to_owned(),
            key_path: None,
            remote_port: 3000,
            ssh_port: 2222,
        }
    }

    #[test]
    fn validate_accepts_allowed_characters() {
        assert!(validate(&config()).is_ok());
        let mut cfg = config();
        cfg.host = "127.0.0.1".to_owned();
        cfg.key_path = Some(PathBuf::from("keys/my identity"));
        assert!(validate(&cfg).is_ok());
    }

    #[test]
    fn validate_rejects_invalid_hosts() {
        for host in [
            "", "bad host", "bad;host", "bad$host", "-host", "h\n", "h@x", "h/x", "h_x", "é",
        ] {
            let mut cfg = config();
            cfg.host = host.to_owned();
            assert!(
                matches!(validate(&cfg), Err(TunnelError::Invalid(_))),
                "{host:?}"
            );
        }
    }

    #[test]
    fn validate_rejects_invalid_users() {
        for user in [
            "", "bad user", "bad;user", "bad$user", "-user", "u\n", "u@x", "u/x", "é",
        ] {
            let mut cfg = config();
            cfg.user = user.to_owned();
            assert!(
                matches!(validate(&cfg), Err(TunnelError::Invalid(_))),
                "{user:?}"
            );
        }
    }

    #[test]
    fn validate_rejects_zero_ports() {
        let mut cfg = config();
        cfg.ssh_port = 0;
        assert!(matches!(validate(&cfg), Err(TunnelError::Invalid(_))));
        cfg.ssh_port = 22;
        cfg.remote_port = 0;
        assert!(matches!(validate(&cfg), Err(TunnelError::Invalid(_))));
    }

    #[test]
    fn validate_rejects_key_paths_starting_with_dash() {
        for key in ["-", "-identity", "--option"] {
            let mut cfg = config();
            cfg.key_path = Some(PathBuf::from(key));
            assert!(matches!(validate(&cfg), Err(TunnelError::Invalid(_))));
        }
    }

    #[test]
    fn ssh_args_without_key() {
        assert_eq!(
            ssh_args(&config(), 49152),
            vec![
                "-N",
                "-T",
                "-o",
                "BatchMode=yes",
                "-o",
                "ExitOnForwardFailure=yes",
                "-o",
                "ServerAliveInterval=15",
                "-o",
                "StrictHostKeyChecking=accept-new",
                "-o",
                "ForkAfterAuthentication=no",
                "-o",
                "ControlMaster=no",
                "-o",
                "ControlPath=none",
                "-v",
                "-p",
                "2222",
                "-L",
                "127.0.0.1:49152:127.0.0.1:3000",
                "a2m.user_1-admin@mlk-server.example.com",
            ]
        );
    }

    #[test]
    fn ssh_args_with_key() {
        let mut cfg = config();
        cfg.key_path = Some(PathBuf::from("keys/my identity"));
        assert_eq!(
            ssh_args(&cfg, 49152),
            vec![
                "-N",
                "-T",
                "-o",
                "BatchMode=yes",
                "-o",
                "ExitOnForwardFailure=yes",
                "-o",
                "ServerAliveInterval=15",
                "-o",
                "StrictHostKeyChecking=accept-new",
                "-o",
                "ForkAfterAuthentication=no",
                "-o",
                "ControlMaster=no",
                "-o",
                "ControlPath=none",
                "-v",
                "-p",
                "2222",
                "-i",
                "keys/my identity",
                "-L",
                "127.0.0.1:49152:127.0.0.1:3000",
                "a2m.user_1-admin@mlk-server.example.com",
            ]
        );
    }

    #[test]
    #[should_panic(expected = "Invalid SSH tunnel configuration")]
    fn ssh_args_requires_valid_configuration() {
        let mut cfg = config();
        cfg.host = "-option".to_owned();
        ssh_args(&cfg, 49152);
    }

    #[test]
    fn stderr_retains_last_line() {
        assert_eq!(last_stderr_line(&b"first\nlast\n"[..], |_| {}), "last");
        assert_eq!(last_stderr_line(&b"first\r\nlast\r\n"[..], |_| {}), "last");
        assert_eq!(
            last_stderr_line(&b"unterminated"[..], |_| {}),
            "unterminated"
        );
        assert_eq!(last_stderr_line(&b""[..], |_| {}), "");
        assert_eq!(last_stderr_line(&b"invalid \xff\nlast"[..], |_| {}), "last");
    }

    #[test]
    fn stderr_skips_debug_lines() {
        assert_eq!(
            last_stderr_line(
                &b"OpenSSH_9.6p1\ndebug1: connecting\nPermission denied (publickey).\r\ndebug1: cleanup\r\ndebug2: cleanup\ndebug3: cleanup\nOpenSSH_9.6p1\n"[..],
                |_| {},
            ),
            "Permission denied (publickey)."
        );
        assert_eq!(
            last_stderr_line(
                &b"OpenSSH_9.6p1\ndebug1: connecting\ndebug2: details\ndebug3: details\n"[..],
                |_| {}
            ),
            ""
        );
        assert_eq!(
            last_stderr_line(&b"debug1: connecting\nssh: connect failed\n"[..], |_| {}),
            "ssh: connect failed"
        );
    }

    #[test]
    fn forward_ready_matches_listener_channel_creation() {
        for line in [
            "debug1: channel 0: new [port listener]",
            "debug1: channel 0: new [port listener]\r",
            "debug1: channel 0: new port-listener [port listener]",
            "debug1: channel 0: new port-listener [port listener]\r",
            "channel 12: new [port listener]",
            "channel 123: new port-listener [port listener] \t\r",
            "debug1: channel 0: new port-listener [port listener] (inactive timeout: 0)",
            "channel 12: new port-listener [port listener] (inactive timeout: 300)\r",
        ] {
            assert!(is_forward_ready(line), "{line:?}");
        }
    }

    #[test]
    fn forward_ready_rejects_pre_bind_and_unrelated_lines() {
        for line in [
            "",
            "Local forwarding listening on 127.0.0.1 port 49152.",
            "debug1: Local forwarding listening on 127.0.0.1 port 49152.",
            "debug1: Connecting to 127.0.0.1 port 49152.",
            "debug1: Local forwarding listening on ::1 port 49152.",
            "debug1: Local forwarding listening on 0.0.0.0 port 49152.",
            "debug1: Local forwarding listening on 127.0.0.1 port 49153.",
            "debug1: Local forwarding listening on 127.0.0.1 port 4915.",
            "debug1: Local forwarding listening on 127.0.0.1 port 491520.",
            "debug1: Local forwarding listening on 127.0.0.1 port 49152x.",
            "channel 0: new [client-session]",
            "channel 0: new [direct-tcpip]",
            "debug1: channel 0: new client-session [client-session] (inactive timeout: 0)",
            "channel : new [port listener]",
            "channel x: new [port listener]",
            "channel -1: new [port listener]",
            "channel 1x: new [port listener]",
            "channel 0: new[port listener]",
            "channel 0: free [port listener]",
            "prefix channel 0: new [port listener]",
            "debug2: channel 0: new [port listener]",
            "channel 0: new [port listener] extra",
            "channel 0: new [port listener] (inactive timeout: )",
            "channel 0: new [port listener] (inactive timeout: x)",
            "channel 0: new [port listener] (inactive timeout: 0) extra",
            "bind [127.0.0.1]:49152: Address already in use",
        ] {
            assert!(!is_forward_ready(line), "{line:?}");
        }
    }

    #[test]
    fn start_rejects_invalid_configuration() {
        let mut cfg = config();
        cfg.host = "-option".to_owned();
        assert!(matches!(start(&cfg), Err(TunnelError::Invalid(_))));
    }

    #[test]
    fn start_reports_missing_or_failing_ssh_promptly() {
        // Reserve then release an unused loopback port: no SSH server is needed.
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut cfg = config();
        cfg.host = "127.0.0.1".to_owned();
        cfg.ssh_port = listener.local_addr().unwrap().port();
        drop(listener);
        let started = Instant::now();
        let result = start(&cfg);
        assert!(started.elapsed() < Duration::from_secs(12));
        match result {
            Err(TunnelError::Spawn(_)) => {}
            Err(TunnelError::SshExited(line)) => assert!(!line.is_empty()),
            other => panic!("expected SSH spawn or exit error, got {other:?}"),
        }
    }

    // Windows creates no console for this GUI program, so a console program
    // started through the same helper as `ssh` must not get a console window.
    // A child PowerShell checks its own console handle and window visibility.
    #[cfg(windows)]
    #[test]
    fn console_program_starts_without_a_console_window() {
        let mut command = Command::new("powershell.exe");
        command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                r#"$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ConsoleWindow {
    [DllImport("kernel32.dll")]
    public static extern IntPtr GetConsoleWindow();
    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool IsWindowVisible(IntPtr hWnd);
}
'@
$handle = [ConsoleWindow]::GetConsoleWindow()
if ($handle -ne [IntPtr]::Zero -and [ConsoleWindow]::IsWindowVisible($handle)) {
    throw "Console window is visible: $handle"
}
"#,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hide_console_window(&mut command);
        let child = command.spawn().expect("spawn powershell");
        let output = child.wait_with_output().expect("read powershell output");
        assert!(
            output.status.success(),
            "powershell exited: {}; stderr: {}; stdout: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
    }
}
