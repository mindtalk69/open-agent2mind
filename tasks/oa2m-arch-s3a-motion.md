# Task: oa2m-arch S3a — port arch-motion.js packet model to Rust (GPUI-free)

## Goal
Implement every `todo!()` body in `app/src/arch_motion.rs`, a faithful port of agent2mind `public/arch-motion.js`: timing constants,
`packetDuration`, `activityForTask`, `ACTIVITY_LABELS`, `labelForFx`, `coalesceKey`, `packetLabel`, and the packet controller
(`createController`: burst coalescing, per-edge/total budgets, sender → travel → recipient lifecycle, comet trail/ghost positions,
cancel/clear) without a DOM and without a clock. Plan: `docs/spec/architecture-graph-plan.md` section 9 (revision 2, slice S3 split
into S3a pure model = this task, S3b paint layer after S2). No UI work.

## Context
- Source of truth (read-only, do NOT edit): `/home/orca/projects/agent2mind/public/arch-motion.js` (all of it; `travel` L189-311 for
  head/trail/ghost placement and `power1.inOut` easing, `send` L351-405 for budgets/bursts/timing, `cancelFor`/`clear` L422-447),
  JS test `/home/orca/projects/agent2mind/test/arch-motion.test.mjs`.
- Interface: `app/src/arch_motion.rs`. Every pub type, field, fn signature and const is fixed: do NOT change them. Doc comments state
  each rule (including the 200 ms budget release after landing and the 160 ms fade). Add private fields/helpers freely. Remove
  `unused_variables` from the `#![allow(...)]` line once all bodies exist (keep `dead_code`).
- Time is an explicit `now_ms: f64` argument everywhere; never read a clock. Floats: use the given f32/f64 types.
- `RouteSeg` comes from `crate::arch_model` (S0 type; `Move`, `Line`, `Quad(control, end)`). Do NOT call `arch_model::route_path`
  (another worker is implementing it); build `RouteSeg` vectors by hand in tests.
- Test pattern for including app modules by path: top of `app/tests/architecture_view.rs`. Your test needs
  `#[path = "../src/arch_model.rs"] mod arch_model;` and `#[path = "../src/arch_motion.rs"] mod arch_motion;`.
- Skills: none required (pure Rust); report any you use.

## Scope
- In scope: `app/src/arch_motion.rs` bodies, private fields and helpers; new `app/tests/arch_motion.rs`.
- Out of scope — do NOT touch: any other file (no `arch_model.rs`, no views, no `main.rs`, no Cargo.toml), the agent2mind repo.

## Acceptance criteria
- [ ] No `todo!()` left in `app/src/arch_motion.rs`; `git diff` shows only bodies, private fields/helpers and the allow line.
- [ ] `app/tests/arch_motion.rs` ports every reachable case of `arch-motion.test.mjs` with the same expectations: packet duration
      (0, −5, NaN, 80 → 1000; 400 strictly between; 5000 → 1500; monotonic), every activity mapping, disconnected/unavailable →
      Unknown for active states and truthful terminal states, `Unknown.label() == "State unknown"`, every `label_for_fx` case incl.
      `None`, every `coalesce_key` case, the budget constants. Skip the cases that grep `app.js`/`style.css` or test GSAP/DOM
      (list them as skipped).
- [ ] Plus controller tests: burst within 350 ms yields "Label ×2" and a new window resets to 1; the 13th concurrent packet and
      the 3rd on one edge return `SendOutcome::Static { ack_after_ms: 320.0 }`; `motion: false` returns `Static { ack_after_ms: 120.0 }`;
      phases at t = 0, 319, 320, 320 + duration, 320 + duration + 649, and the packet gone after recipient; budget released exactly once
      (a new packet on the edge is accepted 200 ms after landing, not before); `reverse` mirrors head/trail/ghosts; ghosts are
      `GHOSTS` long, behind the head and clamped to [0, 1]; opacity 1 mid-travel and → 0 at landing; `cancel_for` and `clear`
      release budgets and empty `frame`; `is_animating`/`live_count`.
- [ ] Geometry tests: `route_length` of a straight `Move`+`Line` equals its length; a quadratic corner is within 1 % of an
      analytic/high-sample reference; `point_at` at 0, 0.5, 1 and clamped outside [0, 1]; empty route → `None`.
- [ ] `ease_power1_in_out`: 0 → 0, 0.5 → 0.5, 1 → 1, symmetric, clamped.
- [ ] Workspace tests, clippy and fmt pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/arch_motion.rs, app/tests/arch_motion.rs
- No new dependencies. Match existing style; no unrelated refactors.
- Ambiguity: choose the simplest faithful-to-JS option and note it at the end of your output.
