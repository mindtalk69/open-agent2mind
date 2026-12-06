//! Live feed: `GET /api/live/stream` (SSE) and `GET /api/live/state` (polling twin).
//! Source: agent2mind `src/live-state.mjs` (`LIFECYCLE`, `taskBase`, `publicSnapshot`, `collectOnce`,
//! `heartbeatMessage`) and `src/server.mjs:578-639`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Extra;

/// The live-feed schema version these types match (`SCHEMA_VERSION`).
pub const SCHEMA_VERSION: u32 = 1;

/// Task lifecycle (`LIFECYCLE` keys). An unrecognised value maps to `Unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lifecycle {
    Queued,
    VerifyingAssignment,
    Dispatching,
    Running,
    Waiting,
    Blocked,
    Verifying,
    AwaitingReview,
    AwaitingOrchestrator,
    AwaitingHuman,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
    #[serde(other)]
    Unknown,
}

impl Lifecycle {
    /// `TERMINAL` in live-state.mjs.
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
    /// Sort rank (`LIFECYCLE[x].rank`): 1 queued … 5 waiting/review, 8 unknown, 9 terminal.
    pub fn rank(self) -> u8 {
        match self {
            Self::Queued => 1,
            Self::VerifyingAssignment => 2,
            Self::Dispatching => 3,
            Self::Running => 4,
            Self::Unknown => 8,
            Self::Completed | Self::Failed | Self::Cancelled => 9,
            _ => 5,
        }
    }
    /// `REVIEW_STATES` in live-state.mjs.
    pub fn is_review(self) -> bool {
        matches!(
            self,
            Self::AwaitingReview | Self::AwaitingOrchestrator | Self::AwaitingHuman
        )
    }
}

/// Feed connection state. The feed starts `connecting`, becomes `reconnecting` after one failed read,
/// and `disconnected` after three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Connecting,
    Connected,
    Reconnecting,
    Disconnected,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    pub state: ConnectionState,
    #[serde(default)]
    pub detail: String,
    pub at: Option<String>,
    pub since: Option<String>,
}

/// One task record (`taskBase`). Timestamps are ISO-8601 strings as sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub source_kind: String,
    pub project: Option<String>,
    pub project_scope: Option<String>,
    pub run_id: Option<String>,
    pub worktree: Option<String>,
    pub agent: Option<String>,
    pub label: String,
    pub task_type: Option<String>,
    pub category: Option<String>,
    pub lifecycle: Lifecycle,
    /// Panel bucket (`LIFECYCLE[x].panel`), e.g. `queued`, `assigned`, `running`, `waiting`.
    pub state: String,
    pub stage_label: String,
    pub stage_tone: String,
    pub active: bool,
    pub terminal: bool,
    pub accepted: bool,
    /// `none` or `pending` (live-state.mjs:157, 207, 314).
    pub verification: String,
    pub review: TaskReview,
    pub attempt: u32,
    pub attempt_id: String,
    #[serde(default)]
    pub attempts: Vec<Value>,
    pub assigned_at: Option<String>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub exit: Option<i64>,
    pub commits: Option<i64>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub uncertain: bool,
    pub updated_at: Option<String>,
    #[serde(default)]
    pub stale: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

/// Per-task review state (`deriveReviewState`, live-state.mjs:120-128). `state` is `none`,
/// `unreviewed`, `awaiting_orchestrator` or `awaiting_human`, or whatever a raw review record carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskReview {
    pub state: String,
    #[serde(default)]
    pub required: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

/// Snapshot body (`publicSnapshot`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub schema_version: u32,
    pub source: String,
    pub boot_id: String,
    pub revision: u64,
    pub seq: u64,
    pub generated_at: String,
    pub last_sync_at: Option<String>,
    pub stale: bool,
    pub connection: Connection,
    pub scope: Scope,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub agents: Vec<Value>,
    pub coordination: Option<Value>,
    #[serde(default)]
    pub gates: Vec<Value>,
    pub review: Option<Value>,
    pub counts: Option<Value>,
    /// Set when the server could not replay a `Last-Event-ID` range.
    pub missed: Option<MissedRange>,
    /// `reconnected` when the feed re-snapshots after a source recovers.
    pub reason: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scope {
    pub project: Option<String>,
    pub run_id: Option<String>,
    pub scope_kind: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissedRange {
    pub from: u64,
    pub to: u64,
    pub updates: u64,
}

/// One live-feed message: the SSE event payload, and an element of `LiveState::Patches::messages`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(
    clippy::large_enum_variant,
    reason = "Patch is the common message; serde_json `preserve_order` (pulled in by gpui-kit) enlarges it, and boxing it would add an allocation per patch and ripple through every caller"
)]
pub enum LiveMessage {
    /// Full state. Replace local state; never merge.
    Snapshot(Box<SnapshotMessage>),
    /// Changed tasks plus ids removed since the previous `seq`.
    Patch(Patch),
    Connection(ConnectionMessage),
    /// Liveness only: no `id`, and it does not mean any task progressed.
    Heartbeat(Heartbeat),
}

impl LiveMessage {
    /// The feed `seq`, which is also the SSE `id:`. A heartbeat repeats the current seq.
    pub fn seq(&self) -> u64 {
        match self {
            Self::Snapshot(m) => m.seq,
            Self::Patch(m) => m.seq,
            Self::Connection(m) => m.seq,
            Self::Heartbeat(m) => m.seq,
        }
    }
}

/// A snapshot as an SSE event. The server's first event is `{type, seq, revision, snapshot:{…, missed}}`
/// (server.mjs:623); a feed re-snapshot after recovery adds `reason: "reconnected"` and `at`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotMessage {
    pub seq: u64,
    pub revision: u64,
    pub reason: Option<String>,
    pub at: Option<String>,
    pub snapshot: Snapshot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
    pub source: String,
    pub boot_id: String,
    pub seq: u64,
    pub revision: u64,
    pub at: String,
    pub last_sync_at: Option<String>,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub agents: Vec<Value>,
    pub review: Option<Value>,
    pub counts: Option<Value>,
    /// `None`: field absent, coordination unchanged. `Some(None)`: changed to `null`. `Some(Some(v))`: changed to `v`.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub coordination: Option<Option<Value>>,
    pub connection: Connection,
}

/// Deserialize a field that is present (even as `null`) into `Some(..)`; `#[serde(default)]` covers absence.
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionMessage {
    pub source: String,
    pub boot_id: String,
    pub seq: u64,
    pub revision: u64,
    pub at: String,
    pub last_sync_at: Option<String>,
    pub connection: Connection,
    pub stale: bool,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Heartbeat {
    pub at: String,
    pub revision: u64,
    pub seq: u64,
    pub connection: Connection,
    pub last_sync_at: Option<String>,
    pub stale: bool,
}

/// `GET /api/live/state?source=&run=&since=<seq>&boot=<bootId>` (server.mjs:578-596).
/// `Patches` when the replay ring holds an unbroken run from `since+1`; otherwise `Snapshot`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LiveState {
    #[serde(rename_all = "camelCase")]
    Patches {
        source: String,
        boot_id: String,
        seq: u64,
        revision: u64,
        last_sync_at: Option<String>,
        messages: Vec<LiveMessage>,
    },
    Snapshot {
        snapshot: Box<Snapshot>,
    },
}

/// Which feed to read (`?source=`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveSource {
    Dispatch,
    Orca,
}
