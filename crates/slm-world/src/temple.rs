//! Temple of Dawn: facade, hall, arena, regulator and the tower of the last vista.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::math::{Rng, smoothstep};
use slm_level::{Solid, layout};

use crate::dress::pier_shaft;
use crate::garden::turf;
use crate::kit::noise::noise2;
use crate::kit::poly::{NX, NY, NZ, PX, PY};
use crate::kit::{
    Canvas, Mat, Mesh, Moulding, Poly, RowUv, Skin, Tag, arc_path, at, at_yaw, basis, lathe,
    moulding, sdf, sweep,
};
use crate::masonry::{
    Arch, ColumnSpec, Facing, Opening, column, cornice, crown_profile, rosette, stone_tint,
};
use crate::organic::{boulder, circle, hanging_rock, ivy_curtain, root, rune, stroke};
use crate::ornament::{crystal, feather, hoop};

/// Walking level in front of the facade and inside the temple.
const FLOOR: f32 = 4.0;
/// Centre of the statue niches, measured from the axis.
const NICHE_X: f32 = 10.5;
const NICHE_RADIUS: f32 = 1.75;
const NICHE_FOOT: f32 = 6.3;
const NICHE_SPRING: f32 = 11.1;

pub fn build() -> Canvas {
    let mut canvas = Canvas::default();
    let r = &mut Rng::new(0x7E3F);
    crown(&mut canvas, r);
    hall(&mut canvas, r);
    regulator(&mut canvas, r);
    exit(&mut canvas, r);
    tower(&mut canvas, r);
    towers_behind(&mut canvas, r);
    balcony_islets(&mut canvas, r);
    let extent = |a: f32| {
        let d = Vec2::from_angle(a).abs();
        (18.0 / d.x.max(1e-3)).min(8.5 / d.y.max(1e-3)).min(17.0)
    };
    hanging_rock(
        &mut canvas,
        Vec3::new(0.0, 0.6, -189.5),
        &extent,
        24.0,
        54,
        r,
    );
    canvas
}

/// Placement of the two niche statues.
pub fn statue_places() -> Vec<Mat4> {
    [-1.0f32, 1.0]
        .map(|s| {
            at(Vec3::new(s * NICHE_X, NICHE_FOOT + 0.42, -183.0))
                * Mat4::from_scale(Vec3::splat(2.62))
        })
        .to_vec()
}

fn stone(r: &mut Rng, bevel: f32) -> Skin {
    Skin::tinted(stone_tint(r), bevel).shuffled(r)
}

/// One half of the facade. Everything a hand could reach stays behind the collider face.
pub fn facade(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let c = solid.position;
    let s = c.x.signum();
    let (width, height) = (h.x * 2.0, h.y * 2.0);
    let front = c.z + h.z;
    // Distances from the axis become x inside the face frame.
    let origin_x = c.x - h.x;
    let local = |x: f32| s * x - origin_x;
    let frame = at(Vec3::new(origin_x, c.y - h.y, front - 0.30));
    let niche = Opening {
        center: Vec2::new(local(NICHE_X), NICHE_SPRING),
        radius: NICHE_RADIUS + 0.42,
        bottom: NICHE_FOOT,
    };
    Facing {
        frame,
        size: Vec2::new(width, height),
        course: 0.60,
        block: (0.9, 1.7),
        depth: 0.35,
        relief: 0.05,
        missing: 0.004,
        span: &|_| (1.8, height),
        openings: &[niche],
        tint: Vec3::new(1.02, 1.0, 0.97),
        thick: false,
    }
    .build(canvas, r);
    // Back face towards the hall.
    Facing {
        frame: at(Vec3::new(c.x + h.x, c.y - h.y, c.z - h.z)) * Mat4::from_rotation_y(PI),
        size: Vec2::new(width, height),
        course: 0.60,
        block: (0.9, 1.7),
        depth: 0.35,
        relief: 0.05,
        missing: 0.0,
        span: &|_| (1.8, height),
        openings: &[],
        tint: Vec3::splat(0.96),
        thick: false,
    }
    .build(canvas, r);
    let core = |x0: f32, x1: f32, y0: f32, y1: f32| {
        let (a, b) = (s * x0, s * x1);
        Poly::span(
            Vec3::new(a.min(b), y0, c.z - h.z + 0.2),
            Vec3::new(a.max(b), y1, front - 0.45),
        )
    };
    let dark = Skin::tinted(Vec3::splat(0.7), 0.0);
    let wide = NICHE_RADIUS + 0.35;
    for (x0, x1, y0, y1) in [
        (2.75, NICHE_X - wide, 0.5, 14.9),
        (NICHE_X + wide, 16.95, 0.5, 14.9),
        (NICHE_X - wide, NICHE_X + wide, 0.5, NICHE_FOOT - 0.05),
        (
            NICHE_X - wide,
            NICHE_X + wide,
            NICHE_SPRING + NICHE_RADIUS + 0.3,
            14.9,
        ),
    ] {
        core(x0, x1, y0, y1).emit(canvas.on(Mat::Ashlar), Mat4::IDENTITY, &dark);
    }
    niche_shell(canvas, Vec3::new(s * NICHE_X, 0.0, front - 0.32), r);

    // Giant order: gate jamb, two pilasters framing the statue and a corner pier.
    let floor = FLOOR - (c.y - h.y);
    for (x, w, proud) in [
        (3.55f32, 1.7f32, 0.0f32),
        (7.75, 0.95, 0.06),
        (13.25, 0.95, 0.06),
        (16.45, 1.1, 0.0),
    ] {
        let x = local(x);
        let mut y = 1.8;
        while y < 13.0 {
            let tall = if y < floor + 0.7 {
                floor + 0.75 - y
            } else {
                1.02f32.min(13.05 - y)
            };
            if tall > 0.05 {
                let grow = if y < floor + 0.7 { 0.12 } else { 0.0 };
                let mut p = Poly::span(
                    Vec3::new(x - w * 0.5 - grow, y + 0.005, -0.1),
                    Vec3::new(x + w * 0.5 + grow, y + tall - 0.005, 0.30 - proud),
                );
                p = p.hide(&[NZ]);
                p.chip((r.unit() < 0.12) as usize, 0.14, r);
                p.emit(canvas.on(Mat::Stone), frame, &stone(r, 0.035));
            }
            y += tall.max(0.05);
        }
        // Sunk panel with a running plait on every pilaster.
        let z = 0.30 - proud + 0.006;
        let mesh = canvas.on(Mat::Trim);
        let half = w * 0.27;
        let (y0, y1) = (floor + 1.1, 12.0);
        let n = frame.transform_vector3(Vec3::Z);
        let steps = 8;
        let mut previous: Option<[u32; 2]> = None;
        for i in 0..=steps {
            let y = y0 + (y1 - y0) * i as f32 / steps as f32;
            let pair = [-half, half].map(|dx| {
                let t = if dx < 0.0 { 0.0 } else { 1.0 };
                mesh.vertex(
                    frame.transform_point3(Vec3::new(x + dx, y, z)),
                    n,
                    Vec2::new(
                        y * 0.5 / (2.0 * half),
                        RowUv::Frieze(if w > 1.3 { 2 } else { 0 }).v(t, 0.0),
                    ),
                    [1.0; 4],
                )
            });
            if let Some(q) = previous {
                mesh.quad(q[0], q[1], pair[1], pair[0]);
            }
            previous = Some(pair);
        }
        // A carved flower above the vertical plait sits in the flared capital.
        let cap = frame * at(Vec3::new(x, 12.0, 0.30 - proud));
        let corners = std::array::from_fn(|i| {
            let (half, y, reach) = if i & 2 == 0 {
                (w * 0.44, 0.07, 0.045)
            } else {
                (w * 0.5 + 0.048, 1.06, 0.15)
            };
            Vec3::new(
                if i & 1 == 0 { -half } else { half },
                y,
                if i & 4 == 0 { -0.18 } else { reach },
            )
        });
        Poly::hexahedron(corners).hide(&[NZ]).emit(
            canvas.on(Mat::Stone),
            cap,
            &Skin::tinted(Vec3::new(1.0, 0.96, 0.89), 0.042),
        );
        rosette(
            canvas,
            cap * at(Vec3::new(0.0, 0.57, 0.098)) * Mat4::from_rotation_x(0.106),
            0.39,
        );
        for (y, tall, grow) in [(13.05, 0.16, 0.07), (13.21, 0.20, 0.14)] {
            let p = Poly::span(
                Vec3::new(x - w * 0.5 - grow, y, -0.1),
                Vec3::new(x + w * 0.5 + grow, y + tall, 0.30 + grow - proud),
            );
            p.emit(canvas.on(Mat::Stone), frame, &stone(r, 0.03));
        }
    }
    // Winged crest on the outer panel, sunk behind the pilaster plane.
    crest(
        canvas,
        frame * at(Vec3::new(local(14.85), 9.6, 0.02)),
        1.0,
        r,
    );
    ring_mechanism(canvas, s, front, r);
    let (a, b) = (
        Vec3::new(c.x - h.x, 0.0, front),
        Vec3::new(c.x + h.x, 0.0, front),
    );
    entablature(canvas, a, b, r);
    for _ in 0..3 {
        let x = r.range(11.0, 16.5) * s;
        ivy_curtain(
            canvas,
            Vec3::new(x, 14.6, front + 0.28),
            Vec3::Z,
            r.range(1.5, 2.3),
            r.range(2.0, 4.6),
            r,
        );
    }
}

