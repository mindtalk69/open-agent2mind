//! GPUI-free motion model for geo-map packets and pin pulses.
//!
//! This module is pure: no GPUI, no clock. Every time-dependent call takes `now_ms` so frames are
//! deterministic and the Geo view can paint them without mutating scene state.
#![allow(dead_code)] // the Geo view removes this once it paints the frame.

use super::geo_model::{GeoScene, PinKind};

pub const PACKET_MIN_MS: f64 = 2400.0;
pub const PACKET_MAX_MS: f64 = 5200.0;
pub const PULSE_MS: f64 = 2600.0;
pub const TRAIL: usize = 4;
pub const TRAIL_STEP: f32 = 0.025;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PacketDot {
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
    pub radius: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketFrame {
    pub lane: String,
    pub head: PacketDot,
    pub trail: Vec<PacketDot>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PulseRing {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub alpha: f32,
    pub kind: PinKind,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GeoFrame {
    pub packets: Vec<PacketFrame>,
    pub pulses: Vec<PulseRing>,
    pub animating: bool,
}

fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    (dx * dx + dy * dy).sqrt()
}

/// Sums the polyline length within each segment; separate segments do not bridge a date-line split.
pub fn arc_length(segments: &[Vec<(f32, f32)>]) -> f32 {
    segments
        .iter()
        .map(|segment| {
            segment
                .windows(2)
                .map(|points| distance(points[0], points[1]))
                .sum::<f32>()
        })
        .sum()
}

/// Returns a point at the clamped fraction of a segmented polyline's total length.
pub fn point_along(segments: &[Vec<(f32, f32)>], t: f32) -> Option<(f32, f32)> {
    let first = segments.iter().flatten().next().copied()?;
    let total = arc_length(segments);
    if total == 0.0 {
        return Some(first);
    }

    let target = t.clamp(0.0, 1.0) * total;
    let mut walked = 0.0;
    let mut last = first;
    for segment in segments {
        for points in segment.windows(2) {
            let start = points[0];
            let end = points[1];
            let length = distance(start, end);
            if walked + length >= target && length > 0.0 {
                let fraction = (target - walked) / length;
                return Some((
                    start.0 + (end.0 - start.0) * fraction,
                    start.1 + (end.1 - start.1) * fraction,
                ));
            }
            walked += length;
            last = end;
        }
    }
    Some(last)
}

/// Maps a path length linearly to the bounded packet travel duration.
pub fn packet_duration_ms(length_px: f32) -> f64 {
    let progress = (length_px as f64 / 1200.0).clamp(0.0, 1.0);
    PACKET_MIN_MS + (PACKET_MAX_MS - PACKET_MIN_MS) * progress
}

fn packet_envelope(phase: f32) -> f32 {
    if phase < 0.08 {
        phase / 0.08
    } else if phase > 0.88 {
        (1.0 - phase) / 0.12
    } else {
        1.0
    }
}

/// Computes a deterministic paint frame for geo-map packets and pin pulses.
pub fn frame(scene: &GeoScene, now_ms: f64, reduced_motion: bool) -> GeoFrame {
    if reduced_motion {
        return GeoFrame::default();
    }

    let packets = scene
        .arcs
        .iter()
        .enumerate()
        .filter_map(|(arc_index, arc)| {
            let duration = packet_duration_ms(arc_length(&arc.segments));
            let phase = ((now_ms + arc_index as f64 * 700.0) / duration).rem_euclid(1.0) as f32;
            let (x, y) = point_along(&arc.segments, phase)?;
            let head_alpha = arc.alpha * packet_envelope(phase);
            let trail = (0..TRAIL)
                .filter_map(|index| {
                    let trail_phase = phase - (index + 1) as f32 * TRAIL_STEP;
                    let (x, y) = point_along(&arc.segments, trail_phase)?;
                    (trail_phase >= 0.0).then_some(PacketDot {
                        x,
                        y,
                        alpha: head_alpha * (1.0 - (index + 1) as f32 / (TRAIL + 1) as f32),
                        radius: 2.6 - index as f32 * 0.4,
                    })
                })
                .collect();
            Some(PacketFrame {
                lane: arc.lane.clone(),
                head: PacketDot {
                    x,
                    y,
                    alpha: head_alpha,
                    radius: 3.0,
                },
                trail,
            })
        })
        .collect::<Vec<_>>();

    let pulses = scene
        .pins
        .iter()
        .enumerate()
        .filter(|(_, pin)| matches!(pin.kind, PinKind::Edge | PinKind::Origin))
        .map(|(pin_index, pin)| {
            let phase = ((now_ms + pin_index as f64 * 450.0) / PULSE_MS).rem_euclid(1.0) as f32;
            PulseRing {
                x: pin.x,
                y: pin.y,
                radius: 6.0 + 14.0 * phase,
                alpha: pin.alpha * 0.5 * (1.0 - phase),
                kind: pin.kind,
            }
        })
        .collect::<Vec<_>>();

    let animating = !packets.is_empty() || !pulses.is_empty();
    GeoFrame {
        packets,
        pulses,
        animating,
    }
}
