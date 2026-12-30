//! The floating garden: ground, paving, cliffs, trees, water plants and grass.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use rayon::prelude::*;
use slm_core::math::{Rng, smoothstep};
use slm_core::scene::GrassBlade;
use slm_level::terrain::{self, CENTER, GRID, HALF, LAKE_CENTER, LAKE_LEVEL, LAKE_RADII};
use slm_level::{Look, Shape, Solid, layout};

use crate::dress::floating_tablet;
use crate::kit::noise::{fbm2, noise2, seed_at};
use crate::kit::{Canvas, Mat, Mesh, at, at_yaw};
use crate::masonry::{ColumnSpec, column, debris, flagstone, inlay_ring};
use crate::organic::{
    Rocks, Species, TreeSpec, boulder, bush, circle, hanging_rock, ivy_curtain, lilies, root, rune,
    stroke, tree, tuft, understory,
};
use crate::ornament::crystal;

// --- Ground ---------------------------------------------------------------------------------

/// Height of the collision mesh: the terrain function sampled on the shared grid.
pub fn surface(x: f32, z: f32) -> f32 {
    let (fx, fz) = (
        (x - CENTER.x + HALF.x) / GRID,
        (z - CENTER.y + HALF.y) / GRID,
    );
    let (i, k) = (fx.floor(), fz.floor());
    let (u, v) = (fx - i, fz - k);
    let h = |a: f32, b: f32| {
        terrain::height(
            CENTER.x - HALF.x + (i + a) * GRID,
            CENTER.y - HALF.y + (k + b) * GRID,
        )
    };
    let (h00, h11) = (h(0.0, 0.0), h(1.0, 1.0));
    if v >= u {
        let h01 = h(0.0, 1.0);
        h00 + (h01 - h00) * v + (h11 - h01) * u
    } else {
        let h10 = h(1.0, 0.0);
        h00 + (h10 - h00) * u + (h11 - h10) * v
    }
}

/// Positive on wet ground: the lake and a ragged beach around it.
fn wet(p: Vec2) -> f32 {
    terrain::lake(p.x, p.y) + 0.10 + 0.07 * fbm2(p * 0.55, 31, 3)
}

/// Positive on bare soil: the trodden path and the ground the Syndicate has ruined.
fn bare(p: Vec2) -> f32 {
    let ragged = 0.42 * fbm2(p * 0.62, 32, 3);
    let track = terrain::path(p.x, p.y) - 0.52 + ragged;
    let camp = 1.0 - (p - Vec2::new(-1.0, -164.0)).length() / 7.5;
    let camp = 0.8 * camp + 0.9 * fbm2(p * 0.33, 33, 3) - 0.16;
    let duel = 0.30 - ((p - Vec2::new(0.0, -136.0)).length() - 5.2).abs() * 0.5
        + 0.9 * fbm2(p * 0.45, 34, 3);
    track
        .max(camp)
        .max(duel - 0.35)
        .max(crate::camp::trodden(p) + 0.6 * ragged)
}

/// Splits a convex polygon by a scalar field into (positive, negative) halves.
fn split(poly: &[(Vec3, f32)]) -> (Vec<Vec3>, Vec<Vec3>) {
    let (mut inside, mut outside) = (Vec::new(), Vec::new());
    for i in 0..poly.len() {
        let ((p, a), (q, b)) = (poly[i], poly[(i + 1) % poly.len()]);
        if a >= 0.0 {
            inside.push(p)
        } else {
            outside.push(p)
        }
        if (a >= 0.0) != (b >= 0.0) {
            let m = p.lerp(q, a / (a - b));
            inside.push(m);
            outside.push(m);
        }
    }
    (inside, outside)
}

fn ground(canvas: &mut Canvas) {
    let (points, triangles) = terrain::mesh();
    // Two subdivisions keep every vertex on the plane of its collision triangle.
    let pieces: Vec<[Vec<Vec<Vec3>>; 3]> = triangles
        .par_iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| points[i as usize]);
            let mut out: [Vec<Vec<Vec3>>; 3] = Default::default();
            let n = 4;
            let p = |i: usize, k: usize| {
                a + (b - a) * (i as f32 / n as f32) + (c - a) * (k as f32 / n as f32)
            };
            // Far from any border whole triangles are enough.
            let flatness = [a, b, c, (a + b + c) / 3.0]
                .map(|v| (wet(Vec2::new(v.x, v.z)), bare(Vec2::new(v.x, v.z))));
            let calm = |f: fn(&(f32, f32)) -> f32| {
                flatness.iter().all(|v| f(v) > 0.22) || flatness.iter().all(|v| f(v) < -0.22)
            };
            let mut classify = |poly: &[Vec3]| {
                let fielded: Vec<(Vec3, f32)> = poly
                    .iter()
                    .map(|v| (*v, wet(Vec2::new(v.x, v.z))))
                    .collect();
                let (lake, land) = split(&fielded);
                if lake.len() > 2 {
                    out[0].push(lake);
                }
                if land.len() > 2 {
                    let fielded: Vec<(Vec3, f32)> = land
                        .iter()
                        .map(|v| (*v, bare(Vec2::new(v.x, v.z))))
                        .collect();
                    let (soil, turf) = split(&fielded);
                    if soil.len() > 2 {
                        out[1].push(soil);
                    }
                    if turf.len() > 2 {
                        out[2].push(turf);
                    }
                }
            };
            if calm(|v| v.0) && (calm(|v| v.1) || flatness[0].0 > 0.0) {
                classify(&[a, b, c]);
                return out;
            }
            for i in 0..n {
                for k in 0..n - i {
                    classify(&[p(i, k), p(i + 1, k), p(i, k + 1)]);
                    if i + k + 2 <= n {
                        classify(&[p(i + 1, k), p(i + 1, k + 1), p(i, k + 1)]);
                    }
                }
            }
            out
        })
        .collect();
    let mats = [Mat::LakeBed, Mat::Dirt, Mat::Meadow];
    for (slot, mat) in mats.into_iter().enumerate() {
        let mesh = canvas.on(mat);
        // Shared vertices, so the ground shades smoothly across the pieces.
        let mut ids: std::collections::HashMap<[i32; 2], u32> = std::collections::HashMap::new();
        for poly in pieces.iter().flat_map(|p| &p[slot]) {
            let loop_ids: Vec<u32> = poly
                .iter()
                .map(|v| {
                    let key = [(v.x * 512.0).round() as i32, (v.z * 512.0).round() as i32];
                    *ids.entry(key).or_insert_with(|| {
                        let t = soil_tint(mat, *v);
                        mesh.vertex(
                            *v,
                            terrain::normal(v.x, v.z),
                            Vec2::new(v.x, v.z),
                            [t.x, t.y, t.z, 1.0],
                        )
                    })
                })
                .collect();
            mesh.fan(&loop_ids);
        }
    }
}

