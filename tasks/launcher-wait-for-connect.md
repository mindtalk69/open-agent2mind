# Task: launcher — never connect on its own; wait for Connect

Type: ui
Base: main (8821787 + this brief). Operator decision 2026-12-21: "Wait for Connect". On Windows the
saved connection auto-connected in under a second, so the front page was never seen.

Files:
- tauri/ui/src/**
- tools/launcher-flow.test.mjs
- tools/launcher-browser-check.mjs

## Required behaviour
1. On start the launcher loads the saved connection (if any), fills the form and shows the saved
   view exactly as today, then **waits**. Nothing calls `connect` until the user clicks Connect
   (or presses Enter in the form). This holds with and without `?manual=1`.
2. When a saved connection is shown, the Connect button has keyboard focus, so Enter connects.
3. Everything else stays as it is: connecting state, error text shown verbatim, token focus after
   a rejection, Forget, the route diagram, tokens and styling.

## Required changes
- `tauri/ui/src/launcher-flow.ts`: replace `autoConnect` with
  `export async function loadSaved(deps: { getSavedServer: () => Promise<SavedServer | null>; onLoaded?: (saved: SavedServer | null) => void }): Promise<SavedServer | null>`
  — awaits the lookup, calls `onLoaded` once, returns the record, never connects. A rejected
  lookup propagates without calling `onLoaded`. Remove `AutoConnectDeps`. Update the file's
  comments so none still describe an automatic connection.
- `tauri/ui/src/App.tsx`: call `loadSaved`; delete `isManual()` and every auto-connect path.
  Keep the `userInteracted` guard so a late lookup does not overwrite typing.
- `tools/launcher-flow.test.mjs`: replace the `autoConnect` tests with `loadSaved` tests: direct
  record and tunnel record both fill via `onLoaded` once and make **zero** connect calls; null
  record; rejected lookup propagates without `onLoaded`. Keep the `connectArgs` / `savedToForm`
  tests.
- `tools/launcher-browser-check.mjs`:
  - Scenarios 2 and 3 now assert: with a saved SSH / direct record the form shows the saved values,
    **no** `connect` IPC call happens within 1500 ms, and clicking Connect sends exactly one
    `connect` call built from the saved record. Scenario 1 unchanged. Add a scenario 4: Connect
    has focus on the saved view and pressing Enter sends one `connect` call.
  - Make it portable: remove the hardcoded `/home/orca/...` paths. Load Playwright from
    `process.env.PLAYWRIGHT_MODULE` (a path, via `pathToFileURL`) if set, otherwise
    `import('playwright')`; if neither resolves, print a one-line hint naming both and exit 2.
    Pass `executablePath` only when `process.env.CHROMIUM_PATH` is set. Update the header comment.
- Do not touch `tauri/src/**`, `tauri/ui/tokens.css`, `tokens.lock.json`, CI, or package files.
  The Rust side still appends `?manual=1`; leaving it is fine.

## Acceptance
- [ ] `grep -rn "autoConnect\|isManual" tauri/ui/src tools` prints nothing.
- [ ] `node --test "tools/**/*.test.mjs"` passes.
- [ ] `cd tauri/ui && npx tsc --noEmit && npm run build` passes.
- [ ] Browser check prints 4 PASS lines.
- [ ] `grep -n "/home/" tools/launcher-browser-check.mjs` prints nothing.
- [ ] If anything fails, stop and report.

## How to verify
```bash
cd tauri/ui && npm ci && npx tsc --noEmit && npm run build && cd ../.. \
&& node --test "tools/**/*.test.mjs" \
&& PLAYWRIGHT_MODULE=/home/orca/.nvm/versions/node/v22.23.3/lib/node_modules/@playwright/cli/node_modules/playwright/index.mjs \
   CHROMIUM_PATH=/home/orca/.cache/ms-playwright/chromium-1259/chrome-linux64/chrome \
   node tools/launcher-browser-check.mjs
```
