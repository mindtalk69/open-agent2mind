# Task: W1-07 — Linux CI runs on the lavapipe software Vulkan renderer

Plan: `oa2m-phase1` revision 1 (docs/spec/phase1-build-plan.md). PRD: docs/spec/PRD.md R2. Review: docs/reviews/oa2m-phase1-wave1-codebuddy.md W1-07.
Files: .github/workflows/ci.yml

## Goal
The `linux` job in `.github/workflows/ci.yml` must install Mesa's lavapipe (software Vulkan) and point the Vulkan
loader at it before `cargo test`, and prove the renderer is usable. The GPUI view tasks (T4–T6) add render tests
that need a Vulkan device on a headless runner; this has to be in place and exercised before they start.

## Context
- Current workflow: `.github/workflows/ci.yml` (jobs `linux`, `msrv`, `windows`). Only the `linux` job changes.
- Runner: `ubuntu-latest` (Ubuntu 24.04). lavapipe ships in the apt package `mesa-vulkan-drivers`; `vulkaninfo`
  is in `vulkan-tools`. The ICD file name differs between Mesa versions (`lvp_icd.json` locally on Ubuntu 24.04
  with Mesa 25.2, `lvp_icd.x86_64.json` on others), so find it with a glob, not a hard-coded name.
- The loader reads `VK_DRIVER_FILES` (current) and `VK_ICD_FILENAMES` (older loaders). Set both.
- There is no `app/` crate yet; nothing in the workspace uses Vulkan today. The probe step is what exercises
  the setup now.

## Scope
- In scope, `linux` job only, before `cargo test --workspace`:
  1. A step named `Install lavapipe` running
     `sudo apt-get update && sudo apt-get install -y --no-install-recommends mesa-vulkan-drivers vulkan-tools`.
  2. A step named `Use lavapipe` that globs `/usr/share/vulkan/icd.d/lvp_icd*.json`, fails if there is no match,
     and appends `VK_DRIVER_FILES=<path>` and `VK_ICD_FILENAMES=<path>` to `$GITHUB_ENV`.
  3. A step named `Probe Vulkan device` running `vulkaninfo --summary` and failing unless its output contains
     `llvmpipe` (e.g. `vulkaninfo --summary | tee /dev/stderr | grep -qi llvmpipe`, with `shell: bash` so
     `pipefail` applies).
- Out of scope — do NOT touch: the `msrv` and `windows` jobs, any other file, and the existing fmt/clippy/test steps
  (leave them and their order as they are).

## Acceptance criteria
- [ ] The three steps exist in the `linux` job, in that order, before `cargo test --workspace`.
- [ ] The workflow is valid YAML and the check below prints `ok`.
- [ ] No other file or job changes.

## How to verify
```bash
python3 - <<'EOF'
import yaml
w = yaml.safe_load(open('.github/workflows/ci.yml'))
steps = w['jobs']['linux']['steps']
names = [s.get('name') for s in steps]
runs = [s.get('run', '') for s in steps]
i, u, p = (names.index(n) for n in ('Install lavapipe', 'Use lavapipe', 'Probe Vulkan device'))
t = next(k for k, r in enumerate(runs) if 'cargo test --workspace' in r)
assert i < u < p < t, names
assert 'mesa-vulkan-drivers' in runs[i] and 'vulkan-tools' in runs[i]
assert 'lvp_icd' in runs[u] and 'VK_DRIVER_FILES' in runs[u] and 'VK_ICD_FILENAMES' in runs[u] and 'GITHUB_ENV' in runs[u]
assert 'vulkaninfo' in runs[p] and 'llvmpipe' in runs[p]
assert set(w['jobs']) == {'linux', 'msrv', 'windows'}
print('ok')
EOF
# The "Use lavapipe" glob logic, run locally (mesa-vulkan-drivers is installed on this host):
ls /usr/share/vulkan/icd.d/lvp_icd*.json
```

## Constraints
- No new actions from the marketplace; plain `run:` steps only.
- The job cannot be run here (nothing is pushed); state in your final note that the probe is unverified until CI runs.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.

<!-- Orchestrator only: agent=pi branch=agent/pi/ci-lavapipe base=d298166aea36a1d8b0b4d5a5cbe9bc206345ac67 -->
