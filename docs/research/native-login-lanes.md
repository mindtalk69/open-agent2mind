# Native-login lanes in OpenShell sandboxes

Research for wayfinder ticket
[15-native-login-lanes-in-sandboxes](../wayfinder/open-agent2mind/15-native-login-lanes-in-sandboxes.md).
Researched 2026-12-14. All web pages below were fetched on 2026-12-14. Installed OpenShell is 0.1.11;
latest stable is **v0.1.12** (released 2026-12-08). No login directory or credential file on this machine
was read; "what the CLI stores" is taken from vendor docs only.

In citations, `OS:` is `https://docs.nvidia.com/openshell/latest/` (latest = v0.1.12 docs) and
`GH:` is `https://github.com/ai-openshell/openshell`.

## Summary

1. **OpenShell can carry an OAuth login without the sandbox holding the refresh token, and it already
   could in 0.1.11.** A provider profile can declare `refresh: strategy: oauth2_refresh_token`; the
   gateway keeps the refresh token in its credential driver, mints short-lived access tokens, rotates them,
   and the sandbox sees one stable opaque placeholder. A first-party example does exactly this for Codex
   (`examples/codex-app-server`, present at tags v0.1.11 and v0.1.12). So the ticket's "no profile for
   carrying an OAuth login" (ticket 01) is out of date.
2. **Only codex has a vendor-verified path today.** For other subscription CLIs there is no example profile,
   and each needs a profile written, a documented OAuth client id and token endpoint, and a CLI that accepts
   an externally managed access token.
3. **`fleet.json` `provider: null` does not mean "subscription login".** Most null-provider lanes are
   configured with models that name an API provider (`azfoundry/...`, `openrouter/...`, `azure/...`,
   `glm-5.3-flash` via an OpenAI-compatible provider). They most likely already use an API key held in the
   CLI's own config, which is simply not registered in the agent2mind vault. Registering it as a vault
   Provider makes them sandboxable under ticket 14 with no OAuth work. This is an inference from model
   strings and flags; the CLI configs were deliberately not inspected.

## Inventory (from `docs/agents/fleet.json`, 15 lanes)

Lanes with a vault Provider (sandboxable under ticket 14): `dsh` (deepseek), `pi` (azure-foundry),
`opencode` (sumopod). Vault provider ids and endpoints are in `agent2mind/data/providers.json`
(azure-openai, openrouter, openai, opencode-go, kimi, gemini, deepseek, anthropic, copilot, jev,
azure-foundry, custom-openai, sumopod). `codex` has `provider: native` with a fallback `azure-foundry-1`.
The remaining 11 lanes have `provider: null`: `agy`, `codebuddy`, `copilot`, `omp`, `kilocode`, `goose`,
`qwen`, `kimi`, `cline`, `muse`, `aider`. `claude` is the coordinator, not a lane, but is covered for
completeness because ticket 01 raised it.

## OpenShell capabilities (0.1.11 vs 0.1.12)

