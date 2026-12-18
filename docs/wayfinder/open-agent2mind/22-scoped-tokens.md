# Scoped tokens

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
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

## Facts (agent2mind, 2026-12-18)

- One shared `A2M_TOKEN` (Bearer, `?token=` or cookie), no scopes (`src/server.mjs`). Loopback without a token
  has full access and no cross-site protection.
- The A2A gateway (`src/a2a-auth.mjs`) already has per-caller tokens: random, shown once, stored only as SHA-256
  hashes in a 0600 file in the 0700 provider vault, each with a project list.
- Stated limitation: every agent runs as the same Linux user and can read the vault; tokens protect against
  remote callers, not local processes.
- OS secret stores via the Rust `keyring` crate (Context7 `/open-source-cooperative/keyring-rs`): macOS Keychain
  Services, Windows Credential Manager, Linux Secret Service or kernel keyutils. Tauri Stronghold: an encrypted
  snapshot file unlocked by a password (Context7 `/websites/tauri_app`).

## Grilling (operator, 2026-12-18) — all accepted

1. **Three scopes:** `read`; `operate` (submit work, record coordination, answer the mailbox); `settings`
   (roles, profiles, floors, project levels, start a trial, record a waiver or level confirmation). Creating and
   revoking tokens is not a scope: local command line on the server only.
2. **Agent MCP tokens are capped at read + operate**: an agent can never change its own model, floor or waiver.
3. **Honest limit plus protections that work everywhere:** a local agent running as the same user may read a key
   stored on its host. Waivers and level lowering need a confirmation clicked in the shell and recorded by the
   Core; every settings write is audited with the token that made it. Separate OS users for agents: fog.
   - **3a. The key belongs on the operator's desktop:** the recommended setup runs the shell on the operator's
     machine (Windows, macOS or Linux) and reaches the agent server over Tailscale, so the settings key never sits
     where agents run. A shell on the agent host shows a permanent warning that agents can read the key.
   - **3b. OS store by default, optional password lock:** the shell keeps the key in the OS store via `keyring`;
     an optional "Lock with password" uses Stronghold, unlocked once per session, recommended on a shared host.
   - **3c.** Each OS's real behaviour is checked in [Key storage per OS](27-key-storage-per-os.md).
4. **The Core key reuses the A2A pattern:** created on the server by a command such as
   `a2m token create core --scopes read,operate,settings`, shown once, stored by agent2mind only as a hash; the
   shell stores the plain value. Rotation: a new key keeps the old one valid for 10 minutes, then revokes it.
5. **Every host gets its own named token** (shell, Orca plugin, VS Code panel, each agent's MCP client): no
   automatic expiry, listed with last-used time, revoked one at a time. VS Code keeps its token in
   SecretStorage, Orca in its own secret store.
6. **Migration:** now, `A2M_TOKEN` keeps working as a full-access **legacy** token shown with a warning, and
   loopback without a token becomes **read-only** (closing the cross-site gap). At cutover the legacy token is
   retired ([Cutover criteria and rollback](16-cutover-criteria.md)).

## Resolution (2026-12-18)

Scopes read / operate / settings; token management only from the server's command line; agents never get
settings. Per-host named tokens stored as hashes (A2A pattern), revocable one by one; the Core key lives with the
shell, ideally on the operator's own desktop, in the OS store with an optional Stronghold password lock.
Confirmations and an audit trail cover the same-user limit. Legacy `A2M_TOKEN` stays until cutover; tokenless
loopback becomes read-only now.
