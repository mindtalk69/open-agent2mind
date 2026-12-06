# Task: <one-line title>

## Goal
What must be true when this is done, in 2–4 sentences, and why it matters.

## Context
- Relevant files: `path/to/file`, `path/to/other`
- Existing code/pattern to follow: `path/to/example`
- Skills to load: <skill names, e.g. gpui-kit, gpui-kit-design-guides, openshell-cli, generate-sandbox-policy; or "none">. The worker reads each named SKILL.md before starting and lists in its report which skills it loaded. A named skill the session does not list is a blocker to report, not a step to skip.
- Facts the agent can't infer (business rules, decisions already made, API shapes):
  - …

## Scope
- In scope:
  - …
- Out of scope — do NOT touch:
  - …

## Acceptance criteria
- [ ] …
- [ ] …
- [ ] Existing tests and lint still pass

## How to verify
```bash
# commands the agent must run and make pass, e.g.
npm test
npx playwright test tests/<area>.spec.ts
```

## Constraints
- No new dependencies unless listed here: …
- Don't change public APIs / function signatures unless stated above
- Match existing code style; no unrelated refactors, renames or reformatting
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output

<!-- Orchestrator only: agent=… branch=… base=… -->
