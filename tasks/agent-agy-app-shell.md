# Task: T4a — gpui-kit app shell with sample data (layout prototype, ticket 08)

Plan: `oa2m-phase1` revision 1 (docs/spec/phase1-build-plan.md). PRD: docs/spec/PRD.md R1–R3, R10–R14, R17.
Ticket: docs/wayfinder/open-agent2mind/08-client-layout-prototype.md
Files: Cargo.toml, Cargo.lock, app/Cargo.toml, app/src/main.rs, app/src/sample.rs, app/src/views/mod.rs, app/src/views/live.rs, app/src/views/fleet.rs, app/src/views/plans.rs, app/samples/fleet.json, app/samples/plans.json, app/tests/shell.rs, .github/workflows/ci.yml

## Goal
A runnable desktop app, `cargo run -p app`, that shows the three Phase-1 views filled with **sample data
only** (no network). The operator runs it on a Windows desktop with a GPU and marks up the layout; that
answer closes ticket 08 and fixes the arrangement before T4–T6 build the real views. Keep it simple and
readable: it is a prototype that the real views will replace file by file.

## Context
- UI framework: **gpui-kit `=0.12.0` only** (PRD R3; it pins `gpui-pre =0.3.15`). Do not add any other
  `gpui-*` crate, do not override `gpui-pre-*` versions, no `nsh-*` crates.
  Docs: https://gpui-kit.com/docs, https://gpui-kit.com/llms-full.txt, docs.rs/gpui-kit/0.12.0. Components
  to use: `Sidebar`, `DataTable` (`TableDelegate` + `TableState`), `VirtualList`, `StatusBar`/`TitleBar`.
  Background reading: branch `research/gpui-kit-fit`, file `docs/research/gpui-kit-fit.md` (`git show
  research/gpui-kit-fit:docs/research/gpui-kit-fit.md`).
- Data types and selectors already exist; use them, do not change them:
  - `crates/a2m-api` (`Snapshot`, `LiveMessage`, `PlansResponse`, `Task`, …).
  - `crates/a2m-model`: `LiveStore::new()`, `LiveStore::apply(&LiveMessage)`, `live_rows(&LiveStore) -> Vec<&Task>`,
    `plan_rows(&PlansResponse) -> Vec<PlanRow>`.
- Live sample: `include_str!("../../crates/a2m-api/tests/fixtures/sse-initial-snapshot.json")` then
  `patch.json` from the same folder, both parsed as `LiveMessage` and applied to a `LiveStore`.
- Fleet sample (`app/samples/fleet.json`, written by you): one row per worker lane in
  `docs/agents/fleet.json` (codex, agy, dsh, pi, opencode, codebuddy, copilot, omp) with fields
  `agent, model, lane, ready (bool), busy (bool), provider (string)`; invent plausible ready/busy values.
  There is no fleet selector in `a2m-model`; define `struct FleetRow` with serde `Deserialize` in
  `app/src/sample.rs`.
- Plans sample (`app/samples/plans.json`, written by you): a `PlansResponse` body
  (`{"ok":true,"plans":[…]}`, see `crates/a2m-api/src/routes.rs` `PlanSummary`) with 3 plans in different
  states, each with 2–4 `tasks`.
- Linux build needs system packages; they are installed on mlk-server (gpui-kit 0.12.0 `cargo check` verified 2026-12-06). CI does not have them yet.

## Scope
- In scope:
  1. Workspace: add `"app"` to `members` in the root `Cargo.toml` (replace the `# app/ …` comment), and add
     `[profile.dev.package]` `opt-level = 3` entries for `gpui-pre`, `gpui-component`, `gpui-kit`, `taffy`,
     `rustybuzz` (gpui-kit installation docs recommend this for usable debug builds).
  2. `app/Cargo.toml`: package `app`, workspace edition/rust-version/license; deps `gpui-kit = "=0.12.0"`,
     `a2m-api`, `a2m-model = { path = "../crates/a2m-model" }`, `serde`, `serde_json`; dev-dep
     `gpui-kit = { version = "=0.12.0", features = ["test-support"] }`.
  3. Window: title `open-agent2mind`, initial size 1280×800. Layout:
     - left: `Sidebar` with three items — **Live runs**, **Fleet**, **Plans** — selecting one switches the
       main area;
     - main area: the selected view;
     - bottom: status bar with a connection indicator reading `Sample data · offline` and the snapshot's
       `seq` and task count.
  4. `views/live.rs`: table of `live_rows` with columns state (`stage_label`), agent, task type, label,
     elapsed (from `started_at`/`ended_at`, or `—`); below it a log pane using `VirtualList` with 500
     generated sample lines (`[00:00:01] worker: line N`).
  5. `views/fleet.rs`: a `DataTable` of `FleetRow`s (agent, model, lane, ready, busy, provider), and above it
     a read-only coordinator strip of three labels: `Claude · orchestrator`, `Hermes · dispatch`,
     `JEV · checks`.
  6. `views/plans.rs`: a list of `plan_rows`; selecting a row shows a detail pane with the plan's state
     label, revision and its tasks (id, state, agent).
  7. `app/tests/shell.rs`:
     - `samples_parse`: plain `#[test]` that every sample parses (both fixtures into a `LiveStore` with at
       least one row, fleet.json into 8 `FleetRow`s, plans.json into 3 `PlanRow`s);
     - `sidebar_switches_views`: `#[gpui_kit::test]` that opens the window, asserts the Live view is shown,
       clicks the **Fleet** sidebar item and asserts the fleet table is shown, then **Plans**. Give elements
       stable `ElementId`s (`"nav-live"`, `"nav-fleet"`, `"nav-plans"`, `"view-live"`, `"view-fleet"`,
       `"view-plans"`).
  8. `.github/workflows/ci.yml`, `linux` job only: a step `Install GPUI build deps` before
     `cargo fmt --check`, running
     `sudo apt-get update && sudo apt-get install -y --no-install-recommends pkg-config cmake clang libfontconfig-dev libwayland-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libasound2-dev libvulkan1`
     (merge it with the existing `Install lavapipe` apt step if that is simpler; keep the lavapipe steps).
- Out of scope — do NOT touch: everything under `crates/`, `docs/`, `tasks/`; the `msrv` and `windows`
  jobs; no networking, no reqwest/tokio in `app`, no DockArea (a plain sidebar + main area is enough for
  the first look), no theming work beyond gpui-kit defaults.

## Acceptance criteria
- [ ] `cargo build -p app` succeeds on mlk-server.
- [ ] `cargo test -p app` passes: `samples_parse` and `sidebar_switches_views`.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` are clean.
- [ ] `cargo test --workspace` still passes (56 existing tests).
- [ ] Only files in the `Files:` list changed.

## How to verify
```bash
cargo build -p app
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo test --workspace
```

## Constraints
- No dependencies beyond those listed. No `unsafe`.
- If a gpui-kit API in this brief does not exist in 0.12.0 under that name, use the documented 0.12.0
  equivalent and say which in your final note.
- If `sidebar_switches_views` cannot run headless on mlk-server, keep it, mark it
  `#[ignore = "needs display: <reason>"]`, and explain in your final note.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.

<!-- Orchestrator only: agent=agy branch=agent/agy/app-shell base=<set at dispatch> -->
