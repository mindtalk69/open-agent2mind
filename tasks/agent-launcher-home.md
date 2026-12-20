# Task: Launcher home for the Tauri shell (Vite + React + shadcn/ui)

<!-- plan: launcher-home r1, authorized by operator 2026-12-20 (re-dispatch; the 2026-12-19 agy run left no branch or report). Required capability: ui. Reviewer: separate review-lane session. -->

Files: tauri/ui/**, tauri/tauri.conf.json, .github/workflows/ci.yml, .gitignore

## Goal
Replace the plain-HTML Connect card in `tauri/ui/` with a launcher home built in Vite + React +
TypeScript + Tailwind v4 + shadcn/ui. It shows the connection as a route (This computer → SSH
tunnel → agent2mind server → Dashboard) that redraws as the user types, plus the connect form, a
saved-connection view and clear connecting and error states. Connection behaviour stays exactly as
it is today: only the page changes.

## Context
- Design reference (throwaway, not to be copied verbatim): `prototypes/09-launcher-home/index.html`.
  Serve the repo root (for example `python -m http.server 8765 --bind 127.0.0.1`) and open
  `/prototypes/09-launcher-home/` to see every state through the switcher at the bottom.
- Current page and its behaviour, which must be kept: `tauri/ui/index.html`, `tauri/ui/connect.js`,
  `tauri/ui/connect.css`.
- Rust commands the page calls (do not change): `saved_server`, `connect`, `forget_saved` in
  `tauri/src/lib.rs`. Window URLs `tauri://localhost/index.html` and `…/index.html?manual=1` are
  asserted in `tauri/src/window.rs` tests.
- Design tokens: `tauri/ui/tokens.css` is a byte-identical copy of the dashboard's tokens, checked
  by `tools/check-tokens.mjs`. **Do not edit or move it.** Map shadcn's CSS variables onto it
  (`--background: var(--bg)`, `--primary: var(--selection)`, `--destructive: var(--error)`, and
  so on, as in the prototype's first `:root` block). Route colours come from the `--edge-*` and
  `--map-*` tokens. Light and dark both follow `html[data-theme]`.
- Skills to load: `tauri-config`, `tauri-ipc`, `frontend-design:frontend-design`.
- Facts already decided:
  - shadcn/ui only, not BoardUI (operator, 2026-12-19). Add shadcn components as source
    (button, input, label, tabs, checkbox, alert, card).
  - No `@tauri-apps/api` package: `withGlobalTauri` is on, so call `window.__TAURI__.core.invoke`.
  - No web fonts: the tokens use system fonts, and the CSP (`default-src 'self'`) blocks CDNs.

## Scope
- In scope:
  - Vite project rooted at `tauri/ui/` (`index.html` stays the entry, source in `tauri/ui/src/`),
    building to `tauri/dist/` (gitignored). Point `frontendDist` at `./dist` and add
    `beforeBuildCommand` / `beforeDevCommand` / `devUrl` in `tauri/tauri.conf.json`.
  - States: first run (form), saved connection (Connect, Forget), connecting (Stop and edit
    connection, which loads `index.html?manual=1`), error (message from Rust shown verbatim,
    Try again). Auto-connect on launch unless `?manual=1`, exactly as `connect.js` does now,
    including the rule that user input stops a late auto-connect.
  - Direct vs Through SSH as tabs. The route shows the SSH hop only for SSH.
  - On error, mark the whole route as failed. Do not guess which hop failed from the message text.
  - Delete `connect.js` and `connect.css` once replaced.
  - CI: make the Tauri jobs in `.github/workflows/ci.yml` install Node and build the UI first.
- Out of scope — do NOT touch:
  - `tauri/src/**`, `crates/**`, `tauri/ui/tokens.css`, `tauri/ui/tokens.lock.json`, `app/`.
  - Multiple saved servers, recent sessions, or anything the Rust commands don't return today.
  - Per-hop error attribution (needs a structured error from Rust; separate follow-up task).

## Acceptance criteria
- [ ] `npm run build` in `tauri/ui` emits `tauri/dist/index.html`; `cargo tauri build` uses it.
- [ ] Launching with a saved connection auto-connects; `?manual=1` shows the saved view instead.
- [ ] Direct and SSH connect, Forget, and a rejected token behave as before (same `connect` args).
- [ ] Route updates as the host, user, port or server address are typed.
- [ ] Keyboard: every control reachable with Tab, visible focus ring, tabs work with arrow keys.
- [ ] `prefers-reduced-motion` turns off the route animation and the spinner's spin.
- [ ] Light and dark both readable (switch `data-theme` in devtools).
- [ ] No hex colours outside `tokens.css`; every colour comes from a token.
- [ ] `node tools/check-tokens.mjs` still passes; Rust tests still pass.

## How to verify
```bash
cd tauri/ui && npm ci && npm run build && npx tsc --noEmit
cd ../.. && node tools/check-tokens.mjs && node --test tools/check-tokens.test.mjs
cargo test --manifest-path tauri/Cargo.toml
```

## Constraints
- New dependencies allowed: react, react-dom, vite, @vitejs/plugin-react, typescript, tailwindcss,
  @tailwindcss/vite, and shadcn's own runtime deps (radix-ui, class-variance-authority, clsx,
  tailwind-merge, lucide-react). Nothing else.
- Don't change Tauri command names, arguments or window URLs.
- Match existing code style; no unrelated refactors, renames or reformatting.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end
  of your output.

<!-- Orchestrator only: agent=<ui lane, Hermes picks> branch=agent/<agent>/launcher-home base=main -->
