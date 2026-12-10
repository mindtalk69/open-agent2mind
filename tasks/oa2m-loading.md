# Task: oa2m-loading — show "loading data" while the first /api/state is pending

## Goal
Operator report: after the app connects, the status already says "Live" but every view shows empty text ("No projects yet.", "No agents", counts 0) for ~10 s (up to
~45 s on a loaded server) until `/api/state` (~590 KB) arrives. Users cannot tell "waiting" from "nothing there". Make the wait visible: a loading indicator in the status bar
and skeleton/loading states instead of empty-state text in the views that depend on `/api/state`.

## Context
- Files: `app/src/state.rs` (AppState, `connect`, feed apply loop ~L860-1000, `state_updates` L268), `app/src/views/mod.rs` (status bar ~L575, `connection_label`),
  `app/src/views/architecture.rs` (empty text `No projects yet.`), `app/src/views/projects.rs` (~L383 `No projects`), `app/src/views/fleet.rs` (~L596 `No agents`),
  `app/src/views/dashboard.rs` (`empty("No agents")` L261, `No notices`, `No recent dispatches`), plus tests.
- Pattern to copy: `app/src/views/assessments.rs` L350-366 (`ConnectionStatus::Connecting` → `Skeleton` rows, `Role::Status`, `aria_label("Loading …")`, `test_support()` id).
- Skills to load: `gpui-kit`, `gpui-kit-design-guides` (read both SKILL.md first; list them in your report).
- Interface (exact):
  - `AppState` gets a private `state_loaded: bool`; `pub fn is_loading(&self) -> bool` = `!self.state_loaded && !matches!(self.status, ConnectionStatus::Offline | ConnectionStatus::AuthFailed)`.
  - `state_loaded` is `false` after `connect()` resets state, and becomes `true` when the first `/api/state` document is applied (`FeedUpdate::Document(Route::State, _)` or the fleet update derived
    from it — pick the one applied for every successful state response; notify only on the false→true change).
  - Default/test/sample-constructed `AppState` (status Offline) is therefore NOT loading; existing tests must stay green unchanged.
  - A failed `/api/state` leaves `is_loading()` true (feed retries every 15 s); do not add timers or new error states.
- UI behaviour (colours only from `cx.theme()`, no raw hex):
  1. Status bar (`views/mod.rs`): while `is_loading()`, show next to the connection label a `Spinner` (small) and text `Loading data…` in muted foreground; id `data-loading`, `Role::Status`,
     `aria_label("Loading data")`. Not shown otherwise.
  2. Architecture, Projects, Fleet, Dashboard: where the view would render its empty-state because the data it needs is empty, render instead, when `is_loading()`, a skeleton block
     (3 `Skeleton` rows like assessments) with id `<view>-loading` (`architecture-loading`, `projects-loading`, `fleet-loading`, `dashboard-loading`), `Role::Status`, `aria_label("Loading <view>")`.
     When not loading the existing empty states are unchanged. Dashboard: only the fleet/timeline "No agents" empty is replaced; leave the other sections alone.
  3. Offline / AuthFailed behaviour unchanged.

## Scope
- In scope: the files named in Context and their tests (`app/tests/*` for state and each view; add tests to existing suites, new file only if no suitable suite exists).
- Out of scope — do NOT touch: `app/src/architecture.rs`, `model.rs`, client/transport crates, other views (live, plans, assessments, coordination), request timeouts, polling intervals.

## Acceptance criteria
- [ ] State tests: not loading by default and when Offline/AuthFailed; loading after `connect()` while Connecting/Live with no state yet; not loading after the first state document is applied; connect() again resets to loading.
- [ ] View/status-bar tests: `data-loading` present only while loading; each of the four views shows its `*-loading` id when loading with empty data and its normal empty text when not loading.
- [ ] Existing tests unchanged and green; clippy and fmt pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/state.rs, app/src/views/mod.rs, app/src/views/architecture.rs, app/src/views/projects.rs, app/src/views/fleet.rs, app/src/views/dashboard.rs, app/tests/*
- No new dependencies. Match existing style; no unrelated refactors.
- Ambiguity: choose the simplest option and note it at the end of your output.
