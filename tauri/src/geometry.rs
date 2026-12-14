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
/// 1. Unchanged if some work area `wa` satisfies: `window.y >= wa.y` and `window.y + strip_h <= wa.y + wa.h`, and the horizontal overlap of `[window.x, window.x + window.w)` with `[wa.x, wa.x + wa.w)` is at least `min(min_visible_w, window.w)`.
/// 2. Otherwise pick the work area with the largest overlap with `window`; with no overlap anywhere (for
///    example the monitor was removed), pick `work_areas[0]` (the primary).
/// 3. Shrink the window to the work area's width/height if it is larger, then move it by the smallest amount
///    that puts the whole window inside that work area.
/// 4. Empty `work_areas` returns `window` unchanged. Zero-sized work areas are ignored (skip them everywhere,
///    including rule 1 and the fallback).
pub(crate) fn clamp_titlebar_visible(
    window: Rect,
    work_areas: &[Rect],
    titlebar_h: u32,
    min_visible_w: u32,
) -> Rect {
    let strip_h = i64::from(titlebar_h.min(window.h));
    let window_x = i64::from(window.x);
    let window_y = i64::from(window.y);
    let window_w = i64::from(window.w);
    let window_h = i64::from(window.h);
    let window_right = window_x + window_w;
    let window_bottom = window_y + window_h;
    let required_overlap = i64::from(min_visible_w.min(window.w));

    for work_area in work_areas {
        if work_area.w == 0 || work_area.h == 0 {
            continue;
        }

        let work_x = i64::from(work_area.x);
        let work_y = i64::from(work_area.y);
        let work_right = work_x + i64::from(work_area.w);
        let work_bottom = work_y + i64::from(work_area.h);
        let horizontal_overlap = (window_right.min(work_right) - window_x.max(work_x)).max(0);

        if window_y >= work_y
            && window_y + strip_h <= work_bottom
            && horizontal_overlap >= required_overlap
        {
            return window;
        }
    }

    let mut chosen: Option<Rect> = None;
    let mut largest_overlap = 0_u64;

    for &work_area in work_areas {
        if work_area.w == 0 || work_area.h == 0 {
            continue;
        }

        if chosen.is_none() {
            chosen = Some(work_area);
        }

        let work_x = i64::from(work_area.x);
        let work_y = i64::from(work_area.y);
        let work_right = work_x + i64::from(work_area.w);
        let work_bottom = work_y + i64::from(work_area.h);
        let overlap_w = (window_right.min(work_right) - window_x.max(work_x)).max(0);
        let overlap_h = (window_bottom.min(work_bottom) - window_y.max(work_y)).max(0);
        let overlap = overlap_w as u64 * overlap_h as u64;

        if overlap > largest_overlap {
            chosen = Some(work_area);
            largest_overlap = overlap;
        }
    }

    let Some(work_area) = chosen else {
        return window;
    };
    let width = window.w.min(work_area.w);
    let height = window.h.min(work_area.h);
    let work_x = i64::from(work_area.x);
    let work_y = i64::from(work_area.y);
    let work_right = work_x + i64::from(work_area.w);
    let work_bottom = work_y + i64::from(work_area.h);
    let x = window_x
        .clamp(work_x, work_right - i64::from(width))
        .try_into()
        .expect("clamped x is within the i32 work-area origin range");
    let y = window_y
        .clamp(work_y, work_bottom - i64::from(height))
        .try_into()
        .expect("clamped y is within the i32 work-area origin range");

    Rect {
        x,
        y,
        w: width,
        h: height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIMARY: Rect = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1040,
    };

    #[test]
    fn fully_visible_window_returns_unchanged() {
        let window = Rect {
            x: 240,
            y: 100,
            w: 1440,
            h: 900,
        };

        assert_eq!(clamp_titlebar_visible(window, &[PRIMARY], 48, 200), window);
    }

    #[test]
    fn enough_horizontal_strip_overlap_returns_unchanged() {
        let window = Rect {
            x: 1800,
            y: 100,
            w: 500,
            h: 500,
        };

        assert_eq!(clamp_titlebar_visible(window, &[PRIMARY], 48, 100), window);
    }

    #[test]
    fn insufficient_horizontal_strip_overlap_moves_window() {
        let window = Rect {
            x: 1850,
            y: 100,
            w: 500,
            h: 500,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[PRIMARY], 48, 100),
            Rect { x: 1420, ..window }
        );
    }

    #[test]
    fn review_example_moves_titlebar_back_onto_screen() {
        let window = Rect {
            x: 0,
            y: -850,
            w: 1440,
            h: 900,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[PRIMARY], 48, 200),
            Rect { y: 0, ..window }
        );
    }

    #[test]
    fn window_below_bottom_edge_moves_up() {
        let window = Rect {
            x: 100,
            y: 1020,
            w: 800,
            h: 100,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[PRIMARY], 48, 200),
            Rect { y: 940, ..window }
        );
    }

    #[test]
    fn strip_exactly_touching_bottom_edge_returns_unchanged() {
        let window = Rect {
            x: 100,
            y: 992,
            w: 800,
            h: 200,
        };

        assert_eq!(clamp_titlebar_visible(window, &[PRIMARY], 48, 200), window);
    }

    #[test]
    fn removed_monitor_falls_back_to_primary() {
        let window = Rect {
            x: 2500,
            y: 50,
            w: 1440,
            h: 900,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[PRIMARY], 48, 200),
            Rect { x: 480, ..window }
        );
    }

    #[test]
    fn window_fully_on_negative_x_monitor_returns_unchanged() {
        let secondary = Rect {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let window = Rect {
            x: -1800,
            y: 50,
            w: 1000,
            h: 700,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[PRIMARY, secondary], 48, 200),
            window
        );
    }

    #[test]
    fn straddling_window_uses_monitor_with_larger_overlap() {
        let secondary = Rect {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let window = Rect {
            x: -600,
            y: 50,
            w: 1000,
            h: 700,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[PRIMARY, secondary], 48, 1000),
            Rect { x: -1000, ..window }
        );
    }

    #[test]
    fn window_far_from_all_monitors_uses_first_work_area() {
        let secondary = Rect {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let window = Rect {
            x: 3000,
            y: 1200,
            w: 1000,
            h: 700,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[PRIMARY, secondary], 48, 200),
            Rect {
                x: 920,
                y: 340,
                ..window
            }
        );
    }

    #[test]
    fn window_larger_than_work_area_is_shrunk_and_placed_at_origin() {
        let window = Rect {
            x: -100,
            y: -100,
            w: 2560,
            h: 1440,
        };

        assert_eq!(clamp_titlebar_visible(window, &[PRIMARY], 48, 200), PRIMARY);
    }

    #[test]
    fn dpi_scaled_review_example_moves_at_150_and_200_percent() {
        for (work_area, window, titlebar_h) in [
            (
                Rect {
                    x: 0,
                    y: 0,
                    w: 2880,
                    h: 1560,
                },
                Rect {
                    x: 0,
                    y: -1275,
                    w: 2160,
                    h: 1350,
                },
                72,
            ),
            (
                Rect {
                    x: 0,
                    y: 0,
                    w: 3840,
                    h: 2080,
                },
                Rect {
                    x: 0,
                    y: -1700,
                    w: 2880,
                    h: 1800,
                },
                96,
            ),
        ] {
            assert_eq!(
                clamp_titlebar_visible(window, &[work_area], titlebar_h, 200),
                Rect { y: 0, ..window }
            );
        }
    }

    #[test]
    fn empty_work_areas_returns_window_unchanged() {
        let window = Rect {
            x: -200,
            y: -200,
            w: 800,
            h: 600,
        };

        assert_eq!(clamp_titlebar_visible(window, &[], 48, 200), window);
    }

    #[test]
    fn minimum_visible_width_larger_than_window_uses_window_width() {
        let window = Rect {
            x: 1750,
            y: 100,
            w: 170,
            h: 500,
        };

        assert_eq!(clamp_titlebar_visible(window, &[PRIMARY], 48, 500), window);
    }

    #[test]
    fn titlebar_taller_than_window_uses_window_height() {
        let window = Rect {
            x: 100,
            y: 990,
            w: 800,
            h: 50,
        };

        assert_eq!(clamp_titlebar_visible(window, &[PRIMARY], 100, 200), window);
    }

    #[test]
    fn zero_sized_work_area_is_ignored() {
        let empty = Rect {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        };
        let window = Rect {
            x: 2500,
            y: 50,
            w: 1440,
            h: 900,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[empty, PRIMARY], 48, 200),
            Rect { x: 480, ..window }
        );
    }

    #[test]
    fn huge_dimensions_do_not_overflow_when_computing_overlap() {
        let window = Rect {
            x: 0,
            y: -1,
            w: u32::MAX,
            h: u32::MAX,
        };
        let work_area = Rect {
            x: 0,
            y: 0,
            w: u32::MAX,
            h: u32::MAX,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[work_area], 40, 120),
            Rect { y: 0, ..window }
        );
    }

    #[test]
    fn different_huge_overlaps_choose_the_larger_area() {
        let window = Rect {
            x: 0,
            y: -1,
            w: u32::MAX,
            h: u32::MAX,
        };
        let smaller_overlap = Rect {
            x: 0,
            y: 0,
            w: u32::MAX - 1,
            h: u32::MAX,
        };
        let larger_overlap = Rect {
            x: 0,
            y: 0,
            w: u32::MAX,
            h: u32::MAX,
        };

        assert_eq!(
            clamp_titlebar_visible(window, &[smaller_overlap, larger_overlap], 40, 120),
            larger_overlap
        );
    }

    #[test]
    fn i32_coordinate_extremes_are_clamped_when_representable() {
        let minimum = Rect {
            x: i32::MIN,
            y: i32::MIN,
            w: 50,
            h: 50,
        };
        let maximum = Rect {
            x: i32::MAX,
            y: i32::MAX,
            w: 50,
            h: 50,
        };

        assert_eq!(
            clamp_titlebar_visible(
                Rect {
                    x: i32::MAX,
                    y: i32::MAX,
                    w: 100,
                    h: 100,
                },
                &[minimum],
                40,
                20,
            ),
            minimum
        );
        assert_eq!(
            clamp_titlebar_visible(
                Rect {
                    x: i32::MIN,
                    y: i32::MIN,
                    w: 25,
                    h: 25,
                },
                &[maximum],
                20,
                20,
            ),
            Rect {
                x: i32::MAX,
                y: i32::MAX,
                w: 25,
                h: 25,
            }
        );
    }
}
