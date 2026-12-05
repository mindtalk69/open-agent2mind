# gpui-kit fit for a remote fleet dashboard

Type: `wayfinder:research` · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Can gpui-kit v0.12 on GPUI build a desktop client that shows live data from a remote HTTP API?
Cover:

- **Build and run requirements** per OS (Linux Wayland/X11 and GPU, macOS, Windows), and the Rust
  version.
- **Async networking:** HTTP, SSE and WebSocket clients inside GPUI's executor, and updating views
  from background tasks.
- **Components available** against what the dashboard needs: DataTable, DockArea, charts or graph
  rendering for the Architecture view, a code or log viewer, notifications.
- **Headless UI testing** (`gpui_kit::test`).
- **gpui-shell:** whether its JS extensions could host any existing `public/*.js` views during the
  transition.
- **Maturity signals:** breaking changes across 0.x releases.

Primary sources: gpui-kit.com/docs, gpui-kit.com/llms-full.txt, docs.rs/gpui-kit,
github.com/longbridge/gpui-kit, gpui.rs.
