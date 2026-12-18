# VS Code host and orchestrator eligibility

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: [Plugin and add-in hosts](10-plugin-and-addin-hosts.md), [Generic orchestration model](13-generic-orchestration-model.md)
Map: [open-agent2mind](MAP.md)

## Question

agent2mind already runs as a plugin in Orca. How does open-agent2mind work in VS Code, and can the
operator's orchestrator run there? The orchestrator's model matters to the operator.

## Facts at the start (2026-12-18)

- The orchestrator is not inside any plugin. It is an agent session with the agent2mind MCP tools and
  `agent-dispatch`. A plugin panel only shows the work.
- Ticket 10 already set the hosts: Orca first, then VS Code. VS Code custom UI is a webview.

## Grilling (operator, 2026-12-18)

1. **Same map.** VS Code tickets go on this map; no new map.
2. **The orchestrator model is user-defined.** It is whatever model fills the orchestrator role kind in
   the project's `orchestration.json`. It is not fixed to Claude Code or Opus. The VS Code agent tool
   follows the model: Claude Code for Opus, the Codex extension for GPT, and so on.
3. **VS Code extension = read-only webview panel** over the Core's local API, like the Orca plugin. No
   orchestration logic in it.
4. **Timing.** Prove now that an orchestrator works inside VS Code with today's tools
   ([task ticket](19-orchestrator-in-vscode-smoke.md)). The panel waits until after desktop Phase 1
   and the Orca repoint.
5. **No Orca worker panes in VS Code.** Dispatch goes through `agent-dispatch` and Hermes only; the
   gate and review do not depend on the host.
6. **MoE models** qualify only if they also reach the high quality floor. Architecture is neither a
   pass nor a block.
7. **Quality floor** = a minimum score from external evidence (Artificial Analysis first, then
   modelgrep; source and `fetchedAt` kept), confirmed by JEV. The operator may override it, with a
   recorded reason. An unknown score means not eligible.
8. **JEV checks** when the orchestration is saved and again each time a plan starts executing.
9. **The tool qualifies too.** The VS Code tool running the model must have the agent2mind MCP tools, a
   shell for `agent-dispatch`, and must load the project's instruction file (`CLAUDE.md` or `AGENTS.md`).
10. **No eligible model** → refuse to start and escalate. **But** the user may insist on a weaker
    model after a clear warning that results may be worse, which they must confirm.
11. **The waiver** is stored in `orchestration.json`: who, when, the model, JEV's verdict, and the
    warning text accepted. It applies to one orchestration revision and one model; changing either asks
    again. Every front end shows a "weaker orchestrator (waived)" banner.

Terms recorded in `CONTEXT.md`: Orchestrator eligibility, Orchestrator waiver.

## Resolution (2026-12-18)

open-agent2mind is usable in VS Code, and it is worth doing. The orchestrator is the model the user
assigns to the orchestrator role, running in whichever VS Code agent tool serves that model. It must
pass the quality floor (external score + JEV, at save and at plan start) and its tool must have MCP, a
shell and the instruction file. A weaker model is allowed only with a recorded, per-revision waiver the
user confirmed. Our VS Code extension is a read-only webview over the Core, built after desktop
Phase 1. Which models and tools qualify today is the
[research ticket](18-orchestrator-capable-models-and-vscode-tools.md).
