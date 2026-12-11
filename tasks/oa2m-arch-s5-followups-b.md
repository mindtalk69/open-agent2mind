# oa2m-arch-s5-followups-b — cache rounded routes per layout

Source: `reports/oa2m-arch-s5-review.md`, non-blocking finding 3. Base: main after
`oa2m-arch-s5-followups-a` is merged. Lane: ui. Worker: aider. Timeout: 15m.

Files: app/src/arch_motion.rs, app/src/views/architecture.rs, app/tests/arch_motion.rs, app/tests/architecture_view.rs

Today every render rebuilds every route with `arch_model::route_path`, rebuilds each live packet's
route again, and every `arch_motion::point_at` call (7–8 per packet) re-measures the whole route.
Routes only change when the layout changes. Out of scope here: the particle/link work inside
`arch_fx` (expected O(n²), matches JS) and the element tree rebuild.

## 1. `arch_motion::point_at_len` (GPUI-free)

In `app/src/arch_motion.rs`, split `point_at` so a caller with a known length skips the measure:

```rust
/// `point_at` with the route's length already known (`route_length(route)`).
pub fn point_at_len(route: &[RouteSeg], total: f32, q: f32) -> Option<(f32, f32)> {
    // the current body of point_at, minus its `let total = route_length(route);` line
}

pub fn point_at(route: &[RouteSeg], q: f32) -> Option<(f32, f32)> {
    point_at_len(route, route_length(route), q)
}
```

Behaviour of `point_at` must not change (its tests in `app/tests/arch_motion.rs` stay green).

## 2. Route cache in `ArchitectureView`

Add a field (initialised empty in `new`):

```rust
/// Rounded route and its length per edge key; rebuilt only when the layout is.
routes: HashMap<String, (Rc<[RouteSeg]>, f32)>,
```

(`use std::rc::Rc;`.) In `rebuild`, right after `self.layout = layout;`, refill it:

```rust
self.routes = self.layout.edges.iter().map(|edge| {
    let route: Rc<[RouteSeg]> = arch_model::route_path(&edge.points, ROUTE_RADIUS).into();
    let len = arch_motion::route_length(&route);
    (edge.key.clone(), (route, len))
}).collect();
```

Then use the cache instead of rebuilding:

- `observe_tasks`: `route_len` comes from `self.routes[&edge_key].1` (use `.get()`; skip the
  send when the key is missing, as the edge lookup already does).
- `render`, route paints: `paints` holds `Rc<[RouteSeg]>` (clone the `Rc`, not the segments)
  from `self.routes.get(&edge.key)`; change the `paints` type and the paint loop
  (`for (segs, color, width) in &paints`) accordingly — iterate `segs.iter()` as today.
- `render`, packets: take `(route, len)` from `self.routes.get(&frame.edge_key)` and use
  `arch_motion::point_at_len(&route, *len, q)` in the `point` closure. Compute the head point once
  and reuse it for the label.

Add a test hook beside the others (same `#[cfg(test)]` + `#[allow(dead_code, ...)]`):
`pub(crate) fn cached_routes(&self) -> usize { self.routes.len() }`.

## Tests

1. `app/tests/arch_motion.rs`: `point_at_len_matches_point_at` — for the straight and corner
   routes already used in `route_length_and_point_at_follow_the_segments`, for q in
   `[0.0, 0.25, 0.5, 0.75, 1.0]`, `point_at_len(&r, route_length(&r), q) == point_at(&r, q)`.
2. `app/tests/architecture_view.rs`: `routes_are_cached_per_edge` — `open_map`; assert
   `view.cached_routes()` equals the number of edges (read it via an existing hook or
   `view.layout_edge_count()` if you add one with the same attributes) and is > 0.
   The existing packet tests (`a_task_starting_sends_a_packet_on_its_dispatch_route`, etc.) must
   still pass unchanged.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
