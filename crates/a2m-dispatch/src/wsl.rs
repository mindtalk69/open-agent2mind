//! Task 5: WSL launcher for Windows.

use std::{
    fs::OpenOptions,
    io,
    path::Path,
    process::{Command, Stdio},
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

pub struct Wsl {
    pub distro: Option<String>,
}

impl Wsl {
    pub fn from_env(env: &Env) -> Self {
        Self {
            distro: env.get("A2M_WSL_DISTRO").map(str::to_owned),
        }
    }

    fn prefix(&self) -> Vec<String> {
        let mut argv = vec!["wsl.exe".into()];
        if let Some(distro) = self.distro.as_deref().filter(|d| !d.is_empty()) {
            argv.extend(["-d".into(), distro.into()]);
        }
        argv
    }

    /// WSL owns credentials and state. Disable WSLENV forwarding so Windows
    /// settings (including secrets explicitly listed there) cannot leak in.
    pub(crate) fn command(&self) -> Command {
        let prefix = self.prefix();
        let mut command = Command::new(&prefix[0]);
        command
            .args(&prefix[1..])
            .env("WSLENV", "")
            .env_remove("AGENT2MIND_STATE");
        command
    }

    pub fn wsl_argv(
        &self,
        worktree: &Path,
        git_dir: &Path,
        script: &str,
        args: &[String],
        timeout: Option<Duration>,
    ) -> Result<Vec<String>, DispatchError> {
        let worktree = to_wsl_path(worktree)?;
        let git_dir = to_wsl_path(git_dir)?;
        let mut argv = self.prefix();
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
        let argv = self
            .wsl_argv(worktree, Path::new(&git_dir), &script, args, timeout)
            .map_err(io::Error::other)?;
        let stdout = OpenOptions::new().create(true).append(true).open(log)?;
        let mut command = self.command();
        // command() already includes the optional distribution selector.
        command.args(&argv[self.prefix().len()..]);
        let mut child = command
            .current_dir(worktree)
            .stdin(Stdio::null())
            .stdout(stdout.try_clone()?)
            .stderr(stdout)
            .spawn()?;
        let Some(limit) = timeout else {
            return child.wait().map(|status| status.code().unwrap_or(137));
        };
        let mut cleanup = self.command();
        let path = to_wsl_path(worktree).map_err(io::Error::other)?;
        // pkill takes a regular expression. Escape path metacharacters to
        // avoid matching another worktree when a directory contains e.g. '.'.
        let pattern: String = path
            .chars()
            .flat_map(|c| {
                if ".^$*+?()[]{}|\\".contains(c) {
                    vec!['\\', c]
                } else {
                    vec![c]
                }
            })
            .collect();
        cleanup
            .args(["--exec", "pkill", "-f", "--", &pattern])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        std::thread::spawn(move || {
            let started = Instant::now();
            let deadline = limit.saturating_add(Duration::from_secs(60));
            loop {
                if let Some(status) = child.try_wait()? {
                    return Ok(status.code().unwrap_or(137));
                }
                if started.elapsed() >= deadline {
                    child.kill()?;
                    child.wait()?;
                    // Cleanup is best effort and bounded even if WSL is stuck.
                    if let Ok(mut killer) = cleanup.spawn() {
                        let started = Instant::now();
                        while matches!(killer.try_wait(), Ok(None)) {
                            if started.elapsed() >= Duration::from_secs(5) {
                                let _ = killer.kill();
                                let _ = killer.wait();
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(20));
                        }
                    }
                    return Ok(137);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        })
        .join()
        .map_err(|_| io::Error::other("launcher watchdog panicked"))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_environment_is_not_forwarded() {
        let launcher = Wsl { distro: None };
        let command = launcher.command();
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
}
