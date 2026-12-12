#[path = "../src/geo_model.rs"]
mod geo_model;
#[path = "../src/geo_motion.rs"]
mod geo_motion;

use a2m_geo::parse_feed;
use geo_model::{GeoScene, PinKind};
use geo_motion::*;

const SAMPLE: &str = include_str!("../../crates/a2m-geo/tests/fixtures/fleet-map.v1.sample.json");

fn feed(json: &str) -> a2m_geo::FleetMap {
    parse_feed(json).unwrap()
}

fn scene(json: &str) -> GeoScene {
    GeoScene::build(&feed(json), 1000.0, 500.0)
}

fn sample_scene() -> GeoScene {
    let _ = SAMPLE;
    scene(
        r#"{"schemaVersion":1,"layers":{"edge":[{"lane":"a","lat":47.6,"lon":-122.3}],"origin":[{"lane":"a","lat":39.0,"lon":-77.4}],"local":[]}}"#,
    )
}

fn empty_scene() -> GeoScene {
    scene(r#"{"schemaVersion":1,"layers":{"edge":[],"origin":[],"local":[]}}"#)
}

#[test]
fn arc_length_sums_segments_and_ignores_the_split_gap() {
    let segments = vec![
        vec![(0.0, 0.0), (3.0, 4.0)],
        vec![(100.0, 0.0), (100.0, 12.0)],
    ];
    assert_eq!(arc_length(&segments), 17.0);
}

#[test]
fn point_along_hits_the_ends_and_the_middle() {
    let segments = vec![
        vec![(0.0, 0.0), (10.0, 0.0)],
        vec![(100.0, 0.0), (100.0, 10.0)],
    ];
    assert_eq!(point_along(&segments, -1.0), Some((0.0, 0.0)));
    assert_eq!(point_along(&segments, 0.5), Some((10.0, 0.0)));
    assert_eq!(point_along(&segments, 2.0), Some((100.0, 10.0)));
}

#[test]
fn point_along_handles_empty_and_zero_length() {
    assert_eq!(point_along(&[], 0.5), None);
    assert_eq!(
        point_along(&[vec![(4.0, 5.0), (4.0, 5.0)]], 0.5),
        Some((4.0, 5.0))
    );
}

#[test]
fn packet_duration_is_clamped_and_linear() {
    assert_eq!(packet_duration_ms(-1.0), PACKET_MIN_MS);
    assert_eq!(packet_duration_ms(0.0), PACKET_MIN_MS);
    assert_eq!(packet_duration_ms(600.0), 3800.0);
    assert_eq!(packet_duration_ms(1200.0), PACKET_MAX_MS);
    assert_eq!(packet_duration_ms(5000.0), PACKET_MAX_MS);
}

#[test]
fn reduced_motion_returns_an_empty_frame() {
    assert_eq!(frame(&sample_scene(), 1000.0, true), GeoFrame::default());
}

#[test]
fn one_packet_per_arc_and_it_moves_with_time() {
    let scene = sample_scene();
    let first = frame(&scene, 1000.0, false);
    let later = frame(&scene, 2000.0, false);
    assert_eq!(first.packets.len(), scene.arcs.len());
    assert!(
        first
            .packets
            .iter()
            .zip(&later.packets)
            .any(|(first, later)| first.head.x != later.head.x || first.head.y != later.head.y)
    );
}

#[test]
fn the_packet_is_faint_at_the_ends_and_full_in_the_middle() {
    let scene = sample_scene();
    let duration = packet_duration_ms(arc_length(&scene.arcs[0].segments));
    let start = frame(&scene, duration * 0.04, false).packets[0].head.alpha;
    let middle = frame(&scene, duration * 0.5, false).packets[0].head.alpha;
    let end = frame(&scene, duration * 0.94, false).packets[0].head.alpha;
    assert!(start < middle);
    assert!(end < middle);
}

#[test]
fn trail_dots_follow_behind_and_are_dropped_below_zero_phase() {
    let scene = sample_scene();
    let duration = packet_duration_ms(arc_length(&scene.arcs[0].segments));
    let early = &frame(&scene, duration * 0.01, false).packets[0];
    let middle = &frame(&scene, duration * 0.5, false).packets[0];
    assert!(early.trail.is_empty());
    assert_eq!(middle.trail.len(), TRAIL);
    assert!(middle.trail[0].alpha < middle.head.alpha);
    assert!(middle.trail[0].radius < middle.head.radius);
}

#[test]
fn local_pins_never_pulse_but_edge_and_origin_do() {
    let scene = scene(
        r#"{"schemaVersion":1,"layers":{"edge":[{"lane":"a","lat":1,"lon":1}],"origin":[{"lane":"a","lat":2,"lon":2}],"local":[{"lane":"b","lat":3,"lon":3}]}}"#,
    );
    let result = frame(&scene, 1000.0, false);
    assert_eq!(result.pulses.len(), 2);
    assert!(
        result
            .pulses
            .iter()
            .all(|pulse| matches!(pulse.kind, PinKind::Edge | PinKind::Origin))
    );
}

#[test]
fn a_scene_without_arcs_or_pins_is_not_animating() {
    assert_eq!(frame(&empty_scene(), 1000.0, false), GeoFrame::default());
}

#[test]
fn frames_are_deterministic() {
    let scene = sample_scene();
    assert_eq!(frame(&scene, 1234.5, false), frame(&scene, 1234.5, false));
}
