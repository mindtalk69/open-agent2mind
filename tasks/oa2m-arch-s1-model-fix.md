# Task: oa2m-arch S1 fix — finish the arch_model port (clippy, fmt, reviewer test, skipped list)

## Goal
Your S1 run (branch `agent/opencode/oa2m-arch-s1-model-run-2`, commit 420ca779670e9aafc3a80d16a787020ed501defb) timed out after committing a complete port: 378 tests
pass. Finish it so the quality gate passes. Do not rewrite working code.

## Context
- Original brief: `tasks/oa2m-arch-s1-model.md` (rules and acceptance still apply). Base for this fix is your own commit.
- `cargo clippy --workspace --all-targets -- -D warnings` currently fails with exactly these:
  1. `app/src/arch_model.rs`: 2× "called `expect` on `record` after checking its variant with `is_some`" → use `if let Some(..)`.
  2. `app/tests/arch_model.rs`: unused import `derive_reviewer`; `assert_eq!` with a literal bool (line ~552) → `assert!`;
     2× "useless use of `vec!`" → arrays/slices.
- `cargo fmt --check` reports 34 diffs → run `cargo fmt`.
- `derive_reviewer` has no test. Port its behaviour from `/home/orca/projects/agent2mind/public/arch-model.js` `deriveReviewer` (L645-690):
  results awaiting review → reviewer has work/active; otherwise idle. Use it (this also fixes the unused import).

## Scope
- In scope: `app/src/arch_model.rs` (only the 2 lint sites + fmt), `app/tests/arch_model.rs`.
- Out of scope — do NOT touch any other file. Do not change any pub signature.

## Acceptance criteria
- [ ] Clippy (-D warnings) and fmt --check pass; all workspace tests pass (≥ 378 + new reviewer tests).
- [ ] At least 2 reviewer tests: awaiting-review results make the reviewer active with the JS label/detail; none → idle.
- [ ] End your output with the list of `architecture-model.test.mjs` cases you skipped and why.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/arch_model.rs, app/tests/arch_model.rs
- No new dependencies. Small, mechanical changes; no refactors.
