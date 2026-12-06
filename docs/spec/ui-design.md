# Phase-1 UI design (draft for ticket 08)

Status: **draft, awaiting operator reaction.** Grounded in the gpui-kit
[Design Guides](https://gpui-kit.com/docs/design-guides.md) and
[Coding Guides](https://gpui-kit.com/docs/coding-guides.md) (normative for this project). It answers
[ticket 08](../wayfinder/open-agent2mind/08-client-layout-prototype.md) and PRD R10–R14; the T4a shell
(`app/`, sample data) is the thing to react to. Nothing here changes code yet.

## 1. The task

Per the guides' "Start from the task":

| Question | Answer |
|---|---|
| Primary task | See what the agent fleet is doing right now and whether anything needs the operator. |
| Object viewed | A **run** (a task on the live feed), then the fleet, plans, assessments and coordination around it. |
| Actions that stay available | None mutate. Phase 1 is read-only (PRD R8). Available: switch destination, select a row, search or scroll a log, dismiss a notice. |
| Information needed to decide | Run state, agent, how long, last log lines; fleet readiness and busy; plan lifecycle state and revision; review state of a task. |
| Hard states | Empty (no runs), loading (first snapshot), error (401, unreachable), offline or stale (last data kept), read-only. |
| Keyboard path | Section 5. |

## 2. Shell

**Sidebar workspace** (guides, "Choose a stable shell"): persistent navigation beside a changing view, with
**master-detail** inside Runs, Plans and Assessments. Window minimum 800×600 (already set).

```text
┌──────────────────────────────────────────────────────────────────────┐
│ open-agent2mind                                           (title bar)│
├────────────┬─────────────────────────────────────────────────────────┤
│ ● Runs     │  master: runs table (select a row)                      │
│   Fleet    │  State · Agent · Type · Task · Elapsed                  │
│   Plans    ├─────────────────────────────────────────────────────────┤
│   Assess…  │  detail: log of the selected run (append-only list)     │
│   Coord…   │  [00:00:01] worker: …                                   │
├────────────┴─────────────────────────────────────────────────────────┤
│ ● Live · updated 3 s ago                         4 runs · seq 128    │
└──────────────────────────────────────────────────────────────────────┘
```

- **Destinations are nouns**, no wrapper words: `Runs`, `Fleet`, `Plans`, `Assessments`, `Coordination`
  (guides, "Let context carry context"). The sidebar header `Workspace` and the in-view titles repeat what
  the sidebar already says; drop them.
- **No DockArea in Phase 1.** The guides: "a dock only when users need to arrange long-lived tools or
  documents." A read-only dashboard needs persistent navigation and resizable master-detail, not user-arranged
  tool windows. This **revises PRD R14** (decision 1 below).
- The status bar carries the **connection indicator**: icon plus text, never colour alone. Text comes from
  `StreamStatus` and `ConnectionState`: `Live`, `Reconnecting (attempt 2)`, `Polling every 1.5 s`,
  `Offline`. `updated N s ago` comes from `last_sync_at`; `stale` shows `Out of date` in the warning token.
  `seq` is a diagnostic: muted, right side.

## 3. Views

**Runs (T4).** Master: `DataTable` of `live_rows`, one row per task, selection by task id (stable id, not row
index; guides, "Stable identity"). Detail: log of the **selected run** from `/api/runs/log` by offset in a
`VirtualList`, auto-following the tail unless the user scrolls up. State column pairs text with the tone
(`stage_label`), never colour alone. Neutral badges, semantic colour only for failed or blocked. The split is
resizable; only the log and the table scroll.

**Fleet (T5).** `DataTable`: Agent, Model, Lane, Ready, Busy, Provider. Above it, a coordinator strip
(`Claude`, `Hermes`, `JEV`) showing each one's last event time when coordination data has it, else `No data`.
`Ready` and `Busy` are text (`Yes`/`No`) so they survive grayscale.

**Plans, Assessments, Coordination (T6).** Three destinations.
- Plans and Assessments: master-detail. Master is a `DataTable` (id, state label, project, revision, counts).
  Detail shows the objective, a task table (id, state, agent, attempt) and, for assessments, the stages.
- Coordination: the inbox as a list; no detail pane until the payload shape is pinned (`Untyped` today).

**Alerts (R13).** In-app `Notification` for each new `/api/notices` entry (`NoticeTracker::update`). Severity
from the notice, never decoration. No Windows toasts yet.

## 4. States every view must have

| State | Behaviour |
|---|---|
| Loading | Skeleton only while the first snapshot is genuinely loading and the shape is known. |
| Empty | Say what is missing and the next step: `No runs yet. Runs appear here when a worker starts.` |
| Offline or stale | Keep the last data on screen, status bar says `Reconnecting` or `Polling`; never blank the table. |
| Error | `Couldn't connect to agent2mind. Check the address and token, then retry.` Auth failure is its own message. |
| Read-only | No control suggests editing. No Button for navigation (use sidebar items). |

## 5. Keyboard path

`Ctrl+1`…`Ctrl+5` switch destinations (macOS `Cmd`); arrow keys move table selection; `Enter` focuses the
detail; `Tab`/`Shift+Tab` cycle sidebar, master, detail, status bar; `Esc` returns focus from an overlay to its
trigger. Table and list keyboard semantics come from the components; the shell only adds the destination
shortcuts.

## 6. Copy lexicon

Sentence case; no terminal period on labels; `…` only on commands that open something. Terms are fixed across
views, menus and notifications: **run** (a task on the live feed), **agent** (a worker), **lane**, **plan**,
**assessment**, **coordinator**. Do not mix `task` and `run` for the same object in the UI.

## 7. Review of the T4a shell against the guides

T4a is a throwaway prototype, so these are **fixes for T4–T6**, not defects in the merge.

| # | Finding | Guide | Fix |
|---|---|---|---|
| D-01 | The log pane is not tied to a run: the table has no selection. | Task, object viewed | Master-detail; log follows selection. |
| D-02 | Plans list uses `Button` with `bg(theme.accent)` for selection. | Components: `Button` is for commands | Use `DataTable` or `List` with selection. |
| D-03 | Fixed `px(200.)`, `px(240.)`, `px(340.)`, `px(24.)`. | Tokens before values | Theme spacing and rem helpers; resizable regions. |
| D-04 | Sidebar header `Workspace`; in-view titles repeat the destination. | Context economy | Drop both. |
| D-05 | `seq 4 · 2 task(s)` in the status bar. | Interface language | `2 runs` plus muted `seq 4`. |
| D-06 | No empty, loading, error or stale states. | Start from the task | Section 4. |
| D-07 | `.collapsible(false)` on the sidebar. | Responsive desktop windows | Collapse to icons near the 800 px minimum. |
| D-08 | Plan detail and task rows are plain `div` strings. | Data-heavy interfaces | Task table with aligned columns. |
| D-09 | Window is not yet verified to sit under `Root` (overlays, notifications, focus restore). | Coding Guides, bootstrap | Confirm `open_window` provides it; add a test before T6 adds `Notification`. |

## 8. Decisions for the operator

1. **R14: sidebar + master-detail instead of DockArea?** Recommended: yes, for Phase 1. DockArea comes back
   when users need to arrange tools.
2. **Five destinations** (`Runs`, `Fleet`, `Plans`, `Assessments`, `Coordination`) instead of three? Recommended:
   five; the guides favour one object per destination.
3. **Log under the runs table** (as drawn) or **to the right**? Under suits long lines; right suits tall
   windows. Recommended: under, switchable later.

Reacting to the running app is still the real test (guides, review item 8: "tested in a real window").