/// Frieze and cornice that run across the whole front.
fn entablature(canvas: &mut Canvas, a: Vec3, b: Vec3, r: &mut Rng) {
    let y = |v: f32| Vec3::Y * v;
    let band = [Vec2::ZERO, Vec2::new(0.0, 0.72)];
    let count = (a.distance(b) / 2.0).round().max(1.0) as usize;
    for i in 0..count {
        let q = |k: usize| a.lerp(b, k as f32 / count as f32) + y(13.42) + Vec3::Z * 0.12;
        let path = [(q(i), Vec3::Z), (q(i + 1), Vec3::Z)];
        moulding(
            canvas.on(Mat::Trim),
            &Moulding {
                path: &path,
                profile: &band,
                up: Vec3::Y,
                uv: RowUv::Frieze(3),
                color: [1.0; 4],
                caps: false,
            },
        );
    }
    let bed = [
        Vec2::new(-0.2, 0.0),
        Vec2::new(0.16, 0.0),
        Vec2::new(0.20, 0.10),
        Vec2::new(-0.2, 0.10),
    ];
    cornice(
        canvas,
        a + y(13.36),
        b + y(13.36),
        Vec3::Z,
        &bed,
        (Mat::Stone, RowUv::World),
        0.0,
        r,
    );
    cornice(
        canvas,
        a + y(14.14),
        b + y(14.14),
        Vec3::Z,
        &crown_profile(0.86, 0.62),
        (Mat::Stone, RowUv::World),
        0.03,
        r,
    );
    let (lo, hi) = (a.x.min(b.x), a.x.max(b.x));
    // Dentils project from the backing course to support the overhanging drip.
    // Each bay gets a whole number, with a half joint at either end.
    let pitch = (hi - lo) / (3 * count) as f32;
    for i in 0..3 * count {
        let x = lo + (i as f32 + 0.5) * pitch;
        Poly::span(
            Vec3::new(x - 0.28 * pitch, 14.09, a.z - 0.03),
            Vec3::new(x + 0.28 * pitch, 14.62, a.z + 0.44),
        )
        .hide(&[NZ, PY])
        .emit(
            canvas.on(Mat::Stone),
            Mat4::IDENTITY,
            &Skin::tinted(Vec3::new(1.0, 0.965, 0.91), 0.035),
        );
    }
    let cap = Poly::span(
        Vec3::new(lo, 13.4, a.z - 2.3),
        Vec3::new(hi, 15.0, a.z + 0.10),
    );
    cap.emit(
        canvas.on(Mat::Ashlar),
        Mat4::IDENTITY,
        &Skin::tinted(Vec3::splat(0.85), 0.02),
    );
}

/// Curved recess behind a statue: half cylinder with a shell-shaped semidome.
fn niche_shell(canvas: &mut Canvas, axis: Vec3, r: &mut Rng) {
    let mesh = canvas.on(Mat::Ashlar);
    let (depth, radius) = (1.45, NICHE_RADIUS);
    let cols = 16;
    let rows = 8;
    let point = |i: usize, k: usize| {
        let a = PI * k as f32 / cols as f32;
        let (x, z) = (-a.cos() * radius, -a.sin() * depth);
        if i <= 2 {
            Vec3::new(
                x,
                NICHE_FOOT + (NICHE_SPRING - NICHE_FOOT) * i as f32 / 2.0,
                z,
            )
        } else {
            let e = (i - 2) as f32 / (rows - 2) as f32 * FRAC_PI_2;
            Vec3::new(x * e.cos(), NICHE_SPRING + radius * e.sin(), z * e.cos())
        }
    };
    let base = mesh.vertices.len() as u32;
    for i in 0..=rows {
        for k in 0..=cols {
            let p = point(i, k);
            let n = Vec3::new(
                -p.x / radius,
                if i > 2 {
                    -(p.y - NICHE_SPRING) / radius
                } else {
                    0.0
                },
                -p.z / depth,
            )
            .normalize_or(Vec3::Z);
            // Scallops of the shell show as painted shade.
            let shade = 0.80 + if i > 2 && k % 2 == 0 { 0.12 } else { 0.0 };
            mesh.vertex(
                axis + p,
                n,
                Vec2::new(k as f32 / cols as f32 * 4.5, -p.y),
                [shade, shade * 0.99, shade * 0.97, 1.0],
            );
        }
    }
    let stride = cols as u32 + 1;
    for i in 0..rows as u32 {
        for k in 0..cols as u32 {
            let v = base + i * stride + k;
            mesh.quad(v, v + 1, v + 1 + stride, v + stride);
        }
    }
    let ring = at(axis.with_y(NICHE_SPRING));
    Arch::full(ring, radius, 0.44, (-0.35, 0.22))
        .carved(0)
        .build(canvas, r);
    // Jambs, sill and pedestal.
    for s in [-1.0f32, 1.0] {
        let x = axis.x + s * (radius + 0.21);
        let p = Poly::span(
            Vec3::new(x - 0.21, NICHE_FOOT, axis.z - 0.35),
            Vec3::new(x + 0.21, NICHE_SPRING, axis.z + 0.20),
        );
        p.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.03));
        let cap = Poly::span(
            Vec3::new(x - 0.27, NICHE_SPRING - 0.22, axis.z - 0.35),
            Vec3::new(x + 0.27, NICHE_SPRING, axis.z + 0.26),
        );
        cap.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.03));
    }
    let sill = Poly::span(
        Vec3::new(axis.x - radius - 0.55, NICHE_FOOT - 0.32, axis.z - 1.5),
        Vec3::new(axis.x + radius + 0.55, NICHE_FOOT, axis.z + 0.30),
    );
    sill.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.05));
    let plinth = [
        (1.10, 0.0),
        (1.10, 0.12),
        (0.98, 0.18),
        (0.98, 0.34),
        (1.06, 0.42),
        (0.2, 0.43),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        canvas.on(Mat::Stone),
        at(Vec3::new(axis.x, NICHE_FOOT, axis.z - 0.38))
            * Mat4::from_scale(Vec3::new(1.0, 1.0, 0.72)),
        &plinth,
        28,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
}

