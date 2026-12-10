//! Architecture command-center view-model: a port of agent2mind `public/arch-model.js` (plan
//! `oa2m-arch` revision 2, slice S1). Interface written by the orchestrator; workers implement the
//! bodies and must not change these signatures or types.
//!
//! Pure and GPUI-free, like the JS original: it turns data the client already holds (the raw
//! `/api/state` document, the live task list, the live snapshot's `coordination`) into what a panel
//! may display. It never invents progress, task names or timers.
//!
//! Port rules:
//! - Same branches, same precedence, same strings and limits as the JS function of the same name
//!   (`derive_agent` = `deriveAgent`, ...). Each fn names its JS source lines.
//! - The native client is read-only, so the JS `planState` (browser-local generate/apply/deploy
//!   state) is always absent: every branch that needs it takes its "no planState" path. A recorded
//!   plan still comes from `coordination.plan` (`deriveStage(null, coordination.plan)`).
//! - Project activity (`ARCH_UI.activity`) is not fetched: `latest` falls back to health history.
//! - Missing or malformed JSON fields read as the JS `undefined` would (absent / 0 / empty).

// The model is introduced before its view consumer (S2). `dead_code` covers items the S2 view will
// consume.
#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap, HashSet};

use a2m_api::{Lifecycle, Task};
use serde_json::Value;

/// `STATE_TONES` / `archTone`: the web palette names. S2 maps them to theme tokens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Idle,
    Cyan,
    Violet,
    Mint,
    Amber,
    Coral,
}

/// Agent card state (`STATE_LABELS` keys).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardState {
    #[default]
    Idle,
    Queued,
    Running,
    Waiting,
    Completed,
    Failed,
}

impl CardState {
    /// `STATE_LABELS`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Waiting => "Waiting",
            Self::Completed => "Completed",
            Self::Failed => "Failed",
        }
    }

    /// `STATE_TONES`.
    pub fn tone(self) -> Tone {
        match self {
            Self::Idle => Tone::Idle,
            Self::Queued => Tone::Violet,
            Self::Running => Tone::Cyan,
            Self::Waiting => Tone::Amber,
            Self::Completed => Tone::Mint,
            Self::Failed => Tone::Coral,
        }
    }
}

/// `STAGE_STEPS`: (key, label).
pub const STAGE_STEPS: [(&str, &str); 4] = [
    ("observe", "Observe"),
    ("plan", "Orchestrate"),
    ("execute", "Execute"),
    ("gate", "Gate"),
];

/// `EXCEPTION_TTL`: 8 hours.
pub const EXCEPTION_TTL_MS: i64 = 8 * 60 * 60 * 1000;

/// `short(value, n)`: collapse whitespace, trim, cut to `n` chars with a trailing `…`.
pub fn short(value: &str, n: usize) -> String {
    let mut text = String::with_capacity(value.len());
    let mut pending_space = false;
    for ch in value.chars() {
        if ch.is_whitespace() {
            pending_space = true;
        } else {
            if pending_space && !text.is_empty() {
                text.push(' ');
            }
            pending_space = false;
            text.push(ch);
        }
    }
    if text.chars().count() > n {
        let mut cut: String = text.chars().take(n.saturating_sub(1)).collect();
        cut.push('…');
        cut
    } else {
        text
    }
}

/// `resultTone` (arch-model.js:46-53).
pub fn result_tone(result: &str) -> Tone {
    let text = result.to_lowercase();
    if text.is_empty() {
        return Tone::Idle;
    }
    if text.contains("fail")
        || text.contains("error")
        || text.contains("blocked")
        || text.contains("reject")
    {
        return Tone::Coral;
    }
    if text.contains("escalat")
        || text.contains("sent back")
        || text.contains("waiting")
        || text.contains("hold")
    {
        return Tone::Amber;
    }
    if text.contains("merged")
        || text.contains("fixed")
        || text.contains("done")
        || text.contains("accept")
        || text.contains("ok")
        || text.contains("deployed")
    {
        return Tone::Mint;
    }
    Tone::Idle
}

/// `deriveStage` return value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    /// One of the `STAGE_STEPS` keys, or `blocked`.
    pub key: &'static str,
    pub label: String,
    pub tone: Tone,
    /// Index into `STAGE_STEPS` (0..=3).
    pub step: u8,
    pub active: bool,
    pub error: bool,
}

/// `deriveStage(null, recordedPlan)` (arch-model.js:55-119), `planState` always absent.
/// `recorded_plan` is `coordination.plan` (used only when its `observed` is true; reads `state`,
/// `stateLabel`, `tone`, `ageMs`). Tone strings map through [`tone_from_str`].
pub fn derive_stage(recorded_plan: Option<&Value>) -> Stage {
    let recorded = recorded_plan.filter(|plan| plan.get("observed").is_some_and(truthy));
    if let Some(plan) = recorded {
        let state = plan.get("state").and_then(Value::as_str).unwrap_or("");
        let known = match state {
            "clarifying" => "Clarifying objective",
            "planning" => "Preparing plan",
            "draft" => "Plan saved — not submitted",
            "validating" => "Validating plan",
            "decision-review" => "Decision review",
            "ready" => "Ready for execution",
            "authorized" => "Authorized for execution",
            "executing" => "Executing authorized plan",
            "verifying" => "Verifying plan results",
            "accepted" => "Plan accepted",
            "needs-revision" => "Resolving plan findings",
            "blocked" => "Plan blocked",
            "cancelled" => "Plan cancelled",
            _ => "",
        };
        let label = if known.is_empty() {
            plan.get("stateLabel")
                .and_then(Value::as_str)
                .filter(|label| !label.is_empty())
                .map(String::from)
                .unwrap_or_else(|| "Plan recorded".to_string())
        } else {
            known.to_string()
        };
        // `recorded.tone || 'violet'`; unknown web tone words read as Idle, like `archTone`.
        let tone = tone_from_str(plan.get("tone").and_then(Value::as_str).unwrap_or("violet"));
        let age = plan.get("ageMs").filter(|age| !age.is_null());
        let active = matches!(
            state,
            "clarifying"
                | "planning"
                | "validating"
                | "decision-review"
                | "executing"
                | "verifying"
        ) && finite_opt(age).is_some_and(|age| age <= 10.0 * 60.0 * 1000.0);
        return Stage {
            key: match state {
                "executing" => "execute",
                "cancelled" => "observe",
                _ => "plan",
            },
            label,
            tone,
            step: match state {
                "executing" => 2,
                "verifying" | "accepted" => 3,
                _ => 1,
            },
            active,
            error: matches!(state, "blocked" | "needs-revision"),
        };
    }
    Stage {
        key: "observe",
        label: "Observing".to_string(),
        tone: Tone::Cyan,
        step: 0,
        active: false,
        error: false,
    }
}

