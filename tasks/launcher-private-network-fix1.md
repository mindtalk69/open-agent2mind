# Task: Landing page private network choice, corrections round 1

Files: tauri/ui/src/App.tsx, tauri/ui/src/launcher-flow.ts, tools/launcher-flow.test.mjs, tools/launcher-browser-check.mjs

## Goal
Correct three defects on `agent/muse/launcher-private-network` (00c4872). `tasks/launcher-private-network.md` still
applies; keep everything else, including all texts and the layout, as built.

## Context
- Read first: `normalizePrivateServer` in `tauri/ui/src/launcher-flow.ts`, the choice and Back handlers in `App.tsx`.
- Skills to load: none.

## Required
1. **Explicit port 80.** `100.64.0.10:80`, `http://100.64.0.10:80` and `[fd7a::1]:80` must keep port 80; today they
   become 7317, because `URL` drops a default port. Decide from the typed text whether a port was given. The result
   for these is `http://100.64.0.10:80` (or without `:80`, which is the same address), never `:7317`.
2. **Malformed scheme.** `https:/100.64.0.10`, `http:/x`, `https:100.64.0.10`, `http:x`, `ftp:/x` and `ftp://x` are
   invalid: show the hint and make no `connect` call. Today the first one sends the token to a host named `https`.
   `mlk-server:7317`, `mlk-server`, `100.64.0.10` and `[fd7a::1]:7317` stay valid. An address with a username or
   password (`user@host`) is invalid too.
3. **Token carried to another place.** A token typed in the SSH form is still filled in after Back and Continue to
   the private network form, and the other way round, so it could be sent to the wrong server. Clear the token when
   Continue opens a different place than the one it was typed for. Back and Continue to the **same** place keeps it.
   This computer's Continue still sends an empty token.

## Acceptance criteria
- [ ] Unit cases for every address named above.
- [ ] Browser scenarios: explicit port 80 sends exactly that server; `https:/100.64.0.10` shows the hint with zero
      `connect` calls; the token is empty after switching place in both directions and kept for the same place.
- [ ] Each new case fails on 00c4872. No existing scenario or test removed or weakened.

## How to verify
```bash
(cd tauri/ui && npm ci && npm run build && npx tsc --noEmit) && node tools/check-tokens.mjs && node --test tools/*.test.mjs
PLAYWRIGHT_MODULE=/home/orca/.nvm/versions/node/v22.23.3/lib/node_modules/@playwright/cli/node_modules/playwright/index.mjs CHROMIUM_PATH=$HOME/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome node tools/launcher-browser-check.mjs
```

## Constraints
- No new dependencies. Never open, stop or restart anything on port 7317 of this host.
- Match existing code style; no unrelated refactors.

<!-- Orchestrator only: ui lane, Hermes picks; base=tasks/launcher-private-network-fix1-base -->
