# Task: K4 gate-push calls the Rattle kernel (off / shadow / enforce)

Files: crates/a2m-dispatch/src/gate/mod.rs, crates/a2m-dispatch/src/gate/kernel.rs, crates/a2m-dispatch/src/kernel_proto.rs, crates/a2m-dispatch/tests/gate_kernel.rs, crates/a2m-dispatch/tests/fixtures/fake-kernel, crates/a2m-dispatch/README.md

## Goal
`gate-push` sends its scope facts to `$A2M_KERNEL` when `A2M_KERNEL_MODE` is `shadow` or `enforce`, and combines
the verdicts as the spec says. With the default `off` nothing changes, byte for byte.

## Context
- Spec (binding): design doc, "Modes and combination (host side)" and "Verdict".
- Seam: `src/gate/mod.rs` after `scope::claimed_files` (~line 316) and `scope::offline_failures` (~line 341).
  Use K1's `kernel_proto::encode_scope` and `parse_verdict`.
- Fake kernel: a test script that looks up its stdin's sha256 in `kernel/fixtures/scope/` and prints the
  matching verdict, or a verdict chosen by an env var for disagreement tests. No real Rattle binary is needed.
- Skills to load: none.

## Scope
- In scope: mode parsing; spawning the kernel with stdin/stdout pipes, no inherited env except `PATH`, 2 s
  timeout with kill; combination rule; divergence records and case files (0600) under `<state>/kernel/`;
  refusing `enforce` on non-x86_64-Linux (exit 2 `kernel_unsupported`); README section.
- Out of scope — do NOT touch: `scope.rs` decision logic, `agent-dispatch`, the JEV stage.

## Acceptance criteria
- [ ] `off`: output and exit code identical to before on every existing gate test and the parity harness.
- [ ] Fail-closed matrix, each a test: kernel missing / exits non-zero without a verdict / times out / prints
      garbage → `shadow`: host verdict + one divergence line; `enforce`: exit 2 `kernel_unavailable`.
- [ ] Disagreement tests: host accept + kernel escalate → `enforce` escalates with the kernel's criteria;
      host escalate + kernel accept → `enforce` escalates with the host's line; both logged in `shadow`.
- [ ] Divergence line has timestamp, subcommand, kernel version (from `a2m-kernel --version` if present, else
      `unknown`), sha256 of facts, both verdicts; it never contains a path or brief text.
- [ ] Unknown `A2M_KERNEL_MODE` value → exit 2 `bad_kernel_mode` (fail closed, not silently `off`).

## How to verify
```bash
cargo test -p a2m-dispatch
cargo clippy -p a2m-dispatch --all-targets -- -D warnings
cargo fmt --check
bash crates/a2m-dispatch/tests/parity.sh
```

## Constraints
- No new dependencies (`sha2` only if the crate cannot hash otherwise; ask first).
- The kernel never sees secrets: do not pass the environment through.

<!-- Orchestrator only: plan=rattle-gate-kernel rev=2 (draft) agent=codex branch=agent/codex/rattle-k4-gate-host base=main depends=K1 -->
