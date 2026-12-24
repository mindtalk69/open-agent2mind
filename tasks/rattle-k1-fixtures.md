# Task: K1 fixture corpus and A2MK1 encoder for the Rattle gate kernel

Files: tools/kernel-fixtures/encode.mjs, tools/kernel-fixtures/gen-scope.mjs, tools/kernel-fixtures/gen-dispatch.mjs, tools/kernel-fixtures/encode.test.mjs, tools/kernel-fixtures/corpus.test.mjs, kernel/fixtures/scope/*.facts, kernel/fixtures/scope/*.verdict, kernel/fixtures/dispatch/*.facts, kernel/fixtures/dispatch/*.verdict, kernel/fixtures/README.md, crates/a2m-dispatch/src/kernel_proto.rs, crates/a2m-dispatch/src/lib.rs, crates/a2m-dispatch/tests/kernel_fixtures.rs

## Goal
One corpus of `{facts, verdict}` pairs that the Rattle kernel (K2/K3), the Rust host (K4) and the Node host (K5)
all run, generated from today's two implementations, plus an `A2MK1` encoder in Node and in Rust. Without it no
later task can show it agrees with the current gates.

## Context
- Spec (binding): `docs/superpowers/specs/2026-12-24-rattle-gate-kernel-design.md`, sections "Wire protocol",
  "Verdict" and "Differential testing".
- Scope reference: `crates/a2m-dispatch/src/gate/scope.rs` (`offline_failures`), `src/gate/mod.rs` lines ~316-341
  (`no_files_list` before `offline_failures`), cases in `crates/a2m-dispatch/tests/gate.rs`.
- Dispatch reference: agent2mind `src/plan.mjs` `dispatchGate`, `fileOverlap`, `dependsTransitively`. Clone
  `https://github.com/mindtalk69/agent2mind` read-only next to this repo and import it from
  `$AGENT2MIND_DIR` (default `../agent2mind`); never copy plan.mjs into this repo.
- Skills to load: none.

## Scope
- In scope:
  - `encode.mjs`: `encodeScope({claimed, changed, deleted, skip})` and `encodeDispatch(plan, opts)` that turns a
    plan plus `dispatchGate` options into `A2MK1 dispatch` facts, computing host-only fields (assessment, assignment,
    coordinators) the same way `dispatchGate` does.
  - `kernel_proto.rs`: `encode_scope(...) -> Vec<u8>` and `parse_verdict(&[u8]) -> Result<Verdict, ProtoError>`.
    Encoder byte-identical to `encode.mjs` on the corpus.
  - Generators: scope from the gate.rs cases plus edge cases (empty claimed, duplicates in changed, paths with
    `\n`, `,`, `:` and non-UTF-8 bytes, 100 000 changed files); dispatch by enumerating all 13 plan states × 11
    task states × each boolean flag, plus 500 seeded random plans (≤ 8 tasks, cyclic `dependsOn` allowed, wildcard
    and directory file entries). Expected verdict = what the current implementation returns.
  - A dispatch case `plan-missing` is excluded (host-only), and the README says so.
- Out of scope — do NOT touch: `src/gate/scope.rs`, `src/gate/mod.rs` behaviour, anything in agent2mind, any
  Rattle code.

## Acceptance criteria
- [ ] Corpus is deterministic: running both generators twice gives identical files (fixed seed).
- [ ] Every one of the 24 dispatch block codes in the spec and `dispatch` appear at least once; every scope
      criteria combination (8) and `error no_files_list` appear at least once.
- [ ] `encode.test.mjs` round-trips netstrings with arbitrary bytes; `kernel_fixtures.rs` checks the Rust encoder
      produces the same bytes as each `scope/*.facts`, and that `parse_verdict` parses every `*.verdict`.
- [ ] A malformed verdict (missing field, wrong count, trailing bytes) is a `ProtoError`, never a verdict.
- [ ] Existing tests and lint still pass.

## How to verify
```bash
node --test tools/kernel-fixtures/*.test.mjs
cargo test -p a2m-dispatch --test kernel_fixtures
cargo clippy -p a2m-dispatch --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies (Node built-ins only; Rust: none beyond the crate's current ones).
- Corpus size under 20 MiB total; the 100 000-file case may be generated at test time instead of stored.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.

<!-- Orchestrator only: plan=rattle-gate-kernel rev=2 (draft) agent=pi branch=agent/pi/rattle-k1-fixtures base=main -->
