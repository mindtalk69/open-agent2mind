use std::collections::BTreeMap;

use chrono::{Local, SecondsFormat};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Running,
    Done,
    Failed,
    Timeout,
    SetupFailed,
}

impl State {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Timeout => "timeout",
            Self::SetupFailed => "setup-failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub state: State,
    pub exit: Option<i32>,
    pub agent: String,
    pub base: String,
    pub started: String,
    pub finished: Option<String>,
    pub commits: Option<u32>,
}

impl Status {
    pub fn to_line(&self) -> String {
        let state = self.state.as_str();
        let Self {
            agent,
            base,
            started,
            ..
        } = self;
        match self.state {
            State::Running | State::SetupFailed => {
                format!("state={state} agent={agent} base={base} started={started}")
            }
            State::Done | State::Failed | State::Timeout => format!(
                "state={state} exit={} agent={agent} base={base} started={started} finished={} commits={}",
                self.exit.unwrap_or_default(),
                self.finished.as_deref().unwrap_or_default(),
                self.commits.unwrap_or_default(),
            ),
        }
    }

    pub fn parse(text: &str) -> Option<Status> {
        let fields: BTreeMap<_, _> = text
            .split_whitespace()
            .filter_map(|field| field.split_once('='))
            .collect();
        let state = match *fields.get("state")? {
            "running" => State::Running,
            "done" => State::Done,
            "failed" => State::Failed,
            "timeout" => State::Timeout,
            "setup-failed" => State::SetupFailed,
            _ => return None,
        };
        Some(Status {
            state,
            exit: fields.get("exit").and_then(|s| s.parse().ok()),
            agent: fields.get("agent").copied().unwrap_or_default().to_owned(),
            base: fields.get("base").copied().unwrap_or_default().to_owned(),
            started: fields
                .get("started")
                .copied()
                .unwrap_or_default()
                .to_owned(),
            finished: fields.get("finished").map(|s| (*s).to_owned()),
            commits: fields.get("commits").and_then(|s| s.parse().ok()),
        })
    }
}

pub fn now_is() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}
