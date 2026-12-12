# Independent Review: Tauri Shell

## Verdict

**changes required**

Reviewed `main...HEAD -- crates/a2m-connect tauri .github Cargo.toml` with main at
`ec04ebddb25dcd956fb10ae20d780e84283152db` and HEAD / `tauri-shell` at
`8103043e2614382a5576d56d65d3b4ad3ebac185`. Reviewed against the design and
implementation plan dated 2026-12-12, especially Global Constraints and Review
Focus. Findings below are source-traced; no production files or tests were edited.

## Blocking findings

### 1. P1: A failed keychain update can send the previous server's token to a new server

**Location:** `crates/a2m-connect/src/store.rs:99-115`, particularly line 108;
`store.rs:89-96`; `tauri/src/lib.rs:59-69`.

`save` replaces `server.json` before updating the single shared keychain entry.
Given a saved server A / token A, connecting to server B / token B with Remember
enabled writes B to disk even if `secrets.set` fails and leaves token A intact.
On a later launch, after the keychain becomes readable again, `load` returns
server B / token A. The shell's same-server comparison then passes because the
loaded server is B, and the automatic probe sends A's credential to B. The empty
token branch has the same risk because `clear` silently ignores deletion errors
and `save` reports success. This is a credential-isolation failure, not merely a
failed preference save.

**Concrete fix:** Bind the origin and token together in the keychain value and
validate that origin against `server.json` before returning any saved token.
Make failed set/delete operations fail closed rather than treating the existing
unbound secret as belonging to the new origin. Merely reversing the two writes
still leaves mismatched credentials possible when the second write fails. Add
fault-injecting SecretStore tests for failed replacement, failed clearing, and
reload after each failure; assert that no token can be returned for another origin.

### 2. P1: A no-token server leaves a supplied or saved token readable by dashboard JavaScript

**Location:** `crates/a2m-connect/src/connect.rs:71-75`;
`tauri/src/lib.rs:68-86`.

The probe collapses HTTP 200 and HTTP 302 into the same `Ok(())`, and the shell
then always navigates with `effective_token`. If a loopback server has no
`A2M_TOKEN`, but the user supplies a token or the shell reuses one saved before
authentication was disabled, the server responds 200 without stripping the query.
The dashboard consequently loads at `/?token=...`, where its scripts can read
`location.search`; same-origin requests can also carry that URL as their Referer.
The actual server source confirms the redirect only occurs when `TOKEN` is
nonempty (`/home/orca/projects/agent2mind/src/server.mjs:576-580`), whereas static
dashboard serving at lines 1929-1935 does not remove the query. This violates the
token-not-exposed-to-the-page requirement and the plan's 200/empty-token case.

**Concrete fix:** Preserve the probe outcome (authenticated redirect versus no
token required). For a 200/no-token outcome, navigate to the normalized origin
without a token query; only use the token-bearing launch URL for the authenticated
redirect handshake. Add coverage for a nonempty supplied token and a reused saved
token against a no-token server, asserting that the final dashboard URL has no
token. Consider accepting only the contract's 200 and 302 rather than all 2xx/3xx.

### 3. P2: Scheme detection examines the discarded query/path and rejects valid scheme-less addresses

**Location:** `crates/a2m-connect/src/connect.rs:26-33`.

`input.contains("://")` is not a leading-scheme check. For example,
`mlk-server:3000/?next=https://example.com` is supposed to normalize to
`http://mlk-server:3000/`, but the query's `https://` prevents the HTTP prefix
from being added. Parsing treats `mlk-server` as the scheme and the allowlist
returns `InvalidUrl`. A pasted `?token=` value containing `://` has the same
problem, despite the requirement to discard that query and let the token field win.

**Concrete fix:** Recognize an explicit scheme only at the beginning of the
address, preserving rejection of explicitly unsupported schemes; otherwise prepend
HTTP. Add regression cases combining a scheme-less host/port with `://` inside
the path, query, and fragment.

## Non-blocking suggestions

- `tauri/src/lib.rs:90-95`: `navigate` acknowledges an asynchronous navigation,
  not a completed HTTP load. Add navigation-failure recovery to the bundled manual
  connect page for a server disappearing after a successful probe or a webview-only
  TLS/network failure. The preflight tests do not establish this behavior.
