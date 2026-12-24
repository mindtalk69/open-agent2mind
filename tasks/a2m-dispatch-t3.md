# Task: Rust `agent-dispatch` CLI, background runs, `list`, `log`, `clean`, `init` (plan T3)

Type: core

Files: crates/a2m-dispatch/src/cli.rs, crates/a2m-dispatch/src/bin/agent-dispatch.rs, crates/a2m-dispatch/src/run.rs, crates/a2m-dispatch/tests/cli.rs

## Goal
Port `cmd_init`, `cmd_run` argument handling and `--bg`, `cmd_list`, `cmd_log`, `cmd_clean` and the dispatcher `case`
from `crates/a2m-dispatch/reference/agent-dispatch.sh`. Same output, messages (`agent-dispatch: <msg>` on stderr) and
exit codes as the script. Plan: `docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md`, Task 3.

## Interface (exact)
- `src/cli.rs`: `pub fn main(argv: Vec<String>) -> i32` (argv[0] is the program); `pub fn list(layout: &Layout) -> String`.
- `src/bin/agent-dispatch.rs`: only `fn main() { std::process::exit(a2m_dispatch::cli::main(std::env::args().collect())) }`.
- `src/run.rs`: the only change is to move `run_foreground`'s validation (agent, task file, base, worktree, branch) into
  a `pub` function that returns the resolved task path and base, so `--bg` refuses in the parent exactly like the
  script. `run_foreground` behaviour and `tests/run.rs` stay unchanged.

## Behaviour that is easy to miss
- **env.sh overrides.** The script sources `env.sh` first, so `AGENT_WT_ROOT`, `AGENT_TIMEOUT` and `AGENT_TEMPLATE`
  set there apply to every command. This host's env.sh does export `AGENT_WT_ROOT`. On unix, run bash, source
  `${AGENT2MIND_STATE:-$HOME/.config/agent2mind}/env.sh` with its output discarded, and read back only those three
  variables (NUL-separated); overlay them on `Env::from_process()` before `Layout::discover`. Never read or print
  any other variable: env.sh holds keys.
- Default timeout `AGENT_TIMEOUT` or `30m`; parse with `parse_duration`.
- `--bg`: validate first, create `wt_root`, then re-run `current_exe()` with the same args minus `--bg` plus explicit
  `--base` and `--timeout`, cwd = main checkout, stdin null, stdout and stderr to `layout.dispatch_log(branch)`,
  detached (unix `process_group(0)`; windows `CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS`). Print the script's
  three lines.
- `init` template: `$AGENT_TEMPLATE` if set (`template not found: <path>` when missing), else
  `include_str!("../reference/TEMPLATE.md")`. The `.gitignore` block is appended once.
- `help`, `-h`, `--help` and no arguments print the script's usage comment block (from the `agent-dispatch — ...` line
  to the end of that header, `# ` stripped), exit 0. Skip the host-specific `export PATH` lines above it.
- `clean <branch> --force`: `--force` is the second argument exactly.
- `LocalBash` implements `Launcher` only on unix. On windows `run` must still compile: return an error there
  (the WSL launcher is a later task).

## Tests (`tests/cli.rs`, write them first, `#![cfg(unix)]`)
Run the built binary via `env!("CARGO_BIN_EXE_agent-dispatch")` in a temp repo. Cases:
`bg_returns_immediately` (returns in under 2 s, run later reaches `done`, output in the dispatch log), `list_format`
(`format!("{:<36} {}", branch, status_line)`; dispatch log without worktree; `no agent worktrees`), `log_tail`,
`clean` (unmerged refused, `--force` removes worktree, branch, dispatch log), `init`, `usage_errors`,
`run_exit_code` (0 only for `done`), `env_sh_overrides` (`AGENT_WT_ROOT` exported by the temp env.sh is used).

Isolate every child with `Command` env calls, never `std::env::set_var`: temp `HOME` and `AGENT2MIND_STATE`, remove
`AGENT_WT_ROOT`, `AGENT_TIMEOUT`, `AGENT_TEMPLATE`, `BASH_ENV`, set `GIT_CONFIG_GLOBAL=/dev/null` and
`GIT_CONFIG_NOSYSTEM=1`. The fake agent is `tests/fixtures/fake-agent`, reached through env.sh.

## How to verify
```bash
cargo test -p a2m-dispatch
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
Do not run `cargo test --workspace`. Do not set `CARGO_TARGET_DIR`.

## Constraints
Only the files listed. No new dependencies. No secrets on any command line or in any worktree file. No push, merge,
rebase or branch switch.

## Time limit
15 minutes. Commit as soon as a part compiles and passes; partial commits survive a timeout.
