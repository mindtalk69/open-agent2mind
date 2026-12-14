# Native-login lanes in sandboxes

Type: `wayfinder:research` · Status: open · Assignee: claude · Blocked by: —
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
