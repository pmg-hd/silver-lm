//! Iron Syndicate equipment: matte steel, copper and leaking red aether. Nothing here borrows a
//! curve from the ruins.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::math::Rng;
use slm_core::scene::PointLight;
use slm_core::view::Piece;
use slm_level::{forecourt, layout, terrain};

use crate::kit::{Canvas, Mat, Mesh, Poly, RowUv, Skin, Tag, at, basis, lathe, sweep};
use crate::masonry::stone_tint;

/// Vertex tint that dyes the dark tarpaulin.
const RED_CLOTH: [f32; 4] = [4.6, 0.55, 0.42, 1.0];
const HAZE_RED: Vec3 = Vec3::new(3.4, 0.42, 0.22);

fn steel(bevel: f32) -> Skin {
    Skin {
        bevel,
        wear: 0.16,
        ..Skin::default()
    }
}

/// Box from its centre and half extents.
fn block(canvas: &mut Canvas, mat: Mat, xf: Mat4, center: Vec3, half: Vec3, bevel: f32) {
    Poly::span(center - half, center + half).emit(canvas.on(mat), xf, &steel(bevel));
}

fn rod(canvas: &mut Canvas, mat: Mat, a: Vec3, b: Vec3, radius: f32) {
    sweep(
        canvas.on(mat),
        &[a, a.lerp(b, 0.5), b],
        7,
        |_| radius,
        |_, _| [1.0; 4],
    );
}

/// One of the loose pieces: what is left of a crate, a chunk of stone or a casing.
pub fn piece(piece: Piece) -> Canvas {
    let mut canvas = Canvas::default();
    let h = piece.half();
    let id = Mat4::IDENTITY;
    match piece {
        Piece::Panel => {
            block(&mut canvas, Mat::Plate, id, Vec3::ZERO, h, 0.006);
            for x in [-0.42f32, 0.42] {
                let strap = Vec3::new(h.x * 0.06, h.y * 0.98, 0.008);
                let front = Vec3::new(x * h.x, 0.0, h.z);
                block(&mut canvas, Mat::Copper, id, front, strap, 0.004);
            }
        }
        Piece::Beam => block(&mut canvas, Mat::Steel, id, Vec3::ZERO, h, 0.012),
        Piece::Rubble(size) => {
            let r = &mut Rng::new(0x57_0E + u64::from(size) * 131);
            let mut p = if size % 2 == 0 {
                Poly::rock(h * 1.1, 7, r)
            } else {
                Poly::cuboid(h)
            };
            p.chip(3, h.x * 0.6, r);
            let skin = Skin::tinted(stone_tint(r) * 0.97, h.x * 0.10);
            p.emit(canvas.on(Mat::Stone), id, &skin.shuffled(r));
        }
        Piece::Casing => {
            let profile = [
                (0.0, -h.y),
                (h.x * 1.12, -h.y),
                (h.x * 1.12, -h.y * 0.86),
                (h.x * 0.92, -h.y * 0.80),
                (h.x, -h.y * 0.70),
                (h.x, h.y),
                (h.x * 0.8, h.y),
                (h.x * 0.8, 0.0),
                (0.0, 0.0),
            ]
            .map(|(x, y)| Vec2::new(x, y));
            lathe(
                canvas.on(Mat::Copper),
                id,
                &profile,
                10,
                RowUv::World,
                |_, _| 1.0,
                |_| [1.25, 1.1, 0.75, 1.0],
            );
        }
    }
    canvas
}

/// Supply crate centred on the origin: plated faces inside a steel cage, two straps and a lamp.
pub fn crate_model(half: f32, seed: u64) -> Canvas {
    let mut canvas = Canvas::default();
    let mut r = Rng::new(seed);
    let h = half;
    let tone = Vec3::splat(r.range(0.92, 1.05));
    let body = h * 0.93;
    Poly::cuboid(Vec3::splat(body)).emit(
        canvas.on(Mat::Plate),
        Mat4::IDENTITY,
        &Skin {
            tint: tone,
            uv: Vec2::splat(r.unit()),
            ..steel(0.02)
        },
    );
    // Cage: twelve edge beams with cut corners.
    let w = h * 0.13;
    for axis in 0..3 {
        for (s, t) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let mut center = Vec3::ZERO;
            let mut size = Vec3::splat(w);
            size[axis] = h - 0.002;
            center[(axis + 1) % 3] = s * (h - w);
            center[(axis + 2) % 3] = t * (h - w);
            block(&mut canvas, Mat::Steel, Mat4::IDENTITY, center, size, 0.012);
        }
    }
    for q in [0.0, FRAC_PI_2, PI, PI * 1.5] {
        let xf = Mat4::from_rotation_y(q);
        // Diagonal brace and stencil plate.
        let brace = xf * at(Vec3::Z * (h - 0.035)) * Mat4::from_rotation_z(0.78);
        block(
            &mut canvas,
            Mat::Steel,
            brace,
            Vec3::ZERO,
            Vec3::new(h * 1.10, h * 0.085, 0.018),
            0.008,
        );
        for x in [-0.42f32, 0.42] {
            block(
                &mut canvas,
                Mat::Copper,
                xf,
                Vec3::new(x * h, 0.0, h - 0.012),
                Vec3::new(h * 0.055, h - 0.004, 0.014),
                0.006,
            );
        }
    }
    for x in [-0.42f32, 0.42] {
        block(
            &mut canvas,
            Mat::Copper,
            Mat4::IDENTITY,
            Vec3::new(x * h, h - 0.008, 0.0),
            Vec3::new(h * 0.055, 0.012, h - 0.004),
            0.005,
        );
    }
    block(
        &mut canvas,
        Mat::Steel,
        Mat4::IDENTITY,
        Vec3::new(0.0, 0.18 * h, h - 0.012),
        Vec3::new(h * 0.22, h * 0.20, 0.03),
        0.012,
    );
    Poly::cuboid(Vec3::new(h * 0.13, h * 0.045, 0.012)).emit(
        canvas.on(Mat::RedAether),
        at(Vec3::new(0.0, 0.18 * h, h + 0.02)),
        &steel(0.004),
    );
    canvas
}

