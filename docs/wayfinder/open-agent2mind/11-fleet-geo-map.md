# Fleet geo map in Rust

Type: `wayfinder:prototype` · Status: closed (out of scope) · Assignee: — · Blocked by: —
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

## Prior work: fleet-geo-mcp (operator, `~/projects/fleet-geo-mcp`, "just a start")

An MCP server that answers "where does this model actually run?" and refuses to guess. It keeps
**four planes, never merged**: CONTROL (the base URL the CLI calls; may be a router), EDGE (where TLS
terminates, near the caller), ORIGIN (where weights execute: the real answer) and LEGAL (entity and
residency). Each answer carries `precision` (facility > metro > region > country > unknown) and
`confidence` (ANCHORED > CORROBORATED > INDICATED > OPEN) with cited evidence and contradictions.
Its `fleet_map` tool already returns a map-ready two-layer feed (EDGE PoP pins, ORIGIN anchored pins,
`unresolved`) "for visualizers like agent2mind".

Implication for the map: draw the planes instead of one dot per model. A run's path becomes
*you → edge → origin*; confidence drives how solid a pin looks (ANCHORED bright, CORROBORATED solid,
INDICATED faint, OPEN as the orbiting "somewhere" ring). Unknown stays honest without being hidden.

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

## Decisions so far (2026-12-12)

- **Flat first, globe later.** Own vector world drawn on the GPUI `canvas`; no map engine, no tiles. World data:
  Natural Earth 110m land (public domain), embedded in `crates/a2m-geo`.
- **Data source:** the versioned `fleet_map` feed (schemaVersion 1) that fleet-geo-mcp writes with `--feed-out`;
  contract in that repo's `docs/FLEET_MAP.md`. Planes stay separate: EDGE, ORIGIN, LOCAL, plus unresolved.
  Pins carry precision, confidence, `observedAt` and `stale`; the app dims stale pins and weakens unproven ones.
- **Unknown location:** listed under "Not located" with its hint; an orbiting "somewhere" ring is still to draw.
- **Local models:** a LOCAL plane exists in the feed, position set by the user in `local.json`, never inferred.
  An optional geo-IP helper that writes `local.json` is a later, simple command.
- **Own tab.** "Geo map" sits beside Architecture; no shortcut (all ten are taken).
- **Built:** `a2m-geo` (feed reader, flat projection, land, great-circle arcs with date-line split), `geo_model`
  (GPUI-free scene), `views/geo.rs` (static map). Feed path comes from `A2M_GEO_FEED`.
- **Next:** operator's Windows look at the static map, then motion (packets along arcs, pulse on run start,
  orbiting ring for unknown), reduced-motion respected; then the globe.

## Open for the operator

- Is this in Phase 1b, or after the hand-off?
- Globe first, flat first, or both from the start?
- Offline-only vector world, or also raster/satellite tiles (network, caching, tile licences)?
- **Imagination vs evidence:** agent2mind never guesses a location (routers and unparseable endpoints
  are omitted and counted as unknown). To keep "where the model lives" honest yet intuitive: keep the
  solid / dashed / unknown tiers, and show unknown-location models as something visible but clearly not
  placed (e.g. an orbiting "somewhere" ring) rather than a guessed dot?
- **Data source:** read fleet-geo-mcp's `fleet_map` feed (via the Core, which would call the MCP or a
  shared format) instead of, or on top of, agent2mind's `/api/geo` regions table?
- **Local models:** a home or PC node placed at a location the user sets (never geo-IP), with runs
  drawn as short local pulses next to long intercontinental arcs, so near and far read at a glance?
- **The reach story:** an at-a-glance summary such as "today: 4 continents, 9 regions, 1 local" next to
  the globe, so the spread is legible even when nothing is animating?

Related: [Architecture FX direction](12-architecture-fx-direction.md) (shared effects and motion engine).

## Resolution (2026-12-12)

Out of scope: operator moved the desktop UI to a Tauri shell over the web dashboard (see MAP.md). Not built in GPUI.