/// Colour that makes neighbouring materials meet halfway.
fn soil_tint(mat: Mat, v: Vec3) -> Vec3 {
    let p = Vec2::new(v.x, v.z);
    let broad = 1.0 + 0.10 * fbm2(p * 0.11, 41, 3);
    match mat {
        Mat::LakeBed => {
            let depth = ((LAKE_LEVEL - v.y) / terrain::LAKE_DEPTH).clamp(0.0, 1.0);
            // Dry sand, then a wet dark line, then colder with depth.
            let shore = smoothstep(0.02, 0.10, LAKE_LEVEL + 0.12 - v.y);
            Vec3::new(1.12, 1.04, 0.90)
                .lerp(Vec3::new(0.74, 0.76, 0.72), shore)
                .lerp(Vec3::new(0.50, 0.68, 0.74), depth)
                * broad
        }
        Mat::Dirt => {
            let edge = smoothstep(0.30, 0.0, bare(p));
            Vec3::new(1.05, 1.0, 0.92).lerp(Vec3::new(0.66, 0.74, 0.46), edge) * broad
        }
        _ => {
            let edge = smoothstep(-0.30, 0.0, bare(p)).max(smoothstep(-0.16, 0.0, wet(p)));
            let sunny = Vec3::new(1.10, 1.08, 0.86).lerp(
                Vec3::new(0.82, 0.96, 0.92),
                0.5 + 0.5 * fbm2(p * 0.07, 42, 2),
            );
            sunny.lerp(Vec3::new(0.96, 0.84, 0.62), edge * 0.8) * broad
        }
    }
}

/// Point of the island outline scaled by `k`; `a` is a compass angle.
fn rim_point(a: f32, k: f32) -> Vec2 {
    let d = Vec2::from_angle(a);
    let u = d / HALF;
    let radius = 1.0 / (u.x.powi(4) + u.y.powi(4)).powf(0.25);
    CENTER + d * radius * k
}

/// Turf that rolls over the edge of the island so the grid of the collider never shows.
fn lip(canvas: &mut Canvas) {
    let steps = 300;
    let rows = [
        (0.975f32, -0.03f32),
        (0.998, -0.05),
        (1.018, -0.24),
        (1.030, -0.62),
        (1.034, -1.4),
        (1.026, -2.4),
    ];
    let mut mesh = Mesh::default();
    for i in 0..=steps {
        let a = i as f32 / steps as f32 * TAU;
        for (j, (k, drop)) in rows.into_iter().enumerate() {
            let wobble =
                1.0 + 0.012 * noise2(Vec2::from_angle(a) * 9.0, 51) * (j as f32 / 2.0).min(1.0);
            let p = rim_point(a, k * wobble);
            let y = terrain::height(p.x, p.y)
                + drop * (1.0 + 0.35 * noise2(Vec2::from_angle(a) * 14.0, 52));
            let shade = 1.0 - 0.13 * j as f32;
            mesh.vertex(
                Vec3::new(p.x, y, p.y),
                Vec3::Y,
                p,
                [shade * 1.02, shade, shade * 0.82, 1.0],
            );
        }
    }
    let n = rows.len() as u32;
    for i in 0..steps as u32 {
        for j in 0..n - 1 {
            let v = i * n + j;
            mesh.quad(v, v + n, v + n + 1, v + 1);
        }
    }
    mesh.indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    mesh.smooth_normals();
    if mesh.vertices[0].normal[1] < 0.0 {
        mesh.indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        mesh.smooth_normals();
    }
    canvas.on(Mat::Meadow).append(&mesh);
}

/// Soft mound of grass, for ledges and islets.
pub fn turf(canvas: &mut Canvas, center: Vec3, radius: f32, r: &mut Rng) {
    let mesh = canvas.on(Mat::Meadow);
    let (rings, sides) = (4, 22);
    let seed = (r.next_u64() & 0xffff) as u32;
    let base = mesh.vertices.len() as u32;
    let edge =
        |a: f32| radius * (1.0 + 0.16 * noise2(Vec2::from_angle(a) * 1.7 + seed as f32, seed));
    for i in 0..=rings {
        for k in 0..=sides {
            let a = k as f32 / sides as f32 * TAU;
            let t = i as f32 / rings as f32;
            let q = Vec2::from_angle(a) * edge(a) * (t * 0.92 + 0.08 * t * t);
            let bump = 0.10 * radius * noise2(q * 0.35, seed + 3) * (1.0 - t);
            let y = bump
                + if i == rings {
                    -0.16 * radius
                } else {
                    0.05 * radius * (1.0 - t * t)
                };
            let n = Vec3::new(q.x, radius * (1.6 - 1.1 * t), q.y).normalize();
            let s = 1.05 - 0.42 * t * t;
            mesh.vertex(
                center + Vec3::new(q.x, y, q.y),
                n,
                Vec2::new(center.x + q.x, center.z + q.y),
                [s, s, s * 0.86, 1.0],
            );
        }
    }
    let stride = sides as u32 + 1;
    for i in 0..rings as u32 {
        for k in 0..sides as u32 {
            let v = base + i * stride + k;
            mesh.quad(v, v + 1, v + 1 + stride, v + stride);
        }
    }
}

/// Crazy paving where `cover` (0..1 chance of a stone) says so, laid on the ground.
fn flags(
    canvas: &mut Canvas,
    center: Vec2,
    half: Vec2,
    size: f32,
    cover: &dyn Fn(Vec2) -> f32,
    r: &mut Rng,
) {
    let (nx, nz) = ((half.x / size).ceil() as i32, (half.y / size).ceil() as i32);
    let knot = |i: i32, k: i32| {
        let shift = if k.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
        let j = |s| crate::kit::noise::lattice(i, k, 7, s) * 0.17;
        center
            + Vec2::new(
                (i as f32 + shift + j(1)) * size * 1.15,
                (k as f32 + j(2)) * size * 0.95,
            )
    };
    for k in -nz..nz {
        for i in -nx..nx {
            let quad = [
                knot(i, k),
                knot(i + 1, k),
                knot(i + 1, k + 1),
                knot(i, k + 1),
            ];
            let mid = quad.iter().sum::<Vec2>() / 4.0;
            if r.unit() > cover(mid) {
                continue;
            }
            let outline = quad.map(|q| q + (mid - q).normalize_or_zero() * 0.035);
            let top = surface(mid.x, mid.y) + 0.028;
            let slope = quad
                .iter()
                .map(|q| (surface(q.x, q.y) - surface(mid.x, mid.y)).abs())
                .fold(0.0, f32::max);
            if slope < 0.05 {
                flagstone(canvas, &outline, top, 0.13, Vec3::new(0.98, 0.98, 0.94), r);
            }
        }
    }
}

