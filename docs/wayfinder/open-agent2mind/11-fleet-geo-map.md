# Fleet geo map in Rust

Type: `wayfinder:prototype` · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Should the desktop client get agent2mind's fleet map (`agent2mind/public/geo-map.js` + `geo-regions.js`:
MapLibre globe/flat toggle, provider locations by evidence tier, live day/night terminator with sunrise
preview, transfer pulses with comet trails), and how should it look in GPUI? Make a rough, throwaway
globe the operator checks on Windows before any slice is briefed.

## Operator intent (2026-12-12)

Business data centres keep spreading around the world. The map should let users *imagine where a model
lives* and make that intuitive: when models work, the animation should make it visible and fascinating
that a run can reach anywhere, not one continent or one area. Later there will be small models on each
PC or in each home, so the map must also show models running locally.

## Proposed approach (2026-12-12, to react to)

- **No map engine.** MapLibre is web-only; maplibre-native (C++) and wgpu map engines (galileo) cannot
  embed in GPUI on Windows. Draw our own vector world instead: Natural Earth country outlines (public
  domain) on the GPUI `canvas`, with flat and orthographic-globe projections. Raster tiles via
  `paint_image` stay a possible later add-on.
- **Pure geo model**, GPUI-free like `app/src/arch_model.rs`: projection, globe rotate/tilt and back-face
  cull, subsolar point and terminator, great-circle arcs. Data from `GET /api/geo` (same snapshot as the
  web) plus a Rust port of the `geo-regions.js` table with its evidence tiers (configured solid, approx
  dashed, routers omitted and counted as unknown, never inferred).
- **Look:** holographic globe (glowing outlines, atmosphere halo from stacked blurred shadows), lifted arcs
  sized by traffic, region rings that pulse when a lane there starts a run. Effects carry data only;
  reduced motion stops movement; redraw only while something moves.

## Open for the operator

- Is this in Phase 1b, or after the hand-off?
- Globe first, flat first, or both from the start?
- Offline-only vector world, or also raster/satellite tiles (network, caching, tile licences)?
- **Imagination vs evidence:** agent2mind never guesses a location (routers and unparseable endpoints
  are omitted and counted as unknown). To keep "where the model lives" honest yet intuitive: keep the
  solid / dashed / unknown tiers, and show unknown-location models as something visible but clearly not
  placed (e.g. an orbiting "somewhere" ring) rather than a guessed dot?
- **Local models:** a home or PC node placed at a location the user sets (never geo-IP), with runs
  drawn as short local pulses next to long intercontinental arcs, so near and far read at a glance?
- **The reach story:** an at-a-glance summary such as "today: 4 continents, 9 regions, 1 local" next to
  the globe, so the spread is legible even when nothing is animating?

Related: [Architecture FX direction](12-architecture-fx-direction.md) (shared effects and motion engine).
