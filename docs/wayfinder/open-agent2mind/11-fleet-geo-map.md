# Fleet geo map in Rust

Type: `wayfinder:prototype` · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Should the desktop client get agent2mind's fleet map (`agent2mind/public/geo-map.js` + `geo-regions.js`:
MapLibre globe/flat toggle, provider locations by evidence tier, live day/night terminator with sunrise
preview, transfer pulses with comet trails), and how should it look in GPUI? Make a rough, throwaway
globe the operator checks on Windows before any slice is briefed.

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

Related: [Architecture FX direction](12-architecture-fx-direction.md) (shared effects and motion engine).
