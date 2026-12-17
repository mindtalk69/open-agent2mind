# Orchestrator-capable models and their VS Code tools

Type: `wayfinder:research` · Status: closed · Assignee: claude · Blocked by: —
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

## Resolution (2026-12-18)

Findings: branch `research/orchestrator-models-vscode` (commit `8b9d2b0`, never merged),
`docs/research/orchestrator-models-vscode.md`. Source: Artificial Analysis Intelligence Index v5.0.2,
fetched 2026-12-18.

- "Neon" = **Gemini 4 Neon** (`gemini-4-neon`): 62 at xhigh, 60 at high (default).
- Top scores: Claude Fable 5.2 65 (max), GPT-6.3 Astra 64 (max), Gemini 4 Neon 62, Gemini 4 Carbon 60,
  Claude Opus 5.5 59 (max) / 58 (xhigh) / 52 (high) / 48 (medium, the API default).
- **The score belongs to model + effort level**, not the model alone.
- MoE: only Kimi K3.1 Pro is a confirmed MoE (47); closed models do not disclose their architecture.
- **Proposed floor: 58** at the effort the tool really runs (admits Opus 5.5 xhigh/max, Fable 5.2,
  GPT-6.3 Astra, Gemini 4 Neon, Gemini 4 Carbon). This is a proposal; the operator decides in
  [Orchestrator floor score and effort level](20-orchestrator-floor-and-effort.md).
- Tools fully meeting MCP + shell + instruction file: **Claude Code extension** (Opus 5.5, Fable 5.2;
  `CLAUDE.md`) and **GitHub Copilot agent** (`AGENTS.md`; runs Astra and Neon, but effort setting for
  those is undocumented, so their score there is unknown).
- Gaps: Codex IDE extension does not list GPT-6.3 Astra; Codex and Copilot sandboxes may block
  `agent-dispatch` writes outside the workspace (unverified); Gemini Code Assist loads only `GEMINI.md`
  (fails); Cline's MCP and shell support undocumented.

### Correction (operator, 2026-12-18)

**Antigravity (`agy`)**, Google's newer agent IDE, does load `AGENTS.md` (also `GEMINI.md` and
`.agents/rules/*.md`; rules stack) and supports MCP via `.agents/mcp_config.json` or
`~/.gemini/config/mcp_config.json` (antigravity.google/docs/rules, /docs/mcp, fetched 2026-12-18). So the
Gemini path is open through Antigravity, not Gemini Code Assist. Checked via Context7 (`/websites/antigravity_google`, 2026-12-18):

- **It is in VS Code.** Google ships an official VS Code extension, *Google Antigravity*
  (`Google.google-antigravity`, VS Code 1.90+), which installs the local `agy` backend on first launch.
  The standalone Antigravity IDE is a separate option. (Also usable over ACP via a community client.)
- **Effort is selectable.** Gemini 4 Neon offers Low / Medium (default) / High / **Extra** (= `xhigh`;
  CLI `--model gemini-4-neon-xhigh` or `--effort xhigh`). Note the Antigravity default is Medium,
  which has no AA score in our research, so the orchestrator must be set to High or Extra.
- **Shell: yes, sandboxed.** Terminal commands run inside a terminal sandbox (`auto` mode default,
  or `toolPermission: proceed-in-sandbox`); commands outside it are evaluated or prompted. Writing
  outside the workspace asks, unless allow-listed, e.g. `write_file(/srv/orca/briefs)`,
  `unsandboxed(agent-dispatch ...)`. Whether `agent-dispatch` (worktrees, briefs) works under these
  rules is for the [VS Code smoke task](19-orchestrator-in-vscode-smoke.md).

Result: **Antigravity extension + Gemini 4 Neon at High (60) or Extra (62)** is a third qualifying pair,
on the same terms as the other two (MCP, shell, `AGENTS.md`), pending the smoke test.
