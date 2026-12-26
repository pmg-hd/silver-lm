//! Procedural test scene: spheres of every shading model, columns, walls and floating islands.

use std::f32::consts::{PI, TAU};

use slm_core::glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::material::{Mapping, Material, Shading, Surface};
use slm_core::math::Rng;
use slm_core::mesh::{MeshPart, ModelData, Vertex};
use slm_core::scene::StaticScene;

pub const FIGURE_SPOT: Vec3 = Vec3::new(5.5, 0.0, -3.0);

type Part = MeshPart<Vertex>;

pub fn part(material: Material) -> Part {
    Part {
        vertices: Vec::new(),
        indices: Vec::new(),
        material,
    }
}

/// Appends a grid of `(columns + 1) * (rows + 1)` vertices given by `f(u, v)`.
pub fn grid(out: &mut Part, columns: u32, rows: u32, f: impl Fn(f32, f32) -> Vertex) {
    let base = out.vertices.len() as u32;
    for r in 0..=rows {
        for c in 0..=columns {
            out.vertices
                .push(f(c as f32 / columns as f32, r as f32 / rows as f32));
        }
    }
    for r in 0..rows {
        for c in 0..columns {
            let a = base + r * (columns + 1) + c;
            let b = a + columns + 1;
            out.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
}

pub fn sphere(out: &mut Part, center: Vec3, radius: f32) {
    grid(out, 48, 24, |u, v| {
        let (theta, phi) = (u * TAU, v * PI);
        let n = Vec3::new(theta.sin() * phi.sin(), phi.cos(), theta.cos() * phi.sin());
        Vertex::new(center + n * radius, n, Vec2::new(u * 2.0, v))
    });
}

pub fn cuboid(out: &mut Part, center: Vec3, half: Vec3) {
    for (n, u) in [
        (Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_X, Vec3::Z),
        (Vec3::Y, Vec3::X),
        (Vec3::NEG_Y, Vec3::X),
        (Vec3::Z, Vec3::X),
        (Vec3::NEG_Z, Vec3::NEG_X),
    ] {
        let v = n.cross(u);
        grid(out, 1, 1, |s, t| {
            let p = n + u * (s * 2.0 - 1.0) - v * (t * 2.0 - 1.0);
            let size = Vec2::new((u * half).length() * 2.0, (v * half).length() * 2.0);
            Vertex::new(center + p * half, n, Vec2::new(s, t) * size)
        });
    }
}

/// Lathe around Y from a `(radius, height)` profile listed from top to bottom.
fn lathe(out: &mut Part, profile: &[Vec2], flutes: f32) {
    let rows = profile.len() as u32 - 1;
    grid(out, 64, rows, |u, v| {
        let i = ((v * rows as f32).round() as usize).min(rows as usize);
        let (p, before, after) = (
            profile[i],
            profile[i.saturating_sub(1)],
            profile[(i + 1).min(rows as usize)],
        );
        let slope = (after - before).normalize_or(Vec2::NEG_Y);
        let a = u * TAU;
        let dent = 1.0 - 0.05 * flutes * (0.5 + 0.5 * (a * 16.0).cos()).powi(3);
        let radial = Vec3::new(a.sin(), 0.0, a.cos());
        let n = (radial * -slope.y + Vec3::Y * slope.x).normalize();
        let shade = if flutes > 0.0 {
            0.55 + 0.45 * ((dent - 0.95) * 20.0)
        } else {
            1.0
        };
        let mut vertex = Vertex::new(
            radial * p.x * dent + Vec3::Y * p.y,
            n,
            Vec2::new(u * TAU * p.x, -p.y),
        );
        vertex.color[3] = shade;
        vertex
    });
}

fn stone(surface: Surface, mapping: Mapping, repeat: f32, weathering: f32) -> Material {
    Material {
        surface: Some((surface, mapping, repeat)),
        weathering,
        ..Default::default()
    }
}

/// Colours are written as artists pick them (sRGB); materials are linear.
pub fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn painted(shading: Shading, color: [f32; 3], metallic: f32, roughness: f32) -> Material {
    let [r, g, b] = color.map(linear);
    Material {
        shading,
        base_color: [r, g, b, 1.0],
        metallic,
        roughness,
        ..Default::default()
    }
}

const SILVER: [f32; 3] = [0.90, 0.92, 0.95];
const GOLD: [f32; 3] = [0.98, 0.80, 0.46];

/// Torus knot in polished silver with a gold twin: the hardest case for metal shading.
pub fn knot() -> ModelData {
    let tube = |out: &mut Part, radius: f32, phase: f32| {
        let curve = |t: f32| {
            let r = 0.30 + 0.11 * (3.0 * t + phase).cos();
            Vec3::new(
                (2.0 * t).cos() * r,
                0.13 * (3.0 * t + phase).sin(),
                (2.0 * t).sin() * r,
            )
        };
        grid(out, 220, 14, |u, v| {
            let t = u * TAU;
            let tangent = (curve(t + 0.01) - curve(t - 0.01)).normalize();
            let side = tangent.cross(Vec3::Y).normalize();
            let up = side.cross(tangent);
            let a = v * TAU;
            let n = side * a.cos() - up * a.sin();
            Vertex::new(curve(t) + n * radius, n, Vec2::new(u * 12.0, v))
        });
    };
    let mut silver = part(painted(Shading::Metal, SILVER, 1.0, 0.22));
    let mut gold = part(painted(Shading::Metal, GOLD, 1.0, 0.28));
    tube(&mut silver, 0.062, 0.0);
    tube(&mut gold, 0.022, 0.9);
    ModelData {
        name: "knot".into(),
        parts: vec![silver, gold],
    }
}

fn material_row() -> ModelData {
    let mut parts = Vec::new();
    let mut ball = |x: f32, z: f32, radius: f32, material: Material| {
        let mut p = part(material);
        sphere(&mut p, Vec3::new(x, radius, z), radius);
        parts.push(p);
    };
    ball(
        -2.7,
        0.0,
        0.42,
        painted(Shading::Skin, [0.99, 0.85, 0.78], 0.0, 0.6),
    );
    ball(
        -1.8,
        0.0,
        0.42,
        painted(Shading::Cloth, [0.20, 0.42, 0.82], 0.0, 0.8),
    );
    ball(
        -0.9,
        0.0,
        0.42,
        painted(Shading::Hair, [0.80, 0.80, 0.90], 0.0, 0.5),
    );
    ball(0.0, 0.0, 0.42, painted(Shading::Metal, SILVER, 1.0, 0.16));
    ball(0.9, 0.0, 0.42, painted(Shading::Metal, SILVER, 1.0, 0.42));
    ball(1.8, 0.0, 0.42, painted(Shading::Metal, GOLD, 1.0, 0.26));
    ball(
        2.7,
        0.0,
        0.42,
        stone(Surface::LimestoneFine, Mapping::Triplanar, 1.6, 0.0),
    );
    ball(
        -2.2,
        1.1,
        0.24,
        painted(Shading::Cloth, [0.16, 0.16, 0.20], 0.0, 0.8),
    );
    ball(
        -1.1,
        1.1,
        0.24,
        stone(Surface::SyndicatePlate, Mapping::Triplanar, 1.0, 0.0),
    );
    ball(
        1.1,
        1.1,
        0.24,
        Material {
            shading: Shading::Emissive,
            emissive: [0.5, 1.9, 3.4],
            ..Default::default()
        },
    );

    // Octahedral crystals.
    let mut crystal = part(Material {
        shading: Shading::Crystal,
        base_color: [0.20, 0.55, 0.95, 1.0],
        emissive: [0.12, 0.62, 1.25],
        roughness: 0.1,
        ..Default::default()
    });
    for (center, size) in [
        (Vec3::new(0.0, 0.52, 1.3), 1.0),
        (Vec3::new(2.2, 0.42, 1.1), 0.75),
    ] {
        for i in 0..4 {
            let at = |k: i32| {
                let a = k as f32 * PI / 2.0 + 0.3;
                center + Vec3::new(a.cos() * 0.20, 0.0, a.sin() * 0.20) * size
            };
            let (a, b) = (at(i), at(i + 1));
            for (tip, flip) in [
                (Vec3::Y * 0.46 * size, false),
                (Vec3::NEG_Y * 0.46 * size, true),
            ] {
                let t = center + tip;
                let [p, q] = if flip { [a, b] } else { [b, a] };
                let n = (q - p).cross(t - p).normalize();
                let base = crystal.vertices.len() as u32;
                crystal
                    .vertices
                    .extend([p, q, t].map(|v| Vertex::new(v, n, Vec2::ZERO)));
                crystal.indices.extend([base, base + 1, base + 2]);
            }
        }
    }
    parts.push(crystal);
    ModelData {
        name: "materials".into(),
        parts,
    }
}

fn plaza() -> ModelData {
    let mut floor = part(stone(Surface::Paving, Mapping::Triplanar, 3.0, 0.75));
    cuboid(
        &mut floor,
        Vec3::new(0.0, -0.75, -1.0),
        Vec3::new(9.0, 0.75, 9.5),
    );
    let mut wall = part(stone(
        Surface::LimestoneBlocks,
        Mapping::Triplanar,
        2.4,
        0.7,
    ));
    cuboid(
        &mut wall,
        Vec3::new(-9.0, 1.6, -4.0),
        Vec3::new(0.5, 1.6, 5.0),
    );
    cuboid(
        &mut wall,
        Vec3::new(-8.0, 0.5, 2.6),
        Vec3::new(0.9, 0.5, 0.45),
    );
    let mut trim = part(stone(Surface::CarvedTrim, Mapping::Uv, 0.8, 0.3));
    cuboid(
        &mut trim,
        Vec3::new(-8.95, 3.4, -4.0),
        Vec3::new(0.62, 0.2, 5.1),
    );
    let mut runes = part(Material {
        shading: Shading::Emissive,
        emissive: [0.25, 1.25, 2.4],
        ..Default::default()
    });
    for i in 0..5 {
        cuboid(
            &mut runes,
            Vec3::new(-8.49, 1.9, -7.6 + i as f32 * 1.7),
            Vec3::new(0.012, 0.42, 0.035),
        );
    }
    let mut meadow = part(stone(Surface::Meadow, Mapping::Triplanar, 2.5, 0.0));
    grid(&mut meadow, 40, 40, |u, v| {
        let (x, z) = (9.0 + u * 16.0, -14.0 + v * 26.0);
        let h = |x: f32, z: f32| (x * 0.5).sin() * 0.25 + (z * 0.4).cos() * 0.3 - 0.35;
        let e = 0.1;
        let n = Vec3::new(
            h(x - e, z) - h(x + e, z),
            2.0 * e,
            h(x, z - e) - h(x, z + e),
        )
        .normalize();
        Vertex::new(Vec3::new(x, h(x, z), z), n, Vec2::new(x, z))
    });
    ModelData {
        name: "plaza".into(),
        parts: vec![floor, wall, trim, runes, meadow],
    }
}

fn column() -> ModelData {
    let mut shaft = part(stone(Surface::LimestoneFine, Mapping::Triplanar, 1.8, 0.4));
    let profile: Vec<Vec2> = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.0;
            Vec2::new(0.40 + 0.08 * t, 4.4 - 4.0 * t)
        })
        .collect();
    lathe(&mut shaft, &profile, 1.0);
    let mut ends = part(stone(Surface::LimestoneFine, Mapping::Triplanar, 1.8, 0.8));
    cuboid(
        &mut ends,
        Vec3::new(0.0, 0.2, 0.0),
        Vec3::new(0.62, 0.2, 0.62),
    );
    cuboid(
        &mut ends,
        Vec3::new(0.0, 4.55, 0.0),
        Vec3::new(0.60, 0.16, 0.60),
    );
    cuboid(
        &mut ends,
        Vec3::new(0.0, 4.36, 0.0),
        Vec3::new(0.48, 0.05, 0.48),
    );
    ModelData {
        name: "column".into(),
        parts: vec![shaft, ends],
    }
}

