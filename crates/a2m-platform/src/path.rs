use std::path::PathBuf;

/// A local filesystem path. No conversions to or from `RemotePath` exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalPath(pub PathBuf);

/// A remote POSIX path, optionally including a workspace's `host:` prefix.
/// This deliberately never passes through the local OS's path parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemotePath(pub String);

impl RemotePath {
    /// Append a component with POSIX separators, including on Windows.
    pub fn join(&self, component: &str) -> Self {
        let base = self.0.replace('\\', "/");
        let component = component.replace('\\', "/");
        let component = component.trim_start_matches('/');
        if base.is_empty() {
            return Self(component.to_owned());
        }
        if component.is_empty() {
            return Self(base);
        }
        Self(format!("{}/{component}", base.trim_end_matches('/')))
    }
}

impl LocalPath {
    /// Compare spelling, ignoring case only on Windows. Does not resolve links,
    /// require the paths to exist, or detect filesystem-specific case settings.
    pub fn eq_fs(&self, other: &Self) -> bool {
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
            let left: Vec<_> = self.0.as_os_str().encode_wide().collect();
            let right: Vec<_> = other.0.as_os_str().encode_wide().collect();
            // CompareStringOrdinal rejects zero-length buffers.
            if left.is_empty() || right.is_empty() {
                return left == right;
            }
            let (Ok(left_len), Ok(right_len)) =
                (i32::try_from(left.len()), i32::try_from(right.len()))
            else {
                return false;
            };
            // SAFETY: Both buffers remain alive and their lengths are exact.
            unsafe {
                CompareStringOrdinal(left.as_ptr(), left_len, right.as_ptr(), right_len, 1)
                    == CSTR_EQUAL
            }
        }
        #[cfg(not(windows))]
        {
            self.0 == other.0
        }
    }

    /// Add the Windows extended-length prefix to absolute paths over 259 UTF-16
    /// code units. Relative, device, already-prefixed and non-Windows paths are
    /// unchanged. No filesystem access is performed.
    pub fn to_long_path(&self) -> PathBuf {
        #[cfg(windows)]
        {
            use std::ffi::OsString;
            use std::os::windows::ffi::{OsStrExt, OsStringExt};
            use std::path::{Component, Prefix};
            let units: Vec<_> = self.0.as_os_str().encode_wide().collect();
            let extended = matches!(
                self.0.components().next(),
                Some(Component::Prefix(prefix)) if matches!(prefix.kind(),
                    Prefix::Verbatim(_) | Prefix::VerbatimDisk(_) |
                    Prefix::VerbatimUNC(_, _) | Prefix::DeviceNS(_))
            );
            if self.0.is_absolute() && units.len() > 259 && !extended {
                // Extended paths do not normalize separators or dot components.
                let mut normalized = PathBuf::new();
                for component in self.0.components() {
                    match component {
                        Component::CurDir => {}
                        Component::ParentDir => {
                            normalized.pop();
                        }
                        other => normalized.push(other),
                    }
                }
                let units: Vec<_> = normalized
                    .as_os_str()
                    .encode_wide()
                    .map(|unit| {
                        if unit == b'/' as u16 {
                            b'\\' as u16
                        } else {
                            unit
                        }
                    })
                    .collect();
                let (prefix, tail) = if units.starts_with(&[92, 92]) {
                    (r"\\?\UNC\", &units[2..])
                } else {
                    (r"\\?\", units.as_slice())
                };
                let wide: Vec<_> = prefix.encode_utf16().chain(tail.iter().copied()).collect();
                return PathBuf::from(OsString::from_wide(&wide));
            }
        }
        self.0.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_join_is_posix_on_every_host() {
        for (base, part, expected) in [
            (
                "mlk-server:/home/orca",
                "repo",
                "mlk-server:/home/orca/repo",
            ),
            ("/home/", "/orca/repo", "/home/orca/repo"),
            ("/", "repo", "/repo"),
            ("", "repo", "repo"),
            (r"/home\orca", r"repo\src", "/home/orca/repo/src"),
            ("/home", "", "/home"),
        ] {
            let actual = RemotePath(base.into()).join(part);
            assert_eq!(actual.0, expected);
            assert!(!actual.0.contains('\\'));
        }
    }

    #[test]
    fn local_equality_follows_platform_case_rules() {
        let lower = LocalPath("folder/école".into());
        let upper = LocalPath("FOLDER/ÉCOLE".into());
        assert_eq!(lower.eq_fs(&upper), cfg!(windows));
        assert!(lower.eq_fs(&lower));
        assert!(LocalPath(PathBuf::new()).eq_fs(&LocalPath(PathBuf::new())));
    }

    #[test]
    fn long_paths_are_only_prefixed_on_windows() {
        for text in [r"C:\short", r"\\server\share\short", "relative"] {
            let local = LocalPath(text.into());
            assert_eq!(local.to_long_path(), local.0);
        }
        let tail = "a".repeat(260);
        for (text, expected) in [
            (format!(r"C:\{tail}"), format!(r"\\?\C:\{tail}")),
            (
                format!(r"\\server\share\{tail}"),
                format!(r"\\?\UNC\server\share\{tail}"),
            ),
            (format!(r"\\?\C:\{tail}"), format!(r"\\?\C:\{tail}")),
            (tail.clone(), tail.clone()),
        ] {
            let local = LocalPath(text.into());
            assert_eq!(
                local.to_long_path(),
                if cfg!(windows) {
                    PathBuf::from(expected)
                } else {
                    local.0
                }
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn extended_paths_normalize_slashes_and_dot_components() {
        let tail = "a".repeat(260);
        let local = LocalPath(format!("C:/first/../{tail}").into());
        assert_eq!(
            local.to_long_path(),
            PathBuf::from(format!(r"\\?\C:\{tail}"))
        );
        for len in [259, 260] {
            let path = format!("C:\\{}", "a".repeat(len - 3));
            let expected = if len == 259 {
                path.clone()
            } else {
                format!(r"\\?\{path}")
            };
            assert_eq!(
                LocalPath(path.into()).to_long_path(),
                PathBuf::from(expected)
            );
        }
    }
}
