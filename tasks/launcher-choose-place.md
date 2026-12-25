# Task: Landing page asks "Where do your projects live?"

Files: tauri/ui/src/App.tsx, tauri/ui/src/launcher-flow.ts, tauri/ui/src/index.css, tools/launcher-flow.test.mjs, tools/launcher-browser-check.mjs

## Goal
Keep the current landing page. Replace only the connect panel's "Direct" / "Through SSH" tabs with a first
question, "Where do your projects live?", offering **This computer** or **Server over SSH** (operator,
2026-12-25). Typing a plain `http://` address for another machine is no longer offered, because the access token
would travel unencrypted.

## Context
- Read first: `tauri/ui/src/App.tsx`, `tauri/ui/src/launcher-flow.ts`, `tools/launcher-browser-check.mjs`.
- Visual reference for the choice (throwaway, do not copy its code):
  `git show prototype/projects-screen:docs/wayfinder/open-agent2mind/prototypes/projects-screen.html`.
- Decisions: `git show wayfinder/project-features:docs/wayfinder/open-agent2mind/41-host-connection-setup.md`.
  Only the parts named below belong to this task.
- Skills to load: `frontend-design:frontend-design` if listed; otherwise none.
- Facts:
  - Nothing connects by itself (operator, 2026-12-21). Opening the page never calls `connect`.
  - `connect` in `tauri/src/lib.rs` already accepts what is needed: `server` for a direct address, `tunnel` for
    SSH, and an empty token meaning "use the saved one". Do not change it.
  - Its errors are plain strings, shown word for word. Never parse them.

## Scope
Left panel (brand, `FleetCanvas`, headline) and the macOS inset: unchanged.

Right panel, one step at a time:
1. **Choose** (no saved connection):
   - Heading "Where do your projects live?"; line "You can add more places later. You don't need an account."
   - Two choices with a visible radio dot: "This computer" / "Folders on this machine, including WSL." and
     "Server over SSH" / "Projects on another machine, using your SSH login." "This computer" is preselected.
   - A full-width primary "Continue" button.
2. **This computer:** Continue calls `connect` exactly once with `server: "http://127.0.0.1:7317"`, `token: ""`,
   `remember: true`, `tunnel: null`. On failure stay on this step: heading "Couldn't connect to this computer", the
   error text, an "Access token" field (empty, focused), "Try again" and "Back". "Try again" sends the typed token.
3. **Server over SSH:** Continue opens the form without connecting. Show Server, Username and Access token. Put Key
   file, Server port and SSH port in a closed `<details>` named "Advanced", with today's defaults. Keep "Remember
   on this computer", the Connect button and today's error behaviour. "Back" returns to the choice and keeps what
   was typed.
4. **Saved connection:** keep the "Welcome back" card with Connect (focused) and Forget. Below it, instead of the
   form, one button "Use another connection" opens the choice. Forget also returns to the choice. If connecting
   from the card fails, show the error, an "Access token" field (focused) and "Try again" for that same saved
   record, so a changed token can be fixed without entering everything again.
   - Subtitle for a saved `http://127.0.0.1:…` or `http://localhost:…` record: "this computer".
   - A saved record for any other plain address still connects from the card, so nobody loses access. Its subtitle
     is "not encrypted, use SSH instead". It can no longer be created from this page.

In `launcher-flow.ts`, keep `connectArgs`, `savedToForm` and `loadSaved` working and put new plain logic there (for
example the This-computer request and the saved-record subtitle), so it can be tested without React.

Out of scope, do NOT touch: `tauri/src/**`, `crates/**`, `tauri/ui/src/fleet/**`, `tauri/ui/src/tauri.ts`,
`tauri/ui/tokens.css`, `package.json`, lock files; connection names, several servers, "Test connection", starting a
local service, the projects screen.

## Acceptance criteria
- [ ] The four steps above behave as written; no "Direct" tab and no free address field remain.
- [ ] Opening the page, choosing an option, Continue to the SSH form, and Back make zero `connect` calls.
- [ ] Every connect action makes exactly one call, also on a double click.
- [ ] The choice works by keyboard and is announced as a radio group (native radio inputs with labels).
- [ ] A slow `saved_server` lookup never overwrites something the user already chose or typed.
- [ ] The token is never put in a log, the URL or a saved form value.
- [ ] No sideways scrolling, and Continue / Connect are reachable, at 1100x720, 860x600 and 400x720, dark and light.
- [ ] No hex colours outside `tokens.css`.
- [ ] `tools/launcher-flow.test.mjs`: the This-computer request, the three saved subtitles, existing cases kept.
- [ ] `tools/launcher-browser-check.mjs`: existing scenarios updated for the new steps, none removed or weakened,
      plus: This computer sends the exact request once; failure focuses the token field and Try again sends it; the
      SSH form sends the same tunnel request as today; Back keeps typed values; a saved plain address still
      connects; a failed saved connection retries with the typed token.

## How to verify
```bash
(cd tauri/ui && npm ci && npm run build && npx tsc --noEmit) && node tools/check-tokens.mjs && node --test tools/*.test.mjs
PLAYWRIGHT_MODULE=/home/orca/.nvm/versions/node/v22.23.3/lib/node_modules/@playwright/cli/node_modules/playwright/index.mjs CHROMIUM_PATH=$HOME/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome node tools/launcher-browser-check.mjs
```

## Constraints
- No new dependencies. Don't change Tauri command names, arguments or window URLs.
- Never open, stop or restart anything on port 7317 of this host; the browser check uses its own mock.
- Match existing code style; no unrelated refactors, renames or reformatting.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.

<!-- Orchestrator only: ui lane, Hermes picks; base=tasks/launcher-choose-place-base -->
