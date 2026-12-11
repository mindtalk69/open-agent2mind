# Architecture graph plan (Phase 1b, PRD R23) — DRAFT for operator decision

State (2026-12-11): **verifying.** S0–S5 merged on main, review findings resolved
(`reports/oa2m-arch-s5-review.md`); `accepted` after the operator's Windows visual check.
The old `app/src/architecture.rs` graph is already removed.

Status: **revision 2 (2026-12-10), authorized by the operator: port the agent2mind web Architecture to Rust, slices S0–S5 (section 9).** Revision 1, authorized for A1+A2 (operator, 2026-12-10): one project selector, providers row included.** Plan id `oa2m-arch`. T2 (AppState selector) dropped: the view calls `build_graph` with existing selectors. Interface: `app/src/architecture.rs`. Written by the orchestrator on 2026-12-10.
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


## 9. Revision 2 — port the web Architecture (operator decision 2026-12-10)

The operator wants the native Architecture to match the web version's look and motion. Decision: **port** agent2mind
`public/arch-model.js`, `arch-motion.js` and `arch-fx.js` to Rust on the existing gpui-kit stack. Rejected: BUI/`blenderui`
(separate C toolkit, GPL-3.0, no node graph), embedding the web page in a WebView (a browser inside the native client), and
gpui-shell (QuickJS without a DOM, so GSAP/anime.js cannot run). The web code uses GSAP for one timeline and anime.js for one
stagger; everything else is our own pure logic and constants, which port verbatim. gpui 0.12 provides the drawing pieces
(`linear_gradient`, `BoxShadow`, `PathBuilder::cubic_bezier_to`, the animation element; gpui-base motion for springs,
keyframes, stagger and reduced motion).

### Inputs (all already held by the client, no new routes)
| Web input | Native source |
|---|---|
| `S.scan`, `S.strategy`, `S.health`, `S.summary`, `S.gate`, `S.assignments`, `S.capabilities` | raw `/api/state` document (`AppState` documents) |
| `LIVE.coordinationFor(store, project)` | live snapshot `coordination` (server-derived hermes/jev/plan/handoffs) |
| `LIVE.orchestratorSummary` scope/fleet counts, freshness | live task list (`AppState::runs`) + `ConnectionStatus` |
| `planState` (browser-local generate/apply/deploy) | **always absent**: the native client is read-only |
| `ARCH_UI.activity` (project activity) | not fetched; `latest` falls back to health history |

### Slices
| Slice | Ports | Files | Lane | Depends |
|---|---|---|---|---|
| S0 | interfaces + this revision | `app/src/arch_model.rs` (signatures, `todo!()` bodies) | orchestrator | — |
| S1 | `arch-model.js` derivations, `routePath`, map constants; live-store `countsFor`/`bucket`/`coordinationFor`; app.js `archCards`/`providerOf` | `app/src/arch_model.rs`, `app/tests/arch_model.rs` | core | S0 |
| S2a | map geometry: shell/panels/cards/gate world layout, `drawArchEdges` routes, label anchors, hit testing | `app/src/arch_layout.rs`, `app/tests/arch_layout.rs` | core | S1 |
| S2b | map look on `arch_model::derive` + `arch_layout`: command panels, agent cards, rounded routes, pipeline strip, conditions, gate, inspector, tone→theme map (Cyan→cyan, Violet→magenta, Mint→success, Amber→warning, Coral→danger, Idle→muted_foreground) | `app/src/views/architecture.rs` (+ submodules), view tests | ui (muse / agy) | S2a |
| S3a | `arch-motion.js` pure model: timing, activity/labels/burst keys, DOM-free packet controller (budgets ≤12 total, ≤2 per edge, 5 ghosts), route geometry | `app/src/arch_motion.rs`, `app/tests/arch_motion.rs` | core (operator: omp) | S0 |
| S3b | `effects_for` (live-store `effectsFor`) + packet paint layer driven by `MotionController::frame`, frame loop via `request_animation_frame` | `app/src/arch_motion.rs`, `app/src/views/architecture.rs`, their tests | ui (agy) | S2b, S3a |
| S4a | `arch-fx.js` pure model: state shifts, throttled flashes, ripples, ambient field, frame description | `app/src/arch_fx.rs`, `app/tests/arch_fx.rs` | ui (agy) | S0 |
| S4b-1 | fx rings, ripples, value flashes from `FxController` | `app/src/views/architecture.rs` + view tests | ui | S3b, S4a |
| S4b-2 | fx particles + links, energy from working count and freshness | `app/src/views/architecture.rs` + view tests | ui | S4b-1 |
| S5 | independent review of S1–S4 + operator Windows check | `tasks/reviews/` | review | S3b, S4 |

S3 is split (2026-12-10): S3a is GPUI-free and needs only S0's `RouteSeg`, so it runs now in parallel with S1; S3b paints it after S2.
S3b and S4 run in parallel: separate modules and separate paint layers, interfaces fixed by the orchestrator before dispatch.
The existing `app/src/architecture.rs` graph (A1/A1.1) stays until S2 replaces its use in the view; S2 removes it if unused.
Acceptance for every slice: the ported JS tests (agent2mind `test/*arch*`) pass as Rust tests with the same expectations.