fn paving(canvas: &mut Canvas, r: &mut Rng) {
    let worn = |p: Vec2| 0.5 + 0.5 * fbm2(p * 0.4, 61, 2);
    // Landing: what is left of the old causeway.
    flags(
        canvas,
        Vec2::new(0.0, -110.0),
        Vec2::new(3.4, 5.0),
        1.05,
        &|p| {
            smoothstep(3.3, 2.4, p.x.abs())
                * smoothstep(-115.5, -110.5, p.y)
                * (0.45 + 0.7 * worn(p))
        },
        r,
    );
    // Shrine plaza.
    let shrine = Vec2::new(0.0, -122.0);
    let plaza = |p: Vec2| (p - shrine).length();
    flags(
        canvas,
        shrine,
        Vec2::splat(8.6),
        1.05,
        &|p| {
            let d = plaza(p);
            if d < 4.3 {
                0.0
            } else {
                smoothstep(7.9, 6.3, d) * (0.55 + 0.6 * worn(p))
            }
        },
        r,
    );
    inlay_ring(canvas, shrine, (4.62, 5.02), 2.535, 1);
    // Duel ring: two broken circles of stone in the meadow.
    let duel = Vec2::new(0.0, -136.0);
    flags(
        canvas,
        duel,
        Vec2::splat(9.0),
        0.92,
        &|p| {
            let d = (p - duel).length();
            let ring = smoothstep(0.75, 0.45, (d - 7.2).abs()).max(smoothstep(2.4, 1.9, d));
            ring * (0.35 + 0.8 * worn(p))
        },
        r,
    );
    // Forecourt of the temple.
    flags(
        canvas,
        Vec2::new(0.0, -177.0),
        Vec2::new(7.0, 5.6),
        1.15,
        &|p| {
            let fade = smoothstep(6.8, 5.0, p.x.abs()) * smoothstep(-171.2, -175.0, p.y);
            if p.y < -180.9 {
                0.0
            } else {
                fade * (0.55 + 0.6 * worn(p))
            }
        },
        r,
    );
}

// --- Rock -----------------------------------------------------------------------------------

fn cliffs(canvas: &mut Canvas, r: &mut Rng) {
    // Ring of crags right under the lip.
    let mut rocks = Rocks::default();
    let count = 96;
    for i in 0..count {
        let a = (i as f32 + r.range(-0.3, 0.3)) / count as f32 * TAU;
        let p = rim_point(a, r.range(0.985, 1.015));
        let d = (p - CENTER).normalize();
        let size = r.range(1.7, 3.4);
        let half = Vec3::new(size, r.range(4.5, 10.0), size);
        let y = terrain::height(p.x, p.y) - r.range(0.45, 1.5);
        rocks.crag(
            Vec3::new(p.x - d.x * size * 0.45, y, p.y - d.y * size * 0.45),
            half,
            Vec3::new(-d.x, 0.0, -d.y) * 3.0,
            r,
        );
    }
    let extent = |a: f32| (rim_point(a, 1.0) - CENTER).length() - 2.0;
    rocks.hang(Vec3::new(CENTER.x, -4.2, CENTER.y), &extent, 40.0, 130, r);
    rocks.emit(canvas);
    for i in 0..70 {
        let a = i as f32 * 2.399;
        let p = rim_point(a, r.range(0.93, 1.02));
        let d = (p - CENTER).normalize();
        let start = Vec3::new(p.x, terrain::height(p.x, p.y) - r.range(1.0, 5.0), p.y);
        root(
            canvas,
            start,
            Vec3::new(d.x, -0.6, d.y),
            r.range(3.0, 9.0),
            r.range(0.08, 0.26),
            r,
        );
    }
    for i in 0..16 {
        let a = (i as f32 + 0.5) / 16.0 * TAU;
        let p = rim_point(a, 1.02);
        let d = (p - CENTER).normalize();
        let at = Vec3::new(p.x, terrain::height(p.x, p.y) - r.range(6.5, 11.0), p.y);
        floating_tablet(
            canvas,
            at,
            Vec3::new(d.x, 0.06, d.y),
            r.range(3.6, 5.0),
            i,
            r,
        );
    }
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let p = rim_point(a, 1.036);
        let d = (p - CENTER).normalize();
        let top = Vec3::new(p.x, terrain::height(p.x, p.y) - 0.6, p.y);
        ivy_curtain(
            canvas,
            top,
            Vec3::new(d.x, 0.0, d.y),
            r.range(1.6, 3.0),
            r.range(2.2, 6.0),
            r,
        );
    }
    // Weathered boulders on the rim. The two gateways stay clear.
    for i in 0..58 {
        let a = i as f32 / 58.0 * TAU + r.range(-0.03, 0.03);
        let p = rim_point(a, r.range(0.985, 1.02));
        let gateway = p.x.abs() < 8.5 && (p.y - CENTER.y).abs() > 30.0;
        if gateway || r.unit() < 0.25 {
            continue;
        }
        let size = r.range(0.5, 1.5);
        boulder(
            canvas,
            Vec3::new(p.x, terrain::height(p.x, p.y) - size * 0.15, p.y),
            Vec3::new(size, size * r.range(0.6, 0.95), size * 0.85),
            r,
        );
    }
}

/// Ledges outside the walkable rim that carry the big trees.
struct Ledge {
    angle: f32,
    drop: f32,
    radius: f32,
}

const LEDGES: [Ledge; 13] = [
    Ledge {
        angle: 0.12,
        drop: 0.8,
        radius: 5.2,
    },
    Ledge {
        angle: 0.98,
        drop: 1.6,
        radius: 4.6,
    },
    Ledge {
        angle: 1.22,
        drop: 1.0,
        radius: 3.6,
    },
    Ledge {
        angle: 1.92,
        drop: 1.0,
        radius: 3.8,
    },
    Ledge {
        angle: 2.20,
        drop: 1.4,
        radius: 5.0,
    },
    Ledge {
        angle: 2.62,
        drop: 0.8,
        radius: 5.4,
    },
    Ledge {
        angle: 3.05,
        drop: 1.6,
        radius: 5.0,
    },
    Ledge {
        angle: 3.50,
        drop: 0.7,
        radius: 5.6,
    },
    Ledge {
        angle: 3.92,
        drop: 1.0,
        radius: 5.0,
    },
    Ledge {
        angle: 4.32,
        drop: 1.0,
        radius: 3.6,
    },
    Ledge {
        angle: 5.10,
        drop: 1.2,
        radius: 3.6,
    },
    Ledge {
        angle: 5.42,
        drop: 0.8,
        radius: 4.8,
    },
    Ledge {
        angle: 5.88,
        drop: 1.4,
        radius: 5.0,
    },
];

