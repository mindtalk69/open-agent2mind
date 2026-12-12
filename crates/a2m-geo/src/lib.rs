//! GPUI-free reader and view models for the fleet-geo-mcp `fleet_map` feed.

pub mod arc;
pub mod flat;
pub mod land;

use std::fmt;

use serde::Deserialize;

/// The only fleet-map schema version this crate understands.
pub const SUPPORTED_SCHEMA_VERSION: u64 = 1;

/// An error returned while parsing a fleet-map feed.
#[derive(Debug, PartialEq)]
pub enum FeedError {
    Json(String),
    UnsupportedSchema(u64),
}

impl fmt::Display for FeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid fleet map JSON: {error}"),
            Self::UnsupportedSchema(version) => {
                write!(f, "unsupported fleet map schema version: {version}")
            }
        }
    }
}

impl std::error::Error for FeedError {}

/// A fleet-map snapshot, decoded from schema version 1.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FleetMap {
    pub schema_version: u64,
    pub generated_at: String,
    pub lanes_source: Option<String>,
    pub layers: Layers,
    pub lanes: Vec<LaneCard>,
    pub summary: Summary,
}

/// The feed's map layers.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layers {
    pub edge: Vec<RawPin>,
    pub origin: Vec<RawPin>,
    pub local: Vec<RawPin>,
    pub unresolved: Vec<Unresolved>,
}

/// Pin fields used by the map view model.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RawPin {
    pub lane: String,
    pub model: Option<String>,
    pub host: Option<String>,
    pub lat: f64,
    pub lon: f64,
    pub place: Option<String>,
    pub country: Option<String>,
    pub precision: Option<String>,
    pub confidence: Option<String>,
    pub basis: Option<String>,
    pub observed_at: Option<String>,
    pub stale: Option<bool>,
}

impl Default for RawPin {
    fn default() -> Self {
        Self {
            lane: String::new(),
            model: None,
            host: None,
            lat: 0.0,
            lon: 0.0,
            place: None,
            country: None,
            precision: None,
            confidence: None,
            basis: None,
            observed_at: None,
            stale: None,
        }
    }
}

/// A lane for which no location evidence is available.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Unresolved {
    pub lane: String,
    pub model: Option<String>,
    pub next_probe: Option<String>,
    pub stale: Option<bool>,
}

/// A compact lane card included in the feed.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaneCard {
    pub lane: String,
    pub model: Option<String>,
    pub stale: Option<bool>,
}

/// Optional counts reported by the feed producer.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Summary {
    pub total_lanes: Option<u64>,
    pub edge_pins: Option<u64>,
    pub origin_pins: Option<u64>,
    pub local_pins: Option<u64>,
    pub unresolved_origin: Option<u64>,
    pub stale_lanes: Option<u64>,
}

/// Parses a schema-version-1 fleet-map feed.
pub fn parse_feed(json: &str) -> Result<FleetMap, FeedError> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|error| FeedError::Json(error.to_string()))?;
    let version = value
        .get("schemaVersion")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_default();
    if version != SUPPORTED_SCHEMA_VERSION {
        return Err(FeedError::UnsupportedSchema(version));
    }
    serde_json::from_value(value).map_err(|error| FeedError::Json(error.to_string()))
}

/// A map plane with location-specific semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plane {
    Edge,
    Origin,
    Local,
}

/// A validated, ready-to-draw map pin.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPin {
    pub lane: String,
    pub model: Option<String>,
    pub plane: Plane,
    pub lat: f64,
    pub lon: f64,
    pub place: Option<String>,
    pub solidity: f32,
    pub dimmed: bool,
}

/// Map pins together with the number of malformed coordinates omitted.
#[derive(Debug, Default, PartialEq)]
pub struct MapPins {
    pub pins: Vec<MapPin>,
    pub dropped: usize,
}

/// Converts all valid map-layer pins into ready-to-draw rows.
pub fn map_pins(feed: &FleetMap) -> MapPins {
    let mut rows = MapPins::default();
    append_pins(&mut rows, &feed.layers.edge, Plane::Edge);
    append_pins(&mut rows, &feed.layers.origin, Plane::Origin);
    append_pins(&mut rows, &feed.layers.local, Plane::Local);
    rows
}

fn append_pins(rows: &mut MapPins, pins: &[RawPin], plane: Plane) {
    for pin in pins {
        if !valid_coordinates(pin.lat, pin.lon) {
            rows.dropped += 1;
            continue;
        }
        rows.pins.push(MapPin {
            lane: pin.lane.clone(),
            model: pin.model.clone(),
            plane,
            lat: pin.lat,
            lon: pin.lon,
            place: pin.place.clone(),
            solidity: solidity(pin, plane),
            dimmed: pin.stale.unwrap_or(false),
        });
    }
}

fn valid_coordinates(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
}

fn solidity(pin: &RawPin, plane: Plane) -> f32 {
    match plane {
        Plane::Edge | Plane::Local => 1.0,
        Plane::Origin => match pin.confidence.as_deref() {
            Some("ANCHORED") => 1.0,
            Some("CORROBORATED") => 0.75,
            Some("INDICATED") => 0.5,
            _ => 0.5,
        },
    }
}

/// A row describing a lane without origin evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedRow {
    pub lane: String,
    pub model: Option<String>,
    pub hint: String,
    pub dimmed: bool,
}

/// Converts unresolved feed entries into presentation rows.
pub fn unresolved_rows(feed: &FleetMap) -> Vec<UnresolvedRow> {
    feed.layers
        .unresolved
        .iter()
        .map(|item| UnresolvedRow {
            lane: item.lane.clone(),
            model: item.model.clone(),
            hint: item
                .next_probe
                .clone()
                .unwrap_or_else(|| "No location evidence yet".to_owned()),
            dimmed: item.stale.unwrap_or(false),
        })
        .collect()
}
