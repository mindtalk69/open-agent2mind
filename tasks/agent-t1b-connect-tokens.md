# Task: connect page uses the shared design tokens, with a drift check in CI (T1b)

Type: ui

Plan: `command-deck-shell` r1.2, task T1b (the half of T1 that lives in this repo; the agent2mind half, `public/tokens.css`,
is merged and live). The vendored copy `tauri/ui/tokens.css` and its lock `tauri/ui/tokens.lock.json` are already
committed on your base; do NOT edit either one by hand.

## Goal
The bundled connect page looks like the dashboard (same palette, same focus ring) because it reads the same tokens, and
CI fails when the vendored copy drifts from `mindtalk69/agent2mind` `public/tokens.css` on `main`.

## Context
- Source of truth: `https://raw.githubusercontent.com/mindtalk69/agent2mind/main/public/tokens.css` (public repo).
  The vendored copy is byte-identical to upstream commit `906973107373d9f23715279612700dd7b21fabe5`; its SHA-256 is in
  `tauri/ui/tokens.lock.json`.
- `tauri/ui/connect.css` (139 lines) has no CSS variables at all: it hardcodes `#0a0f16 #111a26 #223049 #dbe6f7
  #8394ab #4d8dff #fff #ff8a8a`. `tauri/ui/index.html` links only `connect.css`.
- The Tauri CSP is `default-src 'self'; style-src 'self' 'unsafe-inline'; ...` (`tauri/tauri.conf.json`), so a local
  `tokens.css` link is allowed. Do not change the CSP.
- `tokens.css` declares everything in `:root,html[data-theme="dark"]{...}`; tokens you need there: `--bg`, `--surface`,
  `--border`, `--text-primary`, `--text-secondary`, `--selection`, `--on-selection`, `--error`.
- Pattern to copy for a tools script: `tools/gen-live-fixtures.mjs` (plain Node ESM, no dependencies, no package.json).
- There is no browser available to you. Say in your report that the rendered page is unchecked.

## Scope
- In scope (Files:)
  - `tools/check-tokens.mjs` (new)
  - `tools/check-tokens.test.mjs` (new)
  - `tauri/ui/connect.css`
  - `tauri/ui/index.html`
  - `.github/workflows/ci.yml`
  - `tasks/agent-t1b-connect-tokens.md`
- Out of scope - do NOT touch: `tauri/ui/tokens.css`, `tauri/ui/tokens.lock.json`, `tauri/ui/connect.js`, `tauri/src/**`,
  `tauri/tauri.conf.json` (CSP), `Cargo.*`, any existing CI job, `.gitattributes` (T9 owns it).

### 1. `tools/check-tokens.mjs`
Plain Node 22 ESM, no dependencies. Export the functions below (so the test can call them) and run the CLI only when
executed directly (`import.meta.url === pathToFileURL(process.argv[1]).href`).
- `sha256Hex(buffer)` -> lowercase hex.
- `checkLocal({ dir })` -> `{ ok, expected, actual }`: SHA-256 of `<dir>/tokens.css` bytes vs `sha256` in
  `<dir>/tokens.lock.json`.
- `checkUpstream({ dir, fetchText, ref = 'main' })` -> `{ ok, local, upstream }`: fetch
  `https://raw.githubusercontent.com/mindtalk69/agent2mind/${ref}/public/tokens.css` with the injected
  `fetchText(url)` (default: global `fetch`, retry 3 times, waiting 1 s then 2 s; a non-200 or network error is an
  error, never a pass) and compare the SHA-256 of its bytes with that of the local copy.
- `update({ dir, sha, fetchText })`: fetch the file at commit `sha` (must match `/^[0-9a-f]{40}$/`), write it to
  `<dir>/tokens.css` byte for byte, and rewrite `<dir>/tokens.lock.json` with the same four keys, 2-space JSON, trailing
  newline.
- CLI (`<dir>` is `tauri/ui` relative to the repo root, found from `import.meta.url`, not from the working directory):
  - no flags: offline `checkLocal`.
  - `--upstream`: `checkUpstream` against `main` (also runs `checkLocal` first).
  - `--update <40-hex-sha>`: `update`.
  - Exit codes: `0` ok; `1` drift (print which check failed, both hashes, the lock's upstream commit, and the exact
    resync command `node tools/check-tokens.mjs --update <sha of agent2mind main>`); `2` usage error or network failure
    (print the reason). Output goes to stdout/stderr as plain text; never print file contents.

### 2. `tools/check-tokens.test.mjs`
`node:test` + `node:assert/strict`, no dependencies, no network (inject `fetchText`). It must cover:
- the real committed pair passes `checkLocal`;
- a copy of the directory in a temp dir with one byte changed fails `checkLocal` (exit code 1 through the CLI too);
- `checkUpstream` passes when the injected text equals the local copy, fails (not throws) when it differs, and reports an
  error (not a pass) when `fetchText` rejects or returns a non-OK result;
- `update` writes a byte-identical copy and a lock whose `sha256` matches, and rejects a sha that is not 40 hex chars;
- connect page guards, reading the real files:
  - `tauri/ui/index.html` links `tokens.css` before `connect.css`;
  - `tauri/ui/connect.css` contains no hex colour and no `rgb(`/`rgba(`/`hsl(` literal;
  - every `var(--name)` used in `connect.css` is declared in `tauri/ui/tokens.css`'s dark root;
  - contrast, computed with the WCAG relative-luminance formula from the dark-root values, is at least 4.5:1 for
    `--text-primary` on `--surface`, `--text-secondary` on `--surface`, `--text-primary` on `--bg`, `--on-selection` on
    `--selection`, and `--error` on `--surface` (these are the pairs `connect.css` uses after step 3; adjust the list
    to the pairs you actually use, and keep every text/background pair you use in it).