/// Web tone string (`idle|cyan|violet|mint|amber|coral`) to [`Tone`]; anything else is `Idle`
/// (`archTone`, app.js).
pub fn tone_from_str(tone: &str) -> Tone {
    match tone {
        "cyan" => Tone::Cyan,
        "violet" => Tone::Violet,
        "mint" => Tone::Mint,
        "amber" => Tone::Amber,
        "coral" => Tone::Coral,
        _ => Tone::Idle,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Latest {
    /// `project` or `history`; only `history` is reachable natively (no project activity).
    pub source: &'static str,
    pub date: Option<String>,
    pub text: String,
    pub result: String,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metric {
    pub label: &'static str,
    pub value: String,
    pub tone: Option<Tone>,
    /// Empty when the JS sets none.
    pub hint: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressKind {
    Complete,
    Indeterminate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub kind: ProgressKind,
    pub label: String,
}

/// `deriveAgent` return value, minus the raw/input echo fields the view never reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentCard {
    pub id: String,
    pub lane: String,
    pub model: Option<String>,
    pub provider: String,
    pub enabled: bool,
    pub ready: bool,
    pub dispatchable: bool,
    pub state: CardState,
    pub reason: String,
    pub task: String,
    pub progress: Option<Progress>,
    pub pending: bool,
    pub capacity_guess: bool,
    pub planned: bool,
    pub task_ids: Vec<String>,
    pub latest: Option<Latest>,
    /// At most 4 (`metricsFor`).
    pub metrics: Vec<Metric>,
    pub lane_seen: bool,
}

/// Inputs of one `deriveAgent` call, already looked up by id (app.js `archCards`).
/// Each `Value` is the matching object from `/api/state`, `None` when absent.
#[derive(Clone, Copy, Debug, Default)]
pub struct AgentInput<'a> {
    /// `scan.agents[]` entry.
    pub agent: Option<&'a Value>,
    /// `strategy.agents[]` entry.
    pub strategy_agent: Option<&'a Value>,
    /// `capabilities.agents[]` entry (carries `capacity`, `health`, `tasks`).
    pub capability: Option<&'a Value>,
    /// `health.agents[id]`.
    pub health: Option<&'a Value>,
    /// `{id, lane, model, seen}` lane row (see [`derive_cards`]).
    pub lane: Option<&'a Value>,
    /// Project name when the map is scoped to one project.
    pub project: Option<&'a str>,
    /// `providerOf(agent, model)`; when `None` the JS fallback `agent.provider || id` applies.
    pub provider: Option<&'a str>,
    /// Lane exists in the project map but the agent is not in the scan.
    pub missing: bool,
}

/// `deriveAgent` (arch-model.js:187-294) with `planState`, `planEntry`, `deploy`, `activity` absent.
pub fn derive_agent(input: AgentInput<'_>) -> AgentCard {
    let empty = Value::Null;
    let agent = input.agent.unwrap_or(&empty);
    let cfg = input.strategy_agent.unwrap_or(&empty);
    let cap = input.capability.filter(|cap| truthy(cap));
    let capacity = cap.and_then(|cap| get_truthy(cap, "capacity"));
    let health = input
        .health
        .filter(|health| truthy(health))
        .or_else(|| cap.and_then(|cap| get_truthy(cap, "health")));
    let lane = input.lane;

    let id = first_str(&[
        agent.get("id"),
        lane.and_then(|l| l.get("id")),
        cfg.get("id"),
    ])
    .unwrap_or_default();
    let enabled = !matches!(cfg.get("enabled"), Some(Value::Bool(false)));
    let model = first_str(&[lane.and_then(|l| l.get("model")), cfg.get("model")]).or_else(|| {
        get_truthy(agent, "model")
            .and_then(|model| model.get("value"))
            .and_then(js_str)
    });

    // Every branch below assigns the state exactly once (JS starts from `let state = 'idle'`).
    let state;
    let mut reason = String::new();
    let mut task = String::new();
    let mut progress: Option<Progress> = None;
    let mut pending = false;
    let mut capacity_guess = false;

    if input.missing {
        state = CardState::Failed;
        reason = "Not in the machine scan (fleet lane only)".to_string();
    } else if !agent.get("ready").is_some_and(truthy) {
        state = CardState::Failed;
        reason = "Agent is not ready on this host".to_string();
    } else if matches!(agent.get("dispatchable"), Some(Value::Bool(false))) {
        state = CardState::Waiting;
        reason = "Dispatcher has no branch for this agent".to_string();
    } else if !enabled {
        state = CardState::Waiting;
        reason = "Disabled in the strategy".to_string();
    } else if capacity
        .and_then(|c| c.get("tokenHeadroom"))
        .and_then(Value::as_str)
        == Some("exhausted")
    {
        state = CardState::Waiting;
        reason = "Token headroom is exhausted".to_string();
    } else if capacity.is_some_and(|c| {
        finite(c.get("activeRuns"), 0.0) > 0.0
            || c.get("status").and_then(Value::as_str) == Some("busy")
    }) {
        let runs = capacity.map_or(0.0, |c| finite(c.get("activeRuns"), 0.0));
        let fleet_wide = if input.project.is_some() {
            " · fleet-wide"
        } else {
            ""
        };
        task = if runs > 0.0 {
            let plural = if runs == 1.0 { "" } else { "s" };
            format!("Active capacity · {} run{plural}{fleet_wide}", js_num(runs))
        } else if input.project.is_some() {
            "Active capacity · fleet-wide".to_string()
        } else {
            "Active capacity".to_string()
        };
        progress = Some(Progress {
            kind: ProgressKind::Indeterminate,
            label: if input.project.is_some() {
                "Fleet-wide activity; task detail not exposed".to_string()
            } else {
                "Active; task detail not exposed".to_string()
            },
        });
        pending = true;
        capacity_guess = true;
        state = CardState::Running;
    } else if input.project.is_some() {
        // `planned` needs planState, always absent: straight to the project idle branch.
        state = CardState::Idle;
        task = if lane.and_then(|l| l.get("seen")).is_some_and(truthy) {
            "Ready · observed in this project"
        } else {
            "Ready · project lane"
        }
        .to_string();
    } else {
        state = CardState::Idle;
        task = "Ready · awaiting dispatch".to_string();
    }

    if task.is_empty() && reason.is_empty() && state == CardState::Idle {
        task = "Ready · awaiting dispatch".to_string();
    }

    let task_ids = cap
        .and_then(|c| c.get("tasks"))
        .filter(|tasks| tasks.is_array())
        .or_else(|| agent.get("tasks").filter(|tasks| tasks.is_array()))
        .and_then(Value::as_array)
        .map(|tasks| tasks.iter().map(js_any_str).collect())
        .unwrap_or_default();
    let provider = input
        .provider
        .filter(|provider| !provider.is_empty())
        .map(String::from)
        .or_else(|| get_truthy(agent, "provider").and_then(js_str))
        .unwrap_or_else(|| id.clone());

    AgentCard {
        id,
        lane: first_str(&[
            lane.and_then(|l| l.get("lane")),
            cfg.get("lane"),
            agent.get("lane"),
        ])
        .unwrap_or_else(|| "unassigned".to_string()),
        model,
        provider,
        enabled,
        ready: agent.get("ready").is_some_and(truthy),
        dispatchable: !matches!(agent.get("dispatchable"), Some(Value::Bool(false))),
        state,
        reason,
        task,
        progress,
        pending,
        capacity_guess,
        planned: false,
        task_ids,
        latest: latest_for(health),
        metrics: metrics_for(health, capacity, lane, input.project),
        lane_seen: lane.and_then(|l| l.get("seen")).is_some_and(truthy),
    }
}

/// app.js `archCards` (app.js:398-449) without a plan: fleet view (`project` None) builds one card
/// per `scan.agents`; a project view builds one per lane of that project. Project lanes come from
/// `strategy.projects[<name>]` lanes as app.js `archLaneRows` reads them (worker: read
/// app.js `archLaneRows` and port it inside this fn, keeping order). `state` is `/api/state`.
pub fn derive_cards(state: &Value, project: Option<&str>) -> Vec<AgentCard> {
    let caps = agent_map(
        state
            .get("capabilities")
            .and_then(|caps| caps.get("agents")),
    );
    let health_map = state
        .get("health")
        .and_then(|health| health.get("agents"))
        .filter(|health| truthy(health));
    let strategy_agents = state
        .get("strategy")
        .and_then(|strategy| strategy.get("agents"))
        .and_then(Value::as_array);
    let empty: Vec<Value> = Vec::new();
    let scan_agents = state
        .get("scan")
        .and_then(|scan| scan.get("agents"))
        .and_then(Value::as_array)
        .unwrap_or(&empty);

    match project {
        None => scan_agents
            .iter()
            .map(|agent| {
                let id = agent.get("id").and_then(Value::as_str).unwrap_or("");
                let cfg = strategy_agents
                    .and_then(|list| {
                        list.iter()
                            .find(|a| a.get("id").and_then(Value::as_str) == Some(id))
                    })
                    .cloned()
                    .unwrap_or_else(|| {
                        serde_json::json!({
                            "id": agent.get("id"),
                            "enabled": false,
                            "lane": agent.get("lane").and_then(js_str),
                            "model": get_truthy(agent, "model")
                                .and_then(|model| model.get("value"))
                                .and_then(js_str),
                        })
                    });
                let lane = serde_json::json!({
                    "id": id,
                    "lane": first_str(&[cfg.get("lane"), agent.get("lane")])
                        .unwrap_or_else(|| "lane".to_string()),
                    "model": first_str(&[
                        cfg.get("model"),
                        get_truthy(agent, "model").and_then(|model| model.get("value")),
                    ]),
                    "seen": false,
                });
                build_card(Some(agent), &cfg, &lane, true, None, &caps, health_map)
            })
            .collect(),
        Some(name) => {
            let roster = agent_map(state.get("scan").and_then(|scan| scan.get("agents")));
            arch_lane_rows(state, name)
                .iter()
                .map(|lane| {
                    let lane_id = lane.get("id").and_then(Value::as_str).unwrap_or("");
                    let agent = roster.get(lane_id).copied();
                    let cfg = strategy_agents
                        .and_then(|list| {
                            list.iter()
                                .find(|a| a.get("id").and_then(Value::as_str) == Some(lane_id))
                        })
                        .cloned()
                        .unwrap_or_else(|| {
                            serde_json::json!({
                                "id": lane_id,
                                "enabled": true,
                                "lane": lane.get("lane"),
                                "model": lane.get("model"),
                            })
                        });
                    build_card(
                        agent,
                        &cfg,
                        lane,
                        agent.is_some(),
                        Some(name),
                        &caps,
                        health_map,
                    )
                })
                .collect()
        }
    }
}

/// `deriveAvailability` (arch-model.js:296-304).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Availability {
    pub total: u32,
    pub idle: u32,
    pub queued: u32,
    pub running: u32,
    pub waiting: u32,
    pub completed: u32,
    pub failed: u32,
    pub ready: u32,
}

pub fn derive_availability(cards: &[AgentCard]) -> Availability {
    let mut out = Availability::default();
    for card in cards {
        out.total += 1;
        match card.state {
            CardState::Idle => out.idle += 1,
            CardState::Queued => out.queued += 1,
            CardState::Running => out.running += 1,
            CardState::Waiting => out.waiting += 1,
            CardState::Completed => out.completed += 1,
            CardState::Failed => out.failed += 1,
        }
        if card.ready && card.dispatchable && card.enabled {
            out.ready += 1;
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskAgent {
    pub id: String,
    pub ready: bool,
    pub dispatchable: bool,
    pub enabled: bool,
    pub busy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskRow {
    pub id: String,
    pub agents: Vec<TaskAgent>,
    pub available: u32,
    pub busy: u32,
}

/// `deriveTaskIndex` (arch-model.js:308-332); `capabilities` is `/api/state` `capabilities`.
pub fn derive_task_index(capabilities: Option<&Value>) -> Vec<TaskRow> {
    let empty: Vec<Value> = Vec::new();
    let agents = capabilities
        .and_then(|caps| caps.get("agents"))
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let mut tasks: BTreeMap<String, Vec<TaskAgent>> = BTreeMap::new();
    for agent in agents {
        let busy = agent
            .get("capacity")
            .and_then(|capacity| capacity.get("status"))
            .and_then(Value::as_str)
            == Some("busy");
        for raw in agent
            .get("tasks")
            .and_then(Value::as_array)
            .unwrap_or(&empty)
        {
            // `String(raw || '').trim()`: falsy entries (including 0 and NaN) vanish.
            let key = match raw {
                Value::String(text) if !text.is_empty() => text.trim().to_string(),
                Value::Number(number) => match number.as_f64() {
                    Some(n) if n != 0.0 && !n.is_nan() => js_num(n),
                    _ => continue,
                },
                _ => continue,
            };
            if key.is_empty() {
                continue;
            }
            tasks.entry(key).or_default().push(TaskAgent {
                id: agent
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                ready: agent.get("ready").is_some_and(truthy),
                dispatchable: !matches!(agent.get("dispatchable"), Some(Value::Bool(false))),
                enabled: !matches!(agent.get("enabled"), Some(Value::Bool(false))),
                busy,
            });
        }
    }
    let mut rows: Vec<TaskRow> = tasks
        .into_iter()
        .map(|(id, agents)| TaskRow {
            available: agents
                .iter()
                .filter(|a| a.ready && a.dispatchable && a.enabled && !a.busy)
                .count() as u32,
            busy: agents
                .iter()
                .filter(|a| a.ready && a.dispatchable && a.enabled && a.busy)
                .count() as u32,
            id,
            agents,
        })
        .collect();
    rows.sort_by(|a, b| {
        b.available
            .cmp(&a.available)
            .then_with(|| b.agents.len().cmp(&a.agents.len()))
            .then_with(|| a.id.cmp(&b.id))
    });
    rows
}

/// One blocker or handoff line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub tone: Tone,
    pub text: String,
    pub detail: String,
    pub agent: Option<String>,
}

/// `deriveBlockers` (arch-model.js:334-366), no planState. `project_checked` is
/// `strategy.projects[name].apply === true` (app.js `archProjectChecked`); `lane_count` is the
/// project's lane count; `drift` is `summary.drift`. At most 4.
pub fn derive_blockers(
    cards: &[AgentCard],
    project: Option<&str>,
    project_checked: bool,
    lane_count: usize,
    drift: &[String],
) -> Vec<Note> {
    let mut out: Vec<Note> = Vec::new();
    for card in cards {
        let (tone, fallback) = match card.state {
            CardState::Failed => (Tone::Coral, "failed"),
            CardState::Waiting => (Tone::Amber, "waiting"),
            _ => continue,
        };
        let reason = if card.reason.is_empty() {
            fallback
        } else {
            card.reason.as_str()
        };
        push_note(&mut out, tone, format!("{} · {reason}", card.id), "");
    }
    if let Some(name) = project {
        if !project_checked {
            push_note(
                &mut out,
                Tone::Amber,
                format!("{name} is not checked in Projects"),
                "Checking the project enables Generator and Orca deploy.",
            );
        }
        if lane_count == 0 {
            push_note(
                &mut out,
                Tone::Amber,
                format!("No lane map saved for {name}"),
                "Generate a controller layout to create the first map.",
            );
        }
    } else if !drift.is_empty() {
        push_note(
            &mut out,
            Tone::Amber,
            format!(
                "{} model drift{}",
                drift.len(),
                if drift.len() == 1 { "" } else { "s" }
            ),
            &drift.join(", "),
        );
    }
    if out.is_empty() {
        push_note(
            &mut out,
            Tone::Mint,
            "No blocking conditions observed".to_string(),
            "",
        );
    }
    out.truncate(4);
    out
}

/// `deriveHandoffs` (arch-model.js:368-406), no planState and no project activity: only the
/// fleet-view health branch can produce rows. `health` is `/api/state` `health`. At most 3.
pub fn derive_handoffs(health: Option<&Value>, project: Option<&str>) -> Vec<Note> {
    let mut out: Vec<Note> = Vec::new();
    if project.is_none()
        && let Some(map) = health
            .and_then(|health| health.get("agents"))
            .and_then(Value::as_object)
    {
        let mut rows: Vec<(&String, &Value)> = map
            .iter()
            .filter(|(_, row)| row.get("lastDate").is_some_and(truthy))
            .collect();
        rows.sort_by(|a, b| {
            let da = a.1.get("lastDate").and_then(Value::as_str).unwrap_or("");
            let db = b.1.get("lastDate").and_then(Value::as_str).unwrap_or("");
            db.cmp(da)
        });
        for (id, row) in rows.into_iter().take(2) {
            let note = row
                .get("lastNote")
                .and_then(Value::as_str)
                .filter(|note| !note.is_empty())
                .unwrap_or("last recorded result");
            out.push(Note {
                tone: Tone::Idle,
                text: format!("{id} · {}", short(note, 70)),
                detail: format!(
                    "last observed {}",
                    row.get("lastDate").and_then(Value::as_str).unwrap_or("")
                ),
                agent: Some(id.clone()),
            });
        }
    }
    out.truncate(3);
    out
}

/// `deriveObjective` (arch-model.js:408-424), no planState. `summary` is `/api/state` `summary`.
pub fn derive_objective(
    project: Option<&str>,
    project_checked: bool,
    lane_count: usize,
    summary: Option<&Value>,
) -> String {
    if let Some(name) = project {
        if !project_checked {
            return format!(
                "Review the {name} map; the project is not checked for apply or dispatch yet."
            );
        }
        if lane_count > 0 {
            let plural = if lane_count == 1 { "" } else { "s" };
            return format!(
                "Map {name}'s {lane_count} lane{plural}, then dispatch through the review gate."
            );
        }
        return format!(
            "No lane map is saved for {name}; generate a controller layout to create the first one."
        );
    }
    let empty = Value::Null;
    let summary = summary.unwrap_or(&empty);
    let ready = finite(summary.get("ready"), 0.0);
    let agents = finite(summary.get("agents"), 0.0);
    let attention = (agents - ready).max(0.0);
    format!(
        "Keep {}/{} agents dispatch-ready across {} projects; {} need attention.",
        js_num(ready),
        js_num(agents),
        js_num(finite(summary.get("projects"), 0.0)),
        js_num(attention)
    )
}

/// `summarizeRun` (arch-model.js:426-437).
pub fn summarize_run(summary: Option<&Value>, gate: Option<&Value>) -> String {
    let mut bits: Vec<String> = Vec::new();
    if let Some(summary) = summary.filter(|summary| truthy(summary)) {
        bits.push(format!(
            "{}/{} agents ready",
            js_num(finite(summary.get("ready"), 0.0)),
            js_num(finite(summary.get("agents"), 0.0))
        ));
        bits.push(format!(
            "{} dispatch records",
            js_num(finite(summary.get("dispatches"), 0.0))
        ));
        if let Some(applied) = summary.get("applied").filter(|applied| !applied.is_null()) {
            let applied = finite(Some(applied), 0.0);
            bits.push(format!(
                "{} project{} applied",
                js_num(applied),
                if applied == 1.0 { "" } else { "s" }
            ));
        }
    }
    if let Some(gate) = gate.filter(|gate| truthy(gate)) {
        let runs = finite(gate.get("runs"), 0.0);
        if runs > 0.0 {
            bits.push(format!(
                "gate {}/{} accept",
                js_num(finite(gate.get("accept"), 0.0)),
                js_num(runs)
            ));
        }
    }
    bits.join(" · ")
}

/// Execution counts for one scope: live-store.js `bucket` over tasks (live-store.js:705-743).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExecScope {
    pub total: u32,
    pub active: u32,
    pub running: u32,
    pub waiting: u32,
    pub verifying: u32,
    pub failed: u32,
    pub completed: u32,
    pub cancelled: u32,
    pub unknown: u32,
    pub awaiting_review: u32,
    pub awaiting_orchestrator: u32,
    pub awaiting_human: u32,
}

/// live-store.js `freshness` states as the native client knows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    Live,
    Stale,
    Reconnecting,
    Disconnected,
}

/// `orchestratorSummary` subset the model reads (`scope`, `fleet`, `freshness`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Execution {
    pub scope: ExecScope,
    pub fleet: ExecScope,
    pub freshness: Freshness,
    /// `freshness.lastSyncAt != null`.
    pub synced: bool,
}

/// live-store.js `countsFor` + `bucket` (live-store.js:698-754): fleet = all tasks, scope = tasks of
/// `project` (all tasks when `None`). Lifecycle buckets exactly as `bucket` counts them.
pub fn exec_counts(tasks: &[&Task], project: Option<&str>) -> (ExecScope, ExecScope) {
    fn bucket(tasks: &[&Task]) -> ExecScope {
        let mut out = ExecScope {
            total: tasks.len() as u32,
            ..ExecScope::default()
        };
        for task in tasks {
            let lifecycle = task.lifecycle;
            if is_active_lifecycle(lifecycle) {
                out.active += 1;
            }
            match lifecycle {
                Lifecycle::Running => out.running += 1,
                Lifecycle::Waiting | Lifecycle::Blocked => out.waiting += 1,
                Lifecycle::Verifying => out.verifying += 1,
                Lifecycle::Failed => out.failed += 1,
                Lifecycle::Completed => out.completed += 1,
                Lifecycle::Cancelled => out.cancelled += 1,
                Lifecycle::Unknown => out.unknown += 1,
                Lifecycle::AwaitingReview => out.awaiting_review += 1,
                Lifecycle::AwaitingOrchestrator => out.awaiting_orchestrator += 1,
                Lifecycle::AwaitingHuman => out.awaiting_human += 1,
                _ => {}
            }
        }
        out
    }
    let fleet = bucket(tasks);
    let scoped: Vec<&Task> = match project {
        None => tasks.to_vec(),
        // live-store.js `scopeTasks` with the default `project` source kind.
        Some(project) => tasks
            .iter()
            .copied()
            .filter(|task| task.project.as_deref() == Some(project))
            .collect(),
    };
    let scope = bucket(&scoped);
    (scope, fleet)
}

/// Same lifecycle-to-bucket rule `exec_counts` uses, exposed for tests and the motion layer.
pub fn is_active_lifecycle(lifecycle: Lifecycle) -> bool {
    matches!(
        lifecycle,
        Lifecycle::Queued
            | Lifecycle::VerifyingAssignment
            | Lifecycle::Dispatching
            | Lifecycle::Running
            | Lifecycle::Waiting
            | Lifecycle::Blocked
            | Lifecycle::Verifying
            | Lifecycle::AwaitingReview
            | Lifecycle::AwaitingOrchestrator
            | Lifecycle::AwaitingHuman
            | Lifecycle::Cancelling
    )
}

/// Hermes / JEV / reviewer card (`deriveHermes` / `deriveJev` / `deriveReviewer`), fields the view
/// reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleCard {
    pub role: &'static str,
    pub role_detail: &'static str,
    /// Raw state word (`idle`, `running`, `unknown`, `checking`, or the coordination record's).
    pub state: String,
    pub state_label: String,
    pub tone: Tone,
    pub active: bool,
    pub detail: String,
    pub observed: bool,
}

