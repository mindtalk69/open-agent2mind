# Task: cross-platform process, path and SSH layer, new crate a2m-platform (T7)

Plan: `command-deck-shell` r1, task T7. Lane: core (tests-heavy). Windows is the priority; Linux and macOS must also pass.

## Goal
A GPUI- and Tauri-free Rust crate that lets the Core spawn agent CLIs on Windows, macOS and Linux and cancel a run
without leaving orphans, plus the path and SSH helpers the shell needs. Nothing calls it yet (T8 wires it into
the shell).

## Context
- Relevant files: root `Cargo.toml` (workspace members list; the `tauri/` crate is excluded), an existing small
  crate for style, `crates/a2m-connect/Cargo.toml` and `src/lib.rs` (edition 2024, same lints), and
  `.github/workflows/ci.yml` (the existing `workspace` job; add a Windows test job as below).
- Pattern to copy: `crates/a2m-connect` layout (a lib crate with unit tests, no binaries).
- Skills to load: none. Use Context7 for `which`, `windows-sys`, `libc` and `std::os::windows::process::CommandExt`;
  check current versions.
- Facts you cannot infer:
  - Agent CLIs on Windows are usually npm shims: `codex.cmd`, `opencode.cmd` or `.ps1`.
  - `CREATE_NO_WINDOW` is `0x08000000`. There is no SIGTERM on Windows.
  - Remote workspaces (for example `mlk-server:/home/orca`) are POSIX paths and must never be a `PathBuf`.
  - Tauri's `app_config_dir` / `app_data_dir` are used by the shell, not here.

## Scope
- In scope (Files:) a new crate `crates/a2m-platform/**` and these edits: root `Cargo.toml` (add to members and
  `Cargo.lock`), `.github/workflows/ci.yml` (one job only).
  Public API (names fixed; add private helpers freely):
  - `resolve_program(name: &str, path_env: Option<&OsStr>) -> Result<PathBuf, ResolveError>`: uses the `which` crate,
    honors `PATHEXT` on Windows; never hardcodes `/usr/bin` or bash.
  - `command_for(program: &Path, args: &[OsString]) -> Command`: on Windows, a `.cmd` or `.bat` runs through
    `cmd.exe /d /s /c` with correct quoting (arguments with spaces, `&`, `^`, `%`, `"` survive; no injection through
    args); a `.ps1` runs through `powershell.exe -NoProfile -ExecutionPolicy Bypass -File`; every child gets
    `CREATE_NO_WINDOW`.
  - `RunHandle::spawn(cmd: Command) -> io::Result<RunHandle>` and `RunHandle::stop(self, grace: Duration)
    -> io::Result<ExitStatus>`: Windows uses a Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` and terminates the
    whole tree; Unix puts the child in its own process group and sends SIGTERM, then SIGKILL to the group after
    `grace`. No orphans in either case.
  - `OutputDecoder` (stateful, for chunked stdout and stderr): UTF-8, strips a leading BOM, converts CRLF to LF
    across chunk boundaries, replaces invalid bytes with U+FFFD. Document that legacy code pages are not decoded.
  - `LocalPath(PathBuf)` and `RemotePath(String)` newtypes that do not convert into each other;
    `RemotePath::join` always uses `/`; `LocalPath::eq_fs` is case-insensitive on Windows only;
    `LocalPath::to_long_path()` adds the `\\?\` prefix on Windows for absolute paths over 259 characters and
    handles UNC (`\\server\share` becomes `\\?\UNC\server\share`); identity elsewhere.
  - `find_ssh() -> Option<PathBuf>`: Windows tries `C:\Windows\System32\OpenSSH\ssh.exe` then PATH; Unix uses PATH.
    `ssh_agent_available() -> bool`: true if `SSH_AUTH_SOCK` is set and exists, or on Windows if the named pipe
    `\\.\pipe\openssh-ssh-agent` exists.
- Out of scope — do NOT touch: `tauri/**`, `app/**`, other crates, any call site, the dashboard, signing, packaging.

## Acceptance criteria
- [ ] The API above exists with those names and signatures.
- [ ] Windows-only code is behind `#[cfg(windows)]` and the crate builds and passes tests on Linux; the
      Windows tests are real (not `ignore`d) and run in the new CI job.
- [ ] Tests on every platform: `OutputDecoder` (BOM, split CRLF across chunks, invalid UTF-8); `RemotePath`
      never produces `\`; `to_long_path` cases (short path unchanged, long path, UNC); `resolve_program` finds a
      shim in a temp dir via an explicit `path_env`.
- [ ] Unix test: `stop` kills a shell that spawned a background child (`sh -c 'sleep 60 & wait'`), and the child
      is gone afterward.
- [ ] Windows tests: `command_for` on a temp `.cmd` that echoes args with spaces, `&` and `"`; a run that spawns
      a child (`cmd /c start /b ping -n 60 127.0.0.1` or equivalent) is fully gone after `stop` (check with
      `tasklist`/process snapshot by pid); no console window (assert the creation flag is set on the Command).
- [ ] New CI job `a2m-platform-windows` on `windows-latest` runs `cargo test -p a2m-platform` and clippy.
- [ ] `cargo fmt --check`, `cargo clippy -p a2m-platform --all-targets -- -D warnings`, `cargo test -p a2m-platform`.

## How to verify
```bash
cargo fmt --check -p a2m-platform
cargo clippy -p a2m-platform --all-targets -- -D warnings
cargo test -p a2m-platform
```

## Constraints
- New dependencies: `which`, `libc` (unix only), `windows-sys` (windows only, minimal features); nothing else without
  asking in the report.
- `unsafe` only where the OS API requires it, each block with a `// SAFETY:` comment.
- You cannot run Windows here: say clearly which Windows tests were written but only run in CI.
- No `git push`, no merge. Commit on your branch only.

<!-- Orchestrator only: agent=pi branch=agent/pi/platform-process-layer base=main (record with the dispatch) -->