fn island() -> ModelData {
    let mut rock = part(stone(Surface::Cliff, Mapping::Triplanar, 5.0, 0.5));
    let mut top = part(stone(Surface::Meadow, Mapping::Triplanar, 4.0, 0.0));
    let bump = |a: f32, y: f32| 1.0 + 0.16 * (a * 3.0 + y).sin() + 0.09 * (a * 7.0 - y * 1.7).sin();
    grid(&mut rock, 72, 14, |u, v| {
        let a = u * TAU;
        let radius = |v: f32| 10.0 * (1.0 - v).powf(0.62) * bump(a, v * 6.0);
        let p = |a: f32, v: f32| {
            let r = 10.0 * (1.0 - v).powf(0.62) * bump(a, v * 6.0);
            Vec3::new(a.sin() * r, -v * 15.0, a.cos() * r)
        };
        let n = (p(a, (v + 0.03).min(1.0)) - p(a, (v - 0.03).max(0.0)))
            .cross(p(a + 0.03, v) - p(a - 0.03, v))
            .normalize_or(Vec3::NEG_Y);
        Vertex::new(p(a, v), n, Vec2::new(a * radius(v), v * 15.0))
    });
    grid(&mut top, 72, 6, |u, v| {
        let a = u * TAU;
        let r = 10.15 * v * bump(a, 0.0);
        let h = 0.9 * (1.0 - v * v) + 0.15;
        Vertex::new(
            Vec3::new(a.sin() * r, h, a.cos() * r),
            Vec3::new(a.sin() * v * 0.2, 1.0, a.cos() * v * 0.2).normalize(),
            Vec2::new(a, v),
        )
    });
    ModelData {
        name: "island".into(),
        parts: vec![rock, top],
    }
}

