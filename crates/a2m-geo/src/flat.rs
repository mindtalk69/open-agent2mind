//! Equirectangular projection helpers for a flat world map.

use crate::{MapPin, MapPins};

/// Projects latitude/longitude coordinates onto a flat equirectangular map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatProjection {
    pub width: f32,
    pub height: f32,
}

impl FlatProjection {
    /// Creates a projection with the supplied screen dimensions.
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// Projects `(lat, lon)` degrees to screen coordinates, clamping to the world bounds.
    pub fn project(&self, lat: f64, lon: f64) -> (f32, f32) {
        let lat = clamp_coordinate(lat, -90.0, 90.0);
        let lon = clamp_coordinate(lon, -180.0, 180.0);
        let x = ((lon + 180.0) / 360.0) as f32 * self.width;
        let y = ((90.0 - lat) / 180.0) as f32 * self.height;
        (x, y)
    }

    /// Converts screen coordinates back to `(lat, lon)` degrees.
    pub fn unproject(&self, x: f32, y: f32) -> (f64, f64) {
        let lon = if self.width == 0.0 {
            -180.0
        } else {
            f64::from(x / self.width) * 360.0 - 180.0
        };
        let lat = if self.height == 0.0 {
            90.0
        } else {
            90.0 - f64::from(y / self.height) * 180.0
        };
        (lat, lon)
    }

    /// Projects each validated map pin while preserving feed order.
    pub fn screen_pins(&self, pins: &MapPins) -> Vec<ScreenPin> {
        pins.pins
            .iter()
            .cloned()
            .map(|pin| {
                let (x, y) = self.project(pin.lat, pin.lon);
                ScreenPin { pin, x, y }
            })
            .collect()
    }
}

fn clamp_coordinate(value: f64, min: f64, max: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(min, max)
    }
}

/// A map pin positioned in screen space.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenPin {
    pub pin: MapPin,
    pub x: f32,
    pub y: f32,
}
