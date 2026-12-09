# Task: independent review of oa2m-live L4d, L4e and L5

Reviewer task: review only. Do not edit implementation or test files.

Files: tasks/reviews/oa2m-live-l4de-l5-review.md
Capabilities: review, Rust. Impact: low (report only).

Review `git diff b21fdf1...ab31717` (app/ and crates/ only; skip tasks/ and docs/) against these briefs: `tasks/oa2m-live-l4d-state-screens.md`,
`tasks/oa2m-live-l4e-settings-audit-roles.md`, `tasks/oa2m-live-l5-run-log.md`, `tasks/oa2m-live-l5-run-log-fix.md`. (L4c is already reviewed; ignore it unless it interacts.)
Field map: `docs/spec/live-data-gaps.md`. Run the briefs' verify commands on a checkout of ab31717
(`export PATH="$HOME/.cargo/bin:$PATH" CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`); run the connection tests more than once to look for timing-dependent tests.

Look especially at:
- order independence of the derived rows (state, audit, profiles, roles); retained last-good inputs; `connect` fully resets state including the run-log watch channel
- run log (`RunLogState::apply`, `run_log_feed`, `select_run`, `refresh_run_log_target`): stale chunk rejection (generation, offset), reset handling, CRLF split across chunks, 5000-line cap, no busy loop on errors, no request when project/worktree is missing, no secret/token in errors or logs
- anything that invents a value the server does not send (must render "—")
- deleted, skipped or weakened tests

Report: verdict (accept | changes-needed), blocking findings with file:line, nonblocking suggestions, checks run with results, and what was not verified.

## Environment
- Do not invoke any skill (refused in headless mode and ends the run). Read files directly.
- Write the report file before running long commands, then update it with the results. The task is not done without that file.
- Do not contact the real server.
