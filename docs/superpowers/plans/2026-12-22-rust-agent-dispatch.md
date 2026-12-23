# Rust agent-dispatch and gate-push Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this project every task runs through the fleet: the orchestrator writes `tasks/<branch>.md` from the task below and submits it to Hermes; a separate reviewer task gates each one.

**Goal:** A Rust crate with two binaries, `agent-dispatch` and `gate-push`, that are drop-in replacements for today's bash scripts on Linux and run natively on Windows, launching workers inside WSL.

**Architecture:** New crate `crates/a2m-dispatch` (library + two `[[bin]]`). The Rust side owns the worktree, state files, timeouts, commits, `list`/`log`/`clean`, and the whole gate. The agent itself is started by a fixed bash snippet per agent (the recipe table), run in bash on Linux and in bash inside WSL on Windows, after sourcing the worker's `env.sh`, so per-agent flags, `A2M_RUN_<ID>` templates and `a2m_agent_env` keep their exact semantics. Node (agent2mind) keeps calling the same CLI and reading the same files; nothing in Node changes.

**Tech Stack:** Rust 2024 (workspace `rust-version = "1.100"`), `chrono`, `fd-lock`, `reqwest` (blocking, rustls), `serde_json`, `thiserror`; `tempfile` for tests. External: `git`, `bash`, coreutils `timeout`, `script` (agy only), `wsl.exe` on Windows.

**Spec:** [wayfinder ticket 33](../../wayfinder/open-agent2mind/33-agent2mind-in-vscode-without-orca.md) (decisions 1, 2, 3, 6). Behaviour reference: `/usr/local/bin/agent-dispatch` (242 lines) and `/usr/local/bin/gate-push` (122 lines) on mlk-server; copied into `crates/a2m-dispatch/reference/` (with the template in `templates/`) by the orchestrator together with the T0 brief, so workers can read them.

## Global Constraints

- Same CLI as the bash scripts: `agent-dispatch init | run <agent> <branch> <task-file> [--base ref] [--timeout dur] [--no-setup] [--bg] | list | log <branch> [lines] | clean <branch> [--force] | help`; `gate-push -C <repo> <brief> <base> <head> [--dry] [--payload] [--no-tests] [--all]`.
- Same files, byte-compatible lines: `<wt>/.agent-status`, `<wt>/.agent.log`, `<wt>/.agent-task.md`, `<wt_root>/<slug>.dispatch.log`. Node parses them (`src/runs.mjs` `parseAgentStatus`, `listRuns`).
- Same exit codes: `run` exits 0 only when state is `done`, else 1; usage/validation errors exit 1 with `agent-dispatch: <msg>` on stderr. `gate-push`: 0 accept, 1 escalate, 2 error.
- Timestamps as `date -Is`: `2026-12-22T12:01:00+07:00` (seconds, local offset).
- `wt_root` = `$AGENT_WT_ROOT` or `<parent of main checkout>/.worktrees/<main checkout name>`; slug = branch with `/` → `-`.
- State folder = `$AGENT2MIND_STATE` or `<home>/.config/agent2mind` (same rule as agent2mind `src/paths.mjs` `STATE_DIR`, home from `dirs::home_dir()`).
- Gate defaults (decision 3): key `$TYPESAFE_API_KEY`, else file `$JEV_KEY_FILE` or `<state>/jev/api-key`; log `$JEV_LOG` or `<state>/jev/gate.jsonl`; threshold `$JEV_THRESHOLD` or `0.7`; URL `https://api.typesafe.ai/v1/systemone` (`$JEV_URL` override, for tests).
- No secrets on any command line or in any worktree file.
- Out of scope (follow-up plan in agent2mind): service-user default, catalog path, generated `CLAUDE.md`/`AGENTS.md` sections (decisions 4, 5), retiring `dispatch-patch.mjs`.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` pass on the Linux and Windows CI jobs.

## Review Focus

1. **Brief text with quotes, `$`, backticks, `%`, newlines and non-ASCII** must reach the agent byte for byte: the prompt goes through a file, never through a shell-interpolated string. Test in Task 1.
2. **An agent that ignores SIGTERM** must be killed 30 s after the timeout and end as `state=timeout` (rc 124 or 137), with its commits kept. Test in Task 1.
3. **Two `run` calls at once in the same repo** must both get worktrees (git lock serialised on `<git-common-dir>/agent-dispatch.lock`, the same file bash `flock`s). Test in Task 2.
4. **Windows paths with spaces and drive letters** (`C:\Users\Ana Maria\src\x`) translate to `/mnt/c/Users/Ana Maria/src/x` and stay one argument. Test in Task 5.
5. **WSL git in a Windows-created worktree**: the worktree's `.git` file holds a Windows path, so the worker shell must get `GIT_DIR` and `GIT_WORK_TREE` in WSL form, and `git status` inside WSL must show a clean tree right after creation (CRLF: `core.autocrlf` mismatch would show every file modified). Test in Task 5 (unit) and Task 7 (on Windows).

## Task DAG

```mermaid
flowchart LR
  T0[T0 crate + types] --> T1[T1 recipes + bash launcher]
  T0 --> T4[T4 gate-push]
  T1 --> T2[T2 run lifecycle]
  T2 --> T3[T3 bg list log clean init]
  T3 --> T5[T5 WSL launcher]
  T3 --> T6[T6 Linux parity + rollout]
  T4 --> T6
  T5 --> T7[T7 Windows pass bar]
  T6 --> T7
