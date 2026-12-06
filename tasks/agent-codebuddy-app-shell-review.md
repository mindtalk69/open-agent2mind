# Task: R2 — independent review of the T4a app shell (preview/app-shell)

Plan: `oa2m-phase1` revision 1. Implementation brief: `tasks/agent-agy-app-shell.md` (worker was codex).
Files: docs/reviews/oa2m-t4a-app-shell-codebuddy.md

## Goal
An independent review of `git diff a54a035d165e88f4639a8eb8ac63aa0976fe72a2 bc9746fb52ac5aa54fac3f2d3ef09f345873f04f` (branch
`preview/app-shell`): the new `app/` crate (gpui-kit =0.12.0 shell with sample data), the workspace
`Cargo.toml`/`Cargo.lock` changes and the Linux CI build-deps step. Write the report to the one file above.
Do not edit any other file.

## Context
- Read the implementation brief first; judge the diff against its scope and acceptance criteria.
- The app is a throwaway layout prototype: sample data only, no networking. Prioritise: correctness of the
  view logic (e.g. `elapsed`, row selection in Plans), panics reachable at runtime (`expect`, indexing),
  scope violations, dependency/lockfile changes to the existing crates, CI step correctness.
- Already known and fixed on main before this head: serde_json `preserve_order` (enabled by gpui-kit)
  changed `plan_rows` counts order and tripped `clippy::large_enum_variant` (commit a54a035).
- **Build time:** the first build compiles GPUI (several minutes). Run `cargo build -p app` once, then the
  other commands.

## Report format
Verdict (accept / accept with should-fix / reject), then findings numbered `A-01…` each with severity
(blocking / should-fix / nit), file:line, the concrete failure, and a suggested fix; then "Checks performed"
with each command and its result; then "Unverified areas".

## How to verify
```bash
cargo build -p app
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo test --workspace
```

<!-- Orchestrator only: agent=codebuddy branch=agent/codebuddy/app-shell-review base=bc9746fb52ac5aa54fac3f2d3ef09f345873f04f -->
