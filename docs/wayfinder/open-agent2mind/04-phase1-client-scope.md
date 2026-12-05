# Phase-1 desktop client scope and workstation target

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: [gpui-kit fit](02-gpui-kit-fit.md), [API inventory](03-agent2mind-api-inventory.md)
Map: [open-agent2mind](MAP.md)

## Question

What does the first shippable open-agent2mind desktop client contain?

- Which OS the operator's workstation runs; that is the first build target.
- Which dashboard views ship first (Fleet, Architecture, Assessments, Providers, Settings, Notices…)
  and which stay web-only.
- Whether Phase 1 is read-only or also performs writes such as Apply, assign and provider edits.

## Operator input (2026-12-06, not yet a resolution)

- The workstation runs Windows with WSL. The operator asked for a recommendation between native Windows,
  native Linux and WSL.
- Provisional recommendation: **build the Phase-1 client as a native Windows app**. Under WSL, the GPU
  path goes through WSLg's translation layer, so it is the least predictable target for a GPU-rendered UI.
- The Linux build stays a secondary target.
- Confirm or revise this once [gpui-kit fit](02-gpui-kit-fit.md) reports on Windows support and on
  GPUI under WSLg.
- **Decided by the operator, 2026-12-06:** Phase-1 build target is **native Windows**. The operator's
  checkout is at `C:\DEV\open-agent2mind` (cloned from GitHub); development and builds happen there.
  The rest of this ticket (which views ship first, read-only or write) is still open.

## Resolution (2026-12-06, operator accepted every recommendation)

- **Target:** native Windows. The operator's checkout is at `C:\DEV\open-agent2mind`.
- **Views in Phase 1:** Live runs (the `/api/live/stream` SSE feed), Fleet (agents, models, lanes),
  and read-only Plans / Assessments / Coordination.
- **Phase 1b:** the Architecture graph, drawn on a GPUI `canvas`, after the
  [layout prototype](08-client-layout-prototype.md).
- **Web dashboard only, for now:** Providers, Settings, Notices.
- **Strictly read-only.** Every write (Apply, Deploy, keys, tooling) stays in the web dashboard and
  CLI until a scoped token exists. That token belongs to the Rust core.
- **Alerts:** in-app only. Windows toasts wait for packaging.

## Amendment (2026-12-06, operator)

- **Development and worker builds run on Linux (mlk-server); the product target stays native Windows.**
  The fleet runs only on Linux and Windows has no headless renderer, so workers build and test there,
  including lavapipe render tests. A `windows-latest` CI job checks that the app compiles, and the
  operator smoke-tests from `C:\DEV\open-agent2mind` at each milestone.
- Workers (copilot in the core lane, plus a qwen lane still to be added) start only after the spec is
  handed off. The map stays plan-only.

