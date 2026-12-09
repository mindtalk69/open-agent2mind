# Task: oa2m-live L4c - Fleet and Dashboard from the real server

Plan: oa2m-live r1, L4 (step 2 of 3). Input: docs/spec/live-data-gaps.md sections 1.1 (Fleet) and 1.6 (Dashboard). Read-only (PRD R8).
Fields the server does not send stay `None`/empty and render an em dash (app-state-interface A1). Never invent a value.

Files: app/src/state.rs, app/tests/live_connection.rs, app/tests/state.rs, app/tests/dashboard.rs, app/tests/fleet.rs
Capabilities: Rust, tests. Impact: moderate (shared state file). Do not change crates/**, app/src/model.rs, app/src/views/**, or sample data.

## Change (live mode only; sample mode and `--sample` unchanged)
1. Fleet source. Add one more `document_feed` in `network_feed` for `Route::State` (15 s tick, same pattern as notices). Map the
   untyped `serde_json::Value` with a pure function `fleet_update(&Value) -> Option<FeedUpdate>` -> new `FeedUpdate::Fleet(Vec<FleetRow>)`.
   Do not change a2m-api. A response with `ok:false` or without `scan.agents` is ignored (keep previous rows).
   Per agent `scan.agents[i]`: agent=`id`; model=`model.value` (null/absent -> ""); lane=`lane` (else look up `strategy.agents` by id; else "");
   ready=`ready`; provider=`providers.bindings` entry whose `agent` equals id -> `provider`, else `aiProvider`, else "";
   provider_order=[binding.provider] + binding.fallback (empty when no binding); flags=first non-empty of `observedFlags`, `baseFlags` else None;
   status: id in `summary.drift` -> ModelDrift, else !ready -> NeedsSetup, else Ready; merged_7d=None; command=None (decision: not synthesized);
   busy=false here (see 2). Tolerate missing/odd keys: skip nothing, default instead of panicking.
2. Busy and Dashboard come from the live snapshot, recomputed after every applied `FeedUpdate::Message` and after `FeedUpdate::Fleet`:
   - `busy` of a fleet row = the snapshot has a task for that agent whose lifecycle is non-terminal and not review (use `Lifecycle::is_terminal`/`is_review`).
   - `Summary.running`/`queued`/`held` from `snapshot.counts.fleet`: running, queued, awaitingOrchestrator + awaitingHuman (missing key -> 0).
     `merged_today`/`reassigned` stay `None` (L4b).
   - `recent_dispatches` from `snapshot.tasks`: at = first non-null of updatedAt/startedAt/assignedAt as the existing `Task` exposes them (else ""),
     agent=`agent` or "", lane = lane of the FleetRow with that agent (else ""), work=`label`,
     result: Running->Running, Completed->Merged, AwaitingReview->Review, AwaitingOrchestrator|AwaitingHuman|Blocked->Held, Failed->Failed,
     Queued|VerifyingAssignment|Dispatching->Queued, anything else -> skip that task. Newest first, at most 20.
   Put the mapping in small pure functions in state.rs so they are unit-testable.
3. Connect resets all of this (already `*self = Self{..}`); nothing from samples may leak into live mode.

## Tests (no test deleted or weakened; use the existing fake server in app/tests/live_connection.rs, never the real server)
- fleet_update: a fixture shaped like the real `/api/state` (agent with model object, null model, drifted agent, unready agent, agent with binding+fallback,
  agent without binding) -> exact `FleetRow`s; `ok:false` and missing `scan.agents` -> None.
- Summary and dispatch mapping from a snapshot fixture: counts, held sum, lifecycle map table (one case each), lane join, skip-unknown, order, cap 20.
- live_connection: with `/api/state` and `/api/live/state` served, the entity ends with fleet rows and summary, `merged_today`/`reassigned` None, command None.
- A server that returns 500 for `/api/state` leaves fleet empty and does not break plans/notices.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
