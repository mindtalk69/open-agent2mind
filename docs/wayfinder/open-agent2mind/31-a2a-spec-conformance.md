# A2A spec conformance

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Should open-agent2mind's A2A gateway follow the A2A v1 spec where agent2mind's gateway does not, and should
agent2mind be fixed before cutover so shadow mode can reach zero differences?

Facts (2026-12-18, verified in [Rust A2A SDK fit check](29-rust-a2a-sdk-check.md) against Context7
`/websites/a2a-protocol`):
- **Version header:** spec §3.6.2 says "Agents MUST interpret empty value as 0.3 version" and must return
  `VersionNotSupportedError`; §3.6.1 says clients MUST send `A2A-Version`. agent2mind's gateway
  (`src/a2a-gateway.mjs` ~l.543) accepts a missing header as 1.0. The Rust SDK rejects it (-32009).
- **Error details:** v1 requires a `google.rpc.ErrorInfo` in JSON-RPC error `data` (`reason` in UPPER_SNAKE_CASE,
  `domain: "a2a-protocol.org"`). agent2mind sends only `{ code, message }` (~l.550). The Rust SDK includes it.
- agent2mind's own A2A client (`src/runtimes/a2a.mjs`) already sends `A2A-Version: 1.0` on every request.
- No proposal has been received yet (empty proposals file), so external callers are unknown.

Decide:
- **Target:** follow the spec in open-agent2mind (the SDK default), or keep agent2mind's lenient behaviour.
- **Order:** fix agent2mind's gateway first (a small change brief through the normal fleet process), so Node and
  the Core agree before shadow mode; or accept known, listed differences in the shadow diff.
- **Caller impact:** how callers that omit the header are found and told (gateway log of missing-header requests
  for a period, a clear -32009 message), and whether a grace period applies.
- **Contract:** agent2mind `docs/a2a-gateway.md` §1 and the error rules updated to the spec wording; the contract
  suite tests both rules.
