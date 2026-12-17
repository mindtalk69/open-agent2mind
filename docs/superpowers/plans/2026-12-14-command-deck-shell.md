# Command-deck shell and Windows first-class — plan r1 (draft)

Plan id: `command-deck-shell` · Revision: 1 · Lifecycle: **authorized** (operator, 2026-12-14; scope: all of r1; agent2mind-side tasks run from this project's lanes in a separate worktree of agent2mind; nothing dispatched yet)
Date: 2026-12-14 · Owner: orchestrator (Claude) · Source: operator brief, 2026-12-14
Builds on: [Tauri shell design](../specs/2026-12-12-tauri-shell-design.md),
[Tauri shell plan](2026-12-12-tauri-shell.md).

## Decisions recorded (operator, 2026-12-14)

1. **Chrome lives in the dashboard.** The custom title bar, workspace switcher, command palette, contextual
   action bar, lane bars and tab-rail changes are built in **agent2mind `public/`**. They activate only when
   `window.__TAURI__` is present; in a browser the dashboard looks as it does today. This revises the Tauri
   design spec's non-goal "changing the web UI" for these items only.
2. **Narrow Tauri access for the server origin.** The shell grants the connected origin seven app commands
   (window ops, change server, forget saved; see the [IPC contract](../specs/2026-12-14-shell-ipc-contract.md),
   task T0, done) with `Manager::add_capability` at connect time and re-checks the caller in every command (Tauri 2.13.0 has it behind the default `dynamic-acl` feature;
   remote `urls` matching is in `tauri/src/ipc/authority.rs`). No fs, shell, or connect commands for the
   remote page. The bundled connect page keeps its current capability.
3. **Tokens:** source of truth `agent2mind/public/tokens.css` (colors, spacing, motion, 1px borders); this
   repo's connect page carries a copy and CI fails on drift.

## Facts that shape the plan

- agent2mind `public/index.html` already has the 7 tabs and a `tab-indicator`; `style.css` has ~1,675
  `var(--` uses; the existing tab, Projects and lanes markup is what gets changed, not rebuilt.
- This shell (`tauri/src/lib.rs`, 855 lines) navigates the main window to the server and builds a native menu
  (default menu plus a Server submenu). `decorations` is untouched. CI has Linux, Windows and macOS jobs
  (`.github/workflows/ci.yml`); there is no E2E and no signing.
- Tauri 2.13.0 is pinned in `tauri/Cargo.lock`. Plugin versions (window-state, single-instance, notification,
  autostart, deep-link, decorum) are **not** in the lockfile: every worker checks the current docs for the
  version it adds (Context7) and records any renamed key in the PR.
- The agent2mind repo is a separate project with its own fleet file and uncommitted changes (`git status` shows
  modified `data/*.json`, `AGENTS.md`); its tasks need that project's own briefs and worktrees.
- Windows is verified only by CI and the operator's smoke test (develop on Linux, ship for Windows; ticket 04).
  No agent here can run Windows E2E; every PR states what was and was not verified on Windows.

## Task DAG (small PRs, in the operator's order)

Lanes are proposals from `docs/agents/fleet.json` capabilities; Hermes verifies lanes, models and capacity at
dispatch. Reviewer is always a different lane than the implementer.

| # | Task | Repo | Files (allowlist) | Lane (proposed) | Depends on |
|---|---|---|---|---|---|
| T0 | **Contract (orchestrator):** IPC allowlist (`oa2m_window_*` command names, payloads), capability JSON for the server origin, `window.__OA2M__` shell API shape | here | `docs/superpowers/specs/2026-12-14-shell-ipc-contract.md` | orchestrator | none |
| T1 | Tokens: extract `tokens.css` (+ motion tokens), switch `style.css` to import it; connect page copy + drift-check script + CI step | agent2mind + here | `agent2mind: public/tokens.css, public/style.css, public/index.html`; `here: tauri/ui/tokens.css, tauri/ui/connect.css, tools/check-tokens.mjs, .github/workflows/ci.yml` | ui (muse/agy) + tests (pi) | T0 |
| T2 | Shell window layer: `decorations:false` (Win/Linux), macOS Overlay + hidden title, window commands, dynamic capability at connect, move menu items to app commands, `window-state` + `single-instance` | here | `tauri/src/lib.rs`, `tauri/src/window.rs`, `tauri/tauri.conf.json`, `tauri/capabilities/*`, `tauri/Cargo.toml` | core (codex) | T0 |
| T3 | Dashboard title bar (40px), workspace switcher, window controls, "⋯" menu, drag regions, macOS 78px inset; Windows Snap Layouts decision (decorum vs native-decorations fallback setting) | agent2mind (+ here for decorum) | `public/titlebar.js, public/titlebar.css, public/index.html` | ui | T1, T2 |
| T4 | Tab rail: sliding indicator tuned to motion tokens, mono badges, `Ctrl/⌘+1…7`; contextual action bar on Projects; lanes segmented bar | agent2mind | `public/app.js, public/style.css, public/index.html` (+ new view files) | ui | T1 |
| T5 | Command palette (`Ctrl/⌘+K`): fuzzy search over tabs, projects, agents, actions; recents. **Split in r1.3:** T5a sections, sub-sections, icons, status, recents; T5b projects, agents, actions | agent2mind | `public/palette.js, public/palette.css, public/index.html` | ui | T3, T4 |
| T6 | Motion + states + a11y pass: reduced motion, `backdrop-filter` feature detection, focus rings, loading/success/error states, table virtualization, rAF batching, 4.5:1 contrast check | agent2mind | `public/*.css, public/app.js` | ui | T4, T5 |
| T7 | Platform process layer (Rust): `which`/PATHEXT resolve, `.cmd` shim spawn, `CREATE_NO_WINDOW`, Job Object / process-group `stop_run()`, UTF-8/CRLF streams, local vs remote path types, Windows OpenSSH + agent pipe, app dirs; unit tests | here | `crates/a2m-platform/**` (new crate), `Cargo.toml` | core (codex) | none |
| T8 | Shell integration plugins: tray + run status, notification, autostart (opt-in), deep-link (optional), shortcut helper, release-build hardening (context menu, reload, devtools off) | here | `tauri/src/*.rs, tauri/Cargo.toml, tauri/capabilities/*` | core | T2, T7 |
| T9 | Packaging: NSIS + MSI, `webviewInstallMode` (bootstrapper default; offline variant), Authenticode signing hooks (secrets in CI), signed updater manifest, `.gitattributes`, Mica option behind a setting | here | `tauri/tauri.conf.json, .github/workflows/*, .gitattributes` | core | T2 |
| T10 | E2E: WebdriverIO + `tauri-driver` (Windows, Linux) smoke: launch, tabs, rows, action bar, palette, fake run start/cancel with process-tree kill; manual macOS checklist | here | `e2e/**, .github/workflows/e2e.yml` | tests (pi/omp) | T3–T7 |
| T11 | `docs/windows.md`: WebView2 differences, build + sign, manual checklist (Snap Layouts, 125/150/200% DPI, two monitors, reduced motion, high contrast, no console flash, no orphan `node.exe`) | here | `docs/windows.md` | docs (codex/muse) | all |
| R | Independent review per PR (diff, Windows claims, security of the capability change) | both | read-only | review (codebuddy/kimi, different from implementer) | each task |

Parallel waves: **W1** T0 (me) · **W2** T1, T2, T7 · **W3** T3, T4, T8, T9 · **W4** T5, T6 · **W5** T10, T11.
Serialize on shared files: T3/T4/T5/T6 all touch `public/index.html` and `style.css`, so they run one at a
time in agent2mind, or are split into separate files first (T1 reserves the files).

**Skills for workers (operator, 2026-12-17).** Any task about windows, the title bar, frameless or multi-window behaviour,
window lifecycle or window effects names the `tauri-window` skill under "Skills to load": T8, T9, T10, and the two T2
follow-ups (restore the window rectangle after a monitor is removed; the `show_connect_page` early return). The worker
reads `~/.agents/skills/tauri-window/SKILL.md` as a file when its session does not list the skill (the `codex` lane has
no copy under `~/.codex/skills`), and reports which skills it loaded. The skill is mostly pointers to the Tauri v2 window
docs, so the brief still tells the worker to check Tauri 2.13.0 through Context7 and to use the current key names.

Other Tauri tasks use the `tauri` index skill only where the task needs it, and name the matching sub-skill instead of the
index (operator, 2026-12-17: "if needed"). Mapping: T8 `tauri-app-system-tray`, `tauri-app-notification`,
`tauri-app-autostart`, `tauri-app-deep-linking`, `tauri-app-global-shortcut`, `tauri-app-plugin-permissions`,
`tauri-security`; T9 `tauri-build`, `tauri-app-updater`, `tauri-config`; T2 follow-ups `tauri-app-window-state` with
`tauri-window`; T10 `tauri-app-develop`. Browser-only work in `agent2mind` (T4 to T6) names none.

## Gates and risks

- **Security (never delegated):** T0 and the capability code in T2 are reviewed line by line by me and by a
  second reviewer; the remote origin gets window ops only, scoped to the saved server, removed on
  "Forget token" and on "Change server".
- **Windows Snap Layouts** with `decorations:false` is the largest unknown; T3 must record the decision
  (decorum works / native-decoration fallback behind a setting) with evidence from CI, then the operator's
  smoke test.
- **Signing:** certificate and secrets are the operator's to provide; T9 builds the config and CI plumbing only.
- **Reduced motion, Linux `backdrop-filter`, `:has()`/`color-mix()` on WebKitGTK/WKWebView** are checked in T6
  with feature detection, not assumed.
- **Scope check:** the brief lists plugins (autostart, deep-link, tray) not in the shell's current design;
  they are separate small PRs (T8) and the operator may drop any of them.

## Decided at authorization (operator, 2026-12-14)

- All of r1 is authorized, including T8 and T9.
- agent2mind-side tasks (T1, T3–T6) use this project's lanes, each in a fresh worktree of
  `/home/orca/projects/agent2mind` off a clean base; agent2mind's uncommitted files are never touched, and
  merges there are the operator's.

## Amendment r1.2 (2026-12-14, operator-approved)
Driven by the independent T2 reviews (reject twice; findings in `tasks/reviews/shell-window-layer-*.verdict.json`).
- **Contract** is now r1.2 (`docs/superpowers/specs/2026-12-14-shell-ipc-contract.md`): Linux transport risk accepted
  (option A) with a mandatory dashboard mitigation; navigation-bound chrome readiness; maximized clamp; full-width
  title-bar guarantee; `u64` overlap; handler-level tests.
- **T2 fix round 3:** `T2c` (codex: `window.rs`, `lib.rs`, `Cargo.toml`/`Cargo.lock` dev-feature only) and `T2d`
  (copilot: `geometry.rs`), both on base `agent/claude/t2-integration`; then a third independent review.
- **T3 acceptance criteria added:** (1) every dashboard response carries `Content-Security-Policy: frame-src 'self'; frame-ancestors 'self'` (r1.2a: not `'none'`, the Architecture tab embeds same-origin frames)
  (agent2mind server change, tested); (2) drag uses `data-oa2m-drag` and its own handlers, never
  `data-tauri-drag-region`; (3) calls `oa2m_chrome_ready` after every load; (4) the 78px macOS padding.
- **Still open for everything Windows/macOS:** CI is blocked (GitHub billing); no Windows or macOS evidence exists yet.

## T3 split (2026-12-14, operator: "T3 may continue")
T3 is split into three agent2mind tasks, stacked on T1's branch: **T3a** `public/titlebar.js` + test (mount, window controls,
drag, `oa2m_chrome_ready`, state sync, "Shell" menu items, native-title-bar fallback setting); **T3b** `public/titlebar.css` +
`public/index.html` hook + CSS test; **T3c** `src/security-headers.mjs` + `src/server.mjs` call + test (the CSP). The
Windows Snap Layouts decision (decorum vs native decorations) stays open and needs Windows evidence; T3a ships the safe
fallback (a persisted "use native title bar" setting that never draws the custom bar).

## Amendment r1.3 (2026-12-18, operator)
The operator asked for a futuristic menu that jumps to each part of the dashboard, shows each part's status, and has
well-designed icons. Decided:
- **It is T5, built in the dashboard** (decision 1 stands). The Rust shell gets nothing new for it; a system-wide hotkey that
  brings the app forward and opens the palette belongs to T8's shortcut helper.
- **T5 is split.** **T5a**: the palette with the seven sections and chosen sub-sections, one consistent outline SVG icon
  set (`public/section-icons.js`), a status dot and count on the sections that already have a signal (Dashboard and Needs
  operator from the review decisions, Projects from pending changes, Fleet from drift or low headroom), and recents. It
  only navigates. Brief: agent2mind `tasks/palette-sections-ui.md`. **T5b**: project, agent and action entries, after T5a.
- **No status endpoint.** Status is computed in the page from the numbers the tab badges already use. A server summary
  endpoint is added only if T8's tray needs section status.
- Sections without a signal today (Providers, Tooling, Architecture, Settings) show no dot; giving them status rules is a
  later decision, not part of T5a.