```

Each of T0–T5 has a review task (`review-<id>`, review lane, separate session) before merge. T1 and T4 run in parallel; T5 waits for T3 because it wires the launcher into `cli.rs`. Suggested `taskType`: T0–T3, T5 `core`; T4 `core`; T6 orchestrator + operator; T7 operator (HITL).

---

### Task 0: Crate skeleton and shared types

**Files:**
- Modify: `Cargo.toml` (add `crates/a2m-dispatch` to `members`)
- Create: `crates/a2m-dispatch/Cargo.toml`, `src/lib.rs`, `src/status.rs`, `src/layout.rs`, `src/env.rs`, `src/duration.rs`, `src/error.rs`, `src/bin/agent-dispatch.rs`, `src/bin/gate-push.rs`, and one-line stub files for `recipes`, `launch`, `wsl`, `run`, `cli`, `gate/mod.rs` (later tasks fill them)
- Test: `crates/a2m-dispatch/tests/types.rs`

**Interfaces:**
- Produces:
  - `pub struct Env(pub BTreeMap<String, String>)`; `Env::from_process() -> Env`; `Env::get(&self, k: &str) -> Option<&str>` (empty string counts as unset, like `${X:-}`).
  - `pub enum State { Running, Done, Failed, Timeout, SetupFailed }` with `as_str()` = `running|done|failed|timeout|setup-failed`.
  - `pub struct Status { pub state: State, pub exit: Option<i32>, pub agent: String, pub base: String, pub started: String, pub finished: Option<String>, pub commits: Option<u32> }`; `Status::to_line(&self) -> String`; `Status::parse(text: &str) -> Option<Status>`.
  - `pub fn now_is() -> String` (date -Is format).
  - `pub struct Layout { pub main_root: PathBuf, pub common_dir: PathBuf, pub wt_root: PathBuf }`; `Layout::discover(cwd: &Path, env: &Env) -> Result<Layout, DispatchError>`; `Layout::slug(branch: &str) -> String`; `wt_path(&self, branch) -> PathBuf`; `dispatch_log(&self, branch) -> PathBuf`.
  - `pub fn state_dir(env: &Env) -> PathBuf`.
  - `pub fn parse_duration(s: &str) -> Result<Duration, DispatchError>` (integer with optional `s|m|h|d`, bare = seconds; same accepted set as coreutils `timeout` minus decimals).
  - `pub enum DispatchError` (`thiserror`), `Display` text is what follows `agent-dispatch: `.
  - `lib.rs` declares every module of later tasks as empty stubs: `pub mod recipes; pub mod launch; pub mod wsl; pub mod run; pub mod cli; pub mod gate;` so later tasks never touch `lib.rs` or `Cargo.toml`.
  - All dependencies for every task declared here: `chrono`, `fd-lock`, `reqwest` (`blocking`, `json`, `rustls-tls`, no default features), `serde`, `serde_json`, `thiserror`, `dirs`; dev: `tempfile`.

- [ ] **Step 1: Write the failing tests** in `tests/types.rs`:
  - `status_lines_match_bash`: `Status{Running,..}.to_line()` == `"state=running agent=codex base=main started=2026-12-22T12:00:00+07:00"`; the final form == `"state=done exit=0 agent=codex base=main started=S finished=F commits=1"` (key order exactly this); `SetupFailed` prints `state=setup-failed` with the running keys.
  - `status_parse_round_trips` for all three shapes, and `Status::parse("garbage") == None`.
  - `slug_replaces_slashes`: `"agent/codex/x"` → `"agent-codex-x"`.
  - `wt_root_default_and_override`: temp repo at `/tmp/a/proj` → `/tmp/a/.worktrees/proj`; with `AGENT_WT_ROOT=/w` → `/w`; called from inside a linked worktree still returns the main checkout.
  - `durations`: `"15m"`=900 s, `"45"`=45 s, `"2h"`, `"1d"`; `"1.5m"`, `""`, `"m"` are errors.
  - `state_dir_rule`: `AGENT2MIND_STATE` wins, else `<home>/.config/agent2mind`.
  - `now_is_shape`: matches `^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d\d:\d\d$`.
- [ ] **Step 2:** `cargo test -p a2m-dispatch --test types` fails (types missing).
- [ ] **Step 3:** Implement the types above. `Layout::discover` runs `git rev-parse --path-format=absolute --git-common-dir` in `cwd`; `main_root` is its parent. Both bins print usage and exit 1 for now.
- [ ] **Step 4:** `cargo test -p a2m-dispatch` passes; `cargo clippy -p a2m-dispatch --all-targets -- -D warnings` clean.
- [ ] **Step 5:** Commit `a2m-dispatch: crate skeleton, status, layout, duration`.

### Task 1: Recipe table and bash launcher

**Files:**
- Create: `crates/a2m-dispatch/src/recipes.rs`, `src/launch.rs`
- Test: `crates/a2m-dispatch/tests/launch.rs`, fixtures `tests/fixtures/fake-agent` (bash script that writes its argv, one per line, NUL-safe, and stdin's openness to `$FAKE_OUT`)

**Interfaces:**
- Consumes: `Env`, `parse_duration`, `DispatchError` (Task 0).
- Produces:
  - `pub const KNOWN_AGENTS: &[&str]` = the 17 names of the bash `case` (`codex opencode pi dsh agy muse grok claude codebuddy hermes goose kimi cline qwen copilot aider`).
  - `pub fn recipe(agent: &str) -> &'static str` — the bash body for that agent, copied from the reference `run_agent` `case` with `"$prompt"` replaced by `"$PROMPT"`; unknown agents get the template branch (`A2M_RUN_<ID>` word-split with `set -f`, `<ID>_FLAGS` appended, `</dev/null`).
  - `pub fn worker_script(agent: &str) -> String` — full bash text: source `${AGENT2MIND_STATE:-$HOME/.config/agent2mind}/env.sh` if present; `set -euo pipefail`; define `need`/`die`/`run_template` exactly as the reference; `PROMPT=$(cat .agent-prompt)`; call `a2m_agent_env "$1"` if declared; then the recipe.
  - `pub fn probe_script(agent: &str) -> String` — sources env.sh, exits 0 iff the agent is known or `run_template` returns non-empty.
  - `pub trait Launcher { fn run(&self, worktree: &Path, script: &str, args: &[String], timeout: Option<Duration>, log: &Path) -> io::Result<i32>; }`
  - `pub struct LocalBash;` implements it as `timeout -k 30s <secs>s bash -c <script> _ <args..>` (no `timeout` when `None`), cwd = worktree, stdin null, stdout+stderr appended to `log`; plus an outer watchdog at timeout + 60 s that kills the child and returns 137.

