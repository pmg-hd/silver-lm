//! Everything the player sees but never reaches: floating islands, the lost aqueduct and Aurelia.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::math::{Rng, smoothstep};
use slm_core::scene::Waterfall;
use slm_level::layout;

use crate::garden::{Grove, turf};
use crate::kit::{Canvas, Mat, Poly, RowUv, Skin, Tag, at, at_yaw, basis, lathe, sweep};
use crate::masonry::{Arch, stone_tint};
use crate::organic::{bush, hanging_rock, rune, stroke};
use crate::ornament::crystal;

/// Level of the sea of clouds; whatever falls ends here.
const CLOUDS: f32 = -27.0;

// --- Low-detail architecture ----------------------------------------------------------------

fn paint(v: f32) -> impl Fn(Vec3) -> [f32; 4] {
    move |_| [v, v * 0.985, v * 0.95, 1.0]
}

fn pillar(canvas: &mut Canvas, base: Vec3, radius: f32, height: f32, whole: bool, r: &mut Rng) {
    let mut shaft = vec![
        (1.45, 0.0),
        (1.45, 0.6 * radius),
        (1.05, 0.9 * radius),
        (1.0, height * 0.35),
        (0.86, height),
    ];
    if whole {
        shaft.extend([
            (1.30, height + radius * 0.9),
            (1.35, height + radius * 1.4),
            (0.02, height + radius * 1.45),
        ]);
    } else {
        shaft.push((0.02, height + radius * r.range(0.1, 0.8)));
    }
    let profile: Vec<Vec2> = shaft
        .into_iter()
        .map(|(x, y)| Vec2::new(x * radius, y))
        .collect();
    lathe(
        canvas.on(Mat::Ashlar),
        at(base),
        &profile,
        9,
        RowUv::World,
        |_, _| 1.0,
        paint(r.range(0.9, 1.05)),
    );
}

/// Wall in the XY plane of `frame` pierced by one arch, seen from both sides. `x` spans
/// `-half..half`, the arch springs at `spring` and has the given radius.
fn arched_wall(
    canvas: &mut Canvas,
    frame: Mat4,
    half: f32,
    height: f32,
    depth: f32,
    radius: f32,
    spring: f32,
) {
    let mesh = canvas.on(Mat::Ashlar);
    let steps = 10;
    let mut outline = vec![
        (Vec2::new(-half, 0.0), Vec2::new(-radius, 0.0)),
        (Vec2::new(-half, spring), Vec2::new(-radius, spring)),
    ];
    for i in 1..steps {
        let a = PI - i as f32 / steps as f32 * PI;
        let q = Vec2::new(a.cos() * radius, spring + a.sin() * radius);
        let k = -a.cos();
        // Outer point slides along the side, then along the top.
        let o = if k > -0.6 && k < 0.6 {
            Vec2::new(-k / 0.6 * half, height)
        } else {
            let t = (1.0 - k.abs()) / 0.4;
            Vec2::new(-k.signum() * half, spring + (height - spring) * t)
        };
        outline.push((o, q));
    }
    outline.extend([
        (Vec2::new(half, spring), Vec2::new(radius, spring)),
        (Vec2::new(half, 0.0), Vec2::new(radius, 0.0)),
    ]);
    let count = outline.len();
    for (z, flip) in [(depth, false), (-depth, true)] {
        let n = frame.transform_vector3(Vec3::Z * z.signum()).normalize();
        let base = mesh.vertices.len() as u32;
        for (o, q) in &outline {
            for p in [o, q] {
                mesh.vertex(
                    frame.transform_point3(p.extend(z)),
                    n,
                    Vec2::new(p.x, -p.y),
                    [1.0, 0.98, 0.94, 1.0],
                );
            }
        }
        for i in 0..count as u32 - 1 {
            let v = base + i * 2;
            if flip {
                mesh.quad(v, v + 2, v + 3, v + 1);
            } else {
                mesh.quad(v, v + 1, v + 3, v + 2);
            }
        }
    }
    let base = mesh.vertices.len() as u32;
    for (_, q) in &outline {
        let inward = (Vec2::new(0.0, spring.min(q.y)) - *q).normalize_or(Vec2::NEG_Y);
        let n = frame.transform_vector3(inward.extend(0.0)).normalize();
        for z in [depth, -depth] {
            mesh.vertex(
                frame.transform_point3(q.extend(z)),
                n,
                Vec2::new(z, -q.y),
                [0.62, 0.62, 0.62, 1.0],
            );
        }
    }
    for i in 0..count as u32 - 1 {
        let v = base + i * 2;
        mesh.quad(v, v + 1, v + 3, v + 2);
    }
    for (x, out) in [(half, Vec3::X), (-half, Vec3::NEG_X)] {
        let n = frame.transform_vector3(out).normalize();
        let z = depth * x.signum();
        let ids = [(0.0, z), (0.0, -z), (height, -z), (height, z)].map(|(y, z)| {
            mesh.vertex(
                frame.transform_point3(Vec3::new(x, y, z)),
                n,
                Vec2::new(z, -y),
                [0.95, 0.93, 0.9, 1.0],
            )
        });
        mesh.quad(ids[0], ids[1], ids[2], ids[3]);
    }
}

fn slab(canvas: &mut Canvas, mat: Mat, xf: Mat4, min: Vec3, max: Vec3, tint: Vec3) {
    let size = (max - min).min_element();
    Poly::span(min, max).emit(canvas.on(mat), xf, &Skin::tinted(tint, size * 0.05));
}

