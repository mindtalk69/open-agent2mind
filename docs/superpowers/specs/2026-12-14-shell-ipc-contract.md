# Shell IPC contract for the command-deck chrome (T0)

Status: authorized with plan `command-deck-shell` r1 (2026-12-14). **Amended r1.1 (2026-12-14)** after the independent
review of T2 (`tasks/reviews/shell-window-layer-review-2026-12-14.verdict.json`, branch
`agent/kilocode/shell-window-layer-review`): caller-check provenance (B1), drag marker (B2), connect-page chrome (S1),
window clamp (S2), debug-build note (S3). Amendments are marked **[r1.1]**. **Amended r1.2 (2026-12-14)** after the
re-review of the integrated head (`tasks/reviews/shell-window-layer-rereview-2026-12-14.verdict.json`, branch
`agent/kilocode/shell-window-layer-rereview`): the Linux transport decision (B1, operator accepted option A),
navigation-bound chrome readiness (S1), maximized clamp (S2), full-width title-bar guarantee (S4), overflow (S5),
handler-level tests (S6). Amendments are marked **[r1.2]**. Owner: orchestrator. Security-sensitive:
workers implement this exactly and may not widen it; changes come back to the orchestrator.

## Goal
The dashboard (agent2mind `public/`, served by the Node server) draws its own title bar inside the Tauri
shell. It needs a handful of window actions, and nothing else, from the shell.

## Trust model
- The remote page gets **no** Tauri access today (`tauri/capabilities/connect.json` is for the bundled
  connect page only). That stays true for every command not listed below.
- The server origin is dynamic: the user's URL, or `http://127.0.0.1:<port>` in SSH-tunnel mode.
- `Manager::add_capability` (Tauri 2.13.0, `dynamic-acl`) can add a capability at runtime but not remove one.
  So the ACL grant is a coarse outer gate and **each command re-checks the caller itself**.
- **[r1.1]** Checking only `window.url()` is not enough: it names the top-level document, not the document that sent
  the call. A grant for an old origin A stays in the ACL; if the current page B embeds a frame from A, a call from
  that frame resolves against A's old grant while `window.url()` is B. So the check must also use the **resolved
  ACL entry that let the call through** (below).

- **[r1.1, S3]** In debug-assertion builds Tauri's own ACL rejection messages list the allowed remote URL patterns,
  which can reveal earlier server origins (including tunnel loopback ports). Release builds return a generic
  rejection. Accepted residual risk: development builds must not be pointed at untrusted dashboards with a
  sensitive saved connection. Document this in the `window.rs` module comment; no code workaround.

## Commands (app commands, all in `tauri/src/window.rs`)

| Command | Args | Returns | Effect |
|---|---|---|---|
| `oa2m_window_minimize` | none | `()` | minimize the main window |
| `oa2m_window_toggle_maximize` | none | `()` | maximize, or restore if maximized |
| `oa2m_window_close` | none | `()` | close the main window (same path as the native close button) |
| `oa2m_window_start_drag` | none | `()` | `start_dragging` (only valid on mouse down) |
| `oa2m_window_state` | none | `{ maximized: bool, fullscreen: bool, focused: bool }` | current state; the page calls it on `resize` and `focus`/`blur` |
| `oa2m_change_server` | none | `()` | navigate back to the connect page (same as the Server menu item) |
| `oa2m_forget_saved` | none | `()` | same as the "Forget saved token" menu item (only removes access) |
| `oa2m_chrome_ready` | none | `()` | **[r1.1]** the dashboard has drawn its own title bar: on Windows and Linux the shell now turns native decorations off (macOS: no-op) |

There are now **eight** commands. Nothing returns the token, the saved server URL, the tunnel settings, or any path. `connect`,
`saved_server` and every other existing command stay connect-page-only.

## Caller check (every `oa2m_*` command, before doing anything)
1. The calling webview label is `main`.
2. The calling webview's current URL has the **same origin** (scheme, host, port) as the origin the shell
   recorded when the last `connect` succeeded (`Arc<Mutex<Option<Origin>>>` in app state). No recorded
   origin (connect page, or after "Change server") means every `oa2m_*` call fails with `"forbidden"`.
