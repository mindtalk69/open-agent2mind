# oa2m-arch-s5-review — independent review of the Architecture motion and fx slices

Lane: review. Read-only review: do NOT edit any source file. Timeout: 15m.
Range: `git diff 598e9c4..e44c17d` (base = main after S4a; head = S4b-2 merge).

Files: reports/oa2m-arch-s5-review.md

## What was built (and how it was accepted)

| Slice | Merge | How it was accepted |
|---|---|---|
| S3b packets on routes | `bc181b9` | Orchestrator finished it under a recorded exception after 3 failed delegations |
| S4b-1 rings, ripples, value flashes | `edba218` | opencode wrote it; its run timed out before committing; orchestrator verified and committed |
| S4b-2 particle field, links, scan band, two-ring ripples | `e44c17d` | aider; Jev gate escalated on tests (0.68, 0.64); operator chose to merge with the escalation recorded |

None of these has had an independent review. You are it.

## Reference (the behaviour being ported)

agent2mind web dashboard: `/home/orca/projects/agent2mind/public/arch-motion.js`,
`/home/orca/projects/agent2mind/public/arch-fx.js` (`draw()` lines 304-375), and the live-store
`effectsFor`. The Rust ports of the pure models are `app/src/arch_motion.rs` and
`app/src/arch_fx.rs`; the view is `app/src/views/architecture.rs`; tests are
`app/tests/architecture_view.rs` and `app/tests/arch_motion.rs`.

## Check, in this order

1. **Correctness vs the JS:** packet send rules (assign → `dispatch:<agent>`, return →
   `result:<agent>`, nothing on first look or project switch), fx commit (shift ring + ripple on
   state change, flash on task/model text change), field energy (`energy_for(working, connection)`
   with `working` = Running cards and `fx_connection` mapping), frozen field, scan band, ripple rings.
2. **Frame loop:** frames are requested only while something animates, and never under reduced
   motion or a frozen field. Any path that requests frames forever or never stops?
3. **Performance:** the field repaints every frame while Live. Links are O(n²) over up to 72
   particles. Flag anything that allocates or does heavy work per frame beyond that.
4. **Tests:** which behaviours in item 1 have no test? Jev flagged: field energy while Live is
   untested (the test `AppState` cannot be set Live). Propose the smallest test seam.
5. **Project rules:** theme tokens only, no `px()` in views (`app/tests/design.rs`), gpui-kit
   =0.12.0 only, domain logic GPUI-free in `arch_*.rs`, stable `ElementId`s.

## Deliverable

Write `reports/oa2m-arch-s5-review.md` with:
- **Verdict:** accept / accept with follow-ups / reject.
- **Blocking findings:** each with `file:line`, what is wrong, the concrete failure scenario, fix.
- **Non-blocking findings:** same format, shorter.
- **Checks performed** and **unverified areas** (anything visual you could not see).

Run the verify command once and quote its summary line in the report.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
test -s reports/oa2m-arch-s5-review.md
```
