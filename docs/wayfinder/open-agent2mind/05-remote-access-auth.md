# Desktop-to-server access and auth

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: [API inventory](03-agent2mind-api-inventory.md), [Phase-1 scope](04-phase1-client-scope.md)
Map: [open-agent2mind](MAP.md)

## Question

How does the desktop app on the workstation reach agent2mind (and later the Rust core) on mlk-server?
Options:

- an SSH tunnel to the loopback port;
- TLS with `A2M_TOKEN`;
- mTLS;
- a VPN.

Also decide where the token lives on the workstation, and how a write action is authorized.

## Decided (2026-12-08, operator)

- Phase 1 (read-only): the desktop app reaches agent2mind through an **SSH tunnel** to a loopback port on mlk-server. No new port is exposed.
- Still open: where the token lives on the workstation; how a write action is authorized (writes are not in Phase 1). TLS, mTLS and VPN are revisited with writes.

## Resolution (2026-12-13, operator)

- **Transport:** the Tauri shell spawns `ssh -L` itself from saved host, user and key settings on the connect page, and loads `http://127.0.0.1:<port>`. No new port is exposed on mlk-server. Needs an `ssh` binary (built into Windows 10+) and key auth. TLS, mTLS and VPN stay deferred and return only if the tunnel is dropped.
- **Token:** stored in the OS keychain, with the mode-600 file in the OS config dir as fallback. The shell sends it once via `/?token=...`; the server sets its cookie.
- **Writes:** the web dashboard already has write actions and today's token is full access, so enforced read-only needs server scopes. A read scope now, a write scope later; this ties to the "Scoped tokens" fog item.
- **Follow-on:** tunnel manager in `tauri/` + `crates/a2m-connect`, delegated through Hermes (see map).
