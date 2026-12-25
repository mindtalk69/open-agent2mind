# Task: Landing page place choice, corrections round 2 (button backgrounds)

Files: tauri/ui/src/components/ui/button.tsx, tools/launcher-browser-check.mjs

## Goal
Close review findings B1 and S1 from
`git show agent/kilocode/review-795115e82b5eab2b-kilocode:tasks/reviews/launcher-choose-place-fix1-kilocode-review-2026-12-25-795115e82b5eab2b.verdict.json`.

## Context
- The base branch already has a first correction of B1: ghost and danger override the shared background through
  tailwind-merge. Make that ownership explicit instead of relying on class merging.
- Read `tauri/ui/src/components/ui/button.tsx` and scenario 14 in `tools/launcher-browser-check.mjs`.
- Skills to load: none.

## Required
1. `button.tsx`: remove the rest and hover background from the shared base class and put them in the `default`
   variant. Primary, ghost and danger each own their rest background, and their hover background where they have
   one. The look stays as it is on the base branch: ghost is transparent at rest and uses `--button-ghost-hover`
   on hover; danger keeps `--danger-bg` in both states; primary keeps `--primary` in both states.
2. `launcher-browser-check.mjs`, scenario 14, dark and light:
   - keep the current Continue and default-button checks;
   - add saved-card Connect and SSH-form Connect: same opaque background at rest and on hover;
   - add ghost Forget, choice Back and SSH-form Back: at rest no background image and a transparent colour; on
     hover no background image and the colour of the theme's `--button-ghost-hover`.

## Out of scope
Every other file. No other visual or behaviour change.

## Acceptance criteria
- [ ] The ghost checks fail when run against `1d12f43`'s `button.tsx` and pass now; say so in the final note.
- [ ] No scenario removed or weakened; all scenarios and unit tests pass.

## How to verify
```bash
(cd tauri/ui && npm ci && npm run build && npx tsc --noEmit) && node tools/check-tokens.mjs && node --test tools/*.test.mjs
PLAYWRIGHT_MODULE=/home/orca/.nvm/versions/node/v22.23.3/lib/node_modules/@playwright/cli/node_modules/playwright/index.mjs CHROMIUM_PATH=$HOME/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome node tools/launcher-browser-check.mjs
```

## Constraints
- No new dependencies. Never open, stop or restart anything on port 7317 of this host.
