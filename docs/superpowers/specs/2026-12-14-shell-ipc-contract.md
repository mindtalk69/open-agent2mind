# Shell IPC contract for the command-deck chrome (T0)

Status: authorized with plan `command-deck-shell` r1 (2026-12-14). Owner: orchestrator. Security-sensitive:
workers implement this exactly and may not widen it; changes come back to the orchestrator.

## Goal
The dashboard (agent2mind `public/`, served by the Node server) draws its own title bar inside the Tauri
shell. It needs a handful of window actions, and nothing else, from the shell.

## Trust model
- The remote page gets **no** Tauri access today (`tauri/capabilities/connect.json` is for the bundled
  connect page only). That stays true for every command not listed below.
- The server origin is dynamic: the user's URL, or `http://127.0.0.1:<port>` in SSH-tunnel mode.
- `Manager::add_capability` (Tauri 2.13.0, `dynamic-acl`) can add a capability at runtime but not remove one.
  So the ACL grant is a coarse outer gate and **each command re-checks the caller itself**. A stale grant
  after "Change server" therefore cannot do anything.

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

Nothing returns the token, the saved server URL, the tunnel settings, or any path. `connect`,
`saved_server` and every other existing command stay connect-page-only.

## Caller check (every `oa2m_*` command, before doing anything)
1. The calling webview label is `main`.
2. The calling webview's current URL has the **same origin** (scheme, host, port) as the origin the shell
   recorded when the last `connect` succeeded (`Arc<Mutex<Option<Origin>>>` in app state). No recorded
   origin (connect page, or after "Change server") means every `oa2m_*` call fails with `"forbidden"`.
3. Otherwise `Err("forbidden")`. Rejected calls are not logged with URLs or tokens.

## Capability (added at connect time, replaced never)
After a successful connect the shell calls `app.add_capability(...)` for identifier
`remote-dashboard-<hash of origin>` with `remote.urls = ["<origin>/*"]`, `windows = ["main"]` and exactly
one permission set, `allow-oa2m-window` (the seven commands above, defined in
`tauri/permissions/oa2m-window.toml` and registered with the build script's app manifest). No `core:*`
permission, no `fs`, `shell`, `http`, `opener` or `dialog`. Adding the same identifier twice is skipped.

## What the page sees
- `app.withGlobalTauri: true`, so the page calls `window.__TAURI__.core.invoke('oa2m_window_minimize')`
  (the worker verifies the exact global in 2.13.0 and records it in the PR).
- An `initialization_script` sets `window.__OA2M__ = { shell: true, platform: "windows"|"macos"|"linux" }`
  on the main window before page scripts run. The platform comes from `std::env::consts::OS`.
  The dashboard shows its chrome only when `window.__OA2M__?.shell === true`.
- macOS: `titleBarStyle: "Overlay"`, `hiddenTitle: true`, native traffic lights stay, dashboard leaves 78px
  of left padding. Windows and Linux: `decorations: false`, the dashboard draws minimize, maximize and close.
- Dragging is the dashboard's: `data-tauri-drag-region` on non-interactive areas plus double-click calling
  `oa2m_window_toggle_maximize`. Resize borders stay native.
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

## Out of scope here
Tray, notifications, autostart, deep-link (T8); packaging (T9); the dashboard code (T3).