/// Bay of the lost aqueduct: a pier and two half arches along Z, deck at `y = 0`, 14 m long.
fn aqueduct_bay(broken: bool, seed: u64) -> Canvas {
    let mut canvas = Canvas::default();
    let r = &mut Rng::new(seed);
    let (half, height) = (7.0f32, 40.0f32);
    let radius = 5.0;
    let spring = height - radius - 2.0;
    let turn = Mat4::from_rotation_y(FRAC_PI_2);
    if broken {
        // Lone pier with the roots of its arches.
        for s in [-1.0f32, 1.0] {
            let frame = turn * at(Vec3::new(s * half, -7.0, 0.0));
            let (from, to) = if s < 0.0 {
                (0.0, r.range(0.5, 1.1))
            } else {
                (PI - r.range(0.5, 1.3), PI)
            };
            Arch {
                frame,
                radius,
                ring: 0.9,
                z: (-1.9, 1.9),
                from,
                to,
                stones: 6,
                carved: None,
            }
            .build(&mut canvas, r);
        }
        let mut pier = Poly::span(
            Vec3::new(-2.0, -height, -2.0),
            Vec3::new(2.0, -r.range(1.5, 4.0), 2.0),
        );
        pier.chip(4, 1.4, r);
        pier.emit(
            canvas.on(Mat::Ashlar),
            Mat4::IDENTITY,
            &Skin::tinted(Vec3::ONE, 0.08),
        );
    } else {
        // Two half openings: the wall is centred on the arch, so shift by half a bay.
        for s in [-1.0f32, 1.0] {
            let frame = turn * at(Vec3::new(s * half, -height, 0.0));
            let mut part = Canvas::default();
            arched_wall(&mut part, frame, half, height - 0.6, 1.8, radius, spring);
            clip_to_bay(&mut part, half);
            canvas.append(&part);
        }
        slab(
            &mut canvas,
            Mat::Stone,
            Mat4::IDENTITY,
            Vec3::new(-2.3, -0.75, -half),
            Vec3::new(2.3, -0.35, half),
            Vec3::new(1.0, 0.98, 0.94),
        );
        for s in [-1.0f32, 1.0] {
            slab(
                &mut canvas,
                Mat::Ashlar,
                Mat4::IDENTITY,
                Vec3::new(s * 1.9 - 0.35, -0.4, -half),
                Vec3::new(s * 1.9 + 0.35, 0.9, half),
                Vec3::splat(0.97),
            );
        }
    }
    for y in [-8.0f32, -20.0] {
        slab(
            &mut canvas,
            Mat::Stone,
            Mat4::IDENTITY,
            Vec3::new(-2.25, y, -2.3),
            Vec3::new(2.25, y + 0.5, 2.3),
            Vec3::new(1.0, 0.98, 0.93),
        );
    }
    canvas
}

/// Drops triangles whose centre lies outside `|z| <= half`.
fn clip_to_bay(canvas: &mut Canvas, half: f32) {
    for mesh in canvas.meshes.values_mut() {
        let vertices = &mesh.vertices;
        let kept: Vec<u32> = mesh
            .indices
            .chunks_exact(3)
            .filter(|t| {
                (t.iter()
                    .map(|i| vertices[*i as usize].position[2])
                    .sum::<f32>()
                    / 3.0)
                    .abs()
                    <= half
            })
            .flatten()
            .copied()
            .collect();
        mesh.indices = kept;
    }
}

// --- Islands --------------------------------------------------------------------------------

struct IslandArt {
    canvas: Canvas,
}

impl IslandArt {
    fn new(radius: f32, depth: f32, crags: usize, r: &mut Rng) -> Self {
        let mut canvas = Canvas::default();
        let wave = r.range(0.0, TAU);
        let extent =
            move |a: f32| radius * (1.0 + 0.16 * (a * 2.0 + wave).sin() + 0.08 * (a * 5.0).sin());
        hanging_rock(&mut canvas, Vec3::Y * -0.4, &extent, depth, crags, r);
        turf(&mut canvas, Vec3::ZERO, radius * 1.02, r);
        Self { canvas }
    }

    fn grove(&mut self, center: Vec3, spread: f32, count: usize, size: f32, r: &mut Rng) {
        let models = [bush(1.0, false, 71), bush(1.0, r.unit() < 0.35, 72)];
        for i in 0..count {
            let o = r.in_circle(spread);
            let s = size * r.range(0.7, 1.25);
            let p = center + Vec3::new(o.x, s * 0.42, o.y);
            let xf = Mat4::from_scale_rotation_translation(
                Vec3::new(s, s * 1.15, s),
                Quat::from_rotation_y(r.range(0.0, TAU)),
                p,
            );
            self.canvas.place(&models[i % 2], xf);
            let foot = p - Vec3::Y * s * 0.5;
            sweep(
                self.canvas.on(Mat::Bark),
                &[foot, p],
                5,
                |t| s * 0.055 * (1.0 - 0.4 * t),
                |_, _| [0.8, 0.8, 0.8, 1.0],
            );
        }
    }

    fn runes(&mut self, radius: f32, y: f32, size: f32, count: usize) {
        for i in 0..count {
            let a = (i as f32 + 0.3) / count as f32 * TAU;
            let d = Vec3::new(a.sin(), 0.0, a.cos());
            rune(
                self.canvas.on(Mat::Aether),
                basis(d * radius + Vec3::Y * y, d, Vec3::Y),
                size,
                i,
            );
        }
    }
}

