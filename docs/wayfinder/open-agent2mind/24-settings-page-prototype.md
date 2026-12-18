# Settings page prototype

Type: `wayfinder:prototype` · Status: open · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

How should the orchestrator settings page look so the operator understands it at a glance: why there are
several profiles, which one each project uses, and whether each is allowed?

Starting idea (operator reacted to it, 2026-12-18): profile cards (e.g. Best / Balanced / Light), each
showing model + effort, score vs floor, trial status, the template it is meant for, and how many projects
use it; below them, a project list where each project picks a profile. A waiver shows as a banner.

Operator (2026-12-18): the point is a settings page that is easy to manage and understand, built on
[agmmnn/tauri-ui](https://github.com/agmmnn/tauri-ui). Scaffold the mock with `create-tauri-ui` (Vite +
React + shadcn/ui, Tauri 2), map shadcn's theme variables onto `tokens.css`, and build a rough, clickable
throwaway mock with
fake data, read-only and edit states, a failing profile, a waiver, and the first-run case. Link it here as
an asset; it is not the production page. Constraints already decided:
[Orchestrator floor score and effort level](20-orchestrator-floor-and-effort.md) (rounds 3, settings
surface) and [Orchestrator settings data and channels](21-orchestrator-settings-data-and-channels.md).

Operator (2026-12-18): prototype first. Use placeholder floors per template (Full = 58; Standard and Solo
shown as "to decide"); the operator's reaction to the mock feeds
[Orchestrator floor per template](23-orchestrator-floor-per-template.md).
