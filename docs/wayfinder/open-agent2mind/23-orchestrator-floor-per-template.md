# Orchestrator floor per template

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Should the orchestrator quality floor depend on the project's orchestration template, so a simpler
project can use a cheaper orchestrator profile without a waiver?

Operator (2026-12-18): there are several orchestrator profiles on purpose; some projects do not need the
best orchestrator model. This reopens decision 5 of
[Orchestrator floor score and effort level](20-orchestrator-floor-and-effort.md) ("a project may only
raise the floor; lower needs a waiver").

Decide:
- **A floor per template** (Solo / Standard / Full from the
  [Generic orchestration model](13-generic-orchestration-model.md)), e.g. Full = 58 (Opus 5.5 @ xhigh
  reference); what Standard and Solo get, each as a reference model + effort.
- **The trial** still applies to every tier (likely yes), possibly with a lighter calibration task for Solo.
- **Who picks the template** for a project, and whether moving a project to a lighter template to fit a
  cheaper model needs a confirmation or is just a setting.
- **Whether a profile declares its tier** ("for: Solo") so the settings page can show which projects
  it may serve, and what happens when a profile is assigned to a project above its tier.
- What stays fixed in every tier (one dispatcher, gate before merge, reviewer != implementer).

Input from [Settings page prototype](24-settings-page-prototype.md): the chosen page asks "How demanding
is this project?" (Small / Normal / Hard) per project, so the template choice is on the page and each
level needs a floor the page can show.

Scope widened by [Settings for Assistant, Decisions and Reviewer](25-settings-for-assistant-decisions-reviewer.md):
decide floors for every role, each on its own measure (Assistant: tool use; Decisions: judgement;
Reviewer: code review), per level where the role is on.
