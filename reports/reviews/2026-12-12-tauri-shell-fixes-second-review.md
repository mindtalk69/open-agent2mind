# Tauri Shell Fixes: Second Independent Review

## Verdict

**accept**. All three original blocking findings remain CLOSED; no new blocker found.
Reviewed `5fcd7f08b58c68736315f622d9077df30c724fd0..ab8c9c299f77a52cb7a99f00ce5fb8eaa8234b02`.
The review target contains fix merge `b25f4ca` and codebuddy's report. Citations below refer to that HEAD.

## Findings 1-3

### 1. Cross-server credential isolation: CLOSED

- `crates/a2m-connect/src/store.rs:87-91,123-129` stores origin and token together in the keychain. `:97-107` returns the token only when the binding matches the normalized configured origin; malformed, legacy, and mismatched secrets yield an empty token.
- `crates/a2m-connect/src/store.rs:110-135` performs fallible set/clear before changing `server.json`. Failed keychain operations preserve the previous file; a subsequent disk failure cannot expose the replacement origin's token through the old file. `:46-50,140-146` propagates deletion failures, including Forget.
- Passing regressions at `crates/a2m-connect/tests/store.rs:187-308` cover other-origin/legacy/malformed values, failed set/clear/Forget, and reload after a disk-write failure. Disk serialization remains server-only (`src/store.rs:81-85,112-115,132-135`; tests `:89-118`).

### 2. Open-server token exposure: CLOSED

- `crates/a2m-connect/src/connect.rs:70-88` distinguishes exactly 302 (`Authenticated`) from exactly 200 (`Open`) and rejects other statuses.
- `tauri/src/lib.rs:36-41,74-100` carries that outcome into navigation: `Open` always receives a query-free URL, regardless of supplied or reused token, and remembering an open server clears the stored token (`:84-86`).
- Passing coverage: `tauri/src/lib.rs:181-205` checks supplied/saved tokens for `Open` and encoded authenticated navigation; `crates/a2m-connect/tests/connect.rs:125-137,172-197` checks outcomes, 301/204 rejection, and a nonempty token receiving 200.
- The probe still sends the effective token to the selected server; this fix prevents its inclusion in the subsequent open-server dashboard URL, not in preflight.

### 3. Leading-scheme detection: CLOSED

- `crates/a2m-connect/src/connect.rs:32-41` recognizes only a valid leading scheme before `://`; scheme-like text after path/query/fragment or host-port delimiters does not suppress the default HTTP prefix.
- `crates/a2m-connect/src/connect.rs:42-55` retains the HTTP(S) allowlist and strips userinfo/path/query/fragment. Passing regressions at `crates/a2m-connect/tests/connect.rs:76-102` cover all three discarded URL components and continued FTP rejection.

## Changes from d4ba06b

No conclusion changes. Read the prior report directly with `git show`, without modifying its branch.
`git diff --stat 4f1bcee3d3a01e5d464b368329e9a8a5b5c05844..HEAD` shows only codebuddy's 42-line report; implementation and tests are identical to the previously reviewed fix head.
This review replaces the earlier pinned-head verification with fresh checks on merged HEAD `ab8c9c2`; the three closures and absence of new blocking issues stand.

## Disagreements with codebuddy

None on closure, verdict, or the nonblocking no-Remember behavior. At `tauri/src/lib.rs:90-93`, failed keychain clearing prevents navigation rather than falsely claiming saved credentials were forgotten; this is fail-closed with an availability cost.
Coverage qualification applies to both reports: open-server tests exercise URL construction and saved-token selection, not a running webview or the full IPC command.

## Checks performed

- `git status --short --branch`, `git rev-parse HEAD`, `git log --oneline -10`: clean initial tree, requested branch, and target/merge history confirmed.
- `git show d4ba06b:reports/reviews/2026-12-12-tauri-shell-fixes-kilocode.md`: read successfully; compared original findings, codebuddy report, complete fix diff, affected source, and tests.
- `git diff 5fcd7f08b58c68736315f622d9077df30c724fd0..HEAD -- crates/a2m-connect tauri`: inspected; no removed/disabled tests or newly introduced production panic paths found.
- All Cargo test/clippy commands below used `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`.
- Root: `cargo test -p a2m-connect`: exit 0; 24 connection tests and 17 storage tests passed, zero failures. Unit/doc targets with zero tests passed.
- Then in `tauri/`: `cargo test && cargo clippy --all-targets -- -D warnings`: exit 0; 4 shell tests passed, zero failures; binary/doc targets passed; clippy had no warnings/errors. Separate working-directory invocations preserve the requested command order.
- Root: `cargo clippy -p a2m-connect --all-targets -- -D warnings`: exit 0.
- Root: `cargo fmt --check -p a2m-connect`; `tauri/`: `cargo fmt --check`: both exit 0.
- `git diff --check 5fcd7f08b58c68736315f622d9077df30c724fd0..HEAD`: exit 0.
- `test -s reports/reviews/2026-12-12-tauri-shell-fixes-second-review.md && echo report-ok`: exit 0, `report-ok`; report is under 80 lines.
- Removed only the three untracked permission manifests generated by the Tauri build. No implementation/test source was edited; this report is the sole deliverable.

## Not verified

- Live OS-keychain failures; failure-ordering proof uses the fault-injecting test store, not native keychain fault injection.
- GUI/dashboard rendering, live webview redirects/cookies, runtime remote-IPC rejection, menu interactions, or post-probe navigation recovery.
- Windows/WebView2, actual GitHub Actions runs, live external HTTPS/DNS/IPv6 servers, or the full root-workspace suite. Acceptance is limited to the three fixes and their merged regression surface.
