# Independent review: oa2m-live L1

Reviewed `d3fbf1f65c1935fe69a452a410580ad9c8f0ff94...a6da5a5` against `tasks/oa2m-live-l1-connect.md`, with `a2m-client` and `a2m-model` read as supporting context.

**Verdict: changes-needed.**

## Blocking findings

1. **`app/src/state.rs:122` — the app does not compile because `Stream` is not in scope.**
   `Client::live` returns `impl futures_core::Stream`, but `stream.as_mut().poll_next(cx)` is a trait method and this module imports neither `futures_core::Stream` nor another trait providing `poll_next`. Building the app or `app/tests/live_connection.rs` therefore fails with E0599 (`no method named poll_next found ... items from traits can only be used if the trait is in scope`), before any of the new tests can run. A standalone `rustc` probe using the same opaque-`impl Trait` method-call shape reproduced E0599. Resolve this within the brief's dependency constraints; adding an unapproved direct dependency would be a separate scope change.

## Nonblocking suggestions

1. **`app/tests/live_connection.rs:390-393` — remove a scheduling-dependent notification assertion.**
   `server.request` returns as soon as the resync request is visible. The preceding `Connecting` update can already be queued in the Tokio channel without the GPUI receiver having applied it, especially when the network thread runs just after `cx.run_until_parked()` finishes. In that schedule the next assertions observe two changes rather than three and flake. Wait, with the existing real-time bound, until the resync's `Connecting` state and all three notifications have been observed before asserting the exact counts.

2. **`app/tests/live_connection.rs:323-325` — avoid the released-port race in the unreachable-server test.**
   The test binds port zero, obtains its address, and closes the listener before connecting. Another process can bind that port in the gap, making the result depend on an unrelated listener and causing a timeout or unexpected response. Use a controlled transport failure instead, such as a loopback server that accepts and immediately closes the Version connection.

3. **Add a focused reconnect-isolation case around `app/tests/live_connection.rs:405-433`.**
   The current test proves that replacement and entity drop close their SSE sockets. It does not queue an old-feed update immediately before `connect` and then prove that the update cannot repopulate state after the second feed is active. Such a regression test would directly cover the stale-queued-update guarantee in `AppState::connect`.

## Areas reviewed with no additional blocking findings

- **Secrets:** production changes do not print or log `Config`, its token, or client errors. `app/src/state.rs:163-172` reduces the presentation label to host and optional port, excluding userinfo, path, query, and fragment. The token appearing in `app/tests/live_connection.rs` is a fixed fake value used to verify the Authorization header.
- **Lifecycle and UI:** network I/O is on a named OS thread with a current-thread runtime; the GPUI task is retained on `AppState`. Dropping that task drops the receiver, and `updates.closed()` cancels requests, retry sleeps, and stream reads without joining the thread on the UI. Explicit replacement uses a new channel, preventing old senders from writing into the new feed.
- **Reconnect/resync and status:** `LiveStore::apply` drives updates, `ResyncNeeded` calls `resync`, and all `StreamStatus` variants map to the corresponding `ConnectionStatus`. Status-only loss updates do not clear the last snapshot; a sequence gap leaves the last good data in place while requesting a fresh snapshot.
- **Sample isolation and notifications:** every explicit `connect` resets all domain fields, including sample-only fields. Status and message updates coalesce duplicate values and emit `cx.notify()` plus `StateEvent::Changed` only for an actual state change.

## Not checked / verification limits

- Per the review instructions, I did **not** run `cargo test`, `cargo clippy`, or `cargo fmt`; the project's actual compiler, test, lint, and formatting results remain unverified. `git diff --check d3fbf1f...a6da5a5` passed.
- I did not run the app against a real agent2mind server or SSH tunnel, on Windows, or with real credentials. Real payload compatibility, manual rendering, and end-to-end tunnel behavior are unverified.
- Thread-spawn failure and Tokio-runtime-construction failure paths were inspected statically but not exercised.
- The standalone compiler probe checked only Rust trait-method resolution; it was not a project build.
