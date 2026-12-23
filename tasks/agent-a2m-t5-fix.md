# Task: Fix the two review findings on a2m-dispatch T5 (WSL launcher)

Files: crates/a2m-dispatch/src/wsl.rs, crates/a2m-dispatch/src/cli.rs

Your T5 work is on this branch. The coordinator changed `--` to `--exec` in the WSL calls (`--` goes through the
default Linux shell, which expands `$`); keep that. An independent review found two blocking problems.

## 1. Watchdog cleanup kills the wrong processes and can miss the worker
`pkill -f <worktree path>` also matches `/mnt/c/wt/agent-x-other`, misses a worker whose argv lacks the path,
and never checks the result. Replace it:
- `Launcher::run` puts a unique `A2M_RUN_ID=<token>` in the `env ...` arguments after `GIT_WORK_TREE`. No new
  dependency (pid + time + counter is enough). The public `wsl_argv` signature and output stay as they are;
  insert the element in `run`.
- Cleanup is one fixed bash script run with `wsl.exe [-d d] --exec bash -c <script> _ <token>`. It finds
  processes whose `/proc/<pid>/environ` has exactly the NUL-delimited entry `A2M_RUN_ID=<token>`, sends TERM,
  waits a bounded time, sends KILL, and exits 0 only when none remain. Processes that exit during the scan are
  fine. It must not match itself.
- Run it after the watchdog expires, and also when a timed run returns 124 or 137 (a descendant may have left
  timeout's process group). Bound its total time on the Windows side.
- If it cannot confirm that everything stopped, append a clear line to the worker log and return an `Err`, so
  that `run_foreground` does not commit a tree that is still being written.

## 2. The distribution in a UNC path is ignored
`\\wsl.localhost\Ubuntu\home\ana\repo` becomes `/home/ana/repo`, but it then runs in the default distribution.
- Keep `to_wsl_path` as it is. Add a helper returning the distribution of a UNC path (`None` for drive paths).
- No selector (unset or empty `A2M_WSL_DISTRO`): use the UNC distribution. Selector set: refuse a mismatch
  (case-insensitive) with an error naming both. Worktree and gitdir naming different distributions: refuse.
- `wsl_argv`, `run`, cleanup, the `env.sh` load and the unknown-agent probe in `cli.rs` must all use the same
  resolved distribution, so a repository inside WSL gets that distribution's `env.sh`.

## Tests (Linux, using the existing fake `wsl.exe` where useful)
- Cleanup script against real processes: kills a descendant that used `setsid` and whose argv has no worktree
  path, kills one that ignores TERM, leaves alive a process with a different token and one whose argv contains
  the worktree path. Make the tests clean up after themselves and finish in a few seconds.
- A failed cleanup gives an `Err` and a log line.
- Distribution: unset, empty, matching, different case, mismatching, worktree/gitdir inconsistent.

## Limits
No changes outside `Files:`, no new dependencies, no change to Unix behaviour. Report anything else needed.

## How to verify
```bash
cargo test -p a2m-dispatch && cargo clippy -p a2m-dispatch --all-targets -- -D warnings && cargo fmt -p a2m-dispatch --check
bash crates/a2m-dispatch/tests/parity.sh   # parity: 0 differences
```
Commit early: distribution first, then cleanup.
