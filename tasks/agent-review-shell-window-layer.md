# Task: independent review of T2, the shell window layer (command-deck shell r1)

Plan: `command-deck-shell` r1, task T2 (docs/superpowers/plans/2026-12-14-command-deck-shell.md).
Implementation brief: `tasks/agent-codex-shell-window-layer.md`. Contract the implementation must follow:
`docs/superpowers/specs/2026-12-14-shell-ipc-contract.md`. Read both first and judge the diff against them.
Files: tasks/reviews/shell-window-layer-review-2026-12-14.verdict.json

## Goal
An independent review of `git diff 47f615a41b2753fccea8ecc7ac1862ee81fd92bf 78898e1a8be38efe194837a8df64a9258a0d558e` in
`/home/orca/projects/open-agent2mind` (branch `agent/codex/shell-window-layer-run-2`, base is the commit the
worker started from). Write the verdict to the one file above. Do not edit any other file.

## What the change is for
The Tauri shell navigates its main window to a remote agent2mind dashboard. The change gives that remote page a
small, origin-checked IPC surface (window minimize/maximize/close/drag/state, change server, forget saved token)
so the dashboard can draw its own title bar, adds per-OS window config (no OS title bar on Windows and Linux,
overlay title bar on macOS), and wires the window-state and single-instance plugins.
This is a trust boundary: the remote page is untrusted code from a configured server.

## Where to look hardest
- Every way a caller that is not the recorded dashboard origin on the `main` window could invoke any of the
  seven commands, or any other app command (`connect`, `saved_server`, `forget_saved`).
- Whether any granted capability can outlive its intended scope (after Change server, Forget token, a failed
  navigation, or a second connect to another origin).
- Anything a command returns or logs that could expose the token, the saved server URL, tunnel settings or paths.
- Dependency and lockfile changes against the allowed list (only `tauri-plugin-window-state`,
  `tauri-plugin-single-instance` and the `tauri` `dynamic-acl` feature are allowed).
- The Rust against current Tauri 2.13 behaviour: check the APIs and permission/capability semantics used against
  the installed crate sources (`~/.cargo/registry/src/*/tauri-2.13.0`) rather than assuming.
- The per-OS config files, the macOS-only menu, and what a user sees on each OS after this change.
- Concurrency (mutex use, lock ordering) and error paths.

## Facts you cannot infer
- Verified on Linux by the orchestrator in the worker's worktree: `cargo fmt --check`, `cargo clippy
  --all-targets -- -D warnings`, `cargo test` in `tauri/` pass (27 tests, 0 ignored).
- Not run anywhere: Windows, macOS, or any live webview. CI is currently unavailable (account billing), so there
  is no Windows or macOS build signal.
- The `tauri/` crate is excluded from the root workspace and has its own `Cargo.lock`.

## Report format
`tasks/reviews/shell-window-layer-review-2026-12-14.verdict.json`, same shape as the existing verdict files in
that folder: `verdict` (accept | accept-with-should-fix | reject), `reviewer`, `task`, `base`, `head`, `findings`
(each with `id`, `severity` blocking | should-fix | nit, `file`, `line`, `problem`, `fix`), `checks` (commands run
and results), `unverified`, `notes`. Separate blocking findings from suggestions, and list what you could not verify.

## How to verify
```bash
cd tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```
The first build compiles Tauri (minutes). Run it once.