- Add explicit bracketed IPv6 normalization cases (`[::1]:3000`,
  `https://[::1]:3443/path?token=old`) and fault-injected keychain/config-directory
  coverage. Existing tests cover userinfo removal, HTTPS/port retention, query
  stripping, encoding, closed ports, 401, 403, and 500, but not these combinations.
- `store.rs:35-36,46-49,118-120`: keychain read/delete and config-file deletion
  failures are suppressed. Surface sanitized failure information so Forget cannot
  appear successful when credentials remain, and a locked keychain is not presented
  merely as a bad token. Never forward native keychain diagnostics.

## Checks performed

- Ran `git status --short --branch`, `git rev-parse main HEAD tauri-shell`,
  `git log main..HEAD --oneline`, and the requested scoped diff. Initial tree was
  clean and HEAD matched the review target.
- Ran the exact required command:

```bash
cargo test -p a2m-connect && (cd tauri && cargo build && cargo clippy --all-targets -- -D warnings)
```

Result: passed. Relevant output:

```text
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 46s
Finished `dev` profile [unoptimized + debuginfo] target(s) in 59.98s
```

- `cargo clippy -p a2m-connect --all-targets -- -D warnings`: passed;
  output ended ``Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.97s``.
- `cargo fmt --check` at the root and separately in `tauri/`: both passed with no output.
- `node --check tauri/ui/connect.js`: passed with no output.
- `git diff --check main...HEAD -- crates/a2m-connect tauri .github Cargo.toml`:
  passed with no output.
- Additional `cargo test` in `tauri/`: passed; output included
  ``Finished `test` profile [unoptimized + debuginfo] target(s) in 4m 40s`` and
  `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`.
  Binary unit tests and doc-tests each ran zero tests successfully.
- Ran the exact report check
  `test -s reports/reviews/2026-12-12-tauri-shell-kilocode.md && echo report-ok`:
  passed, output `report-ok`.
- Static IPC check: the sole capability has `local: true`, window `main`, and no
  `remote`; build.rs declares ACL permissions for all three custom commands.
  No alternative grant or plugin was found in the reviewed shell. Also inspected
  installed Tauri 2.13.0's origin/ACL enforcement in `src/webview/mod.rs:2198-2262`.
  A bridge object's presence is not itself permission to invoke a command.
- Static token/error check: server.json serializes only the normalized origin;
  userinfo/query/fragment are discarded. Reqwest errors use `without_url`,
  keychain set errors and launch-navigation errors use fixed messages, and
  `saved_server` returns no token. No direct token logging was found. Findings 1
  and 2 prevent an overall token-safety acceptance.
- Static failure-path check: failed probes precede saving/navigation, and the local
  page displays their error and re-enables Connect. The 403 message includes the
  `A2M_TOKEN` hint. Missing config directory produces a fixed error when remembering;
  connecting without Remember can proceed without a config directory. Keychain
  write failure returns a sanitized error, but leaves the inconsistent state in
  finding 1.
- Static CI check: `.github/workflows/ci.yml` changes are 50 additions, zero
  deletions, entirely after the existing jobs. The existing `linux` job is unchanged.
  The new Linux job compiles/tests `tauri/`; the Windows job builds its release
  executable and explicitly runs root `cargo test -p a2m-connect`. Root workspace
  configuration excludes `tauri/`.

## Not verified

- GUI execution, dashboard rendering, real webview cookie/redirect behavior,
  menu interactions, runtime remote-IPC rejection, and post-probe navigation failures.
- Windows builds, Windows Credential Manager, WebView2, installation artifacts,
  or actual GitHub Actions runs. CI review here is static, not a claim of green CI.
- Real locked/unavailable keychain or absent-config-directory execution; storage
  findings are deterministic source traces, not injected runtime tests.
- Live HTTPS/DNS/IPv6 connections and the full root workspace build/test suite.
  Required targeted tests/build/clippy were run on Linux with Rust/Cargo 1.100.0.

Only this report is included in the review commit. The three untracked permission
manifests generated by these builds were removed after verification; implementation
files remain unchanged.
