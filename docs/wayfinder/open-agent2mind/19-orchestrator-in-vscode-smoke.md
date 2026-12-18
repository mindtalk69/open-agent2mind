# Prove an orchestrator works inside VS Code today

Type: `wayfinder:task` · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Can today's orchestrator run inside VS Code with nothing built? HITL: on the operator's workstation.

Checklist:
1. Install the Claude Code VS Code extension; open this repo.
2. Confirm it loads `CLAUDE.md` and lists the `agent2mind` MCP tools (for example `fleet_capabilities`).
3. Run one bounded `agent-dispatch` task through the normal Hermes path and watch it in
   `agent-dispatch list`.
4. Optional second pass: the Google Antigravity extension with Gemini 4 Neon at Extra; check that
   `agent-dispatch` can write worktrees and `/srv/orca/briefs` under its terminal sandbox (allow-list if needed).
5. Record what worked, what failed, and any config that had to be copied.

The result decides whether "orchestrator in VS Code" needs any building before the panel exists.
