# Backend porting order and Node/Rust coexistence

Type: `wayfinder:grilling` · Status: open · Assignee: — · Blocked by: [API inventory](03-agent2mind-api-inventory.md)
Map: [open-agent2mind](MAP.md)

## Question

How do the Rust core and the Node service coexist while modules port? Decide:

- the topology: Rust in front proxying unported routes to Node, Node calling Rust, or a split by
  endpoint;
- which modules port first;
- how both processes share the on-disk state files safely (locking, single writer);
- how the 187 tests carry over as the parity bar.
