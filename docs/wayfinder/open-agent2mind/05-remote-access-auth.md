# Desktop-to-server access and auth

Type: `wayfinder:grilling` · Status: open · Assignee: — · Blocked by: [API inventory](03-agent2mind-api-inventory.md), [Phase-1 scope](04-phase1-client-scope.md)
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
