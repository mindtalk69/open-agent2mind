//! Task 5: WSL launcher for Windows.

use std::{path::Path, time::Duration};

use crate::{env::Env, error::DispatchError};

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
            "--".into(),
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

#[cfg(test)]
mod tests {
    use super::*;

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
                    "--",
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
