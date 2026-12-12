# Tauri shell around the agent2mind web dashboard — design (short)

Status: awaiting operator approval. Date: 2026-12-12.

## Intent
Stop rebuilding agent2mind screens by hand in gpui-kit. Ship open-agent2mind as a Tauri 2 desktop
app that shows the existing agent2mind web dashboard (`agent2mind/public/`), so every screen,
animation and fix in the web UI arrives for free. Success: the Tauri app on Windows shows the same
screens as the web dashboard, connected to the Node server on mlk-server, with no screen rebuilt.

## Goals / non-goals / anti-goals
- Goals: Windows + Linux desktop app; connect screen (server URL + token); full dashboard parity.
- Non-goals: mobile (dashboard CSS is desktop-oriented; revisit later); porting API routes to Rust;
  changing the web UI; new screens.
- Anti-goals: a second copy of the UI that drifts from agent2mind; deleting the Rust crates.

## Constraints found
- The web UI uses relative `fetch('/api/...')` and a cookie login (token via `?token=` then redirect).
  A vendored copy served from Tauri's own origin would break (wrong origin, CORS).
- Node stays authoritative backend (MAP.md "staged Rust core").

## Approaches
- A. Thin shell (chosen by operator): Tauri window.
- B. Shell + Rust commands feeding the UI from `a2m-*` crates: weeks, 77 routes + SSE. Later, per screen.
- C. Keep gpui and Tauri side by side: double maintenance. Rejected.

## Design (A)
- New `tauri/` crate in the workspace. A tiny local "connect" page (HTML, bundled) asks for server
  URL + token, stored in the OS config dir (token via the OS keychain if cheap, else a mode-600 file
  — my call).
- On connect, the main window navigates to `<server>/?token=...`; the server sets its cookie and
  redirects, then the dashboard runs same-origin exactly as in a browser. No vendoring, no drift,
  UI version always equals server version (my call; replaces "vendor public/").
- Failure path: unreachable server or bad token returns to the connect page with the error.
- Dev on Linux needs `libwebkit2gtk-4.1-dev` (not installed here); Windows uses WebView2.
- CI: add a Windows build job next to the existing one.

## Decisions recorded
- Reverses MAP.md "Rejected: WebView embed" for the shell (operator, 2026-12-12).
- The gpui `app/` is frozen: kept in the repo, not extended, removed from default CI after the
  Tauri app passes the Windows smoke test (my call; operator may prefer to keep it building).
- Plugin direction (Orca, VS Code) benefits: same web UI, no extra port.
- Update memory `ui-stack-gpui-kit-only` as superseded.

## Left to the builder
Tauri 2 scaffolding, window/menu details, keychain choice, CI job, README section.
