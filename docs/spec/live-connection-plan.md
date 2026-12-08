# Plan `oa2m-live` r1: connect the desktop app to agent2mind

Status: approved by the operator 2026-12-08. L0 written by the orchestrator (exception: token handling is not delegated). Read-only (PRD R8). Transport: SSH tunnel (ticket 05).

## Settings

- `A2M_URL` (default `http://127.0.0.1:7417`), `A2M_TOKEN` (optional). Environment only; the app writes neither.
- The token is never logged, rendered or put in an error message.
- No settings and server unreachable: show `Offline` with empty views. `--sample` starts the current sample data.
  Sample and real data are never mixed.

## Tasks (serial; each is gated and merged before the next)

| Id | Work | Files | Owner |
|---|---|---|---|
| L0 | Read the two settings into `a2m_client::Config`, with tests that the token does not appear in `Debug` or errors | `app/src/config.rs` (new) | orchestrator (secrets are not delegated) |
| L1 | `AppState::start`: connect, auth check (`Version` or `State` GET; 401/403 is `AuthFailed`), live feed into `LiveStore`, status line, resync | `app/src/state.rs`, `app/src/main.rs`, `app/Cargo.toml`, tests | core lane |
| L2 | Plans, assessments, coordination, notices from their routes | `app/src/state.rs`, tests | core lane |
| L3 | Check what `/api/state` and `ProjectFleet` really return against the Fleet, Providers, Projects, Tooling, Settings and Dashboard fields; list gaps | docs only | research |
| L4 | Map those screens from L3; a field the server does not send shows an em dash | `app/src/state.rs`, `app/src/model.rs`, tests | core lane |
| L5 | Run log (`RunsLog`) for the selected run | `app/src/state.rs`, tests | core lane |

Each code task has an independent review. New dependencies: `a2m-client` and `tokio` (the HTTP client needs a
Tokio runtime; GPUI's executor is not one, so the network runs on its own thread and sends results to the app).

## Verify

`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, CI green.
Tests use a local fake server, never the real one. Final check: the operator runs the app on Windows through the tunnel.

## Not in this plan

Writes, token storage beyond the environment, starting the tunnel from the app, D16 layout.
