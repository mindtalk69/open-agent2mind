# Tauri Shell Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Tauri 2 desktop app that asks for an agent2mind server URL + token, checks them, then shows the server's own web dashboard.

**Architecture:** Pure connect and storage logic lives in a new workspace crate `crates/a2m-connect` with no Tauri dependency, so it builds and tests anywhere (no webkit needed) and can serve the later Orca/VS Code hosts. A new `tauri/` crate, outside the root workspace (own `Cargo.lock`, own CI jobs), wires it to the window with a tiny bundled page and three commands. The dashboard is loaded from the server (same origin), never copied.

**Tech Stack:** Rust 2024, Tauri 2 (look up exact config/API in Context7 before writing: `navigate`, capabilities, menu), `reqwest` (rustls), `keyring`, plain HTML/JS for the connect page.

**Spec:** `docs/superpowers/specs/2026-12-12-tauri-shell-design.md`

## Global Constraints

- Root `Cargo.toml` gets `exclude = ["tauri"]`; `app/` and `crates/*` are not modified (gpui app frozen).
- The remote dashboard page gets no Tauri IPC: capability applies to the local connect page only.
- Token is never logged and never written to a plain file on Windows; stored via `keyring` (service `open-agent2mind`, user `server-token`). Server URL is stored in the OS config dir as `server.json`.
- Server contract (agent2mind `src/server.mjs` ~l.560-580): `GET /?token=T` returns 302 (+cookie) when T is right, 200 when the server has no token and is loopback, 401 when T is wrong or missing, 403 `host not allowed` when no token is set and the host is not allowed.
- Dev on Linux needs `libwebkit2gtk-4.1-dev` for the `tauri/` crate only (not installed on this box today; needs sudo). Tasks 1-3 do not need it.

## Review Focus

- URL typed without scheme (`mlk-server:3000`) -> assume `http://`.
- URL with a trailing slash, a path, or a pasted `?token=` -> normalised to origin only, token field wins.
- Server down or DNS failure -> `Unreachable`, message shown, connect page stays.
- Wrong token -> `BadToken`; no token needed (200) -> connects with empty token.
- Non-loopback server with no token (403) -> `HostNotAllowed`, with a hint to set `A2M_TOKEN`.

---

### Task 1: Scaffold the crate (orchestrator, foundation)

**Files:**
- Create: `crates/a2m-connect/Cargo.toml`, `crates/a2m-connect/src/lib.rs` (declares `pub mod connect; pub mod store;`, both empty stubs), `tauri/Cargo.toml` (depends on `a2m-connect = { path = "../crates/a2m-connect" }`), `tauri/build.rs`, `tauri/tauri.conf.json`, `tauri/capabilities/connect.json`, `tauri/src/main.rs`, `tauri/src/lib.rs`, `tauri/ui/index.html` (placeholder)
- Modify: `Cargo.toml` (add `a2m-connect` to `members`, add `exclude = ["tauri"]`), `.gitignore` (`tauri/target`, `tauri/gen`)

**Interfaces:**
- Produces: workspace crate `a2m-connect` (lib name `a2m_connect`); library crate `oa2m_shell` (`tauri/src/lib.rs`) with `pub fn run()`; `main.rs` calls `oa2m_shell::run()`. Window label `main`, initial URL the bundled `ui/index.html`.

- [ ] **Step 1:** Generate the Tauri 2 skeleton per Context7 docs; app identifier `dev.open-agent2mind.shell`, product name `open-agent2mind`.
- [ ] **Step 2:** `cargo test -p a2m-connect` runs 0 tests and passes (no webkit needed). `cd tauri && cargo build` succeeds on a machine with webkit2gtk-4.1.
- [ ] **Step 3:** `cargo build --workspace` at repo root still succeeds without webkit.
- [ ] **Step 4:** Commit `tauri: scaffold shell crate`.

### Task 2: Connect logic (lane core: codex)

**Files:**
- Create: `crates/a2m-connect/src/connect.rs` (stub exists), `crates/a2m-connect/tests/connect.rs`
- Modify: `crates/a2m-connect/Cargo.toml` (add `reqwest` with rustls, `url`, `thiserror`, `tokio`; dev: a `tokio` TCP stub, no extra mock crate)
- Files: `crates/a2m-connect/src/connect.rs`, `crates/a2m-connect/tests/connect.rs`, `crates/a2m-connect/Cargo.toml`

