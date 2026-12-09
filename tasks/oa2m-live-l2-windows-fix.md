# Task: oa2m-live L2 fix - connection tests abort on Windows

CI (windows) aborts `app --test live_connection` with exit 0xc0000409 after several tests pass; linux passes.
Review finding: tasks/reviews/oa2m-live-l2-review.md, "Timing-sensitive fake-server operations".

Files: app/tests/live_connection.rs
Capabilities: Rust, tests. Impact: low (test code only).

## Likely cause (confirm by reading; you cannot run Windows)
The fake `Server` thread unwraps reads and writes on sockets the client may already have cancelled (Windows reports
ConnectionReset/ConnectionAborted where Linux often succeeds). The thread panics, then `Drop` does `join().unwrap()`,
which panics again while unwinding and aborts the process. Also: a socket accepted from a non-blocking listener is
itself non-blocking on Windows (not on Linux), so the blocking `read_exact` of the request and `write_to` of replies
must call `set_nonblocking(false)` first.

## Change
- Set accepted sockets to blocking before reading the request and writing blocking replies.
- A client disconnect (BrokenPipe, ConnectionReset, ConnectionAborted, UnexpectedEof) on one connection drops that
  connection only. Handle WouldBlock/partial writes on non-blocking sockets correctly. Other errors still fail.
- `Drop` must never panic while already panicking (`std::thread::panicking()`), so a real failure is reported.

## Rules
Test file only. Do not delete, skip, ignore, cfg-out or weaken any test or assertion. No new dependencies.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test -p app --test live_connection   # 5 times
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
