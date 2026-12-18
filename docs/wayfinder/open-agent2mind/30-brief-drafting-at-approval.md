# Brief drafting at approval

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

How does the shell's Proposals tab turn an approved A2A proposal into a brief quickly, without letting untrusted
caller text steer the work? Raised after [A2A gateway in open-agent2mind](28-a2a-gateway.md).

Facts (agent2mind, 2026-12-18): `hermes approve <taskId> --brief tasks/<id>.md` refuses a brief without a `Files:`
list and a `## How to verify` block, builds the task package from the brief only (the request text is never read
into it), and submits with dispatch authorised. Hermes's supervisor reacts to the store file at once (30 s timer as
backup). Writing the brief by hand is where approval waits; the caller sees progress only by polling `GetTask`
(the Agent Card declares no streaming and no push notifications).

Decide:
- **Who drafts:** the orchestrator model, the Assistant, or a template filled by the operator; which model, at which
  level's floor ([Orchestrator floor per template](23-orchestrator-floor-per-template.md)).
- **Untrusted input:** the drafter must read caller text, which is a prompt-injection path. What the draft may and
  may not contain (e.g. `Files:` only inside the tenant project, no secrets or config paths, no new permissions), how
  it is checked mechanically before anyone sees it, and that a draft is never approved without the orchestrator or
  operator editing or confirming it.
- **Where the draft lives** until approval (not in `tasks/` until approved?) and how edits are recorded.
- **Clarify instead of draft:** when the request is too vague, the drafter proposes a question (the caller sees
  input required) rather than inventing scope.
- **Speed to the caller:** whether to offer A2A push notifications or streaming, depending on
  [Rust A2A SDK fit check](29-rust-a2a-sdk-check.md).

More facts (agent2mind, 2026-12-18): `mcp-guard.checkTaskPaths` already rejects task paths outside the project roots
("rejected_at_boundary"); briefs follow `tasks/TEMPLATE.md` (Goal, Classification and review, Scope, Acceptance
criteria, How to verify, Review evidence, Recovery, Constraints).

## Grilling (operator, 2026-12-18) — all accepted

1. **The project's orchestrator drafts**, with the model that meets the project's level floor; the Assistant only runs
   the mechanical checks.
2. **A sealed drafting call:** caller text is read only in a tool-less model call (no shell, no MCP, no files). Inputs:
   caller text, the project's glossary and capability list. Output: brief-template fields as structured data.
3. **Mechanical checks before anyone sees the draft** (Core, no model); failures are flagged and approve stays
   disabled until fixed:
   - `Files:` inside the project (`checkTaskPaths`);
   - protected files never appear: secrets and config (`.env`, keys, provider vault), CI (`.github/workflows`), agent
     rules (`AGENTS.md`, `CLAUDE.md`, `docs/agents/fleet.json`), auth and policy code; such requests need a
     hand-written brief;
   - no authorization, scope or recovery fields from the draft; only the approver sets them;
   - `How to verify` uses only commands the project already uses for tests.
4. **Never auto-approved**, at every level including Small: the orchestrator or the operator opens and approves; text
   from the caller is highlighted; the proposal keeps the first draft and the approved version.
5. **Drafts stay in the proposal record**, versioned, and are written to `tasks/a2a-<id>.md` only at approval.
6. **Ask instead of inventing scope:** a vague request yields a question, which also needs the orchestrator's or the
   operator's confirmation before the caller sees it.
   **Operator note:** "the orchestrator" means whichever model the project's settings choose (Claude, GPT, Gemini or
   another eligible model), not Claude only. Contract wording such as "Claude-approved" becomes
   **orchestrator-approved** in open-agent2mind.
7. **Callers keep polling for now**; push notifications are decided after
   [Rust A2A SDK fit check](29-rust-a2a-sdk-check.md).

## Resolution (2026-12-18)

The project's orchestrator drafts the brief in a sealed, tool-less call; the Core checks it mechanically (paths,
protected files, no permission fields, known verify commands); the orchestrator or operator always approves, with
caller text highlighted and draft versions kept; drafts reach `tasks/` only at approval; vague requests become
confirmed questions. Approval and questions belong to the project's orchestrator, whatever its vendor.
