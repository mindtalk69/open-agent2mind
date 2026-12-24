# Task: a2m-dispatch T5 - WSL launcher for Windows

Files: crates/a2m-dispatch/src/wsl.rs, crates/a2m-dispatch/src/cli.rs, crates/a2m-dispatch/src/lib.rs, .github/workflows/ci.yml

## Read first
`docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md`, "Task 5" and "Review Focus" 4-5: interfaces, test
names and argv shape there are binding. Pattern to follow: `src/launch.rs` (`LocalBash`, its outer watchdog).

## Required
1. `src/wsl.rs`: `to_wsl_path`, `Wsl { distro }` from `A2M_WSL_DISTRO`, `wsl_argv`, `impl Launcher for Wsl`.
   Path functions work on strings so the tests run on Linux too. Accept `\`, `/` and mixed separators (git on
   Windows returns `C:/...`, joins add `\`) and a `\\?\` prefix. Omit `-d <distro>` everywhere when unset.
2. `src/cli.rs`: on `cfg(windows)` use `Wsl` wherever Unix uses `LocalBash`: `run` (foreground and `--bg`, with a
   detached child), the unknown-agent probe (no `/dev/null` path on Windows), and loading `env.sh` values from
   the WSL side. Do not pass Windows-side state paths or any secret to WSL. `log` must also work on Windows.
3. Unix behaviour must not change.
4. `.github/workflows/ci.yml`, job `windows`: after the release build, upload `target/release/agent-dispatch.exe`
   and `target/release/gate-push.exe` as artifact `a2m-dispatch-windows` (retention 14 days, same
   `actions/upload-artifact` version as the other jobs, `if-no-files-found: error`).
If Windows support needs a change outside these files (for example in `run.rs`), do not make it: report it.

## How to verify
```bash
cargo test -p a2m-dispatch && cargo clippy -p a2m-dispatch --all-targets -- -D warnings && cargo fmt -p a2m-dispatch --check
bash crates/a2m-dispatch/tests/parity.sh   # parity: 0 differences
```
Windows cannot be run here: keep `cfg(windows)` code small, and list what only CI or a real machine can prove.
Commit early (path functions and tests first), then the wiring.