/// Emblem of the Order: lozenge between two wings inside a broken ring. About 2.4 m tall.
fn crest(canvas: &mut Canvas, frame: Mat4, scale: f32, r: &mut Rng) {
    let frame = frame * Mat4::from_scale(Vec3::splat(scale));
    let mesh = &mut Mesh::default();
    for s in [-1.0f32, 1.0] {
        for k in 0..6 {
            let f = k as f32;
            let root = Vec3::new(s * (0.16 + 0.02 * f), 0.42 - 0.17 * f, 0.02);
            let a = 1.25 - 0.24 * f;
            let tip = root
                + Vec3::new(
                    s * a.cos().abs().max(0.25) * (0.75 + 0.05 * f),
                    a.sin() * (1.35 - 0.17 * f),
                    0.05,
                );
            feather(mesh, root, tip, Vec3::Z, 0.13, 0.07);
        }
    }
    canvas.on(Mat::Stone).place(mesh, frame);
    let mut gem = Poly::cuboid(Vec3::new(0.16, 0.44, 0.10));
    for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let n = Vec3::new(x * 0.44, y * 0.16, 0.12).normalize();
        gem.clip_tagged(n, n.dot(Vec3::new(0.0, y * 0.44, 0.0)), Tag::Skin);
    }
    gem.emit(
        canvas.on(Mat::Crystal),
        frame * at(Vec3::Z * 0.06),
        &Skin {
            bevel: 0.012,
            ..Skin::default()
        },
    );
    let ring = canvas.on(Mat::Glyph);
    let arc: Vec<Vec2> = (0..=26)
        .map(|i| Vec2::from_angle(FRAC_PI_2 + 0.5 + (TAU - 1.0) * i as f32 / 26.0) * 0.78)
        .collect();
    stroke(ring, frame * at(Vec3::Z * 0.012), &arc, 0.030, false);
    let _ = r;
}

/// Guide rails and bracket of the counterweights. Only the western ring survived; the eastern
/// chain hangs torn.
fn ring_mechanism(canvas: &mut Canvas, s: f32, front: f32, r: &mut Rng) {
    let ring = layout().gate_ring;
    let x = s * ring.x.abs();
    // Recessed shaft with two silver rails and a seam of light that leads up to the ring.
    let back = front - 0.27;
    for dx in [-0.62f32, 0.62] {
        let p = Poly::span(
            Vec3::new(x + dx - 0.09, 5.2, back),
            Vec3::new(x + dx + 0.09, 12.6, back + 0.14),
        );
        p.emit(
            canvas.on(Mat::Silver),
            Mat4::IDENTITY,
            &Skin::tinted(Vec3::splat(0.9), 0.02),
        );
    }
    let frame = at(Vec3::new(x, 0.0, back + 0.012));
    let mesh = canvas.on(if s < 0.0 { Mat::Glyph } else { Mat::Aether });
    if s < 0.0 {
        for k in 0..6 {
            let y = 5.8 + k as f32 * 0.72;
            stroke(
                mesh,
                frame,
                &[
                    Vec2::new(-0.26, y),
                    Vec2::new(0.0, y + 0.24),
                    Vec2::new(0.26, y),
                ],
                0.06,
                false,
            );
        }
    } else {
        rune(mesh, frame * at(Vec3::Y * 9.0), 0.8, 3);
    }
    // Bracket: a winged corbel high above the ring.
    let y = ring.y + 1.75;
    let reach = ring.z - front;
    let arm = [
        Vec3::new(x, y - 0.9, front - 0.3),
        Vec3::new(x, y - 0.35, front + reach * 0.35),
        Vec3::new(x, y, front + reach),
    ];
    sweep(
        canvas.on(Mat::Sculpted),
        &arm,
        8,
        |t| 0.24 - 0.08 * t,
        |_, _| [1.0; 4],
    );
    let block = Poly::span(
        Vec3::new(x - 0.42, y - 0.1, front - 0.3),
        Vec3::new(x + 0.42, y + 0.28, front + reach + 0.30),
    );
    block.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.05));
    let wheel = at(Vec3::new(x, y - 0.25, front + reach)) * Mat4::from_rotation_z(FRAC_PI_2);
    hoop(canvas.on(Mat::Gold), wheel, 0.22, Vec2::new(0.05, 0.09), 20);
    if s > 0.0 {
        chain(
            canvas.on(Mat::Silver),
            Vec3::new(x, y - 0.45, front + reach),
            Vec3::new(x + 0.03, y - 1.55, front + reach),
            0.075,
        );
    }
}

/// Links alternate their plane like a real chain.
pub fn chain(mesh: &mut Mesh, from: Vec3, to: Vec3, size: f32) {
    let length = from.distance(to);
    let pitch = size * 1.55;
    let count = (length / pitch).floor() as usize;
    let down = basis(from, to - from, Vec3::X);
    for i in 0..count {
        let turn = if i % 2 == 0 { 0.0 } else { FRAC_PI_2 };
        let xf = down * at(Vec3::Z * (i as f32 + 0.5) * pitch) * Mat4::from_rotation_z(turn);
        let path: Vec<Vec3> = (0..=10)
            .map(|k| {
                let a = k as f32 / 10.0 * TAU;
                xf.transform_point3(Vec3::new(a.cos() * size * 0.55, 0.0, a.sin() * size))
            })
            .collect();
        sweep(mesh, &path, 5, |_| size * 0.19, |_, _| [1.0; 4]);
    }
}