impl Ledge {
    fn center(&self) -> Vec3 {
        let p = rim_point(self.angle, 1.0);
        let d = (p - CENTER).normalize();
        let q = p + d * self.radius * 0.72;
        Vec3::new(q.x, terrain::height(p.x, p.y) - self.drop, q.y)
    }
}

fn ledges(canvas: &mut Canvas, r: &mut Rng) {
    for ledge in &LEDGES {
        let c = ledge.center();
        let radius = ledge.radius;
        turf(canvas, c, radius, r);
        let extent = |_: f32| radius * 0.98;
        hanging_rock(canvas, c - Vec3::Y * 0.35, &extent, radius * 3.0, 13, r);
        for _ in 0..3 {
            let o = r.in_circle(radius * 0.8);
            let s = r.range(0.4, 1.0);
            boulder(
                canvas,
                c + Vec3::new(o.x, 0.0, o.y),
                Vec3::new(s, s * 0.7, s * 0.9),
                r,
            );
        }
    }
}

// --- Lake -----------------------------------------------------------------------------------

fn on_shore(a: f32, k: f32) -> Vec2 {
    LAKE_CENTER + Vec2::from_angle(a) * LAKE_RADII * k
}

fn lake_life(canvas: &mut Canvas, r: &mut Rng) {
    for _ in 0..70 {
        let a = r.range(0.0, TAU);
        let p = on_shore(a, r.range(0.80, 1.06));
        let s = r.range(0.12, 0.42) * if r.unit() < 0.15 { 2.0 } else { 1.0 };
        boulder(
            canvas,
            Vec3::new(p.x, terrain::height(p.x, p.y) - s * 0.15, p.y),
            Vec3::new(s, s * 0.62, s * 0.8),
            r,
        );
    }
    for _ in 0..46 {
        let p = on_shore(r.range(0.0, TAU), r.range(0.15, 0.78));
        let s = r.range(0.2, 0.9);
        boulder(
            canvas,
            Vec3::new(p.x, terrain::height(p.x, p.y) - s * 0.1, p.y),
            Vec3::new(s, s * 0.7, s * 0.9),
            r,
        );
    }
    // A drowned chapel around the relic.
    let floor = terrain::height(LAKE_CENTER.x, LAKE_CENTER.y);
    let c = Vec3::new(LAKE_CENTER.x, floor, LAKE_CENTER.y);
    for i in 0..7 {
        let a = i as f32 / 7.0 * TAU + 0.3;
        let p = c + Vec3::new(a.sin(), 0.0, a.cos()) * 4.4;
        let base = p.with_y(terrain::height(p.x, p.z) - 0.35);
        let height = [2.9, 1.2, 3.3, 0.9, 2.2, 3.0, 1.5][i];
        column(
            canvas,
            base,
            ColumnSpec {
                radius: 0.34,
                height,
                whole: false,
                band: i as u32 % 4,
                remote: false,
            },
            r,
        );
    }
    for _ in 0..16 {
        let o = r.in_circle(4.8);
        let p = Vec3::new(c.x + o.x, 0.0, c.z + o.y);
        if o.length() > 1.4 {
            debris(
                canvas,
                p.with_y(terrain::height(p.x, p.z) + 0.05),
                r.range(0.4, 0.9),
                r,
            );
        }
    }
    let top = [
        (1.25, -0.35),
        (1.25, 0.0),
        (1.12, 0.05),
        (1.12, 0.12),
        (0.02, 0.13),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    crate::kit::lathe(
        canvas.on(Mat::Sculpted),
        at(c),
        &top,
        28,
        crate::kit::RowUv::World,
        |_, _| 1.0,
        |_| [0.86, 0.94, 0.94, 1.0],
    );
    let up = Mat4::from_cols(
        Vec3::X.extend(0.0),
        Vec3::NEG_Z.extend(0.0),
        Vec3::Y.extend(0.0),
        (c + Vec3::Y * 0.14).extend(1.0),
    );
    stroke(
        canvas.on(Mat::Aether),
        up,
        &circle(Vec2::ZERO, 0.92, 40),
        0.05,
        true,
    );
    rune(canvas.on(Mat::Aether), up, 1.2, 0);
    for i in 0..5 {
        let a = i as f32 * 1.3;
        let p = c + Vec3::new(a.sin(), 0.0, a.cos()) * r.range(2.0, 3.2);
        let h = r.range(0.5, 1.1);
        crystal(
            canvas,
            p.with_y(terrain::height(p.x, p.z)),
            Vec3::new(r.range(-0.3, 0.3), 1.0, r.range(-0.3, 0.3)),
            h,
            h * 0.15,
            r,
        );
    }
}

// --- Instanced plants -----------------------------------------------------------------------

pub type Grove = (&'static str, Canvas, Vec<Mat4>);

fn stand(p: Vec3, yaw: f32, scale: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(Vec3::splat(scale), Quat::from_rotation_y(yaw), p)
}

/// Trees, shrubs and water plants with their placements.
pub fn plants() -> Vec<Grove> {
    let r = &mut Rng::new(0x6A2D);
    let blossom = [
        TreeSpec {
            species: Species::Blossom,
            height: 7.6,
            crown: 3.7,
            trunk: 0.34,
            lean: Vec3::new(0.9, 0.0, 0.3),
            clear: 3.2,
        },
        TreeSpec {
            species: Species::Blossom,
            height: 10.0,
            crown: 4.8,
            trunk: 0.46,
            lean: Vec3::new(-0.8, 0.0, 0.8),
            clear: 3.6,
        },
    ];
    let green = [
        TreeSpec {
            species: Species::Broadleaf,
            height: 10.5,
            crown: 4.8,
            trunk: 0.48,
            lean: Vec3::new(0.7, 0.0, -0.4),
            clear: 3.6,
        },
        TreeSpec {
            species: Species::Broadleaf,
            height: 8.0,
            crown: 3.8,
            trunk: 0.38,
            lean: Vec3::new(-0.5, 0.0, 0.5),
            clear: 2.8,
        },
        TreeSpec {
            species: Species::Poplar,
            height: 13.5,
            crown: 1.7,
            trunk: 0.30,
            lean: Vec3::new(0.3, 0.0, 0.2),
            clear: 1.8,
        },
    ];
    let mut near: Vec<Vec<Mat4>> = vec![Vec::new(); 5];
    // Offset the trunks tangentially so both root flares can be seen beside
    // the broken columns, without crossing the paved approach to the altar.
    for (angle, yaw) in [(1.3f32, 2.4f32), (3.7, 5.6)] {
        let radial = Vec2::new(angle.sin(), angle.cos());
        let p = Vec2::new(0.0, -122.0) + radial * 7.1 - radial.perp() * 1.24;
        near[0].push(stand(
            Vec3::new(p.x, terrain::height(p.x, p.y), p.y),
            yaw,
            1.0,
        ));
    }
    for (i, ledge) in LEDGES.iter().enumerate() {
        let c = ledge.center() + Vec3::Y * 0.05;
        // Blossoms line the shrine half of the garden, greens the temple half.
        let shrine_side = c.z > -138.0;
        let first = if shrine_side {
            [1, 0][i % 2]
        } else {
            [2, 3][i % 2]
        };
        near[first].push(stand(c, r.range(0.0, TAU), r.range(0.92, 1.12)));
        let o = Vec2::from_angle(ledge.angle + PI * 0.5) * ledge.radius * 0.62;
        let second = if i % 3 == 0 {
            4
        } else if shrine_side {
            0
        } else {
            3
        };
        near[second].push(stand(
            c + Vec3::new(o.x, -0.15, o.y),
            r.range(0.0, TAU),
            r.range(0.75, 0.95),
        ));
        if i % 2 == 0 {
            near[4].push(stand(
                c + Vec3::new(-o.x, -0.2, -o.y),
                r.range(0.0, TAU),
                r.range(0.7, 0.95),
            ));
        }
    }
    // Crown of the waterfall cliff.
    for (x, z, kind, scale) in [
        (34.4f32, -134.6f32, 2usize, 0.85f32),
        (35.0, -139.0, 1, 0.75),
        (34.0, -146.0, 3, 0.9),
        (35.2, -150.2, 4, 0.8),
        (33.4, -150.0, 0, 0.8),
    ] {
        near[kind].push(stand(Vec3::new(x, 14.45, z), r.range(0.0, TAU), scale));
    }
    // Trees that own the wrecked flanks of the causeway.
    for (x, y, z, kind, scale) in [
        (-16.4f32, 0.4f32, -89.0f32, 1usize, 0.62f32),
        (17.4, -2.1, -99.8, 2, 0.62),
        (-16.8, 3.4, -296.8, 3, 0.75),
        (19.0, 1.4, -306.4, 2, 0.70),
        (-12.6, 0.6, -197.4, 3, 0.9),
        (12.4, 0.6, -197.6, 2, 0.8),
        // Blossoms that lean into the last view.
        (-12.6, 8.55, -351.0, 0, 0.92),
        (15.4, 6.35, -358.5, 1, 0.78),
    ] {
        near[kind].push(stand(Vec3::new(x, y, z), r.range(0.0, TAU), scale));
    }
    // Keep the middle of both new walks clear, including trees on the old ledges below.
    for grove in &mut near {
        grove.retain(|m| {
            let p = m.w_axis;
            !(p.x < -7. && (-129.0..-118.).contains(&p.z)
                || p.x < -16. && (-146.0..-135.).contains(&p.z))
        });
    }
    for (kind, base, scale) in slm_level::court_trees() {
        near[kind].push(stand(base, r.range(0., TAU), scale));
    }
    let mut groves: Vec<Grove> = Vec::new();
    let names = [
        "tree_blossom_a",
        "tree_blossom_b",
        "tree_green_a",
        "tree_green_b",
        "tree_poplar",
    ];
    let specs = [blossom[0], blossom[1], green[0], green[1], green[2]];
    let canvases: Vec<Canvas> = specs
        .par_iter()
        .enumerate()
        .map(|(i, s)| tree(*s, 0x33 + i as u64 * 7))
        .collect();
    for ((name, canvas), places) in names.into_iter().zip(canvases).zip(near) {
        groves.push((name, canvas, places));
    }

    // Shrubs: rims, wall feet and lake columns.
    let mut shrubs: [Vec<Mat4>; 3] = Default::default();
    let mut put = |x: f32, z: f32, r: &mut Rng| {
        let kind = if z > -140.0 && r.unit() < 0.5 {
            1
        } else if r.unit() < 0.3 {
            2
        } else {
            0
        };
        shrubs[kind].push(stand(
            Vec3::new(x, surface(x, z) - 0.05, z),
            r.range(0.0, TAU),
            r.range(0.7, 1.25),
        ));
    };
    for i in 0..110 {
        let a = i as f32 / 110.0 * TAU;
        let p = rim_point(a, r.range(0.90, 0.985));
        let clear = p.x.abs() < 7.5 && (p.y - CENTER.y).abs() > 28.0;
        if !clear && wet(p) < -0.3 && noise2(p * 0.16, 71) > -0.25 {
            put(p.x, p.y, r);
        }
    }
    for (x, z) in [
        (-9.2f32, -181.2f32),
        (-13.4, -181.0),
        (-15.8, -180.6),
        (9.4, -181.1),
        (12.6, -181.0),
        (15.6, -180.7),
        (-14.8, -121.0),
        (13.0, -118.0),
    ] {
        put(x, z, r);
    }
    groves.push(("bush_green", bush(1.5, false, 5), shrubs[0].clone()));
    groves.push(("bush_blossom", bush(1.4, true, 6), shrubs[1].clone()));
    groves.push((
        "fern",
        tuft(1, 1.2, 0.75, 5, 7),
        shrubs[2].iter().flat_map(|m| ferns_around(*m)).collect(),
    ));

    let mut reeds = Vec::new();
    for _ in 0..420 {
        let a = r.range(0.0, TAU);
        // Clumps; the bank facing the path stays open to show the water.
        if noise2(Vec2::from_angle(a) * 3.2, 81) < -0.05 || (a.cos() < -0.80) {
            continue;
        }
        let p = on_shore(a, r.range(0.93, 1.035));
        reeds.push(stand(
            Vec3::new(p.x, terrain::height(p.x, p.y) - 0.06, p.y),
            r.range(0.0, TAU),
            r.range(0.75, 1.2),
        ));
    }
    groves.push(("reeds", tuft(0, 0.8, 1.5, 3, 8), reeds));
    let mut kelp = Vec::new();
    for _ in 0..90 {
        let p = on_shore(r.range(0.0, TAU), r.range(0.25, 0.80));
        if noise2(p * 0.4, 83) > 0.0 {
            kelp.push(stand(
                Vec3::new(p.x, terrain::height(p.x, p.y) - 0.05, p.y),
                r.range(0.0, TAU),
                r.range(0.8, 1.5),
            ));
        }
    }
    groves.push(("water_weed", tuft(1, 1.0, 1.1, 4, 9), kelp));
    let mut pads = Vec::new();
    for _ in 0..150 {
        let a = r.range(0.0, TAU);
        let p = on_shore(a, r.range(0.62, 0.93));
        if noise2(p * 0.26, 82) > 0.08 && p.x < 28.0 {
            pads.push(stand(
                Vec3::new(p.x, LAKE_LEVEL, p.y),
                r.range(0.0, TAU),
                r.range(0.7, 1.2),
            ));
        }
    }
    groves.push(("lilies", lilies(1.0, 9), pads));
    let crowns = [
        ("young_fern", understory(0xf00, 2, 6, 0)),
        ("rock_fern", understory(0xf01, 5, 7, 0)),
        ("wildflowers", understory(0xf02, 2, 9, 3)),
    ];
    for ((name, canvas), places) in crowns.into_iter().zip(understory_sites()) {
        groves.push((name, canvas, places));
    }
    groves
}

/// Pockets of vegetation where debris traps soil. Each structure draws from
/// its own stream, so moving a column never reshuffles the rest of the garden.
fn understory_sites() -> [Vec<Mat4>; 3] {
    let mut sites: [Vec<Mat4>; 3] = Default::default();
    let floors: Vec<_> = layout()
        .solids
        .iter()
        .filter(|s| matches!(s.look, Look::Floor | Look::RoundFloor))
        .collect();
    let mut plant = |p: Vec2, scale: f32, r: &mut Rng| {
        let (x, z) = (p.x, p.y);
        // Avoid the exposed rim, the wet shore and the centre of the footpath.
        let ground = floors.iter().find(|s| clearance(s, p) < -0.12);
        let h = if let Some(s) = ground {
            s.top()
        } else if terrain::rim(x, z) < 0.94
            && terrain::path(x, z) < 0.6
            && wet(p) < 0.0
            && bare(p) < 0.12
        {
            surface(x, z)
        } else {
            return;
        };
        let flowers = 0.34 + 0.31 * fbm2(p * 0.22, 610, 2);
        let kind = if scale < 0.76 {
            0
        } else if r.unit() < flowers {
            2
        } else {
            1
        };
        sites[kind].push(stand(Vec3::new(x, h - 0.04, z), r.range(0.0, TAU), scale));
    };
    for s in &layout().solids {
        let c = Vec2::new(s.position.x, s.position.z);
        let r = &mut Rng::new(seed_at(s.position, 609));
        match (s.look, s.shape) {
            (Look::Column, Shape::Cylinder(radius, _)) if s.name != "altar_crystal" => {
                // A mature crown sheltered by the plinth, then smaller offsets
                // around it. Keep the growth close to the collision cylinder.
                let start = r.range(0.0, TAU);
                let count = if s.name == "cloister_column" { 4 } else { 6 };
                for i in 0..count {
                    let d = Vec2::from_angle(start + i as f32 * 2.39996);
                    let p = c + d * (radius + r.range(0.06, 0.32));
                    let scale = if i < 2 {
                        r.range(0.93, 1.31)
                    } else {
                        r.range(0.50, 0.75)
                    };
                    plant(p, scale, r);
                }
            }
            (Look::Wall | Look::Railing, Shape::Box(h))
                if s.position.z > -231.0 && s.name != "south_quarter" =>
            {
                let (length, depth, axis) = if h.x >= h.z {
                    (2.0 * h.x, h.z, Vec3::X)
                } else {
                    (2.0 * h.z, h.x, Vec3::Z)
                };
                let axis = s.rotation * axis;
                let along = Vec2::new(axis.x, axis.z);
                for side in [-1.0, 1.0] {
                    // Uneven drifts run along the foot of the wall. Wider gaps
                    // on dry, open railings leave the balusters visible.
                    let mut t = r.range(0.1, 1.0);
                    while t < length {
                        let reach = depth + r.range(0.12, 0.37);
                        let p = c + along * (t - 0.5 * length) + along.perp() * reach * side;
                        let wetness = smoothstep(-0.55, 0.60, fbm2(p * 0.32, 611, 2));
                        plant(p, 0.43 + 0.87 * wetness, r);
                        if wetness > 0.54 {
                            let q = p + along * r.range(0.32, 0.62);
                            plant(q, r.range(0.46, 0.78), r);
                        }
                        let spacing = match s.name {
                            "cloister_rail" => 4.2,
                            _ if s.look == Look::Wall => 2.1,
                            _ => 3.3,
                        };
                        t += spacing * r.range(0.8, 1.6) - wetness * 0.82;
                    }
                }
            }
            (Look::Floor, Shape::Box(h)) if matches!(s.name, "slab_slide" | "slab_climb") => {
                // The joint along the coping catches seeds. Keep both ends of
                // the jump, the wall-run glyphs and the centre of the slide bare.
                for side in [-1.0, 1.0] {
                    let mut z = c.y - h.z + r.range(1.6, 3.0);
                    while z < c.y + h.z - 1.2 {
                        let x = c.x + side * (h.x - 0.62);
                        plant(Vec2::new(x, z), r.range(0.64, 0.93), r);
                        plant(Vec2::new(x, z - 0.33), r.range(0.44, 0.65), r);
                        z += r.range(2.4, 4.8);
                    }
                }
            }
            _ => {}
        }
    }

    // From the landing to the temple, flowering clumps follow the edge of the
    // dirt track. Leave the altar, sparring ring and drilling site clear.
    let r = &mut Rng::new(0x611);
    for side in [-1.0, 1.0] {
        for i in 0..55 {
            let z = -108.0 - i as f32 * 1.25 + r.range(-0.5, 0.5);
            if (-141.0..-116.0).contains(&z) || (-170.0..-158.0).contains(&z) {
                continue;
            }
            let p = Vec2::new(terrain::path_center(z) + r.range(2.3, 3.9) * side, z);
            for _ in 0..3 {
                plant(p + r.in_circle(0.67), r.range(0.74, 1.32), r);
            }
        }
    }
    sites
}

fn ferns_around(m: Mat4) -> impl Iterator<Item = Mat4> {
    (0..2).map(move |i| {
        let q = m * at_yaw(Vec3::new(0.55 * i as f32, 0.0, 0.2), i as f32 * 1.9);
        let p = q.w_axis.truncate();
        let ground = if terrain::inside(p.x, p.z) {
            surface(p.x, p.z)
        } else {
            p.y
        };
        at(Vec3::Y * (ground - p.y)) * q
    })
}

pub fn build() -> Canvas {
    let mut canvas = Canvas::default();
    let r = &mut Rng::new(0x6A2E);
    ground(&mut canvas);
    lip(&mut canvas);
    paving(&mut canvas, r);
    ledges(&mut canvas, r);
    lake_life(&mut canvas, r);
    cloister(&mut canvas, r);
    canvas
}

/// Inlaid courts, the twin shrine and a trail of gilt feathers at the turns.
fn cloister(canvas: &mut Canvas, r: &mut Rng) {
    for (x, y, z, radius) in [
        (0., 0., 46., 8.),
        (0., 0., 4., 9.),
        (-63., 3., -141.5, 8.5),
        (-107., 3., -141.5, 9.),
        (-146., 3., -160., 5.2),
        (-89., 3., -180., 12.),
    ] {
        let c = Vec2::new(x, z);
        inlay_ring(canvas, c, (radius, radius + 0.48), y + 0.024, 1);
        inlay_ring(canvas, c, (radius - 0.42, radius - 0.26), y + 0.024, 0);
    }
    let center = Vec3::new(-146., 3.3, -160.);
    for side in [-1., 1.] {
        let p = center + Vec3::new(2.28 * side, 0., -0.72);
        for (dx, dz, h) in [(0., 0., 2.7), (-0.48, 0.2, 1.28), (0.36, 0.35, 1.65)] {
            crystal(
                canvas,
                p + Vec3::new(dx * side, 0., dz),
                Vec3::new(dx * side * 0.55, 1., 0.),
                h,
                h * 0.14,
                r,
            );
        }
    }
    let halo = at(center + Vec3::new(0., 2.24, -1.45)) * Mat4::from_rotation_x(PI / 2.);
    for (radius, thickness, mat) in [
        (2.51, 0.075, Mat::Gold),
        (2.34, 0.028, Mat::Aether),
        (2.88, 0.042, Mat::Gold),
    ] {
        crate::ornament::hoop(canvas.on(mat), halo, radius, Vec2::splat(thickness), 80);
    }
    for (x, z, dir) in [
        (-8.5, -123.5, Vec3::NEG_X),
        (-15., -123.5, Vec3::NEG_X),
        (-63., -124., Vec3::NEG_Z),
        (-74., -141.5, Vec3::NEG_X),
        (-119., -141.5, Vec3::NEG_X),
        (-146., -141.5, Vec3::NEG_Z),
        (-146., -179.5, Vec3::X),
        (-69., -180., Vec3::X),
        (-44., -180., Vec3::Z),
        (-44., -141., Vec3::X),
    ] {
        let p = Vec3::new(x, 3.035, z);
        let frame = Mat4::from_cols(
            dir.cross(Vec3::Y).extend(0.),
            dir.extend(0.),
            Vec3::Y.extend(0.),
            p.extend(1.),
        );
        for i in 0..3 {
            let y = i as f32 * 0.72;
            let mat = if i == 1 { Mat::Aether } else { Mat::Gold };
            stroke(
                canvas.on(mat),
                frame,
                &[
                    Vec2::new(-0.86, y),
                    Vec2::new(0., y + 0.56),
                    Vec2::new(0.86, y),
                ],
                0.105,
                false,
            );
        }
    }
}

/// Separate from [`build`] only so both can run in parallel.
pub fn build_rock() -> Canvas {
    let mut canvas = Canvas::default();
    cliffs(&mut canvas, &mut Rng::new(0x6A2F));
    canvas
}

// --- Grass ----------------------------------------------------------------------------------

/// Horizontal distance from `p` to the footprint of a solid; negative inside.
fn clearance(solid: &Solid, p: Vec2) -> f32 {
    let local = solid.rotation.inverse() * (Vec3::new(p.x, solid.position.y, p.y) - solid.position);
    match solid.shape {
        Shape::Cylinder(radius, _) => Vec2::new(local.x, local.z).length() - radius,
        Shape::Box(h) => {
            let d = Vec2::new(local.x.abs() - h.x, local.z.abs() - h.z);
            d.max(Vec2::ZERO).length() + d.max_element().min(0.0)
        }
    }
}

/// Share of the paved plazas where grass still grows between the stones.
fn paved(p: Vec2) -> f32 {
    let disc = |x: f32, z: f32, inner: f32, outer: f32| {
        smoothstep(outer, inner, (p - Vec2::new(x, z)).length())
    };
    let shrine = disc(0.0, -122.0, 6.6, 8.2);
    let court = smoothstep(6.6, 5.2, p.x.abs()) * smoothstep(-171.5, -174.5, p.y);
    let strip = smoothstep(3.2, 2.2, p.x.abs()) * smoothstep(-115.0, -111.0, p.y);
    let ring = smoothstep(
        0.9,
        0.5,
        ((p - Vec2::new(0.0, -136.0)).length() - 7.2).abs(),
    ) * 0.8;
    shrine.max(court).max(strip).max(ring)
}

pub fn grass() -> Vec<GrassBlade> {
    let l = layout();
    let solids: Vec<&Solid> = l
        .solids
        .iter()
        .filter(|s| s.position.z < -104.0 && s.position.z > -186.0 && s.look != Look::RockCliff)
        .collect();
    let step = 0.112;
    let (nx, nz) = (
        (2.0 * HALF.x / step) as usize,
        (2.0 * HALF.y / step) as usize,
    );
    (0..nz)
        .into_par_iter()
        .flat_map_iter(|k| {
            let mut r = Rng::new(0x9_0000 + k as u64);
            let mut row = Vec::new();
            for i in 0..nx {
                let p = CENTER - HALF + Vec2::new(i as f32 + r.unit(), k as f32 + r.unit()) * step;
                let (dice, seed, size) = (r.unit(), r.unit(), r.unit());
                let (yaw, bloom) = (r.range(0.0, TAU), r.unit());
                if terrain::rim(p.x, p.y) > 0.995 {
                    continue;
                }
                let water = wet(p);
                if water > -0.03 {
                    continue;
                }
                let cover = l
                    .tall_grass
                    .iter()
                    .map(|t| t.cover(p.x, p.y))
                    .fold(-1.0, f32::max)
                    + 0.11 * fbm2(p * 0.8, 91, 2);
                let soil = bare(p);
                let mut density = 0.92 + 0.35 * fbm2(p * 0.25, 92, 2);
                density *= smoothstep(0.18, -0.22, soil);
                density *= smoothstep(-0.03, -0.20, water);
                density *= 1.0 - 0.90 * paved(p);
                let tall = cover > 0.02;
                if tall {
                    density = density.max(0.95);
                }
                if dice > density {
                    continue;
                }
                let near = solids
                    .iter()
                    .map(|s| clearance(s, p))
                    .fold(f32::MAX, f32::min);
                if near < 0.03 {
                    continue;
                }
                // Longer in hollows and against walls, cropped along the path.
                let lush = 0.5 + 0.5 * fbm2(p * 0.17, 93, 3);
                let mut height = 0.22 + 0.20 * lush + 0.06 * size;
                height *= 0.55 + 0.45 * smoothstep(0.05, -0.55, soil);
                height *= 1.0 + 0.45 * smoothstep(0.7, 0.1, near);
                height *= 1.0 - 0.45 * paved(p);
                if tall {
                    let rise = smoothstep(0.02, 0.16, cover);
                    height = height.max(0.45 + (0.68 + 0.36 * size) * rise);
                }
                let drift = fbm2(p * 0.23 + 7.0, 94, 2);
                let flower = if !tall && bloom < 0.16 * smoothstep(0.16, 0.42, drift) {
                    1.0
                } else {
                    0.0
                };
                row.push(GrassBlade {
                    position: [p.x, surface(p.x, p.y) - 0.01, p.y],
                    height,
                    yaw,
                    seed,
                    tall: if tall && height > 0.9 { 1.0 } else { 0.0 },
                    flower,
                });
            }
            row
        })
        .chain(ruin_grass().into_par_iter())
        .collect()
}

/// Tufts in the joints of the ruined floors, thicker towards the edges. Never tall.
fn ruin_grass() -> Vec<GrassBlade> {
    let mut out = Vec::new();
    let mut r = Rng::new(0x9A11);
    for solid in &layout().solids {
        if solid.name == "south_quarter" {
            continue;
        }
        let (half, round) = match (solid.look, solid.shape) {
            (Look::Floor, Shape::Box(h)) => (Vec2::new(h.x, h.z), false),
            (Look::RoundFloor, Shape::Cylinder(radius, _)) => (Vec2::splat(radius), true),
            _ => continue,
        };
        let sheltered = matches!(solid.name, "soren_balcony" | "exit_passage" | "hall_floor");
        let amount = if sheltered { 0.35 } else { 1.0 };
        let tufts = (half.x * half.y * 2.6 * amount) as usize;
        let c = Vec2::new(solid.position.x, solid.position.z);
        for _ in 0..tufts {
            let o = Vec2::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0));
            let edge = if round {
                o.length()
            } else {
                o.abs().max_element()
            };
            let mut p = c + o * half * 0.985;
            let moisture = fbm2(p * 0.5, 95, 2);
            if edge > 0.99 || r.unit() > 0.08 + 0.92 * edge.powi(5) || moisture < -0.12 {
                continue;
            }
            // Edges hold water. Follow the stone coping instead of drawing
            // identical circular tufts in the middle of the paving.
            let margin = half - (p - c).abs();
            let beside = !round && margin.min_element() < 1.25;
            let axis = if margin.x < margin.y {
                Vec2::X
            } else {
                Vec2::Y
            };
            if beside {
                p += axis * o.signum() * (margin.min_element() - 0.62);
            }
            let growth = smoothstep(-0.12, 0.60, moisture) * edge;
            let count = r.range(5.0, 13.0) + if beside { 10.0 * growth } else { 0.0 };
            for _ in 0..count as usize {
                let d = r.in_circle(1.0);
                let q = if beside {
                    p + axis * d.x * 0.066 + axis.perp() * d.y * (0.24 + 0.34 * growth)
                } else {
                    p + d * (0.10 + 0.12 * growth)
                };
                let fits = if round {
                    (q - c).length() < half.x
                } else {
                    (q - c).abs().cmplt(half).all()
                };
                if fits {
                    out.push(GrassBlade {
                        position: [q.x, solid.top() - 0.04, q.y],
                        height: r.range(0.13, 0.25) * (1.06 + 0.8 * growth - 0.40 * d.length()),
                        yaw: r.range(0.0, TAU),
                        seed: r.unit(),
                        tall: 0.0,
                        flower: if r.unit() < 0.05 { 1.0 } else { 0.0 },
                    });
                }
            }
        }
    }
    // Overgrown islets and ledges beside the route.
    let mounds: Vec<(Vec3, f32)> = LEDGES
        .iter()
        .map(|l| (l.center(), l.radius))
        .chain([
            (Vec3::new(-15.5, 0.6, -90.0), 4.4),
            (Vec3::new(16.5, -1.9, -99.0), 5.2),
            (Vec3::new(-16.0, 3.6, -296.0), 5.0),
            (Vec3::new(18.0, 1.6, -306.0), 5.6),
        ])
        .collect();
    for (c, radius) in mounds {
        for _ in 0..(radius * radius * 26.0) as usize {
            let o = r.in_circle(radius * 0.86);
            let t = o.length() / radius;
            out.push(GrassBlade {
                position: [
                    c.x + o.x,
                    c.y + 0.05 * radius * (1.0 - t * t) - 0.10,
                    c.z + o.y,
                ],
                height: r.range(0.30, 0.55),
                yaw: r.range(0.0, TAU),
                seed: r.unit(),
                tall: 0.0,
                flower: if r.unit() < 0.04 { 1.0 } else { 0.0 },
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_matches_the_collision_mesh() {
        let (points, triangles) = terrain::mesh();
        for t in triangles.iter().step_by(37) {
            let c = t.iter().map(|i| points[*i as usize]).sum::<Vec3>() / 3.0;
            assert!((surface(c.x, c.z) - c.y).abs() < 1e-3, "{c}");
        }
    }

    #[test]
    fn understory_takes_root_on_dry_ground_and_leaves_the_route_open() {
        let sites = understory_sites();
        assert_eq!(sites, understory_sites());
        for kinds in sites {
            assert!(!kinds.is_empty());
            for m in kinds {
                let root = m.w_axis.truncate();
                let p = Vec2::new(root.x, root.z);
                assert!(m.is_finite() && m.determinant() > 0.0);
                if (-76.0..=98.0).contains(&p.y) {
                    assert!(p.x.abs() > 1.5, "plant in the main aisle at {root}");
                }
                let on_stone = layout().solids.iter().any(|s| {
                    matches!(s.look, Look::Floor | Look::RoundFloor)
                        && clearance(s, p) < 0.0
                        && (s.top() - root.y - 0.04).abs() < 0.001
                });
                if !on_stone {
                    assert!(terrain::inside(p.x, p.y) && wet(p) < 0.0);
                    assert!(terrain::path(p.x, p.y) < 0.6);
                    assert!((surface(p.x, p.y) - root.y - 0.04).abs() < 0.001);
                }
            }
        }
    }

    #[test]
    fn grass_respects_path_water_and_stealth_patches() {
        let blades = grass();
        assert!(
            (230_000..420_000).contains(&blades.len()),
            "{}",
            blades.len()
        );
        let l = layout();
        let mut tall = 0;
        for b in &blades {
            let (x, y, z) = (b.position[0], b.position[1], b.position[2]);
            assert!(b.height > 0.05 && b.height < 1.6 && y.is_finite());
            if b.tall > 0.5 {
                tall += 1;
                assert!(
                    l.tall_grass.iter().any(|t| t.cover(x, z) > -0.12),
                    "tall grass at {x} {z}"
                );
            } else if terrain::inside(x, z) && y > 1.0 && z < -107.0 && z > -181.0 {
                assert!(terrain::lake(x, z) < 0.05);
                assert!(b.height < 1.15);
            }
        }
        assert!(tall > 20_000, "{tall}");
        let core = blades
            .iter()
            .filter(|b| {
                b.position[2] < -126.0
                    && b.position[2] > -130.0
                    && (b.position[0] - terrain::path_center(b.position[2])).abs() < 0.8
            })
            .count();
        assert!(core < 300, "{core} blades on the path");
    }
}
