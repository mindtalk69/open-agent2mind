# Native-login lanes in sandboxes

Type: `wayfinder:research` · Status: closed · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Can a CLI that signs in with its own subscription or OAuth login (codex, claude and the other lanes whose
`provider` is `null` in `docs/agents/fleet.json`) run isolated in an OpenShell sandbox without mounting its
login directory, and if not, what are the options?

Context: [Worker image, policy generation and sandbox gateway setup](14-worker-image-and-sandbox-policy.md)
sandboxes only lanes that resolve to an API-key Provider, and never mounts a login directory (the sandbox
could read and exfiltrate it). Native-login lanes stay on the host, shown as "not isolated". The earlier
[OpenShell integration surface](01-openshell-integration-surface.md) found no profile for carrying an OAuth
login as a placeholder, and that Claude needs a Console API key.

Find out, per native-login lane (inventory them from `fleet.json` first):

- which CLIs have an API-key or provider-config mode that gives the same model, and at what billing change;
- whether OpenShell 0.1.11 or a newer release supports OAuth or refreshable credentials as placeholders
  (provider profiles with a refresh step, the gateway's credential refresh worker, `credential_issuer`);
- what a CLI actually reads from its login directory, and whether a short-lived, task-scoped token can be
  minted from it so the sandbox never holds the refresh token.

Output: a short table (lane, current login, API-key alternative, OpenShell support, verdict) so the
operator can decide per lane: move to an API key, wait for support, or keep unisolated.

## Resolution (2026-12-14)

Findings: [`docs/research/native-login-lanes.md`](https://github.com/mindtalk69/open-agent2mind/blob/research/native-login-lanes/docs/research/native-login-lanes.md)
on branch `research/native-login-lanes` (6c151c6, no PR; the file was not read against any login directory).
Several points are unverified and listed in the file; treat the verdicts as recommendations to confirm.

- **OpenShell can carry an OAuth login without the sandbox holding the refresh token.** A provider profile
  can use `oauth2_refresh_token`: the gateway keeps the refresh token, mints short-lived access tokens and
  rotates them; the sandbox sees one stable placeholder. A first-party example does this for Codex
  (`examples/codex-app-server`), identical at v0.1.11 and v0.1.12. This corrects
  [ticket 01](01-openshell-integration-surface.md), which found no OAuth path.
- **`provider: null` mostly does not mean a subscription login.** The lanes' model strings point at API
  providers (`azfoundry/`, `openrouter/`, `azure/`, OpenAI-compatible). Registering those keys as vault
  Providers makes about eight lanes sandboxable under [ticket 14](14-worker-image-and-sandbox-policy.md)
  with no OAuth work. This is inferred from model strings and flags, not from the CLIs' configs.
- **Only Codex has a vendor-backed OAuth route**, resting on three unverified points: it relies on Codex's
  `chatgptAuthTokens` mode (absent from the Codex docs fetched), the example hardcodes an OAuth `client_id`
  from the OpenShell repo, and sharing one refresh token between host Codex and the gateway may invalidate
  one of them (test with a dedicated login).

| Lane | Verdict |
|---|---|
| codex | Sandbox through an OpenShell OAuth refresh profile; alternative: API key at standard API rates |
| agy | Move to a Gemini API key if the CLI accepts one (only the SDK is documented), else keep unisolated |
| copilot | Test a static fine-grained PAT placeholder, else bring-your-own-key mode |
| omp | Move to API key (OpenRouter) |
| kilocode | Move to API key (Azure Foundry) |
| goose | Move to API key (Azure); active mode unverified |
| qwen | Move to API key (ModelStudio or OpenRouter) |
| kimi, codebuddy | Move to API key |
| cline | Move to API key (OpenAI-compatible) |
| aider | Move to API key (Azure) |
| muse | Keep unisolated; docs inaccessible, auth unverified |
| claude (coordinator) | Prefer an API key; `claude setup-token` yields a static one-year token a static placeholder can carry |

Unverified: whether every refresh feature exists in 0.1.11 (docs read were v0.1.12), Muse auth, whether
the Antigravity CLI takes an API key, which login mode goose and qwen use, whether Copilot's `fusion`
model works under bring-your-own-key, and subscription terms for automated use.

The per-lane choice (move to an API key, adopt the Codex OAuth profile, or keep unisolated) is the
operator's and happens when a lane is enabled for sandbox mode, not on this map.
