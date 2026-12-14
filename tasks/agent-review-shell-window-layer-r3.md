# Task: independent THIRD review of T2, the shell window layer (command-deck shell r1.2, integrated head)

Plan: `command-deck-shell` r1, task T2 (docs/superpowers/plans/2026-12-14-command-deck-shell.md).
Implementation brief: `tasks/agent-codex-shell-window-layer.md`. Contract (amended r1.2, binding):
`docs/superpowers/specs/2026-12-14-shell-ipc-contract.md`. Read both first and judge the diff against them.
Files: tasks/reviews/shell-window-layer-review3-2026-12-14.verdict.json

## Goal
An independent review of `git diff 47f615a41b2753fccea8ecc7ac1862ee81fd92bf 023e94a3af7391038bfc4462c6d3aa69a35a7ee3` in
`/home/orca/projects/open-agent2mind` (branch `agent/claude/t2-integration`, base is the commit the
worker started from). Write the verdict to the one file above. Do not edit any other file.


## Previous reviews and what changed
Two earlier reviews rejected earlier heads. Read the latest first:
`git show agent/kilocode/shell-window-layer-rereview:tasks/reviews/shell-window-layer-rereview-2026-12-14.verdict.json`
(findings B1, S1, S2, S4, S5, S6; B2 and S3 were resolved) and the contract (r1.2, binding, read the [r1.2] paragraphs).
Since that review: commit 533b1ec (document-bound chrome readiness through `on_navigation` / `on_page_load`; the clamp skips
maximized windows and requests full width; eight handler-level tests through the Tauri mock runtime; module comment records the
accepted Linux transport risk) and 023e94a (overlap areas in u64 in `tauri/src/geometry.rs`). The operator accepted the
Linux WebKitGTK transport risk for B1 (option A, contract r1.2: the dashboard must serve `frame-src 'none'; frame-ancestors 'none'`).
For EACH of B1, S1, S2, S4, S5, S6 state resolved / partly resolved / not resolved with evidence (file and line), then look
for NEW problems introduced since the last review. Do NOT re-litigate B1's accepted Linux transport decision: check only that the
residual risk is stated accurately in `window.rs` and that the stale-origin protection that CAN work still works.

## Items the orchestrator already suspects (confirm or refute with evidence)
- `crate::disconnect` now returns the decoration result and `show_connect_page` does `disconnect(app)?`: if `set_decorations`
  ever fails, "Change server" aborts before navigating, after access and the tunnel were already cleared. Is that reachable and what
  does the user see? Is the `forget_saved` path the same?
- `on_navigation` returns `document_chrome(...).is_ok()`, so a failing `set_decorations` cancels the navigation. Is that a sound
  fail-closed choice, or can it trap the user on a dashboard whose commands are forbidden?
- `should_restore_chrome` passes `new_document = true` for every top-level navigation: any problem with flicker, with the
  dashboard's own `oa2m_chrome_ready` ordering, or with same-origin navigations?
- `clamp_main_geometry` skips maximized windows entirely: does that leave a restored window unreachable in any case (maximized
  state saved, then the monitor is removed)?
- The mock-runtime handler test: does it really prove each of the eight commands is guarded (what would a removed guard in
  ONE command do to it), and what does it NOT cover (real ACL resolution on a webview, `postMessage` transports)?

## What the change is for
The Tauri shell navigates its main window to a remote agent2mind dashboard. The change gives that remote page a
small, origin-checked IPC surface (window minimize/maximize/close/drag/state, change server, forget saved token)
so the dashboard can draw its own title bar, adds per-OS window config (no OS title bar on Windows and Linux,
overlay title bar on macOS), and wires the window-state and single-instance plugins.
This is a trust boundary: the remote page is untrusted code from a configured server.

## Where to look hardest
- Every way a caller that is not the recorded dashboard origin on the `main` window could invoke any of the
  eight commands, or any other app command (`connect`, `saved_server`, `forget_saved`).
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
- Verified on Linux by the orchestrator in the integration worktree (clippy and 52 tests pass, fmt clean; the head also passed gate-push with accept): `cargo fmt --check`, `cargo clippy
  --all-targets -- -D warnings`, `cargo test` in `tauri/` pass (61 tests, 0 ignored).
- Not run anywhere: Windows, macOS, or any live webview. CI is currently unavailable (account billing), so there
  is no Windows or macOS build signal.
- The `tauri/` crate is excluded from the root workspace and has its own `Cargo.lock`.

## Report format
`tasks/reviews/shell-window-layer-review3-2026-12-14.verdict.json`, same shape as the existing verdict files in
that folder: `verdict` (accept | accept-with-should-fix | reject), `reviewer`, `task`, `base`, `head`, `findings`
(each with `id`, `severity` blocking | should-fix | nit, `file`, `line`, `problem`, `fix`), `checks` (commands run
and results), `unverified`, `notes`. Separate blocking findings from suggestions, and list what you could not verify.

## How to verify
```bash
cd tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```
The first build compiles Tauri (minutes). Run it once.
