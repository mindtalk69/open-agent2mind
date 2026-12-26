# Task: Keep the system's own window bar and menu on Windows and Linux

Files: tauri/src/lib.rs, tauri/src/window.rs

## Goal
The app always shows the native window bar and menu, on every system (operator, 2026-12-26). Today Windows and Linux hide both
once the dashboard has loaded. macOS keeps its look: its menu is already at the top of the screen.

## Context
- Read first in `tauri/src/window.rs`: `native_chrome_visible`, `MenuAction`, `menu_action`, `decoration_result`,
  `set_chrome_ready`, `should_restore_chrome`, `document_chrome`, `DashboardAccess`, `check_caller`, `oa2m_chrome_ready` and
  their tests. In `tauri/src/lib.rs`: `disconnect`, `.menu(…)`, `.on_menu_event(…)`, the init script and the two page hooks.
- The dashboard side is the task `native-frame-dashboard` in agent2mind: it draws no bar when the init script says
  `nativeFrame: true`. Dashboards of any age may still call `oa2m_chrome_ready`.
- Check Tauri calls against the source of the locked version (2.13.0) in `~/.cargo/registry`, not from memory.
- Skills to load: none.

## Required
1. **Init script.** `window.__OA2M__ = { shell: true, platform, nativeFrame }`, with `nativeFrame` `true` on Windows and Linux
   and `false` on macOS. Build the text in one pure function so it can be tested for all three systems.
2. **Never hide.** Nothing calls `set_decorations(false)` or `remove_menu()` any more. Delete the code this leaves unused,
   its page-hook calls and the tests that only describe hiding and restoring. `disconnect` keeps everything else it does,
   in the same order. If a page hook has nothing left to do, remove the hook.
3. **`oa2m_chrome_ready` stays** as a command with the same caller check, and then does nothing and returns `Ok`. An older
   dashboard must not get an error, and an untrusted caller must still get one.
4. **Reload.** Add "Reload" as the first item of the "Server" menu, with `CmdOrCtrl+R`. It reloads the page now shown. The
   drawn bar had this item, so it must not get lost. "Change server" and "Forget saved token" stay as they are.
5. Correct comments that describe the old hiding, the header of `window.rs` included.

## Acceptance criteria
- [ ] `git grep -nE "set_decorations|remove_menu" tauri/src` finds nothing.
- [ ] Tests cover the init script for the three systems, `oa2m_chrome_ready` accepted from the trusted dashboard and refused
      from an untrusted one, and the "Server" menu ids and labels where the test runtime allows it. If it does not, say so.
- [ ] Every other existing test of caller checks, origins, permissions and disconnect is unchanged and passes.
- [ ] No change to permissions, capabilities, `build.rs`, the `tauri*.conf.json` files or dependencies.
- [ ] The commit says what was not tested on real Windows, Linux and macOS windows.

## How to verify
```bash
(cd tauri/ui && npm ci && npm run build) && cargo fmt --manifest-path tauri/Cargo.toml --check && cargo clippy --manifest-path tauri/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path tauri/Cargo.toml
```

## Constraints
- Never touch port 7317. No push, merge, rebase or branch switch.
