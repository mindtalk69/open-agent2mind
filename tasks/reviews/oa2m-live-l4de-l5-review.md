# oa2m-live L4d, L4e and L5 Independent Review

Verdict: **accept**.

No blocking correctness or regression finding identified against the four briefs. Required checks pass; four complete connection-suite executions showed no timing-dependent failures.

## Scope

- Review range: `b21fdf1...ab31717`, `app/` and `crates/` only; L4c only where it interacts.
- Exact base: `b21fdf1225d20cbfb188904ebbe395763c6afbd1`; exact head: `ab31717ebfe7ba91e53d3e48bb798f97ee0b37a4`.
- Criteria: the L4d, L4e, L5 and L5-fix briefs and `docs/spec/live-data-gaps.md`.
- Reviewer checkout: `50661de`; its only difference from `ab31717` is the review task brief. Verification uses `git archive ab31717` extracted to `/tmp/kilo/oa2m-review-ab31717`, without switching this branch.
- Only this report was edited. No implementation/test edits, branch switches, commits, pushes, merges, rebases, or real-server requests were made.

## Blocking Findings

None identified against the four briefs.

## Nonblocking Suggestions

- `app/tests/live_connection.rs:488-503`: add an explicit lower-bound or bounded-request-count assertion for error backoff. The current test checks retention and cursor reuse for HTTP 400/404 and `ok:false`, but would also pass if retries were immediate. The implementation currently sleeps correctly at `app/src/state.rs:705-713`.
- `app/tests/state.rs:912-925`: after feeding rejected documents, assert the complete previously derived rows are still equal before applying subsequent valid changes. The test currently checks the returned change flag; the integration test does independently check retention for failed routes.

## Review Evidence

- Derived rows: `app/src/state.rs:951-992` retains one validated raw document per route and recomputes all cross-route joins together. Unchanged inputs, `ok:false` and unrecognizable top-level shapes do not overwrite retained documents. Default-profile fallback and profile counts use the same rebuilt project rows; audit errors default to zero as explicitly required; roles augment provider bindings without depending on arrival order. Forward/reverse arrival order, successful updates and route failures are covered by state and connection tests.
- State fan-out: `app/src/state.rs:267-275,750-769` uses one State feed for fleet/providers/projects/tooling, alongside independently awaited audit, profiles and roles feeds. Slow and failed join routes are exercised independently by loopback tests.
- Reconnect: `app/src/state.rs:829-885` replaces the entire state, drops the previous GPUI receiver and watch sender, and creates a fresh watch channel. `updates.closed()` cancels the old network task even during pending I/O. Tests cover clearing populated screens, rejecting queued old-feed documents, cancellation, and a selected run restarting at byte zero on the replacement connection.
- Run-log reducer: `app/src/state.rs:101-144` checks target identity including generation and the retained request offset before mutation; reset clears both complete lines and the partial buffer. CRLF normalization happens after concatenation, including a split CR/LF. Only completed lines enter the 5000-line retained list; the trailing fragment is carried separately. Notifications reflect changed visible lines, not cursor-only movement. Reducer tests cover these cases and failed/malformed/stale chunks.
- Run-log feed: `app/src/state.rs:658-716` uses the server's returned byte cursor, catches up immediately when below size, backs off 1.5 seconds on HTTP/parse/`ok:false` errors, and retains lines on errors. Watch changes cancel pending requests and sleeps. No target means no log request.
- Selection and retargeting: `app/src/state.rs:995-1003,1197-1240` preserves the same-id no-op but recomputes the selected run's target on live changes. A missing project/worktree produces no target; once both fields are present, fetching starts at zero; changing either resets the log and increments generation. Unchanged targets preserve partial text and cursor. The view hooks at `app/src/views/live.rs:155-162,197-202` cover both table selection and refreshed selection. Loopback tests exercise delayed target discovery, changed project/worktree, cancellation and unchanged updates; existing sample-mode run tests pass unchanged.
- Unknown values: document and tooling fields use `Unknown` rather than invented presence; unavailable profile `role_check` remains empty and rules remain absent. Rendering tests confirm dashes/unknown accessibility text and no missing-tool count for unknown tools. Numeric/boolean defaults explicitly prescribed by L4d/L4e, such as zero stale lanes for missing/error audit entries, were not treated as violations of the general unknown-value rule.
- Error/token handling: the added feeds discard request errors without printing error bodies, tokens or request configuration. The existing client attaches the token only as a bearer header and reports HTTP status without response bodies (`crates/a2m-client/src/lib.rs:76-84,107-121`); the connection label uses only host/port. Server-side log redaction remains the documented trust boundary, not a new client-side redactor.
- Test integrity: inspected the scoped test diff. No deleted test functions, added ignored tests, or weakened existing assertions found. Fixed document-route counts were expanded to `DOCUMENT_PATHS.len()` to include the new feeds; existing coverage was retained and extended.

## Checks Run

- Confirmed clean initial worktree and scoped diff: 13 files, 2400 insertions, 34 deletions.
- Read all four task briefs and the field map.
- `cargo test --workspace`: passed, 278 tests across workspace targets, including all 38 connection tests and all 20 state tests; zero failures or ignored tests. Doc-test targets also passed (zero doc tests).
- `cargo fmt --check`: passed independently, no edits made.
- `git diff --check b21fdf1...ab31717 -- app/ crates/`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed, no warnings; completed in 4m 05s.
- Three additional `cargo test -p app --test live_connection` runs: all passed, 38/38 each, zero failures/ignored tests, test durations 15.37s, 15.36s and 15.35s. Together with the workspace run (15.34s), four complete executions passed under the default parallel test harness. The first extra run waited for the shared build-directory lock before compiling; this was not a test failure.
- Toolchain: rustc 1.100.0 (`0ef1bc386`, 2026-11-09), cargo 1.100.0 (`3acc79c0c`, 2026-11-05), stable x86_64 Linux.
- All Cargo commands use the required PATH/profile/incremental environment; build cache reused through `CARGO_TARGET_DIR=/home/orca/projects/open-agent2mind/target`.

Commands run from the exact exported revision:

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR=/home/orca/projects/open-agent2mind/target
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
for run in 1 2 3; do cargo test -p app --test live_connection || exit $?; done
```

## Not Verified

- No real server was contacted. Actual server payload freshness, server-side redaction, rotation behavior and production authentication were not revalidated; this review uses the supplied contracts and local fake-server fixtures.
- No manual interactive desktop/GPU session or cross-platform run was performed. Automated GPUI rendering/accessibility, selection and sample-mode tests passed on Linux.
- Repeated passing tests do not prove freedom from every timing race. No new tests or custom repro files were added under this report-only assignment; the optional coverage improvements above remain unimplemented.
- No malformed-success-response fuzzing or sustained memory/performance stress test was performed. The feed assumes a contract-compliant catch-up response makes cursor progress; the partial line buffer is separate from the 5000 completed-line cap.
