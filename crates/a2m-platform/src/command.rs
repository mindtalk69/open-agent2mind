use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// Build a command without a console window on Windows, routing npm batch shims
/// through cmd.exe and PowerShell scripts through powershell.exe.
///
/// Batch arguments use cmd's quoting rules with delayed expansion disabled.
/// NUL and line breaks cannot be represented safely in a batch invocation;
/// these produce a command whose spawn fails with `InvalidInput`.
/// Scripts must themselves handle arguments safely (for example, avoid CALL's
/// second expansion of untrusted data). Configure env/cwd/stdio on the result;
/// pass all batch arguments here rather than appending them with `Command::arg`.
pub fn command_for(program: &Path, args: &[OsString]) -> Command {
    #[cfg(windows)]
    {
        windows::command_for(program, args)
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new(program);
        cmd.args(args);
        cmd
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    pub(super) fn command_for(program: &Path, args: &[OsString]) -> Command {
        let extension = program.extension().unwrap_or_default();
        let mut cmd =
            if extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat") {
                let mut cmd = Command::new("cmd.exe");
                cmd.args(["/e:on", "/v:off", "/d", "/s", "/c"]);
                // The CD pseudo-variable is needed by the percent escape below.
                cmd.env_remove("CD");
                let mut line = OsString::from("\"");
                for (index, arg) in std::iter::once(program.as_os_str())
                    .chain(args.iter().map(OsString::as_os_str))
                    .enumerate()
                {
                    if index != 0 {
                        line.push(" ");
                    }
                    match quote_batch(arg) {
                        Some(quoted) => line.push(quoted),
                        // Preserve the infallible builder API, fail closed at spawn.
                        None => return invalid_command(),
                    }
                }
                line.push("\"");
                cmd.raw_arg(line);
                cmd
            } else if extension.eq_ignore_ascii_case("ps1") {
                let mut cmd = Command::new("powershell.exe");
                cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]);
                cmd.arg(program).args(args);
                cmd
            } else {
                let mut cmd = Command::new(program);
                cmd.args(args);
                cmd
            };
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }

    fn invalid_command() -> Command {
        let mut cmd = Command::new(OsString::from_wide(&[0]));
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }

    // Always quote; double internal quotes and adjacent backslashes for cmd
    // and CRT consumers. The empty CD substring prevents %VAR% interpolation.
    // This follows the same rules as Rust's standard-library batch launcher.
    fn quote_batch(arg: &OsStr) -> Option<OsString> {
        let mut out: Vec<u16> = vec![b'"' as u16];
        let mut slashes = 0;
        for unit in arg.encode_wide() {
            match unit {
                0 | 10 | 13 => return None,
                92 => slashes += 1,
                34 => {
                    out.extend(std::iter::repeat_n(92, slashes));
                    out.push(34);
                    slashes = 0;
                }
                37 => {
                    out.extend("%%cd:~,".encode_utf16());
                    slashes = 0;
                }
                _ => slashes = 0,
            }
            out.push(unit);
        }
        out.extend(std::iter::repeat_n(92, slashes));
        out.push(34);
        Some(OsString::from_wide(&out))
    }
}
