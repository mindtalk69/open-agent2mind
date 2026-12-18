# open-agent2mind — context (inherited from agent2mind 2026-12-06)

The `glossary` key in the LLM Wiki pattern. These are the words the code, briefs and reviews must
share; add a term the first time two people could name the same thing differently.

## Ubiquitous language

**Fleet**: every coding agent the dashboard observes on this machine. Not a synonym for one project.
_Avoid_: “all the bots”, “the models”.

**Agent**: a CLI worker with a binary, a lane and a switchable model (codex, agy, dsh, pi, grok,
muse, opencode, codebuddy). A model name (qwen, minimax, kimi) is not an agent by itself; the Kimi
Code CLI is a separate binary and gained a shared dispatcher branch on 2026-11-10 (`docs/KIMI.md`).

**Coordinator**: Claude, Hermes or JEV — observed by the dashboard but never a worker: no lane, no
switchable model, no rung and no dispatch. The Fleet's read-only coordinator strip carries one
machine fact: whether the account running the dashboard resolves that CLI (JEV is a service, so it
has none). “Not on PATH” there is an install/account fact, not a missing roster entry.
_Avoid_: calling a coordinator an agent; reading “hermes not on PATH” as “Hermes was removed”.

**Lane**: the kind of work an agent is best at, and the task-type bucket the ladder orders. The lane
of a dispatch is the evidence that puts it in a bucket.

**Rung**: one position in a task-type ladder — an eligible agent plus its score, confidence, model,
and the log lines that justify it. A rung with no history is a policy placement, not a proven winner.

**Ladder**: the compiled per-task-type order of rungs, derived from the routing logs. It is an
**index**, not a source of truth; the log wins.

**Dispatch**: one unit of work handed to one agent, recorded as one row in `tasks/ROUTING-LOG.md`.
A dispatch can exercise more than one task type.

**Provider**: a registered place models come from — kind, endpoint, API version, model/deployment
list (`data/providers.json`, non-secret). Not a synonym for a model; one provider can serve many.

**Provider credential**: the secret for one provider account, stored in
`~/.config/agent2mind/providers/<id>.key` mode 600. The UI returns a mask and a fingerprint, never
the secret.

**Provider binding**: agent → default provider + ordered fallbacks + per-provider model mapping
(`data/strategy.json`, mirrored into fleet lanes). A binding is a policy, not proof that the agent
run succeeded.

**Fingerprint**: the first 12 hex characters of SHA-256(secret). Two accounts compare fingerprints
to prove they hold the same key without copying or revealing it.

**Gate**: the acceptance check a branch must pass before a dispatch counts as merged. A failed gate
is a real result, not a missing row.

**Strategy**: the single source for enabled agents, models, flags and per-project lanes
(`data/strategy.json`). `Apply` writes it out; it is not the same as the ladder’s recommendation.

**Orchestration**: a per-project definition of how work flows: which role kinds are on, which agent
or model fills each one, the flow between them (plan → dispatch → gate → review → merge) and the cost
policy. It draws on the Strategy roster; it does not replace it. The operator and other users define
orchestrations; a small project gets a light one.
_Avoid_: using “strategy” for a project's orchestration, or “orchestrator” for the whole definition.

**Role kind**: one of a fixed set of parts an orchestration can switch on and fill — orchestrator,
broker, gate, worker, reviewer. Users choose which are on and who fills them; they do not invent new
kinds. In every orchestration there is exactly one dispatcher, a gate before merge, and a reviewer
who is never the implementer.

**Orchestration template**: a named starting orchestration — Solo (one agent, tests as the gate),
Standard (orchestrator, workers, gate), Full (broker, JEV, independent reviewer; today's setup) —
copied into a project and then overridden there.

**Cost policy**: an orchestration's spending rule: prefer the cheapest model that meets the task's
capability, plus an optional hard cap per project. Hitting the cap stops the dispatch and asks the
operator; it never silently swaps in a weaker model.

**Orchestrator eligibility**: whether a model at a given effort level may fill an orchestration's
orchestrator role. It needs a benchmark score at or above the floor for the project's level (Hard 58,
Normal 55, Small 40; each a reference model and effort level, confirmed by JEV) **and** a passed
orchestrator trial, and the agent tool running it must reach the
agent2mind tools, run a shell and load the project's instructions. Checked when the orchestration is
saved and when a plan starts. An unknown score or effort level is not eligible.
_Avoid_: calling a model eligible without its effort level.