/// One row of Hermes' execution order (`deriveHermes` `order`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderRow {
    pub id: String,
    pub lane: String,
    pub state: CardState,
    pub planned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hermes {
    pub card: RoleCard,
    /// Always map order natively (no planState); label `Map order`.
    pub order: Vec<OrderRow>,
    /// At most 3 (`returns`).
    pub returns: Vec<Note>,
    /// At most 6 (`managedTasks`).
    pub tasks: Vec<TaskRow>,
    pub assigned_count: u32,
    pub running_count: u32,
}

/// `hasActiveWorkFor` (arch-model.js:452-459).
pub fn has_active_work(
    execution: Option<&Execution>,
    availability: &Availability,
    cards: &[AgentCard],
) -> bool {
    if execution.is_some_and(|execution| execution.scope.running > 0 || execution.scope.active > 0)
    {
        return true;
    }
    if availability.running > 0 {
        return true;
    }
    cards.iter().any(|card| card.state == CardState::Running)
}

/// `deriveHermes` (arch-model.js:461-599), no planState. `coordination` is the scoped
/// coordination object from [`coordination_for`].
pub fn derive_hermes(
    cards: &[AgentCard],
    stage: &Stage,
    task_index: &[TaskRow],
    coordination: Option<&Value>,
    execution: Option<&Execution>,
    availability: &Availability,
) -> Hermes {
    // No planState: the order is always the card ("map") order.
    let order: Vec<OrderRow> = cards
        .iter()
        .map(|card| OrderRow {
            id: card.id.clone(),
            lane: card.lane.clone(),
            state: card.state,
            planned: card.planned,
        })
        .collect();
    // No deploy results: returns come from the cards' latest recorded result.
    let mut with_latest: Vec<&AgentCard> =
        cards.iter().filter(|card| card.latest.is_some()).collect();
    with_latest.sort_by(|a, b| {
        let da = a
            .latest
            .as_ref()
            .and_then(|latest| latest.date.as_deref())
            .unwrap_or("");
        let db = b
            .latest
            .as_ref()
            .and_then(|latest| latest.date.as_deref())
            .unwrap_or("");
        db.cmp(da)
    });
    let returns: Vec<Note> = with_latest
        .into_iter()
        .take(3)
        .map(|card| {
            let latest = card.latest.as_ref().expect("filtered to cards with latest");
            Note {
                tone: latest.tone,
                text: format!(
                    "{} · {}",
                    card.id,
                    short(
                        if latest.text.is_empty() {
                            "recorded result"
                        } else {
                            latest.text.as_str()
                        },
                        100
                    )
                ),
                detail: String::new(),
                agent: None,
            }
        })
        .collect();
    let tasks: Vec<TaskRow> = task_index.iter().take(6).cloned().collect();

    let mut state = "idle".to_string();
    let mut state_label = "Ready".to_string();
    let mut tone = Tone::Idle;
    let mut detail = if cards.is_empty() {
        "No assignments in this map".to_string()
    } else {
        format!(
            "{} assignment{} in this map",
            cards.len(),
            if cards.len() == 1 { "" } else { "s" }
        )
    };
    if stage.active {
        // planState is always absent, so the label is always 'Coordinating'.
        state = "running".to_string();
        state_label = "Coordinating".to_string();
        tone = Tone::Cyan;
        detail = stage.label.clone();
    }

    // Coordination records outrank dashboard guesses. With none in this view
    // the honest answer is "Not observed", not Ready/Idle.
    let observed = coordination.is_some_and(|c| c.get("observed").is_some_and(truthy));
    if let Some(coordination) = coordination {
        let record = if observed {
            get_truthy(coordination, "hermes")
        } else {
            None
        };
        if let Some(record) = record {
            state = record
                .get("state")
                .and_then(Value::as_str)
                .filter(|state| !state.is_empty())
                .map(String::from)
                .unwrap_or_else(|| "unknown".to_string());
            state_label = record
                .get("stateLabel")
                .and_then(Value::as_str)
                .filter(|label| !label.is_empty())
                .map(String::from)
                .unwrap_or_else(|| "Unknown".to_string());
            tone = tone_from_str(record.get("tone").and_then(Value::as_str).unwrap_or("idle"));
            detail = record
                .get("detail")
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
                .map(String::from)
                .unwrap_or_else(|| "coordination exchange recorded".to_string());
        } else {
            state = "unknown".to_string();
            state_label = "Not observed".to_string();
            tone = Tone::Idle;
            // No deploy results natively, so only stage activity can be in flight.
            detail = if stage.active {
                "A dashboard control is in flight; no Hermes coordination exchange is recorded in this view."
            } else {
                "No Hermes coordination exchange is recorded in this view; record one with coordination_record."
            }
            .to_string();
        }
    }
    let coordinated_active = coordination
        .filter(|_| observed)
        .and_then(|c| c.get("hermes"))
        .and_then(|record| record.get("active"))
        .is_some_and(truthy);
    let has_active = has_active_work(execution, availability, cards);
    let base_active = if coordination.is_some() {
        coordinated_active
    } else {
        state == "running"
    };
    let active = base_active || has_active || state == "running";
    Hermes {
        card: RoleCard {
            role: "Agent Coordinator",
            role_detail: "Arranges task lanes and assignments, keeps the execution order, and receives returns for the agent-model layer.",
            state,
            state_label,
            tone,
            active,
            detail,
            // JS has no `observed` on the Hermes card; the coordination record's flag is the
            // equivalent the view can read.
            observed,
        },
        order,
        returns,
        tasks,
        assigned_count: cards.len() as u32,
        running_count: cards
            .iter()
            .filter(|card| card.state == CardState::Running)
            .count() as u32,
    }
}