/// Beam over the gate. The slab slides into a slot behind it.
pub fn lintel(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let c = solid.position;
    let (y0, front) = (c.y - h.y, c.z + h.z);
    // Two leaves leave a slot for the raised gate.
    for (z0, z1) in [(front - 0.55, front - 0.02), (c.z - h.z, front - 1.85)] {
        for (a, b) in [(-2.75f32, -0.75f32), (-0.74, 0.74), (0.75, 2.75)] {
            let mut p = Poly::span(Vec3::new(a, y0, z0), Vec3::new(b, y0 + 1.5, z1));
            p.chip((r.unit() < 0.4) as usize, 0.10, r);
            p.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.045));
        }
        let p = Poly::span(
            Vec3::new(-2.75, y0 + 1.5, z0 + 0.05),
            Vec3::new(2.75, 14.95, z1 - 0.05),
        );
        p.emit(
            canvas.on(Mat::Ashlar),
            Mat4::IDENTITY,
            &Skin::tinted(Vec3::splat(0.92), 0.02),
        );
    }
    let band = [Vec2::ZERO, Vec2::new(0.0, 0.62)];
    let path = [
        (Vec3::new(-2.7, y0 + 0.42, front - 0.008), Vec3::Z),
        (Vec3::new(2.7, y0 + 0.42, front - 0.008), Vec3::Z),
    ];
    moulding(
        canvas.on(Mat::Trim),
        &Moulding {
            path: &path,
            profile: &band,
            up: Vec3::Y,
            uv: RowUv::Frieze(1),
            color: [1.0; 4],
            caps: false,
        },
    );
    let lip = crown_profile(0.34, 0.22);
    cornice(
        canvas,
        Vec3::new(-2.9, y0 + 1.5, front),
        Vec3::new(2.9, y0 + 1.5, front),
        Vec3::Z,
        &lip,
        (Mat::Stone, RowUv::World),
        0.0,
        r,
    );
    entablature(
        canvas,
        Vec3::new(-2.7, 0.0, front),
        Vec3::new(2.7, 0.0, front),
        r,
    );
    crest(
        canvas,
        at(Vec3::new(0.0, y0 + 2.42, front - 0.02)) * Mat4::from_scale(Vec3::new(1.0, 1.0, 1.4)),
        0.62,
        r,
    );
    // Reveal of the opening: a silver frame with a thin seam of light.
    for s in [-1.0f32, 1.0] {
        let x = s * 2.70;
        let p = Poly::span(
            Vec3::new(x - 0.04, FLOOR, front - 0.62),
            Vec3::new(x + 0.04, y0, front - 0.40),
        );
        p.emit(
            canvas.on(Mat::Silver),
            Mat4::IDENTITY,
            &Skin::tinted(Vec3::splat(0.95), 0.015),
        );
    }
}

/// Attic over the entablature: broken pediment and the ring of the Meridian against the sky.
fn crown(canvas: &mut Canvas, r: &mut Rng) {
    let front = -182.35;
    for s in [-1.0f32, 1.0] {
        // Stepped parapet that has lost pieces towards the corners.
        for i in 0..11 {
            let x = s * (3.6 + i as f32 * 1.25);
            let tall = 2.9
                - i as f32 * 0.20
                - if r.unit() < 0.35 {
                    r.range(0.4, 1.4)
                } else {
                    0.0
                };
            if tall < 0.4 {
                continue;
            }
            let rows = (tall / 0.6).ceil() as usize;
            for k in 0..rows {
                let y = 15.0 + k as f32 * tall / rows as f32;
                let mut p = Poly::span(
                    Vec3::new(x - 0.62, y + 0.005, front - 1.5),
                    Vec3::new(
                        x + 0.62,
                        y + tall / rows as f32 - 0.005,
                        front - r.range(0.0, 0.08),
                    ),
                );
                p.chip(
                    if k + 1 == rows {
                        2
                    } else {
                        (r.unit() < 0.1) as usize
                    },
                    0.22,
                    r,
                );
                p.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.04));
            }
        }
        let rail = [
            Vec2::new(0.0, 0.0),
            Vec2::new(0.14, 0.04),
            Vec2::new(0.14, 0.14),
            Vec2::new(0.0, 0.18),
        ];
        cornice(
            canvas,
            Vec3::new(s * 3.2, 16.2, front),
            Vec3::new(s * 9.5, 16.2, front),
            Vec3::Z,
            &rail,
            (Mat::Stone, RowUv::World),
            0.15,
            r,
        );
        // Kneeling wings on the corners of the attic.
        for k in 0..7 {
            let f = k as f32;
            let root = Vec3::new(
                s * (4.1 + 0.10 * f),
                17.3 - 0.20 * f,
                front - 0.75 + 0.05 * f,
            );
            let a = 1.30 - 0.21 * f;
            let tip = root
                + Vec3::new(
                    s * a.cos() * (3.4 - 0.12 * f),
                    a.sin() * (4.4 - 0.45 * f) + 0.2,
                    0.0,
                );
            feather(canvas.on(Mat::Stone), root, tip, Vec3::Z, 0.42, 0.20);
        }
    }
    // Central block hides the raised gate; the ring grows out of it.
    let block = Poly::span(
        Vec3::new(-3.2, 15.0, front - 1.95),
        Vec3::new(3.2, 17.4, front - 0.02),
    );
    block.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.08));
    let panel = [Vec2::ZERO, Vec2::new(0.0, 0.9)];
    let path = [
        (Vec3::new(-2.9, 15.7, front - 0.008), Vec3::Z),
        (Vec3::new(2.9, 15.7, front - 0.008), Vec3::Z),
    ];
    moulding(
        canvas.on(Mat::Trim),
        &Moulding {
            path: &path,
            profile: &panel,
            up: Vec3::Y,
            uv: RowUv::Frieze(2),
            color: [1.0; 4],
            caps: false,
        },
    );
    let ring = Vec3::new(0.0, 20.6, front - 0.95);
    great_ring(
        canvas,
        at(ring) * Mat4::from_rotation_x(FRAC_PI_2),
        3.4,
        0.42,
        (0.35, TAU - 0.35),
        r,
    );
    crystal(canvas, ring - Vec3::Y * 1.25, Vec3::Y, 2.5, 0.52, r);
}

/// Segmented stone ring bound with gold and split by a seam of aether. Lies in the XZ plane of
/// `xf`; `span` leaves part of it broken away.
pub fn great_ring(
    canvas: &mut Canvas,
    xf: Mat4,
    radius: f32,
    width: f32,
    span: (f32, f32),
    r: &mut Rng,
) {
    let count = ((radius * (span.1 - span.0)) / (width * 2.6))
        .round()
        .max(6.0) as usize;
    let step = (span.1 - span.0) / count as f32;
    let dir = |a: f32| Vec3::new(a.sin(), 0.0, a.cos());
    for i in 0..count {
        let (a0, a1) = (span.0 + i as f32 * step, span.0 + (i + 1) as f32 * step);
        let gap = step * 0.018;
        let corners = std::array::from_fn(|c| {
            let a = if c & 1 > 0 { a1 - gap } else { a0 + gap };
            dir(a) * (radius + if c & 4 > 0 { width } else { -width })
                + Vec3::Y * width * if c & 2 > 0 { 0.62 } else { -0.62 }
        });
        let mut p = Poly::hexahedron(corners);
        if (i == 0 || i + 1 == count) && span.1 - span.0 < TAU - 0.05 {
            p.chip(3, width * 0.9, r);
        }
        p.emit(
            canvas.on(Mat::Stone),
            xf,
            &Skin {
                wear: 0.04,
                ..stone(r, width * 0.10)
            },
        );
        if i % 3 == 1 {
            // Gold clasp.
            let mid = (a0 + a1) * 0.5;
            let clasp = xf
                * basis(
                    dir(mid) * radius,
                    dir(mid + 0.01) - dir(mid - 0.01),
                    Vec3::Y,
                );
            let q = Poly::cuboid(Vec3::new(width * 1.10, width * 0.72, width * 0.16));
            q.emit(
                canvas.on(Mat::Gold),
                clasp,
                &Skin {
                    bevel: width * 0.06,
                    ..Skin::default()
                },
            );
        }
    }
    // Light runs along both faces.
    let steps = (count * 3).max(24);
    for (face, turn) in [(1.0f32, 0.0f32), (-1.0, PI)] {
        let frame = xf
            * Mat4::from_rotation_z(turn)
            * Mat4::from_cols(
                Vec3::X.extend(0.0),
                Vec3::NEG_Z.extend(0.0),
                Vec3::Y.extend(0.0),
                (Vec3::Y * (width * 0.62 + 0.012)).extend(1.0),
            );
        let points: Vec<Vec2> = (0..=steps)
            .map(|k| {
                let a = span.0 + 0.04 + (span.1 - span.0 - 0.08) * k as f32 / steps as f32;
                Vec2::new(a.sin() * face, -a.cos()) * radius
            })
            .collect();
        stroke(canvas.on(Mat::Glyph), frame, &points, width * 0.16, false);
    }
}