fn island_temple(r: &mut Rng) -> Canvas {
    let mut art = IslandArt::new(26.0, 46.0, 40, r);
    let c = &mut art.canvas;
    slab(
        c,
        Mat::Ashlar,
        Mat4::IDENTITY,
        Vec3::new(-11.0, -1.0, -8.0),
        Vec3::new(11.0, 1.4, 8.0),
        Vec3::ONE,
    );
    slab(
        c,
        Mat::Stone,
        Mat4::IDENTITY,
        Vec3::new(-10.0, 1.4, -7.0),
        Vec3::new(10.0, 2.1, 7.0),
        Vec3::ONE,
    );
    for i in 0..7 {
        for s in [-1.0f32, 1.0] {
            let whole = !(s > 0.0 && (3..6).contains(&i));
            let height = if whole { 9.0 } else { r.range(1.5, 6.0) };
            pillar(
                c,
                Vec3::new(-8.7 + i as f32 * 2.9, 2.1, s * 5.7),
                0.62,
                height,
                whole,
                r,
            );
        }
    }
    slab(
        c,
        Mat::Stone,
        Mat4::IDENTITY,
        Vec3::new(-9.8, 12.0, -6.6),
        Vec3::new(9.8, 13.4, -4.8),
        Vec3::ONE,
    );
    slab(
        c,
        Mat::Stone,
        Mat4::IDENTITY,
        Vec3::new(-9.8, 12.0, 4.8),
        Vec3::new(-0.8, 13.4, 6.6),
        Vec3::ONE,
    );
    let mut gable = Poly::span(Vec3::new(-10.3, 13.4, -6.9), Vec3::new(-8.0, 18.0, 6.9));
    for s in [-1.0f32, 1.0] {
        let n = Vec3::new(0.0, 6.9, s * 4.0).normalize();
        gable.clip_tagged(n, n.dot(Vec3::new(0.0, 17.6, 0.0)), Tag::Skin);
    }
    gable.emit(
        c.on(Mat::Ashlar),
        Mat4::IDENTITY,
        &Skin::tinted(Vec3::ONE, 0.12),
    );
    art.grove(Vec3::new(14.0, 0.0, 10.0), 7.0, 5, 6.5, r);
    art.grove(Vec3::new(-15.0, 0.0, -9.0), 6.0, 4, 7.5, r);
    art.runes(23.0, -8.0, 7.0, 5);
    art.canvas
}

fn island_tower(r: &mut Rng) -> Canvas {
    let mut art = IslandArt::new(17.0, 62.0, 34, r);
    let c = &mut art.canvas;
    let steps = [
        (6.2, -1.0),
        (6.0, 9.0),
        (6.7, 9.4),
        (6.7, 10.6),
        (5.2, 11.0),
        (4.9, 22.0),
        (5.6, 22.5),
        (5.6, 23.8),
        (4.2, 24.2),
        (4.0, 33.0),
    ];
    let profile: Vec<Vec2> = steps.map(|(x, y)| Vec2::new(x, y)).to_vec();
    lathe(
        c.on(Mat::Ashlar),
        Mat4::IDENTITY,
        &profile,
        18,
        RowUv::World,
        |_, _| 1.0,
        paint(1.0),
    );
    // Broken crown: merlons of uneven height.
    for i in 0..11 {
        let a = i as f32 / 11.0 * TAU;
        let tall = r.range(-1.0, 5.5);
        if tall > 0.4 {
            let xf = at_yaw(Vec3::new(a.sin() * 3.6, 32.8, a.cos() * 3.6), a);
            let mut p = Poly::span(Vec3::new(-1.0, 0.0, -0.5), Vec3::new(1.0, tall, 0.5));
            p.chip(2, 0.8, r);
            p.emit(c.on(Mat::Ashlar), xf, &Skin::tinted(Vec3::ONE, 0.06));
        }
    }
    for (y, k) in [(4.0f32, 6.25f32), (15.0, 5.2), (28.0, 4.25)] {
        for i in 0..4 {
            let a = i as f32 * FRAC_PI_2 + 0.4;
            let d = Vec3::new(a.sin(), 0.0, a.cos());
            slab(
                c,
                Mat::Lantern,
                basis(d * k + Vec3::Y * y, d, Vec3::Y),
                Vec3::new(-0.35, 0.0, -0.3),
                Vec3::new(0.35, 2.2, -0.02),
                Vec3::ONE,
            );
        }
    }
    let ring = at(Vec3::Y * 41.0) * Mat4::from_rotation_z(0.35);
    let band = [
        (8.2, -0.7),
        (9.2, -0.7),
        (9.2, 0.7),
        (8.2, 0.7),
        (8.2, -0.7),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        c.on(Mat::Marble),
        ring,
        &band,
        30,
        RowUv::World,
        |_, _| 1.0,
        paint(1.0),
    );
    let seam = [Vec2::new(9.23, -0.18), Vec2::new(9.23, 0.18)];
    lathe(
        c.on(Mat::Glyph),
        ring,
        &seam,
        30,
        RowUv::World,
        |_, _| 1.0,
        paint(1.0),
    );
    crystal(c, Vec3::Y * 38.5, Vec3::Y, 6.0, 1.1, r);
    art.grove(Vec3::new(9.5, 0.0, 6.0), 4.5, 5, 5.5, r);
    art.runes(14.0, -12.0, 8.0, 4);
    art.canvas
}

fn island_arches(r: &mut Rng) -> Canvas {
    let mut art = IslandArt::new(24.0, 34.0, 36, r);
    let c = &mut art.canvas;
    for (i, x) in [-13.0f32, -4.5, 4.0].into_iter().enumerate() {
        let sink = i as f32 * 1.6;
        arched_wall(
            c,
            at(Vec3::new(x, -1.0 - sink, 0.0)),
            4.25,
            15.0,
            1.3,
            2.9,
            7.8,
        );
        slab(
            c,
            Mat::Stone,
            at(Vec3::new(x, -1.0 - sink, 0.0)),
            Vec3::new(-4.3, 15.0, -1.7),
            Vec3::new(4.3, 15.9, 1.7),
            Vec3::ONE,
        );
    }
    pillar(c, Vec3::new(13.0, 0.0, 0.0), 1.5, 6.5, false, r);
    art.grove(Vec3::new(8.0, 0.0, 12.0), 8.0, 7, 7.0, r);
    art.grove(Vec3::new(-10.0, 0.0, -12.0), 7.0, 6, 6.5, r);
    art.runes(21.0, -7.0, 6.5, 5);
    art.canvas
}

fn island_shards(r: &mut Rng) -> Canvas {
    let mut art = IslandArt::new(13.0, 30.0, 22, r);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU + 0.6;
        let k = r.range(17.0, 24.0);
        let p = Vec3::new(a.sin() * k, r.range(-9.0, 5.0), a.cos() * k);
        let size = r.range(2.6, 5.0);
        hanging_rock(&mut art.canvas, p, &|_| size, size * 2.6, 8, r);
        turf(&mut art.canvas, p + Vec3::Y * 0.2, size, r);
    }
    art.grove(Vec3::ZERO, 8.0, 9, 6.5, r);
    pillar(
        &mut art.canvas,
        Vec3::new(-3.0, 0.0, 8.0),
        1.0,
        10.0,
        true,
        r,
    );
    pillar(
        &mut art.canvas,
        Vec3::new(4.0, 0.0, 8.5),
        1.0,
        4.0,
        false,
        r,
    );
    art.canvas
}

