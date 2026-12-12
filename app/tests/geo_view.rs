#[path = "../src/views/geo.rs"]
mod geo;
#[path = "../src/theme.rs"]
mod theme;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::base::test_support::texts;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, TestAppContext, WindowBounds, WindowOptions, px,
    size,
};

const SAMPLE: &str = include_str!("../../crates/a2m-geo/tests/fixtures/fleet-map.v1.sample.json");

fn open_geo(
    cx: &mut TestAppContext,
    feed_path: Option<PathBuf>,
) -> (AnyWindowHandle, Entity<geo::GeoView>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx);
    });
    let (handle, view) = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(1200.), px(900.)),
                ))),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| geo::GeoView::new(feed_path, window, cx)),
        )
        .expect("open Geo map")
    });
    (handle, view)
}

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "a2m-geo-view-{name}-{}-{nanos}.json",
        std::process::id()
    ))
}

fn painted_texts(window: &gpui_kit::Window) -> Vec<String> {
    texts(window)
        .iter()
        .filter(|text| text.visible())
        .map(|text| text.text().to_string())
        .collect()
}

fn summary_for(path: &Path) -> String {
    let feed = geo::geo_model::load_feed(path).expect("feed loads");
    let scene = geo::geo_model::GeoScene::build(&feed, 1200.0, 600.0);
    let mut summary = format!(
        "{} pins · {} not located · generated {}",
        scene.pins.len(),
        scene.unresolved.len(),
        feed.generated_at
    );
    if scene.dropped_pins > 0 {
        summary.push_str(&format!(" · {} skipped", scene.dropped_pins));
    }
    summary
}

fn empty_layers(contents: &str) -> String {
    fn visit(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                if let Some(layers) = map.get_mut("layers") {
                    match layers {
                        serde_json::Value::Array(items) => items.clear(),
                        serde_json::Value::Object(layers) => {
                            for layer in layers.values_mut() {
                                if let serde_json::Value::Array(items) = layer {
                                    items.clear();
                                }
                            }
                        }
                        _ => {}
                    }
                }
                for value in map.values_mut() {
                    visit(value);
                }
            }
            serde_json::Value::Array(items) => {
                for value in items {
                    visit(value);
                }
            }
            _ => {}
        }
    }

    let mut value: serde_json::Value = serde_json::from_str(contents).expect("sample is json");
    visit(&mut value);
    serde_json::to_string(&value).expect("json serializes")
}

#[gpui_kit::test]
fn not_configured_explains_how_to_set_the_feed(cx: &mut TestAppContext) {
    let (handle, _) = open_geo(cx, None);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-geo").visible());
        let painted = painted_texts(window);
        assert!(painted.iter().any(|text| text == "Set A2M_GEO_FEED to a fleet-map.json written by fleet-geo-mcp (node server.mjs --feed-out <path>)"));
        assert!(!painted.iter().any(|text| text == "Not located"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_missing_file_shows_a_short_failure(cx: &mut TestAppContext) {
    let path = temp_path("missing");
    let (handle, _) = open_geo(cx, Some(path.clone()));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            painted_texts(window)
                .iter()
                .any(|text| text.starts_with("cannot read"))
        );
    })
    .unwrap();
    let _ = std::fs::remove_file(path);
}

#[gpui_kit::test]
fn a_ready_feed_shows_the_summary_and_the_map(cx: &mut TestAppContext) {
    let path = temp_path("ready");
    std::fs::write(&path, SAMPLE).expect("write sample");
    let expected = summary_for(&path);
    let (handle, _) = open_geo(cx, Some(path.clone()));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("geo-map").visible());
        let painted = painted_texts(window);
        assert!(painted.iter().any(|text| text == "Geo map"));
        assert!(painted.iter().any(|text| text == &expected));
    })
    .unwrap();
    std::fs::remove_file(path).expect("remove sample");
}

#[gpui_kit::test]
fn a_ready_feed_with_arcs_keeps_a_frame_timer_running(cx: &mut TestAppContext) {
    let path = temp_path("timer");
    std::fs::write(&path, SAMPLE).expect("write sample");
    let (handle, view) = open_geo(cx, Some(path.clone()));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    assert!(view.read_with(cx, |view, _| view.is_animating()));
    std::fs::remove_file(path).expect("remove sample");
}

#[gpui_kit::test]
fn reduced_motion_stops_the_timer(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let path = temp_path("reduced-motion");
    std::fs::write(&path, SAMPLE).expect("write sample");
    let (handle, view) = open_geo(cx, Some(path.clone()));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    assert!(!view.read_with(cx, |view, _| view.is_animating()));
    std::fs::remove_file(path).expect("remove sample");
}

#[gpui_kit::test]
fn an_idle_map_without_arcs_does_not_tick(cx: &mut TestAppContext) {
    let (handle, view) = open_geo(cx, None);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    assert!(!view.read_with(cx, |view, _| view.is_animating()));
}

#[gpui_kit::test]
fn unresolved_lanes_are_listed_with_their_hint(cx: &mut TestAppContext) {
    let path = temp_path("unresolved");
    std::fs::write(&path, SAMPLE).expect("write sample");
    let feed = geo::geo_model::load_feed(&path).expect("feed loads");
    let scene = geo::geo_model::GeoScene::build(&feed, 1200.0, 600.0);
    let row = scene
        .unresolved
        .first()
        .expect("sample has an unresolved lane")
        .clone();
    let (handle, _) = open_geo(cx, Some(path.clone()));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let painted = painted_texts(window);
        assert!(painted.iter().any(|text| text == "Not located"));
        assert!(painted.iter().any(|text| text == &row.lane));
        assert!(painted.iter().any(|text| text == &row.hint));
    })
    .unwrap();
    std::fs::remove_file(path).expect("remove sample");
}

#[gpui_kit::test]
fn reload_picks_up_a_changed_file(cx: &mut TestAppContext) {
    let path = temp_path("reload");
    std::fs::write(&path, SAMPLE).expect("write sample");
    let initial = summary_for(&path);
    let (handle, _) = open_geo(cx, Some(path.clone()));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(painted_texts(window).iter().any(|text| text == &initial));
    })
    .unwrap();

    std::fs::write(&path, empty_layers(SAMPLE)).expect("write changed sample");
    let changed = summary_for(&path);

    cx.update_window(handle, |_, window, cx| {
        window.click("geo-reload", cx);
        window.render_frame(cx);
        assert!(painted_texts(window).iter().any(|text| text == &changed));
    })
    .unwrap();

    std::fs::remove_file(path).expect("remove sample");
}