fn hall(canvas: &mut Canvas, r: &mut Rng) {
    // Architraves over the columns and cross beams, with a torn ceiling between them.
    let top = 13.0;
    let beam = |canvas: &mut Canvas, min: Vec3, max: Vec3, r: &mut Rng| {
        let mut p = Poly::span(min, max);
        p.chip((r.unit() < 0.3) as usize, 0.2, r);
        p.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.05));
    };
    for s in [-1.0f32, 1.0] {
        let x = s * 4.6;
        for (z0, z1) in [(-187.0f32, -184.4f32), (-191.5, -187.0), (-195.2, -191.5)] {
            beam(
                canvas,
                Vec3::new(x - 0.55, top, z0 + 0.005),
                Vec3::new(x + 0.55, top + 0.9, z1 - 0.005),
                r,
            );
            let path = [
                (Vec3::new(x - s * 0.56, top + 0.15, z0), Vec3::X * -s),
                (Vec3::new(x - s * 0.56, top + 0.15, z1), Vec3::X * -s),
            ];
            moulding(
                canvas.on(Mat::Trim),
                &Moulding {
                    path: &path,
                    profile: &[Vec2::ZERO, Vec2::new(0.0, 0.6)],
                    up: Vec3::Y,
                    uv: RowUv::Frieze(0),
                    color: [1.0; 4],
                    caps: false,
                },
            );
        }
    }
    for (z, whole) in [(-187.0f32, true), (-191.5, false), (-195.0, true)] {
        let (a, b) = if whole {
            (-4.05f32, 4.05f32)
        } else {
            (-4.05, -1.4)
        };
        beam(
            canvas,
            Vec3::new(a, top + 0.05, z - 0.45),
            Vec3::new(b, top + 0.85, z + 0.45),
            r,
        );
    }
    for i in 0..12 {
        for k in 0..9 {
            let (x, z) = (-6.6 + i as f32 * 1.1, -195.4 + k as f32 * 1.23);
            // The hole follows the sun: light falls on the way to the arena.
            let hole = Vec2::new((x + 0.55 - 0.9) / 3.6, (z + 0.6 + 189.6) / 3.1).length();
            let ragged = noise2(Vec2::new(x * 0.7, z * 0.7), 55) * 0.28;
            if hole + ragged < 1.0 {
                continue;
            }
            let mut p = Poly::span(
                Vec3::new(x + 0.01, top + 0.9, z + 0.01),
                Vec3::new(x + 1.09, top + 1.3, z + 1.22),
            );
            if hole + ragged < 1.25 {
                p.chip(3, 0.35, r);
            }
            p.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.03));
        }
    }
    for i in 0..9 {
        let a = i as f32 / 9.0 * TAU;
        let p = Vec3::new(0.9 + a.cos() * 3.5, top + 0.9, -189.6 + a.sin() * 2.9);
        ivy_curtain(
            canvas,
            p,
            Vec3::new(-a.cos(), 0.0, -a.sin()),
            r.range(1.0, 1.8),
            r.range(1.6, 3.6),
            r,
        );
        root(canvas, p, Vec3::NEG_Y, r.range(1.5, 3.5), 0.05, r);
    }
    // Triumphal arch into the arena.
    let z = -195.5;
    let (radius, spring) = (5.05, 6.7);
    Arch::full(at(Vec3::new(0.0, spring, z)), radius, 0.85, (-0.55, 0.55))
        .carved(3)
        .build(canvas, r);
    for turn in [0.0f32, PI] {
        let frame = at_yaw(Vec3::new(0.0, FLOOR, z), turn) * at(Vec3::new(-7.6, 0.0, 0.42));
        Facing {
            frame,
            size: Vec2::new(15.2, 9.9),
            course: 0.6,
            block: (0.9, 1.6),
            depth: 0.42,
            relief: 0.05,
            missing: 0.0,
            span: &|x| {
                (
                    0.0,
                    9.9 - 1.2 * smoothstep(0.1, 0.8, noise2(Vec2::new(x * 0.5, 4.0), 12)).max(0.0),
                )
            },
            openings: &[Opening {
                center: Vec2::new(7.6, spring - FLOOR),
                radius: radius + 0.8,
                bottom: -1.0,
            }],
            tint: Vec3::ONE,
            thick: false,
        }
        .build(canvas, r);
    }
    for s in [-1.0f32, 1.0] {
        let x = s * (radius + 0.42);
        let p = Poly::span(
            Vec3::new(x - 0.42, FLOOR, z - 0.5),
            Vec3::new(x + 0.42, spring - 0.35, z + 0.5),
        );
        p.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.05));
        let cap = Poly::span(
            Vec3::new(x - 0.55, spring - 0.35, z - 0.62),
            Vec3::new(x + 0.55, spring, z + 0.62),
        );
        cap.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.05));
    }
}

/// Aether circuitry of the arena floor.
pub fn arena_inlay(canvas: &mut Canvas, c: Vec3) {
    let frame = Mat4::from_cols(
        Vec3::X.extend(0.0),
        Vec3::NEG_Z.extend(0.0),
        Vec3::Y.extend(0.0),
        (c + Vec3::Y * 0.012).extend(1.0),
    );
    let mesh = canvas.on(Mat::Aether);
    stroke(mesh, frame, &circle(Vec2::ZERO, 3.50, 72), 0.05, true);
    stroke(mesh, frame, &circle(Vec2::ZERO, 9.62, 120), 0.045, true);
    for i in 0..8 {
        let d = Vec2::from_angle((i as f32 + 0.5) * TAU / 8.0);
        stroke(mesh, frame, &[d * 4.42, d * 8.45], 0.04, false);
        stroke(mesh, frame, &[d * 9.75, d * 11.5], 0.04, false);
        let turn = Mat4::from_rotation_z(d.to_angle() - FRAC_PI_2);
        rune(
            mesh,
            frame * turn * at(Vec3::Y * 6.4) * at(Vec3::X * 0.0),
            1.2,
            i,
        );
    }
    let star: Vec<Vec2> = (0..16)
        .map(|i| Vec2::from_angle(i as f32 * TAU / 16.0) * if i % 2 == 0 { 3.2 } else { 1.0 })
        .collect();
    stroke(mesh, frame, &star, 0.04, true);
}