fn island_dome(r: &mut Rng) -> Canvas {
    let mut art = IslandArt::new(30.0, 52.0, 42, r);
    let c = &mut art.canvas;
    let drum = [
        (13.0, -1.0),
        (13.0, 1.6),
        (11.6, 1.7),
        (11.6, 10.0),
        (12.5, 10.5),
        (12.5, 11.6),
        (11.0, 11.8),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        c.on(Mat::Ashlar),
        Mat4::IDENTITY,
        &drum,
        28,
        RowUv::World,
        |_, _| 1.0,
        paint(1.0),
    );
    // Broken shell: only the panels that still stand.
    for i in 0..24 {
        let a = i as f32 / 24.0 * TAU;
        let keep = if (a - 0.8).abs() < 1.0 {
            1
        } else {
            5 - (i % 3 == 0) as usize
        };
        for k in 0..keep {
            let (e0, e1) = (k as f32 * 0.27, (k + 1) as f32 * 0.27);
            let corners = std::array::from_fn(|n| {
                let aa = a + if n & 1 > 0 { TAU / 24.0 } else { 0.0 };
                let e: f32 = if n & 2 > 0 { e1 } else { e0 };
                let q = if n & 4 > 0 { 11.4 } else { 10.6 };
                Vec3::new(
                    aa.sin() * q * e.cos(),
                    11.7 + q * 0.92 * e.sin(),
                    aa.cos() * q * e.cos(),
                )
            });
            Poly::hexahedron(corners).emit(
                c.on(Mat::Stone),
                Mat4::IDENTITY,
                &Skin::tinted(stone_tint(r), 0.05),
            );
        }
    }
    for i in 0..10 {
        let a = i as f32 / 10.0 * TAU;
        pillar(
            c,
            Vec3::new(a.sin() * 17.5, 0.0, a.cos() * 17.5),
            0.9,
            if i % 4 == 1 { 4.0 } else { 8.5 },
            i % 4 != 1,
            r,
        );
    }
    art.grove(Vec3::new(20.0, 0.0, -12.0), 6.0, 5, 8.0, r);
    art.grove(Vec3::new(-21.0, 0.0, 8.0), 5.0, 4, 7.0, r);
    art.runes(27.0, -9.0, 8.0, 5);
    art.canvas
}

/// `(model, position, scale, yaw)`. Models: temple, tower, arches, shards, dome.
const ISLANDS: [(usize, [f32; 3], f32, f32); 24] = [
    (0, [-132.0, 4.0, -78.0], 1.15, 1.1),
    (2, [-215.0, 30.0, -205.0], 1.55, 0.8),
    (3, [-104.0, -11.0, -158.0], 0.70, 0.3),
    (1, [-330.0, 44.0, -52.0], 2.0, 0.0),
    (4, [-168.0, 12.0, -318.0], 1.10, 2.0),
    (0, [-440.0, 26.0, -350.0], 2.6, 1.9),
    (3, [-92.0, 26.0, -246.0], 0.45, 1.4),
    (2, [118.0, 16.0, -34.0], 0.80, 2.2),
    (1, [186.0, -6.0, -146.0], 1.25, 1.0),
    (0, [255.0, 38.0, -236.0], 1.60, 2.4),
    (3, [104.0, -13.0, -262.0], 0.62, 2.0),
    (4, [390.0, 18.0, -110.0], 2.3, 0.4),
    (2, [158.0, 6.0, -352.0], 0.90, 0.2),
    (4, [52.0, 14.0, 150.0], 1.05, 0.6),
    (1, [-96.0, 26.0, 124.0], 1.30, 0.9),
    (3, [150.0, 4.0, 88.0], 1.00, 0.0),
    (2, [-300.0, 34.0, -590.0], 2.1, 0.5),
    (0, [350.0, 22.0, -640.0], 2.3, 2.6),
    (3, [-128.0, -16.0, -520.0], 1.1, 0.0),
    (3, [205.0, -17.0, -500.0], 1.0, 2.5),
    (1, [-640.0, 52.0, -820.0], 4.0, 0.0),
    (4, [760.0, 40.0, -900.0], 4.4, 1.0),
    (0, [-900.0, 70.0, -260.0], 5.0, 1.4),
    (2, [980.0, 60.0, -420.0], 5.0, 1.8),
];

/// Island index and radius fraction from which water pours into the clouds.
const ISLAND_FALLS: [(usize, f32, f32); 8] = [
    (0, 0.9, 5.0),
    (1, 1.2, 7.0),
    (4, 0.4, 5.0),
    (7, -1.2, 3.4),
    (9, -0.9, 7.0),
    (11, -1.4, 9.0),
    (12, -0.5, 4.0),
    (16, 0.5, 8.0),
];

pub fn islands() -> Vec<Grove> {
    use rayon::prelude::*;
    let builders: [(&'static str, fn(&mut Rng) -> Canvas); 5] = [
        ("island_temple", island_temple),
        ("island_tower", island_tower),
        ("island_arches", island_arches),
        ("island_shards", island_shards),
        ("island_dome", island_dome),
    ];
    builders
        .into_par_iter()
        .enumerate()
        .map(|(i, (name, build))| {
            let places = ISLANDS
                .iter()
                .filter(|island| island.0 == i)
                .map(|(_, p, s, yaw)| {
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(*s),
                        Quat::from_rotation_y(*yaw),
                        Vec3::from(*p),
                    )
                })
                .collect();
            (name, build(&mut Rng::new(0x51 + i as u64)), places)
        })
        .collect()
}

