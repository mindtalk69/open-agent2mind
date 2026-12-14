use crate::*;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "a2m platform {} {}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("create test directory: {e}"),
            }
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wait_for_file(path: &Path) -> String {
    let start = Instant::now();
    loop {
        if let Ok(text) = fs::read_to_string(path)
            && !text.is_empty()
        {
            return text;
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "no fixture output: {path:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn resolves_shim_from_explicit_path_and_rejects_missing_names() {
    let dir = TempDir::new();
    let name = if cfg!(windows) { "codex.cmd" } else { "codex" };
    let shim = dir.0.join(name);
    fs::write(&shim, b"echo shim\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o700)).unwrap();
    }
    assert!(
        LocalPath(resolve_program("codex", Some(dir.0.as_os_str())).unwrap())
            .eq_fs(&LocalPath(shim))
    );
    assert!(resolve_program("a2m-not-installed-anywhere", Some(dir.0.as_os_str())).is_err());
    assert!(resolve_program("codex", Some(OsString::new().as_os_str())).is_err());
}

#[test]
fn spawn_failure_is_reported() {
    assert!(RunHandle::spawn(Command::new("a2m-no-such-program-42")).is_err());
}

fn fixture_command(mode: &str, file: &Path) -> Command {
    let mut cmd = command_for(&std::env::current_exe().unwrap(), &[]);
    cmd.args(["--exact", "test_support::child_fixture", "--nocapture"])
        .env("A2M_PLATFORM_FIXTURE", mode)
        .env("A2M_PLATFORM_FILE", file)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

// A normal test as well as a subprocess fixture. No ignored tests and no global
// environment mutation: each invocation receives its own environment and files.
#[test]
fn child_fixture() {
    let Ok(mode) = std::env::var("A2M_PLATFORM_FIXTURE") else {
        return;
    };
    let file = PathBuf::from(std::env::var_os("A2M_PLATFORM_FILE").unwrap());
    match mode.as_str() {
        "ssh" => fs::write(&file, ssh_agent_available().to_string()).unwrap(),
        #[cfg(windows)]
        "args" => {
            let args: Vec<_> = std::env::args_os()
                .skip_while(|arg| arg != "--")
                .skip(1)
                .collect();
            fs::write(&file, format!("{args:?}")).unwrap();
            println!("A2M_ARGS={args:?}");
        }
        #[cfg(windows)]
        "resolve" => {
            let path = std::env::var_os("A2M_PLATFORM_PATH").unwrap();
            let resolved = resolve_program("agent", Some(&path)).unwrap();
            fs::write(&file, resolved.as_os_str().to_string_lossy().as_bytes()).unwrap();
        }
        #[cfg(windows)]
        "console" => {
            use windows_sys::Win32::System::Console::GetConsoleWindow;
            // SAFETY: The API takes no arguments and borrows no memory.
            let no_console = unsafe { GetConsoleWindow() }.is_null();
            fs::write(&file, no_console.to_string()).unwrap();
        }
        #[cfg(windows)]
        "tree" | "exited-leader" => {
            #[expect(
                clippy::zombie_processes,
                reason = "Fixture intentionally exits before its child to test Job Object cleanup"
            )]
            let mut child = fixture_command("leaf", &file).spawn().unwrap();
            // Wait for the leaf's handshake, so the test checks a running child.
            let _ = wait_for_file(&file);
            fs::write(file.with_extension("pid"), child.id().to_string()).unwrap();
            if mode == "tree" {
                let _ = child.wait();
            } else {
                // Intentionally leave the child alive under the Job Object.
                std::process::exit(0);
            }
        }
        #[cfg(windows)]
        "leaf" => {
            fs::write(&file, "ready").unwrap();
            std::thread::sleep(Duration::from_secs(60));
        }
        _ => panic!("unknown fixture: {mode}"),
    }
}

#[test]
fn existing_auth_sock_is_detected_without_mutating_parent_environment() {
    let dir = TempDir::new();
    let sock = dir.0.join("agent.sock");
    fs::write(&sock, "endpoint").unwrap();
    let file = dir.0.join("result");
    let mut cmd = fixture_command("ssh", &file);
    cmd.env("SSH_AUTH_SOCK", &sock);
    assert!(cmd.status().unwrap().success());
    assert_eq!(fs::read_to_string(&file).unwrap(), "true");
    #[cfg(unix)]
    {
        for value in [OsString::new(), dir.0.join("missing").into_os_string()] {
            cmd.env("SSH_AUTH_SOCK", value);
            assert!(cmd.status().unwrap().success());
            assert_eq!(fs::read_to_string(&file).unwrap(), "false");
        }
    }
}

#[cfg(unix)]
mod unix {
    use super::*;

    fn shell(script: &str, file: &Path) -> RunHandle {
        let mut cmd = Command::new(resolve_program("sh", None).unwrap());
        cmd.arg("-c")
            .arg(script)
            .env("A2M_PID_FILE", file)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        RunHandle::spawn(cmd).unwrap()
    }

    fn assert_not_running(pid: u32) {
        // ps works on Linux and macOS. A terminated adopted zombie is not a
        // running orphan; its reaping is the host init process's responsibility.
        let start = Instant::now();
        loop {
            let output = Command::new("ps")
                .args(["-o", "stat=", "-p", &pid.to_string()])
                .output()
                .unwrap();
            let stat = String::from_utf8_lossy(&output.stdout);
            if stat.trim().is_empty() || stat.trim().starts_with('Z') {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "process {pid} still running: {stat}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn stop_kills_shell_and_background_child() {
        let dir = TempDir::new();
        let file = dir.0.join("pid");
        let run = shell("sleep 60 & echo $! > \"$A2M_PID_FILE\"; wait", &file);
        let parent = run.id();
        let child = wait_for_file(&file).trim().parse().unwrap();
        let status = run.stop(Duration::from_millis(100)).unwrap();
        assert!(!status.success());
        assert_not_running(parent);
        assert_not_running(child);
    }

    #[test]
    fn stop_escalates_and_covers_an_already_exited_leader() {
        for script in [
            "trap '' TERM; sleep 60 & echo $! > \"$A2M_PID_FILE\"; wait",
            "sleep 60 & echo $! > \"$A2M_PID_FILE\"; exit 0",
        ] {
            let dir = TempDir::new();
            let file = dir.0.join("pid");
            let run = shell(script, &file);
            let pid = wait_for_file(&file).trim().parse().unwrap();
            if script.ends_with("exit 0") {
                assert_not_running(run.id());
            }
            let start = Instant::now();
            run.stop(Duration::from_millis(100)).unwrap();
            assert!(start.elapsed() >= Duration::from_millis(100));
            assert_not_running(pid);
        }
    }

    #[test]
    fn drop_also_kills_descendants() {
        let dir = TempDir::new();
        let file = dir.0.join("pid");
        let run = shell("sleep 60 & echo $! > \"$A2M_PID_FILE\"; wait", &file);
        let child = wait_for_file(&file).trim().parse().unwrap();
        drop(run);
        assert_not_running(child);
    }

    #[test]
    fn native_arguments_and_piped_output_are_preserved() {
        use std::io::Read;
        let args = [OsString::from("%s"), OsString::from("spaces & ^ % \" 🦀")];
        let mut cmd = command_for(&resolve_program("printf", None).unwrap(), &args);
        cmd.stdout(Stdio::piped());
        let mut run = RunHandle::spawn(cmd).unwrap();
        let mut output = String::new();
        run.take_stdout()
            .unwrap()
            .read_to_string(&mut output)
            .unwrap();
        assert_eq!(output, args[1].to_str().unwrap());
        assert!(run.stop(Duration::ZERO).unwrap().success());
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    #[test]
    fn batch_shims_preserve_arguments_and_do_not_inject_commands() {
        let dir = TempDir::new();
        let exe = std::env::current_exe().unwrap();
        for extension in ["cmd", "BAT"] {
            let shim = dir.0.join(format!("npm shim.{extension}"));
            fs::write(
                &shim,
                format!(
                    "@echo off\r\n\"{}\" --exact test_support::child_fixture --nocapture -- %*\r\n",
                    exe.display()
                ),
            )
            .unwrap();
            let args: Vec<OsString> = [
                "two words",
                "a&b",
                "say \"hello\"",
                "^caret",
                "%A2M_EXPAND_ME%",
                "!bang!",
                "",
                r"trailing\",
                "🦀",
                "x\" & echo INJECTED>injected & rem \"",
                "x\"&echo INJECTED>injected&rem \"",
                "a|b<c>d(e)",
            ]
            .into_iter()
            .map(OsString::from)
            .collect();
            let file = dir.0.join("args");
            let mut cmd = command_for(&shim, &args);
            cmd.current_dir(&dir.0)
                .env("A2M_PLATFORM_FIXTURE", "args")
                .env("A2M_PLATFORM_FILE", &file)
                .env("A2M_EXPAND_ME", "WRONG")
                .stderr(Stdio::piped());
            let output = cmd.output().unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(fs::read_to_string(file).unwrap(), format!("{args:?}"));
            assert!(
                String::from_utf8_lossy(&output.stdout).contains(&format!("A2M_ARGS={args:?}"))
            );
            assert!(!dir.0.join("injected").exists());
        }
    }

    #[test]
    fn explicit_path_lookup_honors_custom_pathext() {
        let dir = TempDir::new();
        let shim = dir.0.join("agent.PS1");
        fs::write(&shim, "# shim").unwrap();
        let file = dir.0.join("result");
        let mut cmd = fixture_command("resolve", &file);
        cmd.env("PATHEXT", ".PS1").env("A2M_PLATFORM_PATH", &dir.0);
        assert!(cmd.status().unwrap().success());
        assert!(
            LocalPath(PathBuf::from(fs::read_to_string(file).unwrap())).eq_fs(&LocalPath(shim))
        );
    }

    #[test]
    fn batch_line_breaks_and_nuls_fail_closed() {
        for arg in ["x\rattack", "x\nattack", "x\0attack"] {
            let error = command_for(Path::new("shim.cmd"), &[arg.into()])
                .spawn()
                .unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        }
    }

    #[test]
    fn powershell_file_is_routed_without_command_interpolation() {
        let dir = TempDir::new();
        let script = dir.0.join("script.ps1");
        fs::write(&script, "[Console]::Write($args[0])").unwrap();
        let argument = "space & ^ % quote\"";
        let mut cmd = command_for(&script, &[argument.into()]);
        assert_eq!(cmd.get_program(), "powershell.exe");
        assert_eq!(
            cmd.get_args().take(5).collect::<Vec<_>>(),
            [
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                script.to_str().unwrap()
            ]
        );
        let output = cmd.output().unwrap();
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap(), argument);
    }

    #[test]
    fn no_window_creation_flag_and_runtime_console_check() {
        assert_eq!(CREATE_NO_WINDOW, 0x0800_0000);
        let dir = TempDir::new();
        let file = dir.0.join("console");
        let mut cmd = fixture_command("console", &file);
        assert!(cmd.status().unwrap().success());
        assert_eq!(fs::read_to_string(&file).unwrap(), "true");
        fs::remove_file(&file).unwrap();
        let run = RunHandle::spawn(fixture_command("console", &file)).unwrap();
        assert_eq!(wait_for_file(&file), "true");
        assert!(run.stop(Duration::ZERO).is_ok());
    }

    fn tasklist_contains(pid: u32) -> bool {
        let mut cmd = command_for(Path::new("tasklist.exe"), &[]);
        let output = cmd
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line.split(',').nth(1) == Some(format!("\"{pid}\"").as_str()))
    }

    #[test]
    fn stop_terminates_entire_job_even_after_leader_exit() {
        for mode in ["tree", "exited-leader"] {
            let dir = TempDir::new();
            let file = dir.0.join("ready");
            let run = RunHandle::spawn(fixture_command(mode, &file)).unwrap();
            let parent = run.id();
            let child = wait_for_file(&file.with_extension("pid"))
                .trim()
                .parse()
                .unwrap();
            assert!(tasklist_contains(child));
            if mode == "exited-leader" {
                let start = Instant::now();
                while tasklist_contains(parent) {
                    assert!(start.elapsed() < Duration::from_secs(5));
                }
            }
            run.stop(Duration::from_millis(100)).unwrap();
            assert!(!tasklist_contains(parent));
            assert!(!tasklist_contains(child));
        }
    }

    #[test]
    fn dropping_job_kills_descendants() {
        let dir = TempDir::new();
        let file = dir.0.join("ready");
        let run = RunHandle::spawn(fixture_command("tree", &file)).unwrap();
        let child = wait_for_file(&file.with_extension("pid"))
            .trim()
            .parse()
            .unwrap();
        drop(run);
        let start = Instant::now();
        while tasklist_contains(child) {
            assert!(start.elapsed() < Duration::from_secs(5));
        }
    }
}
