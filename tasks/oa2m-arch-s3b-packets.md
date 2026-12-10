# Task: oa2m-arch S3b — packet motion on the Architecture map

## Goal
Make task changes travel along the map routes: implement `arch_motion::effects_for` and drive `MotionController` from the
Architecture view, painting packets on the existing route canvas. Plan: `docs/spec/architecture-graph-plan.md` §9, slice S3b.

## Context (read first)
- Skills: `gpui-kit` Coding Guides + `gpui-kit-design-guides`. Never invent a GPUI API; check `gpui-pre-0.3.15/src/window.rs`
  (`request_animation_frame` L3103, `paint_quad` L5140, `paint_path`) and `path_builder.rs`.
- `app/src/arch_motion.rs` (merged; interface fixed): `effects_for(old: Option<&Task>, next: &Task) -> Vec<Fx>` is the only
  `todo!()` — its doc comment is the spec (port of agent2mind `public/live-store.js` `effectsFor` L314). Also `label_for_fx`,
  `route_length`, `point_at`, `SendRequest`, `SendOutcome`, `PacketFrame {edge_key, phase, label, head, trail, ghosts, opacity}`,
  `MotionController::{send, frame, is_animating, cancel_for, clear}`. When done, remove the whole `#![allow(...)]` line from
  `arch_motion.rs` (clippy must stay clean without it).
- `app/src/views/architecture.rs` (merged S2b): `self.layout.edges` (`MapEdge {kind, agent, key: "dispatch:<id>"|"result:<id>",
  points}`), the route `canvas` in `render`, `rebuild`, `self.project_name`.
- Web reference (read-only): agent2mind `public/app.js` `execAnimate` L7126 and `execPulse` L7230.

## What to build
1. `effects_for` body exactly per its doc comment.
2. In the view: fields `motion: MotionController`, `seen: HashMap<String, Task>` (task id → last task), `seen_scope:
   Option<String>` (project name). In `rebuild`, for every task in `state.runs()` whose `agent` has a card in this map:
   if `seen_scope` differs from the current project, just record tasks (a new scope is not news) and `motion.clear()`;
   otherwise, for each `effects_for(seen.get(id), task)` effect: `assign` → send on edge `dispatch:<agent>`, `return` → send on
   `result:<agent>` (skip when that edge is not in the layout). `SendRequest { edge_key: edge.key, label:
   label_for_fx(Some(&fx)).into(), route_len: route_length(&route_path(&edge.points, ROUTE_RADIUS)), reverse: false,
   motion: true }`, `now_ms` from `SystemTime`. Then store the task in `seen`. Drop `seen` entries for tasks no longer present.
   `SendOutcome::Static { ack_after_ms }` → highlight that edge in `theme.primary` until `now + ack_after_ms` (a small
   `HashMap<String, f64>` of edge key → until).
3. Painting: in the existing route `canvas` closure, after the routes, for each `PacketFrame` from `motion.frame(now)`: route
   = the edge's `route_path`; head point `point_at(route, head)`; draw the trail as a stroke from `point_at(trail)` to the head
   (2 px, edge colour); each ghost as a small filled circle (radius 2.5 → 1 px decreasing, alpha decreasing); the head as a
   filled circle radius 4 in `theme.primary` (dispatch) or `theme.success` (result); everything multiplied by `opacity`. Draw
   the label (`frame.label`) as small text beside the head only in the Travel phase — as an absolutely positioned element,
   not on the canvas. No raw hex/rgb.
4. Frame loop: when `motion.is_animating(now)` after building the frames, call `window.request_animation_frame()` in `render`
   so the view repaints until packets land. Nothing animates when idle.
5. Project switch or view rebuild with a different project: `motion.clear()` (no stray packets).

## Acceptance criteria
- [ ] `app/tests/arch_motion.rs` gains `effects_for` tests: every transition in the doc comment (incl. Dispatching → none,
      session Running→Waiting → return, non-session Running→Waiting → none, same lifecycle with verification change →
      verify, `old = None` → Running gives assign), agent/task_id copied.
- [ ] `app/tests/architecture_view.rs` gains: a task moving Queued→Running for a carded agent makes the view animate
      (a packet frame exists for `dispatch:<agent>` — expose `pub(crate) fn live_packets(&self) -> usize` or similar test hook),
      Running→Completed sends on `result:<agent>`, the first observation after a project switch sends nothing, and an idle
      map requests no animation frames.
- [ ] No `#![allow` line left in `arch_motion.rs`; `cargo test --workspace`, clippy `-D warnings`, `fmt --check` pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/arch_motion.rs, app/tests/arch_motion.rs, app/src/views/architecture.rs, app/tests/architecture_view.rs
- Do not change existing pub signatures in `arch_motion.rs`, `arch_model.rs`, `arch_layout.rs`, `state.rs`, `theme.rs`. Do not
  touch `app/src/arch_fx.rs` / `app/tests/arch_fx.rs` (another worker). gpui-kit =0.12.0 only; no new dependencies.
- Ambiguity: choose the simplest option faithful to this brief and the web view, and list it at the end of your output.
