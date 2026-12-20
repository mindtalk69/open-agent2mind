# Task: launcher-home fix round 1 (review findings B1–B3, S1, S2)

Type: ui
Base: agent/muse/launcher-home (552f3d9). Original brief: tasks/agent-launcher-home.md (still binding).
Review: kilocode reject, tasks/reviews/launcher-home-kilocode-review-2026-12-20-809b88d1670c4329.verdict.json
(read it in full; every point below cites it). Orchestrator decisions are marked **Decision**.

Files:
- tauri/ui/**
- tools/check-tokens.test.mjs
- tools/launcher-flow.test.mjs (new)

## B1 — saved auto-connect sends empty arguments (blocking)
The saved-server effect sets state and then calls `doConnect`, whose closure still has the empty
values; the effect also re-runs on every `doConnect` change.
Required:
1. New module `tauri/ui/src/launcher-flow.ts` with plain functions (no React):
   - `connectArgs(form)` → the exact request object `connect` receives today
     (`{ server: ssh ? "" : server, token, remember, tunnel: ssh ? {host,user,key_path: keyPath||null,remote_port:Number, ssh_port:Number} : null }`).
   - `savedToForm(saved)` → form fields for a saved record (direct or tunnel), token `""`.
   - `autoConnect({ getSavedServer, connect, isManual, interacted })` → loads the saved record once,
     returns it, and when `!isManual()` and `!interacted()` calls `connect(connectArgs(savedToForm(saved)))`
     exactly once. It never reads React state.
2. `App.tsx`: load the saved connection in an effect with `[]` deps (runs once), keep the
   user-input/late-load guard (`userInteracted`), fill the form from `savedToForm`, and start the
   initial connection through `autoConnect`; manual submit uses `connectArgs` from current fields.
3. `tools/launcher-flow.test.mjs` (`node --test --experimental-strip-types`), importing
   `../tauri/ui/src/launcher-flow.ts`: saved-direct and saved-SSH records each produce exactly one
   `connect` call with the exact expected first request (assert deep-equal); `isManual()` true → no call;
   `interacted()` true → no call; `getSavedServer` rejecting → no call.

## B2 — Stop does not cancel the Rust connection (blocking)
**Decision:** remove the Stop / edit-connection action (`handleStop` and its button). A real
cancellation path needs `tauri/src/lib.rs`, which is out of scope. Do not add any other cancel control.

## B3 — primary button text fails contrast (blocking)
The unlayered `button, input { color: inherit }` in `tauri/ui/src/index.css` beats Tailwind's layered
utilities. Move the control reset into `@layer base` (or drop its `color` override) so
`text-[var(--primary-foreground)]` wins. Add a test to `tools/check-tokens.test.mjs` that fails if
`tauri/ui/src/index.css` sets `color` on `button`/`input` outside `@layer base`.

## S1 — focus/select on rejection (should-fix, do it)
Keep the form mounted while busy (disable the inputs and the button instead of unmounting), so the
rejection handler's `tokenRef.current.focus()/select()` work.

## S2 — scope
**Decision:** `tools/check-tokens.test.mjs` is now in Files. Keep the guards you updated; do not delete any.

## Out of scope
`tauri/src/**` (Rust), `tauri/ui/tokens.css`, new npm dependencies.

## Acceptance
- [ ] `node --test --experimental-strip-types tools/launcher-flow.test.mjs` passes; with `autoConnect`
      changed to read an empty form, the saved-direct test fails (show both runs).
- [ ] No Stop / edit-connection control remains; `grep -n "handleStop\|manual=1" tauri/ui/src/App.tsx` shows no Stop path
      (the `?manual=1` launch check in `isManual` stays).
- [ ] New index.css layer test passes and fails on the old unlayered rule.
- [ ] Full verify below passes; paste actual pass/fail counts. If anything fails, stop and report; do not call it pre-existing.

## How to verify
```bash
cd tauri/ui && npm ci && npm run build && npx tsc --noEmit && cd ../.. && node tools/check-tokens.mjs && node --test tools/check-tokens.test.mjs && node --test --experimental-strip-types tools/launcher-flow.test.mjs && cargo test --manifest-path tauri/Cargo.toml
```