- [ ] **Step 1: Write the failing tests** (`tests/launch.rs`, each with a temp dir, `PATH` = fixtures dir first, `AGENT2MIND_STATE` = temp dir with a written `env.sh`):
  - `argv_per_agent`: for each of the 17 agents, symlink `fake-agent` as the agent's binary name and run `worker_script`; assert the recorded argv equals the bash reference's argv for (a) `*_FLAGS` unset → default flags, (b) `CODEX_FLAGS="--model x"` set in env.sh → replaces default, (c) `CLINE_FLAGS`/`QWEN_FLAGS`/`COPILOT_FLAGS`/`AIDER_FLAGS` appended after the fixed approval flags. Expected argv tables are written in the test from the reference `case` (e.g. codex unset → `["exec","--approve-for-me",PROMPT]`).
  - `prompt_verbatim`: `.agent-prompt` containing `a "b" $HOME `id` 100% \n ünï` arrives as one identical argv element.
  - `stdin_closed_for_grok_kimi_cline_copilot_qwen_aider_templates`.
  - `goose_trims_openai_v1`: `AZURE_OPENAI_ENDPOINT=https://h/openai/v1` → fake sees `https://h`.
  - `template_agent`: env.sh `export A2M_RUN_OMP="omp"` + `OMP_FLAGS="-p --auto-approve"` → argv `["-p","--auto-approve",PROMPT]`; `probe_script("omp")` exits 0, `probe_script("nosuch")` exits non-zero.
  - `a2m_agent_env_called_with_agent_id`.
  - `timeout_kills_stubborn_agent`: fake agent `trap '' TERM; sleep 600`, timeout 1 s → returns 124 or 137 within 35 s.
  - `exit_code_passes_through`: fake exits 3 → `run` returns 3.