### 3. `tauri/ui/connect.css` and `tauri/ui/index.html`
Add `<link rel="stylesheet" href="tokens.css">` before the `connect.css` link. In `connect.css` replace each hardcoded
colour with a token and keep layout, sizes, spacing and structure exactly as they are:
| was | use |
|---|---|
| `#0a0f16` (page, input background) | `var(--bg)` |
| `#111a26` (card) | `var(--surface)` |
| `#223049` (borders) | `var(--border)` |
| `#dbe6f7` (text, focus outline on the button) | `var(--text-primary)` |
| `#8394ab` (secondary text) | `var(--text-secondary)` |
| `#4d8dff` (focus outline, border-color on focus, `accent-color`, primary button background) | `var(--selection)` |
| `#fff` (primary button text) | `var(--on-selection)` (white on the cyan fails contrast) |
| `#ff8a8a` (error) | `var(--error)` |
Borders stay `1px`. Add no new tokens, no fonts, no animation.

### 4. `.github/workflows/ci.yml`
Add one job `tokens` on `ubuntu-latest`: `actions/checkout@v4`, `actions/setup-node@v4` with `node-version: 22`, then three
steps: `node --test tools/`, `node tools/check-tokens.mjs`, `node tools/check-tokens.mjs --upstream`. Do not change any
other job. The `--upstream` step intentionally fails CI when agent2mind changes `tokens.css` and this copy is stale.

## Acceptance criteria
- [ ] `node --test tools/` passes (all the tests above).
- [ ] `node tools/check-tokens.mjs` exits 0 on the committed pair.
- [ ] Mutation check, reported with the exit codes: change one byte of `tauri/ui/tokens.css` in a scratch copy of the repo
      (not your branch) and the offline check exits 1; restore it.
- [ ] `grep -nE '#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(' tauri/ui/connect.css` prints nothing.
- [ ] `node tools/check-tokens.mjs --upstream` exits 0 if your sandbox has network access to raw.githubusercontent.com;
      if it has none, say so in your report and do not fake it (the injected-fetch tests still run).
- [ ] The diff touches only the files listed under Files:.
- [ ] `cargo fmt --check` and `cargo test --workspace` are unaffected (you do not need to run them; you changed no Rust).

## How to verify
```bash
node --test tools/
node tools/check-tokens.mjs; echo "exit=$?"
node tools/check-tokens.mjs --upstream; echo "exit=$?"
grep -nE '#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(' tauri/ui/connect.css; echo "grep-exit=$? (1 means nothing found)"
git diff --stat origin/HEAD... 2>/dev/null || git diff --stat main...
```

## Classification and review
- Required capabilities: edit CSS/HTML/YAML, write Node tests. Tools: shell. Permissions: none.
- Complexity and ambiguity: low to moderate. The design is fixed above.
- Incorrect-result impact: low. A wrong colour mapping or a broken drift check does not touch the dashboard or any
  credential; a drift check that passes when it should fail would hide a stale copy.
- Review depth: moderate. Independent reviewer: a different agent than the implementer, separate session and task.
- Base: branch `agent/claude/t1b-base` (main plus the vendored copy and lock).
- Head or immutable artifact: fill at review handoff.

## Review evidence
- Base: `agent/claude/t1b-base` (main plus vendored tokens.css + lock). Head: `agent/muse/t1b-connect-tokens`.
- Implementer: `muse` (this session). Reviewer: pending — needs a different agent, separate session and task.
- `node --test "tools/**/*.test.mjs"`: 14/14 pass (exit 0). Covers checkLocal on the
  committed pair, 1-byte mutation (function + CLI exit 1), checkUpstream pass/fail/reject/non-OK,
  update round-trip + sha validation, index.html link order, no-hex/no-rgb in connect.css,
  token-declaration coverage, and WCAG >= 4.5:1 on all six text/background pairs.
- `node tools/check-tokens.mjs`: exit 0 on the committed pair.
- `node tools/check-tokens.mjs --upstream`: exit 0 against live agent2mind main (sandbox had
  network access; vendored copy is current as of this run).
- Mutation check: 1 byte changed in a /tmp scratch copy of the repo (branch untouched) ->
  offline check exits 1 (both hashes, lock commit, resync command printed); scratch removed.
- `grep -nE '#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(' tauri/ui/connect.css`: no output (exit 1).
- Diff touches only: `tools/check-tokens.mjs`, `tools/check-tokens.test.mjs`,
  `tauri/ui/connect.css`, `tauri/ui/index.html`, `.github/workflows/ci.yml`,
  `tasks/agent-t1b-connect-tokens.md`. No Rust changed; cargo unaffected (not run).
- Deviation from §4, documented in ci.yml: the first tokens step runs
  `node --test "tools/**/*.test.mjs"` instead of `node --test tools/`, because the bare
  directory form exits 1 on the Node 22 line in this environment (22.23.3 and 22.23.4 both
  execute the directory as a file; reproduced in an empty scratch project, so it is not
  repo-specific). File and quoted-glob forms pass. The glob is quoted so node, not the
  shell, expands it on every runner.
- Rendered page unchecked: no browser was available, as the brief anticipates.
