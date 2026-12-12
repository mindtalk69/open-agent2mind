//! Embedded Natural Earth land outlines.

use std::sync::OnceLock;

use serde::Deserialize;

/// Land polygons, with every point stored as `(lat, lon)` degrees.
pub struct Land {
    pub polygons: Vec<Vec<(f64, f64)>>,
}

#[derive(Deserialize)]
struct RawLand {
    polygons: Vec<Vec<[f64; 2]>>,
}

/// Returns the embedded Natural Earth 110m land polygons.
pub fn land() -> &'static Land {
    static LAND: OnceLock<Land> = OnceLock::new();

    LAND.get_or_init(|| {
        serde_json::from_str::<RawLand>(include_str!("../data/land-110m.json"))
            .map(|raw| Land {
                polygons: raw
                    .polygons
                    .into_iter()
                    .map(|polygon| polygon.into_iter().map(|[lon, lat]| (lat, lon)).collect())
                    .collect(),
            })
            .unwrap_or_else(|_| Land {
                polygons: Vec::new(),
            })
    })
}

impl Land {
    /// Projects every land polygon into screen space, preserving point order.
    pub fn flat_outline(&self, projection: &crate::flat::FlatProjection) -> Vec<Vec<(f32, f32)>> {
        self.polygons
            .iter()
            .map(|polygon| {
                polygon
                    .iter()
                    .map(|&(lat, lon)| projection.project(lat, lon))
                    .collect()
            })
            .collect()
    }
}
