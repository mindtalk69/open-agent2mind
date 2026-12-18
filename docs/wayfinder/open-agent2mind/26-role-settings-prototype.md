# Role settings in the prototype

Type: `wayfinder:prototype` · Status: open · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Does the variant D page stay easy to understand once it carries all four roles? Extend the throwaway
prototype (branch `prototype/settings-page`) per
[Settings for Assistant, Decisions and Reviewer](25-settings-for-assistant-decisions-reviewer.md): role rows
per project switched on by the level, Profiles grouped by role, the Decisions row showing backup vs
challenger, the optional Assistant toggle on Normal, the read-only Reviewer with its policy, using the motion
and theming rules from [Settings page prototype](24-settings-page-prototype.md). Floors stay placeholders.

## Prototype (2026-12-18)

Branch `prototype/settings-page`, commit `daba741` (never merged). Three layouts of the variant D page with all
four roles, same cult-ui style, token theming and motion rules:

- **E, rows per project:** each project card lists Orchestrator, Assistant, Decisions, Reviewer as rows; off
  roles are dimmed with the reason; the Assistant toggle appears on Normal; Decisions on Hard shows
  "+ MS Decision: backup for routine · challenger for high impact"; Reviewer marked read-only.
- **F, matrix:** projects down, roles across, one cell each; clicking a cell opens a detail panel explaining
  the role, its check, and its status.
- **G, focus one role:** animated tabs for the four roles; each tab is the variant D page for that role only,
  with that role's profiles on top.

Awaiting the operator's reaction.