/// `deriveJev` (arch-model.js:601-642).
pub fn derive_jev(
    coordination: Option<&Value>,
    execution: Option<&Execution>,
    availability: &Availability,
    cards: &[AgentCard],
) -> RoleCard {
    const ROLE: &str = "Orchestration Partner";
    const ROLE_DETAIL: &str = "Independent routing check, invoked on demand. JEV does not dispatch, supervise or approve every task.";
    let check = coordination
        .and_then(|coordination| get_truthy(coordination, "jev"))
        .filter(|check| check.get("observed").is_some_and(truthy));
    if let Some(check) = check {
        let has_active = has_active_work(execution, availability, cards);
        return RoleCard {
            role: ROLE,
            role_detail: ROLE_DETAIL,
            state: check
                .get("state")
                .and_then(Value::as_str)
                .filter(|state| !state.is_empty())
                .map(String::from)
                .unwrap_or_else(|| "unknown".to_string()),
            state_label: check
                .get("stateLabel")
                .and_then(Value::as_str)
                .filter(|label| !label.is_empty())
                .map(String::from)
                .unwrap_or_else(|| "Unknown".to_string()),
            tone: tone_from_str(check.get("tone").and_then(Value::as_str).unwrap_or("idle")),
            active: truthy(check.get("active").unwrap_or(&Value::Null)) || has_active,
            detail: check
                .get("detail")
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
                .map(String::from)
                .unwrap_or_else(|| "check recorded".to_string()),
            observed: true,
        };
    }
    RoleCard {
        role: ROLE,
        role_detail: ROLE_DETAIL,
        state: "unknown".to_string(),
        state_label: "Not observed".to_string(),
        tone: Tone::Idle,
        active: false,
        detail: if coordination.is_some() {
            "No JEV check is recorded in this view; silence is not a decision or an approval."
                .to_string()
        } else {
            "No coordination stream is connected; JEV status is unknown.".to_string()
        },
        observed: false,
    }
}

/// `deriveReviewer` (arch-model.js:647-685).
pub fn derive_reviewer(execution: Option<&Execution>) -> RoleCard {
    const ROLE: &str = "Independent verification";
    const ROLE_DETAIL: &str = "Reviews worker results before they count as done. Never dispatches.";
    let scope = execution.map(|execution| &execution.scope);
    let awaiting = scope.map_or(0, |scope| scope.awaiting_review);
    let failed = scope.map_or(0, |scope| scope.failed);
    if awaiting > 0 {
        return RoleCard {
            role: ROLE,
            role_detail: ROLE_DETAIL,
            state: "checking".to_string(),
            state_label: "Reviewing".to_string(),
            tone: Tone::Amber,
            active: true,
            detail: format!(
                "{awaiting} result{} awaiting review",
                if awaiting == 1 { "" } else { "s" }
            ),
            observed: true,
        };
    }
    RoleCard {
        role: ROLE,
        role_detail: ROLE_DETAIL,
        state: "idle".to_string(),
        state_label: if failed > 0 {
            "Attention"
        } else {
            "Standing by"
        }
        .to_string(),
        tone: if failed > 0 { Tone::Coral } else { Tone::Idle },
        active: false,
        detail: if failed > 0 {
            format!("{failed} failed — see failures before re-review")
        } else {
            "No results awaiting review".to_string()
        },
        observed: true,
    }
}

