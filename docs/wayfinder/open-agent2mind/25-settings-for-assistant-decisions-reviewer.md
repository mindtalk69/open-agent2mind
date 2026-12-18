# Settings for Assistant, Decisions and Reviewer

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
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


## Grilling (operator, 2026-12-18) — all recommendations accepted

Fact: agent2mind's reviewer policy already has `disabled`, `advisory`, `automatic` (default), `mandatory`.

1. **Eligibility per role, scaled to the job.** Every role is checked as model + effort level; unknown is
   not allowed; the waiver works as for the orchestrator.
   - **Assistant (Hermes):** tool-calling support + a short tool-use trial; no high floor.
   - **Decisions (JEV, MS Decision):** a judgement floor + a calibration trial on known past decisions
     (`/var/log/jev/gate.jsonl`).
   - **Reviewer:** a code-review floor + a trial that finds planted bugs in a known diff.
   The floor numbers are decided in [Orchestrator floor per template](23-orchestrator-floor-per-template.md).
2. **The level switches roles on:**

   | Level | Orchestrator | Assistant | Decisions | Reviewer |
   |---|---|---|---|---|
   | Small (Solo) | on | off | off (tests are the gate) | second pass or operator |
   | Normal (Standard) | on | optional | JEV, no challenger | automatic |
   | Hard (Full) | on | on | JEV + MS Decision (backup / challenger) | mandatory |

3. **"Optional" Assistant** = off by default on Normal; switching it on asks for a model. Always on with a
   working default on Hard.
4. **Layout stays variant D:** Projects tab shows each project's active roles as rows; Profiles tab is
   grouped by role (a row of texture cards per role).
5. **Reviewer** shown from the start, read-only (model + policy); editing in a later phase.

## Resolution (2026-12-18)

The settings page covers all four roles in the variant D layout. The project's level decides which roles
are on; each role is checked as model + effort against its own job (tool use, judgement, code review) with
its own trial; Decisions use MS Decision as backup for routine and challenger for high impact, disagreement
to the orchestrator; the Assistant is optional on Normal; the Reviewer is visible now and editable later.
