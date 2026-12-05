# Independent review: Phase-1 foundation and wave 1 (T0–T3)

Reviewed `git diff 8bc75c7 c6c1f3894cc708d21758e3956c3519b1f9defba0 -- Cargo.toml crates tools .github` against plan `oa2m-phase1` revision 1 and PRD §5 (R6–R8, R15).

## Verdict

**reject.** The implementation is well structured and its current unit tests pass, but four blocking issues remain: automatic redirects escape the route allowlist, a stalled SSE body can prevent all recovery, repeated SSE body failures never reach polling fallback, and reducer resync requests are not acted upon by the client. These violate explicit R6/R8/R15 behavior rather than merely missing test coverage.

## Findings

### W1-01 — Automatic redirects bypass the `Route` allowlist (blocking)

`crates/a2m-client/src/lib.rs:60-62` builds reqwest with its default redirect policy. Reqwest 0.12.28 follows up to ten redirects automatically; neither `get` nor `open_stream` validates the redirected URL against `a2m_api::Route`.

Concrete failure: a server or reverse proxy answers `GET /api/state` with `302 Location: /api/capabilities/validate-assignment?agent=x&jev=1`. Reqwest issues a second GET to that path even though no `Route` represents it; on the same origin it also retains the bearer header. The latter agent2mind route can invoke JEV (`agent2mind/src/server.mjs:658-678`), so this is not just an abstract URL-construction concern. The private `.get()` builder does guarantee that explicitly constructed requests use GET, but it does not establish the requested “no route outside `a2m_api::Route`” guarantee. Disable redirects or validate every redirect target against the allowed origin and route set.

### W1-02 — A half-open or silent SSE connection can hang forever (blocking)

`crates/a2m-client/src/live.rs:117-118` awaits body chunks without any read or heartbeat deadline. The ten-second timeout at `crates/a2m-client/src/live.rs:154-158` covers only the handshake, and no TCP/read timeout is configured at `crates/a2m-client/src/lib.rs:60-62`.

Concrete failure: the workstation sleeps, or a proxy silently drops its upstream connection while leaving the client TCP connection half-open. `chunks.next().await` then remains pending even though the server's 15-second heartbeats have stopped. The loop never reaches reconnect/backoff or polling, and the last emitted status remains `Live`. This directly violates R15's sleep/network-drop recovery requirement. Add an idle deadline tied to the heartbeat interval and treat expiry as a stream failure.

### W1-03 — Repeated SSE body failures never trigger polling fallback (blocking)

`crates/a2m-client/src/live.rs:109-118` resets `failed_connects` to zero as soon as response headers arrive. Body EOF, chunk errors, and JSON decode failures at `crates/a2m-client/src/live.rs:117-134` do not increment it; only `open_stream` errors do so at line 136.

Concrete failure: a proxy or server repeatedly returns `200 text/event-stream` and then closes the body, or returns one malformed event before closing. Every reconnect obtains headers again and resets the counter, so `failed_connects >= 3` at line 48 is never reached and `/api/live/state` polling is never attempted. Count unsuccessful stream sessions toward fallback, resetting the counter only after a suitably established/valid stream rather than after headers alone.

### W1-04 — `ResyncNeeded` does not force a resync and the cursor advances anyway (blocking)

The reducer correctly detects a boot change or sequence gap at `crates/a2m-model/src/lib.rs:117-123`, but only returns `Applied::ResyncNeeded`. Independently, the client calls `cursor.observe` and emits every decoded message at `crates/a2m-client/src/live.rs:131-132` (and at lines 93-100 for polling). No client path consumes `Applied`, requests a fresh snapshot, or stops advancing the cursor after rejected input.

Concrete failure: after snapshot seq 10/boot A, an SSE peer sends patch seq 12/boot A, or patch seq 11/boot B. `LiveStore` rejects it and requests resync, but the client has already advanced its cursor to seq 12 and/or boot B and continues listening. The store remains at its old state while the transport emits later incremental messages, and no fresh snapshot is requested; only an unrelated server snapshot or an external consumer recreating the stream would recover it. Ordering validation and resumption must share accepted cursor state, and `ResyncNeeded` must trigger a snapshot-producing reconnect/poll before further incremental messages are accepted.