/// live-store.js `coordinationFor` (live-store.js:410-436) over the live snapshot's `coordination`.
pub fn coordination_for(coordination: Option<&Value>, project: Option<&str>) -> Option<Value> {
    let all = coordination?;
    let Some(project) = project else {
        return Some(all.clone());
    };
    let empty: Vec<Value> = Vec::new();
    // `!event.project || event.project === project` (`recent`), or the strict variant.
    let recent_for = |strict: bool| {
        Value::Array(
            all.get("recent")
                .and_then(Value::as_array)
                .unwrap_or(&empty)
                .iter()
                .filter(|event| {
                    let event_project = event.get("project").and_then(Value::as_str);
                    if strict {
                        event_project == Some(project)
                    } else {
                        event_project.is_none() || event_project == Some(project)
                    }
                })
                .cloned()
                .collect(),
        )
    };
    let mut merged = all.clone();
    let map = merged.as_object_mut();
    let Some(map) = map else {
        return Some(merged);
    };
    if !all.get("projects").is_some_and(truthy) {
        map.insert("recent".to_string(), recent_for(false));
        return Some(merged);
    }
    if let Some(record) = all
        .get("projects")
        .and_then(|projects| projects.get(project))
        .filter(|record| truthy(record))
    {
        let mut scoped = record.clone();
        if let Some(scoped_map) = scoped.as_object_mut() {
            scoped_map.insert("recent".to_string(), recent_for(false));
        }
        return Some(scoped);
    }
    // The project has no coordination record: an honest empty scope.
    map.insert("project".to_string(), Value::String(project.to_string()));
    map.insert("observed".to_string(), Value::Bool(false));
    map.insert("handoffs".to_string(), Value::Array(Vec::new()));
    map.insert(
        "notifications".to_string(),
        Value::Array(
            all.get("notifications")
                .and_then(Value::as_array)
                .unwrap_or(&empty)
                .iter()
                .filter(|event| {
                    let event_project = event.get("project").and_then(Value::as_str);
                    event_project.is_none() || event_project == Some(project)
                })
                .cloned()
                .collect(),
        ),
    );
    map.insert(
        "counts".to_string(),
        serde_json::json!({
            "handoffs": 0,
            "awaitingAck": 0,
            "checking": 0,
            "awaitingDispatchAck": 0,
            "awaitingDecision": 0,
            "results": 0,
            "notifications": 0,
            "unresolved": 0,
        }),
    );
    map.insert(
        "hermes".to_string(),
        serde_json::json!({
            "observed": false,
            "state": "unknown",
            "stateLabel": "Not observed",
            "tone": "idle",
            "active": false,
            "detail": "No coordination exchange is recorded for this project; dashboard planning is not Hermes activity.",
            "handoffId": null,
            "requires": ["instrumentation"],
        }),
    );
    map.insert(
        "jev".to_string(),
        serde_json::json!({
            "observed": false,
            "state": "unknown",
            "stateLabel": "Not observed",
            "tone": "idle",
            "active": false,
            "detail": "No JEV check is recorded for this project.",
            "check": null,
            "requires": ["instrumentation"],
        }),
    );
    map.insert(
        "collaboration".to_string(),
        serde_json::json!({
            "live": false,
            "label": "Not observed",
            "direction": "bidirectional",
        }),
    );
    map.insert("recent".to_string(), recent_for(true));
    Some(merged)
}

/// `deriveCoordination` `collaboration` + `summary` (arch-model.js:687-721).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Collaboration {
    pub live: bool,
    pub label: String,
    pub detail: String,
    /// `Hermes … · JEV … · …` line.
    pub summary: String,
}

pub fn derive_collaboration(
    coordination: Option<&Value>,
    hermes: &Hermes,
    jev: &RoleCard,
) -> Collaboration {
    let live = coordination
        .filter(|c| c.get("observed").is_some_and(truthy))
        .and_then(|c| get_truthy(c, "collaboration"))
        .and_then(|collab| collab.get("live"))
        .is_some_and(truthy);
    let label = if live {
        coordination
            .and_then(|c| get_truthy(c, "collaboration"))
            .and_then(|collab| collab.get("label"))
            .and_then(js_str)
            .unwrap_or_else(|| "no observed exchange".to_string())
    } else {
        "no observed exchange".to_string()
    };
    let detail = if live {
        coordination
            .and_then(|c| get_truthy(c, "jev"))
            .and_then(|jev| jev.get("detail"))
            .and_then(js_str)
            .unwrap_or_else(|| "A real coordination exchange is recorded.".to_string())
    } else {
        "No live Hermes–JEV exchange is recorded in this view. Sent is not the same as received."
            .to_string()
    };
    let mut bits: Vec<String> = vec![
        format!("Hermes {}", hermes.card.state_label.to_lowercase()),
        format!("JEV {}", jev.state_label.to_lowercase()),
    ];
    let handoffs = coordination
        .and_then(|c| get_truthy(c, "counts"))
        .and_then(|counts| counts.get("handoffs"));
    if handoffs.is_some_and(truthy) {
        let count = finite(handoffs, 0.0);
        bits.push(format!(
            "{} handoff{}",
            js_num(count),
            if count == 1.0 { "" } else { "s" }
        ));
    } else if hermes.assigned_count > 0 {
        bits.push(format!(
            "{} assignment{}",
            hermes.assigned_count,
            if hermes.assigned_count == 1 { "" } else { "s" }
        ));
    }
    let plan = coordination.and_then(|c| get_truthy(c, "plan"));
    if plan.is_some_and(|plan| plan.get("observed").is_some_and(truthy)) {
        let plan = plan.expect("checked above");
        let state_label = plan
            .get("stateLabel")
            .and_then(Value::as_str)
            .filter(|label| !label.is_empty())
            .or_else(|| plan.get("state").and_then(Value::as_str))
            .unwrap_or("");
        let revision = plan.get("revision").filter(|revision| !revision.is_null());
        bits.push(format!(
            "plan {state_label}{}",
            revision
                .map(|revision| format!(" r{}", js_num(finite(Some(revision), 0.0))))
                .unwrap_or_default()
        ));
    }
    Collaboration {
        live,
        label,
        detail,
        summary: bits.join(" · "),
    }
}

/// `deriveException` (arch-model.js:728-749); `assignments` is `/api/state` `assignments`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exception {
    pub active: bool,
    pub label: String,
    pub reason: Option<String>,
    pub task_id: Option<String>,
    pub at: Option<String>,
    pub closed: bool,
    pub stale: bool,
}

pub fn derive_exception(assignments: Option<&Value>, now_ms: i64) -> Exception {
    let empty: Vec<Value> = Vec::new();
    let rows = assignments.and_then(Value::as_array).unwrap_or(&empty);
    let index = rows.iter().rposition(|row| {
        row.get("type").and_then(Value::as_str) == Some("exception")
            || row.get("decision").and_then(Value::as_str) == Some("orchestrator-exception")
    });
    let Some(index) = index else {
        return Exception::default();
    };
    let record = &rows[index];
    let record_task = record.get("taskId").and_then(Value::as_str);
    let closed = rows[index + 1..].iter().any(|row| {
        row.get("type").and_then(Value::as_str) == Some("exception-closed")
            || (record_task.is_some()
                && row.get("taskId").and_then(Value::as_str) == record_task
                && row.get("status").and_then(Value::as_str) == Some("closed"))
    });
    // `Date.parse(record.at || '')`: unparseable stamps never go stale.
    let at = record
        .get("at")
        .and_then(Value::as_str)
        .and_then(parse_iso_ms);
    let now = if now_ms != 0 { now_ms } else { system_now_ms() };
    let stale = at.is_some_and(|at| now - at > EXCEPTION_TTL_MS);
    let reason = record
        .get("reason")
        .and_then(Value::as_str)
        .filter(|reason| !reason.is_empty())
        .or_else(|| {
            record
                .get("reasons")
                .and_then(Value::as_array)
                .and_then(|reasons| reasons.first())
                .and_then(Value::as_str)
                .filter(|reason| !reason.is_empty())
        })
        .map(String::from);
    Exception {
        active: !closed && !stale,
        label: record
            .get("display")
            .and_then(Value::as_str)
            .filter(|display| !display.is_empty())
            .map(String::from)
            .unwrap_or_else(|| "Orchestrator implementing — exception".to_string()),
        reason,
        task_id: record_task
            .filter(|task| !task.is_empty())
            .map(String::from),
        at: record
            .get("at")
            .and_then(Value::as_str)
            .filter(|at| !at.is_empty())
            .map(String::from),
        closed,
        stale,
    }
}

/// `deriveOverall` (arch-model.js:799-862), no planState; plus app.js `archOverall`'s
/// `Unmapped` case for a project with no cards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overall {
    pub label: String,
    pub tone: Tone,
    pub detail: String,
}

