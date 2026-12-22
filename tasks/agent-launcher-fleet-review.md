# Task: Independent review of the launcher fleet background

Files: tasks/reviews/launcher-fleet-kilocode-review-2026-12-22.verdict.json

## Goal
Review `git diff main...HEAD` against `tasks/agent-launcher-fleet.md` (read it first; compare behaviour with
`prototypes/09-launcher-home/index.html` and `prototypes/10-product/fleet-field.js`). Do not edit implementation files.

## Check especially
- Connection behaviour in `App.tsx` is unchanged (no auto-connect).
- `destroy()`, reduced motion, hidden-window pause, theme change, device pixel ratio cap.
- Error and connected modes (not seen in a real browser yet).
- The headline covers the `qwen` node at 1100x720; check smaller windows and the macOS 40px inset.

## Deliverable
Write the verdict file named above: {"verdict":"accept"|"reject","blocking":[],"nonblocking":[],"checks":[],"unverified":[]}
and commit it.

## How to verify
```bash
(cd tauri/ui && npm ci && npm run build && npx tsc --noEmit) && node tools/check-tokens.mjs && node --test tools/*.test.mjs
```
