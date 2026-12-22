# Task: a2m-dispatch crate skeleton and shared types (plan T0)

Type: core

## Goal
Create the new crate `crates/a2m-dispatch` with the shared types every later task builds on: the
`.agent-status` line, worktree layout, environment access, duration parsing and the error type. It is
Task 0 of `docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md`, the Rust drop-in replacement for the
bash `agent-dispatch` and `gate-push` (wayfinder ticket 33). Later tasks fill in the stub modules; they must
not need to touch `Cargo.toml`, `lib.rs` or these types.

## Context
- Read first: `docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md` (Global Constraints and Task 0) and
  `docs/wayfinder/open-agent2mind/33-agent2mind-in-vscode-without-orca.md` (Decisions).
- Behaviour reference, already committed: `crates/a2m-dispatch/reference/agent-dispatch.sh` (bash
  dispatcher) and `reference/gate-push.sh`; embedded template `crates/a2m-dispatch/templates/TEMPLATE.md`.
  Do not edit these three files.
- Crate style to follow: `crates/a2m-connect/Cargo.toml` and `crates/a2m-connect/tests/` (workspace
  `edition`/`rust-version`/`license`/`publish` via `.workspace = true`, `thiserror` errors, integration tests
  under `tests/`).
- Skills to load: none.
- Facts the agent can't infer:
  - `.agent-status` lines, exact key order, single spaces, no trailing newline in `to_line()`:
    - running: `state=running agent=<a> base=<b> started=<ts>`
    - setup failed: `state=setup-failed agent=<a> base=<b> started=<ts>`
    - final: `state=<done|failed|timeout> exit=<rc> agent=<a> base=<b> started=<ts> finished=<ts> commits=<n>`
  - `Status::parse` accepts any of the three (keys `key=value` separated by whitespace, unknown keys ignored,
    trailing newline allowed); returns `None` without a known `state`.
  - Timestamps are `date -Is`: `2026-12-22T12:01:00+07:00`. Use `chrono::Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)`.
  - `wt_root` = `$AGENT_WT_ROOT` if non-empty, else `<parent of main checkout>/.worktrees/<main checkout dir name>`.
    The main checkout is the parent of `git rev-parse --path-format=absolute --git-common-dir` run in `cwd`
    (so it is the same from inside a linked worktree). Run `git` as a subprocess; no `git2` crate.
  - Slug = branch with every `/` replaced by `-`. `wt_path(b)` = `wt_root/slug(b)`; `dispatch_log(b)` = `wt_root/<slug>.dispatch.log`.
  - `state_dir(env)` = `AGENT2MIND_STATE` if non-empty, else `dirs::home_dir()/.config/agent2mind`.
  - `Env::get` treats an empty value as unset (bash `${X:-}`).
  - `parse_duration`: integer with optional suffix `s|m|h|d`, bare integer = seconds; decimals, empty,
    suffix-only and unknown suffixes are errors.

