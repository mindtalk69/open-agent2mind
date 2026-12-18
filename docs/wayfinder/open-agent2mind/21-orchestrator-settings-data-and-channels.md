# Orchestrator settings data and channels

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: [Orchestrator floor score and effort level](20-orchestrator-floor-and-effort.md)
Map: [open-agent2mind](MAP.md)

## Question

Where does the native settings page get its data, what happens to the dashboard's own Settings tab, and
which channel does each kind of client use?

Facts (2026-12-18): agent2mind's dashboard has a **Settings** tab ("AI Models & Agent Roles": model
assignments, orchestrator / decision / reviewer profiles, providers, test all, save, restore), backed by
`/api/roles`, `/api/roles/save`, `/api/roles/orchestrator-profiles` (GET/POST),
`/api/roles/decision-profiles`, `/api/roles/reviewer-profiles`; `public/roles.js` is 2,254 lines.

Proposals carried over from the previous ticket (not yet answered):

- **Hide the dashboard's Settings tab in the shell only**, detected via `window.__TAURI__` like the
  command-deck chrome; unchanged in a plain browser. The native page replaces it in the shell.
- **Reuse the engine:** the native page reads agent2mind's `/api/roles*` through the Core's proxy; the
  Core adds only score, trial, JEV verdict and waiver.
- **Storage:** the orchestrator role in `orchestration.json` references an existing orchestrator profile;
  the eligibility record sits beside that reference. Profiles stay agent2mind's; eligibility is the Core's.
- **Channels:** front ends use HTTP + SSE (the existing live feed, over the SSH tunnel on Windows);
  agents use MCP; both doors call the same Core functions. The operator wants this to feel smooth.

## Facts found (2026-12-18, agent2mind code)

- A project selects its orchestrator by profile name: `strategy.json` `projects.<p>.policy.orchestrator`,
  else `roles.json` `defaultOrchestratorProfile`.
- Every role entry already has `{provider, model, fallback[], reasoningEffort, ...}` (`src/role-config.mjs`).
- The built-in orchestrator default is `anthropic / sonnet`, `reasoningEffort: null`, which fails the
  floor from [Orchestrator floor score and effort level](20-orchestrator-floor-and-effort.md).

## Grilling (operator, 2026-12-18) — recommendations accepted unless noted

1. **open-agent2mind owns settings; agent2mind mirrors them.** Settings change only in open-agent2mind.
   agent2mind's settings endpoints (`/api/roles/save`, `/api/roles/*-profiles` POST, ...) accept writes
   only with the Core's own key; agent2mind's process still writes its files, so its validation and
   backups run and "policy writes last" in the porting order still holds. (Operator's proposal.)
2. **No option to reopen editing in agent2mind for now** (operator skipped it). open-agent2mind is the
   only place.
3. **agent2mind's Settings tab** is hidden inside the shell and read-only in a plain browser, labelled
   "managed by open-agent2mind".
4. **Reuse the engine:** the native page reads `/api/roles*` through the Core's proxy; the Core adds only
   score, trial, JEV verdict and waiver.
5. **Storage:** `orchestration.json`'s orchestrator role holds the profile name the project already
   selects; the Core keys eligibility records by `provider + model + reasoningEffort`, so profiles that
   share a model and effort share one trial.
6. **Fallbacks:** each `fallback[]` entry needs its own eligibility or a waiver; an ineligible fallback is
   skipped and escalated, never used.
7. **Current default:** shown as not eligible from day one; blocked once the dispatch check exists. The
   operator updates the default profile to a passing one.
8. **Channels:** front ends use HTTP + the SSE live feed (SSH tunnel on Windows); agents use MCP; both
   doors call the same Core functions.
9. **Enforcement:** a small check in agent2mind's dispatch gate (`src/plan.mjs` / `assessment.mjs`) asks
   the Core for the eligibility verdict and blocks an ineligible orchestrator.
10. **Order:** read-only display, then scoped tokens, then editing and setup.
11. **Runtime check:** the orchestrator session reports its real model and effort via
    `coordination_record`; a mismatch with the eligible pair blocks dispatch unless a waiver covers it.
12. **First-run setup** cannot finish until the orchestrator is eligible or a waiver is confirmed; it
    offers the models that qualify today.

## Resolution (2026-12-18)

open-agent2mind is the single owner of settings: it writes through agent2mind's existing endpoints,
which accept only the Core's key, and agent2mind shows its Settings tab read-only (hidden in the shell).
The orchestrator is selected by the existing profile name; eligibility is keyed by provider + model +
effort and covers every fallback. Front ends use HTTP + SSE, agents MCP, over one set of Core functions.
Eligibility is enforced by a Core check in agent2mind's dispatch gate and by matching the session's
reported model and effort. Work order: read-only display, then [Scoped tokens](22-scoped-tokens.md),
then editing and first-run setup.
