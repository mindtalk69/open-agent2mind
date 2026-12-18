# Orchestrator floor per template

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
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

## Research during grilling (fetched 2026-12-18, AA Intelligence Index v5.0.2)

Cheap current models, highest listed effort: MiniMax-M4 47 ($0.80/$3.10 per 1M), Kimi K3.1 Pro 47 ($2/$10),
Qwen4 Max 43 ($1.50/$4.50), GLM-5.4 42 ($1.40/$4.40; 36 at high), DeepSeek V4.1 Flash 41 ($0.30/$1.20 peak,
half off-peak; 39 at high). Flash tier 25–29 (Qwen4 35B A3B, GLM-5.3-Flash, MiniMax-M3.1-Flash). No Kimi
newer than K3.1 Pro exists. Tool calling per vendor docs (AA does not record it). Sources: AA leaderboard and
model pages, vendor pricing pages (MiniMax, Alibaba, Z.ai, DeepSeek, Kimi).

## Grilling (operator, 2026-12-18)

Operator concern: costs are paid in rupiah, so a US-priced floor shuts cheap-but-sufficient models out of
small projects. Answers:

1. **A floor per level**, each tied to a reference:

   | Level (template) | Qualifies when | Reference |
   |---|---|---|
   | Hard (Full) | score ≥ 58 and trial passed | Claude Opus 5.5 @ xhigh |
   | Normal (Standard) | score ≥ 55 and trial passed | Claude Sonnet 5.5 @ max |
   | Small (Solo) | **trial passed** and score ≥ 40 (sanity bound) | admits the cheap-strong group at its highest effort; excludes the Flash tier |

   Scores are per model + effort; unknown stays not allowed. JEV re-confirms references on a new index version.
2. **One trial for every level**, passed once per model + effort; the level changes only the score.
3. **Lowering a project's level needs a confirmation** listing what changes (floor, roles turned off), recorded in
   the project's history, not a waiver. Raising is a plain setting.
4. **A profile's levels are computed**, not declared ("Good for: Hard, Normal, Small" from score + trial).
   Assigning it above that goes through the existing warning-and-waiver flow.
5. **A project may raise its own floor above its level's; lower always needs a waiver.** Replaces decision 5 of
   [Orchestrator floor score and effort level](20-orchestrator-floor-and-effort.md).
6. **Other roles: their trial is the floor for now**, plus hard rules (Assistant: tool calling; MS Decision:
   different provider and model family from JEV; Reviewer: never the implementer). A score floor comes only
   once a benchmark is shown to predict that job. Repeated failures in real runs send a model back to trial.
7. **Fixed at every level:** one dispatcher, gate before merge, reviewer ≠ implementer, unknown = not allowed,
   the Core check at dispatch, the orchestrator's reported model + effort compared with settings.
8. **Cost estimate** per orchestration run shown as a small caption on each profile card, in the operator's
   currency (IDR by default), from list price and the day's exchange rate with its date; an estimate, never a limit.

## Resolution (2026-12-18)

Floors per level: Hard 58 (Opus 5.5 @ xhigh), Normal 55 (Sonnet 5.5 @ max), Small = trial passed + score ≥ 40.
One trial everywhere; lowering a level is confirmed, raising is a setting; profile levels are computed; projects
may raise their floor, lowering needs a waiver; other roles are gated by their own trial plus hard rules; safety
rails are identical at every level; profile cards show an estimated run cost in rupiah.
