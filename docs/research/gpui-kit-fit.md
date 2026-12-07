# gpui-kit fit for a remote fleet dashboard

Research for wayfinder ticket [02-gpui-kit-fit](../wayfinder/open-agent2mind/02-gpui-kit-fit.md).
Researched 2026-12-06 against gpui-kit **v0.12.0** (released 2026-11-30), which pins GPUI to the
`gpui-pre` **=0.3.15** snapshot. Nothing was built or installed; every claim below comes from the
documentation, the published crates or the repository sources. Statements marked **Unverified**
need a spike before the spec relies on them.

## Short answer

Yes. gpui-kit v0.12 can build a desktop client that shows live data from the remote agent2mind
HTTP API, with two caveats:

1. **gpui-kit has no working HTTP client by default.** The app must install one. The ready-made
   choice is Zed's `reqwest_client`, published as `gpui-pre-reqwest-client =0.3.15`. It runs its
   own tokio runtime and returns streaming bodies, so SSE works with a small parser that the app
   writes. No SSE or WebSocket client is built in.
2. **No node-link graph component exists.** The Architecture view must be drawn with GPUI's
   `canvas` element, `Paint` and the `plot` primitives.

The table, dock, editor, diff, tree, markdown, notification and chart components cover the rest of
the dashboard. The dock, table and editor run in Longbridge's production desktop app.
gpui-shell **cannot** host the existing `public/*.js` views: it has no DOM or browser engine.

## 1. Build and run requirements

