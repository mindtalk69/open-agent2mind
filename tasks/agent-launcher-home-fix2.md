# Task: launcher-home fix round 2 (review of round 1: B1, S1, S2)

Type: ui
Base: agent/muse/launcher-home-fix. Briefs still binding: tasks/agent-launcher-home.md, tasks/agent-launcher-home-fix.md.
Review: kilocode reject, tasks/reviews/launcher-home-fix-kilocode-review-2026-12-20-e5353ddd1d77bddf.verdict.json
(read it in full). Orchestrator checks of round 1 passed (build, tsc, 22 token tests, 8 launcher-flow
tests, 66 cargo tests, both mutants caught); only the points below remain.

Files:
- tauri/ui/**
- tools/check-tokens.test.mjs
- tools/launcher-flow.test.mjs
- tools/launcher-browser-check.mjs (new)

## B1 — token focus after a rejection (blocking)
`setBusy(false)` does not re-enable the fieldset synchronously, so `focus()`/`select()` in the catch
block hit a disabled input. Remove them from the catch block. Instead set a "focus token after error"
flag (ref or state) on rejection and run `focus()` + `select()` in an effect that fires after the
non-busy render commits (e.g. `useEffect` on `[busy, error]`, acting only when the flag is set and
`!busy`, then clearing the flag).

## S2 — saved form must show while auto-connecting (do it)
Fill the form from the saved record BEFORE the initial connect starts, so a pending saved-SSH
connection shows the SSH tab, host and route. Change `autoConnect` to call a new
`deps.onLoaded(saved)` (synchronously, before `connect`) and keep building the request from the
saved record (never from React state); keep the `interacted()` guard and single-attempt behaviour.
Extend tools/launcher-flow.test.mjs: `onLoaded` is called once and before `connect`.

## S1 — layer guard helper (do it)
In tools/check-tokens.test.mjs, `stripAtLayerBase` drops text that precedes each `@layer base` block.
Keep that text. Add negative cases: an unlayered `button, input { color: inherit }` placed before
and after a base block must both be reported.

## Browser regression (required by B1 and S2)
New `tools/launcher-browser-check.mjs`, run with plain `node`, no new npm dependency:
- Playwright: `/home/orca/.nvm/versions/node/v22.23.3/lib/node_modules/@playwright/cli/node_modules/playwright/index.mjs`
  (load with `await import(pathToFileURL(...))`); Chromium:
  `/home/orca/.cache/ms-playwright/chromium-1259/chrome-linux64/chrome`, headless.
- Serve the built `tauri/dist` with `node:http` on an ephemeral 127.0.0.1 port (never 7317/7417); no external network.
- Mock IPC with `page.addInitScript` defining `window.__TAURI__.core.invoke(cmd, args)` that records calls
  and answers `saved_server` / `connect` / `forget_saved` per scenario.
- Scenarios (assert, exit non-zero on any failure, print a one-line PASS per scenario):
  1. Manual direct submit, `connect` rejects after 200 ms with "invalid token": after "Try again"
     shows, `document.activeElement.id === "token"` and the token text is selected.
  2. Saved SSH record, `connect` stays pending: SSH tab selected, host field shows the saved host,
     status names the saved host, exactly one `connect` call whose args deep-equal the saved tunnel request.
  3. Saved direct record, `connect` rejects: exactly one `connect` call with the saved server; form shows it.
This script is a local check; do not add it to CI.

## Acceptance
- [ ] `node tools/launcher-browser-check.mjs` prints 3 PASS lines; with the B1 effect removed
      (focus back in the catch block) scenario 1 fails. Show both runs.
- [ ] launcher-flow and check-tokens tests pass, including the new cases.
- [ ] Full verify passes; paste actual counts. If anything fails, stop and report; do not call it pre-existing.

## How to verify
```bash
cd tauri/ui && npm ci && npm run build && npx tsc --noEmit && cd ../.. && node tools/check-tokens.mjs && node --test tools/check-tokens.test.mjs && node --test --experimental-strip-types tools/launcher-flow.test.mjs && node tools/launcher-browser-check.mjs && cargo test --manifest-path tauri/Cargo.toml
```
