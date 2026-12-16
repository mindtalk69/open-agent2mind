# Task: T1b fix 1: close the three findings of the independent review (muse)

Type: tail

Fix round for `tasks/agent-t1b-connect-tokens.md`. Everything in that brief still applies; only the points below change. The review (copilot, verdict `reject`) is on branch `agent/copilot/t1b-review-r020434c51c9d65f1-run-2` (file `tasks/reviews/t1b-review-2026-12-17.verdict.json`); read it, then fix exactly these three findings.

Files: tools/check-tokens.mjs, tools/check-tokens.test.mjs, tasks/agent-t1b-connect-tokens-fix1.md

## T1B-001 (blocking): the CLI can write outside `tauri/ui/`
`node tools/check-tokens.mjs --dir <path>` lets an argument redirect the writes of `--update` (and the reads of the checks) to any directory. The original brief gave `dir` only to the exported functions, for tests; the flag is unrequested surface.
- Remove the `--dir` option from the CLI: no parsing branch, no mention in the usage text. `--dir x` must now fall into the "unknown argument" path and exit 2. The exported functions keep their `dir` parameter.
- `DEFAULT_DIR` stays derived from the script's own location (`../tauri/ui/`).
- Two existing tests spawn the CLI with `--dir <scratch>`. Make them run the CLI against a scratch copy *without* the flag: build a scratch tree `<tmp>/tools/check-tokens.mjs` (a copy of the script) next to `<tmp>/tauri/ui/tokens.css` and `<tmp>/tauri/ui/tokens.lock.json` (copies of the real pair), and spawn the copied script. Its `DEFAULT_DIR` then points at the scratch `tauri/ui/`, so the one-flipped-byte test still exits 1 and the intact copy still exits 0, and nothing touches the real files.
- New test: `--dir` is rejected, i.e. spawning the real script with `--dir /tmp/x` exits 2 and prints an unknown-argument error (and does not touch `/tmp/x`).

## T1B-002 (should-fix): an empty upstream body is accepted and locked
Both `update()` and `checkUpstream()` go through `fetchUpstreamBytes`. A successful response with an empty body is written as `tokens.css` and locked to the empty-file hash, and `checkLocal` then reports that as valid.
- In `fetchUpstreamBytes`, throw `Error('upstream tokens.css is empty')` when the resulting buffer has length 0. Because `update()` calls it before writing, nothing is written in that case.
- In `checkLocal`, return `ok: false` when the local `tokens.css` has length 0, even if the lock holds the empty-file hash, so the CLI exits 1 on it.
- New tests: (a) `update` with an injected empty body rejects and leaves the scratch `tokens.css` and lock byte-identical to before; (b) `checkUpstream` with an injected empty body rejects; (c) `checkLocal` on a scratch dir whose `tokens.css` is empty and whose lock holds the empty-file sha256 (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`) returns `ok: false`.

## T1B-003 (should-fix): `ref` is interpolated into the URL unchecked
`upstreamUrl(ref)` interpolates `ref` as is, so a value with dot segments could leave the fixed `mindtalk69/agent2mind` path. No CLI path sets it today (it is `'main'` or a validated sha), but the exported function is open.
- `upstreamUrl(ref)` must throw unless `ref === 'main'` or `SHA_RE.test(ref)`. The error names the rejected ref.
- New tests: `upstreamUrl('main')` and a 40-hex sha work and return a URL under `https://raw.githubusercontent.com/mindtalk69/agent2mind/`; `'../../../../attacker/x'`, `'main/../x'`, `''`, `'MAIN'` and a 39-char hex string throw; `checkUpstream({ ref: '../x', ... })` rejects without calling `fetchText`.

## Scope
- Files:
  - `tools/check-tokens.mjs`
  - `tools/check-tokens.test.mjs`
  - `tasks/agent-t1b-connect-tokens-fix1.md`
- Out of scope, do NOT touch: `tauri/ui/*`, `.github/workflows/ci.yml`, anything else.

## Acceptance criteria
- [ ] `node --test "tools/**/*.test.mjs"` passes (the 14 existing tests keep passing, adjusted only as described, plus the new ones) and `node tools/check-tokens.mjs` exits 0 on the real pair.
- [ ] Mutation checks, reported with the failing test names, each restored afterwards: (a) put the `--dir` option back; (b) delete the empty-body check in `fetchUpstreamBytes`; (c) delete the ref validation in `upstreamUrl`. Each must fail at least one test.
- [ ] Only the three files under Files: changed.

## How to verify
```bash
node --test "tools/**/*.test.mjs"
node tools/check-tokens.mjs
node tools/check-tokens.mjs --dir /tmp/x; echo "exit=$?"   # expect exit=2
git diff --stat agent/claude/t1b-fix1-base...
```

## Classification and review
- Skills to load: none.
- Incorrect-result impact: low to moderate (a drift guard). Independent reviewer: pending, a different agent than the implementer.
- Base: branch `agent/claude/t1b-fix1-base` (the T1b worker branch plus this brief).
