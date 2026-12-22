# Task: a2m-dispatch recipe table and bash launcher (plan T1)

Type: core

## Goal
Fill the stub modules `recipes` and `launch` of `crates/a2m-dispatch` so the Rust dispatcher can start any
agent exactly the way the bash `agent-dispatch` does today: same argv per agent, same flag defaults, same
`env.sh`, same timeout behaviour. This is Task 1 of `docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md`.
Task 2 (run lifecycle) and Task 5 (WSL launcher) build on these interfaces.

## Context
- Read first: the plan's Global Constraints, Review Focus 1–2 and Task 1; the merged Task 0 code in
  `crates/a2m-dispatch/src/{env,duration,error}.rs`.
- Behaviour reference: `crates/a2m-dispatch/reference/agent-dispatch.sh`, functions `need`, `die`,
  `run_template`, `run_agent` (lines 29–31 and 56–105) and the `timeout -k 30s` call in `cmd_run`.
- Test style to follow: `crates/a2m-dispatch/tests/types.rs` (`tempfile`, `Env` built directly).
- Skills to load: none.
- Facts the agent can't infer:
  - The agent command line is **bash text**, not Rust argv: the worker shell sources `env.sh`, which defines
    `*_FLAGS`, `A2M_RUN_<ID>` templates and an optional function `a2m_agent_env`, and the flags must be
    word-split by bash exactly as today. The same script later runs inside WSL (Task 5), so keep everything
    the agent sees inside the script.
  - The prompt is read from the file `.agent-prompt` in the current directory (Task 2 writes it), never
    passed on a command line or interpolated into script text: `PROMPT=$(cat .agent-prompt)`.
    Note `$(cat …)` strips trailing newlines; that matches today's `"$prompt"` behaviour and is fine.
  - `worker_script(agent)` takes the agent id as `$1` at run time (`bash -c <script> _ <agent>`).
  - Order inside the script, matching the reference: source `${AGENT2MIND_STATE:-$HOME/.config/agent2mind}/env.sh`
    if it exists → `set -euo pipefail` → define `die`, `need`, `run_template` (copy bodies from the reference)
    → `PROMPT=$(cat .agent-prompt)` → `declare -F a2m_agent_env >/dev/null && a2m_agent_env "$1"` →
    the recipe for that agent.
  - Recipe bodies are the reference `case` arms copied verbatim with `"$prompt"` → `"$PROMPT"` (agy:
    `$(printf %q "$PROMPT")`). Keep every `</dev/null`, every `${X_FLAGS:-default}` vs appended-flags form,
    goose's `AZURE_OPENAI_ENDPOINT="${AZURE_OPENAI_ENDPOINT%/openai/v1}"`, and the template arm
    (`set -f`, `need "${tpl%% *}"`, `$tpl ${!fv:-} "$PROMPT" </dev/null`).
  - Drop the reference's line 3 (`export PATH=/home/mlk/...`); `env.sh` owns PATH now.
  - Exit codes: `timeout` returns 124 when it fires and 137 when it had to `-k` kill; `run` returns the
    child's exit code unchanged, or 137 when the outer watchdog kills it.