## Scope
- In scope (exact interfaces, all `pub`):
  - `Cargo.toml` (root): add `"crates/a2m-dispatch"` to `members`. Nothing else in the root file.
  - `crates/a2m-dispatch/Cargo.toml`: package `a2m-dispatch`; `[lib]`; `[[bin]] name = "agent-dispatch" path = "src/bin/agent-dispatch.rs"`;
    `[[bin]] name = "gate-push" path = "src/bin/gate-push.rs"`. Dependencies exactly:
    `chrono = { version = "0.4", default-features = false, features = ["clock", "std"] }`, `fd-lock = "4"`,
    `reqwest = { version = "0.12", default-features = false, features = ["blocking", "json", "rustls-tls"] }`,
    `serde.workspace = true`, `serde_json.workspace = true`, `thiserror = "2"`, `dirs = "6"`;
    dev: `tempfile = "3"`.
  - `src/env.rs`: `pub struct Env(pub BTreeMap<String, String>)`; `Env::from_process() -> Env`; `Env::get(&self, k: &str) -> Option<&str>`.
  - `src/status.rs`: `pub enum State { Running, Done, Failed, Timeout, SetupFailed }` with `pub fn as_str(&self) -> &'static str`
    (`running|done|failed|timeout|setup-failed`); `pub struct Status { pub state: State, pub exit: Option<i32>, pub agent: String, pub base: String, pub started: String, pub finished: Option<String>, pub commits: Option<u32> }`;
    `Status::to_line(&self) -> String`; `Status::parse(text: &str) -> Option<Status>`; `pub fn now_is() -> String`.
  - `src/layout.rs`: `pub struct Layout { pub main_root: PathBuf, pub common_dir: PathBuf, pub wt_root: PathBuf }`;
    `Layout::discover(cwd: &Path, env: &Env) -> Result<Layout, DispatchError>`; `Layout::slug(branch: &str) -> String`;
    `Layout::wt_path(&self, branch: &str) -> PathBuf`; `Layout::dispatch_log(&self, branch: &str) -> PathBuf`; `pub fn state_dir(env: &Env) -> PathBuf`.
  - `src/duration.rs`: `pub fn parse_duration(s: &str) -> Result<Duration, DispatchError>`.
  - `src/error.rs`: `pub enum DispatchError` (`thiserror`), at least `NotGitRepo` (Display `not inside a git repository`),
    `BadDuration(String)` (`invalid duration '<s>'`), `Io(#[from] std::io::Error)`, `Git(String)`.
  - `src/lib.rs`: `pub mod env; pub mod status; pub mod layout; pub mod duration; pub mod error;` and empty stub
    modules for later tasks, each a file containing only a `//!` line naming its plan task:
    `pub mod recipes; pub mod launch; pub mod wsl; pub mod run; pub mod cli; pub mod gate;` (`src/gate/mod.rs`).
  - `src/bin/agent-dispatch.rs`, `src/bin/gate-push.rs`: print a one-line usage to stderr and exit 1.
  - `tests/types.rs`: the tests below.
- Out of scope — do NOT touch:
  - `crates/a2m-dispatch/reference/*`, `crates/a2m-dispatch/templates/*`, any other crate, `app/`, `tauri/`, docs.
  - Any behaviour of later tasks (recipes, launching, run, CLI, gate logic).

## Acceptance criteria
- [ ] `tests/types.rs` has and passes: `status_lines_match_bash` (the three exact line shapes above),
      `status_parse_round_trips` (all three, plus `Status::parse("garbage") == None` and a trailing `\n` accepted),
      `slug_replaces_slashes` (`agent/codex/x` → `agent-codex-x`),
      `wt_root_default_and_override` (temp repo `<tmp>/a/proj` → `<tmp>/a/.worktrees/proj`; `AGENT_WT_ROOT=/w` → `/w`;
      empty `AGENT_WT_ROOT` → default; called from inside a linked worktree → same main root),
      `durations` (`15m`=900 s, `45`=45 s, `2h`, `1d`; `1.5m`, `""`, `m`, `5x` are errors),
      `state_dir_rule`, `now_is_shape` (regex `^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d\d:\d\d$`).
- [ ] Tests build an `Env` value directly; none mutate the process environment.
- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass.
- [ ] `Cargo.lock` updated only by cargo.

## How to verify
```bash
cargo test -p a2m-dispatch --test types
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
The crates are already in the local cargo cache; if the sandbox has no network, add `--offline`.

## Constraints
- Files: Cargo.toml, Cargo.lock, crates/a2m-dispatch/Cargo.toml, crates/a2m-dispatch/src/lib.rs, crates/a2m-dispatch/src/env.rs, crates/a2m-dispatch/src/status.rs, crates/a2m-dispatch/src/layout.rs, crates/a2m-dispatch/src/duration.rs, crates/a2m-dispatch/src/error.rs, crates/a2m-dispatch/src/recipes.rs, crates/a2m-dispatch/src/launch.rs, crates/a2m-dispatch/src/wsl.rs, crates/a2m-dispatch/src/run.rs, crates/a2m-dispatch/src/cli.rs, crates/a2m-dispatch/src/gate/mod.rs, crates/a2m-dispatch/src/bin/agent-dispatch.rs, crates/a2m-dispatch/src/bin/gate-push.rs, crates/a2m-dispatch/tests/types.rs
- No dependencies beyond the list above.
- Don't change the interface names or signatures above; if one cannot work, stop and say why in your report.
- Match existing crate style; no unrelated edits.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.

<!-- Orchestrator only: agent=codex branch=agent/codex/a2m-dispatch-t0 base=mindtalk69/agent-claude-vscode-plugin -->
