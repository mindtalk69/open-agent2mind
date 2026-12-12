use a2m_geo::{
    arc::{flat_polyline, great_circle},
    flat::FlatProjection,
    land::land,
    map_pins, parse_feed,
};

#[test]
fn projection_corners_and_center() {
    let projection = FlatProjection::new(800.0, 400.0);

    assert_eq!(projection.project(90.0, -180.0), (0.0, 0.0));
    assert_eq!(projection.project(-90.0, 180.0), (800.0, 400.0));
    assert_eq!(projection.project(0.0, 0.0), (400.0, 200.0));
}

#[test]
fn project_then_unproject_round_trips() {
    let projection = FlatProjection::new(1_024.0, 512.0);

    for (lat, lon) in [(0.0, 0.0), (51.5074, -0.1278), (-33.8688, 151.2093)] {
        let (x, y) = projection.project(lat, lon);
        let (round_trip_lat, round_trip_lon) = projection.unproject(x, y);
        assert!((round_trip_lat - lat).abs() < 1e-3);
        assert!((round_trip_lon - lon).abs() < 1e-3);
    }
}

#[test]
fn projection_clamps_out_of_range_input_without_nan() {
    let projection = FlatProjection::new(800.0, 400.0);
    let (x, y) = projection.project(100.0, -200.0);

    assert_eq!((x, y), (0.0, 0.0));
    assert!(x.is_finite() && y.is_finite());
}

#[test]
fn screen_pins_keep_feed_order() {
    let feed = parse_feed(include_str!("fixtures/fleet-map.v1.sample.json")).unwrap();
    let pins = map_pins(&feed);
    let projection = FlatProjection::new(800.0, 400.0);
    let screen_pins = projection.screen_pins(&pins);

    assert_eq!(screen_pins.len(), pins.pins.len());
    assert_eq!(
        screen_pins
            .iter()
            .map(|screen_pin| &screen_pin.pin.lane)
            .collect::<Vec<_>>(),
        pins.pins.iter().map(|pin| &pin.lane).collect::<Vec<_>>()
    );
}

#[test]
fn land_has_plausible_polygons() {
    let land = land();

    assert!(land.polygons.len() > 100);
    assert!(
        land.polygons
            .iter()
            .flatten()
            .all(|(lat, lon)| { (-90.0..=90.0).contains(lat) && (-180.0..=180.0).contains(lon) })
    );
}

#[test]
fn land_outline_matches_polygon_count_and_stays_inside_the_view() {
    let projection = FlatProjection::new(800.0, 400.0);
    let outline = land().flat_outline(&projection);

    assert_eq!(outline.len(), land().polygons.len());
    assert!(outline.iter().flatten().all(|(x, y)| {
        (0.0..=projection.width).contains(x) && (0.0..=projection.height).contains(y)
    }));
}

#[test]
fn great_circle_has_exact_endpoints_and_step_count() {
    let from = (51.5074, -0.1278);
    let to = (48.8566, 2.3522);
    let points = great_circle(from, to, 8);

    assert_eq!(points.len(), 9);
    assert_eq!(points.first(), Some(&from));
    assert_eq!(points.last(), Some(&to));
}

#[test]
fn great_circle_of_identical_points_is_constant() {
    let point = (51.5074, -0.1278);

    assert!(
        great_circle(point, point, 8)
            .iter()
            .all(|candidate| *candidate == point)
    );
}

#[test]
fn a_great_circle_across_the_pacific_splits_in_two() {
    let projection = FlatProjection::new(800.0, 400.0);
    let from = (35.68, 139.69);
    let points = great_circle(from, (34.05, -118.24), 64);
    let segments = flat_polyline(&points, &projection);

    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0][0].0, projection.project(from.0, from.1).0);
}

#[test]
fn a_great_circle_inside_europe_is_one_segment() {
    let projection = FlatProjection::new(800.0, 400.0);
    let points = great_circle((51.5074, -0.1278), (48.8566, 2.3522), 64);

    assert_eq!(flat_polyline(&points, &projection).len(), 1);
}