/// Fixed part of the extraction drill; the auger and the flywheel are the `Drill` prop.
pub fn drill_body(canvas: &mut Canvas, base: Vec3, radius: f32, height: f32) {
    let xf = at(base);
    // Footing ring bolted to the ground.
    let foot = [
        (radius * 0.62, 0.0),
        (radius, -0.25),
        (radius, 0.16),
        (radius * 0.94, 0.24),
        (radius * 0.70, 0.26),
        (radius * 0.66, 0.10),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        canvas.on(Mat::Plate),
        xf,
        &foot[1..],
        20,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    let glow = [(radius * 0.655, 0.10), (radius * 0.655, 0.20)].map(|(x, y)| Vec2::new(x, y));
    lathe(
        canvas.on(Mat::RedAether),
        xf,
        &glow,
        24,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    let bore = [(radius * 0.05, 0.03), (radius * 0.66, 0.04)].map(|(x, y)| Vec2::new(x, y));
    let mut hole = Mesh::default();
    lathe(
        &mut hole,
        xf,
        &[bore[1], bore[0] + Vec2::Y * 0.02],
        20,
        RowUv::World,
        |_, _| 1.0,
        |_| [0.25, 0.2, 0.2, 1.0],
    );
    canvas.on(Mat::Dirt).append(&hole);
    // Three braced legs carry the motor head.
    let head = height * 0.72;
    for i in 0..3 {
        let turn = xf * Mat4::from_rotation_y(i as f32 / 3.0 * TAU + 0.5);
        let mut leg = Poly::span(
            Vec3::new(-0.24, 0.1, 0.0),
            Vec3::new(0.24, height * 0.97, 0.30),
        );
        leg.clip_tagged(Vec3::new(0.0, -0.22, 1.0).normalize(), 0.16, Tag::Skin);
        for q in &mut leg.points {
            q.z += radius * 0.80 - (q.y / height) * radius * 0.30;
        }
        leg.emit(canvas.on(Mat::Plate), turn, &steel(0.03));
        for y in [0.34f32, 0.56] {
            let z = radius * (0.80 - 0.30 * y) + 0.02;
            block(
                canvas,
                Mat::Copper,
                turn,
                Vec3::new(0.0, y * height, z + 0.10),
                Vec3::new(0.27, 0.045, 0.13),
                0.012,
            );
        }
        // Hydraulic piston next to the leg.
        let a = turn.transform_point3(Vec3::new(0.40, 0.25, radius * 0.72));
        let b = turn.transform_point3(Vec3::new(0.34, head * 1.02, radius * 0.50));
        rod(canvas, Mat::Steel, a, a.lerp(b, 0.62), 0.075);
        rod(canvas, Mat::Silver, a.lerp(b, 0.55), b, 0.042);
    }
    // Motor head: hexagonal drum with copper windings and exhausts.
    let hex: Vec<Vec2> = (0..6)
        .map(|i| Vec2::from_angle(i as f32 / 6.0 * TAU) * radius * 0.74)
        .collect();
    Poly::prism(&hex, head, height * 0.985).emit(canvas.on(Mat::Plate), xf, &steel(0.05));
    let coil = |y: f32| {
        [
            (radius * 0.60, y),
            (radius * 0.70, y + 0.05),
            (radius * 0.70, y + 0.15),
            (radius * 0.60, y + 0.20),
        ]
        .map(|(x, y)| Vec2::new(x, y))
    };
    for k in 0..2 {
        lathe(
            canvas.on(Mat::Copper),
            xf,
            &coil(head - 0.24 - 0.24 * k as f32),
            18,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
    }
    for i in 0..6 {
        let q = xf * Mat4::from_rotation_y((i as f32 + 0.5) / 6.0 * TAU + FRAC_PI_2);
        let z = radius * 0.74 * (PI / 6.0).cos();
        if i % 2 == 0 {
            block(
                canvas,
                Mat::Steel,
                q,
                Vec3::new(0.0, height * 0.86, z),
                Vec3::new(0.26, 0.26, 0.05),
                0.02,
            );
            for k in 0..3 {
                block(
                    canvas,
                    Mat::RedAether,
                    q,
                    Vec3::new(0.0, height * 0.86 - 0.13 + 0.13 * k as f32, z + 0.052),
                    Vec3::new(0.18, 0.022, 0.008),
                    0.003,
                );
            }
        } else {
            let foot = q.transform_point3(Vec3::new(0.0, height * 0.80, z - 0.05));
            let top = q.transform_point3(Vec3::new(0.0, height * 1.12, z + 0.10));
            sweep(
                canvas.on(Mat::Steel),
                &[
                    foot,
                    q.transform_point3(Vec3::new(0.0, height * 0.86, z + 0.10)),
                    top,
                ],
                8,
                |_| 0.10,
                |_, _| [1.0; 4],
            );
        }
    }
    derrick(canvas, xf, radius, height);
}

/// Hoisting tower over the motor head: the landmark of the camp. Its legs pass outside the flywheel.
fn derrick(canvas: &mut Canvas, xf: Mat4, radius: f32, height: f32) {
    let crown = height * 2.05;
    let shoulder = height * 1.24;
    let leg = |i: usize, reach: f32, y: f32| {
        let a = i as f32 / 3.0 * TAU + 0.5 + PI / 3.0;
        xf.transform_point3(Vec3::new(a.sin() * reach, y, a.cos() * reach))
    };
    for i in 0..3 {
        let turn = xf * Mat4::from_rotation_y(i as f32 / 3.0 * TAU + 0.5 + PI / 3.0);
        block(
            canvas,
            Mat::Plate,
            turn,
            Vec3::new(0.0, height * 0.74, radius * 0.82),
            Vec3::new(0.13, 0.09, radius * 0.18),
            0.02,
        );
        let path = [
            leg(i, radius * 0.96, height * 0.66),
            leg(i, radius * 0.90, shoulder),
            leg(i, radius * 0.17, crown),
        ];
        for k in 0..2 {
            rod(canvas, Mat::Steel, path[k], path[k + 1], 0.062);
        }
        // Rings and diagonals between the legs.
        let at_height = |leg_index: usize, y: f32| {
            let t = ((y - shoulder) / (crown - shoulder)).max(0.0);
            leg(leg_index, radius * (0.90 - 0.73 * t), y)
        };
        let levels = [
            shoulder,
            shoulder + (crown - shoulder) * 0.42,
            shoulder + (crown - shoulder) * 0.74,
        ];
        for (k, y) in levels.into_iter().enumerate() {
            rod(
                canvas,
                if k == 0 { Mat::Copper } else { Mat::Steel },
                at_height(i, y),
                at_height(i + 1, y),
                0.034,
            );
            if let Some(next) = levels.get(k + 1) {
                rod(
                    canvas,
                    Mat::Steel,
                    at_height(i, y),
                    at_height(i + 1, *next),
                    0.022,
                );
            }
        }
    }
    let top = xf * at(Vec3::Y * crown);
    block(
        canvas,
        Mat::Plate,
        top,
        Vec3::ZERO,
        Vec3::new(0.34, 0.10, 0.34),
        0.03,
    );
    // Pulley with its hoist rope, and a beacon.
    let wheel = [
        (0.20, -0.04),
        (0.25, -0.05),
        (0.22, 0.0),
        (0.25, 0.05),
        (0.20, 0.04),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        canvas.on(Mat::Copper),
        top * at(Vec3::Y * -0.36) * Mat4::from_rotation_x(FRAC_PI_2),
        &wheel,
        18,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    block(
        canvas,
        Mat::Steel,
        top,
        Vec3::new(0.0, -0.25, 0.0),
        Vec3::new(0.035, 0.20, 0.09),
        0.01,
    );
    for x in [-0.22f32, 0.22] {
        rod(
            canvas,
            Mat::Steel,
            top.transform_point3(Vec3::new(x, -0.36, 0.0)),
            xf.transform_point3(Vec3::new(x * 0.3, height * 1.16, 0.0)),
            0.012,
        );
    }
    beacon(canvas, top.transform_point3(Vec3::Y * 0.10), 0.09);
}

/// Red warning lamp in a small cage.
fn beacon(canvas: &mut Canvas, foot: Vec3, size: f32) {
    let shape = |points: [(f32, f32); 4]| points.map(|(x, y)| Vec2::new(x, y) * size);
    lathe(
        canvas.on(Mat::Steel),
        at(foot),
        &shape([(1.2, 0.0), (1.2, 0.4), (0.8, 0.5), (0.8, 0.6)]),
        10,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    lathe(
        canvas.on(Mat::RedAether),
        at(foot),
        &shape([(0.8, 0.6), (0.8, 1.9), (0.5, 2.3), (0.0, 2.4)]),
        10,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    lathe(
        canvas.on(Mat::Steel),
        at(foot),
        &shape([(0.9, 1.10), (1.0, 1.15), (1.0, 1.30), (0.9, 1.35)]),
        10,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
}

/// Rotating auger and flywheel, origin at the foot of the drill.
pub fn drill_auger() -> Canvas {
    let mut canvas = Canvas::default();
    let shaft = [(0.05, -0.9), (0.15, -0.35), (0.15, 2.4)].map(|(x, y)| Vec2::new(x, y));
    lathe(
        canvas.on(Mat::Steel),
        Mat4::IDENTITY,
        &shaft,
        14,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    // Helical blade, both faces.
    let steps = 96;
    let turns = 4.5;
    let mesh = &mut Mesh::default();
    for face in [1.0f32, -1.0] {
        let base = mesh.vertices.len() as u32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let a = t * turns * TAU;
            let d = Vec3::new(a.sin(), 0.0, a.cos());
            let y = -0.5 + 2.55 * t + face * 0.018;
            let reach = 0.62 * (0.35 + 0.65 * (t * 4.0).min(1.0));
            mesh.vertex(
                d * 0.13 + Vec3::Y * (y + 0.05),
                Vec3::Y * face,
                Vec2::new(0.0, a * 0.4),
                [0.7, 0.7, 0.7, 0.8],
            );
            mesh.vertex(
                d * reach + Vec3::Y * y,
                Vec3::Y * face,
                Vec2::new(0.5, a * 0.4),
                [1.25, 1.2, 1.15, 1.0],
            );
        }
        for i in 0..steps as u32 {
            let k = base + i * 2;
            if face > 0.0 {
                mesh.quad(k, k + 1, k + 3, k + 2);
            } else {
                mesh.quad(k + 1, k, k + 2, k + 3);
            }
        }
    }
    canvas.on(Mat::Plate).append(mesh);
    let edge: Vec<Vec3> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = t * turns * TAU;
            Vec3::new(a.sin(), 0.0, a.cos()) * 0.62 * (0.35 + 0.65 * (t * 4.0).min(1.0))
                + Vec3::Y * (-0.5 + 2.55 * t)
        })
        .collect();
    sweep(
        canvas.on(Mat::RedAether),
        &edge,
        4,
        |_| 0.016,
        |_, _| [1.0; 4],
    );
    // Flywheel over the motor head.
    let y = 3.36;
    let rim = [
        (0.98, y - 0.10),
        (1.12, y - 0.10),
        (1.16, y - 0.05),
        (1.16, y + 0.05),
        (1.12, y + 0.10),
        (0.98, y + 0.10),
        (0.98, y - 0.10),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        canvas.on(Mat::Copper),
        Mat4::IDENTITY,
        &rim,
        28,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    let hub = [
        (0.26, y - 0.24),
        (0.30, y - 0.10),
        (0.30, y + 0.12),
        (0.18, y + 0.24),
        (0.01, y + 0.26),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        canvas.on(Mat::Steel),
        Mat4::IDENTITY,
        &hub,
        14,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    for i in 0..5 {
        let q = Mat4::from_rotation_y(i as f32 / 5.0 * TAU);
        block(
            &mut canvas,
            Mat::Plate,
            q,
            Vec3::new(0.0, y, 0.64),
            Vec3::new(0.09, 0.05, 0.40),
            0.015,
        );
        block(
            &mut canvas,
            Mat::RedAether,
            q,
            Vec3::new(0.0, y + 0.055, 1.07),
            Vec3::new(0.05, 0.05, 0.03),
            0.01,
        );
    }
    canvas
}

/// Sagging cable that rests on whatever `ground` returns.
fn cable(canvas: &mut Canvas, from: Vec3, to: Vec3, radius: f32, r: &mut Rng) {
    let steps = 18;
    let side = (to - from).cross(Vec3::Y).normalize_or(Vec3::X);
    let phase = r.range(0.0, TAU);
    let swing = r.range(0.5, 1.1);
    let path: Vec<Vec3> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let p =
                from.lerp(to, t) + side * ((t * TAU * 1.1 + phase).sin() * swing * (t * PI).sin());
            let ground = crate::garden::surface(p.x, p.z) + radius * 0.6;
            // Drops from both ends to the ground.
            let lift = (from.y - ground).max(0.0) * (1.0 - t * 7.0).max(0.0).powi(2)
                + (to.y - ground).max(0.0) * (1.0 - (1.0 - t) * 7.0).max(0.0).powi(2);
            Vec3::new(p.x, ground + lift, p.z)
        })
        .collect();
    sweep(
        canvas.on(Mat::Steel),
        &path,
        6,
        |_| radius,
        |_, _| [0.8, 0.8, 0.8, 1.0],
    );
}

/// Work lamps of the camp: `(head position)`.
fn lamps() -> [Vec3; 5] {
    // Every pole is bolted to something solid: cover walls, or the drill itself.
    let on = |x: f32, z: f32, h: f32| Vec3::new(x, terrain::height(x, z) + h, z);
    [
        on(-9.0, -161.9, 2.7),
        on(7.4, -162.4, 2.9),
        on(-6.3, -148.7, 2.3),
        on(1.9, -156.0, 2.5),
        on(6.5, -151.8, 2.3),
    ]
}

pub fn build() -> Canvas {
    let mut canvas = Canvas::default();
    let r = &mut Rng::new(0xD811);
    let l = layout();
    let head = l.drill + Vec3::Y * 0.4;
    for (i, lamp) in lamps().into_iter().enumerate() {
        let foot = lamp.with_y(terrain::height(lamp.x, lamp.z) - 0.2);
        rod(&mut canvas, Mat::Steel, foot, lamp + Vec3::Y * 0.12, 0.035);
        for y in [0.55f32, 1.1] {
            block(
                &mut canvas,
                Mat::Copper,
                at(foot + Vec3::Y * y),
                Vec3::ZERO,
                Vec3::new(0.055, 0.03, 0.055),
                0.01,
            );
        }
        let toward = (l.drill - lamp).with_y(0.0).normalize_or(Vec3::Z);
        let xf = basis(lamp, toward, Vec3::Y) * Mat4::from_rotation_x(0.35);
        block(
            &mut canvas,
            Mat::Plate,
            xf,
            Vec3::new(0.0, 0.0, 0.02),
            Vec3::new(0.20, 0.13, 0.09),
            0.02,
        );
        block(
            &mut canvas,
            Mat::RedAether,
            xf,
            Vec3::new(0.0, 0.0, 0.115),
            Vec3::new(0.155, 0.09, 0.012),
            0.004,
        );
        block(
            &mut canvas,
            Mat::Steel,
            xf,
            Vec3::new(0.0, 0.155, 0.07),
            Vec3::new(0.22, 0.018, 0.17),
            0.008,
        );
        cable(
            &mut canvas,
            foot + Vec3::Y * 0.5,
            head + toward * -1.2,
            0.028 + 0.008 * (i % 2) as f32,
            r,
        );
    }
    // Thick supply hose from the drill to the lake.
    cable(
        &mut canvas,
        head + Vec3::new(1.2, 0.0, 0.4),
        Vec3::new(9.4, 2.05, -150.6),
        0.075,
        r,
    );
    cable(
        &mut canvas,
        head + Vec3::new(1.1, 0.0, 0.8),
        Vec3::new(9.0, 2.05, -151.4),
        0.060,
        r,
    );
    awning(&mut canvas, r);
    pennants(&mut canvas);
    for (center, yaw, half) in TENTS {
        tent(&mut canvas, Vec2::from(center), yaw, Vec2::from(half), r);
    }
    pipeline(&mut canvas);
    antenna(&mut canvas);
    light_strings(&mut canvas);
    for (x, z, yaw) in [(-2.9f32, -149.25f32, 0.15f32), (3.3, -151.2, -0.2)] {
        banner(&mut canvas, Vec3::new(x, terrain::height(x, z), z), yaw);
    }
    gratings(&mut canvas, r);
    loading_yard(&mut canvas);
    clutter(&mut canvas, r);
    canvas
}

/// Open canopies: centre, yaw and half size. Nothing under them stops a body, so nothing is there.
const TENTS: [([f32; 2], f32, [f32; 2]); 2] = [
    (forecourt::WEST, 0.18, [2.1, 2.7]),
    (forecourt::EAST, -0.10, [2.0, 2.2]),
];

/// Positive where the crew has worn the meadow away: loading yard, tents and the path to the drill.
pub fn trodden(p: Vec2) -> f32 {
    let tents = TENTS.map(|(center, yaw, half)| {
        let q = Vec2::from_angle(yaw).rotate(p - Vec2::from(center)).abs() - Vec2::from(half) * 0.8;
        0.25 - q.max_element()
    });
    let (from, to) = (
        Vec2::new(layout().drill.x, layout().drill.z),
        Vec2::from(TENTS[0].0),
    );
    let t = ((p - from).dot(to - from) / (to - from).length_squared()).clamp(0.0, 1.0);
    tents[0]
        .max(tents[1])
        .max(5.8 - (p - forecourt::MARK).length())
        .max(0.85 - (p - from.lerp(to, t)).length())
}

/// Turntable rails between the two tents. The breaks leave the approach and gate open.
fn loading_yard(canvas: &mut Canvas) {
    use crate::garden::surface;
    for i in 0..40 {
        let yaw = (i as f32 + 0.5) * TAU / 40.0;
        let out = Vec2::new(yaw.sin(), yaw.cos());
        if out.x.abs() < 0.35 {
            continue;
        }
        let p = forecourt::MARK + out * 5.1;
        // Clear the old flagstones (28 mm) without a visible step off the dirt.
        let top = Vec3::new(p.x, surface(p.x, p.y) + 0.022, p.y);
        let up = terrain::normal(p.x, p.y);
        let xf = at(top)
            * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Y, up))
            * Mat4::from_rotation_y(yaw);
        let mut inset = |mat, center, half| block(canvas, mat, xf, center, half, 0.004);
        inset(Mat::Plate, -Vec3::Y * 0.014, Vec3::new(0.36, 0.026, 0.23));
        for z in [-0.17, 0.17] {
            inset(
                Mat::Steel,
                Vec3::new(0.0, 0.016, z),
                Vec3::new(0.35, 0.006, 0.025),
            );
        }
        let lamp = if i % 4 == 1 {
            Mat::RedAether
        } else {
            Mat::Copper
        };
        inset(
            lamp,
            Vec3::new(0.0, 0.016, 0.0),
            Vec3::new(0.21, 0.006, 0.046),
        );
    }
}

/// Ridge tent on six poles with a zigzag valance that ends above head height.
fn tent(canvas: &mut Canvas, center: Vec2, yaw: f32, half: Vec2, r: &mut Rng) {
    let floor = terrain::height(center.x, center.y);
    let xf = at(Vec3::new(center.x, floor, center.y)) * Mat4::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| xf.transform_point3(Vec3::new(x, y, z));
    let (eaves, ridge) = (2.72, 3.55);
    for s in [-1.0f32, 1.0] {
        let edge = [
            p(s * half.x, eaves, -half.y * s),
            p(s * half.x, eaves, half.y * s),
        ];
        cloth(
            canvas,
            [
                p(0.0, ridge, -half.y * s),
                edge[0],
                edge[1],
                p(0.0, ridge, half.y * s),
            ],
            0.10,
            0.05,
            r,
        );
        valance(canvas, edge[0], edge[1], 0.36);
        // Gable ends.
        valance(
            canvas,
            p(0.0, ridge, half.y * s),
            p(s * half.x, eaves, half.y * s),
            0.24,
        );
        valance(
            canvas,
            p(-s * half.x, eaves, half.y * s),
            p(0.0, ridge, half.y * s),
            0.24,
        );
        for z in [-half.y, half.y] {
            pole(
                canvas,
                p(s * half.x, eaves, z),
                xf.transform_vector3(Vec3::new(s, 0.0, z.signum() * 0.6))
                    .normalize(),
            );
        }
        let top = p(0.0, ridge, half.y * s);
        pole(canvas, top, xf.transform_vector3(Vec3::Z * s));
    }
    rod(
        canvas,
        Mat::Steel,
        p(0.0, ridge - 0.03, -half.y),
        p(0.0, ridge - 0.03, half.y),
        0.03,
    );
    for z in [-0.45f32, 0.45] {
        let hook = p(0.0, ridge - 0.05, z * half.y);
        rod(canvas, Mat::Steel, hook, hook - Vec3::Y * 0.45, 0.008);
        bulb(canvas, hook - Vec3::Y * 0.45);
    }
}

/// Tent pole from `top` to the ground with a guy rope that runs out along `out`.
fn pole(canvas: &mut Canvas, top: Vec3, out: Vec3) {
    let ground = |p: Vec3| p.with_y(terrain::height(p.x, p.z));
    rod(
        canvas,
        Mat::Steel,
        ground(top) - Vec3::Y * 0.2,
        top + Vec3::Y * 0.10,
        0.04,
    );
    let peg = ground(top + out * 1.7);
    rod(canvas, Mat::Steel, top, peg, 0.008);
    rod(
        canvas,
        Mat::Copper,
        peg - Vec3::Y * 0.1,
        peg + Vec3::Y * 0.05 + out * 0.02,
        0.018,
    );
}

/// Strip of cloth hanging from the line `a`-`b` with pointed ends, every other one red.
fn valance(canvas: &mut Canvas, a: Vec3, b: Vec3, drop: f32) {
    let count = ((b - a).length() / 0.42).round().max(2.0) as usize;
    let n = (b - a).cross(Vec3::Y).normalize_or(Vec3::Z);
    let mesh = canvas.on(Mat::Tarp);
    for i in 0..count {
        let (p, q) = (
            a.lerp(b, i as f32 / count as f32),
            a.lerp(b, (i + 1) as f32 / count as f32),
        );
        let color = if i % 2 == 0 { RED_CLOTH } else { [1.0; 4] };
        let tip = (p + q) * 0.5 - Vec3::Y * drop + n * 0.03;
        let low = Vec3::Y * drop * 0.55;
        let ids = [p, p - low, tip, q - low, q]
            .map(|v| mesh.vertex(v, n, Vec2::new(v.x + v.z, v.y), color));
        for k in 1..4 {
            mesh.triangle(ids[0], ids[k], ids[k + 1]);
        }
    }
}

/// Bulkhead lamp hanging from `top`.
fn bulb(canvas: &mut Canvas, top: Vec3) {
    let shade =
        [(0.015, 0.0), (0.10, -0.05), (0.11, -0.08), (0.07, -0.08)].map(|(x, y)| Vec2::new(x, y));
    let shade: Vec<Vec2> = shade.into_iter().rev().collect();
    lathe(
        canvas.on(Mat::Copper),
        at(top),
        &shade,
        8,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    let glass =
        [(0.0, -0.21), (0.05, -0.19), (0.062, -0.13), (0.05, -0.08)].map(|(x, y)| Vec2::new(x, y));
    lathe(
        canvas.on(Mat::RedAether),
        at(top),
        &glass,
        8,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
}

/// Hanging cable between two points, `sag` below the straight line in the middle.
fn catenary(from: Vec3, to: Vec3, sag: f32) -> Vec<Vec3> {
    (0..=14)
        .map(|i| {
            let t = i as f32 / 14.0;
            from.lerp(to, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t)
        })
        .collect()
}

/// Power lines with work lights from the derrick to the lamp masts and tents.
fn light_strings(canvas: &mut Canvas) {
    let l = layout();
    let [west, east, ..] = lamps();
    let hub = l.drill + Vec3::Y * 5.2;
    let ridge = |i: usize, s: f32| {
        let ([x, z], yaw, half) = TENTS[i];
        Vec3::new(x, terrain::height(x, z) + 3.6, z)
            + Quat::from_rotation_y(yaw) * Vec3::Z * half[1] * s
    };
    let ends = [
        west + Vec3::Y * 1.4,
        east + Vec3::Y * 1.4,
        ridge(0, 1.0),
        ridge(1, 1.0),
    ];
    for (i, end) in ends.into_iter().enumerate() {
        let path = catenary(hub, end, 0.75);
        sweep(canvas.on(Mat::Steel), &path, 5, |_| 0.014, |_, _| [1.0; 4]);
        for k in (3..13).step_by(2 + i % 2) {
            bulb(canvas, path[k]);
        }
    }
}

/// Coolant line that drinks from the lake: over head height on trestles, down into the water.
fn pipeline(canvas: &mut Canvas) {
    let l = layout();
    let over = |x: f32, z: f32| Vec3::new(x, terrain::height(x, z).max(2.0) + 2.85, z);
    let stops = [
        over(1.6, -162.0),
        over(4.6, -158.6),
        over(7.6, -155.2),
        over(10.4, -151.4),
        over(12.4, -148.6),
    ];
    let start = l.drill + Vec3::new(0.85, 2.85, 0.75);
    let mut line = vec![start];
    line.extend(stops);
    let end = stops[4];
    line.extend([
        end + Vec3::new(0.16, -0.05, 0.22),
        end + Vec3::new(0.22, -0.28, 0.30),
        (end + Vec3::new(0.22, 0.0, 0.30)).with_y(0.4),
    ]);
    sweep(canvas.on(Mat::Plate), &line, 10, |_| 0.125, |_, _| [1.0; 4]);
    let side = Vec3::new(0.18, 0.05, 0.16);
    let thin: Vec<Vec3> = line.iter().map(|p| *p + side).collect();
    sweep(canvas.on(Mat::Copper), &thin, 7, |_| 0.045, |_, _| [1.0; 4]);
    for (i, pair) in line[..6].windows(2).enumerate() {
        let along = (pair[1] - pair[0]).normalize();
        let count = 2;
        for k in 0..count {
            let p = pair[0].lerp(pair[1], (k as f32 + 0.5) / count as f32);
            flange(canvas, p, along);
        }
        if i == 2 {
            // Valve with a hand wheel and a pressure lamp.
            let p = pair[0].lerp(pair[1], 0.5);
            block(
                canvas,
                Mat::Plate,
                basis(p, along, Vec3::Y),
                Vec3::ZERO,
                Vec3::new(0.19, 0.19, 0.24),
                0.03,
            );
            let wheel = [
                (0.17, -0.02),
                (0.21, -0.02),
                (0.21, 0.02),
                (0.17, 0.02),
                (0.17, -0.02),
            ]
            .map(|(x, y)| Vec2::new(x, y));
            lathe(
                canvas.on(Mat::RedAether),
                at(p + Vec3::Y * 0.36),
                &wheel,
                14,
                RowUv::World,
                |_, _| 1.0,
                |_| [0.6; 4],
            );
            rod(canvas, Mat::Steel, p, p + Vec3::Y * 0.38, 0.025);
            rod(
                canvas,
                Mat::Steel,
                p + Vec3::new(-0.18, 0.36, 0.0),
                p + Vec3::new(0.18, 0.36, 0.0),
                0.014,
            );
        }
    }
    for (i, stop) in stops.into_iter().enumerate() {
        let along = (line[i + 2] - line[i]).with_y(0.0).normalize();
        let across = along.cross(Vec3::Y);
        let foot = |s: f32| {
            let p = stop + across * 0.42 * s;
            p.with_y(terrain::height(p.x, p.z) - 0.2)
        };
        let yoke = stop - Vec3::Y * 0.16;
        rod(
            canvas,
            Mat::Steel,
            yoke - across * 0.24,
            yoke + across * 0.30,
            0.04,
        );
        for s in [-1.0f32, 1.0] {
            rod(canvas, Mat::Steel, foot(s), yoke + across * 0.15 * s, 0.034);
        }
        flange(canvas, stop, along);
    }
}

fn flange(canvas: &mut Canvas, center: Vec3, along: Vec3) {
    let xf = basis(center, along, Vec3::Y) * Mat4::from_rotation_x(FRAC_PI_2);
    let ring =
        [(0.12, -0.05), (0.18, -0.05), (0.18, 0.05), (0.12, 0.05)].map(|(x, y)| Vec2::new(x, y));
    lathe(
        canvas.on(Mat::Copper),
        xf,
        &ring,
        10,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
}

/// Lattice mast with a dish that listens to the airships.
fn antenna(canvas: &mut Canvas) {
    let base = Vec3::new(-14.6, terrain::height(-14.6, -174.6) - 0.2, -174.6);
    let height = 8.6;
    let leg = |i: usize, y: f32| {
        let a = i as f32 / 3.0 * TAU;
        base + Vec3::new(a.sin(), 0.0, a.cos()) * (0.30 - 0.18 * y / height) + Vec3::Y * y
    };
    let bays = 10;
    for i in 0..3 {
        rod(canvas, Mat::Steel, leg(i, 0.0), leg(i, height), 0.026);
        for k in 0..bays {
            let (y0, y1) = (
                height * k as f32 / bays as f32,
                height * (k + 1) as f32 / bays as f32,
            );
            let (a, b) = if (i + k) % 2 == 0 { (y0, y1) } else { (y1, y0) };
            sweep(
                canvas.on(Mat::Steel),
                &[leg(i, a), leg(i + 1, b)],
                4,
                |_| 0.013,
                |_, _| [1.0; 4],
            );
        }
        let out = (leg(i, 0.0) - base).with_y(0.0).normalize();
        let peg = base + out * 3.4;
        rod(
            canvas,
            Mat::Steel,
            leg(i, height * 0.72),
            peg.with_y(terrain::height(peg.x, peg.z)),
            0.007,
        );
    }
    let dish =
        [(0.03, 0.0), (0.34, 0.05), (0.58, 0.17), (0.72, 0.32)].map(|(x, y)| Vec2::new(x, y));
    let front: Vec<Vec2> = dish.into_iter().rev().map(|p| p + Vec2::Y * 0.02).collect();
    let xf = basis(
        base + Vec3::new(0.0, height * 0.80, 0.28),
        Vec3::new(0.35, 0.55, 1.0).normalize(),
        Vec3::Y,
    ) * Mat4::from_rotation_x(FRAC_PI_2);
    lathe(
        canvas.on(Mat::Plate),
        xf,
        &dish,
        18,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    lathe(
        canvas.on(Mat::Copper),
        xf,
        &front,
        18,
        RowUv::World,
        |_, _| 1.0,
        |_| [0.9; 4],
    );
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU;
        rod(
            canvas,
            Mat::Steel,
            xf.transform_point3(Vec3::new(a.sin() * 0.5, 0.15, a.cos() * 0.5)),
            xf.transform_point3(Vec3::Y * 0.62),
            0.012,
        );
    }
    beacon(canvas, xf.transform_point3(Vec3::Y * 0.56), 0.045);
    beacon(canvas, base + Vec3::Y * height, 0.08);
}

/// Upright standard of the Syndicate beside a cover wall.
fn banner(canvas: &mut Canvas, foot: Vec3, yaw: f32) {
    let xf = at(foot) * Mat4::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| xf.transform_point3(Vec3::new(x, y, z));
    rod(
        canvas,
        Mat::Steel,
        p(0.0, -0.2, 0.0),
        p(0.0, 4.9, 0.0),
        0.04,
    );
    rod(
        canvas,
        Mat::Steel,
        p(-0.48, 4.72, 0.06),
        p(0.48, 4.72, 0.06),
        0.025,
    );
    block(
        canvas,
        Mat::Copper,
        xf,
        Vec3::new(0.0, 4.95, 0.0),
        Vec3::new(0.05, 0.09, 0.05),
        0.02,
    );
    let wave = |x: f32, y: f32| 0.10 + 0.05 * (y * 3.1 + x * 1.4).sin() * (4.7 - y).min(1.0);
    let n = xf.transform_vector3(Vec3::Z);
    let mesh = canvas.on(Mat::Tarp);
    let rows = 8;
    let base = mesh.vertices.len() as u32;
    for i in 0..=rows {
        let y = 4.70 - 2.35 * i as f32 / rows as f32;
        for x in [-0.42f32, 0.0, 0.42] {
            // Swallow tail.
            let y = if i == rows && x == 0.0 { y + 0.22 } else { y };
            mesh.vertex(p(x, y, wave(x, y)), n, Vec2::new(x, y), RED_CLOTH);
        }
        if i > 0 {
            for k in 0..2 {
                let v = base + i * 3 + k;
                mesh.quad(v, v + 1, v - 2, v - 3);
            }
        }
    }
    // A drill bit over a cogged bar, black on red, on both sides.
    for (side, lift) in [(1.0f32, 0.028f32), (-1.0, -0.028)] {
        let mut mark = |points: &[(f32, f32)]| {
            let ids: Vec<u32> = points
                .iter()
                .map(|&(x, y)| {
                    mesh.vertex(
                        p(x, y, wave(x, y) + lift),
                        n * side,
                        Vec2::new(x, y),
                        [0.55, 0.55, 0.6, 1.0],
                    )
                })
                .collect();
            for k in 1..ids.len() - 1 {
                if side > 0.0 {
                    mesh.triangle(ids[0], ids[k], ids[k + 1])
                } else {
                    mesh.triangle(ids[0], ids[k + 1], ids[k])
                }
            }
        };
        mark(&[(0.0, 3.05), (0.17, 3.52), (-0.17, 3.52)]);
        mark(&[(-0.25, 3.58), (0.25, 3.58), (0.25, 3.72), (-0.25, 3.72)]);
        for x in [-0.20f32, 0.0, 0.20] {
            mark(&[
                (x - 0.05, 3.72),
                (x + 0.05, 3.72),
                (x + 0.05, 3.84),
                (x - 0.05, 3.84),
            ]);
        }
    }
}

/// Steel plates trodden into the mud around the drill and towards the tents.
fn gratings(canvas: &mut Canvas, r: &mut Rng) {
    let drill = layout().drill;
    let ring = (0..7).map(|i| {
        let a = i as f32 / 7.0 * TAU + 0.3;
        (
            Vec2::new(drill.x + a.sin() * 2.45, drill.z + a.cos() * 2.45),
            a,
        )
    });
    let tent = Vec2::from(TENTS[0].0);
    let from = Vec2::new(drill.x, drill.z);
    let heading = (tent - from).normalize();
    let walk = (0..4).map(|i| {
        (
            from + heading * (3.9 + 1.42 * i as f32),
            heading.x.atan2(heading.y),
        )
    });
    for (p, yaw) in ring.chain(walk) {
        let height = |o: Vec2| crate::garden::surface(p.x + o.x, p.y + o.y);
        let up = Vec3::new(
            height(Vec2::NEG_X * 0.6) - height(Vec2::X * 0.6),
            1.2,
            height(Vec2::NEG_Y * 0.6) - height(Vec2::Y * 0.6),
        )
        .normalize();
        let top = Vec3::new(p.x, height(Vec2::ZERO), p.y);
        let xf = at(top)
            * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Y, up))
            * Mat4::from_rotation_y(yaw + r.range(-0.12, 0.12));
        block(
            canvas,
            Mat::Plate,
            xf,
            Vec3::ZERO,
            Vec3::new(0.62, 0.032, 0.66),
            0.01,
        );
        for x in [-0.45f32, 0.0, 0.45] {
            block(
                canvas,
                Mat::Steel,
                xf,
                Vec3::new(x, 0.036, 0.0),
                Vec3::new(0.05, 0.008, 0.62),
                0.004,
            );
        }
    }
}

/// Fuel cans, tool cases and a rolled tarp left on the cover walls.
fn clutter(canvas: &mut Canvas, r: &mut Rng) {
    for (i, wall) in layout()
        .solids
        .iter()
        .filter(|s| s.name == "camp_cover")
        .enumerate()
    {
        let slm_level::Shape::Box(half) = wall.shape else {
            continue;
        };
        let xf = Mat4::from_rotation_translation(wall.rotation, wall.position + Vec3::Y * half.y);
        let turned =
            |x: f32, turn: f32| xf * at(Vec3::new(x, 0.0, 0.0)) * Mat4::from_rotation_y(turn);
        if i % 2 == 0 {
            for k in 0..2 {
                fuel_can(
                    canvas,
                    turned(
                        -half.x * 0.45 + 0.24 * k as f32,
                        FRAC_PI_2 + r.range(-0.25, 0.25),
                    ),
                );
            }
            let roll = turned(half.x * 0.35, r.range(-0.2, 0.2));
            let side = [
                (0.0, -0.40),
                (0.095, -0.40),
                (0.105, -0.2),
                (0.10, 0.2),
                (0.095, 0.40),
                (0.0, 0.40),
            ]
            .map(|(x, y)| Vec2::new(x, y));
            lathe(
                canvas.on(Mat::Tarp),
                roll * at(Vec3::Y * 0.10) * Mat4::from_rotation_z(FRAC_PI_2),
                &side,
                10,
                RowUv::World,
                |_, _| 1.0,
                |_| [1.3, 1.1, 1.0, 1.0],
            );
            for x in [-0.22f32, 0.22] {
                block(
                    canvas,
                    Mat::Copper,
                    roll,
                    Vec3::new(x, 0.10, 0.0),
                    Vec3::new(0.02, 0.112, 0.112),
                    0.004,
                );
            }
        } else {
            let case = turned(half.x * 0.4, r.range(-0.3, 0.3));
            block(
                canvas,
                Mat::Plate,
                case,
                Vec3::new(0.0, 0.13, 0.0),
                Vec3::new(0.32, 0.13, 0.17),
                0.015,
            );
            block(
                canvas,
                Mat::Steel,
                case,
                Vec3::new(0.0, 0.20, 0.0),
                Vec3::new(0.33, 0.012, 0.18),
                0.004,
            );
            for x in [-0.18f32, 0.18] {
                block(
                    canvas,
                    Mat::Copper,
                    case,
                    Vec3::new(x, 0.17, 0.175),
                    Vec3::new(0.03, 0.045, 0.012),
                    0.004,
                );
            }
            block(
                canvas,
                Mat::RedAether,
                case,
                Vec3::new(0.0, 0.11, 0.172),
                Vec3::new(0.07, 0.02, 0.006),
                0.002,
            );
            fuel_can(canvas, turned(-half.x * 0.5, r.range(-0.6, 0.6)));
        }
    }
}

fn fuel_can(canvas: &mut Canvas, xf: Mat4) {
    let outline = [
        (-0.16, 0.0),
        (0.16, 0.0),
        (0.16, 0.36),
        (0.06, 0.44),
        (-0.16, 0.44),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    let turn = xf * Mat4::from_rotation_x(FRAC_PI_2);
    Poly::prism(&outline.map(|p| Vec2::new(p.x, -p.y)), -0.08, 0.08).emit(
        canvas.on(Mat::Plate),
        turn,
        &steel(0.015),
    );
    block(
        canvas,
        Mat::Steel,
        xf,
        Vec3::new(-0.05, 0.47, 0.0),
        Vec3::new(0.09, 0.012, 0.012),
        0.004,
    );
    block(
        canvas,
        Mat::RedAether,
        xf,
        Vec3::new(0.115, 0.415, 0.0),
        Vec3::new(0.03, 0.02, 0.03),
        0.006,
    );
}

/// Tarpaulin stretched between four anchors. Its edges pull inwards by `pull`, the middle sags.
fn cloth(canvas: &mut Canvas, corners: [Vec3; 4], sag: f32, pull: f32, r: &mut Rng) {
    let n = 12;
    let seed = r.range(0.0, 9.0);
    let point = |i: usize, k: usize| {
        let (u, v) = (i as f32 / n as f32, k as f32 / n as f32);
        let (pu, pv) = (
            u + (0.5 - u) * pull * (v * PI).sin(),
            v + (0.5 - v) * pull * (u * PI).sin(),
        );
        let p = corners[0]
            .lerp(corners[1], pu)
            .lerp(corners[3].lerp(corners[2], pu), pv);
        let wrinkle = 0.018
            * ((u * 9.0 + v * 4.0 + seed).sin() + (v * 11.0 - u * 3.0).sin())
            * (u * PI).sin();
        p - Vec3::Y * (sag * (u * PI).sin() * (v * PI).sin() + wrinkle)
    };
    let mut cloth = Mesh::default();
    for i in 0..=n {
        for k in 0..=n {
            let stripe = if (k / 2) % 3 == 1 {
                [2.6, 0.75, 0.55, 1.0]
            } else {
                [1.0, 1.0, 1.0, 1.0]
            };
            cloth.vertex(
                point(i, k),
                Vec3::Y,
                Vec2::new(i as f32, k as f32) * 0.4,
                stripe,
            );
        }
    }
    let s = n as u32 + 1;
    for i in 0..n as u32 {
        for k in 0..n as u32 {
            let v = i * s + k;
            cloth.quad(v, v + s, v + s + 1, v + 1);
        }
    }
    cloth.smooth_normals();
    if cloth.vertices[(s * s / 2) as usize].normal[1] < 0.0 {
        cloth.indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        cloth.smooth_normals();
    }
    canvas.on(Mat::Tarp).append(&cloth);
}

/// Canopy stretched from the drill to two poles, well above anyone's head.
fn awning(canvas: &mut Canvas, r: &mut Rng) {
    let drill = layout().drill;
    let over = |x: f32, z: f32, h: f32| Vec3::new(x, terrain::height(x, z) + h, z);
    let (a, b) = (over(-8.1, -168.9, 3.0), over(-7.2, -163.0, 3.1));
    cloth(
        canvas,
        [
            a,
            drill + Vec3::new(-0.75, 3.45, -1.0),
            drill + Vec3::new(-0.75, 3.55, 1.0),
            b,
        ],
        0.42,
        0.26,
        r,
    );
    for p in [a, b] {
        pole(canvas, p, (p - drill).with_y(0.0).normalize());
    }
}

/// Torn Syndicate pennants on the lamp masts.
fn pennants(canvas: &mut Canvas) {
    for lamp in [lamps()[1], lamps()[0]] {
        let top = lamp + Vec3::Y * 1.5;
        rod(canvas, Mat::Steel, lamp, top, 0.022);
        let mesh = canvas.on(Mat::Tarp);
        let dir = Vec3::new(-0.8, 0.0, 0.6);
        let steps = 8;
        let mut previous: Option<[u32; 2]> = None;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let wave = dir.cross(Vec3::Y) * (t * 6.0).sin() * 0.10 * t;
            let p = top + dir * 1.5 * t + wave - Vec3::Y * 0.16 * t * t;
            let half = 0.26 * (1.0 - 0.72 * t);
            let n = dir.cross(Vec3::Y).normalize();
            let pair = [-half, half]
                .map(|h| mesh.vertex(p + Vec3::Y * (h - 0.2), n, Vec2::new(t, h), RED_CLOTH));
            if let Some(q) = previous {
                mesh.quad(q[0], pair[0], pair[1], q[1]);
            }
            previous = Some(pair);
        }
    }
}

pub fn lights() -> Vec<PointLight> {
    let l = layout();
    let mut lights: Vec<PointLight> = lamps()
        .into_iter()
        .map(|p| {
            let toward = (l.drill - p).with_y(0.0).normalize_or(Vec3::Z);
            PointLight {
                position: p + toward * 0.45 - Vec3::Y * 0.1,
                radius: 6.5,
                color: HAZE_RED,
            }
        })
        .collect();
    lights.push(PointLight {
        position: l.drill + Vec3::new(0.0, 0.7, 0.0),
        radius: 8.0,
        color: HAZE_RED * 1.8,
    });
    lights
}

/// Syndicate airship seen over the temple. About 60 m long, bow towards +Z.
pub fn airship() -> Canvas {
    let mut canvas = Canvas::default();
    // Riveted envelope, faceted on purpose.
    let hull: Vec<Vec2> = [
        (0.4, -30.0),
        (3.4, -26.0),
        (6.4, -16.0),
        (7.6, -2.0),
        (7.2, 12.0),
        (5.2, 23.0),
        (2.4, 29.0),
        (0.2, 31.0),
    ]
    .map(|(x, y)| Vec2::new(x, y))
    .to_vec();
    let along = Mat4::from_rotation_x(FRAC_PI_2);
    lathe(
        canvas.on(Mat::Plate),
        along,
        &hull,
        14,
        RowUv::World,
        |a, _| if a.sin().abs() > 0.96 { 1.05 } else { 1.0 },
        |_| [0.55, 0.55, 0.58, 1.0],
    );
    for (y, w) in [(-16.0f32, 6.5f32), (-2.0, 7.7), (12.0, 7.3), (23.0, 5.3)] {
        let band = [
            (w, y - 0.5),
            (w + 0.35, y - 0.3),
            (w + 0.35, y + 0.3),
            (w, y + 0.5),
        ]
        .map(|(x, y)| Vec2::new(x, y));
        lathe(
            canvas.on(Mat::Copper),
            along,
            &band,
            14,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
    }
    let xf = Mat4::IDENTITY;
    // Gondola with a lit bridge and two gun decks.
    block(
        &mut canvas,
        Mat::Plate,
        xf,
        Vec3::new(0.0, -9.4, 2.0),
        Vec3::new(2.6, 1.7, 13.0),
        0.5,
    );
    block(
        &mut canvas,
        Mat::Steel,
        xf,
        Vec3::new(0.0, -8.0, 2.0),
        Vec3::new(3.4, 0.35, 15.0),
        0.15,
    );
    block(
        &mut canvas,
        Mat::Lantern,
        xf,
        Vec3::new(0.0, -9.0, 14.6),
        Vec3::new(2.1, 0.35, 0.6),
        0.05,
    );
    for s in [-1.0f32, 1.0] {
        for k in 0..7 {
            block(
                &mut canvas,
                Mat::RedAether,
                xf,
                Vec3::new(s * 2.62, -9.2, -8.0 + k as f32 * 3.0),
                Vec3::new(0.05, 0.28, 0.6),
                0.02,
            );
        }
        // Engine rings on outriggers.
        for z in [-14.0f32, 8.0] {
            let hub = Vec3::new(s * 13.0, -3.0, z);
            rod(
                &mut canvas,
                Mat::Steel,
                Vec3::new(s * 6.0, -1.0, z),
                hub,
                0.45,
            );
            rod(
                &mut canvas,
                Mat::Steel,
                Vec3::new(s * 5.6, -4.0, z),
                hub,
                0.35,
            );
            let ring = [
                (2.3, -0.9),
                (3.0, -0.6),
                (3.0, 0.6),
                (2.3, 0.9),
                (2.3, -0.9),
            ]
            .map(|(x, y)| Vec2::new(x, y));
            lathe(
                canvas.on(Mat::Plate),
                at(hub) * along,
                &ring,
                16,
                RowUv::World,
                |_, _| 1.0,
                |_| [0.7, 0.7, 0.7, 1.0],
            );
            let glow = [(2.2, -0.35), (0.3, -0.55)].map(|(x, y)| Vec2::new(x, y));
            lathe(
                canvas.on(Mat::RedAether),
                at(hub) * along,
                &glow,
                16,
                RowUv::World,
                |_, _| 1.0,
                |_| [1.0; 4],
            );
        }
    }
    // Tail fins.
    for i in 0..4 {
        let turn = Mat4::from_rotation_z(i as f32 * FRAC_PI_2 + PI * 0.25);
        let mut fin =
            Poly::span(Vec3::new(-0.18, 3.0, -31.0), Vec3::new(0.18, 12.5, -19.0)).hide(&[]);
        fin.clip_tagged(
            Vec3::new(0.0, 0.62, 0.78),
            Vec3::new(0.0, 0.62, 0.78).dot(Vec3::new(0.0, 12.5, -28.0)),
            Tag::Skin,
        );
        fin.emit(canvas.on(Mat::Plate), turn, &steel(0.06));
        block(
            &mut canvas,
            Mat::Copper,
            turn,
            Vec3::new(0.0, 9.0, -30.9),
            Vec3::new(0.3, 3.4, 0.25),
            0.05,
        );
    }
    canvas
}

/// Demolition charge braced between two claws along X, so it fits a wall on either side (0.2 m
/// away from the centre).
pub fn charge() -> Canvas {
    let mut canvas = Canvas::default();
    let id = Mat4::IDENTITY;
    let tube = |x: f32, y: f32| Vec2::new(x, y);
    for i in 0..4 {
        let a = (i as f32 + 0.5) * FRAC_PI_2;
        let p = at(Vec3::new(a.sin(), 0.0, a.cos()) * 0.082);
        let cell = [
            tube(0.048, -0.21),
            tube(0.055, -0.18),
            tube(0.055, 0.18),
            tube(0.048, 0.21),
            tube(0.001, 0.215),
        ];
        lathe(
            canvas.on(Mat::Copper),
            p,
            &cell,
            12,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
        for y in [-0.09f32, 0.09] {
            let band = [tube(0.0575, y - 0.022), tube(0.0575, y + 0.022)];
            lathe(
                canvas.on(Mat::RedAether),
                p,
                &band,
                12,
                RowUv::World,
                |_, _| 1.0,
                |_| [1.0; 4],
            );
        }
    }
    for y in [-0.15f32, 0.0, 0.15] {
        block(
            &mut canvas,
            Mat::Steel,
            id,
            Vec3::new(0.0, y, 0.0),
            Vec3::new(0.148, 0.020, 0.148),
            0.010,
        );
    }
    block(
        &mut canvas,
        Mat::Plate,
        id,
        Vec3::new(0.0, 0.245, 0.0),
        Vec3::new(0.10, 0.035, 0.10),
        0.012,
    );
    Poly::cuboid(Vec3::new(0.055, 0.014, 0.055)).emit(
        canvas.on(Mat::Lantern),
        at(Vec3::Y * 0.292),
        &steel(0.004),
    );
    for s in [-1.0f32, 1.0] {
        for y in [-0.13f32, 0.13] {
            let arm = at(Vec3::new(s * 0.17, y, 0.0))
                * Mat4::from_quat(Quat::from_rotation_z(s * y.signum() * 0.35));
            block(
                &mut canvas,
                Mat::Steel,
                arm,
                Vec3::ZERO,
                Vec3::new(0.055, 0.018, 0.045),
                0.008,
            );
            block(
                &mut canvas,
                Mat::Plate,
                id,
                Vec3::new(s * 0.212, y * 1.15, 0.0),
                Vec3::new(0.010, 0.055, 0.075),
                0.004,
            );
        }
    }
    canvas
}
