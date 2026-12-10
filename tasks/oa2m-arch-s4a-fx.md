# Task: oa2m-arch S4a — effects model (GPUI-free)

## Goal
Implement every `todo!()` in `app/src/arch_fx.rs`: the pure helpers and `FxController` (snapshot comparison → flashes, shift
rings and ripples; ambient particle field; frame description). Port of agent2mind `public/arch-fx.js` (read-only source of truth,
`/home/orca/projects/agent2mind/public/arch-fx.js`, and its tests `/home/orca/projects/agent2mind/test/arch-fx.test.mjs`).
No UI work: the S4b paint layer comes later.

## Context
- Interface: `app/src/arch_fx.rs`. Every pub item, field and signature is fixed; doc comments give each formula. You MAY add
  private fields to `FxController` (it only holds `seed` today) and private helpers. Remove `unused_variables` from the
  `#![allow(...)]` line once all bodies exist (keep `dead_code`).
- RNG: implement a small private xorshift64* seeded from `seed` (0 → use a fixed non-zero constant). No new dependencies.
  Particle init as in `seed()` in the JS: x∈[0,w), y∈[0,h), vx,vy∈[−0.3,0.3), r∈[0.6,1.7), primary with probability 0.7.
- Pattern for a pure module + its test file: `app/src/arch_motion.rs` and `app/tests/arch_motion.rs`
  (`#[path = "../src/arch_fx.rs"] mod arch_fx;`).

## Acceptance criteria
- [ ] No `todo!()` left; no pub signature changed.
- [ ] `app/tests/arch_fx.rs` ports every case of `arch-fx.test.mjs` that concerns these helpers, plus: `commit` same scope with a
      state shift (ring + ripple, big for completed/failed, none for an unknown state), value change flashes once then is
      throttled within `FLASH_GAP_MS`, shared-count change skips `shared|*`, scope change produces no effects, `MAX_RIPPLES`
      drops the oldest; `frame` expires flashes/shifts/ripples at their lifetimes, ripple `k`/`eased`, `energy`/`frozen`/`scan_y`
      per connection, particle wrap, `links` alpha; `resize` count clamps; same seed → identical frames.
- [ ] Workspace tests, clippy `-D warnings` and fmt pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/arch_fx.rs, app/tests/arch_fx.rs
- Do not touch any other file (another worker is editing the Architecture view in parallel).
- Ambiguity: choose the simplest option faithful to the doc comments and the JS, and list it at the end of your output.
