//! GPUI-free scene model for the flat geo map.
#![cfg_attr(
    test,
    allow(dead_code, reason = "Test crates include the whole model.")
)]

use std::path::{Path, PathBuf};

use a2m_geo::{
    FeedError, FleetMap, Plane,
    arc::{flat_polyline, great_circle},
    flat::FlatProjection,
    land::land,
    map_pins, parse_feed, unresolved_rows,
};

pub const FEED_ENV: &str = "A2M_GEO_FEED";

/// Reads the configured geo feed path, ignoring blank values.
pub fn feed_path_from_env() -> Option<PathBuf> {
    feed_path_from_value(std::env::var(FEED_ENV).ok())
}

pub fn feed_path_from_value(value: Option<String>) -> Option<PathBuf> {
    value.and_then(|value| {
        let path = value.trim();
        (!path.is_empty()).then(|| PathBuf::from(path))
    })
}

/// Loads and parses a fleet-map feed without exposing its contents in errors.
pub fn load_feed(path: &Path) -> Result<FleetMap, String> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("feed");
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {file_name}: {}", error.kind()))?;

    parse_feed(&contents).map_err(|error| match error {
        FeedError::UnsupportedSchema(version) => format!("unsupported feed version {version}"),
        FeedError::Json(error) => format!("invalid feed: {error}"),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinKind {
    Edge,
    Origin,
    Local,
}

impl From<Plane> for PinKind {
    fn from(plane: Plane) -> Self {
        match plane {
            Plane::Edge => Self::Edge,
            Plane::Origin => Self::Origin,
            Plane::Local => Self::Local,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScenePin {
    pub lane: String,
    pub label: String,
    pub kind: PinKind,
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneArc {
    pub lane: String,
    pub segments: Vec<Vec<(f32, f32)>>,
    pub alpha: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneRow {
    pub lane: String,
    pub hint: String,
    pub dimmed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeoScene {
    pub width: f32,
    pub height: f32,
    pub generated_at: String,
    pub land: Vec<Vec<(f32, f32)>>,
    pub pins: Vec<ScenePin>,
    pub arcs: Vec<SceneArc>,
    pub unresolved: Vec<SceneRow>,
    pub dropped_pins: usize,
}

impl GeoScene {
    pub fn build(feed: &FleetMap, width: f32, height: f32) -> Self {
        let projection = FlatProjection::new(width, height);
        let map_pins = map_pins(feed);
        let screen_pins = projection.screen_pins(&map_pins);
        let pins = screen_pins
            .iter()
            .map(|screen_pin| {
                let pin = &screen_pin.pin;
                ScenePin {
                    lane: pin.lane.clone(),
                    label: pin.model.clone().unwrap_or_else(|| pin.lane.clone()),
                    kind: pin.plane.into(),
                    x: screen_pin.x,
                    y: screen_pin.y,
                    alpha: pin.solidity * if pin.dimmed { 0.4 } else { 1.0 },
                }
            })
            .collect();
        let arcs = scene_arcs(&map_pins.pins, &projection);
        let unresolved = unresolved_rows(feed)
            .into_iter()
            .map(|row| SceneRow {
                lane: row.lane,
                hint: row.hint,
                dimmed: row.dimmed,
            })
            .collect();

        Self {
            width,
            height,
            generated_at: feed.generated_at.clone(),
            land: land().flat_outline(&projection),
            pins,
            arcs,
            unresolved,
            dropped_pins: map_pins.dropped,
        }
    }
}

fn scene_arcs(pins: &[a2m_geo::MapPin], projection: &FlatProjection) -> Vec<SceneArc> {
    let mut arcs = Vec::new();

    for edge in pins.iter().filter(|pin| pin.plane == Plane::Edge) {
        let Some(origin) = pins
            .iter()
            .find(|pin| pin.lane == edge.lane && pin.plane == Plane::Origin)
        else {
            continue;
        };
        let alpha = origin.solidity * if origin.dimmed { 0.4 } else { 1.0 };
        let points = great_circle((edge.lat, edge.lon), (origin.lat, origin.lon), 48);
        arcs.push(SceneArc {
            lane: edge.lane.clone(),
            segments: flat_polyline(&points, projection),
            alpha,
        });
    }

    arcs
}