- **Gateway-managed OAuth refresh.** Profiles carry `credentials[].refresh` with strategies `static`,
  `external`, `oauth2_refresh_token`, `oauth2_client_credentials`, `google_service_account_jwt`
  (plus `aws_sts_assume_role` and `github_app_installation` for the CLI). Refresh material keys for
  `oauth2_refresh_token` are `client_id`, `refresh_token`, optional `client_secret`. Secret material is held by
  the active credential driver and resolved only while the gateway mints; the minted token is written back
  and the workload placeholder stays stable across rotations. If the issuer rotates the refresh token, the
  gateway stores the replacement itself.
  ([OS:how-it-works/providers/profiles](https://docs.nvidia.com/openshell/latest/how-it-works/providers/profiles.md),
  sections "Refresh Metadata" and "Configure Credential Refresh").
- **Refresh worker.** The gateway runs a worker that sweeps watched credentials and refreshes
  `refresh_before` (default gateway-wide, profile-overridable) the expiry; `openshell provider refresh
  status|configure|rotate|delete` operate it; failures are classified (`retry`, `reauthorize`,
  `fix_configuration`, `investigate`). Refresh telemetry as OCSF events is listed as roadmap.
  (same page, "Refresh Logs" and "Roadmap").
- **`credential_issuer`** is not a documented concept. It is an internal Rust crate
  (`openshell_credential_issuer`, used by `crates/openshell-server/src/refresh_*.rs`) that implements the
  minting and refresh-state storage ([GH code search, 2026-12-14](https://github.com/ai-openshell/openshell/tree/main/crates/openshell-server/src)).
  Treat it as the implementation of the refresh worker, not as a separate extension point. External
  stores plug in through `credential_driver.proto`, not through it
  ([OS:extensibility/drivers](https://docs.nvidia.com/openshell/latest/extensibility/drivers.md)).
- **Endpoint-bound placeholders.** A static or refresh-minted credential resolves only for the host, port,
  path, header and calling binary declared by the profile; a mismatch returns HTTP 403
  `credential_endpoint_mismatch`. Placement supports `Authorization` Bearer/Basic, a named header, a query
  parameter or a path slot. Non-HTTP tunnels do not get substitution. (profiles page, "Understand Static
  Credential Endpoint Binding").
- **Dynamic token grants** (SPIFFE JWT-SVID as client assertion, RFC 8693 token exchange) are for
  enterprise IdPs, not for consumer CLI logins.
- **0.1.11 to 0.1.12.** Release notes for v0.1.12 add no OAuth or refresh change: new Kilo and Vercel AI
  Gateway example profiles, `enable_secret_endpoint_updates`, gateway-config drop-ins, OCSF process events
  ([release v0.1.12](https://github.com/ai-openshell/openshell/releases/tag/v0.1.12)). The Codex example
  and `codex.yaml` are byte-identical at v0.1.11 and v0.1.12. The docs state breaking-change semantics for
  stable interfaces only on minor releases ([OS:about/support-matrix](https://docs.nvidia.com/openshell/latest/about/support-matrix.md));
  the refresh feature itself is documented as present, and the docs mention a pre-0.1.0 migration limit only.
  Whether every refresh sub-feature (for example "stable refresh handles") is in 0.1.11 specifically is
  **unverified**: the pages fetched are the v0.1.12 docs. Per-version doc index:
  `https://docs.nvidia.com/openshell/v0.1.11/llms.txt`.

## The Codex example, in detail (the only vendor-verified OAuth path)

Source: [`examples/codex-app-server`](https://github.com/ai-openshell/openshell/tree/v0.1.11/examples/codex-app-server)
(`codex.yaml`, `README.md`, `start-codex-app-server`), tag v0.1.11.

- `codex.yaml` declares credential `access_token` (env `CODEX_AUTH_ACCESS_TOKEN`, bearer) with
  `refresh: oauth2_refresh_token`, `token_url: https://auth.openai.com/oauth/token`, material `client_id` and
  secret `refresh_token`; plus `account_id`, and endpoints `api.openai.com`, `auth.openai.com`,
  `chatgpt.com`, `ab.chatgpt.com`, bound to the codex binaries.
- The README seeds the provider from the host `~/.codex/auth.json`, moves the refresh token into
  gateway-only refresh material, and rotates once. Its stated result: "The sandbox receives opaque handles for
  only the access token and account ID; it never receives the refresh token."
- The start script writes a synthetic `auth.json` inside the sandbox with `auth_mode: "chatgptAuthTokens"`,
  an empty `refresh_token`, the placeholder access token, and a locally forged non-secret `id_token`, with the
  comment that Codex must not refresh externally managed tokens itself. This relies on Codex's externally-managed
  token mode; I did not find that mode documented in the Codex auth page, so its stability across Codex
  releases is **unverified**.
- The hardcoded `client_id` in the example is the public Codex CLI OAuth client id taken from that
  repository, not from vendor docs; treat as **unverified** against OpenAI documentation.
- Caveat (inference, **unverified**): if the host Codex and the gateway both hold the same refresh token and
  the issuer rotates it on use, one of them will be invalidated. Mitigation to test: a dedicated
  `codex login` (separate account session or `CODEX_HOME`) for the gateway, never the host's working login.

## Per-lane findings

Vendor sources (all fetched 2026-12-14):
Codex [developers.openai.com/codex/auth](https://developers.openai.com/codex/auth);
Claude Code [code.claude.com/docs/en/authentication](https://code.claude.com/docs/en/authentication);
Copilot CLI [docs.github.com/.../authenticate-copilot-cli](https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/authenticate-copilot-cli);
Qwen Code [qwenlm.github.io/qwen-code-docs/en/users/configuration/auth](https://qwenlm.github.io/qwen-code-docs/en/users/configuration/auth/);
Kimi Code CLI [moonshotai.github.io/kimi-cli/en/configuration/providers.html](https://moonshotai.github.io/kimi-cli/en/configuration/providers.html);
Kilo [kilo.ai/docs/getting-started/setup-authentication](https://kilo.ai/docs/getting-started/setup-authentication);
CodeBuddy [codebuddy.ai/docs/cli/iam](https://www.codebuddy.ai/docs/cli/iam);
Goose [goose-docs.ai/docs/getting-started/providers](https://goose-docs.ai/docs/getting-started/providers);
Cline [docs.cline.bot/provider-config/openai-compatible](https://docs.cline.bot/provider-config/openai-compatible);
Aider [aider.chat/docs/llms/openai-compat.html](https://aider.chat/docs/llms/openai-compat.html);
oh-my-pi [github.com/can1357/oh-my-pi README](https://raw.githubusercontent.com/can1357/oh-my-pi/main/README.md);
Antigravity [antigravity.google/docs](https://antigravity.google/docs).

| Lane | Current login (per fleet.json + vendor docs) | API-key / custom-provider mode, same model, billing | OpenShell carries it without refresh token in sandbox? | Verdict |
|---|---|---|---|---|
| codex (`gpt-6.1-sol`, `provider: native`) | "Sign in with ChatGPT" (subscription). Stores `~/.codex/auth.json` or OS keyring (`cli_auth_credentials_store`: file/keyring/auto/ephemeral); refreshes tokens automatically. | Yes: "Sign in with an API key", standard API pricing instead of included plan credits; Codex cloud and some ChatGPT-workspace features unavailable with a key. Same model via the lane's existing `azure-foundry-1` fallback. | **Yes, vendor example** (gateway-held refresh token, placeholder access token, `chatgptAuthTokens` mode). Works on 0.1.11. | Sandbox now via the OAuth profile (pilot), or move to API key / `azure-foundry-1` fallback if billing change is acceptable. |
| agy (Antigravity CLI, `gemini-4-carbon-medium`) | Google account sign-in (AI Pro/Ultra plans, docs list plans and "CLI AI credits"). | Gemini Developer API key (`GEMINI_API_KEY`) and Vertex/Enterprise Agent Platform documented for the **SDK**; whether the **CLI** accepts the same is unverified. Billing moves from plan credits to API usage. Vault has a `gemini` provider. | No profile or example; Google OAuth refresh would need a hand-written `oauth2_refresh_token` profile with Google's client id (not documented for this CLI). Unverified. | Move to API key if the CLI supports it (verify), else keep unisolated. |
| copilot (`fusion`) | GitHub OAuth token `gho_` (browser/device flow), kept in OS keychain (service `copilot-cli`); or fine-grained PAT `github_pat_` / `ghu_` via `COPILOT_GITHUB_TOKEN`, `GH_TOKEN`, `GITHUB_TOKEN`. Classic PATs unsupported. | Documented BYOK mode ("Bring your own key", models docs) with a provider key; Copilot seat billing replaced by provider API billing. Whether `fusion` is available under BYOK is unverified. | A user-owned fine-grained PAT is a static bearer: carry it as an endpoint-bound static credential (no refresh token exists). No OAuth refresh needed. Host list for Copilot endpoints not verified. | Wait/test: static PAT placeholder is plausible now (needs a profile and an egress probe); else BYOK. |
| omp (oh-my-pi, `openrouter/tencent/hy4-flash`) | Model string names OpenRouter, an API-key provider; omp supports API keys for most providers and `oauth` only for some (Anthropic, OpenAI Codex, SuperGrok). | Already API-key shaped (OpenRouter). Vault has `openrouter`. | Not needed. | Move to API key: register the OpenRouter Provider and sandbox it. |
| kilocode (`azfoundry/gpt-6-astra`) | Model string names Azure Foundry (API key). Kilo itself also offers account sign-in (email/ChatGPT/Claude/Google...) and a ChatGPT-subscription provider. | BYOK for 30+ providers incl. Azure, OpenRouter. Vault has `azure-openai`/`azure-foundry`. OpenShell v0.1.12 ships a Kilo example profile (Kilo Gateway API key). | Not needed for the Azure path. | Move to API key (Azure Foundry Provider). Confirm the lane is not using Kilo account credits. |
| goose (`gpt-6-luna`) | Unknown: goose supports API-key providers (Azure OpenAI, OpenAI, etc.) and a "ChatGPT Codex" provider using browser OAuth. Which one this lane uses is unverified. | Azure OpenAI documented (`AZURE_OPENAI_API_KEY`); model `gpt-6-luna` exists in the vault's azure-openai model list. | If it is on API key, not needed. If on ChatGPT OAuth, same Codex profile pattern would apply but goose's token handling is unverified. | Move to API key (Azure). Verify the active provider. |
| qwen (`qwen3.8-flash`) | Either Qwen OAuth (Plus/Pro subscription), or API key paths (ModelStudio Coding Plan / Token Plan / Standard API Key, third-party providers, custom provider). Which is active is unverified. | Yes: ModelStudio standard API key or OpenRouter/other keys; Token Plan is usage-billed. | If on Qwen OAuth, no profile exists and the issuer's client id/endpoint are undocumented here. | Move to API key (ModelStudio or OpenRouter). |
| kimi (`kimi-code/k3.1-pro`) | Kimi Code CLI `/login` takes an API key for the Kimi Code platform or Moonshot; config in `~/.kimi/config.toml` (`api_key`). | Already API-key shaped (Kimi Code / Moonshot). Vault has a `kimi` provider (`api.moonshot.ai`). The Kimi Code membership key (`api.kimi.com/coding/v1`) is a separate endpoint from the vault's Moonshot endpoint. | Static key: endpoint-bound placeholder works; needs a profile for the host. | Move to API key (register Kimi Code endpoint as a Provider). |
| codebuddy (`kimi-k3.1-pro`) | Platform login (Tencent) or `CODEBUDDY_API_KEY`; enterprise OAuth via `apiKeyHelper`; `CODEBUDDY_AUTH_TOKEN` for an existing OAuth token. Priority: AUTH_TOKEN > apiKeyHelper > API_KEY. | Yes: `CODEBUDDY_API_KEY`, or third-party `url` + `apiKey` in `models.json` (same model via Kimi/Moonshot key). | API key = static placeholder; `CODEBUDDY_AUTH_TOKEN` is a static token. | Move to API key (CODEBUDDY_API_KEY or models.json with the vault `kimi` Provider). |
| cline (`glm-5.3-flash`, `openai-compatible`) | Lane flags pin `--provider openai-compatible`: API key plus base URL. | Already API-key shaped. Vault has `opencode-go`, `sumopod`, `custom-openai`. | Not needed. | Move to API key: map to an existing vault Provider. |
| muse (`muse-spark-1.3`) | Unknown. The Meta Muse docs URL tried returned "Authentication required"; auth modes **unverified**. | **Unverified.** | **Unverified.** | Keep unisolated until its auth is documented. |
| aider (`azure/gpt-5.5`) | Aider is API-key based (env or `.env`); the model string is Azure. | Already API-key shaped. Vault has `azure-openai`, with `gpt-5.5` listed. | Not needed. | Move to API key: map to the `azure-openai` Provider. |
| claude (coordinator, not a lane) | Subscription OAuth via `/login`, stored in `~/.claude/.credentials.json` (0600) on Linux or the macOS Keychain. | `ANTHROPIC_API_KEY` (Console, pay-per-token, vault `anthropic`), `apiKeyHelper`, Bedrock/Vertex/Foundry. `claude setup-token` mints a **one-year** subscription OAuth token for `CLAUDE_CODE_OAUTH_TOKEN`; it is not saved and has no refresh token. | The one-year token is a static bearer: OpenShell can hold it as an endpoint-bound static credential (blast radius: one year, not revocable per task; header placement for this token is unverified). No refresh handling needed. Gateway-minted short-lived tokens are not available. | Not a lane. If it is ever sandboxed: API key preferred; one-year token is the subscription fallback. |

## What a CLI reads from its login directory (vendor-documented only)

- Codex: `auth.json` under `CODEX_HOME` (default `~/.codex`) or the OS keyring, with the access token,
  refresh token, id token and account id (field names from the OpenShell example's reading of that file).
- Claude Code: `~/.claude/.credentials.json` (mode 0600) on Linux; keychain on macOS; `CLAUDE_CONFIG_DIR`
  moves it.
- Copilot CLI: OS keychain service `copilot-cli`; env tokens override it.
- Kimi Code CLI: `~/.kimi/config.toml`.
- A short-lived, task-scoped token minted from the refresh token without the sandbox ever holding it is
  exactly what the OpenShell gateway worker does; no vendor documents a "mint a task-scoped token" command,
  so the mint path is OpenShell's refresh worker, using the public OAuth client id and token URL.

## Recommendation for the operator

1. **Reclassify `provider: null` lanes before doing OAuth work.** Registering the lanes that are already
   API-key shaped (`omp`, `kilocode`, `goose`, `cline`, `aider`, `codebuddy`, `kimi`, `qwen` if on a key) as
   vault Providers makes them sandboxable under ticket 14 without any subscription handling.
2. **Pilot codex with the OpenShell OAuth refresh profile** on a dedicated login (not the host's working
   login) to test refresh-token rotation behavior. The mechanism is vendor-supported on 0.1.11. This
   needs the gateway to be the sole holder of that refresh token, which conflicts with ticket 14's
   "no login directory is ever mounted" rule only in the good direction (nothing is mounted).
3. **Keep `agy`, `copilot`, `muse` unisolated** until a tested profile exists; for `copilot`, a user-owned
   fine-grained PAT static placeholder is the likeliest short path.
4. Upgrade the gateway plan from 0.1.11 to 0.1.12 only if wanted for the Kilo profile and operational
   fixes; nothing in 0.1.12 changes the OAuth story.

## Not verified / limits

- Whether each sub-feature of refresh (stable handles, `credential_expires_at`) is in 0.1.11 specifically.
- Codex `chatgptAuthTokens` mode and the example's `client_id`: sourced from the OpenShell repo, not
  OpenAI docs.
- Actual active login mode of the 11 null-provider lanes: not inspected by design.
- Muse CLI docs: inaccessible. Antigravity CLI (vs SDK) API-key support, Copilot endpoint host list and
  BYOK model availability, goose and qwen active modes: not confirmed.
- Terms-of-service limits on automated or multi-host use of consumer subscription logins were not
  researched.
