# Task: fix `_EMBED_INFO_PLIST is already defined` in the oa2m-shell lib test build (macOS)

## Objective
`cargo test -p oa2m-shell` fails to compile on macOS CI (`tauri-macos` job): `error: symbol _EMBED_INFO_PLIST is already defined`.
`tauri::generate_context!()` is expanded twice in one compilation unit under test: once in `tauri/src/lib.rs`
(`run()`, `.build(tauri::generate_context!())`) and once in the `tauri/src/window.rs` handler test
(`.build(if scenario == "missing" { mock_context(..) } else { tauri::generate_context!() })`). On macOS each
expansion embeds an Info.plist symbol, so the second one collides. Linux and Windows do not embed it, so they pass.
The test needs the real context (generated ACL and permission manifests), so it cannot switch to `mock_context`.

## Fix (single expansion)
Add ONE helper in `tauri/src/lib.rs`, the only place that expands the macro:

```rust
pub(crate) fn app_context() -> tauri::Context {
    tauri::generate_context!()
}
```

Use it in `run()` (`.build(app_context())`) and in the `window.rs` test (replace the second `tauri::generate_context!()`
with `crate::app_context()`). Remove every other `generate_context!` expansion. Keep `mock_context` for the
`"missing"` scenario and the other two tests.

## Scope
Files: tauri/src/lib.rs, tauri/src/window.rs

- Do not change behaviour, test names, command handlers, capabilities, `tauri.conf.json`, `Cargo.toml` or CI.
- If `tauri::Context` needs a type argument in this Tauri version (2.13.0), use the form that compiles; do not add dependencies.
- Skills to load first: `~/.agents/skills/tauri-window/SKILL.md` (window and IPC test context), and look up
  `generate_context` with Context7 for Tauri 2.13.0 before editing.

## Acceptance
- `grep -rn "generate_context!" tauri/src` shows exactly one expansion (in `app_context`).
- `cargo test -p oa2m-shell` passes with the same test count as before this change on Linux; no test removed or skipped.
- `cargo fmt --check -p oa2m-shell` and `cargo clippy -p oa2m-shell --all-targets -- -D warnings` pass.

## How to verify
```bash
test "$(grep -rn 'generate_context!' tauri/src | wc -l)" -eq 1
cargo fmt --check -p oa2m-shell
cargo clippy -p oa2m-shell --all-targets -- -D warnings
cargo test -p oa2m-shell
```
The macOS result is confirmed by CI after merge (`tauri-macos`); say so in the report rather than claiming it.

## Constraints
- One commit. No push, no merge. Never skip or delete a test.
