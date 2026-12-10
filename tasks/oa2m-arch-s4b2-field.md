# oa2m-arch-s4b2-field — ambient particle field, links, scan band

Plan: `docs/spec/architecture-graph-plan.md` §9, row S4b-2. Base: main after S4b-1 (`edba218`).
Lane: ui. Worker: aider. Timeout: 15m.

Files: app/src/views/architecture.rs, app/tests/architecture_view.rs

## Objective

Draw the ambient field of the Architecture map from the existing `arch_fx::FxController`
(already a field of `ArchitectureView` as `self.fx`; S4b-1 drives its rings, ripples and
flashes). Port of `draw()` in agent2mind `public/arch-fx.js` lines 304-375. Do NOT change
`app/src/arch_fx.rs`: every function you need already exists there.

## What to change in `app/src/views/architecture.rs`

1. **Connection mapping.** Add
   ```rust
   pub(crate) fn fx_connection(status: ConnectionStatus) -> arch_fx::FxConnection
   ```
   (`ConnectionStatus` is `crate::state::ConnectionStatus`, `Copy`; import it the way the file
   already imports from `crate::state`). Mapping:
   `Live → Connected`; `Polling | Connecting | Reconnecting { .. } → Polling`;
   `Stale → Stale`; `Offline → Disconnected`; `AuthFailed → Unavailable`. Exhaustive `match`,
   no `_` arm.

2. **Field size.** In `rebuild`, right after the existing `if self.fx_scope ... { self.fx.clear(); ... }`
   block and before `self.fx.commit(...)`, call
   `self.fx.resize(self.layout.width, self.layout.height, false);`
   (`clear()` empties the particles, so resize must come after it).

3. **Frame inputs.** In `render`, replace
   `self.fx.frame(now, 0, arch_fx::FxConnection::Connected)` with
   `self.fx.frame(now, working, connection)` where
   `working = self.view.cards.iter().filter(|card| card.state == CardState::Running).count() as u32`
   and `connection = fx_connection(self.state.read(cx).status())`.
   Do the same in the `fx_counts` test hook.

4. **Frames.** Keep the existing `if self.fx.is_animating(now) { request_animation_frame }`, and
   also request a frame when `!fx.frozen && !cx.reduce_motion()` (the field drifts while energy > 0).

5. **Paint**, inside the existing map `canvas` paint closure, BEFORE the route paths (the field is
   the background layer). Resolve colors outside the closure, like `RipplePaint` does.
   Skip all of it when `cx.reduce_motion()` (JS: `motionAllowed()` false → no field).
   The app theme is dark only (`app/src/theme.rs`), so:
   `strength = if fx.frozen { 0.45 } else { 1.0 }`.
   Colors: tone `a` (`particle.primary == true`) = `cx.theme().cyan`; tone `b` = `cx.theme().primary`;
   when frozen every particle and link uses `cx.theme().muted_foreground`.
   - **Links:** for each `(i, j, alpha)` in `fx.links`: 1 px stroked line from particle `i` to
     particle `j` (`PathBuilder::stroke(px(1.))`, `move_to`, `line_to`, `build`, `window.paint_path`),
     color = tone of particle `i` with opacity `alpha * strength` (`alpha` already contains the 0.16).
   - **Particles:** each particle a filled circle radius `particle.r` at `(x, y)` with opacity
     `0.5 * strength`. Reuse the existing `circle(center, radius, color)` helper.
   - **Scan band:** when `fx.scan_y == Some(y)`: a quad from `y - 90` to `y + 6` across the full
     map width, filled with `linear_gradient(180., linear_color_stop(transparent_black(), 0.),
     linear_color_stop(cyan.opacity(0.05 * strength), 1.))` (both from `gpui_kit::*`), painted with
     `window.paint_quad(fill(bounds, gradient))`. If that does not compile, use a plain fill of
     `cyan.opacity(0.05 * strength * 0.5)` and say so in your report.

6. **Ripple fidelity fix** (S4b-1 drew one ring; JS draws two). In the ripple paint loop, for
   `ring in 0..2`: `kk = (eased - ring as f32 * 0.18).max(0.0)`; skip when `kk == 0.0`;
   radius `14.0 + ripple.reach * kk`; opacity `(1.0 - k) * if ring == 0 { 0.36 } else { 0.14 }`;
   stroke width `if ring == 0 { 1.6 } else { 1.0 }`. `RipplePaint` therefore stores `eased` and
   `reach` instead of a single `radius`.

7. **Test hook**, next to `fx_counts`, same attributes (`#[cfg(test)]` +
   `#[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]`):
   `pub(crate) fn fx_field(&mut self, cx: &App) -> (usize, usize, f32, bool)` returning
   `(particles.len(), links.len(), energy, frozen)` of one `self.fx.frame(...)` with the real
   working count and connection.

## Tests to add in `app/tests/architecture_view.rs`

Copy the style of the existing S4b tests at the end of the file (`open_map`, `view.update`).

- `the_field_is_seeded_from_the_map_size`: after `open_map`, `fx_field(cx).0 >= 12`.
- `connection_status_maps_to_fx_connection`: every `ConnectionStatus` variant maps as in item 1
  (call `architecture_view::fx_connection`).
- `a_project_switch_keeps_a_seeded_field`: after `choose_second_project`, `fx_field(cx).0 >= 12`.

## Acceptance

- All existing tests still pass; the 3 new tests pass.
- No raw hex/rgb; theme tokens only. No new dependencies. Only the two files above change.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
