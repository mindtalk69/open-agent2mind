//! Task 1: recipe table and bash launcher.
//!
//! The agent command line is bash text, not Rust argv: the worker shell
//! sources `env.sh` (which defines `*_FLAGS`, `A2M_RUN_<ID>` templates and an
//! optional `a2m_agent_env` function), so flags stay word-split by bash exactly
//! like the reference `agent-dispatch.sh`. The prompt is read from the file
//! `.agent-prompt` in the worktree, never passed on a command line.

/// Agent ids with their own `case` arm in the reference `run_agent`.
/// Any other id falls through to the `A2M_RUN_<ID>` template branch.
pub const KNOWN_AGENTS: &[&str] = &[
    "codex",
    "opencode",
    "pi",
    "dsh",
    "agy",
    "muse",
    "grok",
    "claude",
    "codebuddy",
    "hermes",
    "goose",
    "kimi",
    "cline",
    "qwen",
    "copilot",
    "aider",
];

/// Template branch for unknown agent ids: word-split `A2M_RUN_<ID>` with
/// `<ID>_FLAGS` appended, stdin from `/dev/null`.
// Keep the reference's local variables and shell options inside a function.
const TEMPLATE_RECIPE: &str = r#"run_agent() {
       local agent=$1
       local tpl fv; tpl=$(run_template "$agent")
       [[ -n $tpl ]] || die "unknown agent '$agent' (no $agent) branch and no A2M_RUN_ template in env.sh)"
       fv="$(printf %s "$agent" | tr 'a-z-' 'A-Z_')_FLAGS"
       local -; set -f
       need "${tpl%% *}"; $tpl ${!fv:-} "$PROMPT" </dev/null
}
run_agent "$1""#;

pub(crate) const PRELUDE: &str = r#"[ -f "${AGENT2MIND_STATE:-$HOME/.config/agent2mind}/env.sh" ] && . "${AGENT2MIND_STATE:-$HOME/.config/agent2mind}/env.sh"
set -euo pipefail
die()  { echo "agent-dispatch: $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "'$1' not found in PATH"; }
run_template() {
  local id v
  [[ $1 =~ ^[a-z][a-z0-9_-]{1,24}$ ]] || return 0
  id=$(printf %s "$1" | tr 'a-z-' 'A-Z_'); v="A2M_RUN_$id"
  printf %s "${!v:-}"; return 0
}
"#;

/// Bash body for one agent, copied from the reference `run_agent` `case` arms
/// with `"$prompt"` replaced by `"$PROMPT"`. The caller provides `$1` (agent
/// id) and `$PROMPT` (prompt text from `.agent-prompt`).
pub fn recipe(agent: &str) -> &'static str {
    match agent {
        "codex" => r#"need codex; codex exec ${CODEX_FLAGS:---approve-for-me} "$PROMPT""#,
        "opencode" => {
            r#"need opencode; opencode run ${OPENCODE_FLAGS:--m opencode/deepseek-v4.1-flash-free} "$PROMPT""#
        }
        "pi" => r#"need pi; pi ${PI_FLAGS:-} -p "$PROMPT""#,
        "dsh" => r#"need dsh; dsh ${DSH_FLAGS:---profile headless} "$PROMPT""#,
        "agy" => {
            r#"need agy; need script; SHELL=/bin/bash script -qec "agy -p $(printf %q "$PROMPT") ${AGY_FLAGS:---dangerously-skip-permissions}" /dev/null"#
        }
        "muse" => {
            r#"need muse; muse exec ${MUSE_FLAGS:---disable-approval --trust-workspace} "$PROMPT""#
        }
        "grok" => r#"need grok; grok ${GROK_FLAGS:---always-approve} -p "$PROMPT" </dev/null"#,
        "claude" => {
            r#"need claude; claude -p ${CLAUDE_FLAGS:---permission-mode acceptEdits} "$PROMPT""#
        }
        "codebuddy" => {
            r#"need codebuddy; codebuddy -p ${CODEBUDDY_FLAGS:---dangerously-skip-permissions} "$PROMPT""#
        }
        "hermes" => r#"need hermes; hermes ${HERMES_FLAGS:-} --oneshot "$PROMPT""#,
        "goose" => {
            r#"need goose; AZURE_OPENAI_ENDPOINT="${AZURE_OPENAI_ENDPOINT%/openai/v1}" goose run ${GOOSE_FLAGS:-} -t "$PROMPT""#
        }
        "kimi" => r#"need kimi; kimi ${KIMI_FLAGS:---auto} -p "$PROMPT" </dev/null"#,
        "cline" => r#"need cline; cline -y ${CLINE_FLAGS:-} "$PROMPT" </dev/null"#,
        "copilot" => {
            r#"need copilot; copilot -s -p "$PROMPT" --yolo ${COPILOT_FLAGS:-} </dev/null"#
        }
        "qwen" => {
            r#"need qwen; qwen -p "$PROMPT" --permission-mode bypass_permissions ${QWEN_FLAGS:-} </dev/null"#
        }
        "aider" => {
            r#"need aider; aider --yes-always --no-auto-commits --no-pretty --no-stream ${AIDER_FLAGS:-} --message "$PROMPT" </dev/null"#
        }
        _ => TEMPLATE_RECIPE,
    }
}

/// Full bash text for the worker. Run as `bash -c <script> _ <agent>`, so the
/// agent id arrives as `$1`. Matches the reference order: source `env.sh` if
/// present, `set -euo pipefail`, `die`/`need`/`run_template` copied from the
/// reference, `PROMPT` from `.agent-prompt`, optional `a2m_agent_env`, recipe.
pub fn worker_script(agent: &str) -> String {
    format!(
        "{PRELUDE}\
PROMPT=$(cat .agent-prompt)
declare -F a2m_agent_env >/dev/null && a2m_agent_env \"$1\"
{}
",
        recipe(agent),
    )
}

/// Bash text that sources `env.sh` and exits 0 iff `agent` is known or its
/// `A2M_RUN_<ID>` template is non-empty. Run as `bash -c <script> _ <agent>`.
pub fn probe_script(_agent: &str) -> String {
    format!(
        "{PRELUDE}case \"$1\" in {}) exit 0 ;; esac\n[ -n \"$(run_template \"$1\")\" ]\n",
        KNOWN_AGENTS.join("|")
    )
}