Source: [Installation](https://gpui-kit.com/docs/installation), [Zed GPUI README](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md),
[`crates/kit/Cargo.toml`](https://github.com/longbridge/gpui-kit/blob/main/crates/kit/Cargo.toml).

| OS | Requirement (as documented) | Renderer |
| --- | --- | --- |
| macOS | macOS 15 or later; Xcode Command Line Tools (`xcode-select --install`). | Metal. Glyphs need `font-kit`, which gpui-kit already enables. |
| Windows | Windows 10 or later; VS 2022 Build Tools with "Desktop development with C++" (MSVC and a Windows SDK); the **MSVC** Rust toolchain, not GNU; CMake on `PATH`. | Win32 windowing, DirectWrite text (Zed README). The docs do not name the GPU API. |
| Linux | Verified on Ubuntu 24.04: `gcc g++ clang libfontconfig-dev libwayland-dev libwebkit2gtk-4.1-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libasound2-dev vulkan-validationlayers libvulkan1`. To run it needs a graphical Wayland or X11 session **and a working Vulkan driver**. "A headless shell or Vulkan loader without a driver is insufficient." | Vulkan. The testing page calls the Linux headless renderer "WGPU". |

- **Rust:** 1.92 or later. The locked Linux graph includes `oo7 0.6.0`, which sets MSRV 1.92
  ([Installation](https://gpui-kit.com/docs/installation#rust-and-cargo)). The crate does not
  declare `rust-version` (crates.io metadata is null), and Zed says GPUI needs "the latest version
  of stable Rust". Edition 2024 (workspace `Cargo.toml`).
- **Dependency:** a single `gpui-kit = "0.12.0"` brings in GPUI. Do not override any `gpui-pre-*`
  crate to a different version (Installation, troubleshooting).
- **Wayland and X11:** both are default features. Since 0.11, X11 is an optional default feature
  ([v0.11.0 release](https://github.com/longbridge/gpui-kit/releases/tag/v0.11.0)). A
  Wayland-only build uses `default-features = false, features = ["component", "assets"]`.
- **Optional backend:** the `gpui-fast` feature switches to Longbridge's performance fork
  [GPUI Fast](https://github.com/longbridge/gpui-fast) without changing code
  ([FAQ](https://gpui-kit.com/docs/faq)).
- **Development builds:** debug builds are much slower at runtime. The docs recommend
  `[profile.dev.package]` `opt-level = 3` for `gpui-pre`, `gpui-component`, `gpui-kit`, `taffy`,
  `rustybuzz` and others.
- **macOS app bundle:** the OS posts system notifications only from a real `.app` in a trusted
  location such as `/Applications`. A plain `cargo run` cannot post them
  ([SystemNotification](https://gpui-kit.com/docs/system-notification)).
- **Deployment fit:** the client runs on the workstation, so a GPU session there is enough. The
  headless mlk-server only serves the API. **Unknown:** the operator's workstation OS. It decides
  which row above applies.

## 2. Async networking

### Executor model

Source: [Task](https://gpui-kit.com/docs/task).

| Start from | Runs on | Use for |
| --- | --- | --- |
| `cx.spawn(async move \|this, cx\| …)` in `Context<T>` | Foreground (UI) thread | Await I/O, then `this.update(cx, \|view, cx\| { …; cx.notify(); })` |
| `cx.spawn_in(window, …)` | Foreground | Completion needs the window (focus, prompt) |
| `cx.background_spawn(…)` | Background worker pool | CPU work on owned `Send` data. It cannot touch entities. |

- Dropping a `Task` cancels it. Keep long-lived streams in an `Option<Task<()>>` field on the view
  that owns them. A bare `cx.spawn(...);` may cancel itself.
- Updating a view from background work follows one pattern: a foreground task awaits a background
  task or a stream, then calls `WeakEntity::update`, then `cx.notify()`. Compare a request id or
  revision so an old response cannot overwrite a newer one.
- The repository example `example-stream-markdown` shows a channel. A background producer sends
  chunks and a foreground receiver task applies them, tagged with a replay id.

### HTTP

Source: [Images](https://gpui-kit.com/docs/image),
[`gpui-pre-reqwest-client` 0.3.15 source](https://crates.io/crates/gpui-pre-reqwest-client),
[`crates/kit/src/lib.rs`](https://github.com/longbridge/gpui-kit/blob/main/crates/kit/src/lib.rs).

- GPUI defines an `HttpClient` trait, re-exported as `gpui_kit::http_client`. "On native
  platforms the default `HttpClient` fails every request." The app installs a client with
  `cx.set_http_client(...)` or `Application::with_http_client(...)`.
- gpui-kit does **not** depend on a client. The workspace pins
  `reqwest_client = { package = "gpui-pre-reqwest-client", version = "=0.3.15" }`, so the app adds
  that crate itself. Its `ReqwestClient` creates a tokio runtime if none is running. It returns the
  response body as a stream (`bytes_stream().into_async_read()`). It also offers
  `proxy_user_agent_and_read_timeout`, an idle-read timeout written "for long-lived responses".
- The docs say "reqwest needs a tokio runtime; GPUI's executors are not one." Their example runs
  `reqwest` on its own `LazyLock<tokio::runtime::Runtime>` and awaits the result from GPUI
  ([Images](https://gpui-kit.com/docs/image), HTTP caching section). An app can use plain
  `reqwest` this way and skip the `HttpClient` trait for its API calls.

### SSE

There is no built-in SSE client. Because the body streams, a foreground task can read
`AsyncBody` line by line, parse `data:` frames and update entities. The app owns reconnection,
`Last-Event-ID` and backoff. Today the agent2mind server streams `text/event-stream`
(`src/server.mjs`), and the web dashboard uses `EventSource` (`public/app.js`). **Unverified:**
no example in the gpui-kit docs reads a long-lived SSE stream end to end.

### WebSocket

Neither GPUI nor gpui-kit ships a native Rust WebSocket client. Only gpui-shell's JavaScript
runtime has one (`WebSocket.connect` from `websocket`). A Rust client would use a third-party
crate on the same tokio runtime and forward messages to the UI over a channel, as in the
streaming example. The current agent2mind API uses SSE, so the client does not need WebSocket.

## 3. Components against dashboard needs

Source: [gpui-kit overview, maturity labels](https://gpui-kit.com/docs) ("A page without a label
is Stable"), and each component page linked below.

| Dashboard need | gpui-kit component | Fit |
| --- | --- | --- |
| Fleet, lane and routing tables | [DataTable](https://gpui-kit.com/component/data-table) (`TableDelegate` + `TableState`) | Good. Virtual scrolling, resizable, movable and fixed columns, sorting, row, column and cell selection, context menus. The overview claims "hundreds of thousands of rows". |
| Workspace layout | [Dock / DockArea](https://gpui-kit.com/component/dock) | Good. Draggable tab groups, nested splits, left, right and bottom docks. `DockLayout` serializes for restore. Longbridge uses it in production. The freeform "tiles canvas" was removed in 0.6.2. |
| Architecture view (node-link graph) | **None.** Nearest: [Chart](https://gpui-kit.com/component/chart) (Line, Bar, Area, Pie, Radar, Candlestick, **Sankey**), [Plot primitives](https://gpui-kit.com/base/plot) (scales, shapes, axes, hover), [Tree](https://gpui-kit.com/component/tree), [`canvas` / Paint](https://gpui-kit.com/docs/paint) | Gap. Nodes, edges, layout and hit-testing are custom drawing. Sankey suits flow summaries but not a topology graph. The web view's GSAP, anime.js and MapLibre effects have no equivalent. |
| Log and output viewer | [Editor](https://gpui-kit.com/component/editor) (readonly mode, search, decorations, Tree-sitter; "200K lines"), [VirtualList](https://gpui-kit.com/component/virtual-list) (variable-height rows), [TextView](https://gpui-kit.com/component/text-view) (Markdown and simple HTML, selectable) | Good. Use VirtualList for an append-only log and Editor for a read-only, searchable file. **Unverified:** the cost of appending to a large Editor buffer at high rates. |
| Diffs for worker branches | [Diff](https://gpui-kit.com/component/diff) (unified or Git diff, virtualized, read-only) | Good. A direct match for review. |
| Notifications | [Notification](https://gpui-kit.com/component/notification) (in-app toast) plus [SystemNotification](https://gpui-kit.com/docs/system-notification) (`.system()`, `.in_app_and_system()`) | Good, with platform conditions. Linux needs a session D-Bus and an XDG notification daemon, and cannot replace or retract a notification by tag. macOS needs a `.app` bundle. Windows needs an app identity. `show_system_notification` returns `()`, so the app gets no delivery result. |
| Other | Sidebar, Tabs, StatusBar, TitleBar, Form, Select, Settings, Command palette, Dialog, Sheet, Skeleton, Spinner, Progress | All present ([llms.txt index](https://gpui-kit.com/llms.txt)). |

An embedded browser is an escape hatch, for example to reuse a web view. `gpui-webview` (Wry) is
**experimental**. On Linux it needs X11; Wayland is not supported
([WebView](https://gpui-kit.com/docs/webview)). The
[Native Extensions](https://gpui-kit.com/docs/native-extension) page still says the Linux GTK
hosting code "is unfinished; no supported path yet". The two pages disagree, so treat Linux
WebView as unsupported.

## 4. Headless UI testing (`gpui_kit::test`)

Source: [Testing](https://gpui-kit.com/docs/test).

- Enable the `test-support` feature in **dev-dependencies**. It is in the published 0.12.0 crate's
  feature list (`crates/kit/Cargo.toml`). The docs' example uses a path dependency on a Kit
  checkout, and no extra crate or fork is needed.
- `#[gpui_kit::test]` provides a `TestAppContext`. The test renders the real view in a headless
  window, finds elements by `ElementId`, and drives them with `window.click`, `input`, `press`, and
  scroll and modifier helpers. Assertions cover role, label, value, focus, visibility and bounds
  (AccessKit snapshots). `cx.wait_for(handle, timeout, predicate)` polls on the test executor's
  clock. `simulate_window_resize` and the scale-factor helpers also exist.
- The test executor does not simulate a network ("not … a network-service simulator. Provide
  controlled responses"). The client therefore needs an injectable API layer, for example a fake
  `HttpClient` or a trait over the agent2mind API.
- Headless tests still **compile** GPUI's native dependencies. Pixel tests (`--test rendering`,
  `render_to_image` / `capture_screenshot`) need Metal on macOS or WGPU on Linux; Mesa lavapipe is
  enough. Windows has no headless renderer, so pixel checks are skipped there. Kit's own CI runs
  the interaction suite on macOS, Linux and Windows, and the rendering suite on macOS and Linux.

## 5. gpui-shell as a bridge for `public/*.js`

Source: [GPUI Shell](https://gpui-kit.com/shell), [Capabilities](https://gpui-kit.com/shell/capabilities),
[design doc](https://github.com/longbridge/gpui-kit/blob/main/docs/gpui-shell.md).

**Verdict: no, not for the views.**

- "There is no WebView, no DOM, no HTML or CSS, no browser engine, and no Node.js." Scripts run
  on QuickJS on the host thread. They import `View`, `div` and controls from `"gpui-kit"` and
  `"gpui-base"`, and return a GPUI element tree. The agent2mind views build DOM, use
  `document` and `innerHTML`, and load GSAP, anime.js and MapLibre from a CDN. In
  `public/*.js`, 9 of 20 files reference `document` or `innerHTML`, and `app.js` alone has about
  460 browser-global references.
- The runtime APIs differ from the browser. `fetch` returns a buffered response
  (`text()`/`json()`/`bytes()`), with no streaming body and no `EventSource`. `WebSocket` is a
  named import, not a global constructor. `setTimeout` and `setInterval` throw; scripts use
  `cx.timer`. In production, `eval` and `Function` are removed and the built-in prototypes are
  frozen. Network access must be granted per host, method and path.
- A partial path may exist for the pure view-model files (`arch-model.js`, `exec-model.js`,
  `live-store.js`, `assign-validation.js`). They are UMD-style IIFEs that attach to
  `typeof window !== 'undefined' ? window : globalThis` and run under `node:test`. **Unverified:**
  whether a shell module can load a classic IIFE by side-effect import and read its result from
  `globalThis`. If it can, those derivations could feed rewritten shell or Rust views during the
  transition. Porting them to Rust is the more durable option.
- Maturity: gpui-shell is at milestone **M0**, "a feasibility baseline, not a stable interface …
  the script API remains experimental and is expected to change". The crate has been on crates.io
  since 0.8.1. Linking `fetch`, `websocket` or `crypto` adds about 13.5 MiB to the binary
  ([engine page](https://gpui-kit.com/shell/engine)).

## 6. Maturity signals

Source: [GitHub releases](https://github.com/longbridge/gpui-kit/releases),
[crates.io](https://crates.io/crates/gpui-kit), [FAQ](https://gpui-kit.com/docs/faq),
[Zed GPUI README](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md).

- **Cadence:** 0.2.0 shipped 2025-10. Then came 0.5.1 (2026-02), a gap, and **weekly** minor
  releases from 0.6.0 (2026-09-03) to 0.12.0 (2026-11-30). Every minor release so far carries a
  "Breaking Changes" section:
  - 0.6.0: `row_selector` renamed to `row_header`, plus module and type renames.
  - 0.6.2: the dock tiles canvas removed.
  - 0.7.0: `Root` moved to Base.
  - 0.7.2: yanked; replaced by 0.7.3.
  - 0.8.0: `gpui-wry` renamed to `gpui-webview`.
  - 0.9.0: theme structs made `#[non_exhaustive]`.
  - 0.10.0: an `EditorState` method replaced.
  - 0.11.0: `chrono` replaced by `jiff`, and X11 made optional.
  - 0.12.0: Input API changes.

  Most breaks are small and come with migration notes.
- **Upstream churn:** GPUI itself is "pre-1.0. There will often be breaking changes" (Zed).
  Longbridge republishes a `gpui-pre` snapshot of Zed **weekly**. Each Kit release pins one
  snapshot exactly (`=0.3.15`), so a Kit upgrade is also a GPUI upgrade.
- **Production use and adoption:** the desktop components are labelled Stable, "used by production
  desktop applications … including Longbridge's". The repo has about 22k stars and 1.4k forks. It
  was created in 2024-06 and was pushed 2026-12-05. crates.io shows about 725k downloads for
  `gpui-kit`. docs.rs builds 0.12.0.
- **Labels:** WebView is Experimental. gpui-shell is M0 and Experimental. WebAssembly is
  showcase-only. Mobile has a separate label.
- **License:** the docs and the crates say Apache-2.0. GitHub's license detector reports
  `NOASSERTION` for the repo, so check `LICENSE` before redistribution.

## Implications for the spec

- Pin `gpui-kit` exactly and upgrade on purpose, one minor at a time. Budget for API fixes at each
  bump.
- Put the agent2mind API behind a Rust trait: `reqwest` on its own tokio runtime, plus an SSE line
  parser. It keeps networking out of views and lets `gpui_kit::test` use a fake.
- Plan the Architecture view as custom `canvas` drawing. It is the riskiest UI item, so it is a
  good spike candidate.
- Do not plan a gpui-shell transition for the existing views. At most, port or reuse the pure
  view-model logic.

## Open unknowns

1. The operator's workstation OS and GPU. This decides the build row, the packaging and the
   notification behaviour.
2. A real long-lived SSE stream through `gpui-pre-reqwest-client`: idle timeout, reconnect, and
   behaviour across laptop sleep. The crate notes that on macOS its timeout does not fire across
   suspend.
3. Editor and VirtualList performance for high-rate log appends.
4. Whether gpui-shell can load the UMD view-model files.
5. Windows GPU backend details. The docs name only Win32 and DirectWrite.
