# Task: Launcher fleet fix 1 - headline must not cover the fleet

Files: tauri/ui/src/App.tsx, tauri/ui/src/index.css, tauri/ui/src/fleet/FleetCanvas.tsx, tauri/ui/src/fleet/fleetField.js, tauri/ui/src/fleet/fleetField.d.ts, tools/fleet-field.test.mjs, tools/launcher-browser-check.mjs

## Goal
Fix the findings in `tasks/reviews/launcher-fleet-kilocode-review-2026-12-22.verdict.json`. The original
brief `tasks/agent-launcher-fleet.md` still applies.

## Required
1. B1: no agent node or label may overlap the brand, the headline or the line under it. Lay the canvas
   (or compute anchor and radius) inside the space between the brand and the pitch. The flowing
   background still fills the whole left panel. Must hold at 1100x720, 1000x640, 900x600, 860x600,
   640x600, 400x720, with reduced motion and with the macOS inset (`window.__OA2M__.platform = "macos"`).
2. Add a geometry scenario to `tools/launcher-browser-check.mjs` covering those sizes (record label
   positions by wrapping `CanvasRenderingContext2D.prototype.fillText`).
3. N2: replace the obsolete "Connection route" section label.
4. N1: only if possible with no new dependency; otherwise say so in your report.
Do not change connection behaviour. No new dependencies.

## How to verify
```bash
(cd tauri/ui && npm ci && npm run build && npx tsc --noEmit) && node tools/check-tokens.mjs && node --test tools/*.test.mjs
PLAYWRIGHT_MODULE=/home/orca/.nvm/versions/node/v22.23.3/lib/node_modules/@playwright/cli/node_modules/playwright/index.mjs CHROMIUM_PATH=$HOME/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome node tools/launcher-browser-check.mjs
```
