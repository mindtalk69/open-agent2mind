# Task: launcher browser check — pass waitForFunction timeouts correctly

Type: tests
Base: main. Review note S1 from tasks/reviews/launcher-home-fix2-kilocode-review-2026-12-20-a2e6522aa7d1c8fc.verdict.json.

Files:
- tools/launcher-browser-check.mjs

## Problem
`page.waitForFunction(fn, { timeout })` treats the object as the page-function argument, so the
timeout is ignored and Playwright's default (30 s) applies. Calls at lines ~92, 96, 121, 156.

## Required change
For every `waitForFunction` call, pass `undefined` as the second argument (the page-function arg)
and the options object as the third: `page.waitForFunction(fn, undefined, { timeout: 10000 })`.
Keep each existing timeout value. No other change.

## Acceptance
- [ ] `grep -n "waitForFunction" tools/launcher-browser-check.mjs` shows every call with options as the third argument.
- [ ] `node tools/launcher-browser-check.mjs` prints 3 PASS lines (after building the UI).
- [ ] If anything fails, stop and report.

## How to verify
```bash
cd tauri/ui && npm ci && npm run build && cd ../.. && node tools/launcher-browser-check.mjs
```
