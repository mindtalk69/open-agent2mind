# Routing log — open-agent2mind

date | agent | lane | files | result (merged / fixed / dropped) | note
---|---|---|---|---|---
2026-12-06 | claude | orchestrator | Cargo.toml, crates/a2m-api/**, tools/gen-live-fixtures.mjs | merged (70f90aa, a59df4a) | T0 foundation: wire types pinned to agent2mind live-state fixtures
2026-12-06 | codex | core implementation | crates/a2m-client/** | merged (3cad9da) | T1, 19 tests; preferred copilot (lane unverified); JEV unsure-policy; gate accept after Files glob expanded
2026-12-06 | codex | core implementation | crates/a2m-model/** | merged (ab93f4e) | T2, 18 tests; preferred omp (lane unverified); orchestrator override of JEV escalate; nit: patch does not reset stale
2026-12-06 | pi | tests & CI | .github/workflows/ci.yml | blocked (3 attempts, 0 commits) | T3: (1) lane pin grok-4.7 vs azure/grok-4.7, re-verified; (2) supervisor PATH lacked ~/.local/bin + nvm bin, fixed in env.sh; (3) provider binding azure-foundry passes --model grok-4.7, ambiguous in pi
2026-12-06 | codebuddy | review & second opinion | docs/reviews/oa2m-phase1-wave1-codebuddy.md | merged (1441995) | R1 review of T0-T3: reject, 4 blocking (redirects, SSE idle hang, no polling after body failures, ResyncNeeded unhandled), 3 should-fix
2026-12-06 | claude | orchestrator | crates/a2m-api/src/live.rs (+ mechanical a2m-model) | merged (f212ae2) | R1 W1-06: presence-aware Patch.coordination
2026-12-06 | codex | core implementation | crates/a2m-client/{src/lib.rs,src/live.rs,Cargo.toml} | dispatched | T1-fix for W1-01..05; ResyncHandle API defined by orchestrator; JEV accept 0.96
2026-12-06 | codex | core implementation | crates/a2m-client/{src/lib.rs,src/live.rs,Cargo.toml} | merged (63e89fb) | T1-fix W1-01..05; 26 tests; codebuddy gate review accept (report gitignored -> 0 commits -> Hermes "failed"; fixed .gitignore 7f60018, accepted via review ref)
2026-12-06 | pi | tests & CI | crates/a2m-client/tests/sse.rs, Cargo.toml | dispatched | T7 rev 2: new live() signature + resync test; depends on T1-fix; first pi run after binding fix
2026-12-05 | pi->codex | tests | crates/a2m-client/tests/sse.rs crates/a2m-client/Cargo.toml | auto-reassigned | rate_limit: rate limited with no reset time; use another lane (hermes, pre-authorized by claude)
2026-12-06 | codex | tests & CI (reassigned) | crates/a2m-client/tests/sse.rs, Cargo.toml | merged (5aee6c2) | T7: 5 SSE integration tests incl. resync via LiveStore; codebuddy gate review accept, Hermes accepted; review S1 lockfile fixed c44f5d4
2026-12-06 | codex | tests & CI (Hermes pick over pi: model flag unverified) | .github/workflows/ci.yml | dispatched | W1-07 lavapipe in Linux CI; JEV unsure p=0.54 via jev-unsure-policy
2026-12-06 | codex | tests & CI (Hermes pick) | .github/workflows/ci.yml | merged (3fd7d08) | W1-07 lavapipe install + loader env + vulkaninfo probe; codebuddy gate review accept (no findings), Hermes accepted; probe unverified until CI runs (not pushed)
2026-12-06 | codex | ui (Hermes pick, rank #2; agy eligible) | app/**, Cargo.toml, Cargo.lock, ci.yml | dispatched (run 2) | T4a app shell / ticket 08 prototype; run 1 cancelled: orchestrator passed invalid base ref
2026-12-06 | codebuddy | review (gate) | — | timeout (exit 124, 0 commits) | T4a gate review hit 30m (GPUI build); Hermes held: no replacement reviewer
2026-12-06 | — | orchestrator | Cargo.toml (rustybuzz entry), crates/a2m-{api,model} | preview/app-shell pushed (bc9746f) | T4a + serde_json preserve_order fixes (a54a035); 58 tests; main untouched pending R2
2026-12-06 | codebuddy | review | docs/reviews/oa2m-t4a-app-shell-codebuddy.md | dispatched | R2 independent review of preview/app-shell, 60m; JEV accept 0.95
2026-12-06 | codex + codebuddy | ui / review | app/**, Cargo.*, ci.yml | merged (a51b4e2) | T4a app shell; R2 reject on A-01 (msrv lacked GPUI deps; brief scope error) + A-02 nit, both fixed by orchestrator b8ad518
2026-12-06 | codex | core | app/src/state.rs,app/tests/state.rs,sample.rs,shell.rs,coordination.json | merged | S1 AppState; gate scope-escalate accepted (brief Files line omitted sample.rs/shell.rs/coordination.json)
2026-12-06 | codex | ui | app/src/views/{mod,assessments,coordination}.rs,main.rs,tests/shell.rs | merged | S0 shell; first route opencode held (JEV objects 0.49), reassigned; Hermes picked codex over busy agy
2026-12-06 | codex->opencode | ui | app/src/views/fleet.rs app/src/views/mod.rs app/tests/fleet.rs | auto-reassigned | rate_limit: rate limited with no reset time; use another lane (hermes, pre-authorized by claude)
2026-12-06 | codex | ui | app/src/views/live.rs,mod.rs(1 line),tests/runs.rs | merged | T4 Runs; gate scope-escalate accepted (Files line parenthetical); nit drop(store) in Shell::new
2026-12-06 | codex->agy | ui | app/src/views/coordination.rs app/tests/coordination.rs | auto-reassigned | rate_limit: rate limited with no reset time; use another lane (hermes, pre-authorized by claude)
2026-12-06 | codex->agy | ui | app/src/views/plans.rs app/src/views/mod.rs app/tests/plans.rs | auto-reassigned | rate_limit: rate limited with no reset time; use another lane (hermes, pre-authorized by claude)
2026-12-06 | codex | ui | app/src/views/fleet.rs,mod.rs(1 line),tests/fleet.rs | merged | T5 Fleet; first run failed on codex usage limit, retry after reset + vendored docs
2026-12-06 | codex | ui | app/src/views/coordination.rs,tests/coordination.rs | merged | T6c Coordination; earlier dispatch collided with stale zero-commit branch name
2026-12-06 | codex | ui | app/src/views/plans.rs,mod.rs(1 line),tests/plans.rs | merged | T6a Plans; I resolved the mod.rs wiring conflict with T5, removed dead drop(store)/sample import, and updated stale shell.rs plan-row ids
2026-12-06 | pi->codex | tests | app/tests/views.rs | auto-reassigned | rate_limit: rate limited with no reset time; use another lane (hermes, pre-authorized by claude)
2026-12-06 | pi->codex | tests | app/tests/views.rs | merged | T7b; pi dispatch failed at start, Hermes fell back to codex
2026-12-07 | codex | core | app/src/theme.rs,main.rs,tests/theme.rs | merged | D1 theme tokens
2026-12-06 | codex | core | app/src/model.rs app/src/state.rs app/src/sample.rs app/src/main.rs app/samples/providers.json app/samples/projects.json app/samples/tooling.json app/samples/orchestrators.json app/samples/notices.json app/samples/dispatches.json app/samples/fleet.json app/tests/state.rs app/tests/model.rs | auto-retried | timeout: timed out with 1 commit(s); continue from the worker's branch (hermes, pre-authorized by claude)
2026-12-06 | codex | core | app/tests/fleet.rs app/tests/model.rs app/tests/state.rs app/src/main.rs app/src/model.rs app/src/state.rs app/src/sample.rs | auto-retried | timeout: timed out with 1 commit(s); continue from the worker's branch (hermes, pre-authorized by claude)
2026-12-07 | codex | core | app/src/model.rs,state.rs,samples,tests | merged | D3 (timed out twice at limit after committing; fix round + 1 orchestrator test line)
2026-12-07 | codex | ui | app/src/views/mod.rs,placeholder.rs,tests | merged | D2 shell (hermes picked codex; opencode timed out 60m, agy pin failed); 1 integration test line fixed by orchestrator
2026-12-07 | opencode->codex | ui | app/src/views/providers.rs app/tests/providers.rs | auto-reassigned | unknown: failure cause is unknown and the worker left no commits; try another idle lane (hermes, pre-authorized by claude)
2026-12-07 | opencode->codex | ui | app/src/views/tooling.rs app/src/views/settings.rs app/tests/tooling.rs app/tests/settings.rs | auto-reassigned | unknown: failure cause is unknown and the worker left no commits; try another idle lane (hermes, pre-authorized by claude)
2026-12-07 | agy | ui | app/src/views/projects.rs,tests/projects.rs | merged | D7 Projects; first agy run on gemini-4-hydrogen-medium (accepted, ~10 min)
2026-12-07 | codex | ui | app/src/views/fleet.rs app/tests/fleet.rs | auto-retried | network: network or provider error is usually temporary; one retry with backoff (hermes, pre-authorized by claude)
2026-12-07 | codex | ui | app/src/views/dashboard.rs,tests/dashboard.rs | merged | D4 Dashboard (Map tab deferred to 1b)
2026-12-07 | codex | ui | app/src/views/fleet.rs,tests/fleet.rs | merged | D5 Fleet list+detail; hit 60m timeout with commit; Hermes also started a redundant opencode run (not merged)
2026-12-07 | agy | ui | app/src/views/providers.rs,tests/providers.rs | merged | D6 Providers; opencode 500 -> reassigned to agy (hydrogen); timed out with commit; orchestrator fixes: reverted import reorder in state.rs/theme.rs, test-only theme include, dead_code allow
2026-12-07 | codex | ui | app/src/views/tooling.rs,settings.rs,tests | merged | D8 Tooling + Settings Orchestrators (opencode 500s, Hermes re-queued to codex); full app tests, clippy, fmt green on merged main
2026-12-07 | pi->opencode | tests | app/tests/design.rs | auto-reassigned | unknown: failure cause is unknown and the worker left no commits; try another idle lane (hermes, pre-authorized by claude)
2026-12-07 | codex | tests | app/tests/design.rs | merged | D9 token audit + render tests (pi failed: ambiguous model grok-4.7 -> Hermes reassigned to codex); 1 test ignored with documented defect: px() window bounds in views/mod.rs:77,80
2026-12-07 | codebuddy->agy | review | docs/reviews/design-d1-d8.md | auto-reassigned | timeout: timed out with no commits; try a different lane (hermes, pre-authorized by claude)
2026-12-07 | agy | review | docs/reviews/design-d1-d8.md | merged | D10 independent review: 0 blocking, 7 non-blocking (codebuddy timed out 45m, Hermes reassigned to agy)
2026-12-07 | codex | ui | projects/providers/fleet views + design test | merged | D11 review follow-ups (radius token, aria labels, em dash, window_options exemption); 96 tests, 0 ignored; clippy+fmt green
