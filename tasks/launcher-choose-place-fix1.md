# Task: Landing page place choice, corrections round 1

Files: tauri/ui/src/App.tsx, tauri/ui/src/launcher-flow.ts, tauri/ui/src/index.css, tauri/ui/src/components/ui/button.tsx, tools/launcher-flow.test.mjs, tools/launcher-browser-check.mjs

## Goal
Correct seven defects found in a real browser on `agent/muse/launcher-choose-place` (d557f69). The four steps in
`tasks/launcher-choose-place.md` stay as built; that brief still applies except where this one differs.

## Context
- Read first: `tasks/launcher-choose-place.md`, then the files above. Follow the scenario style already in
  `tools/launcher-browser-check.mjs`.
- Skills to load: none.

## Defects and required behaviour
1. **Primary buttons vanish under the mouse.** In `button.tsx` the base class uses
   `hover:bg-[var(--button-hover-bg)]`. That token is a gradient, so it is invalid as a background colour and the
   button becomes transparent (measured `rgba(0,0,0,0)`, dark text on a dark page). The primary variant must keep
   its `--primary` background on hover. The default variant's rest and hover must show their gradient tokens or an
   opaque token colour. Do not edit `tokens.css`.
2. **Saved card overflows.** With saved server `http://100.64.100.100:7317/` the card's Connect button ends 52 px
   beyond the card at widths 1100, 1280 and 1440. Title and subtitle must be able to shrink and wrap, so that both
   buttons stay inside the card, also for a 60-character SSH host.
3. **Stale error and token.** After a failed saved connection, "Use another connection" keeps the old error (it
   shows on the SSH form and the fleet stays red) and carries the typed token into the SSH form. It must clear the
   error, the attempt and the token.
4. **Hidden errors.** A failed `forget_saved` and a failed saved-connection lookup set `error`, but no step shows
   it. Every non-empty error must be visible on whichever step is showing, exactly once, word for word.
   A failed Forget must keep the saved card.
5. **Wrong warning for https.** `savedSubtitle` says "not encrypted, use SSH instead" for a saved `https://`
   server. Only `http:` that is not loopback gets that text. A non-loopback `https:` record says "direct
   connection". Treat `[::1]` as loopback ("this computer").
6. **No way back to the saved connection.** When the choice was opened with "Use another connection", show a ghost
   "Back" button under Continue that returns to the Welcome back card, clears error and token, and does not
   connect. Without a saved connection there is no such button.
7. **Late lookup.** Keep the rule that a slow lookup never overwrites a choice or typed text.

## Out of scope, do NOT touch
`tauri/src/**`, `tauri/tauri.conf.json`, `crates/**`, `tauri/ui/src/fleet/**`, `tauri/ui/src/tauri.ts`,
`tauri/ui/tokens.css`, `package.json`, lock files. No redesign, no new steps.

## Acceptance criteria
- [ ] Each of defects 1 to 6 has a browser scenario that fails on d557f69 and passes now. For 1, compare the
      computed background of Connect at rest and on hover, dark and light. For 2, compare bounding boxes at
      400, 860, 1100 and 1440 px, with the address above and with a 60-character SSH host.
- [ ] Unit cases for the https, `[::1]`, http and tunnel subtitles.
- [ ] No existing scenario or test removed or weakened. No hex colours outside `tokens.css`.
- [ ] Each connect action still makes exactly one call; the other actions make none.

## How to verify
```bash
(cd tauri/ui && npm ci && npm run build && npx tsc --noEmit) && node tools/check-tokens.mjs && node --test tools/*.test.mjs
PLAYWRIGHT_MODULE=/home/orca/.nvm/versions/node/v22.23.3/lib/node_modules/@playwright/cli/node_modules/playwright/index.mjs CHROMIUM_PATH=$HOME/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome node tools/launcher-browser-check.mjs
```

## Constraints
- No new dependencies. Never open, stop or restart anything on port 7317 of this host.
- Match existing code style; no unrelated refactors.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.
