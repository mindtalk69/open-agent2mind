# Task: No SSH window on Windows, and honest text for "This computer"

Files: crates/a2m-connect/src/tunnel.rs, tauri/ui/src/App.tsx, tools/launcher-browser-check.mjs

## Goal
The operator tested the installed Windows app on 2026-12-26:
1. "Server over SSH" connects, but a black console window of `C:\WINDOWS\System32\OpenSSH\ssh.exe` opens over the
   dashboard and stays. Closing it ends the tunnel. The app is a GUI program (`windows_subsystem = "windows"`), so Windows
   gives the console program `ssh` its own window.
2. "This computer" without agent2mind says "Start it here, or connect to a server where it already runs.", but the page
   offers no way to start it.

## Context
- Read first: `start` and its tests in `crates/a2m-connect/src/tunnel.rs`; the heading block with "isn't running on this
  computer" in `tauri/ui/src/App.tsx`; the scenario that checks that line in `tools/launcher-browser-check.mjs`.
- Skills to load: none.

## Required
1. On Windows, `ssh` starts with the creation flag `CREATE_NO_WINDOW` (`0x0800_0000`) through
   `std::os::windows::process::CommandExt`, under `#[cfg(windows)]`. Use a named constant. Arguments, pipes, readiness, error
   texts and the stop on drop stay as they are, on every system.
2. The line becomes: "If it runs on a server, choose another place." Heading and buttons stay. Update the browser check.

## Acceptance criteria
- [ ] A `#[cfg(windows)]` test starts a console program through the same helper that `start` uses and proves that it has no
      console window (for example, a child PowerShell that prints the result of `GetConsoleWindow`). It runs in the
      `cargo test -p a2m-connect` step of the `tauri-windows` job.
- [ ] No existing test removed or weakened; no new dependency; clippy is clean, also for code that only Windows compiles:
      no unused import or function on Linux and macOS.
- [ ] Say in your summary that the Windows part was not run on this Linux server.

## How to verify
```bash
cargo fmt --all --check && cargo clippy -p a2m-connect --all-targets -- -D warnings && cargo test -p a2m-connect && (cd tauri/ui && npm ci && npm run build && npx tsc --noEmit) && node tools/check-tokens.mjs && node --test tools/*.test.mjs
```

## Constraints
- Do not touch `tauri/src`, the workflow or the SSH arguments. Never touch port 7317. No push, merge, rebase or branch switch.

<!-- Orchestrator only: core lane, Hermes picks; base=tasks/windows-hidden-ssh-base; the Windows proof comes from the PR's CI -->
