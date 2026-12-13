# Architecture FX direction

Type: `wayfinder:prototype` · Status: closed (out of scope) · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

How "futuristic" should the Architecture graph (and later the [fleet geo map](11-fleet-geo-map.md)) look
beyond the S0–S5 port of agent2mind's web animation? Make a throwaway "FX lab" view with 3–4 switchable
looks; the operator picks on Windows before any slice is briefed.

## Proposed approach (2026-12-12, to react to)

Keep the split that exists: `app/src/arch_motion.rs` (pure Rust, unit-tested) decides what moves;
`app/src/views/architecture.rs` paints it on a GPUI `canvas`. New effects use only GPUI primitives
verified in gpui-kit 0.12.0:

| Look | Primitive |
|---|---|
| Neon glow / bloom | `paint_drop_shadows` with `blur_radius`, stacked core + halo |
| Energy along links | `paint_path` takes a `Background`, so a moving `linear_gradient` stop |
| Comet trails, sparks | short-lived fading quads (trail code exists) |
| HUD frame, icons | `paint_svg` brackets, ticks, lane icons; typed-in labels |
| Depth grid | slow-drifting grid or hex field on its own `paint_layer` |
| Organic motion | critically damped springs and staggered entrances in `arch_motion.rs` |

GPUI has no custom-shader hook: full-screen bloom, distortion and 3D are out unless one layer is
rendered off-screen (e.g. tiny-skia) and drawn with `paint_image`, at a per-frame upload cost. Forking
GPUI is ruled out by the gpui-kit-only rule.

Rules: every effect encodes data (glow = activity, colour = lane/state, packet = real dispatch); reduced
motion keeps glow but stops movement; redraw only while something moves; measure frame time on the
Windows build.

## Open for the operator

- Which looks survive the FX lab?
- How much motion by default (calm, lively, demo)?

## Resolution (2026-12-12)

Out of scope: operator moved the desktop UI to a Tauri shell over the web dashboard (see MAP.md). Not built in GPUI.
