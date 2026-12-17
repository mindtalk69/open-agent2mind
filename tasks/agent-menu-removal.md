# Task: remove the native menu on Windows and Linux once the page's custom title bar is ready

## Objective
Contract `docs/superpowers/specs/2026-12-14-shell-ipc-contract.md`, section "Menu": on Windows and Linux the native
menu is removed and its items live in the dashboard's in-page "⋯" menu; macOS keeps the native app menu including
Server. Today `tauri/src/lib.rs` (`run()`, the `.menu(...)` builder, `on_menu_event`) builds the default menu plus a
"Server" submenu on every OS and never removes it.

## Design (follow the decorations pattern)
Decorations are already toggled by chrome readiness in `tauri/src/window.rs` (`decorations_after(platform, chrome_ready)`
near line 89, set from `oa2m_chrome_ready`, restored when the connect page is shown). Do the same for the menu:
- On Windows and Linux, when the page reports `oa2m_chrome_ready`, remove the window menu from the main window.
- When the connect page is shown (`show_connect_page` in `lib.rs`), restore the menu so Change server and
  Forget saved token stay reachable if the custom bar is not shown.
- On macOS nothing changes: the menu stays, always.
- Put the "should the menu be visible" decision in a small pure function next to `decorations_after`
  (inputs: platform, chrome_ready) so it is unit-testable like the decorations rule.

Use the Tauri 2.13 window menu API (`Window::remove_menu`, `Window::set_menu`/`hide_menu`/`show_menu`). Look the
exact names up with Context7 for Tauri 2.13.0 before editing, and read `~/.agents/skills/tauri-app-window-menu/SKILL.md`
and `~/.agents/skills/tauri-window/SKILL.md` first.

## Scope
Files: tauri/src/lib.rs, tauri/src/window.rs

- Keep `CHANGE_SERVER_ID` / `FORGET_TOKEN_ID` handling and the macOS menu untouched.
- Do not change command names, the origin/ACL checks, capabilities, or any test's intent. Do not skip tests.

## Acceptance
- New unit tests: menu is visible for every platform before chrome_ready; after chrome_ready it is hidden on
  Windows and Linux and visible on macOS; showing the connect page makes it visible again on every platform.
- `cargo fmt --check -p oa2m-shell`, `cargo clippy -p oa2m-shell --all-targets -- -D warnings`, `cargo test -p oa2m-shell` pass.
- Exactly one `generate_context!` expansion remains (this branch already has the macOS fix).
- Say plainly that nothing was run on a real Windows or Linux desktop; the menu removal is verified by unit tests only.

## How to verify
```bash
test "$(grep -rn 'generate_context!' tauri/src | wc -l)" -eq 1
cd tauri && cargo fmt --check -p oa2m-shell && cargo clippy -p oa2m-shell --all-targets -- -D warnings && cargo test -p oa2m-shell
```

## Constraints
- One commit on top of this base. No push, no merge. Never skip or delete a test.