/// Broken lines of the aqueduct that once joined the islands.
pub fn aqueducts() -> Vec<Grove> {
    let lines: [(Vec3, Vec3, usize, u32); 5] = [
        (
            Vec3::new(-58.0, 3.0, 46.0),
            Vec3::new(-74.0, 5.0, -112.0),
            11,
            0b01101111011,
        ),
        (
            Vec3::new(56.0, 2.0, 60.0),
            Vec3::new(92.0, 9.0, -30.0),
            7,
            0b0110111,
        ),
        (
            Vec3::new(140.0, 6.0, -52.0),
            Vec3::new(240.0, 12.0, -214.0),
            13,
            0b1101100111011,
        ),
        (
            Vec3::new(-190.0, 8.0, -216.0),
            Vec3::new(-176.0, 8.0, -300.0),
            6,
            0b101101,
        ),
        (
            Vec3::new(60.0, 4.0, -392.0),
            Vec3::new(120.0, 8.0, -560.0),
            12,
            0b110111011010,
        ),
    ];
    let (mut whole, mut broken) = (Vec::new(), Vec::new());
    for (from, to, count, mask) in lines {
        let d = to - from;
        let yaw = d.x.atan2(d.z);
        let pitch = d.with_y(0.0).length() / count as f32 / 14.0;
        for i in 0..count {
            let p = from + d * (i as f32 + 0.5) / count as f32;
            let xf = Mat4::from_scale_rotation_translation(
                Vec3::new(1.0, 1.0, pitch),
                Quat::from_rotation_y(yaw),
                p,
            );
            if mask >> i & 1 == 1 {
                whole.push(xf)
            } else if i % 2 == 0 || i + 1 == count {
                broken.push(xf)
            }
        }
    }
    vec![
        ("aqueduct_whole", aqueduct_bay(false, 3), whole),
        ("aqueduct_broken", aqueduct_bay(true, 4), broken),
    ]
}

// --- Aurelia --------------------------------------------------------------------------------

/// The city is modelled at full size but shown closer and proportionally smaller along the same
/// line of sight: from the last balcony the angles are identical while the haze stays thin enough
/// for the vista to glow.
const VISTA_EYE: Vec3 = Vec3::new(0.0, 13.6, -342.0);
const NEARER: f32 = 0.34;
/// Scale of the city and its fragment of the Meridian beyond that, so they fill the last frame.
const GRANDEUR: f32 = 1.2;

fn aurelia_frame() -> Mat4 {
    let center = VISTA_EYE + (layout().aurelia - VISTA_EYE) * NEARER;
    at(center) * Mat4::from_scale(Vec3::splat(NEARER * GRANDEUR))
}

fn windows(canvas: &mut Canvas, base: Vec3, radius: f32, y: f32, size: Vec2, count: usize) {
    let mesh = canvas.on(Mat::Lantern);
    for i in 0..count {
        let a = i as f32 / count as f32 * TAU;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let side = Vec3::new(a.cos(), 0.0, -a.sin()) * size.x;
        let c = base + d * (radius + 0.12) + Vec3::Y * y;
        let up = Vec3::Y * size.y;
        mesh.flat_quad(
            [c - side - up, c + side - up, c + side + up, c - side + up],
            [Vec2::ZERO; 4],
            [1.0; 4],
        );
        // Pointed top.
        let (a0, a1, tip) = (
            c - side + up,
            c + side + up,
            c + up * 1.0 + Vec3::Y * size.x * 1.5,
        );
        let ids = [a0, a1, tip].map(|p| mesh.vertex(p, d, Vec2::ZERO, [1.0; 4]));
        mesh.triangle(ids[0], ids[1], ids[2]);
    }
}

fn marble(v: f32) -> impl Fn(Vec3) -> [f32; 4] {
    move |p| {
        // Cooler and darker towards the foot, as if lit from above.
        let k = v * (0.86 + 0.14 * smoothstep(-20.0, 90.0, p.y));
        [k, k * 0.985, k * 0.955, 1.0]
    }
}

/// Deeper than the gold of the ruins: the haze and the bright sky wash the roofs out.
const GILT: [f32; 4] = [1.08, 0.86, 0.42, 1.0];