pub fn derive_overall(
    stage: &Stage,
    availability: &Availability,
    summary: Option<&Value>,
    execution: Option<&Execution>,
    coordination: Option<&Value>,
) -> Overall {
    if stage.active {
        return Overall {
            label: stage.label.clone(),
            tone: stage.tone,
            detail: "Run in progress".to_string(),
        };
    }
    if let Some(execution) = execution
        && matches!(
            execution.freshness,
            Freshness::Stale | Freshness::Reconnecting | Freshness::Disconnected
        )
    {
        if !execution.synced {
            return Overall {
                label: if execution.freshness == Freshness::Disconnected {
                    "State unknown"
                } else {
                    "Connecting…"
                }
                .to_string(),
                tone: Tone::Amber,
                // `execFresh.reason` is not carried in `Execution`; the JS fallback text is used.
                detail: "waiting for authoritative state".to_string(),
            };
        }
        return Overall {
            label: "State stale".to_string(),
            tone: Tone::Amber,
            detail: if execution.scope.total > 0 {
                format!(
                    "{} running in the last known state",
                    execution.scope.running
                )
            } else {
                "waiting for authoritative state".to_string()
            },
        };
    }
    let scope = execution.map(|execution| &execution.scope);
    let no_execution_tasks = !scope.is_some_and(|scope| scope.total > 0);
    if let Some(coordination) = coordination
        && no_execution_tasks
    {
        let hermes = get_truthy(coordination, "hermes");
        let jev = get_truthy(coordination, "jev");
        let hermes_active = hermes.and_then(|h| h.get("active")).is_some_and(truthy);
        let jev_active = jev.and_then(|j| j.get("active")).is_some_and(truthy);
        if hermes_active || jev_active {
            let detail = if jev_active {
                jev.and_then(|j| j.get("detail"))
            } else {
                hermes.and_then(|h| h.get("detail"))
            }
            .and_then(Value::as_str)
            .filter(|detail| !detail.is_empty())
            .map(String::from)
            .unwrap_or_else(|| "a recorded coordination exchange is in progress".to_string());
            return Overall {
                label: if jev_active {
                    "JEV checking"
                } else {
                    "Coordinating"
                }
                .to_string(),
                tone: Tone::Cyan,
                detail,
            };
        }
        let hermes_observed_waiting = hermes.is_some_and(|h| h.get("observed").is_some_and(truthy))
            && hermes.and_then(|h| h.get("state")).and_then(Value::as_str) == Some("waiting");
        if hermes_observed_waiting {
            let hermes = hermes.expect("checked above");
            return Overall {
                label: hermes
                    .get("stateLabel")
                    .and_then(Value::as_str)
                    .filter(|label| !label.is_empty())
                    .unwrap_or("")
                    .to_string(),
                tone: Tone::Amber,
                detail: hermes
                    .get("detail")
                    .and_then(Value::as_str)
                    .filter(|detail| !detail.is_empty())
                    .map(String::from)
                    .unwrap_or_else(|| "awaiting coordination".to_string()),
            };
        }
    }
    if let Some(scope) = scope
        && scope.total > 0
    {
        if scope.failed > 0 {
            return Overall {
                label: "Attention".to_string(),
                tone: Tone::Coral,
                detail: format!("{} failed · {} running", scope.failed, scope.running),
            };
        }
        let awaiting = scope.awaiting_review + scope.awaiting_orchestrator + scope.awaiting_human;
        if awaiting > 0 {
            return Overall {
                label: "Awaiting decision".to_string(),
                tone: Tone::Amber,
                detail: format!(
                    "{} result{} need review",
                    awaiting,
                    if awaiting == 1 { "" } else { "s" }
                ),
            };
        }
        if scope.waiting + scope.verifying > 0 {
            return Overall {
                label: "Attention".to_string(),
                tone: Tone::Amber,
                detail: format!("{} waiting or verifying", scope.waiting + scope.verifying),
            };
        }
        if scope.running > 0 {
            return Overall {
                label: "Executing".to_string(),
                tone: Tone::Cyan,
                detail: format!("{} running · {} active", scope.running, scope.active),
            };
        }
        if scope.unknown > 0 {
            return Overall {
                label: "State unknown".to_string(),
                tone: Tone::Amber,
                detail: format!(
                    "{} task{} in an unrecognised state",
                    scope.unknown,
                    if scope.unknown == 1 { "" } else { "s" }
                ),
            };
        }
        if scope.active > 0 {
            return Overall {
                label: "Executing".to_string(),
                tone: Tone::Cyan,
                detail: format!("{} active · none running yet", scope.active),
            };
        }
        return Overall {
            label: "Idle".to_string(),
            tone: Tone::Mint,
            detail: format!(
                "{} completed · {} cancelled",
                scope.completed, scope.cancelled
            ),
        };
    }
    if availability.failed > 0 {
        return Overall {
            label: "Attention".to_string(),
            tone: Tone::Coral,
            detail: format!(
                "{} failed · {} waiting",
                availability.failed, availability.waiting
            ),
        };
    }
    if availability.waiting > 0 {
        return Overall {
            label: "Attention".to_string(),
            tone: Tone::Amber,
            detail: format!("{} waiting", availability.waiting),
        };
    }
    if availability.total > 0 {
        return Overall {
            label: "Ready".to_string(),
            tone: Tone::Mint,
            detail: format!("{}/{} dispatchable", availability.ready, availability.total),
        };
    }
    let empty = Value::Null;
    let summary = summary.unwrap_or(&empty);
    Overall {
        label: "Ready".to_string(),
        tone: Tone::Mint,
        detail: format!(
            "{}/{} agents ready",
            js_num(finite(summary.get("ready"), 0.0)),
            js_num(finite(summary.get("agents"), 0.0))
        ),
    }
}

/// Everything the Architecture view draws, built once per state change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchView {
    pub title: String,
    pub subtitle: String,
    pub stage: Stage,
    pub objective: String,
    pub summary_text: String,
    pub cards: Vec<AgentCard>,
    pub availability: Availability,
    pub execution: Option<Execution>,
    /// At most 4 (`deriveOrchestrator` `tasks`).
    pub tasks: Vec<TaskRow>,
    pub hermes: Hermes,
    pub jev: RoleCard,
    pub reviewer: RoleCard,
    pub collaboration: Collaboration,
    pub blockers: Vec<Note>,
    pub handoffs: Vec<Note>,
    pub exception: Exception,
    pub overall: Overall,
    /// `stage.active || hasActiveWork`.
    pub active: bool,
}

/// What the client holds, borrowed from `AppState`.
#[derive(Clone, Copy, Debug)]
pub struct ArchInput<'a> {
    /// Raw `/api/state` document; `None` before the first one (the view shows its loading state).
    pub state: Option<&'a Value>,
    /// Live tasks (`AppState::runs`).
    pub tasks: &'a [&'a Task],
    /// Live snapshot `coordination`.
    pub coordination: Option<&'a Value>,
    /// `None` = fleet view.
    pub project: Option<&'a str>,
    /// `None` when there is no live store yet (JS `execLiveExecutionSummary` returns null).
    pub freshness: Option<(Freshness, bool)>,
    pub now_ms: i64,
}

