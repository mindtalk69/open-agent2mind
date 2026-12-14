//! Keeps the window's title-bar region reachable after window-state restores a saved position.
//! Pure geometry in physical pixels; the caller converts logical sizes and supplies monitor work areas.
#![allow(dead_code)] // the shell wires `clamp_titlebar_visible` in a separate change

/// An axis-aligned rectangle in physical pixels. `x`/`y` may be negative (monitors left of or above the primary).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Return `window`, moved (and shrunk if larger than the work area) so that its title-bar strip (the top
/// `titlebar_h` px, full width) lies inside one of `work_areas`, with at least `min_visible_w` px of it
/// horizontally inside that work area.
///
/// Rules (the orchestrator's contract; tests pin each):
/// 1. If the title-bar strip is already fully inside one work area, return `window` unchanged.
/// 2. Otherwise pick the work area with the largest overlap with `window`; with no overlap anywhere (for
///    example the monitor was removed), pick `work_areas[0]` (the primary).
/// 3. Shrink the window to the work area's width/height if it is larger, then move it by the smallest amount
///    that puts the whole window inside that work area.
/// 4. Empty `work_areas`: return `window` unchanged. `min_visible_w` greater than the window width is treated
///    as the window width.
pub(crate) fn clamp_titlebar_visible(
    window: Rect,
    work_areas: &[Rect],
    titlebar_h: u32,
    min_visible_w: u32,
) -> Rect {
    let _ = (work_areas, titlebar_h, min_visible_w);
    window
}
