# Task: oa2m-live L1 - connect the app to agent2mind (live Runs)

Plan: docs/spec/live-connection-plan.md (r1, approved). Contract: docs/spec/app-state-interface.md.
Use the installed `gpui-kit` skill. Check APIs against the sources in the Cargo registry; do not guess.

Files: app/src/state.rs, app/src/main.rs, app/Cargo.toml, Cargo.lock, app/tests/live_connection.rs
Capabilities: Rust, async, gpui-kit. Impact: moderate.

## Goal
Started normally, the app connects to the server in `config::from_env()` and shows live runs and a true
connection status. `--sample` gives today's sample data. Sample and real data are never mixed.

## Interfaces (use exactly; keep `sample` and `start` and their tests unchanged)
```rust
impl AppState {
    /// Offline, no data. `server_label` is host[:port] only.
    pub fn disconnected(server_label: String, cx: &mut Context<Self>) -> Self;
    /// Read-only network feed. Replaces any earlier feed; dropping the entity stops it.
    pub fn connect(&mut self, config: a2m_client::Config, cx: &mut Context<Self>);
}
```
- `app/src/config.rs` is done: do not edit it. Remove the `#[allow(dead_code)]` and its comment in main.rs.
- The network runs on its own `std::thread` with a current-thread Tokio runtime; results reach the entity through
  a channel read by a `cx.spawn` task held on the entity. New dependency allowed: `tokio` only
  (features rt, macros, sync, time). Keep the network code inside state.rs: integration tests include that
  file by `#[path]`, so it must not refer to `crate::config`.
- First `Client::get` of `Route::Version`: 401/403 => `AuthFailed`, no retry; other failure => `Offline`, retry
  after 5 s. `Client::new` error => `Offline`.
- Then `Client::live(LiveSource::Dispatch, None)`: messages go through `LiveStore::apply`; when it asks for a
  resync call `ResyncHandle::resync`. Map `StreamStatus` to `ConnectionStatus`. Keep last good data on any loss.
- `cx.notify()` and `StateEvent::Changed` once per coherent update, only when something changed.
- Never log, print or render the token or the full config.

## Out of scope
Plans, assessments, coordination, fleet and the run log (they stay empty). Views, a2m-* crates, config.rs.

## Acceptance
- [ ] Tests in `app/tests/live_connection.rs` against a fake server on `std::net::TcpListener` (never port 7417):
      a snapshot appears in `runs()` with status Live; 401 gives AuthFailed; unreachable gives Offline;
      data survives the server closing.
- [ ] The Shell renders every destination with `disconnected` state at 800x600 without panic.
- [ ] No test deleted, skipped or weakened.

## How to verify
```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
