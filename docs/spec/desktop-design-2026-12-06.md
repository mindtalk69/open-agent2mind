# agent2mind desktop client — design spec

Dec 6, 2026 · @Malky

## Overview

The open-agent2mind desktop client gets seven screens and one Apply sheet, built with GPUI Kit components and drawn in one dark, quiet theme where only live work glows. The design canvas [agent2mind desktop redesign](https://claude.ai/artifact/9XsbtWJqzv4mrDA9sctPR9) holds every screen as a clickable artboard; this doc records what each one shows and why.

- **Target:** a native Windows app on gpui-kit (Phase 1), following the GPUI Kit Design Guides: native, restrained, keyboard-first, tokens instead of raw colours.
- **Direction:** a dark blue-graphite base, one blue-violet accent for selection and the default button, and a teal glow reserved for work that is running right now.
- **Type:** Segoe UI Variable for the interface; a monospace face only for agent ids, models, paths, numbers and shortcuts.
- **Content:** built from real agent2mind data on 2026-12-06 (17 agents, 11 providers, 17 projects, roles.json and the routing log). Live counts such as running tasks and token totals are sample values.

## Window shell

Every screen sits in the same frame: a title bar on top, the sidebar on the left, a status bar at the foot, and the screen's content in between.

| Part | What it holds |
| --- | --- |
| Title bar (40 px) | App mark and name, server picker (mlk-server), search for agents, projects and commands (Ctrl K), a drift warning that opens the Apply sheet, Windows window controls |
| Sidebar (232 px) | Dashboard, Fleet (17), Providers (11), Projects (17), Tooling, Architecture; the coordinators Claude, Hermes and JEV with their state; Settings (Ctrl ,); a connection card showing mlk-server, its address and stream latency |
| Status bar (26 px) | Live indicator, time of the last event, when strategy.json was last saved, app version |

The sidebar is one shared component; the selected item gets a filled background and bold label, with no coloured edge bar.

## Dashboard

The Dashboard answers "what is the fleet doing and what needs me" in one screen, top to bottom.

1. **Summary strip:** five figures in one bar: Running, Queued, Merged today, Held at gate, Reassigned, each with a one-line note (for example "pi reviews → codebuddy").
2. **Fleet pulse panel:** the main panel, with a Timeline | Map switch in its header. It opens on Map.
3. **Needs attention:** a column of cards, each with a cause and one action: drift on qwen and omp (Preview plan…), the rejected OpenAI key (Open provider), pi reviews returning no verdict (Open pi), kilocode with no lane (Assign lane…).
4. **Recent dispatches:** the last five rows from tasks/ROUTING-LOG.md: time, agent, lane, work, result.

### Timeline view

One row per agent across the last hour, with a bar for each dispatch coloured by result: running (teal glow), merged, review, held, failed, queued (dashed). A teal line marks now. Hovering a bar shows its task.

### Map view

The map shows where each lane's model runs, using the location evidence from fleet-geo-mcp's `fleet_map` tool, and never draws more certainty than the evidence has.

- **Controls:** project picker, Globe | Flat, a Day and night switch (night drawn from the real sun position), lane chips, a ⋯ menu for background, replay and speed. Reduced motion follows the Windows setting.
- **One lane at a time:** the host (mlk-server, Jakarta) → the **edge** (where the encrypted connection ends, a diamond with how it was measured) → the **origin** (where the model runs).
- **Confidence:** Anchored = solid green, Corroborated = solid violet, Indicated = dashed amber, Open = no origin pin.
- **Precision:** a region origin is a small circle; a country origin is a wide soft area, never a pin.
- **Under the map:** four boxes (Control, Edge, Origin, Legal), the confidence with its reason, a next step (Record a fact…, Run observe…), and a line naming every lane with no origin yet (opencode, pi, muse, hermes, jev).

The map values in the design are sample data shaped like `fleet_map` output, not a real run.

## Fleet, Providers and Projects

All three use a list with a detail beside it, so the operator never leaves the screen to inspect or change one item.

| Screen | List | Detail and actions |
| --- | --- | --- |
| Fleet | 17 agents: status, lane, model, provider, merged in 7 days; filters All 17 / Ready 13 / Drift 2 / Needs setup 2; filter box | Model, extra flags, provider order (default then fallbacks), the exact command Hermes will run, last dispatches; Verify and Save. Header: Scan & register…, Add agent… |
| Providers | 11 providers with state (key accepted or rejected) and model count; Providers / Routing matrix tabs | Endpoint, masked key and source variable, fingerprint, last check; models with which agent or role uses each; bound agents; Test connection, Replace key…, Assign to agents…. A rejected key shows a red alert with what to do |
| Projects | 17 projects: orchestrator profile, workers, the four project documents (schema, index, log, glossary) as present or missing, stale lanes, included in Apply | Tick projects to raise an action bar: worker, orchestrator, Check with JEV, Remove worker, Assign worker |

A binding is shown as policy, not as proof that the agent's last run used that provider.

## Tooling and Architecture

**Tooling** shows whether each project and agent has its helper tools installed; a check means the files and servers exist, not that a session used them.

- **Project tools:** a table of 9 projects × RTK.md, Codex hook, exploration policy and jCodeMunch server, each Installed, Missing or Outdated, with Install… on incomplete rows and "Install missing on 6 projects…" in the header.
- **TokenEconomizer by agent:** a grid of all 17 agents, Registered or Not registered, with "Register 4 agents…".

**Architecture** draws how work flows from the lead to a model for one project, as a graph on a GPUI `canvas` (gpui-kit has no graph component). Live dispatches are moving teal lines; clicking a node opens its details on the right (for Hermes: model, fallbacks, running and queued counts). Controls: Live | Replay, zoom, Fit.

&#91;embedded content: Routing graph · coordinators, lanes, agents, providers\]

The highlighted path is the sample state in the design: codex and qwen running in the core lane, muse in docs.

## Settings: orchestrators

Settings lets several orchestrators exist side by side, with one default and ordered rules that pick a lead per project or per task. Its sections are General, Appearance, Orchestrators, Hermes JEV and reviewer, Dispatch policy, Connection and Notifications; the design shows Orchestrators.

### Profiles

| Profile | Runtime | Model | Role check | Projects |
| --- | --- | --- | --- | --- |
| opus-lead (default) | Claude Code | claude-opus-5-5, effort high | Passed | 13 |
| codex-lead | Codex | gpt-6.1-sol, falls back to azure-foundry-1 | Passed | 1 |
| sonnet-quick | Claude Code | claude-sonnet-5-5, effort medium | Below top tier, override recorded | 2 |
| agy-ui | agy | gemini-4-carbon-medium | Passed | 0 |

### Which profile leads

The first matching rule wins; a project rule sits above task rules, and the default catches everything else.

1. Project is sapa-bnn → codex-lead
2. Task type is ui → agy-ui
3. Task type is docs or tests, and difficulty is moderate → sonnet-quick
4. Anything else → opus-lead

A **Try it** box picks a project and a task type and highlights the rule that matches, with the profile that would lead. Changes wait in a save bar (Discard, Save changes).

## Apply sheet

Apply opens as a sheet from the right that shows every line it will change before anything is written, replacing the separate Save, Preview and Apply steps of the web dashboard.

- **Header:** "Apply strategy" and a count of files; each is backed up with mode 600 first.
- **Diffs:** one card per file with added and removed lines; the example changes `env.sh` (QWEN\_FLAGS, OMP\_FLAGS) and two projects' `fleet.json`, where the qwen lane is marked stale until re-verified.
- **Also:** update the lane table in \~/.claude/CLAUDE.md (only the marked block); link missing agent binaries for Orca (safe symlinks, never overwriting).
- **Footer:** the `source` command to run afterwards, Cancel, and "Apply 3 files" as the default button.

It opens from the title bar's drift warning and the Needs attention card; Escape closes it.

## Theme tokens

These values go into the gpui-kit theme once; screens read them from `cx.theme()` by role and never use raw hex.

| Token | Dark value | Used for |
| --- | --- | --- |
| background | #0D1220 | Work area |
| foreground | #E7EAF3 | Body text |
| sidebar | #0A0E19 | Title bar, sidebar, status bar |
| group\_box | #121829 | Panels and table headers |
| popover | #121829 | Menus, sheets, palette |
| muted | #182035 | Chips, quiet fills |
| muted\_foreground | #8F99B0 | Secondary text |
| border | #222B40 | Hairlines |
| input | #2E3954 | Control borders |
| list\_active | #1A2240 | Selected row and nav item |
| primary | #8B9BFF | Default button, focus ring |
| primary\_foreground | #0D1220 | Text on primary |
| success | #4CC38A | Ready, merged, key accepted |
| warning | #E8AA4A | Drift, held, stale |
| danger | #F2706F | Failed, rejected |
| info | #8B9BFF | Review, reassigned |
| app.live | #43D2C6 | Running now; the only glow |

- **Type:** page title 20, section 16, group 14, body 13, muted 12, mono 12.
- **Radius:** sm 5 (chips), md 7 (controls), lg 10 (panels).
- **Density:** tables use small rows of about 32 px; everything else is medium.

## Build notes and open questions

Four parts of the design need work outside the screens before they can ship as drawn.

- **Writes are out of Phase 1.** The Phase-1 client is read-only; Apply, provider keys, Settings saves and project assignment stay in the web dashboard until a scoped token exists. The write buttons are designed for that later phase.
- **Task rules for orchestrators are new.** Today a project names one profile in `fleet.json` `policy.orchestrator`; picking a lead by task type needs backend support.
- **The map is drawn by hand.** gpui-kit has no map component: the flat map is world outlines as paths on a `canvas` with an equirectangular projection; the globe needs an orthographic projection with clipping and comes second. Satellite imagery would need map tiles fetched as images.
- **fleet-geo-mcp gaps.** Its lane list is out of date (W2 and W4 models, six agents missing) and most provider residencies are uncited, so most origins stay Indicated. Briefs exist in fleet-geo-mcp `tasks/` (geo-lanes-from-strategy, geo-cite-residency); the project has no lanes assigned yet, so neither is dispatchable.

Open questions:

- [ ] Which orchestrator profiles and rules should actually exist beyond opus-lead?
- [ ] Should the Dashboard open on Map or Timeline?
- [ ] Which workers take the fleet-geo-mcp briefs?
