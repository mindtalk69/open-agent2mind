# Task: implement `clamp_titlebar_visible` and its unit tests (T2 fix, S2)

Plan: `command-deck-shell` r1, task T2 fix (review finding S2). Contract: docs/superpowers/specs/2026-12-14-shell-ipc-contract.md,
section "Window geometry [r1.1]". Lane: tests/core helper. Start from branch `agent/claude/t2-geometry-skeleton`.
Files: tauri/src/geometry.rs

## Goal
The window-state plugin restores a saved position whenever any one corner of the old window is inside a monitor,
so a window can come back with its title bar and controls off-screen (for example a 1440x900 window saved at
`(0, -850)` with a monitor at `(0, 0)`). Implement the pure function that fixes the geometry.

## Context
- The file already has the `Rect` type, the fixed signature and a stub body returning `window` unchanged. Replace
  the body and add `#[cfg(test)] mod tests`. Copy the style of the test module in `tauri/src/window.rs` (plain
  `#[test]` functions, `assert_eq!` on whole values, no helper crates).
- All values are physical pixels. `x`/`y` can be negative. Use `i64` for arithmetic so nothing overflows.
- `tauri/src/lib.rs` already declares `mod geometry;`; `#![allow(dead_code)]` stays on line 3.

## Rules (the contract; implement exactly)
Let `strip_h = min(titlebar_h, window.h)` and the strip be `(window.x, window.y, window.w, strip_h)`.
1. **Unchanged** if some work area `wa` satisfies: the strip's vertical range lies fully inside `wa`
   (`window.y >= wa.y` and `window.y + strip_h <= wa.y + wa.h`) and the horizontal overlap of
   `[window.x, window.x + window.w)` with `[wa.x, wa.x + wa.w)` is at least `min(min_visible_w, window.w)`.
2. Otherwise choose the work area with the largest overlap area with `window` (ties: first in slice order). If no
   work area overlaps `window` at all (for example the monitor was removed), use `work_areas[0]`.
3. Shrink the window to the chosen work area's width and height if it is larger in either dimension, then move
   it by the smallest amount that puts the whole window inside the work area (so after the move
   `wa.x <= x` and `x + w <= wa.x + wa.w`, same for y).
4. Empty `work_areas`: return `window` unchanged. A zero-sized work area is ignored.
Update the doc comment above the function so it states rule 1 exactly as written here (the skeleton's wording
is looser).

## Tests to add (each pinned by a named test)
- fully visible window returns unchanged; window partly off the right edge but with enough horizontal overlap and
  the strip inside vertically returns unchanged; the same window with less overlap than `min_visible_w` moves.
- the review example: `1440x900` at `(0,-850)` with work area `(0,0,1920,1040)` returns `(0,0,1440,900)`.
- window below the bottom edge (strip partly outside) moves up; strip exactly touching the bottom edge is unchanged.
- removed monitor: window at `x = 2500` with only `(0,0,1920,1040)` returns inside the primary.
- two monitors with a negative-x second monitor `(-1920,0,1920,1080)`: a window fully on it is unchanged;
  a window straddling both picks the one with larger overlap; a window nowhere near either goes to `work_areas[0]`.
- window larger than the work area is shrunk to it and placed at its origin.
- DPI: the same cases with 150% and 200% sized rectangles (for example work area `2880x1560`, window `2160x1350`).
- empty work areas; `min_visible_w` larger than the window width behaves as the window width; `titlebar_h` larger
  than the window height uses the window height; a zero-sized work area is ignored.

## Out of scope: do NOT touch
Any file other than `tauri/src/geometry.rs`. Do not change the signature, the `Rect` type, `lib.rs`, or add
dependencies. Do not call Tauri APIs in this file (it stays pure).

## How to verify
```bash
cd tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test geometry
cargo test
```

## Constraints
- One commit on your branch. No push, no merge. State in your report what you verified on Linux (everything here is
  platform-independent) and that no live window was involved.