/// Slender tower with setbacks, balconies and a gold cap.
fn spire(canvas: &mut Canvas, base: Vec3, radius: f32, height: f32, r: &mut Rng) {
    let tiers = (height / (radius * 4.2)).round().clamp(2.0, 6.0) as usize;
    let mut profile = vec![
        Vec2::new(radius * 1.35, 0.0),
        Vec2::new(radius * 1.35, radius * 0.5),
        Vec2::new(radius * 1.08, radius * 0.8),
    ];
    let body = height * 0.80;
    let foot = radius * 0.8;
    let mut balconies = Vec::new();
    for i in 0..tiers {
        let t0 = i as f32 / tiers as f32;
        let t1 = (i + 1) as f32 / tiers as f32;
        let (w0, w1) = (
            radius * (1.0 - 0.50 * t0),
            radius * (1.0 - 0.50 * t0 - 0.06),
        );
        let (y0, y1) = (foot + (body - foot) * t0, foot + (body - foot) * t1);
        profile.extend([
            Vec2::new(w0, y0 + radius * 0.02),
            Vec2::new(w1, y1 - radius * 0.62),
            Vec2::new(w1 * 1.28, y1 - radius * 0.22),
            Vec2::new(w1 * 1.32, y1),
            Vec2::new(w1 * 0.96, y1 + radius * 0.01),
        ]);
        balconies.push((w1 * 1.30, y1));
        let rows = ((y1 - y0) / (radius * 1.9)).round().max(1.0) as usize;
        for k in 0..rows {
            let y = y0 + (y1 - y0 - radius * 0.7) * (k as f32 + 0.55) / rows as f32;
            let w = w0 + (w1 - w0) * (k as f32 + 0.55) / rows as f32;
            let size = Vec2::new(radius * 0.085, radius * r.range(0.22, 0.34));
            windows(canvas, base, w * 1.012, y, size, 8 + (i % 2) * 2);
        }
    }
    lathe(
        canvas.on(Mat::Marble),
        at(base),
        &profile,
        16,
        RowUv::World,
        |a, _| 1.0 + 0.018 * (a * 8.0).cos(),
        marble(1.0),
    );
    for (w, y) in balconies {
        let rail = [
            Vec2::new(w, -0.02 * radius),
            Vec2::new(w * 1.02, 0.02 * radius),
            Vec2::new(w * 1.02, radius * 0.10),
            Vec2::new(w * 0.98, radius * 0.10),
        ];
        lathe(
            canvas.on(Mat::Gold),
            at(base + Vec3::Y * y),
            &rail,
            16,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
    }
    let top = radius * 0.47;
    let cap = height - body;
    let roof: Vec<Vec2> = if r.unit() < 0.55 {
        [
            (1.25, 0.0),
            (1.05, 0.12),
            (0.62, 0.36),
            (0.24, 0.68),
            (0.05, 1.0),
        ]
        .map(|(x, y)| Vec2::new(x * top, y * cap))
        .to_vec()
    } else {
        let dome = top * 1.15;
        let mut p: Vec<Vec2> = (0..=6)
            .map(|i| Vec2::from_angle(i as f32 / 7.0 * FRAC_PI_2) * dome)
            .collect();
        p.extend([
            Vec2::new(top * 0.14, dome * 1.08),
            Vec2::new(top * 0.03, cap),
        ]);
        p
    };
    lathe(
        canvas.on(Mat::Gold),
        at(base + Vec3::Y * body),
        &roof,
        16,
        RowUv::World,
        |_, _| 1.0,
        |_| GILT,
    );
}

/// Domed hall on a colonnaded drum.
fn basilica(canvas: &mut Canvas, base: Vec3, radius: f32) {
    let drum = [
        (1.18, 0.0),
        (1.18, 0.10),
        (0.96, 0.12),
        (0.96, 0.62),
        (1.12, 0.68),
        (1.14, 0.78),
        (0.94, 0.80),
        (0.92, 0.92),
    ]
    .map(|(x, y)| Vec2::new(x, y) * radius);
    lathe(
        canvas.on(Mat::Marble),
        at(base),
        &drum,
        28,
        RowUv::World,
        |_, _| 1.0,
        marble(1.0),
    );
    windows(
        canvas,
        base,
        radius * 0.965,
        radius * 0.36,
        Vec2::new(0.045, 0.13) * radius,
        20,
    );
    for i in 0..20 {
        let a = (i as f32 + 0.5) / 20.0 * TAU;
        let p = base + Vec3::new(a.sin(), 0.0, a.cos()) * radius * 1.09;
        let shaft = [Vec2::new(0.040, 0.10), Vec2::new(0.034, 0.66)].map(|q| q * radius);
        lathe(
            canvas.on(Mat::Marble),
            at(p),
            &shaft,
            6,
            RowUv::World,
            |_, _| 1.0,
            marble(1.06),
        );
    }
    let shell: Vec<Vec2> = (0..=9)
        .map(|i| Vec2::from_angle(i as f32 / 10.0 * FRAC_PI_2) * Vec2::new(0.92, 0.98) * radius)
        .collect();
    let crown = base + Vec3::Y * radius * 0.92;
    lathe(
        canvas.on(Mat::Gold),
        at(crown),
        &shell,
        28,
        RowUv::World,
        |_, _| 1.0,
        |_| GILT,
    );
    for i in 0..14 {
        let a = i as f32 / 14.0 * TAU;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let path: Vec<Vec3> = shell
            .iter()
            .map(|q| crown + d * q.x + Vec3::Y * q.y)
            .collect();
        sweep(
            canvas.on(Mat::Marble),
            &path,
            4,
            |_| radius * 0.020,
            |_, _| [1.0; 4],
        );
    }
    let lantern = [
        (0.16, 0.0),
        (0.16, 0.05),
        (0.11, 0.06),
        (0.11, 0.24),
        (0.17, 0.26),
        (0.10, 0.36),
        (0.02, 0.62),
    ]
    .map(|(x, y)| Vec2::new(x, y) * radius);
    lathe(
        canvas.on(Mat::Gold),
        at(crown + Vec3::Y * radius * 0.955),
        &lantern,
        12,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    windows(
        canvas,
        crown + Vec3::Y * radius * 0.955,
        radius * 0.108,
        radius * 0.15,
        Vec2::new(0.022, 0.06) * radius,
        6,
    );
}

/// Arched bridge with a seam of light.
fn sky_bridge(canvas: &mut Canvas, a: Vec3, b: Vec3, width: f32) {
    let length = a.distance(b);
    let rise = length * 0.10;
    let n = 24;
    let side = (b - a).cross(Vec3::Y).normalize();
    let deck = |t: f32| a.lerp(b, t) + Vec3::Y * rise * 4.0 * t * (1.0 - t);
    let path: Vec<Vec3> = (0..=n).map(|i| deck(i as f32 / n as f32)).collect();
    let mesh = canvas.on(Mat::Marble);
    let section = [
        (-1.0f32, 0.0f32),
        (1.0, 0.0),
        (1.0, -0.5),
        (0.35, -0.9),
        (-0.35, -0.9),
        (-1.0, -0.5),
    ];
    for k in 0..section.len() {
        let (p, q) = (section[k], section[(k + 1) % section.len()]);
        let place = |i: usize, s: (f32, f32)| path[i] + side * s.0 * width + Vec3::Y * s.1 * width;
        for i in 0..n {
            mesh.flat_quad(
                [place(i, q), place(i, p), place(i + 1, p), place(i + 1, q)],
                [Vec2::ZERO; 4],
                if k == 0 {
                    [1.05, 1.04, 1.0, 1.0]
                } else {
                    [0.86, 0.86, 0.90, 1.0]
                },
            );
        }
    }
    let glow: Vec<Vec3> = path.iter().map(|p| *p - Vec3::Y * width * 0.95).collect();
    sweep(
        canvas.on(Mat::Aether),
        &glow,
        4,
        |_| width * 0.12,
        |_, _| [1.0; 4],
    );
    // Slender hangers below.
    for i in (3..n - 2).step_by(3) {
        let p = path[i] - Vec3::Y * width * 0.9;
        let drop = length * 0.09 * (1.0 - (i as f32 / n as f32 * 2.0 - 1.0).powi(2));
        sweep(
            canvas.on(Mat::Gold),
            &[p, p - Vec3::Y * drop],
            4,
            |t| width * 0.09 * (1.0 - t * 0.8),
            |_, _| [1.0; 4],
        );
    }
}

/// Terraced district: concentric marble steps with gardens, on its own rock.
fn district(
    canvas: &mut Canvas,
    center: Vec3,
    radius: f32,
    depth: f32,
    tiers: usize,
    r: &mut Rng,
) -> f32 {
    let extent = move |a: f32| radius * (0.98 + 0.05 * (a * 5.0).sin());
    hanging_rock(canvas, center - Vec3::Y * 2.0, &extent, depth, 34, r);
    let mut y = 0.0;
    let green = bush(1.0, false, 77);
    for i in 0..tiers {
        let t = i as f32 / tiers as f32;
        let w = radius * (1.02 - 0.62 * t);
        let rise = radius * 0.13;
        let step = [
            (w, y - 3.0),
            (w, y + rise * 0.72),
            (w * 1.025, y + rise * 0.82),
            (w * 1.025, y + rise),
            (w * 0.35, y + rise),
        ]
        .map(|(x, y)| Vec2::new(x, y));
        lathe(
            canvas.on(Mat::Marble),
            at(center),
            &step,
            40,
            RowUv::World,
            |_, _| 1.0,
            marble(0.98),
        );
        let gold = [
            Vec2::new(w * 1.027, y + rise * 0.84),
            Vec2::new(w * 1.027, y + rise * 0.98),
        ];
        lathe(
            canvas.on(Mat::Gold),
            at(center),
            &gold,
            40,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
        windows(
            canvas,
            center,
            w,
            y + rise * 0.34,
            Vec2::new(rise * 0.10, rise * 0.20),
            (w * 0.55) as usize,
        );
        for _ in 0..(w * 0.16) as usize {
            let a = r.range(0.0, TAU);
            let s = r.range(7.0, 12.0);
            let p = center
                + Vec3::new(a.sin(), 0.0, a.cos()) * w * r.range(0.86, 0.95)
                + Vec3::Y * (y + rise + s * 0.10);
            canvas.place(&green, at_yaw(p, a) * Mat4::from_scale(Vec3::splat(s)));
        }
        y += rise;
    }
    y
}

/// Buildings of the city around its own origin, full size (about 420 m across).
fn city() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let r = &mut Rng::new(0xA0E1);
    // Heart: three terraces, the great spire and its crown of towers.
    let top = district(c, Vec3::ZERO, 92.0, 120.0, 3, r);
    let hub = Vec3::Y * top;
    spire(c, hub, 15.0, 176.0, r);
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + 0.35;
        let p = hub + Vec3::new(a.sin(), 0.0, a.cos()) * 27.0;
        spire(c, p, 5.6, 74.0 + 22.0 * ((i * 5) % 3) as f32, r);
        // Flying buttresses of light.
        let from = p + Vec3::Y * 52.0;
        let to = hub + Vec3::new(a.sin(), 0.0, a.cos()) * 9.0 + Vec3::Y * 74.0;
        let mid = (from + to) * 0.5 + Vec3::Y * 7.0;
        let path: Vec<Vec3> = (0..=8)
            .map(|k| {
                let t = k as f32 / 8.0;
                from.lerp(mid, t).lerp(mid.lerp(to, t), t)
            })
            .collect();
        sweep(c.on(Mat::Marble), &path, 5, |_| 1.0, |_, _| [1.0; 4]);
    }
    for i in 0..13 {
        let a = i as f32 / 13.0 * TAU + 0.1;
        let tier = i % 2;
        let k = [66.0f32, 84.0][tier];
        let y = [2.0f32, 1.0][tier] * 92.0 * 0.13;
        spire(
            c,
            Vec3::new(a.sin() * k, y, a.cos() * k),
            r.range(4.2, 6.6),
            r.range(42.0, 82.0),
            r,
        );
    }
    for (a, k, size) in [
        (0.0f32, 58.0f32, 17.0f32),
        (1.05, 62.0, 13.0),
        (5.2, 62.0, 14.0),
        (2.6, 60.0, 14.0),
    ] {
        basilica(c, Vec3::new(a.sin() * k, 24.0, a.cos() * k), size);
    }
    // Satellite districts joined by bridges.
    let quarters = [
        (Vec3::new(-172.0, 14.0, 36.0), 46.0f32, 2usize),
        (Vec3::new(160.0, 30.0, 16.0), 42.0, 2),
        (Vec3::new(-104.0, -26.0, 104.0), 30.0, 1),
        (Vec3::new(98.0, -18.0, 112.0), 34.0, 2),
        (Vec3::new(-236.0, 52.0, -60.0), 34.0, 2),
        (Vec3::new(244.0, 2.0, -20.0), 36.0, 1),
        (Vec3::new(18.0, -40.0, 150.0), 20.0, 1),
    ];
    for (i, (p, size, tiers)) in quarters.into_iter().enumerate() {
        let y = district(c, p, size, size * 1.9, tiers, r);
        let summit = p + Vec3::Y * y;
        if i % 2 == 0 {
            basilica(c, summit, size * 0.34);
        } else {
            spire(c, summit, size * 0.15, size * 2.5, r);
        }
        for k in 0..5 {
            let a = k as f32 / 5.0 * TAU + i as f32;
            spire(
                c,
                summit + Vec3::new(a.sin(), 0.0, a.cos()) * size * 0.55
                    - Vec3::Y * if tiers > 1 { size * 0.13 } else { 0.0 },
                size * r.range(0.07, 0.11),
                size * r.range(0.9, 1.8),
                r,
            );
        }
    }
    let edge = |i: usize, toward: Vec3| {
        let (p, size, _) = quarters[i];
        p + (toward - p).with_y(0.0).normalize() * size * 0.98 + Vec3::Y * size * 0.13
    };
    let heart = |toward: Vec3| toward.with_y(0.0).normalize() * 90.0 + Vec3::Y * 11.0;
    for i in [0usize, 1, 2, 3] {
        sky_bridge(c, edge(i, Vec3::ZERO), heart(quarters[i].0), 3.0);
    }
    sky_bridge(c, edge(4, quarters[0].0), edge(0, quarters[4].0), 2.4);
    sky_bridge(c, edge(5, quarters[1].0), edge(1, quarters[5].0), 2.4);
    sky_bridge(c, edge(6, quarters[2].0), edge(2, quarters[6].0), 2.0);
    sky_bridge(c, edge(6, quarters[3].0), edge(3, quarters[6].0), 2.0);
    crystal(c, Vec3::Y * (top + 171.0), Vec3::Y, 26.0, 4.2, r);
    canvas
}

/// Surviving arc of the Meridian that crowns the city.
fn meridian() -> Canvas {
    let mut canvas = Canvas::default();
    let r = &mut Rng::new(0xA0E2);
    let radius = 268.0;
    let (w, t) = (7.5f32, 13.0f32);
    let dir = |a: f32| Vec3::new(a.sin(), 0.0, a.cos());
    let (from, to) = (0.62f32, 4.55f32);
    let count = 58;
    let step = (to - from) / count as f32;
    for i in 0..count {
        // Segments drift apart towards the wound.
        let loose = smoothstep(9.0, 0.0, i as f32).max(smoothstep(
            count as f32 - 9.0,
            count as f32,
            i as f32,
        ));
        let push = Vec3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0))
            * 22.0
            * loose
            * loose;
        let turn = Quat::from_euler(
            glam::EulerRot::XYZ,
            r.range(-0.3, 0.3) * loose,
            r.range(-0.3, 0.3) * loose,
            r.range(-0.3, 0.3) * loose,
        );
        let (a0, a1) = (from + i as f32 * step, from + (i + 1) as f32 * step);
        let mid = (a0 + a1) * 0.5;
        let pivot = dir(mid) * radius;
        let xf = at(pivot + push) * Mat4::from_quat(turn) * at(-pivot);
        let gap = step * (0.012 + 0.12 * loose);
        let ring = |inner: f32, outer: f32, low: f32, high: f32| {
            Poly::hexahedron(std::array::from_fn(|c| {
                let a = if c & 1 > 0 { a1 - gap } else { a0 + gap };
                dir(a) * (radius + if c & 4 > 0 { outer } else { inner })
                    + Vec3::Y * if c & 2 > 0 { high } else { low }
            }))
        };
        let mut body = ring(-w, w, -t, t);
        if loose > 0.55 {
            body.chip(3, 9.0, r);
        }
        body.emit(
            canvas.on(Mat::Marble),
            xf,
            &Skin::tinted(Vec3::new(0.98, 0.97, 0.95), 0.9),
        );
        for s in [-1.0f32, 1.0] {
            let y = s * t * 0.72;
            ring(-w - 0.7, w + 0.7, y - 1.5, y + 1.5).emit(
                canvas.on(Mat::Gold),
                xf,
                &Skin {
                    bevel: 0.35,
                    ..Skin::default()
                },
            );
        }
        if loose < 0.6 {
            // Glowing script on the inner and outer faces.
            for face in [-1.0f32, 1.0] {
                let d = dir(mid);
                let frame = xf * basis(d * (radius + face * (w + 0.12)), d * face, Vec3::Y);
                let half = radius * step * 0.47;
                stroke(
                    canvas.on(Mat::Glyph),
                    frame,
                    &[Vec2::new(-half, 2.6), Vec2::new(half, 2.6)],
                    0.9,
                    false,
                );
                stroke(
                    canvas.on(Mat::Glyph),
                    frame,
                    &[Vec2::new(-half, -2.6), Vec2::new(half, -2.6)],
                    0.9,
                    false,
                );
                if i % 2 == 0 {
                    rune(canvas.on(Mat::Glyph), frame, 9.0, i / 2);
                }
            }
        }
    }
    canvas
}

