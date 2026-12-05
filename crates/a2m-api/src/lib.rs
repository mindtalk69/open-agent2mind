//! Wire types for agent2mind's read-only HTTP API and live feed.
//!
//! These are the shared contracts for Phase 1 (PRD §5.2). Workers build on them and do not
//! change them. Only the orchestrator changes an interface here.
//!
//! The live-feed types are pinned to agent2mind `src/live-state.mjs` (schema version 1).
//! `tests/fixtures/*.json` comes from that module via `tools/gen-live-fixtures.mjs`, and
//! `tests/live.rs` deserializes it. Every struct keeps unknown fields in `extra`, so a field the
//! server adds later does not break the client.

pub mod live;
pub mod routes;

pub use live::*;
pub use routes::*;

/// Fields this crate does not model yet, kept so they still round-trip.
pub type Extra = serde_json::Map<String, serde_json::Value>;
