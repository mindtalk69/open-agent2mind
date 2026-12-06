# Task: research gpuicn components on our gpui-kit 0.12 stack

Type: research

## Goal
The operator suggested gpuicn (https://karyalabs.dev/gpuicn/, MIT, repo github.com/karyalabs/gpuicn).
It is a shadcn-style library of 71 GPUI components, and its CLI copies component source into an app
(`gpuicn add <component>`). Find out whether we can use it in `app/`.

Known conflict: the gpuicn 0.13.25 docs pin `gpui-kit =0.10.0` on `gpui-pre(-platform) 0.3.12`.
`app/Cargo.toml` pins `gpui-kit =0.12.0`, and `Cargo.lock` has `gpui-pre 0.3.15`. Answer with
evidence:

1. Which gpui-kit / gpui-pre versions does the newest gpuicn release (and its registry at that tag)
   actually target? Check the GitHub repo's `Cargo.toml` and releases, not only the docs page.
2. Is there a gpuicn release, branch or open PR for gpui-kit 0.12?
3. Try copy mode on a **scratch copy outside the repo** (for example under `$TMPDIR`). Copy
   `app/` there, run `gpuicn init` (pinned registry tag), then `gpuicn add` for 2 or 3 components that
   gpui-kit does not ship. Pick from the views in `docs/spec/` (for example a command palette, a
   badge or a toast). Run `cargo build` and record each compile error and what fixing it needed.
   **Do not** change `app/`, `Cargo.toml` or `Cargo.lock` in the repo.
4. Recommend one of: adopt copy mode now, adopt with a port of N components, wait for upstream, or
   do not use. Include licence and maintenance notes (release cadence, "experimental" status).

Files:
- docs/research/2026-12-06-gpuicn.md

## Context
- Alternative considered and rejected (orchestrator, 2026-12-06): shadercn
  (github.com/shadcn-labs/shadercn). It is a set of React and WebGPU shader components (Next.js,
  typegpu) with no Rust or GPUI code, so it does not fit a GPUI desktop app. Do not research it.
- Skills to load: gpui-kit, gpui-kit-design-guides. Read each SKILL.md before starting, and list in
  the report the skills you loaded. A named skill your session does not list is a blocker to report,
  not a step to skip.
- MSRV is Rust 1.100 (workspace `Cargo.toml`); gpuicn needs Rust ≥ 1.98.
- Installing the CLI: `cargo install gpuicn-cli --version <ver> --locked` (into your user cargo bin).
  Fetching from crates.io and GitHub is allowed.

## Classification and review
- Required capabilities, tools, permissions and environment: research; Rust toolchain; downloads
  access to crates.io and GitHub.
- Complexity and ambiguity: moderate.
- Incorrect-result impact: low. It is a report; nothing ships.
- Review depth: orchestrator review of the report.
- Base: main.

## Acceptance criteria
- [ ] `docs/research/2026-12-06-gpuicn.md` answers questions 1–4. Every version claim has a source
      URL or command output. The build attempt lists the exact commands and errors.
- [ ] No other file in the repo changes.

## How to verify
```bash
git diff --stat main -- . ':!docs/research/2026-12-06-gpuicn.md'   # must print nothing
test -s docs/research/2026-12-06-gpuicn.md
```

## Recovery
- Budget: maxAttempts 1.

## Constraints
- Report only. Keep scratch builds outside the repo. Add no dependencies to the repo.