/// Bush made of leaf cards that swing in the wind.
fn bush() -> ModelData {
    let mut leaves = part(Material {
        shading: Shading::Foliage,
        base_color: [0.16, 0.34, 0.07, 1.0],
        roughness: 0.8,
        ..Default::default()
    });
    let mut rng = Rng::new(3);
    for _ in 0..900 {
        let d = rng.in_sphere().normalize_or(Vec3::Y);
        let center = d * Vec3::new(0.75, 0.6, 0.75) * rng.range(0.72, 1.0) + Vec3::Y * 0.55;
        let spin = Quat::from_rotation_arc(Vec3::Y, d) * Quat::from_rotation_y(rng.range(0.0, TAU));
        let tilt = spin * Quat::from_rotation_x(rng.range(0.2, 0.9));
        let (w, l) = (0.05, rng.range(0.10, 0.17));
        let base = leaves.vertices.len() as u32;
        for corner in [
            Vec3::ZERO,
            Vec3::new(-w, 0.0, l * 0.5),
            Vec3::new(w, 0.0, l * 0.5),
            Vec3::new(0.0, 0.0, l),
        ] {
            let mut v = Vertex::new(
                center + tilt * corner,
                (d + tilt * Vec3::Y * 0.4).normalize(),
                Vec2::ZERO,
            );
            v.color[3] = 0.35 + corner.z * 3.0;
            leaves.vertices.push(v);
        }
        leaves
            .indices
            .extend([base, base + 1, base + 2, base + 2, base + 1, base + 3]);
    }
    ModelData {
        name: "bush".into(),
        parts: vec![leaves],
    }
}