**Orchestrator trial**: the internal check a model and effort level must pass before it may orchestrate:
a fixed calibration objective in which it must plan, brief, consult Hermes and JEV, dispatch without
implementing, and run the gate. Repeated contract breaks in real runs send it back to trial.

**Scope**: what a token may do: `read`, `operate` (submit work, coordinate, answer the mailbox) or
`settings` (roles, profiles, floors, levels, trials, waivers). Agent tokens never carry `settings`. A fourth scope, `propose`, lets an A2A caller submit
proposals only. Within `operate`, coordinator tokens may approve proposals; worker tokens may not.

**Proposal**: a task an outside agent submits over A2A; it waits for the orchestrator or the operator to
approve, reject or ask, and never selects a worker or model. Its text is untrusted caller text.

**Draft brief**: a brief the project's orchestrator writes from a proposal in a sealed, tool-less call; the
Core checks it mechanically and it becomes a task only when the orchestrator or operator approves it.

**Host token**: a named token for one host or client (shell, Orca plugin, VS Code panel, one agent's MCP
client), revocable on its own. The shell's host token with `settings` is the **Core key**.

**Shadow mode**: a cutover stage in which the Core computes the same answers as Node from live traffic while
Node still owns the state file; differences are recorded, nothing the Core computes is written.

**Project level**: how demanding a project is, chosen on the settings page: Small, Normal or Hard,
shown for the Solo, Standard and Full orchestration templates. It sets the orchestrator floor and which roles
are on. _Avoid_: "tier" in the UI.

**Orchestrator waiver**: a user's recorded acceptance of an orchestrator model below the quality floor,
after a warning that results may be worse. It covers one orchestration revision and one model only.
_Avoid_: calling a waived model "eligible".

**Decision backup**: the second decision engine (MS Decision) answering in place of JEV when JEV is
unavailable, for routine decisions.

**Decision challenger**: the second decision engine run alongside JEV on a high-impact decision; if the two
disagree the decision goes to the orchestrator, never to a vote.
_Avoid_: calling the second engine "backup" for high-impact work, or "challenger" for routine work.

**Core**: the headless Rust service that holds the domain model, the derived view models and the
agent2mind client, and serves them over a local API. The desktop app and every plugin are front-ends
of the core.
_Avoid_: calling the GPUI app “the product”; a front-end only draws.

**Project document**: one of the LLM-wiki keys a project carries — `schema` (`CLAUDE.md`,
`AGENTS.md`), `index` (`docs/agents/LADDER.md`), `log` (`tasks/ROUTING-LOG.md`), `glossary`
(`CONTEXT.md`). The codebase is the raw source; docs never replace it.

**LLM Wiki**: the pattern of compiling sources into a persistent, interlinked wiki that the LLM
maintains, instead of re-deriving knowledge per query. Source:
<https://gist.github.com/karpathy/442a6bf555914893e9891c11519de94f>.

**Project tooling**: the project files and user-level registrations `tooling` writes — RTK’s
`RTK.md` and Codex hook, jCodeMunch’s Code Exploration Policy and MCP server, and TokenEconomizer’s
agent registrations. A green tooling check is a file/server fact, not proof that a session used the
tool.

**TokenEconomizer**: the Microsoft Research plugin that learns per-repository micro-skills, prunes
unused tools and intervenes in failure loops. Installed per agent; its learned state lives in
`~/.tokeneconomizer`.

## Decisions

Run-level decisions belong in `decisions.md`, newest first (create it when the first one lands).
Standing product decisions belong wherever the team already reads them, so there is exactly one copy.
