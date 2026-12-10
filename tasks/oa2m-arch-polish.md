# Task: oa2m-arch A1.1 — Architecture graph readability polish

## Goal
The merged Architecture view works against the live server (operator screenshot, 18 agents, 12 providers) but is hard to read: edges are
faint diagonal lines from node centre to node centre that cross over nodes, agents are ordered without regard to their lane so lines cross heavily,
an empty-provider agent produces a blank "—" provider node, and lane boxes show only "—". Fix these five things, nothing else.
Plan: `docs/spec/architecture-graph-plan.md`. Logos/icons per agent are explicitly out of scope.

## Context
- Files: `app/src/architecture.rs` (model; you MAY change bodies and doc comments but NOT any signature, type or constant), `app/tests/architecture.rs`,
  `app/src/views/architecture.rs` (edge painting at `render`, ~L269-330), `app/tests/architecture_view.rs`.
- Skills to load: `gpui-kit`, `gpui-kit-design-guides` (read both SKILL.md first; list them in your report).
- Facts:
  - Model changes (build_graph):
    1. Agent nodes ordered by lane name ascending (lane of the agent's fleet row; agents missing from fleet last), then by `project.workers` order within a lane.
    2. Provider nodes ordered by the first agent (in the new agent order) that uses them, not by name.
    3. A provider id that is empty or whitespace creates no provider node and no edge; the agent's detail row `Provider` is `None`.
    4. Lane node `sub` = `Some("1 agent")` or `Some("N agents")`.
    5. Update the build_graph doc comment to match; keep determinism.
  - View changes (edges), colours only from `cx.theme()` tokens, no raw hex:
    1. Edge endpoints: from the bottom-centre of the upper node to the top-centre of the lower node (compare `y`), never node centre to centre. Put this in a pure
       function `edge_points(from: &Placed, to: &Placed) -> ((f32, f32), (f32, f32))` in `views/architecture.rs`.
    2. Emphasis: with no selection every edge uses a muted border token at readable but quiet strength; with a selected node, edges touching it use the
       accent/primary token and a slightly thicker stroke, all other edges are dimmed further (lower alpha). Pure function
       `edge_emphasis(edge: &ArchEdge, selected: Option<&str>) -> EdgeEmphasis { Normal, Highlighted, Dimmed }`.
    3. Nothing else in the view changes (selector, detail panel, wrapping, ids stay).

## Scope
- In scope: the four files listed above only.
- Out of scope — do NOT touch: signatures/types/constants in `app/src/architecture.rs`, `state.rs`, `model.rs`, samples, `views/mod.rs`, other views and tests.

## Acceptance criteria
- [ ] Model tests: agents ordered by lane then workers order; providers ordered by first user; empty/whitespace provider yields no node/edge and `None` detail; lane sub text singular/plural; determinism.
- [ ] View unit tests for `edge_points` (downward, upward and same-row cases) and `edge_emphasis` (no selection, touching, not touching).
- [ ] Existing tests updated only where they assert the old ordering; clippy and fmt pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/architecture.rs, app/tests/architecture.rs, app/src/views/architecture.rs, app/tests/architecture_view.rs
- No new dependencies. Match existing style; no unrelated refactors.
- Ambiguity: choose the simplest option and note it at the end of your output.
