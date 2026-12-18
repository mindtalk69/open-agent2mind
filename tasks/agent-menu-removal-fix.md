# Task: fix review findings F1 and F2 on the native-menu removal (fix for agent/codex/menu-removal-r5aba2b0049faac46)

Files: tauri/src/window.rs, tauri/src/lib.rs

## Context
Independent review (muse, `tasks/reviews/menu-review-2026-12-18.verdict.json` on branch
`agent/muse/review-menu-r3261998cf19765ae`) accepted the branch with two items to fix. Continue on this branch (it is your base).

## F1 (should-fix): the restore wiring is untested
`native_menu_restored_on_connect_page_on_every_platform` only maps literal bools through `menu_visible_after`; it never calls
`show_connect_page`, `disconnect`, or `set_chrome_ready`. Deleting the `set_chrome_ready(&main, false)` call in `disconnect`
(lib.rs ~line 89) would leave every test green. Add a test that exercises the real wiring:
- Preferred: a `MockRuntime` test (pattern: the existing `mock_builder()` tests in window.rs) that builds the app and main
  window with a menu, calls the real `set_chrome_ready(&window, true)` then `show_connect_page`/`disconnect`-equivalent
  path, and asserts the observable result (`window.menu()` / decorations). If the mock runtime does not track menus on
  Linux, extract the restore decision into a small pure function (inputs: platform, chrome_ready, whether the window has a
  menu, whether the app has a menu; output: Remove | Restore | Nothing | Error) and test that, plus a test that proves
  `disconnect` still calls `set_chrome_ready(.., false)` (for example by asserting the decorations/chrome flag the same
  call also resets).
- Required proof: say in your report which single-line deletion you tried (remove the `set_chrome_ready(&main, false)`
  call in `disconnect`) and show that at least one test fails, then restore it.

## F2 (nit): duplicate rule
`menu_visible_after` is byte-for-byte `decorations_after`. Keep one function (name it for the shared rule, for example
`custom_chrome_active`, or have `menu_visible_after` call `decorations_after`) so the two rules cannot diverge. Keep all
existing tests passing; adjust their calls only as needed, never delete or skip a test.

## Not in scope
F3 (restore with no app menu returns Ok) and F4 (restored menu is not app-wide) have no effect today; leave them.

## Acceptance
- A new test fails when the `set_chrome_ready(.., false)` call in `disconnect` is removed; with it present all tests pass.
- Exactly one `generate_context!` expansion; fmt, clippy `-D warnings` and `cargo test -p oa2m-shell` pass; test count only grows.
- Say plainly that nothing ran on a real Windows or Linux desktop.

## How to verify
```bash
test "$(grep -rn 'generate_context!' tauri/src | wc -l)" -eq 1
cd tauri && cargo fmt --check -p oa2m-shell && cargo clippy -p oa2m-shell --all-targets -- -D warnings && cargo test -p oa2m-shell
```

## Constraints
- One commit on top of this base. No push, no merge. Never skip or delete a test.
