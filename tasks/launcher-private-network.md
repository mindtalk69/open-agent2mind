# Task: Landing page adds "Server on my private network" and clearer connection errors

Files: tauri/ui/src/App.tsx, tauri/ui/src/launcher-flow.ts, tauri/ui/src/index.css, tools/launcher-flow.test.mjs, tools/launcher-browser-check.mjs

## Goal
Add a third place for people whose server is reachable over Tailscale, WireGuard or a company VPN, without SSH
(operator, 2026-12-25). Also stop asking for a token when the real problem is that nothing answers.

## Context
- Builds on pull request #6 (`feat/landing-choose-place`). Read `App.tsx`, `launcher-flow.ts` and the browser check
  first and follow their patterns (steps, `userInteracted`, focus after error, Back).
- `connect` in `tauri/src/lib.rs` already accepts a plain address in `server` with `tunnel: null`. Do not change it.
- `crates/a2m-connect/src/connect.rs` returns exactly `The token was rejected` for a refused token (401).
- Skills to load: none.

## Scope
1. **Third choice**, last in the list: "Server on my private network" / "Tailscale, WireGuard or a company VPN."
   Continue opens its form without connecting.
2. **Its form:** heading "Connect over your private network"; line "Your private network must be connected on both
   machines. On ordinary Wi-Fi or the internet, use SSH instead."
   - "Server address" (placeholder `100.64.0.10:7317`), "Access token".
   - Checkbox, never preticked: "This address is on Tailscale or another encrypted private network". Connect is
     disabled until it is ticked and the address is not empty. Changing the address unticks it.
   - "Remember on this computer", Connect, Back (keeps typed values).
   - The request: `server` = the address, `tunnel: null`. Without a scheme use `http://`. Without a port add `7317`,
     except for `https://`, which keeps its default. Handle bracketed IPv6. An address that is not a valid http(s)
     address shows "Enter an address like 100.64.0.10:7317" and makes no `connect` call.
3. **Errors.** Export one constant for `The token was rejected`; a unit test checks that text still exists in
   `connect.rs`. The raw error text always stays visible.
   - **This computer**, any other error: heading "agent2mind isn't running on this computer", line "Start it here, or
     connect to a server where it already runs.", buttons "Try again" and "Choose another place", and no token
     field. "Try again" sends an empty token.
   - **This computer**, token rejected: heading "This computer needs an access token", with today's token field.
   - **Private network**, any other error: add "Check that Tailscale or your VPN is connected on this computer."
   - Focus the token field only when the token was rejected; otherwise focus "Try again".
   - The same token rule applies to the saved card's retry.
4. **SSH form:** an empty Server or Username shows "Enter the server name" / "Enter your username" beside that field,
   focuses it and makes no `connect` call (today the grey example `mlk-server` looks like a filled-in value). Change
   that placeholder to `for example mlk-server`.
5. **Saved card:** a non-loopback `http://` address has the subtitle "private network only, such as Tailscale"
   instead of "not encrypted, use SSH instead".

Out of scope, do NOT touch: `tauri/src/**`, `crates/**`, `tauri/ui/src/fleet/**`, `tauri/ui/src/tauri.ts`,
`tauri/ui/tokens.css`, `package.json`, lock files; starting a local service; detecting Tailscale.

## Acceptance criteria
- [ ] Everything in Scope behaves as written; only Connect, Try again and This computer's Continue call `connect`, once each.
- [ ] Unit cases: address with and without port and scheme, https, IPv6, invalid; subtitles; the constant.
- [ ] Browser scenarios for 1 to 5, including "Changing the address unticks the box" and "Connect stays disabled".
- [ ] No existing scenario removed or weakened; texts changed by this brief are updated.
- [ ] No sideways scrolling, and Continue / Connect reachable, at 1100x720, 860x600 and 400x720, dark and light.
- [ ] The token is never logged or put in the page's URL. No hex colours outside `tokens.css`.

## How to verify
```bash
(cd tauri/ui && npm ci && npm run build && npx tsc --noEmit) && node tools/check-tokens.mjs && node --test tools/*.test.mjs
PLAYWRIGHT_MODULE=/home/orca/.nvm/versions/node/v22.23.3/lib/node_modules/@playwright/cli/node_modules/playwright/index.mjs CHROMIUM_PATH=$HOME/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome node tools/launcher-browser-check.mjs
```

## Constraints
- No new dependencies. Never open, stop or restart anything on port 7317 of this host.
- Match existing code style; no unrelated refactors.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.

<!-- Orchestrator only: ui lane, Hermes picks; base=tasks/launcher-private-network-base -->
