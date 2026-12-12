#[path = "../src/geo_model.rs"]
#[allow(dead_code, reason = "Test crate includes the whole model.")]
mod geo_model;

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use a2m_geo::parse_feed;
use geo_model::{GeoScene, PinKind, feed_path_from_value, load_feed};

const SAMPLE: &str = include_str!("../../crates/a2m-geo/tests/fixtures/fleet-map.v1.sample.json");

fn feed(json: &str) -> a2m_geo::FleetMap {
    parse_feed(json).unwrap()
}

fn one_pin(plane: &str, lane: &str, lat: f64, lon: f64, extra: &str) -> String {
    let edge = if plane == "edge" {
        format!(r#"[{{"lane":"{lane}","lat":{lat},"lon":{lon}{extra}}}]"#)
    } else {
        "[]".to_owned()
    };
    let origin = if plane == "origin" {
        format!(r#"[{{"lane":"{lane}","lat":{lat},"lon":{lon}{extra}}}]"#)
    } else {
        "[]".to_owned()
    };
    let local = if plane == "local" {
        format!(r#"[{{"lane":"{lane}","lat":{lat},"lon":{lon}{extra}}}]"#)
    } else {
        "[]".to_owned()
    };
    format!(
        r#"{{"schemaVersion":1,"generatedAt":"now","layers":{{"edge":{edge},"origin":{origin},"local":{local},"unresolved":[]}}}}"#
    )
}

fn temp_file(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("geo-model-{name}-{nonce}.json"))
}

#[test]
fn feed_path_ignores_blank_and_trims() {
    assert_eq!(feed_path_from_value(None), None);
    assert_eq!(feed_path_from_value(Some(String::new())), None);
    assert_eq!(feed_path_from_value(Some("  ".to_owned())), None);
    assert_eq!(
        feed_path_from_value(Some(" /x/f.json ".to_owned())),
        Some(PathBuf::from("/x/f.json"))
    );
}

#[test]
fn load_feed_reports_a_missing_file_without_leaking_contents() {
    let path = std::env::temp_dir().join("geo-model-not-present.json");
    let error = load_feed(&path).unwrap_err();
    assert!(error.contains("geo-model-not-present.json"));
    assert!(!error.contains(&std::env::temp_dir().display().to_string()));
}

#[test]
fn load_feed_rejects_an_unsupported_version() {
    let path = temp_file("unsupported-version");
    fs::write(&path, r#"{"schemaVersion":2}"#).unwrap();
    let result = load_feed(&path);
    fs::remove_file(&path).unwrap();
    assert!(result.unwrap_err().contains('2'));
}

#[test]
fn the_scene_has_land_and_one_pin_per_valid_feed_pin() {
    let fleet = feed(SAMPLE);
    let scene = GeoScene::build(&fleet, 800.0, 400.0);
    let expected = fleet.layers.edge.len() + fleet.layers.origin.len() + fleet.layers.local.len();
    assert!(scene.land.len() > 100);
    assert_eq!(scene.pins.len(), expected);
}

#[test]
fn pin_alpha_is_solidity_and_stale_pins_are_dimmed() {
    let anchored = feed(&one_pin(
        "origin",
        "a",
        0.0,
        0.0,
        ",\"confidence\":\"ANCHORED\"",
    ));
    let stale = feed(&one_pin(
        "origin",
        "a",
        0.0,
        0.0,
        ",\"confidence\":\"ANCHORED\",\"stale\":true",
    ));
    let corroborated = feed(&one_pin(
        "origin",
        "a",
        0.0,
        0.0,
        ",\"confidence\":\"CORROBORATED\"",
    ));

    assert_eq!(GeoScene::build(&anchored, 100.0, 100.0).pins[0].alpha, 1.0);
    assert_eq!(GeoScene::build(&stale, 100.0, 100.0).pins[0].alpha, 0.4);
    assert_eq!(
        GeoScene::build(&corroborated, 100.0, 100.0).pins[0].alpha,
        0.75
    );
}

#[test]
fn a_lane_with_edge_and_origin_gets_an_arc() {
    let fleet = feed(
        r#"{"schemaVersion":1,"layers":{"edge":[{"lane":"a","lat":47.6,"lon":-122.3}],"origin":[{"lane":"a","lat":39.0,"lon":-77.4,"confidence":"ANCHORED"}]}}"#,
    );
    let scene = GeoScene::build(&fleet, 800.0, 400.0);
    assert_eq!(scene.arcs.len(), 1);
    assert_eq!(scene.arcs[0].lane, "a");
    assert_eq!(scene.arcs[0].alpha, 1.0);
}

#[test]
fn a_lane_with_only_one_gets_none() {
    let fleet = feed(&one_pin("edge", "a", 47.6, -122.3, ""));
    assert!(GeoScene::build(&fleet, 800.0, 400.0).arcs.is_empty());
}

#[test]
fn an_arc_across_the_date_line_has_two_segments() {
    let fleet = feed(
        r#"{"schemaVersion":1,"layers":{"edge":[{"lane":"a","lat":35.6762,"lon":139.6503}],"origin":[{"lane":"a","lat":34.0522,"lon":-118.2437,"confidence":"ANCHORED"}]}}"#,
    );
    let scene = GeoScene::build(&fleet, 800.0, 400.0);
    assert_eq!(scene.arcs[0].segments.len(), 2);
}

#[test]
fn unresolved_rows_keep_the_hint_and_dimming() {
    let fleet = feed(
        r#"{"schemaVersion":1,"layers":{"unresolved":[{"lane":"a","nextProbe":"Find a source","stale":true}]}}"#,
    );
    let scene = GeoScene::build(&fleet, 800.0, 400.0);
    assert_eq!(scene.unresolved[0].hint, "Find a source");
    assert!(scene.unresolved[0].dimmed);
}

#[test]
fn dropped_pins_are_counted_not_drawn() {
    let fleet = feed(
        r#"{"schemaVersion":1,"layers":{"edge":[{"lane":"bad","lat":100.0,"lon":0.0}],"origin":[],"local":[]}}"#,
    );
    let scene = GeoScene::build(&fleet, 800.0, 400.0);
    assert_eq!(scene.dropped_pins, 1);
    assert!(scene.pins.is_empty());
}

#[test]
fn pins_stay_inside_the_canvas() {
    let width = 800.0;
    let height = 400.0;
    let scene = GeoScene::build(&feed(SAMPLE), width, height);
    for pin in scene.pins {
        assert!((0.0..=width).contains(&pin.x));
        assert!((0.0..=height).contains(&pin.y));
        assert!(matches!(
            pin.kind,
            PinKind::Edge | PinKind::Origin | PinKind::Local
        ));
    }
}
