# Scoped tokens

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

What is the token and scope model that lets open-agent2mind edit settings safely? agent2mind has one
shared token and no scopes today ([API inventory](03-agent2mind-api-inventory.md)); the Core's front
proxy is to enforce scopes on Node's routes too ([porting strategy](07-backend-porting-strategy.md)).

Decide:
- **Scopes:** at least read and write; whether settings/orchestration writes, waiver confirmation and
  starting a trial need a separate higher scope than ordinary writes.
- **The Core's own key** that agent2mind accepts for settings writes
  ([Orchestrator settings data and channels](21-orchestrator-settings-data-and-channels.md)): how it is
  created, stored (keychain/vault), rotated, and how agent2mind verifies it.
- **Per-host tokens:** shell, Orca, VS Code panels and agent MCP clients each get their own token or
  share one; lifetime, revocation, and where each host keeps it.
- **Migration:** what happens to the existing shared token and the clients using it.