/// The final vista: `(name, model, placements)`.
pub fn aurelia() -> Vec<Grove> {
    let frame = aurelia_frame();
    let (city, ring) = rayon::join(city, meridian);
    // The arc stands almost upright behind and above the city, open towards the viewer's right.
    let tilt = Mat4::from_rotation_translation(
        Quat::from_rotation_y(0.38) * Quat::from_rotation_z(0.30) * Quat::from_rotation_x(1.16),
        Vec3::new(0.0, 74.0, -66.0),
    );
    vec![
        ("aurelia_city", city, vec![frame]),
        ("aurelia_meridian", ring, vec![frame * tilt]),
    ]
}

pub fn waterfalls() -> Vec<Waterfall> {
    let mut falls: Vec<Waterfall> = ISLAND_FALLS
        .into_iter()
        .map(|(i, a, width)| {
            let (model, p, scale, _) = ISLANDS[i];
            let radius = [26.0f32, 17.0, 24.0, 13.0, 30.0][model] * scale;
            let c = Vec3::from(p);
            // On the side that looks at the route.
            let toward = Vec3::new(-c.x, 0.0, -170.0 - c.z).normalize();
            let d = Quat::from_rotation_y(a * 0.5) * toward;
            let top = c + d * radius * 1.0 - Vec3::Y * 0.02 * radius;
            Waterfall {
                top,
                bottom: (top + d * radius * 0.10).with_y(CLOUDS),
                width: width * 1.2,
            }
        })
        .collect();
    // Aurelia pours its canals into the void.
    let frame = aurelia_frame();
    for (p, size) in [
        (Vec3::new(-22.0, 9.0, 93.0), 13.0f32),
        (Vec3::new(34.0, 9.0, 88.0), 10.0),
        (Vec3::new(-160.0, 19.0, 80.0), 9.0),
        (Vec3::new(150.0, 34.0, 57.0), 8.0),
    ] {
        let top = frame.transform_point3(p);
        let bottom = frame.transform_point3(p + Vec3::new(0.0, -128.0, 4.0));
        falls.push(Waterfall {
            top,
            bottom,
            width: size * NEARER * GRANDEUR,
        });
    }
    falls
}
