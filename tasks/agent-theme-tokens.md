# Task: D1 — Product theme: the design's dark tokens in the gpui-kit theme

Plan: `oa2m-design` revision 1 (operator's redesign, decided 2026-12-06). Read first: `docs/spec/desktop-design-2026-12-06.md`
(section "Theme tokens" is your spec; the rest is context), `docs/reference/gpui-kit/coding-guides.md` section "Theme and styling"
(read it fully), `app/src/main.rs`. The gpui-kit source is local: `~/.cargo/registry/src/*/gpui-kit-0.12.0/` (find `Theme`,
`ThemeColor`, `Theme::update`, `semantic_tokens`; never invent an API). Workers have NO network.

## Rules
- This is the ONE file where raw colour values are allowed (`app/src/theme.rs`): it is the product theme that defines roles.
  Everywhere else the project forbids hex/rgb/hsla/px literals; do not edit any other app file except the one call in `main.rs`.
- Colours come from the spec table, exactly. Do not tune, add or round values.
- Use `Theme::update(cx, |theme| ...)` (it keeps `colors`, `tokens` and the Base layer in step). Do not mutate fields through `global_mut`.
- No new dependencies.

Files: app/src/theme.rs, app/src/main.rs, app/tests/theme.rs
Capabilities: gpui-kit theming, Rust. Impact: moderate (every screen reads these tokens).

## Goal
A new module `app/src/theme.rs` with `pub fn apply(cx: &mut App)` that installs the dark product theme, called once in `main.rs` right after `gpui_kit::init(cx)` and before the first window opens.

## Specifics
1. Map every row of the spec's token table to the gpui-kit theme role of the same name (`background`, `foreground`, `sidebar`, `group_box`,
   `popover`, `muted`, `muted_foreground`, `border`, `input`, `list_active`, `primary`, `primary_foreground`, `success`, `warning`, `danger`, `info`).
   If a role name differs in gpui-kit 0.12.0 (for example `sidebar` may be `sidebar_background`), use the real field and note the mapping in a doc comment.
   Where a related role should follow (for example `primary_hover`, `ring`, `selection`), derive it from the spec colour only by an explicit,
   commented rule (alpha or fixed lightness step); do not invent new hues.
2. `app.live` (#43D2C6, "running now, the only glow") has no gpui-kit role. Provide it as a project-owned global in the same file:
   `pub struct LiveColor(pub Hsla); impl Global for LiveColor {}` plus `pub trait AppThemeExt { fn live(&self) -> Hsla; }` implemented for `App`
   (reads the global). Set it inside `apply`.
3. Radii: sm 5, md 7, lg 10 (use the theme's radius fields; `cx.theme().radius` should be the md value, large panels use the lg field if it exists).
4. Typography: UI face "Segoe UI Variable" with a sensible fallback list if the theme supports one; base font size 13 (the rem base: see the
   "Base font is the application zoom control" section). Do not change the monospace face unless the theme has a field for it.
5. Table density: leave to gpui-kit defaults; just record in a comment that small rows (~32 px) are chosen per table, not by the theme.
6. Dark only. Do not add a light variant or a theme switcher.

## Acceptance criteria
- [ ] `app/tests/theme.rs` (`#[gpui_kit::test]`, or a plain `#[gpui::test]` if no window is needed; follow `app/tests/state.rs`) asserts after `theme::apply`:
      every mapped role equals the spec hex (compare against `gpui::rgb(0x..)` converted the same way the theme stores it), `cx.live()` equals #43D2C6,
      radius values, and that base font size is 13.
- [ ] `cargo test -p app` passes entirely (existing view tests must still pass with the new theme; if one breaks because it asserted a colour, say which).
- [ ] `grep -rnE "rgb\(|hsla\(|0x[0-9A-Fa-f]{6}" app/src` finds matches only in `app/src/theme.rs`.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` pass.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
grep -rnE "rgb\(|hsla\(|0x[0-9A-Fa-f]{6}" app/src
```

## Constraints
- Do not edit `state.rs`, views, the contract, `crates/**`, `docs/**`, `.github/**`, other tests.
- `main.rs`: add `mod theme;` and the single `theme::apply(cx);` call, nothing else.
- If ambiguous, choose the simplest option and say so in a note at the end.