**Interfaces:**
- Produces:
  - `pub fn normalize_server_url(input: &str) -> Result<url::Url, ConnectError>` (origin only, scheme default `http`, drops path/query/fragment)
  - `pub fn launch_url(server: &url::Url, token: &str) -> url::Url` (adds `?token=` only when token non-empty)
  - `pub async fn probe(server: &url::Url, token: &str) -> Result<(), ConnectError>` (GET `/?token=`, no redirect following, 5 s timeout)
  - `pub enum ConnectError { InvalidUrl, Unreachable(String), BadToken, HostNotAllowed }` (`thiserror`, `Display` is the user-facing message)

- [ ] **Step 1: Write failing tests** in `crates/a2m-connect/tests/connect.rs`: `normalize_adds_http_scheme` (`"mlk-server:3000"` -> `http://mlk-server:3000/`), `normalize_drops_path_query_and_trailing_slash` (`"https://h/x/?token=a"` -> `https://h/`), `normalize_rejects_garbage` (`""`, `"http://"` -> `InvalidUrl`), `launch_url_omits_empty_token`, `launch_url_encodes_token` (`"a b&c"`), and `probe_*` against a local stub server: `probe_ok_on_302`, `probe_ok_on_200`, `probe_bad_token_on_401`, `probe_host_not_allowed_on_403`, `probe_unreachable_when_closed`.
- [ ] **Step 2:** `cargo test -p a2m-connect --test connect` -> fails to compile (functions missing).
- [ ] **Step 3:** Implement the four items above in `connect.rs`. Use `reqwest` with `redirect::Policy::none()`.
- [ ] **Step 4:** `cargo test -p a2m-connect --test connect` -> all pass; `cargo clippy -p a2m-connect --all-targets -- -D warnings` clean.
- [ ] **Step 5:** Commit `tauri: connect logic with probe`.

### Task 3: Saved settings (lane core: goose or codex, after Task 2)

**Files:**
- Create: `crates/a2m-connect/src/store.rs` (stub exists), `crates/a2m-connect/tests/store.rs`
- Files: `crates/a2m-connect/src/store.rs`, `crates/a2m-connect/tests/store.rs`, `crates/a2m-connect/Cargo.toml` (`keyring`, `dirs`, `serde`, `serde_json`)

**Interfaces:**
- Consumes: `connect::normalize_server_url`.
- Produces:
  - `pub struct Saved { pub server: url::Url, pub token: String }`
  - `pub trait SecretStore { fn get(&self) -> Option<String>; fn set(&self, token: &str) -> Result<(), String>; fn clear(&self); }`, with `KeyringStore` (real) and `MemStore` (tests)
  - `pub fn load(dir: &Path, secrets: &dyn SecretStore) -> Option<Saved>`; `pub fn save(dir: &Path, secrets: &dyn SecretStore, s: &Saved) -> Result<(), String>`; `pub fn forget(dir: &Path, secrets: &dyn SecretStore)`

- [ ] **Step 1: Failing tests** in `crates/a2m-connect/tests/store.rs` using a temp dir + `MemStore`: `save_then_load_round_trips`, `load_returns_none_when_nothing_saved`, `load_ignores_corrupt_server_json`, `server_json_never_contains_token`, `forget_clears_both`.
- [ ] **Step 2:** `cargo test -p a2m-connect --test store` -> compile failure.
- [ ] **Step 3:** Implement; `server.json` holds only `{"server": "<origin>"}`.
- [ ] **Step 4:** tests pass, clippy clean.
- [ ] **Step 5:** Commit `tauri: saved server and token store`.

### Task 4: Window wiring and connect page (lane UI: agy, after Task 3)

**Files:**
- Modify: `tauri/src/lib.rs` (register commands + app menu), `tauri/ui/index.html`
- Create: `tauri/ui/connect.js`, `tauri/ui/connect.css`
- Files: `tauri/src/lib.rs`, `tauri/ui/index.html`, `tauri/ui/connect.js`, `tauri/ui/connect.css`

