use a2m_geo::{FeedError, Plane, SUPPORTED_SCHEMA_VERSION, map_pins, parse_feed, unresolved_rows};

const SAMPLE: &str = include_str!("fixtures/fleet-map.v1.sample.json");

#[test]
fn the_sample_feed_parses() {
    let feed = parse_feed(SAMPLE).expect("sample feed should parse");

    assert_eq!(feed.schema_version, SUPPORTED_SCHEMA_VERSION);
    assert!(feed.lanes_source.is_some());
    assert_eq!(feed.layers.edge.len(), 1);
    assert_eq!(feed.layers.origin.len(), 1);
    assert_eq!(feed.layers.local.len(), 1);
    assert_eq!(feed.layers.unresolved.len(), 1);
}

#[test]
fn map_pins_orders_edge_then_origin_then_local() {
    let feed = parse_feed(SAMPLE).expect("sample feed should parse");
    let pins = map_pins(&feed);

    assert_eq!(pins.dropped, 0);
    assert_eq!(
        pins.pins.iter().map(|pin| pin.plane).collect::<Vec<_>>(),
        vec![Plane::Edge, Plane::Origin, Plane::Local]
    );
}

#[test]
fn origin_solidity_follows_confidence() {
    let feed = parse_feed(SAMPLE).expect("sample feed should parse");
    assert_eq!(map_pins(&feed).pins[1].solidity, 1.0);

    for (confidence, expected) in [
        (Some("CORROBORATED"), 0.75),
        (Some("INDICATED"), 0.5),
        (None, 0.5),
    ] {
        let confidence_field =
            confidence.map_or(String::new(), |value| format!(r#","confidence":"{value}""#));
        let json = format!(
            r#"{{"schemaVersion":1,"layers":{{"origin":[{{"lane":"O","lat":1.0,"lon":2.0{confidence_field}}}]}}}}"#
        );
        let feed = parse_feed(&json).expect("inline feed should parse");
        assert_eq!(map_pins(&feed).pins[0].solidity, expected);
    }
}

#[test]
fn a_stale_pin_is_dimmed_not_dropped() {
    let feed = parse_feed(SAMPLE).expect("sample feed should parse");
    let pins = map_pins(&feed);

    assert_eq!(pins.dropped, 0);
    assert!(pins.pins[1].dimmed);
}

#[test]
fn out_of_range_coordinates_are_dropped_and_counted() {
    let json = r#"
        {
          "schemaVersion": 1,
          "layers": {
            "edge": [
              { "lane": "bad-lat", "lat": 91, "lon": 0 },
              { "lane": "bad-lon", "lat": 0, "lon": 181 },
              { "lane": "good", "lat": 0, "lon": 0 }
            ]
          }
        }
    "#;
    let feed = parse_feed(json).expect("inline feed should parse");
    let pins = map_pins(&feed);

    assert_eq!(pins.dropped, 2);
    assert_eq!(pins.pins.len(), 1);
    assert_eq!(pins.pins[0].lane, "good");
}

#[test]
fn an_unsupported_schema_version_is_an_error() {
    assert!(matches!(
        parse_feed(r#"{"schemaVersion":2,"future":true}"#),
        Err(FeedError::UnsupportedSchema(2))
    ));
}

#[test]
fn invalid_json_is_an_error() {
    assert!(matches!(parse_feed("{"), Err(FeedError::Json(_))));
}

#[test]
fn a_feed_without_a_local_layer_still_parses() {
    let feed =
        parse_feed(r#"{"schemaVersion":1,"layers":{"edge":[],"origin":[],"unresolved":[]}}"#)
            .expect("older feed should parse");

    assert!(feed.layers.local.is_empty());
}

#[test]
fn unresolved_rows_carry_the_hint_or_a_default() {
    let feed = parse_feed(
        r#"{
          "schemaVersion": 1,
          "layers": {
            "unresolved": [
              { "lane": "named", "model": "m1", "nextProbe": "Ask provider" },
              { "lane": "unnamed", "stale": true }
            ]
          }
        }"#,
    )
    .expect("inline feed should parse");
    let rows = unresolved_rows(&feed);

    assert_eq!(rows[0].hint, "Ask provider");
    assert_eq!(rows[1].hint, "No location evidence yet");
    assert!(rows[1].dimmed);
}