/// Frame around the regulator core: three nested rings held by ribs that spring from the columns.
fn regulator(canvas: &mut Canvas, r: &mut Rng) {
    let l = layout();
    let core = l.core;
    let tilt = Mat4::from_rotation_translation(
        Quat::from_rotation_z(0.16) * Quat::from_rotation_x(-0.10),
        core,
    );
    great_ring(canvas, tilt, 6.4, 0.46, (0.55, TAU - 0.35), r);
    let upright = Mat4::from_rotation_translation(
        Quat::from_rotation_y(0.5) * Quat::from_rotation_x(FRAC_PI_2 - 0.18),
        core,
    );
    hoop(
        canvas.on(Mat::Silver),
        upright,
        4.3,
        Vec2::new(0.11, 0.24),
        72,
    );
    hoop(
        canvas.on(Mat::Gold),
        upright,
        4.46,
        Vec2::new(0.05, 0.10),
        72,
    );
    let cross = Mat4::from_rotation_translation(
        Quat::from_rotation_y(-0.7) * Quat::from_rotation_x(FRAC_PI_2 + 0.35),
        core,
    );
    hoop(
        canvas.on(Mat::Silver),
        cross,
        3.35,
        Vec2::new(0.08, 0.17),
        60,
    );
    for i in 0..12 {
        // Graduations of the instrument.
        let a = i as f32 / 12.0 * TAU;
        let xf = upright * Mat4::from_rotation_y(a) * at(Vec3::Z * 4.3);
        Poly::cuboid(Vec3::new(0.05, 0.30, 0.18)).emit(
            canvas.on(Mat::Gold),
            xf,
            &Skin {
                bevel: 0.02,
                ..Skin::default()
            },
        );
    }
    for s in l
        .solids
        .iter()
        .filter(|s| s.name == "arena_column" && s.top() > 12.0)
    {
        let foot = Vec3::new(s.position.x, s.top(), s.position.z);
        let inward = (core - foot).with_y(0.0).normalize();
        let grip = core - inward * 6.4
            + Vec3::Y * ((core - inward * 6.4 - core).dot(Vec3::new(0.16, 0.0, 0.10)));
        let mid = foot.lerp(grip, 0.45) + Vec3::Y * 3.2;
        let path: Vec<Vec3> = (0..=14)
            .map(|k| {
                let t = k as f32 / 14.0;
                foot.lerp(mid, t).lerp(mid.lerp(grip, t), t)
            })
            .collect();
        sweep(
            canvas.on(Mat::Sculpted),
            &path,
            8,
            |t| 0.42 - 0.18 * t,
            |_, _| [1.0, 0.98, 0.94, 1.0],
        );
        for k in [3usize, 7, 11] {
            let node =
                basis(path[k], path[k + 1] - path[k], Vec3::Y) * Mat4::from_rotation_x(FRAC_PI_2);
            hoop(
                canvas.on(Mat::Gold),
                node,
                0.42 - 0.18 * k as f32 / 14.0,
                Vec2::new(0.05, 0.10),
                16,
            );
        }
        // Conduit under each rib carries light to the ring.
        let under: Vec<Vec3> = path
            .iter()
            .enumerate()
            .map(|(k, p)| *p - Vec3::Y * (0.47 - 0.18 * k as f32 / 14.0))
            .collect();
        sweep(
            canvas.on(Mat::Aether),
            &under,
            5,
            |_| 0.035,
            |_, _| [1.0; 4],
        );
    }
}

/// Door of the exit and the arch that frames Soren on his balcony.
fn exit(canvas: &mut Canvas, r: &mut Rng) {
    let z = -229.3;
    let (radius, spring) = (2.72, 5.9);
    Arch::full(at(Vec3::new(0.0, spring, z)), radius, 0.5, (-0.58, 0.58))
        .carved(3)
        .build(canvas, r);
    for turn in [0.0f32, PI] {
        Facing {
            frame: at_yaw(Vec3::new(0.0, FLOOR, z), turn) * at(Vec3::new(-3.4, 0.0, 0.50)),
            size: Vec2::new(6.8, 5.6),
            course: 0.56,
            block: (0.8, 1.4),
            depth: 0.48,
            relief: 0.04,
            missing: 0.0,
            span: &|_| (0.0, 5.6),
            openings: &[Opening {
                center: Vec2::new(3.4, spring - FLOOR),
                radius: radius + 0.46,
                bottom: -1.0,
            }],
            tint: Vec3::ONE,
            thick: false,
        }
        .build(canvas, r);
    }
    // Corbels under the balcony.
    for s in [-1.0f32, 1.0] {
        for z in [-231.2f32, -232.8, -234.4] {
            let x = s * 4.45;
            let p = Poly::span(
                Vec3::new(x - 0.5, 8.55, z - 0.22),
                Vec3::new(x + 0.5, 9.2, z + 0.22),
            );
            p.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.05));
        }
        let base = Vec3::new(s * 4.1, 9.9, -234.55);
        column(
            canvas,
            base,
            ColumnSpec {
                radius: 0.36,
                height: 4.4,
                whole: true,
                band: 1,
                remote: true,
            },
            r,
        );
    }
    let window = at(Vec3::new(0.0, 14.3, -234.55));
    Arch::full(window, 3.75, 0.62, (-0.36, 0.36))
        .carved(0)
        .broken(0.0, PI * 0.80)
        .build(canvas, r);
    Arch::full(window, 3.75, 0.62, (-0.36, 0.36))
        .carved(0)
        .broken(PI * 0.93, PI)
        .build(canvas, r);
}

/// Tower under the last balcony and the portico that frames Aurelia.
fn tower(canvas: &mut Canvas, r: &mut Rng) {
    let slab = layout()
        .solids
        .iter()
        .find(|s| s.name == "tower_balcony")
        .expect("layout has the tower")
        .position;
    let foot = 6.2;
    pier_shaft(
        canvas,
        Vec3::new(slab.x, foot, slab.z),
        Vec2::new(5.1, 6.5),
        -31.0,
        r,
    );
    // Machicolation: corbelled arches carry the wider platform.
    for (out, half, d) in [
        (Vec3::Z, 6.0f32, 7.5f32),
        (Vec3::NEG_Z, 6.0, 7.5),
        (Vec3::X, 7.5, 6.0),
        (Vec3::NEG_X, 7.5, 6.0),
    ] {
        let right = Vec3::Y.cross(out);
        let count = (half * 2.0 / 1.9).round() as usize;
        for i in 0..count {
            let x = -half + (i as f32 + 0.5) * half * 2.0 / count as f32;
            let origin = Vec3::new(slab.x, 5.55, slab.z) + right * x + out * (d - 0.45);
            let frame = Mat4::from_cols(
                right.extend(0.0),
                Vec3::Y.extend(0.0),
                out.extend(0.0),
                origin.extend(1.0),
            );
            Arch {
                frame,
                radius: 0.62,
                ring: 0.32,
                z: (-0.5, 0.42),
                from: 0.0,
                to: PI,
                stones: 5,
                carved: None,
            }
            .build(canvas, r);
            let p = Poly::span(
                Vec3::new(-0.95 - 0.30, -1.3, -0.5),
                Vec3::new(-0.95 + 0.30, 0.02, 0.35),
            );
            p.emit(canvas.on(Mat::Stone), frame, &stone(r, 0.05));
        }
    }
    let gate = basis(Vec3::new(0.0, -1.2, slab.z + 6.85), Vec3::Z, Vec3::Y);
    rune(canvas.on(Mat::Aether), gate, 4.2, 0);
    // Portico: an arch over the landing and one that frames the horizon.
    for (z, row) in [(-335.0f32, 0u32), (-346.0, 3)] {
        Arch::full(at(Vec3::new(0.0, 18.5, z)), 4.45, 0.72, (-0.48, 0.48))
            .carved(row)
            .build(canvas, r);
    }
    for s in [-1.0f32, 1.0] {
        let parts = if s < 0.0 {
            vec![(-345.4f32, -335.6f32)]
        } else {
            vec![(-345.4, -342.3), (-338.2, -335.6)]
        };
        for (z0, z1) in parts {
            let mut p = Poly::span(
                Vec3::new(s * 5.0 - 0.45, 18.5, z0),
                Vec3::new(s * 5.0 + 0.45, 19.35, z1),
            );
            p.chip(2, 0.3, r);
            p.emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone(r, 0.05));
            let path = [
                (Vec3::new(s * 4.54, 18.65, z0), Vec3::X * -s),
                (Vec3::new(s * 4.54, 18.65, z1), Vec3::X * -s),
            ];
            moulding(
                canvas.on(Mat::Trim),
                &Moulding {
                    path: &path,
                    profile: &[Vec2::ZERO, Vec2::new(0.0, 0.55)],
                    up: Vec3::Y,
                    uv: RowUv::Frieze(0),
                    color: [1.0; 4],
                    caps: false,
                },
            );
        }
        ivy_curtain(
            canvas,
            Vec3::new(s * 4.5, 18.6, -344.0),
            Vec3::X * -s,
            1.6,
            2.4,
            r,
        );
        ivy_curtain(
            canvas,
            Vec3::new(s * 3.9, 19.2, -345.4),
            Vec3::Z,
            1.4,
            2.0,
            r,
        );
    }
}

