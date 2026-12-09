# oa2m-live L2 Independent Review

Verdict: **accept** for the bounded L2 brief. No blocking implementation finding.
The previously reported intermittent workspace failure was not reproduced; this
verdict does not certify its absence or real-server usability.

Scope: `git diff d9bae8b...d3f212b9f4794835af77adfe62499a00609a0af6`, against
`tasks/oa2m-live-l2-documents.md`, with client/model/API context. Report only;
implementation and tests were not edited. No real-server access. All source
locations below refer to the target commit, not the review branch's older code.

## Blocking Findings

None found against `tasks/oa2m-live-l2-documents.md`.

The diff changes only the two allowed files and retains existing assertions.
`app/src/state.rs:103-119,207-220` starts four independently timed requests after
Version succeeds, concurrently with the live feed, with an immediate first tick
and a 15-second cadence. The mappings at lines 122-180 and 211-218 match the
brief and the API/model types. Errors and `ok:false` do not update route data or
live status. Lines 340-363 compare stored values before notifying, including
plan details. The per-connection receiver/task ownership at lines 288-315 and
323-371 cancels the previous feed and discards its queued updates. No new public
API, dependency, token logging, or view/crate change was introduced.

## Nonblocking Suggestions

### Timing-sensitive fake-server operations

`app/tests/live_connection.rs:133-146,175-177,284-287`: the fake server checks
for a closed document socket and then unwraps a write to that nonblocking
socket. Cancellation can happen between the peek and write; an accepted socket
can also reach EOF before its complete request has been read. Such normal
cancellation errors can panic the server thread and then its `Drop::join()`.
The new concurrent document requests increase the opportunities for these races,
although the read/join behavior predates L2. Handle expected disconnects
(`BrokenPipe`, `ConnectionReset`, `UnexpectedEof`) per connection, and handle
partial writes/`WouldBlock` correctly rather than unwrapping nonblocking writes.
Continue failing on malformed requests and unexpected errors. This is a
source-level risk, not an observed failure or an identification of the earlier
exit 101.

`app/tests/live_connection.rs:539-573`: the refresh test waits for bytes written
by the server, then uses a fixed 250 ms settling window as evidence that the
client applied unchanged responses. A delayed network thread can make the
negative notification assertion pass before that delivery happens. Prefer an
explicit test-only completion/barrier mechanism; also observe the `refreshed`
entity to assert that actual changes (especially detail-only plan changes)
produce both an event and a notification. No public refresh-interval knob is
needed; retaining the production 15-second wait is consistent with the brief.

### Other timing candidates outside the L2 diff

`crates/a2m-client/tests/sse.rs:238-251` measures retry time from a server-side
timestamp taken after writing the preceding 503 response. The client can already
have consumed the status and started its backoff before that timestamp, making
the strict lower-bound assertion scheduling-sensitive. The one-second upper
bounds at lines 211 and 249, and the 500 ms resync bounds in
`crates/a2m-client/src/live.rs:454,479,522,575`, also depend on real machine
scheduling. These are pre-existing candidates, not confirmed causes of the
reported failure. Synchronize the measured start with the client transition or
separate virtual-time backoff tests from generously bounded real-I/O tests;
retain the functional retry/cancellation assertions.

## First-Fetch Timeout Assessment

**Yes, the reported user-visible delay warrants a follow-up change, but it is
not a violation of the L2 brief and should not be patched into this report-only
task.** The responsible transport boundary is
`crates/a2m-client/src/lib.rs:41,72-76`: every JSON GET has a 10-second total
request/body timeout. `app/src/state.rs:109-119` silently retains the last good
data on failure, exactly as specified; before the first success that means an
empty route. If attempts started near 0 and 15 seconds time out, the next attempt
starts near 30 seconds. A warmed-cache success can then populate the view; if
every response needs more than 10 seconds, the route can remain empty
indefinitely. Thirty seconds is not a guaranteed recovery time. A slow Version
request can additionally delay all initial fetching at lines 190-205.

Scope the fix with the client owner: use an evidence-based, bounded JSON-read
timeout suitable for these endpoints (potentially route-specific), and add a
loopback delayed-header/body regression covering a first response beyond ten
seconds, independence from live messages, and cancellation. Do not simply raise
the shared `REQUEST_TIMEOUT`: it also controls TCP connection timeout at
`lib.rs:62` and SSE handshake timeout at `live.rs:226`. Keep those policies
separate. Server cold-cache latency should be investigated by its owner; a
per-route loading/error presentation is a useful separate UI/contract follow-up.
Do not repurpose `status()` for document errors: L2 explicitly reserves it for
the live feed. The exact timeout value cannot be selected from the supplied
anecdote without latency evidence.

## Checks

All Cargo checks ran on the exact target revision with:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR=/home/orca/projects/open-agent2mind/target
```

- `cargo test --workspace`: passed (including 25 connection tests).
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo fmt --check`: passed.
- `cargo test -p app --test live_connection`: 10 additional complete runs passed,
  25 tests each, about 15.33 seconds per run.
- `cargo test -p a2m-client --test sse`: 5 additional complete runs passed,
  5 tests each, about 20.18 seconds per run.
- `ITERATIONS=100 cargo test -p app --test live_connection reconnect_`:
  passed all 4 matched tests, 100 GPUI scheduler seeds per test (400 executions),
  6.01 seconds.
- `ITERATIONS=500 cargo test -p app --test live_connection sequence_gap_resyncs_and_duplicate_data_does_not_notify`:
  passed across 500 GPUI scheduler seeds, 21.40 seconds.
- `git diff --check d9bae8b...d3f212b9f4794835af77adfe62499a00609a0af6`: passed.

Checkout: `/tmp/kilo/oa2m-live-l2-target` (detached HEAD at the exact target).
Build cache: `CARGO_TARGET_DIR=/home/orca/projects/open-agent2mind/target`.
Toolchain: cargo 1.100.0 / rustc 1.100.0 on Linux. Target checkout remains clean.
The repeat/stress runs also set `RUST_BACKTRACE=1`. `ITERATIONS` behavior was
checked in the installed GPUI 0.3.15 `src/seeds.rs`; it runs consecutive scheduler
seeds rather than changing the implementation. All network tests used their
ephemeral loopback fake servers. No test was modified, skipped, or weakened.

## Not Verified

- The real server, SSH tunnel, Windows runtime, and actual cold-fetch latency
  were not exercised. No request was made to the real server or port 7417.
- No new delayed-response test or timeout fix was written: this task permits
  only the report file. Timeout conclusions above are source analysis, not a
  new measured reproduction of the approximately 30-second symptom.
- The unidentified earlier workspace exit 101 remains unexplained. One complete
  workspace run, ten extra app connection-suite runs, five extra client SSE-suite
  runs, and the focused seed sweeps passed; this is not proof against an OS-level
  race or resource-load-dependent failure. The original failing test/log would
  be needed to attribute it conclusively.
- CI and exhaustive scheduling/load coverage were not verified. No push, merge,
  rebase, commit, or branch switch was performed. Only this report is changed in
  `agent/kilocode/oa2m-live-l2-review`.
