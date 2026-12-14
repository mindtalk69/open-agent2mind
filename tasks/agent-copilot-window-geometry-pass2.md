# Task: implement the body of `clamp_titlebar_visible` (second pass; the tests already exist)

Plan: `command-deck-shell` r1.1, T2 fix S2. Contract: docs/superpowers/specs/2026-12-14-shell-ipc-contract.md, section "Window geometry".
Start from branch `agent/copilot/window-geometry-clamp` (your first pass: 17 tests written, function body still the skeleton stub).
Files: tauri/src/geometry.rs

## What is wrong now
The function still contains `let _ = (work_areas, titlebar_h, min_visible_w); window`, so most of your tests fail.
Implement the real body. Work in this order and run `cargo test geometry` after each step:
1. Implement the rules below. Use `i64` for all arithmetic.
2. Replace the doc comment above the function so rule 1 reads exactly as in the rules below (the old wording said "fully inside", which is wrong).
3. Run the full verify. If one of your own tests contradicts the rules below, fix the TEST (the rules win) and say which in your report.

## Rules (implement exactly)
Let `strip_h = min(titlebar_h, window.h)` and the strip be `(window.x, window.y, window.w, strip_h)`.
1. Unchanged if some work area `wa` satisfies: `window.y >= wa.y` and `window.y + strip_h <= wa.y + wa.h`, and the horizontal overlap of `[window.x, window.x + window.w)` with `[wa.x, wa.x + wa.w)` is at least `min(min_visible_w, window.w)`.
2. Otherwise choose the work area with the largest overlap area with `window` (ties: first in slice order). If no work area overlaps `window` at all, use `work_areas[0]`.
3. Shrink the window to the chosen work area's width and height if it is larger, then move it by the smallest amount that puts the whole window inside it (`wa.x <= x`, `x + w <= wa.x + wa.w`, same for y).
4. Empty `work_areas` returns `window` unchanged. Zero-sized work areas are ignored (skip them everywhere, including rule 1 and the fallback).

## Out of scope
Do not touch any file except `tauri/src/geometry.rs`. Keep the signature, the `Rect` type and the `#![allow(dead_code)]` line unchanged. No new dependencies. No Tauri APIs.

## How to verify
```bash
cd tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test geometry
cargo test
```

## Constraints
One commit. No push, no merge. In your report say which tests (if any) you changed and why, and that nothing was verified beyond Linux unit tests.