/// Islets with a blossom tree each on both sides of the balcony (see `garden::plants`).
fn balcony_islets(canvas: &mut Canvas, r: &mut Rng) {
    for (center, radius) in [
        (Vec3::new(-12.8, 8.4, -350.6), 3.3f32),
        (Vec3::new(15.6, 6.2, -358.2), 2.9),
    ] {
        hanging_rock(
            canvas,
            center - Vec3::Y * 0.3,
            &|a| radius * (1.0 + 0.12 * (a * 3.0).sin()),
            radius * 3.4,
            15,
            r,
        );
        turf(canvas, center, radius * 1.02, r);
        for i in 0..3 {
            let a = 1.1 + i as f32 * 2.3;
            boulder(
                canvas,
                center + Vec3::new(a.sin(), 0.02, a.cos()) * radius * 0.68,
                Vec3::new(0.6, 0.42, 0.5) * r.range(0.7, 1.1),
                r,
            );
        }
    }
}

/// Broken towers and pylons that give the temple its silhouette from the first terrace.
fn towers_behind(canvas: &mut Canvas, r: &mut Rng) {
    for (x, z, radius, height) in [
        (-14.5f32, -190.5f32, 3.4f32, 30.0f32),
        (14.5, -190.5, 3.4, 21.0),
    ] {
        round_tower(canvas, Vec3::new(x, 0.0, z), radius, height, r);
    }
    for i in 0..4 {
        let a = PI * 0.25 + i as f32 * FRAC_PI_2;
        let p = Vec3::new(a.sin() * 24.0, 0.0, -212.0 + a.cos() * 24.0);
        pylon(canvas, p, if i % 2 == 0 { 24.0 } else { 17.0 }, r);
    }
}

fn round_tower(canvas: &mut Canvas, base: Vec3, radius: f32, height: f32, r: &mut Rng) {
    let seed = (r.next_u64() & 0xffff) as u32;
    let course = 0.8;
    let rows = (height / course) as usize;
    for row in 0..rows {
        let y = row as f32 * course;
        let t = y / height;
        let radius = radius * (1.06 - 0.12 * t);
        let count = (radius * TAU / 1.35).round() as usize;
        let start = r.unit();
        for i in 0..count {
            let (a0, a1) = (
                (i as f32 + start) / count as f32 * TAU,
                (i as f32 + 1.0 + start) / count as f32 * TAU,
            );
            let mid = (a0 + a1) * 0.5;
            let crumble = height
                * (0.80 + 0.20 * noise2(Vec2::new(mid.sin() * 1.3, mid.cos() * 1.3), seed))
                - 1.5;
            // Slit windows in two rings.
            let slit = (row % 11 == 6 || row % 11 == 7) && i % 5 == 0;
            if y > crumble || slit {
                continue;
            }
            let corners = std::array::from_fn(|c| {
                let a = if c & 1 > 0 { a1 - 0.004 } else { a0 + 0.004 };
                let rad = if c & 4 > 0 {
                    radius - (i * 7 % 3) as f32 * 0.02
                } else {
                    radius - 0.5
                };
                Vec3::new(
                    a.sin() * rad,
                    y + if c & 2 > 0 { course - 0.01 } else { 0.0 },
                    a.cos() * rad,
                )
            });
            let mut p = Poly::hexahedron(corners);
            if y + course * 2.0 > crumble {
                p.chip((y + course > crumble) as usize * 2, 0.35, r);
            } else if !(5..=8).contains(&(row % 11)) {
                p = p.hide(&[NZ]).tag(&[PX, NX, PY, NY], Tag::Joint);
            }
            p.emit(canvas.on(Mat::Stone), at(base), &stone(r, 0.035));
        }
    }
    let well = [
        Vec2::new(radius * 0.86, 0.0),
        Vec2::new(radius * 0.80, height * 0.74),
    ];
    lathe(
        canvas.on(Mat::Ashlar),
        at(base),
        &well,
        24,
        RowUv::World,
        |_, _| 1.0,
        |_| [0.45, 0.45, 0.47, 1.0],
    );
    for y in [height * 0.36, height * 0.66] {
        let k = radius * (1.06 - 0.12 * y / height);
        let path = arc_path(base + Vec3::Y * y, k, 0.0, TAU, 32);
        moulding(
            canvas.on(Mat::Trim),
            &Moulding {
                path: &path,
                profile: &[Vec2::new(0.05, 0.0), Vec2::new(0.05, 0.75)],
                up: Vec3::Y,
                uv: RowUv::Frieze(3),
                color: [1.0; 4],
                caps: false,
            },
        );
        for (dy, reach) in [(-0.35, 0.3), (0.75, 0.42)] {
            let path = arc_path(base + Vec3::Y * (y + dy), k, 0.0, TAU, 32);
            moulding(
                canvas.on(Mat::Stone),
                &Moulding {
                    path: &path,
                    profile: &crown_profile(0.35, reach),
                    up: Vec3::Y,
                    uv: RowUv::World,
                    color: [1.0, 0.98, 0.94, 1.0],
                    caps: false,
                },
            );
        }
    }
}

/// Four-sided needle with a crystal tip that once fed the regulator.
fn pylon(canvas: &mut Canvas, base: Vec3, height: f32, r: &mut Rng) {
    let extent = |_: f32| 4.2;
    hanging_rock(canvas, base, &extent, 20.0, 16, r);
    let stages = 5;
    for i in 0..stages {
        let (t0, t1) = (i as f32 / stages as f32, (i + 1) as f32 / stages as f32);
        let w = |t: f32| 1.7 * (1.0 - 0.62 * t);
        let corners = std::array::from_fn(|c| {
            let t = if c & 2 > 0 { t1 } else { t0 };
            Vec3::new(
                if c & 1 > 0 { w(t) } else { -w(t) },
                height * t + if c & 2 > 0 { -0.04 } else { 0.04 },
                if c & 4 > 0 { w(t) } else { -w(t) },
            )
        });
        let mut p = Poly::hexahedron(corners);
        p.chip(1, 0.3, r);
        p.emit(
            canvas.on(Mat::Ashlar),
            at(base),
            &Skin {
                wear: 0.05,
                ..Skin::tinted(stone_tint(r) * 1.02, 0.10)
            },
        );
        for turn in 0..4 {
            let q = Mat4::from_rotation_y(turn as f32 * FRAC_PI_2);
            let mid = (t0 + t1) * 0.5;
            let face = at(base) * q * at(Vec3::new(0.0, height * mid, w(mid) + 0.03));
            if (i + turn) % 2 == 0 {
                rune(canvas.on(Mat::Aether), face, height * 0.12, i + turn);
            }
        }
    }
    crystal(canvas, base + Vec3::Y * height, Vec3::Y, 2.6, 0.55, r);
}