### W1-05 — An SSE heartbeat with an `id` advances the reconnect cursor (should-fix)

`crates/a2m-client/src/live.rs:205-211` calls `self.set_id(id)` before matching the message type and returning for `Heartbeat`. Thus the early return protects only `boot`, not `last_id`.

Concrete failure: a heartbeat carrying `id: 999` changes `last_id` to 999; the next stream request sends `Last-Event-ID: 999`, contrary to the explicit heartbeat-cursor invariant. The current agent2mind server omits IDs from heartbeats (`agent2mind/src/server.mjs:623-627`), so its present output does not trigger this, but the client-side guarantee is not implemented. Return for heartbeats before calling `set_id` and add an ID-bearing heartbeat test.

### W1-06 — An explicit `coordination: null` patch preserves stale coordination (should-fix)

`crates/a2m-api/src/live.rs:241-242` models the field as `Option<Value>`, which conflates an absent field with an explicitly null field. `crates/a2m-model/src/lib.rs:55-57` updates coordination only for `Some`.

Concrete failure: coordination changes from an object to null. Agent2mind's reducer treats null as a supplied value and emits it (`agent2mind/src/live-state.mjs:723-727`, with the patch field at line 772), but `a2m-model` interprets the resulting `coordination: null` exactly like an omitted field and retains the old object indefinitely. The current built-in collectors normally return an object, but the live-feed contract supports this transition. Use a presence-aware representation so omitted and explicit null remain distinct.

### W1-07 — Linux CI does not establish the required lavapipe environment (should-fix)

`.github/workflows/ci.yml:16-26` runs formatting, clippy, and tests, but contains no Mesa/lavapipe installation or software-renderer setup. The T3 acceptance row explicitly requires Linux `cargo test` with lavapipe, and PRD R2 requires behavior/render tests to run there with lavapipe.

Concrete failure: when T4–T6 add GPUI render tests, this job either fails during renderer initialization on the headless runner or runs without the mandated lavapipe configuration. The current GPUI-free tests pass, so this gap is not visible yet. Add and exercise the renderer setup before relying on this workflow for the view wave.

## Checks performed

- Read all 23 files in the requested diff; no implementation files were edited.
- Compared live wire types and state transitions with agent2mind `src/live-state.mjs` and `src/server.mjs:578-639`; also checked the concrete plan, assessment, log, fleet, coordination, and notices route shapes used by T0/T2.
- Audited explicit request construction: all public client operations start from `Route` and use GET; dynamic path/query values are percent-encoded. Checked reqwest 0.12.28's actual default redirect behavior, which exposed W1-01.
- Traced `Last-Event-ID`, polling `since`/`boot`, heartbeat, snapshot replacement, duplicate/gap handling, reconnect/backoff, polling fallback, and return-to-stream paths across both `a2m-client` and `a2m-model`.
- Searched token and panic paths. `Config`, `Client`, and their own error types do not derive `Debug`; the token is attached only with `bearer_auth`, configuration errors use static messages, and HTTP status errors retain only the status code. No token-in-log/error/Debug leak was found in the reviewed code. The production `expect` and `unreachable!` sites are not reachable from network input under their enclosing invariants.
- Checked workflow triggers, permissions, commands, and secret usage. Linux formatting/clippy/tests, a separate Rust 1.92 check, and Windows release build/tests are present; no job requires repository secrets.
- `cargo test --workspace`: passed, 43 tests total (6 API, 19 client, 18 model), plus doc-tests.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo fmt --check`: passed.

## Unverified areas

- No real GitHub Actions run was inspected. The local machine has only Rust 1.100.0 installed, so the Rust 1.92 job and `windows-latest` build were reviewed statically rather than executed.
- No live agent2mind server or fake SSE integration server was exercised. Actual packet loss, proxy behavior, reconnect storms, replay-gap recovery, and workstation suspend/resume remain runtime-unverified; the findings above follow from the cited control flow.
- Token handling was audited statically in application code and request construction, not by capturing production logs or all dependency-internal diagnostics.
- No GPUI application or render tests exist in this diff, so lavapipe rendering and UI behavior were not executed.
