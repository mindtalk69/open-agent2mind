# oa2m-arch-s5-review — Architecture motion and fx

Range reviewed: `598e9c4..e44c17d` (S3b, S4b-1 and S4b-2).

## Verdict

**Reject.** The pure models are generally close to the JavaScript, but the view can attribute another project's task to the visible agent, and its frame gates do not enforce the reduced-motion/frozen-field contract. Those are behavioral defects, not just missing test coverage.

## Blocking findings

### 1. Packets are not scoped to the selected project

- **Location:** `app/src/views/architecture.rs:502`, `app/src/views/architecture.rs:524-552`
- **What is wrong:** `observe_motion` passes every task from `state.runs()` to `observe_tasks`. The latter diffs every task and chooses a route solely by `task.agent`; it never checks `task.project` against `project_name`.
- **Failure scenario:** While the map shows project A with a `codex` card, a `codex` task belonging to project B changes Queued → Running. The native map draws `dispatch:codex` in project A even though that task is not in scope. A terminal transition similarly draws a false `result:codex` packet. This breaks the map's rule that effects represent real changes in the displayed scope.
- **Fix:** Before producing effects, require `self.project_name.is_none() || task.project.as_deref() == self.project_name.as_deref()` (matching `arch_model::exec_counts`). Continue inserting every task into `seen`, including out-of-scope tasks, so a later project change is not treated as backlog. Add a regression with the current project A, a same-named agent, and a B-only Queued → Running task; it must create no packet.

### 2. Reduced motion and a frozen field do not reliably stop frame requests

- **Location:** `app/src/views/architecture.rs:1047-1049`, `app/src/views/architecture.rs:1058-1062`
- **What is wrong:** The packet gate checks reduced motion but not `fx.frozen`. The fx gate checks reduced motion only in its second operand: `self.fx.is_animating(now)` requests frames regardless of reduced motion or frozen state.
- **Failure scenario:** A task/model flash or state shift under reduced motion keeps requesting frames for the effect lifetime. An in-flight packet or live ripple on an Offline/Stale source also keeps the loop alive while the field is frozen. This directly violates the review requirement that no frames be requested in either state.
- **Fix:** Compute connection/frozen state before either scheduling decision and gate both with one predicate such as `allow_frames = !cx.reduce_motion() && !fx.frozen`. Only request ambient/transient frames when that predicate is true; new sends under disallowed motion should take the static path rather than create another animation source. Add scheduling tests with an instrumented request counter for Live, Offline/Stale and reduced motion.

## Non-blocking findings

### 1. A packet is painted during its sender-only phase

- **Location:** `app/src/views/architecture.rs:1093-1115` (phase/opacity originate at `app/src/arch_motion.rs:100-105`, `app/src/arch_motion.rs:133-146`)
- **Problem/scenario:** Every returned phase becomes `PacketPaint`. During the first 320 ms, `Sender` has opacity 1 and head 0, so a stationary head/trail/ghost stack appears at the route origin before travel begins. JavaScript does not create the travelling group until after the sender delay.
- **Fix:** Build packet paint data only for `PacketPhase::Travel` (the recipient phase already has opacity 0 and needs no packet geometry).

### 2. The JavaScript 30 fps cap is not ported

- **Location:** `app/src/views/architecture.rs:1045-1062`, `app/src/arch_fx.rs:16`
- **Problem/scenario:** `FRAME_MS` is never used by the view. A Live field advances and repaints at the display's RAF rate, so a 120 Hz display does roughly four times the intended field work rather than being capped near 30 fps.
- **Fix:** Use `FRAME_MS` to throttle model/paint updates to the reference cadence (with delayed notification/timer support if RAF itself remains display-rate).

### 3. Considerable avoidable work accompanies the expected O(n²) links

- **Location:** `app/src/arch_fx.rs:326-370`, `app/src/views/architecture.rs:1064-1088`, `app/src/views/architecture.rs:1091-1126`
- **Problem/scenario:** At 72 particles the expected 2,556 pair checks are present. In addition, every frame clones the particle vector and constructs link/paint vectors, rebuilds every route, and recomputes each live packet's route plus 7–8 `point_at` walks. Each walk recomputes route lengths and quadratic samples. The whole view element tree is also rebuilt for each requested frame.
- **Fix:** Cache rounded routes and their lengths per layout, reuse frame/paint buffers where practical, and compute packet positions from the cached route rather than rebuilding it for each point.

### 4. Fx scope omits the agent roster used by JavaScript

