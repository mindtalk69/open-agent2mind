# Settings page prototype

Type: `wayfinder:prototype` · Status: closed · Assignee: claude · Blocked by: —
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

## Prototype (2026-12-18)

Asset: branch `prototype/settings-page` (commit `ee5b9f0`, never merged), folder `tauri/prototype-settings/`,
run notes in its `PROTOTYPE.md`. Scaffolded with `create-tauri-ui@1.2.2` (Vite + React + shadcn/ui), shadcn
theme mapped onto `tokens.css`, fake data. Three structurally different variants, switchable with the bottom
bar or `?variant=`:

- **A, Profile cards:** profiles across the top (model + effort, score bar against the floor, trial, verdict,
  fallback, who uses it); projects below pick a profile with one click.
- **B, Project table + explain:** projects first, with a side panel that explains in plain words why the
  selected project's orchestrator is allowed or not, and offers the profile change and fallbacks.
- **C, Plain-language guide:** "How demanding is this project?" (Small / Normal / Hard = Solo / Standard /
  Full), then a recommended profile with a checklist; other profiles folded away.

Scenarios (`?state=`): normal, failing, waiver, mismatch, first-run; `?mode=edit` opens the waiver dialog
when a profile below the floor is chosen. Variant D added later (commit `e418136`): A's profile cards + C's "how demanding?" question, built with
[cult-ui](https://github.com/nolly-studio/cult-ui) (MIT, shadcn registry, Tailwind v4 + Motion).

## Resolution (2026-12-18)

Operator: **Variant D wins; use cult-ui cards.** The settings page is two animated tabs:
- **Projects:** one row per project with a "How demanding?" selector (Small / Normal / Hard = Solo /
  Standard / Full), its orchestrator profile, a score bar against that level's floor, a plain-language
  verdict, and a glowing "Use <profile>" button for the recommended profile.
- **Profiles:** cult-ui **texture cards**, one per profile, with the score counting up (rolling number),
  model + effort, tool, trial, verdict, fallbacks, and which projects use it.
Alerts on top (blocked, waiver, runtime mismatch, first-run) and the waiver dialog carry over.
Stack: tauri-ui (Vite + React + shadcn/ui) plus cult-ui components (`texture-card`, `rolling-number`,
`direction-aware-tabs`, `border-beam-button`, `gradient-heading`), shadcn variables mapped onto
`tokens.css`. Lessons: cult-ui colours text via Tailwind `dark:` variants, so the page must force the
dark theme; the prototype code is throwaway and is rewritten for production.

### Follow-up (operator, 2026-12-18): intuitive motion, respect theming — prototype commit `3c7acdc`

Rules for the production page:
- **Theming:** every colour comes from `tokens.css`; the page follows the app theme (`html[data-theme]`,
  light and dark) and the OS setting by default. cult-ui components are copied code, so their hard-coded
  neutral/stone colours are replaced with token variables; Tailwind's `dark:` variant is bridged to
  `[data-theme="dark"]`; the border-beam button gets the current theme.
- **Motion explains a change, nothing moves for decoration:** a level change slides the floor marker to the
  new floor and the bar takes the verdict colour; a verdict change swaps the status and flashes the row border
  once in the new colour; a profile change slides the old model out and the new one in; the glowing button
  appears only when the project needs action (blocked, unknown, mismatch), otherwise a plain button; projects
  move between profile cards as chips; tabs slide in the direction you move.
- **Timing from tokens** (`--dur-base` 200 ms, `--dur-slow` 320 ms, `--ease-out`), and
  `prefers-reduced-motion` turns movement off (Motion `reducedMotion="user"`).
