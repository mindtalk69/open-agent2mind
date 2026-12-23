# Task: Rust `agent-dispatch run` lifecycle, foreground (plan T2)

Type: core

Files: crates/a2m-dispatch/src/run.rs, crates/a2m-dispatch/tests/run.rs, crates/a2m-dispatch/src/recipes.rs, crates/a2m-dispatch/src/error.rs, crates/a2m-dispatch/tests/launch.rs

## Goal
Port `cmd_run` (foreground path only) from `crates/a2m-dispatch/reference/agent-dispatch.sh` to Rust. Behaviour, file
contents and messages match the reference. Plan: `docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md`, Task 2.

## Interface (exact)
In `src/run.rs`:

```rust
pub struct RunArgs { pub agent: String, pub branch: String, pub task: PathBuf, pub base: Option<String>, pub timeout: Duration, pub setup: bool }
pub fn run_foreground(args: &RunArgs, layout: &Layout, launcher: &dyn Launcher, out: &mut dyn Write) -> Result<State, DispatchError>;
pub const PROMPT_HEAD: &str; // the reference's two-line preamble, byte-identical, with `{branch}` where the script has $branch
pub fn setup_script() -> &'static str;
```

Use what exists: `Layout`, `Status`/`State`/`now_is` (`status.rs`), `Launcher`/`LocalBash` (`launch.rs`),
`KNOWN_AGENTS`/`worker_script`/`probe_script` (`recipes.rs`). Do not change their signatures or behaviour.

- `done`, `failed` and `timeout` return `Ok(state)`; the CLI (a later task) maps them to the exit code.
- Refusals and setup failure return `Err`. Add `DispatchError::Refused(String)` (`#[error("{0}")]`) for them.
- `setup_script()` is the reference `setup_deps` as bash. It sources `env.sh` the way the worker script does and
  defines `die`/`need`: make `PRELUDE` in `recipes.rs` `pub(crate)` and reuse it. That is the only change in
  `recipes.rs`. Run it through `launcher` with no timeout, output appended to `.agent.log`.

## Order of work (as in the reference)
1. Validate, creating nothing: agent is in `KNOWN_AGENTS`, else `probe_script` run through `launcher` in the main
   checkout succeeds (send its log to the null device) -> `unknown agent '<a>'`; `task file not found: <task>`;
   `base '<base>' not found`; `worktree already exists: <wt> (agent-dispatch clean <branch>)`;
   `branch '<branch>' already exists`. Resolve the task path before using any other cwd.
2. Default base: `git symbolic-ref --short -q HEAD`, else `git rev-parse HEAD`, in the main checkout.
3. Create `wt_root`; add `.agent-task.md`, `.agent.log`, `.agent-status`, `.agent-prompt` to
   `<common>/info/exclude`, each once.
4. `git worktree add -q -b <branch> <wt> <base>` while holding an `fd-lock` lock on `<common>/agent-dispatch.lock`
   (the file the bash script `flock`s).
5. Copy the task to `.agent-task.md`; write the `running` status; optional setup under a
   `== setup (<now>) ==` log header; on failure write `setup-failed` and return
   `dependency setup failed, see <wt>/.agent.log`.
6. Write `.agent-prompt` = preamble + blank line + task text; log header `== <agent> (<now>) ==`; launch
   `worker_script(agent)` with args `[agent]`.
7. State from the exit code: 124 or 137 `timeout`, other non-zero `failed`, else `done`.
8. `git add -A`; if something is staged commit `agent(<agent>): <branch>` with second paragraph
   `Task: <first line of task>`. Without `user.email`, use `agent-<agent> <agent-<agent>@localhost>`.
9. Count `git rev-list --count <base>..HEAD`; write the final status line; write to `out`:
   `[<state>] <agent> on '<branch>' (exit <rc>), <n> commit(s) ahead of <base>`, the last 20 lines of
   `git --no-pager diff --stat <base>...HEAD`, `worktree: <wt>`, `review:   git diff <base>...<branch>`.

## Tests (`tests/run.rs`, write them first)
Temp repo with one commit, `LocalBash`, `tests/fixtures/fake-agent`. `#![cfg(unix)]`.
`happy_path`, `excludes_written` (two runs), `no_changes_no_commit`, `failure_and_timeout_states` (exit 3 ->
`Failed`; an agent ignoring SIGTERM with a 1 s timeout -> `Timeout`, partial file committed), `setup_failed`
(`.agent-setup.sh` exits 1), `refusals` (each message above, nothing created), `identity_fallback`,
`parallel_runs` (two threads, two branches, both `Done`).

`fake-agent` does not write files; wrap `LocalBash` in a test `Launcher` that prefixes the script (exports for
`AGENT2MIND_STATE`, `PATH`, `FAKE_*`) or give the test its own fake agent script in a temp dir.

## Test isolation (includes review finding T1-R1)
bash sources a host `BASH_ENV` before the script runs, and git reads the host's global config. Never call
`std::env::set_var` or `remove_var`. In both `tests/run.rs` and `tests/launch.rs`, a test that would be affected
re-runs itself once as a child (`current_exe()`, `--exact <name> --nocapture`) with `BASH_ENV` removed and, for
`run.rs`, `GIT_CONFIG_GLOBAL=/dev/null` and `GIT_CONFIG_NOSYSTEM=1`; the parent asserts the child succeeded.
One small helper per test file. Do not change `LocalBash` for this.

## How to verify
```bash
cargo test -p a2m-dispatch
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
Do not run `cargo test --workspace`; the orchestrator runs it before merge. Do not set `CARGO_TARGET_DIR`.

## Constraints
Only the files listed. No new dependencies. No secrets on any command line or in any worktree file. No push,
merge, rebase or branch switch. Do not build the CLI, `--bg`, `list`, `log`, `clean` or `init` (next task).

## Time limit
15 minutes. Commit as soon as a part compiles and passes; partial commits survive a timeout.
