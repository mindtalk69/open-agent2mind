# R2 — T4a app shell independent review

**Verdict: reject** — A-01 leaves a required CI job without the native dependencies needed by the newly added workspace member.

## Findings

### A-01 — blocking — `.github/workflows/ci.yml:45-50`

Adding `app` to the workspace makes the `msrv` job's `cargo check --workspace` compile GPUI too, but only the `linux` job receives `Install GPUI build deps`. On a clean Ubuntu CI runner, the `msrv` job therefore reaches GPUI's native `pkg-config`/build-script requirements without the Wayland, XKB/X11, ALSA, and related development packages and fails before completing the check. The implementation brief says CI does not already have these packages, so this is a newly exposed CI break, not merely an optional hardening step.

**Suggested fix:** install the same GPUI build dependencies in `msrv` before `cargo check --workspace`, or deliberately limit that job to the three pre-existing crates if the app is not meant to be covered by MSRV checking. Because the brief explicitly marks the `msrv` job out of scope, the orchestrator should amend the brief/scope for either correction.

### A-02 — nit — `Cargo.toml:27`

The manifest ends with an extra blank line. `git diff --check a54a035d165e88f4639a8eb8ac63aa0976fe72a2 bc9746fb52ac5aa54fac3f2d3ef09f345873f04f` exits 2 with `Cargo.toml:27: new blank line at EOF.`

**Suggested fix:** remove the surplus blank line, leaving exactly one final newline.

## Checks performed

- Read `tasks/agent-agy-app-shell.md` and reviewed the complete diff from `a54a035d165e88f4639a8eb8ac63aa0976fe72a2` to `bc9746fb52ac5aa54fac3f2d3ef09f345873f04f` against its scope and acceptance criteria. All 13 changed files are in the brief's `Files:` allowlist; no `crates/`, `docs/`, or `tasks/` implementation files changed.
- `cargo build -p app` — passed. The first invocation was terminated by the 120-second tool limit while compiling GPUI; rerunning the same command with a longer timeout completed successfully in 6m30s.
- `cargo test -p app` — passed: `samples_parse` and `sidebar_switches_views`, 2 passed and 0 ignored.
- `cargo clippy --workspace --all-targets -- -D warnings` — passed with no warnings.
- `cargo fmt --check` — passed.
- `cargo test --workspace` — passed: 58 tests total (56 pre-existing plus 2 app tests), 0 failed and 0 ignored.
- `cargo tree -p app -e normal --depth 1` — confirmed the app's direct runtime dependencies are exactly `a2m-api`, `a2m-model`, `gpui-kit 0.12.0`, `serde`, and `serde_json`; no direct `reqwest` or `tokio` dependency was added.
- Compared base/head `Cargo.lock` package entries programmatically — no existing package was removed and no previously resolved version was replaced. The large lockfile growth consists of GPUI transitive packages and additional versions required alongside existing ones.
- Inspected the embedded-sample panic/indexing paths — live/fleet table counts match their backing vectors, the virtual list has matching 500-element data and size vectors, and Plans selection uses an index generated from the same fixed row vector and resolves the selected plan by ID. The supplied samples make these paths safe; sample parsing is covered by tests.
- `git diff --check a54a035d165e88f4639a8eb8ac63aa0976fe72a2 bc9746fb52ac5aa54fac3f2d3ef09f345873f04f` — failed only for A-02.

## Unverified areas

- The actual interactive window and visual layout were not exercised with `cargo run -p app`; only the headless GPUI interaction test ran. Windows/GPU behavior was not tested on this Linux host.
- GitHub Actions jobs were not executed remotely. A-01 is based on the workflow definitions and the brief's statement that CI lacks the GPUI native packages, not on an observed remote run.
- `elapsed` was exercised with the supplied same-day UTC fixture (`5m 00s`). Offset timestamps, cross-midnight durations, and malformed timestamps were not separately tested; the implementation deliberately renders `—` for those unsupported cases.
