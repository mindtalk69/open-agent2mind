# Routing log — open-agent2mind

date | agent | lane | files | result (merged / fixed / dropped) | note
---|---|---|---|---|---
2026-12-06 | claude | orchestrator | Cargo.toml, crates/a2m-api/**, tools/gen-live-fixtures.mjs | merged (70f90aa, a59df4a) | T0 foundation: wire types pinned to agent2mind live-state fixtures
2026-12-06 | codex | core implementation | crates/a2m-client/** | dispatched | T1 (preferred copilot: lane unverified); JEV unsure-policy
2026-12-06 | codex | core implementation | crates/a2m-model/** | queued (codex busy) | T2 (preferred omp: lane unverified); orchestrator override of JEV escalate
2026-12-06 | pi | tests & CI | .github/workflows/ci.yml | retry queued | T3 first dispatch exit_2: lane pin grok-4.7 vs advertised azure/grok-4.7; re-verified