- **Location:** `app/src/views/architecture.rs:589-615`
- **Problem/scenario:** JavaScript's scope key includes the execution source and agent ids; the Rust snapshot uses only the project name. If a lane is added/removed in the same rebuild that changes an existing card's state or value, Rust emits a shift/flash whereas JavaScript treats the roster change as a new picture.
- **Fix:** Include the execution/source discriminator (if applicable) and ordered agent ids in `FxSnapshot.scope`; project-only clearing can remain in `fx_scope`.

### 5. Animation time uses the wall clock rather than a monotonic clock

- **Location:** `app/src/views/architecture.rs:182-187`, `app/src/arch_fx.rs:304-308`
- **Problem/scenario:** JavaScript uses `performance.now()`. A backwards system-clock adjustment makes Rust's `step` negative and can extend active effects; a forwards jump expires them immediately.
- **Fix:** Use a monotonic `Instant`-based timestamp for motion/fx time.

## Test coverage and the smallest Live-energy seam

Existing tests cover the pure transition rules, packet timing/budgets/bursts and route geometry; pure fx shifts, throttled flashes, scope changes, ripple lifetime/formulas/caps; particle seeding/wrapping/link math; connection mapping; and Offline freezing. View tests cover dispatch/result route selection and project-switch clearing at a model level.

The following item-1/2 behaviors remain untested at the view boundary:

- Cross-project packet suppression (blocking finding 1).
- Actual frame-request counts. Despite its name, `an_idle_map_has_no_packets_and_requests_no_frames` at `app/tests/architecture_view.rs:576-583` only checks packet counts.
- Reduced-motion and frozen-field scheduling, including starting/stopping the continuous Live loop.
- Task/model text changes flowing through `fx_snapshot` into the displayed flash; only the pure controller is tested.
- Sender-phase suppression and actual canvas output for links, scan band and two-ring ripples.

**Jev's Live-test premise is outdated:** no new production seam is needed. `AppState::test_status` already exists at `app/src/state.rs:820` and this same test crate already uses it with `ConnectionStatus::Live` at `app/tests/architecture_view.rs:500`. The smallest additional test should:

1. Set `state.test_status(ConnectionStatus::Live)`.
2. Apply an `arch_doc()` with `capabilities.agents = [{"id":"codex","capacity":{"activeRuns":1}}]` and emit `StateEvent::Changed`, then settle the view. This makes exactly one visible card `CardState::Running` through the existing model path.
3. Assert `fx_field(cx)` returns `energy == 0.35` and `frozen == false` (`0.22 + 1 × 0.13`). A Live/zero-worker variant can assert 0.22.

If a separate scheduling seam is desired, keep it in test support: inject a request counter/clock into the view's frame decision rather than changing `AppState` or the GPUI-free models.

## Checks performed

- Compared `effects_for` with `public/live-store.js`: Running → assign, session Running → Waiting → return, Completed/Failed return plus settle effect, gate/verify handling, and no packet for a dispatch request all match.
- Traced route keys and geometry: assign uses `dispatch:<agent>`; return uses `result:<agent>`; route point order is Hermes → worker and worker → gate, so `reverse: false` is correct. Initial scope/project-switch clearing is present.
- Compared fx constants and formulas for state shifts, flashes, energy, connection mapping, frozen color strength, link reach/alpha, scan movement and two ripple rings. The two-ring formula itself matches.
- Inspected frame lifecycle and per-frame work, including the 72-particle/2,556-pair upper bound.
- Inspected tests and fixtures, including the existing Live status setter and capability-driven Running-card path.
- Project rules: `app/Cargo.toml` pins `gpui-kit = "=0.12.0"`; `arch_motion.rs` and `arch_fx.rs` have no GPUI dependency; interactive element ids are domain-based and stable; the design token test is included in the workspace run below.

## Verification

The reviewer timed out before running the verify step; the orchestrator ran it on each follow-up
(2026-12-11): `cargo test --workspace` (434 passed at `e513419`), `cargo clippy --workspace
--all-targets -- -D warnings` and `cargo fmt --check` clean.

Resolution: both blocking findings and the sender-phase paint fixed in `87fd6b0`
(oa2m-arch-s5-fix); non-blocking clock, 30 fps cap and scope roster in oa2m-arch-s5-followups-a;
route cache in `6252f3e` (oa2m-arch-s5-followups-b); the view-test gaps below in
oa2m-arch-cleanup-tests. The visual check stays with the operator (Windows).

## Unverified areas

- No native window was launched for visual inspection. Actual rasterization, z-order, gradient direction, clipping during scroll, ring/card overlap, perceived flash/shift quality and smoothness remain unverified.
- No profiler or frame-time benchmark was run; performance findings are from code inspection and operation counts.
- Windows behavior, DPI scaling and real high-refresh-rate scheduling were not exercised.
- GPUI tests exercise model/test-support state, not actual GPU pixels; passing tests therefore do not clear the canvas-only findings.