pub fn scene() -> StaticScene {
    let at = |x: f32, y: f32, z: f32| Mat4::from_translation(Vec3::new(x, y, z));
    let columns = vec![
        at(-6.0, 0.0, -8.0),
        at(-2.0, 0.0, -9.0),
        at(2.4, 0.0, -9.0),
        at(7.6, 0.0, -8.0),
    ];
    let mut rng = Rng::new(11);
    let mut islands = vec![at(-18.0, 1.0, -62.0), at(34.0, 9.0, -95.0)];
    for _ in 0..16 {
        let a = rng.range(-1.2, 1.2);
        let d = rng.range(150.0, 900.0);
        let scale = Vec3::splat(rng.range(0.8, 3.2));
        let p = Vec3::new(a.sin() * d, rng.range(-14.0, 60.0), -a.cos() * d);
        islands.push(Mat4::from_scale_rotation_translation(
            scale,
            Quat::from_rotation_y(a * 9.0),
            p,
        ));
    }
    let bushes = vec![
        at(9.8, -0.4, -3.0),
        at(10.6, -0.3, -0.5),
        at(-6.6, 0.0, -2.2),
        at(9.6, -0.4, 1.8),
    ];
    StaticScene {
        models: vec![
            (plaza(), vec![Mat4::IDENTITY]),
            (material_row(), vec![Mat4::IDENTITY]),
            (column(), columns),
            (island(), islands),
            (bush(), bushes),
        ],
        sun_direction: Vec3::new(0.52, 0.62, -0.42),
        ..Default::default()
    }
}
