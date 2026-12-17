# Orchestrator-capable models and their VS Code tools

Type: `wayfinder:research` · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Which current models clear the orchestrator quality floor, and which VS Code agent tool can run each
one with all three requirements from
[VS Code host and orchestrator eligibility](17-vscode-host-and-orchestrator-eligibility.md):
agent2mind MCP tools, a shell for `agent-dispatch`, and loading the project's instruction file?

- Candidates named by the operator: Claude Opus, GPT astra, and Google's **Neon** (a recent Google
  model; confirm its exact model id). Add other high-scoring models found, MoE included.
- For each: Artificial Analysis score (then modelgrep), source URL, `fetchedAt`, benchmark version.
- VS Code tools to check: Claude Code extension, Codex extension, GitHub Copilot agent mode (model
  picker), Gemini Code Assist, and others found. For each: which models it runs, MCP support, shell or
  terminal access, which instruction file it loads.
- Propose a floor score with the evidence behind it. Unknown stays unknown.
