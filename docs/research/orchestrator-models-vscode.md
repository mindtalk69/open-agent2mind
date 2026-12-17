# Orchestrator-capable models and their VS Code tools

Research for wayfinder ticket
[18-orchestrator-capable-models-and-vscode-tools](../wayfinder/open-agent2mind/18-orchestrator-capable-models-and-vscode-tools.md)
(context: [17-vscode-host-and-orchestrator-eligibility](../wayfinder/open-agent2mind/17-vscode-host-and-orchestrator-eligibility.md)).
All sources fetched **2026-12-18** (`fetchedAt` for every row below unless noted). Benchmark:
**Artificial Analysis Intelligence Index v5.0.2** (9 evaluations: AA-Briefcase v1.1, AutomationBench-AA,
GDP.pdf, FrontierCode-AA 2.0, Terminal-Bench 4.1, CritPt v2 Hard, Terminal-Bench-Science 0.1,
AA-Omniscience v1.1, HLE-Diamond), per the
[AA methodology page](https://artificialanalysis.ai/methodology/intelligence-benchmarking). AA gives no
release date for v5.0.2; it mentions a November 2026 regrade "as part of Intelligence Index v5.0.2".

modelgrep was **not consulted**: Artificial Analysis had a score for every candidate, so the fallback
was not needed. JEV was **not run**: this is research, not an assignment.

## Summary

| Question | Answer |
|---|---|
| Google "Neon" exact id | **Gemini 4 Neon**, API id `gemini-4-neon`, released 2026-11-18. |
| Top scorers (AA v5.0.2, best setting) | Claude Fable 5.2 Max 65 · GPT-6.3 Astra Max 64 · Gemini 4 Neon Xhigh 62 · Gemini 4 Carbon High 60 · Claude Opus 5.5 Max 59. |
| Key caveat | **The score belongs to a model + effort setting, not a model.** Opus 5.5 is 59 at max but 52 at high and 48 at medium (the API default is `medium`). Eligibility must pin the effort. |
| Proposed floor | **58** on AA Intelligence Index v5.0.2, at the effort the tool actually runs. |
| Pairs that clear all checks on today's evidence | Claude Opus 5.5 (max/xhigh) or Claude Fable 5.2 in the **Claude Code VS Code extension**; GPT-6.3 Astra and Gemini 4 Neon in **GitHub Copilot agent (Copilot harness)**, provided the effort setting can be confirmed. |
| Largest gaps | GPT-6.3 Astra is not listed for the Codex IDE extension; Copilot's effort level for Astra/Neon is undocumented; Gemini Code Assist loads only `GEMINI.md` in VS Code; MoE status of every closed model is undisclosed. |

## 1. Candidate models

Scores from the AA leaderboard ([leaderboard](https://artificialanalysis.ai/leaderboards/models)) and each
model page. "MoE" is only filled in where a source states it.

| Model (exact API id) | Vendor | AA Index v5.0.2 by setting | Released | MoE | Price (per 1M in/out) | Sources |
|---|---|---|---|---|---|---|
| Claude Fable 5.2 (`claude-fable-5-2`) | Anthropic | Max 65 · Xhigh 62 · High 62 · Medium 56 · Low 54 | 2026-11-09 | not disclosed | $8 / $40 | [AA](https://artificialanalysis.ai/models/claude-fable-5-2), [Anthropic models](https://platform.claude.com/docs/en/about-claude/models/overview) |
| GPT-6.3 Astra (`gpt-6.3-astra`) | OpenAI | Max 64 · Persistent 63 · Xhigh 62 | 2026-12-11 | not disclosed | $8 / $40 | [AA](https://artificialanalysis.ai/models/gpt-6-3-astra), [OpenAI launch](https://openai.com/index/introducing-gpt-6-3-astra/) |
| Gemini 4 Neon (`gemini-4-neon`) | Google | Xhigh 62 · High 60 (default) · Medium 55 · Low 44 | 2026-11-18 | not disclosed | $3 / $15 | [AA](https://artificialanalysis.ai/models/gemini-4-neon), [Google blog](https://blog.google/innovation-and-ai/models-and-research/gemini-models/introducing-gemini-4-neon/), [AI Studio models](https://aistudio.google.com/docs/models) |
| Gemini 4 Carbon (`gemini-4-carbon`) | Google | High 60 · Medium 58 · Low 54 | 2026-10-28 | not disclosed | unknown (not fetched) | [AA](https://artificialanalysis.ai/models/gemini-4-carbon), [AI Studio models](https://aistudio.google.com/docs/models) |
| Claude Opus 5.5 (`claude-opus-5-5`) | Anthropic | Max 59 · Xhigh 58 · High 52 · Medium 48 · Low 35 | 2026-09-22 | not disclosed | $4 / $20 | [AA](https://artificialanalysis.ai/models/claude-opus-5-5), [Anthropic models](https://platform.claude.com/docs/en/about-claude/models/overview) |
| GPT-6.2 Sol | OpenAI | Max 57 | unknown (not fetched) | not disclosed | unknown | [AA leaderboard](https://artificialanalysis.ai/leaderboards/models) |
| Claude Sonnet 5.5 (`claude-sonnet-5-5`) | Anthropic | Max 55 | unknown (not fetched) | not disclosed | $2 / $10 | [AA leaderboard](https://artificialanalysis.ai/leaderboards/models) |
| GPT-6.1 Sol (`gpt-6.1-sol`, this project's `codex` lane) | OpenAI | Max 55 · Xhigh 52 · High 50 · Medium 46 | 2026-09-29 | not disclosed | unknown | [AA](https://artificialanalysis.ai/models/gpt-6-1-sol) |
| Gemini 4 Hydrogen Xhigh | Google | 54 | unknown | not disclosed | unknown | [AA leaderboard](https://artificialanalysis.ai/leaderboards/models) |
| Kimi K3.1 Pro (open weights) | Moonshot (Kimi) | 47 | 2026-10-23 | **Yes: MoE, 2.8T total / 104B active** | unknown | [AA](https://artificialanalysis.ai/models/kimi-k3-1-pro) |
| MiniMax-M4 Max | MiniMax | 47 | unknown | not checked | unknown | [AA leaderboard](https://artificialanalysis.ai/leaderboards/models) |

Notes:

- The highest open-weights models on the leaderboard (MiniMax-M4 47, Kimi K3.1 Pro 47, Qwen4 Max 43,
  GLM-5.4 Max 42, DeepSeek V4.1 Flash 41) are 11+ points below the top five. The only MoE model with a
  confirmed architecture (Kimi K3.1 Pro) sits at 47. Under ticket 17's rule (architecture neither passes
  nor blocks) no MoE model currently clears a floor in the high-50s.
- Claude Mythos 5.2 exists but is limited availability (verified organizations only), per the Anthropic
  models page; it is not a practical orchestrator candidate.
- Gemini 4 Argon is deprecated: from 2026-12-15 `gemini-4-argon` routes to `gemini-4-carbon`
  ([AI Studio models](https://aistudio.google.com/docs/models)).
- Google's own blog claims Neon scored 61 at xhigh; AA's page shows 62 today. Use AA's figure.

## 2. VS Code agent tools

Requirements from ticket 17: (a) agent2mind MCP tools, (b) a shell for `agent-dispatch`,
(c) loads the project instruction file (`CLAUDE.md` or `AGENTS.md`). This repo has both files, and
`AGENTS.md` carries the same orchestrator contract as `CLAUDE.md`.

| Tool | Models it runs (candidates above) | MCP | Shell / terminal | Instruction file | Sources |
|---|---|---|---|---|---|
| **Claude Code extension** (`anthropic.claude-code`) | Opus 5.5, Fable 5.2 (needs v2.1.321+; may bill to usage credits; never the default, select explicitly), Sonnet 5.5, Haiku 5.5. Effort level selectable in the extension. Bedrock / Google Cloud / Foundry / gateway also supported. | Yes (MCP servers and plugins, shared with the CLI) | Yes ("read, create, and edit files … and run commands") | `CLAUDE.md` / `.claude/CLAUDE.md` / `CLAUDE.local.md`. `AGENTS.md` is read **only if no `CLAUDE.md` exists** (v2.1.277+), unless the Project instructions setting changes it. | [VS Code page](https://code.claude.com/docs/en/vs-code), [model config](https://code.claude.com/docs/en/model-config), [memory](https://code.claude.com/docs/en/memory) |
| **OpenAI Codex extension** | Codex models page lists `gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6.2-astra`, `gpt-6-astra`, `gpt-6.1-sol`, `gpt-6.1-terra`, `gpt-6-luna`. **GPT-6.3 Astra's entry lists only the desktop app and CLI, not the IDE extension.** Third-party reports of "not supported when using Codex with a ChatGPT account" errors exist (unverified). | Yes; IDE extension shares `~/.codex/config.toml` (and trusted-project `.codex/config.toml`) with the CLI | Yes; sandboxed: read-only, workspace-write (network off by default), or full access (`--yolo`) | `AGENTS.override.md` / `AGENTS.md`, plus names in `project_doc_fallback_filenames`; `CLAUDE.md` only if added there. Docs describe discovery for the TUI; IDE not stated explicitly. | [models](https://learn.chatgpt.com/docs/models), [MCP](https://learn.chatgpt.com/docs/extend/mcp), [settings](https://learn.chatgpt.com/docs/developer-settings?surface=ide), [approvals](https://learn.chatgpt.com/docs/agent-approvals-security), [AGENTS.md](https://learn.chatgpt.com/docs/agent-configuration/agents-md) |
| **GitHub Copilot agent, Copilot harness** | GitHub's supported-models page lists Claude Fable 5.2, Claude Opus 5.5, GPT-6.3 Astra, Gemini 4 Neon, Gemini 4 Carbon, Kimi K3.1 Pro (all GA); Opus 5.5, Fable 5.2, Astra, Neon, Carbon marked "Included" in VS Code. Configurable reasoning is documented for Opus 5.5 and Fable 5.2 in VS Code; **not documented for GPT-6.3 Astra or Gemini 4 Neon**. BYOK supported. | Yes, stdio and HTTP (Chat: Open Customizations > MCP Servers; workspace `.mcp.json`) | Yes, built-in shell tool; approvals and sandbox are separate settings | `.github/copilot-instructions.md` or `AGENTS.md` (not `CLAUDE.md`) | [supported models](https://docs.github.com/en/copilot/reference/ai-models/supported-models), [language models](https://code.visualstudio.com/docs/copilot/customization/language-models), [MCP](https://code.visualstudio.com/docs/copilot/chat/mcp-servers), [agent tools](https://code.visualstudio.com/docs/copilot/agents/agent-tools), [instructions](https://code.visualstudio.com/docs/copilot/customization/custom-instructions) |
| **VS Code Claude harness** (Claude Agent SDK inside VS Code chat) | Anthropic and Copilot-routed Claude models; exact list not stated | not stated | not stated (links to Claude permission modes) | `CLAUDE.md` | [harnesses](https://code.visualstudio.com/docs/agents/run/agent-harnesses), [instructions](https://code.visualstudio.com/docs/copilot/customization/custom-instructions) |
| **VS Code Codex harness** (via Codex extension) | Copilot and ChatGPT models; Copilot-backed needs Copilot Pro+ | not stated | not stated (links to Codex approval presets) | `AGENTS.md` | same as above |
| **Gemini Code Assist** (agent mode) | Not named. Docs say VS Code agent mode "uses the Gemini CLI, which is not optimized for the latest Gemini models" and recommend Antigravity CLI. Gemini 4 Neon availability here: **unknown**. | Yes, `mcpServers` in `~/.gemini/settings.json` | Yes, restrictable via `coreTools` / `excludeTools` | **`GEMINI.md` only** in VS Code (IntelliJ also reads `AGENT.md`) | [agent mode](https://docs.cloud.google.com/gemini/docs/codeassist/use-agentic-chat-pair-programmer) |
| **Cline** | BYOK; model list not checked | not on fetched page (unknown) | not on fetched page (unknown) | `.clinerules/`, `.cline/rules/`, `.cursorrules`, `.windsurfrules`, `AGENTS.md`, `~/.agents/AGENTS.md`; not `CLAUDE.md` | [Cline rules](https://docs.cline.bot/features/cline-rules) |

Google Antigravity (where Neon is offered to AI Pro/Ultra subscribers per the Google blog) is a separate
Google product, not a VS Code extension; it was not checked against the three requirements.

## 3. Model-to-tool pairs

| Model @ setting | Score | Tool | MCP | Shell | Instruction file | Verdict |
|---|---|---|---|---|---|---|
| Claude Fable 5.2 @ high or above | 62–65 | Claude Code extension | yes | yes | `CLAUDE.md` | **Qualifies** (plan/credit cost caveat) |
| Claude Opus 5.5 @ max / xhigh | 59 / 58 | Claude Code extension | yes | yes | `CLAUDE.md` | **Qualifies**, only with effort pinned to xhigh or max |
| Claude Opus 5.5 @ high / medium | 52 / 48 | Claude Code extension | yes | yes | `CLAUDE.md` | Below floor |
| GPT-6.3 Astra @ xhigh+ | 62–64 | Codex extension | yes | yes (sandbox caveat) | `AGENTS.md` | **Unconfirmed**: Astra not listed for the IDE extension |
| GPT-6.3 Astra | 62–64 if effort ≥ xhigh | Copilot harness | yes | yes | `AGENTS.md` | **Qualifies on tool**; score unknown until Copilot's effort for Astra is confirmed |
| Gemini 4 Neon | 60 (high) / 62 (xhigh) | Copilot harness | yes | yes | `AGENTS.md` | **Qualifies on tool**; effort undocumented, but even its default `high` scores 60 if Copilot uses it (unverified) |
| Gemini 4 Neon | 60–62 | Gemini Code Assist | yes | yes | `GEMINI.md` only | **Fails (c)** unless a `GEMINI.md` is added; Neon availability unknown |
| Opus 5.5 / Fable 5.2 | as above | Copilot harness | yes | yes | `AGENTS.md` | **Qualifies** (configurable reasoning documented in VS Code) |

## 4. Proposed floor

**Floor: 58 on Artificial Analysis Intelligence Index v5.0.2, scored at the effort setting the tool
actually runs. Re-check when AA changes the index version.**

Reasoning from the evidence above:

1. The operator's default orchestrator (Claude Opus 5.5) scores 58 at xhigh and 59 at max. A floor
   must admit the operator's current choice at its intended configuration; 58 does, at xhigh or above.
2. 58 is at or above every model this project's `CLAUDE.md` lane table assigns to workers that has an
   AA score (GPT-6.1 Sol Max 55, Kimi K3.1 Pro 47, Grok 4.7 Xhigh 35; `agy`'s
   `gemini-4-carbon-medium` scores 58 at medium). The orchestrator is therefore at least as strong
   as the workers it reviews, matching the "high class" rule in the orchestrator contract.
3. 58 is a natural gap: the next scores below are GPT-6.2 Sol Max 57 and Claude Sonnet 5.5 Max 55,
   which the contract treats as "standard" class. Above it, five models from three vendors pass
   (Fable 5.2, GPT-6.3 Astra, Gemini 4 Neon, Gemini 4 Carbon, Opus 5.5), so no vendor lock-in.
4. Scores are per setting. Opus 5.5 at the API default `medium` is 48; storing "Opus 5.5 = 59" without
   its effort would admit a 48-point configuration. The eligibility record must store the model id
   **and** effort, and the tool must be able to set that effort.

Alternative considered: **55** (admits Sonnet 5.5, GPT-6.1 Sol, GPT-6.2 Sol). Rejected because it
erases the gap between orchestrator and worker models. An operator who wants these can use the
waiver from ticket 17.

## 5. Open questions

1. **GPT-6.3 Astra in the Codex IDE extension.** OpenAI's models page lists it for app and CLI only.
   Needs a hands-on check (ticket 19 smoke) or a doc update.
2. **Copilot effort levels for Astra and Neon.** GitHub documents configurable reasoning only for
   Opus 5.5 and Fable 5.2. Without a known effort the AA score is unknown, which under ticket 17 means
   not eligible.
3. **Codex sandbox vs `agent-dispatch`.** workspace-write limits writes to the working directory and
   turns network off by default. `agent-dispatch` creates worktrees and writes
   `/srv/orca/briefs/<repo>/…`, so a Codex orchestrator likely needs extra writable roots, network, or
   full access. Same question for Copilot's sandbox settings. Not verified.
4. **Claude Code with both files present.** It reads `CLAUDE.md` and skips `AGENTS.md` by default. In
   this repo both carry the orchestrator contract, so it works, but a project with a thin `CLAUDE.md`
   would lose the contract. Does eligibility check the *content* of the loaded file?
5. **VS Code Claude and Codex harnesses** (inside Copilot chat): MCP and shell support undocumented.
6. **Gemini Code Assist**: which Gemini model agent mode uses, and whether a `GEMINI.md` pointer
   (or import) to `AGENTS.md` would satisfy requirement (c).
7. **MoE status** of every closed model is undisclosed; only Kimi K3.1 Pro is confirmed MoE.
8. **JEV confirmation** of the floor (ticket 17 item 7) has not been run.
9. Cline, Kilo Code, and other BYOK extensions: MCP and shell not verified from primary docs.
