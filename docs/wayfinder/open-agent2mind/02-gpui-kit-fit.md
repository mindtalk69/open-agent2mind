# gpui-kit fit for a remote fleet dashboard

Type: `wayfinder:research` · Status: closed · Assignee: claude · Blocked by: —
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

## Resolution (2026-12-06)

**Yes, with two gaps.** gpui-kit 0.12.0 pins GPUI exactly (`gpui-pre =0.3.15`) and can build the
client.

- **Bring your own HTTP and SSE.** GPUI's default HTTP client fails every request. Use reqwest or
  `gpui-pre-reqwest-client`, and parse SSE yourself, including reconnection.
- **No graph component.** The Architecture view has to be drawn with `canvas`.
- **Strong fits:** DataTable, DockArea, Editor/VirtualList for logs, Notification.
- **Windows build:** Windows 10 or later, VS 2022 C++ with a Windows SDK, the MSVC toolchain, CMake,
  Rust 1.92 or later.
- **Windows testing caveat:** there is no headless pixel renderer. `gpui_kit::test` works for
  behaviour but cannot render on Windows, so render tests run on Linux CI with lavapipe.
- **gpui-shell cannot host `public/*.js`:** QuickJS, no DOM. Port the view models to Rust.
- **Churn:** every 0.x minor release breaks something. Pin Kit exactly and upgrade on purpose.
- **License:** GitHub reports NOASSERTION. Check the LICENSE file before redistributing.

Findings: [`docs/research/gpui-kit-fit.md`](https://github.com/mindtalk69/open-agent2mind/blob/research/gpui-kit-fit/docs/research/gpui-kit-fit.md)
on branch `research/gpui-kit-fit` (2a19cd9).
Still unknown: GPUI's GPU API on Windows; long-lived SSE behaviour across sleep; log-append
performance.