/// app.js `buildArchModel` + `deriveOrchestrator` + `archOverall`, natively: no planState,
/// controller label and `can.*` buttons omitted (read-only client).
pub fn derive(input: ArchInput<'_>) -> ArchView {
    let empty_state = Value::Null;
    let state = input.state;
    let cards = state.map_or_else(Vec::new, |state| derive_cards(state, input.project));
    let (scope, fleet) = exec_counts(input.tasks, input.project);
    let execution = input.freshness.map(|(freshness, synced)| Execution {
        scope,
        fleet,
        freshness,
        synced,
    });
    let coordination = coordination_for(input.coordination, input.project);
    let stage = derive_stage(coordination.as_ref().and_then(|c| c.get("plan")));
    let availability = derive_availability(&cards);
    let summary = state.and_then(|state| state.get("summary"));
    let strategy_projects = state
        .and_then(|state| state.get("strategy"))
        .and_then(|strategy| strategy.get("projects"));
    let project_checked = input.project.is_some_and(|name| {
        strategy_projects
            .and_then(|projects| projects.get(name))
            .and_then(|cfg| cfg.get("apply"))
            .is_some_and(truthy)
    });
    // The JS passes `lanes: laneRows` to deriveBlockers and `lanes: visibleLanes` (one per card,
    // same count) to the objective/subtitle; one count serves both.
    let lane_count = input.project.map_or(0, |name| {
        arch_lane_rows(state.unwrap_or(&empty_state), name).len()
    });
    let drift: Vec<String> = summary
        .and_then(|summary| summary.get("drift"))
        .and_then(Value::as_array)
        .map(|drift| {
            drift
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let blockers = derive_blockers(&cards, input.project, project_checked, lane_count, &drift);
    let handoffs = derive_handoffs(state.and_then(|state| state.get("health")), input.project);
    let objective = coordination
        .as_ref()
        .and_then(|c| c.get("handoffs"))
        .and_then(Value::as_array)
        .and_then(|handoffs| handoffs.first())
        .filter(|handoff| truthy(handoff))
        .and_then(|handoff| get_truthy(handoff, "objective"))
        .and_then(js_str)
        .unwrap_or_else(|| derive_objective(input.project, project_checked, lane_count, summary));
    let summary_text = summarize_run(summary, state.and_then(|state| state.get("gate")));
    let (title, subtitle) = match input.project {
        Some(name) => {
            let stack = state
                .and_then(|state| state.get("scan"))
                .and_then(|scan| scan.get("projects"))
                .and_then(Value::as_array)
                .and_then(|projects| {
                    projects
                        .iter()
                        .find(|project| project.get("name").and_then(Value::as_str) == Some(name))
                })
                .and_then(|project| get_truthy(project, "stack"))
                .and_then(js_str)
                .unwrap_or_else(|| "project".to_string());
            let plural = if lane_count == 1 { "" } else { "s" };
            (
                name.to_string(),
                format!("{stack} · {lane_count} lane{plural} mapped"),
            )
        }
        None => (
            "Fleet coordination".to_string(),
            format!(
                "{} projects · {} agents",
                js_num(finite(summary.and_then(|s| s.get("projects")), 0.0)),
                js_num(finite(summary.and_then(|s| s.get("agents")), 0.0))
            ),
        ),
    };
    let task_index = derive_task_index(state.and_then(|state| state.get("capabilities")));
    let tasks: Vec<TaskRow> = task_index.iter().take(4).cloned().collect();
    let hermes = derive_hermes(
        &cards,
        &stage,
        &task_index,
        coordination.as_ref(),
        execution.as_ref(),
        &availability,
    );
    let jev = derive_jev(
        coordination.as_ref(),
        execution.as_ref(),
        &availability,
        &cards,
    );
    let reviewer = derive_reviewer(execution.as_ref());
    let collaboration = derive_collaboration(coordination.as_ref(), &hermes, &jev);
    let exception = derive_exception(
        state.and_then(|state| state.get("assignments")),
        input.now_ms,
    );
    let overall = derive_overall(
        &stage,
        &availability,
        summary,
        execution.as_ref(),
        coordination.as_ref(),
    );
    let active = stage.active || has_active_work(execution.as_ref(), &availability, &cards);
    ArchView {
        title,
        subtitle,
        stage,
        objective,
        summary_text,
        cards,
        availability,
        execution,
        tasks,
        hermes,
        jev,
        reviewer,
        collaboration,
        blockers,
        handoffs,
        exception,
        overall,
        active,
    }
}

/// One segment of a rounded orthogonal route (`routePath`, arch-model.js:868-900).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RouteSeg {
    Move(f32, f32),
    Line(f32, f32),
    /// Quadratic corner: control point, end point.
    Quad((f32, f32), (f32, f32)),
}

/// `routePath` as segments, same corner rule (radius clamped to half of each leg, collinear
/// points become a plain line, non-finite points dropped).
pub fn route_path(points: &[(f32, f32)], radius: f32) -> Vec<RouteSeg> {
    let pts: Vec<(f64, f64)> = points
        .iter()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .map(|(x, y)| (f64::from(*x), f64::from(*y)))
        .collect();
    if pts.is_empty() {
        return Vec::new();
    }
    if pts.len() == 1 {
        return vec![RouteSeg::Move(pts[0].0 as f32, pts[0].1 as f32)];
    }
    let r = if radius.is_finite() && radius > 0.0 {
        f64::from(radius)
    } else {
        0.0
    };
    let mut segs = Vec::with_capacity(pts.len() * 2);
    segs.push(RouteSeg::Move(pts[0].0 as f32, pts[0].1 as f32));
    for window in 1..pts.len() - 1 {
        let (p0x, p0y) = pts[window - 1];
        let (p1x, p1y) = pts[window];
        let (p2x, p2y) = pts[window + 1];
        let v1 = (p1x - p0x, p1y - p0y);
        let v2 = (p2x - p1x, p2y - p1y);
        let l1 = v1.0.hypot(v1.1);
        let l2 = v2.0.hypot(v2.1);
        if l1 == 0.0 || l2 == 0.0 {
            continue;
        }
        // A straight run needs no corner: keep the path compact.
        if (v1.0 * v2.1 - v1.1 * v2.0).abs() < 0.01 {
            segs.push(RouteSeg::Line(p1x as f32, p1y as f32));
            continue;
        }
        let rr = r.min(l1 / 2.0).min(l2 / 2.0);
        let ax = p1x - (v1.0 / l1) * rr;
        let ay = p1y - (v1.1 / l1) * rr;
        let bx = p1x + (v2.0 / l2) * rr;
        let by = p1y + (v2.1 / l2) * rr;
        segs.push(RouteSeg::Line(ax as f32, ay as f32));
        segs.push(RouteSeg::Quad(
            (p1x as f32, p1y as f32),
            (bx as f32, by as f32),
        ));
    }
    let last = pts[pts.len() - 1];
    segs.push(RouteSeg::Line(last.0 as f32, last.1 as f32));
    segs
}

/// SVG `d` string of [`route_path`], formatted exactly like the JS (`fmt`: one decimal, `0` for
/// |n| < 0.005), so the JS test expectations port verbatim.
pub fn route_path_svg(points: &[(f32, f32)], radius: f32) -> String {
    let mut d = String::new();
    for seg in route_path(points, radius) {
        match seg {
            RouteSeg::Move(x, y) => {
                d.push_str(&format!("M {} {}", fmt_num(x), fmt_num(y)));
            }
            RouteSeg::Line(x, y) => {
                d.push_str(&format!(" L {} {}", fmt_num(x), fmt_num(y)));
            }
            RouteSeg::Quad((cx, cy), (x, y)) => {
                d.push_str(&format!(
                    " Q {} {} {} {}",
                    fmt_num(cx),
                    fmt_num(cy),
                    fmt_num(x),
                    fmt_num(y)
                ));
            }
        }
    }
    d
}

/// Map arrangement constants (arch-model.js:904-906).
pub const MAP_CARD: f32 = 304.0;
pub const MAP_GAP: f32 = 24.0;
pub const MAP_PAD: f32 = 40.0;

/// `mapWorldWidth`.
pub fn map_world_width(cols: u32) -> f32 {
    (MAP_PAD + cols as f32 * MAP_CARD + cols.saturating_sub(1) as f32 * MAP_GAP).max(720.0)
}

/// `edgeScale` (arch-model.js:957).
pub fn edge_scale(scale: f32) -> f32 {
    let scale = if scale.is_finite() { scale } else { 1.0 };
    let scale = if scale == 0.0 { 1.0 } else { scale };
    (1.0 / scale).clamp(1.0, 2.0)
}

// ---- Private helpers with JavaScript semantics --------------------------------

/// JS `Number.isFinite(Number(value))`; `None` covers `undefined` (absent).
fn finite_opt(value: Option<&Value>) -> Option<f64> {
    match value {
        None => None,
        Some(Value::Null) => Some(0.0), // Number(null) === 0
        Some(Value::Bool(flag)) => Some(if *flag { 1.0 } else { 0.0 }),
        Some(Value::Number(number)) => number.as_f64().filter(|n| n.is_finite()),
        Some(Value::String(text)) => {
            // Number('') === 0 and Number(' 12 ') === 12.
            let parsed = if text.trim().is_empty() {
                Some(0.0)
            } else {
                text.trim().parse::<f64>().ok()
            };
            parsed.filter(|n| n.is_finite())
        }
        Some(_) => None,
    }
}

/// JS `finite(value, fallback)` (arch-model.js:41).
fn finite(value: Option<&Value>, fallback: f64) -> f64 {
    finite_opt(value).unwrap_or(fallback)
}

/// JS truthiness (`Boolean(v)`).
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// A truthy JSON value as the JS `String(v)` would render it (numbers keep their shape).
fn js_str(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => number.as_f64().map(js_num),
        Value::Bool(true) => Some("true".to_string()),
        _ => None,
    }
}

/// First truthy value of a JS `a || b || c` chain, read as a string.
fn first_str(values: &[Option<&Value>]) -> Option<String> {
    values
        .iter()
        .flatten()
        .find(|value| truthy(value))
        .and_then(|value| js_str(value))
}

/// JS field read `obj[key]` when the value is truthy.
fn get_truthy<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key).filter(|field| truthy(field))
}

/// JS `String(n)` for a JSON number: integral values print without a trailing `.0`.
fn js_num(n: f64) -> String {
    format!("{n}")
}

/// `String(item)` for `taskIds` entries.
fn js_any_str(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.as_f64().map_or_else(|| "NaN".to_string(), js_num),
        Value::Bool(flag) => flag.to_string(),
        Value::Null => "null".to_string(),
        _ => String::new(),
    }
}

/// `latestFor` (arch-model.js:121-144) with `activity` absent: only the health-history branch.
fn latest_for(health: Option<&Value>) -> Option<Latest> {
    let health = health.filter(|health| {
        health.get("lastDate").is_some_and(truthy) || health.get("lastNote").is_some_and(truthy)
    })?;
    Some(Latest {
        source: "history",
        date: get_truthy(health, "lastDate").and_then(js_str),
        text: short(
            health.get("lastNote").and_then(Value::as_str).unwrap_or(""),
            180,
        ),
        result: String::new(),
        tone: Tone::Idle,
    })
}

/// `metricsFor` (arch-model.js:146-173).
fn metrics_for(
    health: Option<&Value>,
    capacity: Option<&Value>,
    lane: Option<&Value>,
    project: Option<&str>,
) -> Vec<Metric> {
    let mut metrics: Vec<Metric> = Vec::new();
    if let Some(health) = health {
        let dispatches = finite(health.get("dispatches"), 0.0);
        if dispatches > 0.0 {
            metrics.push(Metric {
                label: "dispatches",
                value: js_num(dispatches),
                tone: None,
                hint: String::new(),
            });
        }
        if !matches!(health.get("score"), None | Some(Value::Null))
            && let Some(score) = finite_opt(health.get("score"))
        {
            metrics.push(Metric {
                label: "health",
                value: js_num(score),
                tone: Some(if score < 70.0 {
                    Tone::Coral
                } else if score < 85.0 {
                    Tone::Amber
                } else {
                    Tone::Mint
                }),
                hint: String::new(),
            });
        }
    }
    if let Some(capacity) = capacity {
        let runs = finite(capacity.get("activeRuns"), 0.0);
        if runs > 0.0 {
            metrics.push(Metric {
                label: "active",
                value: js_num(runs),
                tone: Some(Tone::Cyan),
                // Process/worktree evidence spans every project, so a project-map card says so.
                hint: if project.is_some() {
                    "fleet-wide active runs (machine process evidence)".to_string()
                } else {
                    String::new()
                },
            });
        }
        if let Some(headroom) = get_truthy(capacity, "tokenHeadroom") {
            let value = js_str(headroom).unwrap_or_default();
            let tone = Some(match value.as_str() {
                "exhausted" => Tone::Coral,
                "low" => Tone::Amber,
                _ => Tone::Mint,
            });
            if value != "unknown" {
                metrics.push(Metric {
                    label: "headroom",
                    value,
                    tone,
                    hint: String::new(),
                });
            }
        }
    }
    if lane.and_then(|lane| lane.get("seen")).is_some_and(truthy) {
        metrics.push(Metric {
            label: "project",
            value: "seen".to_string(),
            tone: None,
            hint: String::new(),
        });
    }
    metrics.truncate(4);
    metrics
}

