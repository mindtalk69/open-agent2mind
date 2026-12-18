# Orchestrator floor score and effort level

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: [Orchestrator-capable models and their VS Code tools](18-orchestrator-capable-models-and-vscode-tools.md)
Map: [open-agent2mind](MAP.md)

## Question

Does the operator accept a quality floor of **58 on Artificial Analysis v5.0.2**, measured at the
effort level the tool actually runs, and should orchestrator eligibility (and the waiver) record
**model + effort level** rather than the model alone? Also: when a tool cannot show or set its effort
level (Copilot for Astra and Neon), is the score unknown and therefore not eligible? Evidence is in
the research ticket's resolution.

## Grilling round 1 (operator, 2026-12-18) — all recommendations accepted

1. **Floor = 58 on Artificial Analysis v5.0.2**, measured at the effort level the tool actually runs.
2. **Eligibility is judged on model + effort level** (e.g. `claude-opus-5-5 @ xhigh`). Eligibility, the
   JEV check and the waiver all record the pair; changing the effort is the same as changing the model.
3. **An effort level a tool can't show or set** means score unknown, so not eligible (waiver possible).
   Consequence accepted: Claude Code with Opus 5.5 at its default medium (48) fails; pin xhigh or max.
4. **The floor is stored as a reference model + effort level** ("at least Opus 5.5 @ xhigh"), with 58
   recorded as its v5.0.2 score; the Core maps it to the current benchmark version. If the reference is
   retired, the operator picks a new one.
5. _(Superseded by [Orchestrator floor per template](23-orchestrator-floor-per-template.md): the floor is per level.)_ **The Core holds one default floor; a project may raise it** in `orchestration.json`. Lowering it is
   not a setting; it goes through the waiver.

## Grilling round 2 (operator, 2026-12-18) — all recommendations accepted

The operator asked whether a new model is validated internally. It was not (the lane probe is planned,
not built, and is for workers).

6. **Orchestrator trial required.** A model + effort pair is eligible only after it passes an internal
   trial: a fixed calibration objective in a throwaway repo, where the Core checks it writes a plan and
   a brief (`Files:`, acceptance, verify), asks Hermes and JEV before dispatch, dispatches one bounded
   task via `agent-dispatch` without writing production code itself, and runs the gate and reports the
   result faithfully. Evidence and logs are stored next to the score; the trial reruns on any model or
   effort change. It reuses the planned lane probe with an orchestrator calibration task.
7. **Demotion.** Repeated contract breaks in real runs (dispatch without JEV, implementing itself,
   skipping the gate; from `tasks/ROUTING-LOG.md` and coordination records) demote the pair and require
   a new trial. Threshold set by the operator; default 2 within 14 days.
8. **The rule:** score >= floor (Opus 5.5 @ xhigh reference, 58) **and** trial passed.

## Grilling round 3: settings surface (operator, 2026-12-18) — beyond this ticket's question, recorded here

9. **One orchestrator settings page, in two steps.** Read-only before scoped tokens (model + effort,
   score, trial, JEV verdict, waiver banner); editing after scoped tokens (model + effort, raise the
   floor, confirm a waiver, start a trial), always through the same Core validator as file and CLI.
10. **Built natively with tauri-ui** (Tauri 2 + shadcn/ui + React; `agmmnn/tauri-ui`, MIT) as a page
    bundled with the shell. The dashboard stays loaded from the server (the 2026-12-12 direction and
    command-deck r1.3 stand).
11. **The connect page stays plain HTML** until command-deck r1.3 finishes, then moves to tauri-ui as a
    separate task.
12. **shadcn's theme variables map onto `tokens.css`**, which stays the single source; the CI drift check
    covers the new page.
13. **The page talks to the Core with the browser's `fetch`** over HTTP (Core allows the shell's origin
    via CORS; the shell's CSP `connect-src` allows the Core). Each host supplies only the token through
    one small adapter (one Tauri command in the shell). No other `invoke`, no Tauri HTTP plugin, so the
    same page can be served into Orca and VS Code.

Follow-ups moved to [Orchestrator settings data and channels](21-orchestrator-settings-data-and-channels.md).
Licensing and commercial packaging: out of scope for now (operator: "make it work first, business later").

## Resolution (2026-12-18)

An orchestrator is eligible as a **model + effort** pair only when it scores at least the floor
(reference Opus 5.5 @ xhigh = 58 on AA v5.0.2, mapped to newer versions by the Core) **and** passes an
internal orchestrator trial; an effort the tool cannot show is unknown and not eligible. The Core holds
the default floor; projects may only raise it, and anything lower needs the waiver. Repeated contract
breaks demote the pair and require a new trial. Its settings live on one native tauri-ui page, read-only
until scoped tokens, talking to the Core over HTTP.
