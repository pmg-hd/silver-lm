//! Height field of the garden island. Collision, level art and grass all sample this function.

use glam::{Vec2, Vec3};
use slm_core::math::smoothstep;

/// Island footprint: a superellipse around `CENTER`.
pub const CENTER: Vec2 = Vec2::new(0.0, -144.0);
pub const HALF: Vec2 = Vec2::new(36.0, 38.0);
/// Spacing of the shared render/collision grid in metres.
pub const GRID: f32 = 1.0;

pub const LAKE_CENTER: Vec2 = Vec2::new(19.0, -142.0);
pub const LAKE_RADII: Vec2 = Vec2::new(12.0, 17.0);
pub const LAKE_LEVEL: f32 = 2.0;
/// Deepest point below the surface.
pub const LAKE_DEPTH: f32 = 6.0;

/// Flattened discs `(x, z, radius, height)`: landing strip, shrine, duel ring, camp, forecourt.
pub const FLATS: [(f32, f32, f32, f32); 5] = [
    (0.0, -109.0, 6.0, 2.1),
    (0.0, -122.0, 7.0, 2.5),
    (0.0, -136.0, 9.5, 2.6),
    (-1.0, -163.0, 10.0, 3.3),
    (0.0, -179.0, 8.0, 4.0),
];

/// `0` at the island centre, `1` on the rim, above `1` outside.
pub fn rim(x: f32, z: f32) -> f32 {
    let p = (Vec2::new(x, z) - CENTER) / HALF;
    (p.x.powi(4) + p.y.powi(4)).powf(0.25)
}

pub fn inside(x: f32, z: f32) -> bool {
    rim(x, z) <= 1.0
}

/// `1` at the lake centre, `0` on the shoreline, negative on land.
pub fn lake(x: f32, z: f32) -> f32 {
    1.0 - ((Vec2::new(x, z) - LAKE_CENTER) / LAKE_RADII).length_squared()
}

/// Lateral position of the dirt path at a given `z`.
pub fn path_center(z: f32) -> f32 {
    1.6 * ((z + 109.0) * 0.09).sin() * smoothstep(-112.0, -124.0, z) * smoothstep(-179.0, -170.0, z)
}

/// `1` on the dirt path, `0` away from it.
pub fn path(x: f32, z: f32) -> f32 {
    1.0 - smoothstep(1.3, 2.4, (x - path_center(z)).abs())
}

/// Ground height. Only meaningful where [`inside`] is true.
pub fn height(x: f32, z: f32) -> f32 {
    let along = ((-z - 108.0) / 72.0).clamp(0.0, 1.0);
    let base = 2.1 + 1.9 * along * along * (3.0 - 2.0 * along);
    let away = smoothstep(3.0, 12.0, (x - path_center(z)).abs());
    let hills = 0.75 * (x * 0.17 + 1.3).sin() * (z * 0.13 + 0.4).sin()
        + 0.35 * (x * 0.41).sin() * (z * 0.37 + 2.0).cos();
    let mut h = base + away * (hills + 0.35);
    // Lake basin: smooth shore, then a bowl.
    let basin = lake(x, z);
    let shore = smoothstep(-0.55, 0.0, basin);
    h = h + (LAKE_LEVEL + 0.12 - h) * shore;
    if basin > 0.0 {
        let bowl = basin * basin * (3.0 - 2.0 * basin);
        h -= 0.12 * smoothstep(0.0, 0.05, basin) + LAKE_DEPTH * bowl;
    }
    for (cx, cz, radius, level) in FLATS {
        let d = Vec2::new(x - cx, z - cz).length();
        h += (level - h) * (1.0 - smoothstep(radius, radius + 4.0, d));
    }
    // The two western walks pass over this hillside. Grade the approaches
    // into the stone deck and keep the same surface for art and physics.
    for (end, center) in [(-8., -123.5), (-17., -140.5)] {
        let weight = smoothstep(end+4., end, x)
            * smoothstep(10., 5.5, (z-center).abs());
        h += (2.85 - h) * weight;
    }
    h
}

pub fn point(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, height(x, z), z)
}

pub fn normal(x: f32, z: f32) -> Vec3 {
    let e = 0.15;
    let dx = height(x + e, z) - height(x - e, z);
    let dz = height(x, z + e) - height(x, z - e);
    Vec3::new(-dx, 2.0 * e, -dz).normalize()
}

/// Triangle mesh of the island top on the shared grid, `(vertices, indices)`, counter-clockwise
/// seen from above. Both the collider and the visible ground start from it.
pub fn mesh() -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let nx = (2.0 * HALF.x / GRID) as i32;
    let nz = (2.0 * HALF.y / GRID) as i32;
    let at = |i: i32, k: i32| {
        (CENTER.x - HALF.x + i as f32 * GRID, CENTER.y - HALF.y + k as f32 * GRID)
    };
    let mut ids = std::collections::HashMap::new();
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for k in 0..nz {
        for i in 0..nx {
            let corners = [(i, k), (i, k + 1), (i + 1, k + 1), (i + 1, k)];
            if corners.iter().any(|&(a, b)| {
                let (x, z) = at(a, b);
                rim(x, z) > 1.02
            }) {
                continue;
            }
            let v = corners.map(|key| {
                *ids.entry(key).or_insert_with(|| {
                    let (x, z) = at(key.0, key.1);
                    vertices.push(point(x, z));
                    vertices.len() as u32 - 1
                })
            });
            indices.push([v[0], v[1], v[2]]);
            indices.push([v[0], v[2], v[3]]);
        }
    }
    (vertices, indices)
}