/// app.js `providerOf` (app.js:2304-2325) with its `ORID` helper (app.js:239).
fn provider_of(agent_id: Option<&str>, model: &str) -> String {
    let raw = model
        .strip_prefix("openrouter/")
        .unwrap_or(model)
        .to_lowercase();
    let prefix = raw.split('/').next().unwrap_or("");
    if prefix == "qwen" || raw.contains("qwen") {
        return "qwen".to_string();
    }
    if prefix == "minimax" || raw.contains("minimax") {
        return "minimax".to_string();
    }
    if prefix == "moonshotai" || raw.contains("kimi") {
        return "kimi".to_string();
    }
    if prefix == "anthropic" || raw.contains("claude") {
        return "anthropic".to_string();
    }
    if prefix == "openai" || raw.starts_with("gpt") {
        return "openai".to_string();
    }
    if prefix == "google" || raw.contains("gemini") {
        return "gemini".to_string();
    }
    if prefix == "deepseek" || raw.contains("deepseek") {
        return "deepseek".to_string();
    }
    if prefix == "x-ai" || raw.contains("grok") {
        return "x".to_string();
    }
    if prefix == "meta-llama" || raw.contains("muse") {
        return "meta".to_string();
    }
    if raw.starts_with("opencode") || agent_id == Some("opencode") || agent_id == Some("pi") {
        return "openrouter".to_string();
    }
    match agent_id {
        Some("codex") => "openai".to_string(),
        Some("agy") => "gemini".to_string(),
        Some("dsh") => "deepseek".to_string(),
        Some("grok") => "x".to_string(),
        Some("muse") => "meta".to_string(),
        Some("kimi") => "kimi".to_string(),
        Some("minimax-code") => "minimax".to_string(),
        Some(id) if !id.is_empty() => id.to_string(),
        _ => "agent".to_string(),
    }
}

/// app.js `archCards` `build` closure (app.js:2406-2423) without a plan: computes the model, id and
/// `providerOf` the JS build does, then delegates to [`derive_agent`].
fn build_card<'a>(
    agent: Option<&'a Value>,
    cfg: &'a Value,
    lane: &'a Value,
    has_agent: bool,
    project: Option<&'a str>,
    caps: &HashMap<String, &'a Value>,
    health_map: Option<&'a Value>,
) -> AgentCard {
    let model = first_str(&[
        lane.get("model"),
        cfg.get("model"),
        agent
            .and_then(|agent| get_truthy(agent, "model"))
            .and_then(|model| model.get("value")),
    ]);
    let provider = provider_of(
        agent
            .and_then(|agent| agent.get("id"))
            .and_then(Value::as_str),
        model.as_deref().unwrap_or(""),
    );
    let id = first_str(&[
        lane.get("id"),
        cfg.get("id"),
        agent.and_then(|agent| agent.get("id")),
    ])
    .unwrap_or_default();
    derive_agent(AgentInput {
        agent,
        strategy_agent: Some(cfg),
        capability: caps.get(&id).copied(),
        health: health_map.and_then(|health| health.get(id.as_str())),
        lane: Some(lane),
        project,
        provider: Some(provider.as_str()),
        missing: !has_agent,
    })
}

/// `Map(agents.map((a) => [a.id, a]))` over a `/api/state` agents array.
fn agent_map(agents: Option<&Value>) -> HashMap<String, &Value> {
    let Some(agents) = agents.and_then(Value::as_array) else {
        return HashMap::new();
    };
    agents
        .iter()
        .filter_map(|agent| {
            agent
                .get("id")
                .and_then(Value::as_str)
                .map(|id| (id.to_string(), agent))
        })
        .collect()
}

/// app.js `archLaneRows` → `projectLaneData` (app.js:9680-9708) without a fleet manifest: the
/// strategy preview is the only source reachable from `/api/state`. Lane rows keep the JS order.
fn arch_lane_rows(state: &Value, project: &str) -> Vec<Value> {
    let cfg = state
        .get("strategy")
        .and_then(|strategy| strategy.get("projects"))
        .and_then(|projects| projects.get(project));
    let empty: Vec<Value> = Vec::new();
    let roster = agent_map(state.get("scan").and_then(|scan| scan.get("agents")));
    let strategy_agents = state
        .get("strategy")
        .and_then(|strategy| strategy.get("agents"))
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let dispatchable = |id: &str| {
        roster
            .get(id)
            .map(|agent| !matches!(agent.get("dispatchable"), Some(Value::Bool(false))))
            .unwrap_or(false)
    };
    let enabled: Vec<&Value> = strategy_agents
        .iter()
        .filter(|agent| {
            truthy(agent.get("enabled").unwrap_or(&Value::Null))
                && agent
                    .get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| roster.contains_key(id) && dispatchable(id))
        })
        .collect();
    let known: HashSet<&str> = enabled
        .iter()
        .filter_map(|agent| agent.get("id").and_then(Value::as_str))
        .collect();
    let agents_used: Vec<&str> = state
        .get("scan")
        .and_then(|scan| scan.get("projects"))
        .and_then(Value::as_array)
        .and_then(|projects| {
            projects
                .iter()
                .find(|row| row.get("name").and_then(Value::as_str) == Some(project))
        })
        .and_then(|row| row.get("agentsUsed"))
        .and_then(Value::as_array)
        .map(|used| used.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let used: Vec<&str> = agents_used
        .into_iter()
        .filter(|id| known.contains(id))
        .collect();
    let cfg_agents: Option<Vec<&str>> = cfg
        .and_then(|cfg| cfg.get("agents"))
        .and_then(Value::as_array)
        .filter(|agents| !agents.is_empty())
        .map(|agents| agents.iter().filter_map(Value::as_str).collect());
    let wanted: Vec<&str> = cfg_agents
        .clone()
        .unwrap_or_else(|| used.clone())
        .into_iter()
        .filter(|id| known.contains(id))
        .collect();
    let roster_only = wanted.is_empty() && cfg.and_then(|cfg| cfg.get("apply")).is_some_and(truthy);
    let ids: Vec<&str> = if !wanted.is_empty() {
        wanted
    } else if roster_only {
        enabled
            .iter()
            .filter_map(|agent| agent.get("id").and_then(Value::as_str))
            .collect()
    } else {
        Vec::new()
    };
    ids.into_iter()
        .map(|id| {
            let agent = strategy_agents
                .iter()
                .find(|agent| agent.get("id").and_then(Value::as_str) == Some(id));
            let override_lane = cfg
                .and_then(|cfg| cfg.get("lanes"))
                .and_then(|lanes| lanes.get(id));
            let lane = first_str(&[
                override_lane.and_then(|lane| lane.get("model")),
                agent.and_then(|agent| agent.get("model")),
            ])
            .unwrap_or_else(|| "—".to_string());
            serde_json::json!({
                "id": id,
                "lane": agent
                    .and_then(|agent| get_truthy(agent, "lane"))
                    .and_then(js_str)
                    .unwrap_or_else(|| "lane".to_string()),
                "model": lane,
                "seen": used.contains(&id),
            })
        })
        .collect()
}

fn push_note(out: &mut Vec<Note>, tone: Tone, text: String, detail: &str) {
    let clean = short(&text, 150);
    if clean.is_empty() || out.iter().any(|item| item.text == clean) {
        return;
    }
    out.push(Note {
        tone,
        text: clean,
        detail: if detail.is_empty() {
            String::new()
        } else {
            short(detail, 180)
        },
        agent: None,
    });
}

/// `Date.parse` for the ISO-8601 stamps the dashboard writes
/// (`YYYY-MM-DD[THH:MM[:SS[.fff]]][Z|±HH[:MM]]`). Bare date-times are read as UTC; anything else
/// reads as unparseable (JS `NaN`).
fn parse_iso_ms(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() < 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i64 = text.get(0..4)?.parse().ok()?;
    let month: i64 = text.get(5..7)?.parse().ok()?;
    let day: i64 = text.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (mut hour, mut minute, mut second, mut millis, mut offset_minutes) =
        (0i64, 0i64, 0i64, 0i64, 0i64);
    if bytes.len() > 10 {
        if bytes[10] != b'T' && bytes[10] != b' ' {
            return None;
        }
        let time = &text[11..];
        let time_bytes = time.as_bytes();
        if time_bytes.len() < 5 || time_bytes[2] != b':' {
            return None;
        }
        hour = time.get(0..2)?.parse().ok()?;
        minute = time.get(3..5)?.parse().ok()?;
        if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
            return None;
        }
        let mut rest = &time[5..];
        if rest.as_bytes().first() == Some(&b':') {
            second = rest.get(1..3)?.parse().ok()?;
            if !(0..=59).contains(&second) {
                return None;
            }
            rest = &rest[3..];
            if rest.as_bytes().first() == Some(&b'.') {
                let digits: usize = rest
                    .as_bytes()
                    .iter()
                    .skip(1)
                    .take_while(|byte| byte.is_ascii_digit())
                    .count();
                if digits == 0 {
                    return None;
                }
                let mut fraction: String = rest[1..1 + digits].chars().take(3).collect();
                while fraction.len() < 3 {
                    fraction.push('0');
                }
                millis = fraction.parse().ok()?;
                rest = &rest[1 + digits..];
            }
        }
        if let Some(zone) = rest.as_bytes().first() {
            match zone {
                b'Z' | b'z' => {}
                b'+' | b'-' => {
                    let sign = if *zone == b'-' { -1 } else { 1 };
                    let hours: i64 = rest.get(1..3)?.parse().ok()?;
                    let tail = &rest[3..];
                    let minutes: i64 = if tail.is_empty() {
                        0
                    } else if tail.as_bytes().first() == Some(&b':') {
                        tail.get(1..3)?.parse().ok()?
                    } else {
                        tail.get(0..2)?.parse().ok()?
                    };
                    offset_minutes = sign * (hours * 60 + minutes);
                }
                _ => return None,
            }
        }
    }
    let days = days_from_civil(year, month, day);
    Some(
        days * 86_400_000 + hour * 3_600_000 + minute * 60_000 + second * 1_000 + millis
            - offset_minutes * 60_000,
    )
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = (if year >= 0 { year } else { year - 399 }) / 400;
    let year_of_era = year - era * 400;
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// JS `fmt` (arch-model.js:874): one decimal, `0` for |n| < 0.005, `Math.round` half-up.
fn fmt_num(n: f32) -> String {
    let n = f64::from(n);
    if n.abs() < 0.005 {
        return "0".to_string();
    }
    let rounded = (n * 10.0 + 0.5).floor() / 10.0;
    format!("{rounded}")
}
