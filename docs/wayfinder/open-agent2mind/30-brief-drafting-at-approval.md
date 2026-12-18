# Brief drafting at approval

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: —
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
