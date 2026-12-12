# Tauri Shell Fixes: Independent Re-review

## Verdict

**accept**

All three blocking findings in `reports/reviews/2026-12-12-tauri-shell-kilocode.md`
are resolved. No new blocking issue was found in the fix. Required tests and
Clippy passed on Linux.

Reviewed HEAD `4f1bcee3d3a01e5d464b368329e9a8a5b5c05844` against the supplied
immutable base `5fcd7f08b58c68736315f622d9077df30c724fd0`. The requested
`git diff tauri-shell...HEAD` was run but produced no output: the local
`tauri-shell` ref had advanced to `b25f4ca056a17972600f97fa037f66566c344193`.
Therefore the substantive review used `git diff 5fcd7f0...HEAD`, which contains
five changed files, 313 insertions, and 36 deletions. The worktree initially
was clean, and HEAD matched the supplied fix head.

## Findings 1-3 status

### 1. Server-bound keychain token and failure ordering: resolved

- `crates/a2m-connect/src/store.rs:87-91,123-129` stores the normalized server
  origin and token together as `BoundToken` in the keychain.
- `crates/a2m-connect/src/store.rs:97-107` deserializes that binding and compares
  it with the configured server's normalized origin before returning a token.
  Mismatched, malformed, or legacy unbound secrets become an empty token.
- `crates/a2m-connect/src/store.rs:110-135` performs the fallible keychain
  set/clear before touching `server.json`. Either keychain failure returns early,
  preserving the previous server file. If a subsequent file write fails, the
  origin check prevents the replacement server's secret from being returned
  for the old server.
- `crates/a2m-connect/src/store.rs:46-50,140-146` treats an absent credential as
  a successful clear but propagates other deletion failures; Forget also leaves
  the server file intact on keychain failure. Production keychain errors remain
  fixed, sanitized strings.
- Passing regression evidence: `crates/a2m-connect/tests/store.rs:187-211`
  covers another origin and legacy secrets; `:213-253` verifies byte-for-byte
  preservation of the old server file and reload after failed set/clear;
  `:255-308` covers failed Forget, disk failure after secret replacement, and
  malformed bindings. The existing disk-shape/token-exclusion tests at `:89-118`
  remain intact and passed.

### 2. Open-server navigation and probe status contract: resolved

- `crates/a2m-connect/src/connect.rs:19-23,70-88` preserves the probe outcome:
  only 302 returns `Authenticated`, only 200 returns `Open`, and all other
  statuses fail (including the retained specific 401/403 errors).
- `tauri/src/lib.rs:36-41,74-95` uses this actual outcome to build the navigation
  URL. An open server always receives a token-free dashboard URL, whether the
  effective token was supplied or reused from storage. When remembering an open
  server, the stored token is cleared rather than retained (`:84-86`).
- Passing regression evidence: `tauri/src/lib.rs:181-205` asserts no query for
  both supplied and saved nonempty tokens with `Open`, and preserves encoded
  token launch behavior for `Authenticated`.
  `crates/a2m-connect/tests/connect.rs:125-137,172-197` verifies 200/302 outcomes,
  rejects 301 and 204, and tests a nonempty token against a 200 response.
- The preflight still sends the effective token to the selected server; the fix
  removes it from the subsequent open-server webview navigation, as required.

### 3. Leading-scheme detection: resolved

- `crates/a2m-connect/src/connect.rs:32-41` recognizes `://` as an explicit
  scheme only when all preceding input is a valid leading scheme name. A path,
  query, fragment, or host-port delimiter prevents later scheme-like text from
  being mistaken for that leading scheme. Scheme-less addresses receive HTTP.
- `crates/a2m-connect/src/connect.rs:42-55` still permits only HTTP/HTTPS and
  discards userinfo, path, query, and fragment.
- Passing regression evidence: `crates/a2m-connect/tests/connect.rs:76-102`
  covers the reported query example, scheme text in a path and fragment, and
  continued rejection of `ftp://h`. Existing uppercase-scheme, HTTPS/port,
  userinfo, and IPv6 cases were preserved and passed.

## New issues

No new blocking issue found in the reviewed diff.

- No new token logging or unsanitized native credential/navigation diagnostics
  were introduced. Keychain errors are sanitized at
  `crates/a2m-connect/src/store.rs:39-50`; request errors retain `without_url()`
  at `crates/a2m-connect/src/connect.rs:91-94`; dashboard navigation errors use
  a fixed string at `tauri/src/lib.rs:99-103`.
- The disk payload remains the server-only `ServerFile`, serialized before the
  keychain payload is built (`crates/a2m-connect/src/store.rs:81-91,110-135`).
  Neither the final file nor its temporary file receives `BoundToken`.
- No panic, unwrap, or expect was added to non-test code. Added unwraps and
  assertions in `tauri/src/lib.rs` are inside the `#[cfg(test)]` module at
  `:177-178`.
- No test was removed, disabled, or weakened. Existing probe assertions now
  assert the specific outcome instead of `Ok(())`; the stored-secret assertion
  now checks the exact bound JSON; Forget tests now also require success.

## Checks performed

Read the earlier review, the complete five-file fix diff, and the affected
production and test files. Ran the required shell commands:

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test -p a2m-connect && (cd tauri && cargo test && cargo clippy --all-targets -- -D warnings)
```

Result: exit 0. Relevant output, in execution order:

```text
Finished `test` profile [unoptimized] target(s) in 22.97s
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
Finished `test` profile [unoptimized] target(s) in 1m 25s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
Finished `dev` profile [unoptimized] target(s) in 53.18s
```

The crate unit/doc-test targets and shell binary/doc-test targets with zero tests
also passed. Tauri Clippy emitted no warnings or errors.

Additional checks:

- `cargo clippy -p a2m-connect --all-targets -- -D warnings`: exit 0;
  `Finished \`dev\` profile [unoptimized + debuginfo] target(s) in 26.70s`.
- `cargo fmt --check`, run at the root and separately in `tauri/`: both exit 0,
  no output.
- `git diff --check 5fcd7f0...HEAD`: exit 0, no output.
- `git status --short`, branch, and commit checks established the clean initial
  tree, requested review branch, target HEAD, and moved comparison ref.
- Required report check:

```bash
test -s reports/reviews/2026-12-12-tauri-shell-fixes-kilocode.md && echo report-ok
```

Result: exit 0, output `report-ok`.

Verification limits: no live OS-keychain failure injection, GUI/webview execution,
Windows build, or full root-workspace suite was performed. Storage failure proof
uses the passing fault-injecting SecretStore tests; dashboard URL proof uses unit
tests plus tracing the production command's outcome-to-navigation path. These
checks do not establish live redirect/cookie behavior or post-probe network
recovery. Those pre-existing unverified areas are not new blockers in this fix.

Only this report is the review deliverable. No implementation or test source was
edited. The three untracked permission manifests generated by the required Tauri
build were removed after verification to restore the initial source-tree state.
