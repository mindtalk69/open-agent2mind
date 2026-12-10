# Task: oa2m-arch S2a — pure map layout and edge routes (GPUI-free)

## Goal
Implement every `todo!()` body in `app/src/arch_layout.rs`: column fitting, world layout of the command shell / four command
panels / agent cards / review gate, the two routed edges per card (a port of agent2mind `drawArchEdges`), label anchors and hit
testing. Plan: `docs/spec/architecture-graph-plan.md` section 9 (revision 2; S2 split into S2a geometry = this task and S2b view).
No UI work.

## Context
- Interface: `app/src/arch_layout.rs`. Every pub type, field, fn signature and const is fixed: do NOT change them. The doc comment on
  `layout_map` gives every formula; follow it exactly. Add private helpers freely. Remove `unused_variables` and `unused_imports`
  from the `#![allow(...)]` line once all bodies exist (keep `dead_code`).
- Source of truth for the edge points (read-only): `/home/orca/projects/agent2mind/public/app.js` `drawArchEdges` L8576-8640.
- Uses `crate::arch_model::{MAP_CARD, MAP_GAP, MAP_PAD, map_world_width}` (already implemented). `arch_model::route_path` exists if
  a test wants to check that routes round cleanly, but the layout itself returns raw polyline points.
- Test pattern for including app modules by path: top of `app/tests/arch_motion.rs`
  (`#[path = "../src/arch_model.rs"] mod arch_model;` then `#[path = "../src/arch_layout.rs"] mod arch_layout;`).
- Skills: none required (pure Rust); report any you use.

## Scope
- In scope: `app/src/arch_layout.rs` bodies and private helpers; new `app/tests/arch_layout.rs`.
- Out of scope — do NOT touch any other file.

## Acceptance criteria
- [ ] No `todo!()` left; `git diff` on `arch_layout.rs` shows only bodies, private helpers and the allow line.
- [ ] `app/tests/arch_layout.rs` covers: `fit_cols` (widths just below/at/above each threshold, cap at card count, 0 cards → 1,
      NaN → 1); `layout_map` for 0, 1, 3 and 7 agents at 1, 2 and 3 columns (world width/height, shell, four panel rects evenly
      split with `MAP_GAP`, card positions by row/column, gate centred below the last row or below the shell with no cards);
      every edge point of one dispatch and one result route checked against the JS formulas by hand-computed numbers, the
      `channel ≥ 13` and `rc ≤ width − 13` clamps, the per-column `×2` offset, edge order and keys (`dispatch:<id>`, `result:<id>`),
      no edges and `labels: None` with 0 agents; `hit_test` on each panel, a card, the gate, a gap and outside the world;
      `Rect::{center_x, bottom, right}`.
- [ ] Workspace tests, clippy and fmt pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/arch_layout.rs, app/tests/arch_layout.rs
- No new dependencies. Match existing style; no unrelated refactors.
- Ambiguity: choose the simplest option faithful to the doc comments and the JS, and note it at the end of your output.