/// Winged guardian of the Order, 1.75 units tall without her wings, facing +Z.
pub fn valkyrie() -> Canvas {
    use sdf::{blend, cuboid, ellipsoid, feather as plume, limb};
    let v = Vec3::new;
    let field = move |p: Vec3| -> f32 {
        let q = v(p.x.abs(), p.y, p.z);
        // Pleated skirt.
        let a = p.x.atan2(p.z);
        let low = 1.0 - (p.y / 0.95).clamp(0.0, 1.0);
        let pleat = 0.022 * low * (a * 11.0 + (p.y * 3.0).sin() * 0.4).sin();
        let mut d = limb(p, v(0.0, 0.02, 0.0), v(0.0, 0.96, 0.0), 0.33, 0.135) - pleat;
        // Belt and tassets, cuirass.
        d = blend(
            d,
            ellipsoid(p, v(0.0, 0.97, 0.0), v(0.175, 0.055, 0.135)),
            0.02,
        );
        d = blend(
            d,
            ellipsoid(q, v(0.15, 0.86, 0.02), v(0.075, 0.13, 0.11)),
            0.02,
        );
        d = blend(
            d,
            limb(p, v(0.0, 1.03, 0.0), v(0.0, 1.27, 0.005), 0.115, 0.148),
            0.05,
        );
        d = blend(
            d,
            ellipsoid(q, v(0.068, 1.255, 0.085), v(0.075, 0.075, 0.065)),
            0.03,
        );
        // Gorget, neck, head and long hair.
        d = blend(
            d,
            limb(p, v(0.0, 1.38, 0.0), v(0.0, 1.50, 0.005), 0.068, 0.050),
            0.035,
        );
        d = blend(
            d,
            ellipsoid(p, v(0.0, 1.60, 0.018), v(0.076, 0.108, 0.092)),
            0.02,
        );
        let helmet = ellipsoid(p, v(0.0, 1.645, -0.008), v(0.098, 0.105, 0.112))
            .max(-(p.z - 0.055 + (p.y - 1.62) * 0.55));
        d = blend(d, helmet, 0.012);
        d = blend(
            d,
            plume(
                p,
                v(0.0, 1.70, 0.09),
                v(0.0, 1.62, 0.12),
                Vec3::Z,
                0.018,
                0.006,
            ),
            0.01,
        );
        d = blend(
            d,
            limb(q, v(0.05, 1.56, -0.08), v(0.12, 1.05, -0.16), 0.055, 0.035),
            0.04,
        );
        d = blend(
            d,
            limb(q, v(0.12, 1.05, -0.16), v(0.10, 0.62, -0.20), 0.038, 0.012),
            0.03,
        );
        // Helmet wings.
        for k in 0..3 {
            let f = k as f32;
            d = d.min(plume(
                q,
                v(0.085, 1.64 - 0.025 * f, -0.01),
                v(0.17 + 0.03 * f, 1.90 - 0.09 * f, -0.10 - 0.02 * f),
                Vec3::X,
                0.030,
                0.008,
            ));
        }
        // Pauldrons, arms and gauntlets resting on the pommel.
        for k in 0..3 {
            let f = k as f32;
            d = blend(
                d,
                ellipsoid(
                    q,
                    v(0.195 + 0.018 * f, 1.375 - 0.055 * f, 0.0),
                    v(0.082 - 0.006 * f, 0.055, 0.090 - 0.004 * f),
                ),
                0.008,
            );
        }
        d = blend(
            d,
            limb(q, v(0.20, 1.33, 0.0), v(0.275, 1.10, 0.05), 0.046, 0.040),
            0.02,
        );
        d = blend(
            d,
            limb(
                q,
                v(0.275, 1.10, 0.05),
                v(0.045, 1.045, 0.245),
                0.046,
                0.033,
            ),
            0.02,
        );
        d = blend(
            d,
            ellipsoid(p, v(0.0, 1.045, 0.255), v(0.070, 0.045, 0.045)),
            0.02,
        );
        // Greatsword, point down.
        let blade = cuboid(
            p,
            v(0.0, 0.50, 0.275),
            Quat::IDENTITY,
            v(0.050 - 0.012 * (0.9 - p.y).clamp(0.0, 0.9), 0.44, 0.014),
            0.008,
        );
        let guard = cuboid(
            p,
            v(0.0, 0.93, 0.272),
            Quat::IDENTITY,
            v(0.175, 0.022, 0.024),
            0.012,
        );
        let tips = ellipsoid(q, v(0.175, 0.95, 0.272), v(0.028, 0.045, 0.022));
        d = d.min(blade).min(blend(guard, tips, 0.02)).min(limb(
            p,
            v(0.0, 0.93, 0.27),
            v(0.0, 1.12, 0.26),
            0.018,
            0.018,
        ));
        d = d.min(ellipsoid(p, v(0.0, 1.13, 0.26), v(0.032, 0.032, 0.032)));
        // Folded wings: two layers of feathers over an arm of bone.
        d = blend(
            d,
            limb(q, v(0.07, 1.30, -0.13), v(0.34, 1.66, -0.24), 0.050, 0.044),
            0.03,
        );
        for k in 0..7 {
            let f = k as f32;
            let root = v(0.10 + 0.042 * f, 1.33 + 0.055 * f, -0.17 - 0.012 * f);
            let tip = v(0.30 + 0.050 * f, 0.38 + 0.155 * f, -0.30 - 0.006 * f);
            d = d.min(plume(q, root, tip, v(0.25, 0.0, 1.0), 0.060, 0.012));
            if k < 6 {
                let tip = v(0.24 + 0.055 * f, 0.92 + 0.105 * f, -0.215 - 0.012 * f);
                d = d.min(plume(
                    q,
                    root + v(0.0, 0.0, 0.03),
                    tip,
                    v(0.25, 0.0, 1.0),
                    0.048,
                    0.012,
                ));
            }
        }
        for k in 0..3 {
            let f = k as f32;
            d = d.min(plume(
                q,
                v(0.30 + 0.02 * f, 1.58, -0.235),
                v(0.36 + 0.10 * f, 2.08 - 0.13 * f, -0.28),
                v(0.2, 0.0, 1.0),
                0.050,
                0.012,
            ));
        }
        d
    };
    let mut mesh = sdf::surface(v(-0.66, -0.06, -0.40), v(0.66, 2.16, 0.42), 0.0225, &field);
    mesh.tint(|p, n| {
        // Rain-washed top light and dust in the folds.
        let k = 0.80 + 0.14 * smoothstep(-0.6, 0.8, n.y) + 0.10 * smoothstep(0.0, 1.8, p.y);
        Vec3::new(k, k * 0.985, k * 0.95)
    });
    let mut canvas = Canvas::default();
    *canvas.on(Mat::Sculpted) = mesh;
    canvas
}
