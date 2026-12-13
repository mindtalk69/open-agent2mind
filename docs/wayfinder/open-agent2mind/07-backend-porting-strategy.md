# Backend porting order and Node/Rust coexistence

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: [API inventory](03-agent2mind-api-inventory.md)
Map: [open-agent2mind](MAP.md)

## Question

How do the Rust core and the Node service coexist while modules port? Decide:

- the topology: Rust in front proxying unported routes to Node, Node calling Rust, or a split by
  endpoint;
- which modules port first;
- how both processes share the on-disk state files safely (locking, single writer);
- how the 187 tests carry over as the parity bar.

## Resolution (2026-12-13, operator)

- **Topology: Rust in front.** The Rust core owns the port, the token and the SSE endpoint. It reverse-proxies every unported route, and the static dashboard, to the Node service on loopback. Routes flip to Rust one at a time. The Tauri shell still sees one origin. Rust can enforce token scopes on all of Node's routes from step 0.
- **Porting order.**
  0. The front proxy with the token and read/write scopes (this is the first slice of the "Scoped tokens" fog item). It must proxy SSE and static files correctly.
  1. The live feed: `/api/live/state`, `/api/live/stream`, `/api/runs*`.
  2. The jsonl-backed reads: coordination, plans, assessments, notices.
  3. The remaining thin system reads (see the inventory's "thin reads" list).
  4. Policy-heavy writes (`/api/apply`, deploy, architect, providers, roles, tooling, admin) last, or kept proxied to Node.
- **Shared state: one owner per file.** Each contract file has exactly one writing process at a time. Rust only reads Node-owned files. A file changes owner when its module ports, and the spec records each flip. Append-only jsonl logs may have two appenders (atomic append). Where both processes must write one file, Rust follows the same lockfile and tmp-plus-rename protocol as agent2mind's `src/file-lock.mjs`.
- **Parity bar: black-box HTTP contract suite.** Golden request/response pairs per route, including SSE event sequences, recorded from the Node service and run unchanged against both Node and the Rust front. A route counts as ported when it passes. Node's unit tests stay in Node for the code that remains there. Correction to the ticket text: agent2mind's `test/` holds 233 files and about 2,500 cases, not 187.
- **Left open (fog):** cutover criteria and rollback; whether the gates (plan, assessment, delegation, coordination supervisors) move to Rust, which also decides who writes their jsonl stores.

