# Task: build Windows installers (NSIS + MSI) in CI and upload them as an artifact (T9, slice 1)

## Objective
The `tauri-windows` CI job only uploads the bare `open-agent2mind.exe`. The operator wants to install the app on a
real Windows machine and walk the manual checklist (title bar, Snap Layouts, DPI, no console flashes). Build the
NSIS and MSI installers in that job and upload them. Signing, the updater and Mica are NOT part of this slice.

## Scope
Files: .github/workflows/ci.yml, tauri/tauri.windows.conf.json, .gitattributes

- `.github/workflows/ci.yml`, job `tauri-windows`: after the existing `cargo build --release` step add
  `cargo install tauri-cli --version 2.13.1 --locked` (same pinned version as the macOS job; cache it the same way the
  macOS job does, or accept the compile time) and `cargo tauri build --bundles nsis,msi` with `working-directory: tauri`.
  Upload `tauri/target/release/bundle/nsis/*.exe` and `tauri/target/release/bundle/msi/*.msi` as artifact
  `open-agent2mind-windows-installers`, `retention-days: 14`, `if-no-files-found: error`. Keep the existing exe artifact.
- `tauri/tauri.windows.conf.json`: set `bundle.windows.webviewInstallMode` to `{ "type": "downloadBootstrapper" }`
  (small installer, needs internet on first install). Merge with the existing content; do not remove existing keys.
  Confirm the key names for Tauri 2.13 with Context7 before editing.
- `.gitattributes`: add `* text=auto eol=lf` and binary rules for `*.png`, `*.ico`, `*.icns`, `*.woff2`, so Windows
  checkouts keep LF. Do not touch any other file.
- Do not add signing, secrets, updater config, Mica, or change any Rust, the job's other steps or the other jobs.
- Skills to load first: `~/.agents/skills/tauri-build/SKILL.md` and `tauri-config`.

## Acceptance
- `ci.yml` is valid YAML and the `tauri-windows` job has the two new steps in that order, after the release build.
- `tauri.windows.conf.json` is valid JSON and keeps its previous keys.
- `.gitattributes` contains the `eol=lf` rule and the four binary rules.
- You cannot run Windows CI locally; say so. Do not claim the installers build.

## How to verify
```bash
python3 -c "import yaml,sys; d=yaml.safe_load(open('.github/workflows/ci.yml')); s=d['jobs']['tauri-windows']['steps']; assert any('bundles nsis,msi' in str(x.get('run','')) for x in s)"
python3 -c "import json; json.load(open('tauri/tauri.windows.conf.json'))"
grep -c "eol=lf" .gitattributes
git diff --stat main...HEAD
```
The real proof is the `tauri-windows` job after the operator pushes the branch.

## Constraints
- One commit. No push, no merge.
