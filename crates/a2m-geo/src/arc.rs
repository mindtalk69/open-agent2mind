//! Great-circle path helpers for flat map drawing.

use std::f64::consts::PI;

/// Returns evenly-spaced points along the shortest great-circle path.
pub fn great_circle(from: (f64, f64), to: (f64, f64), steps: usize) -> Vec<(f64, f64)> {
    let steps = steps.max(1);
    let from_vector = unit_vector(from);
    let to_vector = unit_vector(to);
    let dot = dot(from_vector, to_vector).clamp(-1.0, 1.0);

    if dot >= 1.0 - f64::EPSILON || dot <= -1.0 + f64::EPSILON {
        return vec![from; steps + 1];
    }

    let angle = dot.acos();
    let sine = angle.sin();
    let mut points = Vec::with_capacity(steps + 1);
    for step in 0..=steps {
        if step == 0 {
            points.push(from);
        } else if step == steps {
            points.push(to);
        } else {
            let progress = step as f64 / steps as f64;
            let from_weight = ((1.0 - progress) * angle).sin() / sine;
            let to_weight = (progress * angle).sin() / sine;
            points.push(coordinates(add(
                scale(from_vector, from_weight),
                scale(to_vector, to_weight),
            )));
        }
    }
    points
}

/// Projects a path and splits it where it crosses the international date line.
pub fn flat_polyline(
    points: &[(f64, f64)],
    projection: &crate::flat::FlatProjection,
) -> Vec<Vec<(f32, f32)>> {
    let Some(&(first_lat, first_lon)) = points.first() else {
        return Vec::new();
    };

    let mut segments = vec![vec![projection.project(first_lat, first_lon)]];
    let mut previous_lon = first_lon;
    for &(lat, lon) in &points[1..] {
        let point = projection.project(lat, lon);
        if (lon - previous_lon).abs() > 180.0 {
            segments.push(vec![point]);
        } else if let Some(segment) = segments.last_mut() {
            segment.push(point);
        }
        previous_lon = lon;
    }
    segments
}

type Vector = (f64, f64, f64);

fn unit_vector((lat, lon): (f64, f64)) -> Vector {
    let lat = lat.to_radians();
    let lon = lon.to_radians();
    (lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin())
}

fn coordinates((x, y, z): Vector) -> (f64, f64) {
    let lon = y.atan2(x) * 180.0 / PI;
    let lat = z.atan2((x * x + y * y).sqrt()) * 180.0 / PI;
    (lat, lon)
}

fn dot((ax, ay, az): Vector, (bx, by, bz): Vector) -> f64 {
    ax * bx + ay * by + az * bz
}

fn scale((x, y, z): Vector, factor: f64) -> Vector {
    (x * factor, y * factor, z * factor)
}

fn add((ax, ay, az): Vector, (bx, by, bz): Vector) -> Vector {
    (ax + bx, ay + by, az + bz)
}
