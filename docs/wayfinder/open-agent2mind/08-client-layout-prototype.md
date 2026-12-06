# Desktop client layout prototype

Type: `wayfinder:prototype` · Status: closed · Assignee: claude · Blocked by: [Phase-1 scope](04-phase1-client-scope.md)
Map: [open-agent2mind](MAP.md)

## Question

How should the Phase-1 client look and flow? Make a rough gpui-kit layout or wireframe of the chosen
views: dock arrangement, Fleet table, Architecture graph, live-update indicators. The operator reacts
to it before the spec fixes the UI.

## Resolution (2026-12-06)

The operator ran the T4a shell (gpui-kit, sample data) on Windows and decided:

- **Sidebar + master-detail, no DockArea in Phase 1.** A dock is for users who arrange long-lived tools; this is a
  read-only dashboard. PRD R14 revised.
- **Five destinations:** Runs, Fleet, Plans, Assessments, Coordination (PRD R12 revised).
- **Log under the runs table**, following the selected run.

Design, states, keyboard path and copy lexicon: [`docs/spec/ui-design.md`](../../spec/ui-design.md).
