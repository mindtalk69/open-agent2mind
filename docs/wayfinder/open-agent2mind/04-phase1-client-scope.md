# Phase-1 desktop client scope and workstation target

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: [gpui-kit fit](02-gpui-kit-fit.md), [API inventory](03-agent2mind-api-inventory.md)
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
