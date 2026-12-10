# Architecture graph plan (Phase 1b, PRD R23) — DRAFT for operator decision

Status: **revision 1, authorized for A1+A2 (operator, 2026-12-10): one project selector, providers row included.** Plan id `oa2m-arch`. T2 (AppState selector) dropped: the view calls `build_graph` with existing selectors. Interface: `app/src/architecture.rs`. Written by the orchestrator on 2026-12-10.
The `Architecture` destination is a placeholder today (`app/src/views/mod.rs:360`, `placeholder::Placeholder`).

## 1. What the agent2mind web version does (reference: `agent2mind/public/arch-model.js`, `arch-fx.js`, `arch-motion.js`, `app.js` ~L2340+)

| Part | Web behaviour |
|---|---|
| Scope | One **project** at a time (`ARCH_PROJECT`); a no-project view lists every scanned agent |
| Nodes | Orchestrator, Hermes, JEV (coordinators with derived state), plus one **card per agent/lane** with model, provider, lane, health, capability, activity |
| Pipeline strip | Four stages: Observe → Orchestrate → Execute → Gate, with the active step derived from the recorded plan state (`deriveStage`) |
| State vocabulary | idle / queued / running / waiting / completed / failed, each with a tone (`STATE_TONES`) |
| Edges | Handoffs between coordinators and workers (`deriveHandoffs`), rounded orthogonal paths (`routePath`), width by activity (`edgeScale`) |
| Blockers | `deriveBlockers`: unread notices become a red ring on the node |
| Layout | Card grid; `layoutCandidates` tries 2–6 columns and `chooseLayout` picks the best fit (never zooms past 100 %); arrangements auto / grid / wide / column |
| Responsive | Wide landscape canvas vs stacked portrait canvas |
| Interaction | Select a node, inspector panel, pan/zoom map controls, activity animation (`arch-fx`, `arch-motion`) |
| Extra | Simulator mode (`#architecture/simulator`), Projects → map modal |

Data it consumes (all server-side): scan (projects, agents), health, strategy, capabilities, project activity, recorded plan, notices, routing-log rows.

## 2. What the native client already has

From `AppState` (live, 15 s feeds): runs, fleet rows (agent, model, lane, ready, busy, provider), plans, assessments, coordination entries, providers (key state, bound agents), projects (orchestrator, workers, stale lanes), notices. Not sent by the server: Hermes/JEV runtime state, per-agent activity, health detail, capability matrix per agent. Those show "—" under the project rule (never invent).

## 3. Proposed native design

Drawn on a GPUI `canvas`, hand-laid, no graph library (`docs/research/gpui-kit-fit.md`: Architecture graph is custom `canvas`).

```
Coordinators    Claude ── Hermes ── JEV            (row 1, fixed)
                    │        │        │
Lanes           core · ui · api · tests · review ...   (row 2, one box per lane in fleet.json)
                    │
Agents          codex  agy  opencode  pi  codebuddy    (row 3, card: model, ready/busy)
                    │
Providers       openai  google  zhipu  ...             (row 4, key state colour)
```

- **Layout:** deterministic layered layout (4 rows), columns spaced by count, wrap into a second band when a row exceeds the viewport width. Pure function `layout(nodes, viewport) -> Positions` in `a2m-model` (testable without GPUI). Simpler than the web's grid-fit; revisit only if node counts grow.
- **Node state colour:** from data we have: agent busy (running), ready idle, not ready (failed/offline), provider key rejected (red). Same tone vocabulary as the web.
- **Edges:** coordinator → lane (config), lane → agent (fleet.json), agent → provider (provider binding). A run in the live feed highlights the edge of its agent (inferred from `task.agent`, no server field).
- **Interaction:** click selects a node (domain id, never an index), detail panel on the right using `DescriptionList`; Escape clears. Keyboard: arrow keys move selection between nodes.
- **Project scope:** reuse the destination's project selector if Projects view exposes one, else all projects merged.
- **Read-only:** no apply/deploy buttons (PRD R8).

## 4. Phasing (each slice shippable)

| Slice | Content | Needs |
|---|---|---|
| A1 | Static topology: nodes, edges, layout, selection, detail panel, sample data | existing state only |
| A2 | State colours from `ready`/`busy`/key state, red ring for notices | existing state |
| A3 | Live highlight of edges for running runs; subtle pulse (GPUI animation) | runs feed |
| A4 | Pipeline strip (Observe/Orchestrate/Execute/Gate) from plan state | plans feed |
| Later | Hermes/JEV runtime state, health, capabilities, simulator, map modal | server fields (not sent today) |

Recommended first dispatch: **A1 + A2**. A3 and A4 are separable follow-ups.

## 5. Task breakdown for A1+A2 (draft, not authorized)

| Task | Files | Lane (per `fleet.json`, Hermes decides) | Verify |
|---|---|---|---|
| T1 model: `ArchNode`, `ArchEdge`, `build_graph(state data)`, `layout()` | `crates/a2m-model/src/architecture.rs`, `lib.rs` export, tests | core (codex) | unit tests: node/edge counts from fixtures, layout no overlap, deterministic |
| T2 `AppState::architecture()` selector + sample fixture | `app/src/state.rs`, `app/samples/` | core (codex), after T1 | state tests |
| T3 view: canvas drawing, hit testing, selection, detail panel, narrow mode | `app/src/views/architecture.rs`, `views/mod.rs` hook | UI (agy) | UI integration tests (`gpui_kit::test`) |
| T4 independent review of T1–T3 | none | review lane other than the implementer | report |

Interfaces (T1 signatures) are mine to write first; workers must not change them.

## 6. Decisions needed from the operator (OPEN)

1. **Scope:** A1+A2 first (recommended), or include A3/A4 now?
2. **Project scope:** one project at a time with a selector (as web), or one global graph?
3. **Providers row:** show it (matches PRD R23 "providers"), or leave it to the Providers view?
4. **Simulator and map modal:** confirm out of scope for this phase.
5. **Missing server fields (Hermes/JEV state, health, per-agent activity):** accept "—" for now, or ask agent2mind owner to expose them (not authorized today).

## 7. Risks

- GPUI `canvas` has no built-in hit testing or text layout helpers for arbitrary shapes: T3 does its own hit regions; keep nodes as simple rounded rectangles.
- No headless renderer on Windows: UI integration tests run on Linux (lavapipe in CI), Windows covered by the operator smoke test.
- Node count growth: layered layout wraps rows; no zoom/pan in A1 (scroll only).
