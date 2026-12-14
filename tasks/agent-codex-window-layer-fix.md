# Task: fix the T2 shell window layer after independent review (B1 caller provenance, S1 connect-page chrome, S3, S2 wiring)

Plan: `command-deck-shell` r1.1, task T2 fix. Review: `git show agent/kilocode/shell-window-layer-review:tasks/reviews/shell-window-layer-review-2026-12-14.verdict.json`
(read it; findings B1, B2, S1, S2, S3). Contract (amended r1.1, binding): docs/superpowers/specs/2026-12-14-shell-ipc-contract.md.
Start from branch `agent/claude/t2-geometry-skeleton` (your T2 commit plus a geometry skeleton owned by another worker).
Files: tauri/src/window.rs, tauri/src/lib.rs, tauri/build.rs, tauri/permissions/oa2m-window.toml, tauri/tauri.conf.json, tauri/tauri.windows.conf.json, tauri/tauri.linux.conf.json, tauri/tauri.macos.conf.json, tauri/ui/index.html, tauri/Cargo.toml, tauri/Cargo.lock

## Goal
Make the amended contract true. Do not widen the remote permission set beyond the eight commands.

## Work
1. **B1, ACL provenance** (contract "Caller check" item 3). Add a small custom extractor implementing
   `tauri::ipc::CommandArg` that reads `CommandItem.acl` (`Option<Vec<ResolvedCommand>>`) with no JS arguments, and
   pass it to every `oa2m_*` command. A pure function decides: the ACL must be present and every entry must be
   `ExecutionContext::Remote { url }` whose pattern equals the pattern built for the recorded origin
   (`"<origin>/*"`, the same string `dashboard_capability` uses). Keep the existing label and URL-origin check.
   Verify the exact types in `~/.cargo/registry/src/*/tauri-2.13.0` and `tauri-utils-2.11.1` and record them.
2. **Linux fallback** (contract item 5). Determine from the tauri 2.13 and wry 0.58 sources whether the WebKitGTK
   `postMessage` fallback can be disabled or restricted for these commands. If it cannot, say so plainly in the
   `window.rs` module comment and in your final report with the blast radius; do not invent a page secret.
3. **S1, chrome-ready handshake** (contract "What the page sees" and the eighth command). Add `oa2m_chrome_ready`
   (same caller check, add it to `build.rs`, the permission set and the handler list). Windows and Linux config:
   remove `"decorations": false` (native decorations on by default). On `oa2m_chrome_ready` call
   `set_decorations(false)` on Windows and Linux only (macOS keeps `Overlay`, no-op). `show_connect_page` and
   `disconnect` set decorations back to true. Put the decision in a pure function, for example
   `decorations_after(platform, chrome_ready: bool) -> bool`, with tests. Window-state flags stay
   `SIZE | POSITION | MAXIMIZED`.
4. **S1, macOS connect page**: in `tauri/ui/index.html` add the minimum so the form is not under the traffic
   lights when `window.__OA2M__?.platform === "macos"` (a top padding on `body`). No other UI change.
5. **S2 wiring**: after window-state has restored the position, call `geometry::clamp_titlebar_visible`
   (another worker implements it in `tauri/src/geometry.rs`; DO NOT edit that file) with the main window's
   available monitors' work areas, `titlebar_h = 40 logical px converted to physical using the scale factor`, and
   `min_visible_w = 120` physical px scaled likewise; apply with `set_position`/`set_size` only if the result
   differs. Verify `Monitor::work_area()` exists in 2.13 and when the plugin restores; record it. Wiring may be
   tested only where it is pure.
6. **S3**: add the debug-build note from the contract (Trust model, S3) to the `window.rs` module comment. No code
   workaround.
7. **Tests** from the contract's list (provenance cases A then B, `Local` fails, empty ACL fails, matching passes,
   for all eight commands through the pure function; `oa2m_chrome_ready` decoration rules).

## Acceptance
- The eight-command permission set only; `tauri/capabilities/connect.json` unchanged; no new dependencies.
- `cd tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` pass.
- Your report states what is verified on Linux and what needs Windows/macOS, and answers the Linux fallback
  question in item 2.

## Out of scope: do NOT touch
`tauri/src/geometry.rs`, `tauri/capabilities/connect.json`, any crate under `crates/`, the dashboard (agent2mind).

## Constraints
- No push, no merge. Commit on your branch. If any rule in the contract cannot be implemented as written, stop and
  report which rule and why; do not weaken it.
