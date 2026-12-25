# Task: Windows app corrections: a test that works, and the missing logo

Files: crates/a2m-connect/src/tunnel.rs, tauri/ui/src/App.tsx, tauri/ui/vite.config.ts, tools/launcher-browser-check.mjs

## Goal
Your branch starts at `agent/cline/windows-hidden-ssh-r655e063ee1c86d63` (406a477): keep its hidden SSH window and its new text. Correct its
Windows test, and repair the landing page logo, which the installed app shows as a broken image (operator, 2026-12-26).

## Context
- Read first: the `#[cfg(windows)]` test in `crates/a2m-connect/src/tunnel.rs`; `tauri/ui/vite.config.ts`; the `csp` in
  `tauri/tauri.conf.json`; the server and the first scenarios in `tools/launcher-browser-check.mjs`.
- **Logo, proven:** Vite writes the 462-byte `app-icon.svg` into the script as a `data:` address. The app's rule
  `default-src 'self'` blocks it ("Loading the image 'data:image/svg+xml…"). With `assetsInlineLimit: 0` the file is
  separate and loads under the same rule. The browser check missed this because its server does not send the rule.
- Skills to load: none.

## Required
1. **Windows test.** PowerShell has no `GetConsoleWindow` command, so the test fails as written. Declare
   `GetConsoleWindow` (kernel32) and `IsWindowVisible` (user32) with `Add-Type`, and prove that the child has no visible
   console window: the handle is zero, or the window is not visible. A script error must fail the test, with the child's
   error text in the message.
2. **Logo.** Set `build.assetsInlineLimit: 0`, with a one-line reason. Do not loosen the `csp`.
3. **Browser check.** Its server sends the `csp` read from `tauri/tauri.conf.json` with every page. A scenario checks that
   the logo has loaded (`naturalWidth > 0`), and any "Content Security Policy" message in the console fails the run.

## Acceptance criteria
- [ ] The logo check fails when `assetsInlineLimit` is taken out again; say in the commit that you tried it.
- [ ] Every browser scenario passes: `node tools/launcher-browser-check.mjs` (see the top of the file for
      `PLAYWRIGHT_MODULE`; a copy is in `/srv/infra/worktrees/agent-pi-demo/node_modules/playwright/index.mjs`).
- [ ] No other test removed or weakened; no new dependency. Say that the Windows test was not run on this server.

## How to verify
```bash
cargo fmt --all --check && cargo clippy -p a2m-connect --all-targets -- -D warnings && cargo test -p a2m-connect && (cd tauri/ui && npm ci && npm run build && npx tsc --noEmit) && ! grep -rq "data:image" tauri/dist && node tools/check-tokens.mjs && node --test tools/*.test.mjs
```

## Constraints
- Do not touch `tauri/src`, `tauri/tauri.conf.json`, the workflow or the SSH arguments. Never touch port 7317. No push, merge,
  rebase or branch switch.

<!-- Orchestrator only: core lane, Hermes picks; base=tasks/windows-hidden-ssh-fix1-base; the Windows proof comes from the PR's CI -->
