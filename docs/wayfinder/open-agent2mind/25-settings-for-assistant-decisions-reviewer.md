# Settings for Assistant, Decisions and Reviewer

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

The chosen settings page ([Settings page prototype](24-settings-page-prototype.md), variant D) covers the
Orchestrator. The operator (2026-12-18) wants the same page for the other roles, about three more sections:

- **Assistant (Hermes):** model selectable, optional.
- **Decisions (JEV), with an optional backup** (agent2mind's `ms-decision`).
- **Reviewer**, later.

agent2mind already has these roles in `roles.json` and its Settings tab: `hermes` ("Assistant · Hermes",
tools & task execution), `jev-decision` ("JEV", decision intelligence), `ms-decision` ("Microsoft Decision",
*an optional independent challenger that double-checks JEV*), `reviewer` (verification & approval, never
the implementer, with a `reviewerPolicy`). Each has `provider, model, fallback[], reasoningEffort`, and
there are decision and reviewer profiles like the orchestrator's.

Decide:
- **Backup or challenger:** agent2mind describes `ms-decision` as a *challenger* that runs alongside JEV;
  the operator calls it a *backup*. Is it used only when JEV fails, on every decision as a second opinion,
  or either (a setting)? What happens when the two disagree?
- **Eligibility per role:** does each role get its own quality floor and trial like the orchestrator
  (different benchmarks: tool use for the Assistant, judgement for Decisions, code review for the
  Reviewer), or a lighter rule? Which roles may be switched off by the template (Solo has no broker or JEV).
- **"Optional" model choice:** for the Assistant, does optional mean a default that works without choosing,
  or the role can be off?
- **Page layout:** one tab per role, or the Projects tab showing all roles per project and a Profiles tab
  grouped by role; how the four sections stay as clear as the orchestrator one.
- **Reviewer "later":** in the page now as read-only, or added in a later phase.

## Decided early (operator, 2026-12-18)

**Decisions = JEV + MS Decision, used both ways by impact:**
- **Routine:** MS Decision is a **backup**, called only when JEV is unavailable (down, no credits, error,
  no answer). This keeps routine decisions moving when JEV is down.
- **High impact:** MS Decision is a **challenger**: both run on the same decision. Agreement proceeds;
  **disagreement goes to the orchestrator** (evidence, not votes), and is never settled automatically.
- The two engines must be **different providers and model families**, so the second opinion is
  independent.

The remaining questions above stay open for the session that works this ticket.