- [ ] **Step 2:** tests fail.
- [ ] **Step 3:** Implement. The agy recipe keeps `SHELL=/bin/bash script -qec "agy -p $(printf %q "$PROMPT") ${AGY_FLAGS:---dangerously-skip-permissions}" /dev/null`.
- [ ] **Step 4:** `cargo test -p a2m-dispatch --test launch` passes on Linux; the file is `#![cfg(unix)]`.
- [ ] **Step 5:** Commit `a2m-dispatch: recipe table and bash launcher`.

### Task 2: `run` lifecycle (foreground)

**Files:**
- Create: `crates/a2m-dispatch/src/run.rs`
- Test: `crates/a2m-dispatch/tests/run.rs`

**Interfaces:**
- Consumes: Task 0 types; `Launcher`, `worker_script`, `probe_script`, `KNOWN_AGENTS` (Task 1).
- Produces: `pub struct RunArgs { pub agent: String, pub branch: String, pub task: PathBuf, pub base: Option<String>, pub timeout: Duration, pub setup: bool }`; `pub fn run_foreground(args: &RunArgs, layout: &Layout, launcher: &dyn Launcher, out: &mut dyn Write) -> Result<State, DispatchError>`; `pub const PROMPT_HEAD: &str` (the reference's two-line preamble, byte-identical); `pub fn setup_script() -> &'static str` (the reference `setup_deps` as bash, run through the launcher).

- [ ] **Step 1: Write the failing tests** in a temp repo with one commit, `LocalBash`, fake agents from Task 1:
  - `happy_path`: fake agent writes `x.txt`; result `Done`; branch has 1 commit `agent(fake): <branch>` with body `Task: <first line of task>`; `.agent-status` parses to `Done, exit 0, commits 1`; `out` ends with `worktree: <path>` and `review:   git diff <base>...<branch>`.
  - `excludes_written`: `<common>/info/exclude` contains `.agent-task.md`, `.agent.log`, `.agent-status`, `.agent-prompt` once each after two runs.
  - `no_changes_no_commit`: `commits=0`, state `Done`.
  - `failure_and_timeout_states`: exit 3 → `Failed` (run returns error exit 1 at CLI level later); stubborn agent with 1 s → `Timeout`, partial file still committed.
  - `setup_failed`: repo with `.agent-setup.sh` exiting 1 → status `state=setup-failed …`, error `dependency setup failed, see <wt>/.agent.log`.
  - `refusals`: existing worktree path, existing branch, missing base, missing task file, unknown agent with no template → the reference's exact messages, nothing created.
  - `identity_fallback`: repo with no `user.email` → commit author `agent-fake <agent-fake@localhost>`.
  - `parallel_runs`: two `run_foreground` on different branches from two threads → both `Done`.
- [ ] **Step 2:** tests fail.
- [ ] **Step 3:** Implement following the reference `cmd_run` order: validate → default base (`git symbolic-ref --short -q HEAD` else `git rev-parse HEAD`) → mkdir wt_root → excludes → `fd-lock` on `<common>/agent-dispatch.lock` around `git worktree add -q -b <branch> <wt> <base>` → copy task to `.agent-task.md` → running status → optional setup (`== setup (<now>) ==` log header) → write `.agent-prompt` = `PROMPT_HEAD` + blank line + task → `== <agent> (<now>) ==` → launcher → state from rc (124/137 timeout, non-zero failed) → `git add -A`, commit if staged → `git rev-list --count <base>..HEAD` → final status → summary lines and `git --no-pager diff --stat <base>...HEAD | tail -n 20` equivalent (last 20 lines).
- [ ] **Step 4:** tests pass.
- [ ] **Step 5:** Commit `a2m-dispatch: run lifecycle`.

### Task 3: CLI, background runs, `list`, `log`, `clean`, `init`

**Files:**
- Create: `crates/a2m-dispatch/src/cli.rs`; Modify: `src/bin/agent-dispatch.rs` (only `fn main() { std::process::exit(a2m_dispatch::cli::main(std::env::args().collect())) }`)
- Test: `crates/a2m-dispatch/tests/cli.rs`

**Interfaces:**
- Consumes: Tasks 0–2.
- Produces: `pub fn main(argv: Vec<String>) -> i32`; `pub fn list(layout: &Layout) -> String`.

- [ ] **Step 1: Write the failing tests** (run the built binary via `env!("CARGO_BIN_EXE_agent-dispatch")`):
  - `bg_returns_immediately`: prints `started <agent> on '<branch>' in background (pid N)`, `worktree: …`, `check:    agent-dispatch list | agent-dispatch log <branch>`; exits 0 in < 2 s; the run later reaches `done`; its output is in `<wt_root>/<slug>.dispatch.log`.
  - `list_format`: one line per worktree with a status file, `format!("{:<36} {}", branch, status_line)`; a `.dispatch.log` with no worktree dir prints `<slug> state=starting-or-failed (see <path>)`; empty → `no agent worktrees`.
  - `log_tail`: default 60 lines from `.agent.log`, falls back to the dispatch log, else `no log for '<branch>'` exit 1.
  - `clean`: refuses an unmerged branch without `--force` (`'<b>' is not merged; use --force to delete anyway`), removes worktree, branch and dispatch log with `--force`, prints `cleaned <branch>`.
  - `init`: creates `tasks/TEMPLATE.md` from `$AGENT_TEMPLATE` or the embedded template, appends the `.gitignore` block once.
  - `usage_errors`: unknown command, unknown option, missing args → stderr `agent-dispatch: …`, exit 1; `help` prints the usage block.
  - `run_exit_code`: CLI `run` exits 0 for `done`, 1 otherwise.
- [ ] **Step 2:** tests fail.
- [ ] **Step 3:** Implement. Background: re-exec `std::env::current_exe()` with the same args minus `--bg` plus explicit `--base`/`--timeout`, stdout+stderr to the dispatch log, stdin null, detached (Unix: `process_group(0)`; Windows: `CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS`).
- [ ] **Step 4:** tests pass.
- [ ] **Step 5:** Commit `a2m-dispatch: CLI, background runs, list, log, clean, init`.

### Task 4: `gate-push`

**Files:**
- Create: `crates/a2m-dispatch/src/gate/mod.rs`, `src/gate/scope.rs`, `src/gate/route.rs`, `src/gate/jev.rs`; Modify: `src/bin/gate-push.rs` (one-line `main` calling `a2m_dispatch::gate::main`)
- Test: `crates/a2m-dispatch/tests/gate.rs`

**Interfaces:**
- Consumes: `Env`, `state_dir` (Task 0).
- Produces: `pub fn main(argv: Vec<String>) -> i32`; `pub fn claimed_files(brief: &str) -> BTreeSet<String>` (reference awk: inline `Files:` list split on commas, then following `- ` bullets until a line starting with neither space nor `-`); `pub fn route(files: &[String], no_tests: bool, all: bool) -> Route { docs_only: bool, access: bool, tests: bool }`.

- [ ] **Step 1: Write the failing tests** (temp repos; a `tokio`-free mock JEV: `std::net::TcpListener` thread answering one canned HTTP response, `JEV_URL` pointed at it):
  - `claimed_files_forms`: inline comma list, bullet list, both, `Files:` empty, list ending at next heading.
  - `scope_escalates`: extra file → stdout `{"verdict":"escalate","failed":"scope","extra":"b.rs "}`, exit 1; deleted `foo.test.js` → `test_deleted`; added `it.skip(` → `test_skipped`; combined order `scope,test_deleted,test_skipped`.
  - `errors_exit_2`: missing brief → `{"verdict":"error","reason":"no_brief: <path>"}`; bad ref; empty diff → `empty_diff`; no key when a question is needed → `no_api_key`.
  - `routing`: docs-only diff → accept with `mode:"docs-only"`, no HTTP call; plain code → `offline-only`; `src/auth/x.ts` → asks `access`; `tests/x_test.rs` → asks `tests`; `--no-tests`, `--all` as the reference.
  - `dry_and_payload`: `--dry` prints `dry-ok` with `files` array; `--payload` prints `{mode,asked,payload}` with `model:"jev-latest"`, the brief and a diff capped at 60000 bytes.
  - `jev_threshold`: mock answers `{"answers":{"tests":{"noul":0.69}}}` → escalate `failed:"tests"`, exit 1; `0.7` → accept, exit 0; the line is appended to `$JEV_LOG` and printed even when the log dir is unwritable.
  - `default_paths`: with no env, key read from `<state>/jev/api-key` (CR stripped), log at `<state>/jev/gate.jsonl`.
- [ ] **Step 2:** tests fail.
- [ ] **Step 3:** Implement; JSON lines built with `serde_json` keep the reference key order (`verdict, failed, asked, mode, criteria, repo, base, head, [usage,] ts`); `ts` UTC `YYYY-MM-DDTHH:MM:SSZ`.
- [ ] **Step 4:** tests pass.
- [ ] **Step 5:** Commit `a2m-dispatch: gate-push`.

### Task 5: WSL launcher for Windows

**Files:**
- Create: `crates/a2m-dispatch/src/wsl.rs`
- Test: unit tests in `src/wsl.rs` (platform-independent), plus `#[cfg(windows)]` wiring in `src/cli.rs` choosing `Wsl` instead of `LocalBash` (the only edit outside `wsl.rs`; based on merged Task 3)

**Interfaces:**
- Consumes: `Launcher` (Task 1), `Env`.
- Produces: `pub fn to_wsl_path(p: &Path) -> Result<String, DispatchError>` (`C:\a b\c` → `/mnt/c/a b/c`; UNC `\\wsl.localhost\<distro>\x` → `/x`; other UNC → error); `pub struct Wsl { pub distro: Option<String> }` from `A2M_WSL_DISTRO`; `pub fn wsl_argv(&self, worktree: &Path, git_dir: &Path, script: &str, args: &[String], timeout: Option<Duration>) -> Result<Vec<String>, DispatchError>`; `impl Launcher for Wsl`.

- [ ] **Step 1: Write the failing tests:**
  - `drive_paths`, `spaces_stay_one_arg`, `lowercases_drive_letter`, `wsl_unc_path`, `other_unc_rejected`.
  - `argv_shape`: `["wsl.exe", ("-d", distro)?, "--cd", <wsl wt>, "--exec", "env", "GIT_DIR=<wsl git dir>", "GIT_WORK_TREE=<wsl wt>", "timeout", "-k", "30s", "<n>s", "bash", "-c", <script>, "_", args..]`.
  - `no_secrets_in_argv`: an `Env` holding `OPENAI_API_KEY` produces no argv element containing its value (keys come from the WSL-side `env.sh` only).
- [ ] **Step 2:** tests fail.
- [ ] **Step 3:** Implement. `git_dir` = `<common>/worktrees/<wt dir name>` (the worktree's own gitdir). Outer watchdog as in `LocalBash`; on expiry also stop every WSL process carrying this run's `A2M_RUN_ID` (TERM, then KILL, then verify) before returning 137.
- [ ] **Step 4:** `cargo test -p a2m-dispatch` passes on the Linux and Windows CI jobs.
- [ ] **Step 5:** Commit `a2m-dispatch: WSL launcher`.

**Coordinator decisions on the second T5 review (2026-12-24):**
- Cleanup must prove its process scan works (positive control): accepted, `tasks/agent-a2m-t5-fix2.md`.
- Failing on every unreadable `/proc/<pid>/environ`: declined. ssh-agent and gpg-agent are normally unreadable, so every cleanup would fail. A worker that makes itself non-dumpable is an accepted limit; the Linux launcher does not look for escaped processes at all.
- Bounded waits for setup, probe and `env.sh` load: declined for T5. The Linux version has no limit there either, and setup (dependency installs) has no safe fixed limit. Revisit if T7 shows a hang.
- PID reuse between scan and signal: accepted as a residual race of milliseconds.

### Task 6: Linux parity and rollout on mlk-server (orchestrator + operator)

**Files:**
- Create: `crates/a2m-dispatch/tests/parity.sh` (runs the reference bash and the Rust binary on the same throwaway repo with a fake `A2M_RUN_FAKE` agent; diffs `.agent-status` with timestamps masked, `list` output, exit codes, commit messages)

- [ ] **Step 1:** `bash crates/a2m-dispatch/tests/parity.sh` → `parity: 0 differences` for done, failed, timeout, setup-failed, no-change and `--bg` runs.
- [ ] **Step 2:** Build release, install to `~/.local/bin/agent-dispatch-rs` and `~/.local/bin/gate-push-rs` (as `orca`, no root).
- [ ] **Step 3:** Move the PATH line the bash script hard-codes (`/home/mlk/projects/agent2mind/.agents/bin`, kimi) into `env.sh`; add `JEV_KEY_FILE=/etc/jev/api-key` and `JEV_LOG=/var/log/jev/gate.jsonl` to `env.sh` and the agent2mind service environment so the server keeps its paths.
- [ ] **Step 4:** Operator allows `~/.local/bin/agent-dispatch-rs` as open-agent2mind's `runtime.dispatcher` in `docs/agents/fleet.json` (agent-project's allow-list). Dispatch one bounded task per ready lane through Hermes; every lane reaches `done` or fails the same way it fails under bash.
- [ ] **Step 5:** One week of normal open-agent2mind dispatches on the Rust binary with no dispatch regression in `tasks/ROUTING-LOG.md`; then the operator (root) installs both binaries over `/usr/local/bin/agent-dispatch` and `/usr/local/bin/gate-push`, keeping the bash files as `*.bash` for rollback.

### Task 7: Windows pass bar (operator, HITL)

- [ ] **Step 1:** Clean Windows machine, no Orca: install Git for Windows, WSL (default Ubuntu) with git, node and at least one worker CLI and its key in the WSL `~/.config/agent2mind/env.sh`; VS Code with the Claude Code extension; agent2mind (npm) and the two Windows binaries on `PATH`.
- [ ] **Step 2:** Open a project; the session lists the agent2mind MCP tools.
- [ ] **Step 3:** Dispatch one bounded task; in WSL, `git -C <wt> status` is clean before the agent starts (Review Focus 5); the run ends `done` with a commit. Repeat with a repo that has an executable `.agent-setup.sh` and `core.autocrlf=true`: a CRLF shebang fails in WSL, so such scripts need `eol=lf` in `.gitattributes`. Also let one task run past its timeout and check that no worker process is left in WSL.
- [ ] **Step 4:** `gate-push` on that branch returns a verdict; review and merge from VS Code.
- [ ] **Step 5:** Record what worked, what failed and every manual step in ticket 33's follow-up; open fixes as new tasks.
