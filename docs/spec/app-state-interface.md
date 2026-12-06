# App state and view contract (Phase 1)

Foundation for tasks S0, S1 and T4–T7b. Written by the orchestrator; **workers must not change it**. If a
worker needs a different shape it reports back instead of editing. Design rules: [ui-design.md](ui-design.md).

## AppState (`app/src/state.rs`, owner: S1)

A GPUI entity, the single owner of domain data. Views never touch the network.

```rust
pub enum ConnectionStatus { Connecting, Live, Reconnecting { attempt: u32 }, Polling, Offline, AuthFailed, Stale }

pub struct FleetRow { pub agent: String, pub model: String, pub lane: String,
                      pub ready: bool, pub busy: bool, pub provider: String }   // moved from sample.rs

pub struct AppState { /* private fields */ }

impl AppState {
    pub fn sample(cx: &mut Context<Self>) -> Self;            // offline: fixtures from app/samples + a2m-model
    pub fn status(&self) -> ConnectionStatus;
    pub fn last_sync_at(&self) -> Option<&str>;                // ISO string as sent
    pub fn runs(&self) -> Vec<&a2m_api::Task>;                 // a2m_model::live_rows
    pub fn run(&self, id: &str) -> Option<&a2m_api::Task>;
    pub fn fleet(&self) -> &[FleetRow];
    pub fn plans(&self) -> &[a2m_model::PlanRow];  pub fn plan(&self, id: &str) -> Option<&a2m_api::PlanSummary>;
    pub fn assessments(&self) -> &[a2m_model::AssessmentRow];
    pub fn coordination(&self) -> &[CoordinationEntry];        // id, at, summary: String
    pub fn log(&self, run_id: &str) -> &[String];              // lines received so far (append-only)
    pub fn seq(&self) -> u64;
}
pub enum StateEvent { Changed }                                // cx.emit after every coherent update
impl EventEmitter<StateEvent> for AppState {}
```

Rules: `cx.notify()` once per coherent update; keep last good data when status is `Offline`/`Stale`; `AuthFailed`
is its own state. Network work runs from a named `start(cx)` method on a background task, never from `render`; results
carry `seq` and stale ones are dropped. Token comes from config/env provisionally (PRD R9); never logged or rendered.

## View contract

Every view is `Entity<XView>` with `XView::new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self`.
It subscribes to `StateEvent::Changed` in `new` and calls `cx.notify()`. Selection is a domain id (`Option<SharedString>`),
never a row index. Each view renders its own empty, offline and error text from ui-design §4. Navigation items:
Runs, Fleet, Plans, Assessments, Coordination (ids `nav-runs`, `nav-fleet`, `nav-plans`, `nav-assessments`,
`nav-coordination`; view ids `view-runs`, … `view-coordination`).

Module map: `views/live.rs` (Runs, T4), `fleet.rs` (T5), `plans.rs` (T6a), `assessments.rs` (T6b),
`coordination.rs` (T6c), `mod.rs` (Shell, S0), `state.rs` (S1). One task owns one file.