**Interfaces:**
- Consumes: `a2m_connect::connect::{normalize_server_url, probe, launch_url, ConnectError}`, `a2m_connect::store::{load, save, forget, KeyringStore, Saved}`.
- Produces Tauri commands (local page only): `saved_server() -> Option<String>` (server origin, no token), `connect(server: String, token: String, remember: bool) -> Result<(), String>` (probe, optionally save, then navigate window `main` to `launch_url`; `Err` is the `ConnectError` message), `forget_saved()`.
- Menu: `Server > Change server` navigates `main` back to the bundled page; `Server > Forget saved token` calls `forget_saved`.

- [ ] **Step 1:** Page has fields Server, Token (password), checkbox Remember, button Connect, an error line; prefilled from `saved_server`. On load, if saved credentials exist, auto-connect once (skipped when arriving from `Change server`; pass `?manual=1`).
- [ ] **Step 2:** Implement commands and menu in `lib.rs`; capability `connect.json` grants those commands to the local window URL only.
- [ ] **Step 3:** Manual check on a machine with webkit: run `cargo run` in `tauri/` against a local `node src/server.mjs` of agent2mind: wrong token shows the BadToken message; right token shows the dashboard; `Change server` returns to the page.
- [ ] **Step 4:** Confirm the dashboard page cannot call `invoke` (open devtools console, `window.__TAURI__` undefined or command rejected).
- [ ] **Step 5:** Commit `tauri: connect page, commands and menu`.

### Task 5: CI jobs (lane tests & CI: pi, parallel with Task 4)

**Files:**
- Modify: `.github/workflows/ci.yml`
- Files: `.github/workflows/ci.yml`

- [ ] **Step 1:** Add job `tauri-linux` (ubuntu, installs `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev`, runs `cd tauri && cargo fmt --check && cargo clippy -- -D warnings && cargo test`) and `tauri-windows` (windows-latest, same cargo steps, then `cargo build --release`).
- [ ] **Step 2:** Existing `linux` job unchanged; confirm `cargo test --workspace` there does not touch `tauri/`.
- [ ] **Step 3:** Push branch; both new jobs green. Commit `ci: tauri shell jobs`.

### Task 6: Orchestrator contract and records (orchestrator)

**Files:**
- Modify: `CLAUDE.md`, `AGENTS.md`, `docs/wayfinder/open-agent2mind/MAP.md`, `README.md`
- Memory: mark `ui-stack-gpui-kit-only` superseded; add `tauri-shell-direction`.

- [ ] **Step 1:** Add the "UI is the Tauri shell around the agent2mind web UI; `app/` frozen" lines, and the MAP decision line reversing "Rejected: WebView embed".
- [ ] **Step 2:** Stop/clean the running gpui review dispatch first (see operator decision on `oa2m-geo-feed-reader`).
- [ ] **Step 3:** Commit `docs: record Tauri shell direction`.

### Task 7: Windows smoke test (operator)

- [ ] Download the `tauri-windows` build, connect to mlk-server, open each dashboard tab (Fleet, Plans, Architecture, Geo), reconnect after restart. Pass = same screens as the browser. Then remove `app/` from default CI (separate commit, operator-approved).

## Order and lanes

Task 1 (me) -> Task 2 (codex) -> Task 3 (codex/goose) -> Task 4 (agy, needs webkit installed). Task 5 (pi) runs once Task 1 lands. Task 6 first, before dispatching. Review of each branch by `codebuddy`/`kimi` per the orchestration policy; `gate-push` before every push.

### Task 8: Remove the gpui app (orchestrator, after Task 7 passes; operator-approved 2026-12-12)

**Files:**
- Delete: `app/`
- Modify: `Cargo.toml` (drop `app` from `members`; drop the `[profile.dev.package.gpui-pre|gpui-component|gpui-kit|taffy]` blocks), `Cargo.lock`, `.github/workflows/ci.yml` (drop GPUI apt packages and the lavapipe/Vulkan steps)

- [ ] **Step 1:** Confirm Task 7 passed (Tauri app shows every dashboard tab on Windows).
- [ ] **Step 2:** Apply the deletions; `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass; `grep -rn gpui Cargo.toml crates .github` finds nothing.
- [ ] **Step 3:** `cargo clean` to free `target/` (about 5.6 GB today).
- [ ] **Step 4:** Commit `remove frozen gpui app` and note it in MAP.md and the `tauri-shell-direction` memory. Git history keeps the code.
