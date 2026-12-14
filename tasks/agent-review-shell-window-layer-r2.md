# Task: independent RE-review of T2, the shell window layer (command-deck shell r1.1, integrated head)

Plan: `command-deck-shell` r1, task T2 (docs/superpowers/plans/2026-12-14-command-deck-shell.md).
Implementation brief: `tasks/agent-codex-shell-window-layer.md`. Contract (amended r1.1, binding):
`docs/superpowers/specs/2026-12-14-shell-ipc-contract.md`. Read both first and judge the diff against them.
Files: tasks/reviews/shell-window-layer-rereview-2026-12-14.verdict.json

## Goal
An independent review of `git diff 47f615a41b2753fccea8ecc7ac1862ee81fd92bf 141c1ac9f27178730816c1c036f880cfd0700549` in
`/home/orca/projects/open-agent2mind` (branch `agent/claude/t2-integration`, base is the commit the
worker started from). Write the verdict to the one file above. Do not edit any other file.


## Previous review and what changed
A first review of the earlier head (78898e1) rejected it. Read it first:
`git show agent/kilocode/shell-window-layer-review:tasks/reviews/shell-window-layer-review-2026-12-14.verdict.json`.
Its blocking findings B1 (caller check trusted the top-level window URL; old grants could be reached from a stale
origin) and B2 (data-tauri-drag-region cannot work for the remote page) and should-fix S1, S2, S3 drove contract r1.1
and these follow-up commits: a8b93c6 (provenance check via the resolved ACL, `oa2m_chrome_ready`, decorations
handshake, clamp wiring), e29ec93 (cleanup), 1c6e800 and 141c1ac (integration of `tauri/src/geometry.rs`, the pure
`clamp_titlebar_visible`, plus a whitespace-only `cargo fmt`). B2 is a dashboard-side change (T3) and is out of scope
here except that no `data-tauri-drag-region` guidance may remain in the contract.
For EACH of B1, B2, S1, S2, S3 state resolved / partly resolved / not resolved with evidence (file and line), then look
for NEW problems introduced by the fix.

## Extra places to look
- `acl_matches_origin` and the `CallerAcl` extractor: is the ACL the Tauri resolver attaches really the entry that
  matched the calling document's URL, and can a stale-origin frame still pass? Check against tauri-2.13.0 sources.
- The Linux postMessage fallback residual risk stated in `window.rs`: is the statement accurate and complete?
- `decorations_after` and where `set_chrome_ready` is called (connect page, disconnect, chrome-ready): can decorations
  end up off while the connect page is showing, on any path?
- `clamp_main_geometry` in `lib.rs` and `tauri/src/geometry.rs`: correctness of the four rules in the contract
  (section Window geometry), integer overflow, ordering relative to window-state restore, scale-factor use.
- The eight provenance tests are one macro over a pure function; say whether they actually prove each command is
  guarded, and what else would.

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
  --all-targets -- -D warnings`, `cargo test` in `tauri/` pass (52 tests, 0 ignored).
- Not run anywhere: Windows, macOS, or any live webview. CI is currently unavailable (account billing), so there
  is no Windows or macOS build signal.
- The `tauri/` crate is excluded from the root workspace and has its own `Cargo.lock`.

## Report format
`tasks/reviews/shell-window-layer-rereview-2026-12-14.verdict.json`, same shape as the existing verdict files in
that folder: `verdict` (accept | accept-with-should-fix | reject), `reviewer`, `task`, `base`, `head`, `findings`
(each with `id`, `severity` blocking | should-fix | nit, `file`, `line`, `problem`, `fix`), `checks` (commands run
and results), `unverified`, `notes`. Separate blocking findings from suggestions, and list what you could not verify.

## How to verify
```bash
cd tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```
The first build compiles Tauri (minutes). Run it once.