3. **[r1.1] ACL provenance.** The resolved ACL for the call (`CommandItem.acl: Option<Vec<ResolvedCommand>>`,
   Tauri 2.13, read through a small custom `CommandArg` extractor, no JS arguments) must be present and every
   entry must have `ExecutionContext::Remote { url }` whose pattern equals the pattern the shell built for the
   **recorded** origin (`"<origin>/*"`). A call authorized by any other pattern (a stale origin's grant) or by a
   `Local` context fails. The worker verifies the exact types against the installed 2.13.0 sources and records
   them in the PR.
4. Otherwise `Err("forbidden")`. Rejected calls are not logged with URLs or tokens.
5. **[r1.1] Linux native-message fallback.** wry's WebKitGTK fallback (`postMessage`) attributes every frame's
   message to the top-level URL, so item 3 cannot distinguish frames there. The worker determines from the
   2.13 and wry 0.58 sources whether that path can be disabled or restricted for these commands. If not, it
   records the residual risk (and the blast radius: the eight commands only, no token) in the PR and returns the
   decision to the orchestrator. It does not invent a page-supplied secret.
   **[r1.2] Decision (operator, 2026-12-14): option A, accept.** Tauri 2.13 and wry 0.58.2 offer no switch for
   that transport, so on Linux an embedded frame can be authorized as the current dashboard. Bound: the eight
   commands only, no token read; they act on the window and on access (log out, change server). Mitigation
   (T3, agent2mind side, mandatory acceptance criterion): the dashboard HTML response carries
   `Content-Security-Policy: frame-src 'self'; frame-ancestors 'self'` on every response, so the page can embed no
   cross-origin frame. **[r1.2a, 2026-12-14]** Corrected from `'none'`: the dashboard's Architecture tab embeds
   same-origin `/characters/*-loop.html` frames (the server already sends `x-frame-options: SAMEORIGIN` for that),
   and `'none'` would break them. A same-origin frame already carries the dashboard's own trust and passes the
   ACL provenance check on every platform, so `'self'` adds no residual risk beyond the accepted one. The residual risk stays written in the `window.rs` module comment. A regression test for the
   stale-origin case stays. Do not disable the commands on Linux.

## Capability (added at connect time, replaced never)
After a successful connect the shell calls `app.add_capability(...)` for identifier
`remote-dashboard-<hash of origin>` with `remote.urls = ["<origin>/*"]`, `windows = ["main"]` and exactly
one permission set, `allow-oa2m-window` (the eight commands above, defined in
`tauri/permissions/oa2m-window.toml` and registered with the build script's app manifest). No `core:*`
permission, no `fs`, `shell`, `http`, `opener` or `dialog`. Adding the same identifier twice is skipped.

## What the page sees
- `app.withGlobalTauri: true`, so the page calls `window.__TAURI__.core.invoke('oa2m_window_minimize')`
  (the worker verifies the exact global in 2.13.0 and records it in the PR).
- An `initialization_script` sets `window.__OA2M__ = { shell: true, platform: "windows"|"macos"|"linux" }`
  on the main window before page scripts run. The platform comes from `std::env::consts::OS`.
  The dashboard shows its chrome only when `window.__OA2M__?.shell === true`.
- **[r1.2, S1]** Chrome readiness belongs to the **document**, not the window. Native decorations are turned back on
  whenever the main webview starts a top-level navigation or loads a document that is not the recorded dashboard
  origin (including the bundled connect page reached by history, reload or `?manual=1`), through a native
  navigation / page-load hook (verify in tauri 2.13: `on_navigation`, `on_page_load`), not only on the explicit
  Change server / Forget paths. A failed `set_decorations` call is logged without URLs and is never reported as a
  successful return. The dashboard calls `oa2m_chrome_ready` again after every load.
- macOS: `titleBarStyle: "Overlay"`, `hiddenTitle: true`, native traffic lights stay, dashboard leaves 78px
  of left padding. Windows and Linux: **[r1.1]** native decorations are **on** by default and turned off only
  after the dashboard calls `oa2m_chrome_ready`. The bundled connect page, a failed connect and any server whose
  dashboard has no custom chrome therefore keep a normal title bar. Decorations are turned back on whenever the
  shell shows the connect page (Change server, Forget saved token, disconnect). Window-state restore must not
  persist decorations (flags stay SIZE | POSITION | MAXIMIZED).
- **[r1.1]** Dragging is the dashboard's, with its **own marker**, not `data-tauri-drag-region`: Tauri's built-in
  handler for that attribute calls `plugin:window|start_dragging` / `internal_toggle_maximize`, which the remote
  grant correctly does not include, and it stops the event so a later handler cannot catch it. The dashboard
  uses `data-oa2m-drag` on non-interactive areas with its own `mousedown` (primary button, not on an
  interactive child) calling `oa2m_window_start_drag`, and `dblclick` calling `oa2m_window_toggle_maximize`.
  The attribute `data-tauri-drag-region` must not appear in the dashboard. Resize borders stay native.
- Browser tab (no shell): `window.__OA2M__` is undefined and the dashboard renders exactly as today.

## Menu
Windows and Linux: the native menu is removed; its items become the in-page "⋯" menu (File, Edit, Window,
Help, Server) calling the commands above plus plain browser actions (copy, paste, reload through the
dashboard, not the shell). macOS keeps a native app menu including Server.

## Tests the implementer must add (`tauri/src/window.rs`)
- Origin comparison: same origin passes; different port, scheme, host or userinfo fails; no recorded
  origin fails; `http://127.0.0.1:1234` vs `http://127.0.0.1:1235` fails.
- The capability is built with `urls = ["<origin>/*"]` for a tunnel loopback origin and for an https origin.
- "Change server" clears the recorded origin so later calls fail.
- **[r1.1]** ACL provenance: a call whose resolved ACL pattern is a previously recorded origin's pattern fails
  while the recorded origin is a different one (A then B), for all eight commands; `Local` context fails; no ACL
  entry fails; the matching pattern passes. Provide a pure function over `(Option<Vec<ResolvedCommand>>-like
  input, recorded origin)` so this is testable without a webview.
- **[r1.1]** `oa2m_chrome_ready` turns decorations off only on Windows and Linux, and showing the connect page
  turns them on again.
- **[r1.2, S6]** Handler-level tests: use Tauri's mock runtime (`tauri::test`, feature `test` as a
  dev-dependency feature only, no new crate) so that for **each of the eight commands** a call through the real
  invoke handler with a stale-origin, `Local`, missing-ACL or cleared-origin request returns `forbidden` and has no
  side effect (window state unchanged, origin unchanged). Removing the guard from any one command must turn a test
  red. If the mock runtime cannot express the ACL resolution, say so and keep the pure predicate tests plus the
  strongest feasible handler test; do not claim coverage that is not there. Also a navigation-hook test for S1.

## Window geometry **[r1.1, r1.2]**
After window-state restores a position, the shell keeps the title-bar region (the top 40 logical px of the window,
full width) inside an available monitor work area. **[r1.2, S4]** The caller must request the **full width** (pass
`min_visible_w` at least the window width), so a window at `x = 1800` on a 1920 work area is moved, not left with
its right-side controls off screen; there is no separate 120 px rule. **[r1.2, S2]** Clamp the restored **normal**
rectangle before applying the saved maximized state, or skip the clamp when the window is maximized: the invisible
border of an already-maximized native window (for example `(-8,-8,1936,1056)` around a `(0,0,1920,1040)` work area)
is not an off-screen window. **[r1.2, S5]** Overlap areas are computed in `u64` (or wider); no panic or wrap for
dimensions up to `u32::MAX`. Add maximum-dimension boundary tests. The pure function is `clamp_titlebar_visible` in
`tauri/src/geometry.rs` (signature fixed; the orchestrator committed the skeleton). Covered cases: monitor
removed, negative coordinates, window larger than the work area, DPI scale changes (the caller converts to
physical pixels).

## Out of scope here
Tray, notifications, autostart, deep-link (T8); packaging (T9); the dashboard code (T3).
