# Task: T2 fix round 3 (re-review S1, S2, S4, S6; B1 accepted as documented risk)

Plan: `command-deck-shell` r1.2. Contract (binding): docs/superpowers/specs/2026-12-14-shell-ipc-contract.md r1.2, read the
[r1.2] paragraphs first. Re-review verdict (read it):
`git show agent/kilocode/shell-window-layer-rereview:tasks/reviews/shell-window-layer-rereview-2026-12-14.verdict.json`.
Start from branch `agent/claude/t2-integration` (head 141c1ac; includes `tauri/src/geometry.rs`, which another worker edits in parallel: DO NOT touch it).
Files: tauri/src/window.rs, tauri/src/lib.rs, tauri/Cargo.toml, tauri/Cargo.lock

## Work
1. **S1, document-bound chrome readiness.** Turn native decorations back on whenever the main webview starts a top-level
   navigation to, or loads, a document that is not the recorded dashboard origin (bundled connect page reached by history,
   reload or `?manual=1` included), using a native hook (verify in tauri-2.13.0 sources: `WebviewWindowBuilder::on_navigation`,
   `on_page_load`; record which you used and why). A failed `set_decorations` is logged (no URLs) and never reported as a
   successful return. Keep the explicit restore in `disconnect` / `show_connect_page`. Put the decision in a pure,
   unit-tested function.
2. **S2 + S4, clamp caller** (`clamp_main_geometry` in `lib.rs`). (a) Do not clamp a maximized window as if it were a normal
   one: clamp the normal rectangle before the saved maximized state is applied, or skip the clamp while maximized (pick
   the one the tauri-plugin-window-state 2.5.1 API supports cleanly and say which). (b) Request the full title-bar width:
   pass `min_visible_w` = the window's outer width (the function clamps it to the window width), not 120 logical px.
   Pure helper for the argument computation with tests, including the case window `1440` wide at `x = 1800` on a `1920` work
   area moves instead of staying put.
3. **S6, handler-level tests.** Per contract r1.2 (S6): use `tauri::test` (mock runtime) via
   `[dev-dependencies] tauri = { ..., features = ["test"] }` only (no new crate; Cargo.lock may change only for that
   feature). For each of the eight commands, a call through the real invoke handler with a stale-origin, `Local`,
   missing-ACL and cleared-origin request returns `forbidden` and has no side effect. If the mock runtime cannot
   express ACL resolution, keep the predicate tests, add the strongest feasible handler test, and SAY EXACTLY what is
   and is not covered. Add a navigation-hook test for S1. Do not weaken or delete existing tests.
4. Update the `window.rs` module comment: Linux transport risk is now an accepted, documented residual risk per
   contract r1.2 (state the CSP mitigation the dashboard must serve). Do not change the eight-command surface or
   `capabilities/connect.json`.

## Out of scope
`tauri/src/geometry.rs`, the dashboard, other crates, CI files. No new crates or non-test features.

## How to verify
```bash
cd tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
git status --short   # clean
```

## Constraints
One commit. No push, no merge. In the report: which hook you used, how S2 is solved, what the S6 tests prove and do not prove,
and that nothing was run on Windows or macOS.
