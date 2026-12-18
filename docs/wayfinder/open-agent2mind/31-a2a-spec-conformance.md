# A2A spec conformance

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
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

## Decisions (2026-12-18, operator)

1. **Target:** open-agent2mind's gateway follows the A2A v1 spec (the SDK default): a missing `A2A-Version` header
   is rejected with `VersionNotSupportedError` (-32009), and JSON-RPC errors carry a `google.rpc.ErrorInfo` in `data`.
2. **Order:** agent2mind's Node gateway is fixed first, through a small change brief on the normal fleet process, so
   Node and the Core agree before shadow mode and the shadow diff has no known differences.
3. **Caller impact:** the Node gateway first logs requests without the header for 14 days while still accepting them;
   after that both gateways reject with a clear -32009 message. No proposal has been received yet, so the log is how
   unknown callers are found.
4. **Contract:** agent2mind `docs/a2a-gateway.md` §1 and the error rules are updated to the spec wording, and the
   contract suite tests both rules against Node and the Core.
5. **Mixed versions:** when v0.3 callers matter, list both interfaces in `supportedInterfaces` and enable the SDK's
   v0.3 compatibility; not needed until such a caller exists.

## Resolution (2026-12-18)

Follow the spec in both gateways: fix Node first, give callers a 14-day logged grace period, then reject; update the
contract and its tests. The Node change brief is Phase-1-independent and can go to the fleet now.