## Scope
- In scope (exact interfaces, all `pub`):
  - `src/recipes.rs`: `pub const KNOWN_AGENTS: &[&str]` = `["codex","opencode","pi","dsh","agy","muse","grok","claude","codebuddy","hermes","goose","kimi","cline","qwen","copilot","aider"]`
    (the reference has 16 arms; the plan's "17" was a miscount); `pub fn recipe(agent: &str) -> &'static str`
    (template arm for any other id); `pub fn worker_script(agent: &str) -> String`;
    `pub fn probe_script(agent: &str) -> String` (sources env.sh, exits 0 iff `agent` is in `KNOWN_AGENTS`
    or `run_template "$1"` prints non-empty; called as `bash -c <script> _ <agent>`).
  - `src/launch.rs`: `pub trait Launcher { fn run(&self, worktree: &Path, script: &str, args: &[String], timeout: Option<Duration>, log: &Path) -> io::Result<i32>; }`
    and `pub struct LocalBash;` implementing it: command `timeout -k 30s <secs>s bash -c <script> _ <args..>`
    (plain `bash -c …` when `timeout` is `None`), cwd = `worktree`, stdin null, stdout and stderr appended to
    `log` (create if missing), plus an outer watchdog thread that kills the child and returns 137 if it is
    still alive at timeout + 60 s. Unix only (`#[cfg(unix)]` on the impl is fine).
  - `tests/launch.rs` (`#![cfg(unix)]`) and `tests/fixtures/fake-agent` (executable bash: writes each argv
    element NUL-terminated to `$FAKE_OUT`, then `stdin=closed` or `stdin=open` (test `[ -t 0 ]` is not
    enough; use `read -t 0` or check `/proc/self/fd/0` → `/dev/null`) and the value of `$FAKE_ENV_PROBE`'s
    named variable to `$FAKE_OUT.env`; exits `${FAKE_EXIT:-0}`; if `FAKE_SLEEP` is set: `trap '' TERM; sleep "$FAKE_SLEEP"`).
- Out of scope — do NOT touch: `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, any other `src/` module,
  `reference/`, `templates/`, other crates.

## Acceptance criteria
- [ ] `tests/launch.rs` passes with these tests (each in a temp dir; PATH = a temp bin dir holding `fake-agent`
      symlinked under each agent's binary name, then the system PATH; `AGENT2MIND_STATE` = temp dir with an
      `env.sh` written by the test; `.agent-prompt` written by the test):
  - `argv_per_agent`: for all 16 agents, argv seen by the fake with `*_FLAGS` unset equals the reference
    default (e.g. codex → `["exec","--approve-for-me",P]`, opencode → `["run","-m","opencode/deepseek-v4.1-flash-free",P]`,
    pi → `["-p",P]`, cline → `["-y",P]`, qwen → `["-p",P,"--permission-mode","bypass_permissions"]`,
    copilot → `["-s","-p",P,"--yolo"]`, aider → `["--yes-always","--no-auto-commits","--no-pretty","--no-stream","--message",P]`);
    with `CODEX_FLAGS="--model x"` in env.sh codex gets `["exec","--model","x",P]`; with `CLINE_FLAGS="--model m"`
    cline gets `["-y","--model","m",P]`. agy is checked through `script` (skip agy if `script` is missing, with a printed note).
  - `prompt_verbatim`: `.agent-prompt` = `a "b" 'c' $HOME \`id\` 100% \\n ünï` + `\n` + `second line` arrives as one argv element equal to the file minus its trailing newline.
  - `stdin_closed`: grok, kimi, cline, copilot, qwen, aider and a template agent see stdin closed.
  - `goose_trims_openai_v1`: env.sh exports `AZURE_OPENAI_ENDPOINT=https://h/openai/v1`; the fake sees `https://h`.
  - `template_agent`: env.sh `export A2M_RUN_OMP="omp"`, `export OMP_FLAGS="-p --auto-approve"` → argv `["-p","--auto-approve",P]`;
    `probe_script("omp")` exits 0; `probe_script("nosuch")` exits non-zero; `probe_script("codex")` exits 0.
  - `a2m_agent_env_called_with_agent_id`: env.sh defines `a2m_agent_env(){ export SEEN_ID="$1"; }`; the fake sees `SEEN_ID=codex`.
  - `timeout_kills_stubborn_agent`: `FAKE_SLEEP=600`, timeout 1 s → `run` returns 124 or 137 within 40 s.
  - `exit_code_passes_through`: `FAKE_EXIT=3` → 3. `log_appended`: two runs append both outputs to the same log.
- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` pass.

## How to verify
```bash
cargo test -p a2m-dispatch --test launch -- --nocapture
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
Crates are in the local cargo cache; add `--offline` if the sandbox has no network.

## Constraints
- Files: crates/a2m-dispatch/src/recipes.rs, crates/a2m-dispatch/src/launch.rs, crates/a2m-dispatch/tests/launch.rs, crates/a2m-dispatch/tests/fixtures/fake-agent
- No new dependencies (use `std::process`, `std::thread`; the crate already has `tempfile` for tests).
- Don't change the interface names or signatures above or Task 0's types; if one cannot work, stop and say why.
- Never put the prompt or any environment value into the script text or argv.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.

<!-- Orchestrator only: agent=codex branch=agent/codex/a2m-dispatch-t1 base=mindtalk69/agent-claude-vscode-plugin -->
