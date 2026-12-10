# Task: oa2m-arch S4b-1 — state rings, ripples and value flashes on the Architecture map

## Goal
Drive `arch_fx::FxController` from the Architecture view and paint its short-lived effects: a ripple and a coloured
ring when an agent card changes state, and a highlight when a card's task or model text changes. Particles and links are
NOT part of this task (S4b-2). Sized for ~10 minutes; timeout 15m.

## Context (read first)
- `app/src/arch_fx.rs` (merged, interface fixed): `FxController::{new, commit, frame, is_animating, clear}`, `FxSnapshot
  {scope, agents: BTreeMap<id, FxAgent {state, center, size}>, values: BTreeMap<key, text>}`, `FxFrame {flashing,
  shifting, ripples, ..}`, `FxTone`, `FxConnection`. Doc comments are the spec.
- `app/src/views/architecture.rs`: S3b packets are the pattern to copy — `motion` field, `observe_motion` /
  `observe_tasks` in `rebuild`, frames read in `render`, painting in the route `canvas`, the `request_animation_frame`
  call, and the `#[cfg(test)]` hooks with `#[allow(dead_code, reason = ...)]`. `tone_color(Tone, &Theme)`.
  `self.view.cards` (`AgentCard {id, state: CardState, task, model, ..}`), `self.layout.cards` (`(id, Rect)`).

## What to build
1. Field `fx: arch_fx::FxController` (`FxController::new(0xA2)`).
2. In `rebuild`, after `observe_motion`: build an `FxSnapshot` — `scope` = project name (or ""); for each card with a rect
   in `self.layout.cards`: `agents[id] = FxAgent { state: card.state.label().to_lowercase(), center: (rect.center_x(),
   rect.y + rect.h / 2.0), size: (rect.w, rect.h) }`; `values["<id>|task"] = card.task`, `values["<id>|model"] =
   card.model.unwrap_or_default()`. Then `fx.commit(snapshot, now_ms)`.
3. In `render`, `let fx = self.fx.frame(now, 0, FxConnection::Connected)` (working/connection only matter for S4b-2).
   FxTone → colour: Running→`tone_color(Tone::Cyan)`, Queued→Violet, Waiting→Amber, Completed→Mint, Failed→Coral,
   Idle→Idle.
   - Ripples (skip when `cx.reduce_motion()`): in the route canvas, a 2 px stroked circle at `ripple.center`, radius
     `eased × ripple.reach`, colour opacity `(1 − k) × 0.5`. Build the circle with `PathBuilder` arcs or 32 line
     segments — check `gpui-pre-0.3.15/src/path_builder.rs`, never invent an API.
   - Shift ring: a card in `fx.shifting` gets its border in the tone colour (2 px).
   - Flash: a card whose `"<id>|task"` or `"<id>|model"` key is in `fx.flashing` shows that text in `theme.primary`.
4. Frame loop: `if self.fx.is_animating(now) { window.request_animation_frame() }`, alongside the packet check.
5. Test hooks (`#[cfg(test)]`, dead-code allowed like the S3b hooks): `fx_commit_states(&mut self, states:
   Vec<(String, String)>)` — commit a snapshot from the current layout with these agent states and the current values;
   `fx_counts(&mut self) -> (usize, usize, usize)` — `(ripples, shifting, flashing)` of `fx.frame(now, 0, Connected)`.

## Acceptance criteria
- [ ] `app/tests/architecture_view.rs` (use `open_map` / `arch_view` there) gains: an idle map has `(0, 0, 0)`;
      codex `running` → `completed` gives one ripple and codex shifting; a project switch then committing states gives
      `(0, 0, 0)`; reduced motion is not required in tests.
- [ ] `cargo test --workspace`, clippy `-D warnings`, `fmt --check` pass. Keep `#![allow(dead_code)]` in `arch_fx.rs`
      (particles are S4b-2).

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/views/architecture.rs, app/tests/architecture_view.rs
- No pub signature changes in `arch_fx.rs`, `arch_motion.rs`, `arch_model.rs`, `arch_layout.rs`, `state.rs`. Theme
  tokens only (no hex/rgb). gpui-kit =0.12.0; no new dependencies.
- Ambiguity: choose the simplest option faithful to this brief and list it at the end of your output.
