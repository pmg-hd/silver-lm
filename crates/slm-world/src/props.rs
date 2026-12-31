//! Movable props. Every model is centred on the origin the simulation uses.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Vec2, Vec3};
use slm_core::math::{Rng, smoothstep};
use slm_core::mesh::ModelData;
use slm_core::view::PropKind;
use slm_level::{DynamicId, layout};

use crate::camp;
use crate::dress::deck;
use crate::kit::{
    Canvas, Mat, Mesh, Moulding, Poly, RowUv, Skin, Tag, arc_path, at, basis, lathe, moulding,
    sweep,
};
use crate::masonry::{Arch, debris, stone_tint};
use crate::organic::{circle, root, rune, stroke};
use crate::ornament::{crystal, feather, hoop};
use crate::temple::chain;

/// Open-sided silver-and-gold carrier, in pistol socket space. The grip and
/// the luminous inset remain visible when the barrel is clipped into place.
pub fn pistol_holster() -> ModelData {
    let mut c = Canvas::default();
    let mut plate = |mat, center, half, color| {
        Poly::cuboid(half).emit(c.on(mat), at(center), &Skin::tinted(color, 0.003));
    };
    let blue = Vec3::new(0.15, 0.19, 0.31);
    let axis = 0.078;
    for side in [-1.0, 1.0] {
        let rail = Vec3::new(0., axis + side * 0.044, -0.186);
        plate(Mat::Silver, rail, Vec3::new(0.029, 0.008, 0.101), blue);
    }
    for (z, width) in [(-0.114, 0.025), (-0.255, 0.018)] {
        plate(Mat::Silver, Vec3::new(0., axis, z), Vec3::new(0.035, 0.054, width), blue);
        for edge in [-1.0, 1.0] {
            let trim = Vec3::new(0., axis, z + edge * width);
            plate(Mat::Gold, trim, Vec3::new(0.036, 0.055, 0.004), Vec3::ONE);
        }
    }
    // A pointed clasp on each face keeps the two carriers interchangeable.
    let clasp = |w, h| [Vec2::X * w, Vec2::Y * h, -Vec2::X * w, -Vec2::Y * h];
    let mount = at(Vec3::new(0., axis, -0.114)) * Mat4::from_rotation_z(FRAC_PI_2);
    for side in [-1.0, 1.0] {
        let x = 0.036 * side;
        Poly::prism(&clasp(0.025, 0.043), x - 0.004, x + 0.004)
            .emit(c.on(Mat::Gold), mount, &Skin::tinted(Vec3::ONE, 0.002));
        Poly::prism(&clasp(0.014, 0.027), x - 0.006, x + 0.006)
            .emit(c.on(Mat::Aether), mount, &Skin::tinted(Vec3::ONE, 0.002));
    }
    c.into_model("pistol_holster")
}

pub fn build(kind: PropKind) -> ModelData {
    let (name, canvas) = match kind {
        PropKind::PodWing(side) => ("prop_pod_wing", pod_wing(side_sign(side))),
        PropKind::AltarSword => ("prop_altar_stand", altar_stand()),
        PropKind::TempleGate => ("prop_temple_gate", temple_gate()),
        PropKind::GateRing => ("prop_gate_ring", gate_ring()),
        PropKind::GrappleAnchor => ("prop_grapple_anchor", grapple_anchor()),
        PropKind::CableRunner => ("prop_cable_runner", crate::canopy::runner()),
        PropKind::Barrier => ("prop_barrier", barrier()),
        PropKind::BridgeSlab(index) => ("prop_bridge_slab", bridge_slab(index)),
        PropKind::Core => ("prop_regulator_core", core()),
        PropKind::Vial => ("prop_vial", vial()),
        PropKind::Kite => ("prop_kite",crate::aurelia::kite()),
        PropKind::Spool => ("prop_spool",crate::aurelia::spool()),
        PropKind::Mailbag => ("prop_mail",crate::aurelia::mailbag()),
        PropKind::Wick => ("prop_wick",crate::aurelia::wick()),
        PropKind::Relic => ("prop_relic", relic()),
        PropKind::Charge => ("prop_charge", camp::charge()),
        PropKind::Drill => ("prop_drill_auger", camp::drill_auger()),
        PropKind::Crate => ("prop_crate", camp::crate_model(0.55, 4)),
        PropKind::Piece(piece) => ("prop_piece", camp::piece(piece)),
        PropKind::WardenShield => ("prop_warden_shield", warden_shield()),
    };
    canvas.into_model(name)
}

/// Local motion of the moving parts: multiply it to the right of the prop transform. `state` is
/// the value of [`slm_core::view::PropView`], `time` runs in seconds.
pub fn pose(kind: PropKind, state: f32, time: f32) -> Mat4 {
    match kind {
        PropKind::PodWing(side) => {
            // Falls open to its side, out of the way of whoever gets up and of the view behind her.
            let out = side_sign(side);
            let swing = smoothstep(0.0, 1.0, state);
            let hinge = Vec3::new(out * WING_HINGE.x, WING_HINGE.y, 0.0);
            at(hinge) * Mat4::from_rotation_z(-out * 2.25 * swing) * at(-hinge)
        }
        PropKind::Drill => Mat4::from_rotation_y(time * 5.0 * state),
        PropKind::Core => {
            let nervous = Vec3::new(
                (time * 31.0).sin(),
                (time * 27.0).sin(),
                (time * 37.0).sin(),
            ) * 0.05
                * state;
            at(nervous) * Mat4::from_rotation_y(time * 0.35)
        }
        PropKind::Barrier => {
            // Grows out of the floor, 4 m below the centre.
            at(Vec3::Y * -4.0)
                * Mat4::from_scale(Vec3::new(1.0, state.clamp(0.02, 1.0), 1.0))
                * at(Vec3::Y * 4.0)
        }
        _ => Mat4::IDENTITY,
    }
}

/// Grip of the sword in the altar, relative to the `AltarSword` prop. The blade of the model points
/// along -Z, here down into the stone, with the guard across the front.
pub fn altar_sword_socket() -> Mat4 {
    at(Vec3::Y * slm_level::ALTAR_GRIP) * Mat4::from_rotation_x(-FRAC_PI_2)
}

fn tube(canvas: &mut Canvas, mat: Mat, path: &[Vec3], radius: impl Fn(f32) -> f32) {
    sweep(canvas.on(mat), path, 8, radius, |_, _| [1.0; 4]);
}

/// Curve of `steps + 1` points over the unit interval.
fn curve(steps: usize, f: impl Fn(f32) -> Vec3) -> Vec<Vec3> {
    (0..=steps).map(|i| f(i as f32 / steps as f32)).collect()
}

/// Axis the wings of the pod turn around: beside the bed, at the height of the rim.
const WING_HINGE: Vec2 = Vec2::new(0.77, 0.24);

/// Wing 0 is on the left (-X), wing 1 on the right.
fn side_sign(side: u8) -> f32 {
    if side == 0 { -1.0 } else { 1.0 }
}

/// Half of an open canopy of silver ribs, so the sleeper stays visible. Both wings rest on the rim
/// of the cradle and meet over her; the right one carries the ridge.
fn pod_wing(out: f32) -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    // Height of the shell over the bed; the rim of the cradle climbs towards the head (+Z).
    let rim = |z: f32| 0.12 + 0.30 * smoothstep(-0.7, 1.0, z);
    let width = |z: f32| 0.76 * (1.0 - (z / 1.34).abs().powi(4)).max(0.0).powf(0.5);
    let ridge = out > 0.0;
    // `a` goes from the rim (0) to the ridge (a quarter turn).
    let shell = |z: f32, a: f32| {
        let (w, base) = (width(z), rim(z));
        let crown = 0.52 + 0.10 * smoothstep(-0.8, 0.7, z) - base * 0.35;
        Vec3::new(
            out * a.cos() * w,
            base + a.sin() * crown * (0.55 + 0.45 * (w / 0.76)),
            z,
        )
    };
    for (i, z) in [-1.12f32, -0.86, -0.56, -0.24, 0.10, 0.92, 1.18]
        .into_iter()
        .enumerate()
    {
        let path = curve(11, |t| shell(z, t * FRAC_PI_2));
        tube(c, Mat::Silver, &path, |t| {
            0.013 + 0.011 * (1.0 - (t * FRAC_PI_2).sin())
        });
        if ridge && i != 5 {
            let top = shell(z, FRAC_PI_2);
            let gem = basis(top, Vec3::Y, Vec3::Z);
            hoop(
                c.on(Mat::Gold),
                gem * Mat4::from_rotation_x(FRAC_PI_2),
                0.030,
                Vec2::new(0.010, 0.012),
                14,
            );
            facet(c, gem, 0.024, 0.018);
        }
    }
    for a in [0.0f32, 0.72, FRAC_PI_2] {
        if a == FRAC_PI_2 && !ridge {
            continue;
        }
        // Longerons; the window over the face stays free between the two side ones.
        let span = if a == FRAC_PI_2 {
            (-1.27f32, 0.10f32)
        } else {
            (-1.29, 1.29)
        };
        let path = curve(26, |t| shell(span.0 + (span.1 - span.0) * t, a));
        tube(
            c,
            if a == FRAC_PI_2 {
                Mat::Gold
            } else {
                Mat::Silver
            },
            &path,
            |t| 0.012 + 0.010 * (t * PI).sin(),
        );
    }
    // Silver feathers fold over the chest.
    for k in 0..6 {
        let f = k as f32;
        let (a, b) = (0.40 + 0.04 * f, 1.30 - 0.05 * f);
        let (from, to) = (shell(0.06 - 0.17 * f, a), shell(-0.16 - 0.19 * f, b));
        feather(
            c.on(Mat::Silver),
            from + Vec3::Y * 0.012,
            to + Vec3::Y * 0.016,
            Vec3::new(from.x, 0.55, 0.0),
            0.075,
            0.012,
        );
    }
    let seam = curve(26, |t| {
        shell(-1.2 + 2.4 * t, 0.0) + Vec3::new(out * 0.020, 0.018, 0.0)
    });
    tube(c, Mat::Aether, &seam, |_| 0.006);
    // Barrels of the hinge.
    for z in [-0.42f32, 0.30] {
        let path = curve(4, |t| {
            Vec3::new(out * WING_HINGE.x, WING_HINGE.y, z - 0.08 + 0.16 * t)
        });
        tube(c, Mat::Gold, &path, |_| 0.022);
    }
    canvas
}

/// Small brilliant lying in the XY plane of `xf`, pointing along +Z.
fn facet(canvas: &mut Canvas, xf: Mat4, radius: f32, height: f32) {
    let mut p = Poly::cuboid(Vec3::new(radius, radius, height));
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU + PI / 8.0;
        let n = Vec3::new(a.cos(), a.sin(), 0.9).normalize();
        p.clip_tagged(n, radius * 0.74, Tag::Skin);
    }
    p.emit(
        canvas.on(Mat::Crystal),
        xf,
        &Skin {
            bevel: radius * 0.06,
            ..Skin::default()
        },
    );
}

/// Scabbard mouth in the altar top: silver collar, four gold claws and crystals fed by the blade.
fn altar_stand() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let r = &mut Rng::new(0xA17);
    let collar = [
        (0.17, 0.0),
        (0.165, 0.025),
        (0.12, 0.045),
        (0.085, 0.075),
        (0.070, 0.082),
        (0.060, 0.050),
        (0.055, 0.015),
        (0.004, 0.010),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        c.on(Mat::Silver),
        Mat4::IDENTITY,
        &collar,
        28,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    hoop(
        c.on(Mat::Gold),
        at(Vec3::Y * 0.032),
        0.148,
        Vec2::new(0.010, 0.012),
        28,
    );
    let slot = [Vec2::new(0.058, 0.046), Vec2::new(0.004, 0.040)];
    lathe(
        c.on(Mat::Aether),
        Mat4::IDENTITY,
        &slot,
        20,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    for i in 0..4 {
        let q = Mat4::from_rotation_y(i as f32 * FRAC_PI_2);
        let path: Vec<Vec3> = curve(9, |t| {
            q.transform_point3(Vec3::new(
                0.0,
                0.015 + 0.125 * (t * 1.25).sin(),
                0.175 - 0.115 * t * t,
            ))
        });
        tube(c, Mat::Gold, &path, |t| 0.014 * (1.0 - 0.75 * t));
        let foot = q.transform_point3(Vec3::new(0.0, 0.004, 0.20));
        facet(c, basis(foot, Vec3::Y, Vec3::Z), 0.020, 0.014);
    }
    for i in 0..14 {
        let a = i as f32 / 14.0 * TAU + r.range(-0.15, 0.15);
        let k = r.range(0.21, 0.30);
        let p = Vec3::new(a.sin() * k * 1.35, -0.005, a.cos() * k * 0.92);
        if p.z.abs() < 0.32 {
            let h = r.range(0.05, 0.15);
            crystal(c, p, Vec3::new(p.x * 1.2, 1.0, p.z * 1.2), h, h * 0.16, r);
        }
    }
    canvas
}

/// Gate slab, 5.4 x 6.4 x 0.8 m. Both faces carry the winged sun; +Z is the outside.
fn temple_gate() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let r = &mut Rng::new(0x6A7E);
    let (hx, hy, hz) = (2.69f32, 3.2f32, 0.34f32);
    // Two leaves of stone panels inside a heavy frame.
    let stone = |r: &mut Rng, bevel: f32| {
        Skin {
            wear: 0.05,
            ..Skin::tinted(stone_tint(r) * 1.02, bevel)
        }
        .shuffled(r)
    };
    for (y0, y1) in [(-hy, -1.15f32), (-1.14, 1.02), (1.03, hy)] {
        for (x0, x1) in [(-hx, -0.006), (0.006, hx)] {
            Poly::span(Vec3::new(x0, y0, -hz + 0.05), Vec3::new(x1, y1, hz - 0.05)).emit(
                c.on(Mat::Stone),
                Mat4::IDENTITY,
                &stone(r, 0.03),
            );
        }
    }
    for turn in [0.0f32, PI] {
        let xf = Mat4::from_rotation_y(turn);
        let frame = |min: Vec3, max: Vec3, c: &mut Canvas, r: &mut Rng| {
            Poly::span(min, max).emit(c.on(Mat::Stone), xf, &stone(r, 0.035))
        };
        let z = (hz - 0.06, hz + 0.05);
        frame(
            Vec3::new(-hx, -hy, z.0),
            Vec3::new(-hx + 0.42, hy, z.1),
            c,
            r,
        );
        frame(Vec3::new(hx - 0.42, -hy, z.0), Vec3::new(hx, hy, z.1), c, r);
        frame(
            Vec3::new(-hx + 0.42, hy - 0.42, z.0),
            Vec3::new(hx - 0.42, hy, z.1),
            c,
            r,
        );
        frame(
            Vec3::new(-hx + 0.42, -hy, z.0),
            Vec3::new(hx - 0.42, -hy + 0.55, z.1),
            c,
            r,
        );
        let front = hz + 0.052;
        for (y, h, row) in [(-hy + 0.08, 0.40, 1u32), (hy - 0.37, 0.32, 3)] {
            let path = [
                (
                    xf.transform_point3(Vec3::new(-hx + 0.45, y, front)),
                    xf.transform_vector3(Vec3::Z),
                ),
                (
                    xf.transform_point3(Vec3::new(hx - 0.45, y, front)),
                    xf.transform_vector3(Vec3::Z),
                ),
            ];
            moulding(
                c.on(Mat::Trim),
                &Moulding {
                    path: &path,
                    profile: &[Vec2::ZERO, Vec2::new(0.0, h)],
                    up: Vec3::Y,
                    uv: RowUv::Frieze(row),
                    color: [1.0; 4],
                    caps: false,
                },
            );
        }
        for s in [-1.0f32, 1.0] {
            // Gold straps with studs.
            for y in [-1.15f32, 1.02] {
                let p = Poly::span(
                    Vec3::new(s * 1.30 - 0.95, y - 0.09, hz - 0.05),
                    Vec3::new(s * 1.30 + 0.95, y + 0.09, hz + 0.012),
                );
                p.emit(c.on(Mat::Gold), xf, &Skin::tinted(Vec3::ONE, 0.015));
                for k in 0..5 {
                    let stud = [
                        Vec2::new(0.05, 0.0),
                        Vec2::new(0.042, 0.022),
                        Vec2::new(0.02, 0.036),
                        Vec2::new(0.001, 0.040),
                    ];
                    let place = xf
                        * at(Vec3::new(s * 1.30 + (k as f32 - 2.0) * 0.42, y, hz + 0.010))
                        * Mat4::from_rotation_x(FRAC_PI_2);
                    lathe(
                        c.on(Mat::Silver),
                        place,
                        &stud,
                        10,
                        RowUv::World,
                        |_, _| 1.0,
                        |_| [1.0; 4],
                    );
                }
            }
            // Wings: three rows of stone feathers that open from the sun.
            let mut wing = Mesh::default();
            for (row, (count, reach, width)) in
                [(9usize, 1.86f32, 0.30f32), (8, 1.30, 0.26), (6, 0.80, 0.22)]
                    .into_iter()
                    .enumerate()
            {
                for k in 0..count {
                    let t = k as f32 / (count - 1) as f32;
                    let a = 1.32 - 1.95 * t;
                    let root = Vec3::new(
                        s * (0.46 + 0.10 * t),
                        0.18 - 0.30 * t,
                        hz - 0.03 + 0.022 * row as f32,
                    );
                    let long =
                        reach * (1.0 - 0.38 * t * t) * if row == 0 { 1.0 } else { 1.05 - 0.1 * t };
                    let tip =
                        root + Vec3::new(s * a.cos().max(0.05) * long, a.sin() * long * 1.18, 0.0);
                    let tip = Vec3::new(
                        tip.x.clamp(-hx + 0.46, hx - 0.46),
                        tip.y.clamp(-hy + 0.60, hy - 0.46),
                        tip.z,
                    );
                    feather(&mut wing, root, tip, Vec3::Z, width * 0.5, 0.075);
                }
            }
            c.on(Mat::Stone).place(&wing, xf);
        }
        // Sun of the Order.
        let sun = xf * at(Vec3::new(0.0, 0.0, hz - 0.02)) * Mat4::from_rotation_x(FRAC_PI_2);
        let disc = [
            (0.66, 0.0),
            (0.66, 0.06),
            (0.60, 0.09),
            (0.52, 0.09),
            (0.49, 0.06),
            (0.30, 0.055),
            (0.27, 0.10),
            (0.20, 0.12),
            (0.001, 0.125),
        ]
        .map(|(x, y)| Vec2::new(x, y));
        lathe(
            c.on(Mat::Stone),
            sun,
            &disc,
            40,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0, 0.98, 0.94, 1.0],
        );
        hoop(
            c.on(Mat::Gold),
            sun * at(Vec3::Y * 0.088),
            0.56,
            Vec2::new(0.030, 0.022),
            40,
        );
        let light = xf * at(Vec3::new(0.0, 0.0, hz + 0.044));
        stroke(
            c.on(Mat::Glyph),
            light,
            &circle(Vec2::ZERO, 0.395, 40),
            0.05,
            true,
        );
        for k in 0..12 {
            let d = Vec2::from_angle(k as f32 / 12.0 * TAU + 0.26);
            stroke(c.on(Mat::Glyph), light, &[d * 0.31, d * 0.345], 0.03, false);
        }
        facet(c, xf * at(Vec3::new(0.0, 0.0, hz + 0.12)), 0.16, 0.10);
        // Seam between the leaves.
        let seam = xf * at(Vec3::new(0.0, 0.0, hz - 0.043));
        stroke(
            c.on(Mat::Aether),
            seam,
            &[Vec2::new(0.0, 0.68), Vec2::new(0.0, hy - 0.46)],
            0.020,
            false,
        );
        stroke(
            c.on(Mat::Aether),
            seam,
            &[Vec2::new(0.0, -hy + 0.58), Vec2::new(0.0, -0.68)],
            0.020,
            false,
        );
        for (s, k) in [(-1.0f32, 1usize), (1.0, 2)] {
            rune(
                c.on(Mat::Aether),
                seam * at(Vec3::new(s * 1.32, -1.94, 0.0)),
                1.0,
                k,
            );
        }
    }
    canvas
}

/// Counterweight ring on its chain. The grapple grabs the lower arc.
fn gate_ring() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let upright = Mat4::from_rotation_x(FRAC_PI_2);
    hoop(
        c.on(Mat::Silver),
        upright,
        0.60,
        Vec2::new(0.085, 0.085),
        40,
    );
    hoop(c.on(Mat::Gold), upright, 0.60, Vec2::new(0.030, 0.115), 40);
    for (r0, w) in [(0.505f32, 0.018f32), (0.698, 0.018)] {
        for face in [1.0f32, -1.0] {
            let xf = Mat4::from_rotation_y(if face > 0.0 { 0.0 } else { PI }) * at(Vec3::Z * 0.052);
            stroke(c.on(Mat::Aether), xf, &circle(Vec2::ZERO, r0, 48), w, true);
        }
    }
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU + PI / 8.0;
        let xf = Mat4::from_rotation_z(a) * at(Vec3::X * 0.60);
        Poly::cuboid(Vec3::new(0.125, 0.050, 0.125)).emit(
            c.on(Mat::Gold),
            xf,
            &Skin::tinted(Vec3::ONE, 0.02),
        );
    }
    // Yoke, counterweight crystal and chain. The chain runs up into the bracket of the facade.
    let yoke = curve(12, |t| {
        Vec3::new((t - 0.5) * 0.62, 0.60 + 0.26 * (t * PI).sin(), 0.0)
    });
    tube(c, Mat::Silver, &yoke, |t| 0.045 + 0.02 * (t * PI).sin());
    for face in [1.0f32, -1.0] {
        facet(
            c,
            Mat4::from_rotation_y(if face > 0.0 { 0.0 } else { PI })
                * at(Vec3::new(0.0, 0.86, 0.045)),
            0.075,
            0.05,
        );
    }
    chain(c.on(Mat::Silver), Vec3::Y * 0.90, Vec3::Y * 3.05, 0.085);
    canvas
}

/// Silver ring with a hovering crystal; the brightest cyan spot in the sky at 30 m.
fn grapple_anchor() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let r = &mut Rng::new(0x9AA);
    crystal(c, Vec3::Y * -0.52, Vec3::Y, 1.04, 0.20, r);
    let mut lower = Poly::prism(
        &(0..6)
            .map(|i| Vec2::from_angle(i as f32 / 6.0 * TAU) * 0.19)
            .collect::<Vec<_>>(),
        -0.95,
        -0.36,
    );
    for i in 0..6 {
        let a = (i as f32 + 0.5) / 6.0 * TAU;
        let n = Vec3::new(a.cos(), -0.36, a.sin()).normalize();
        lower.clip_tagged(n, 0.36 * 0.93 / n.length() * 0.94, Tag::Skin);
    }
    lower.emit(
        c.on(Mat::Crystal),
        Mat4::IDENTITY,
        &Skin {
            bevel: 0.012,
            ..Skin::default()
        },
    );
    // Core flame inside reads as a bright bead from every side.
    for (k, turn) in [0.0f32, FRAC_PI_2].into_iter().enumerate() {
        let ring = Mat4::from_rotation_y(turn) * Mat4::from_rotation_x(FRAC_PI_2);
        let radius = [0.92f32, 0.70][k];
        hoop(c.on(Mat::Silver), ring, radius, Vec2::new(0.055, 0.075), 48);
        hoop(
            c.on(Mat::Gold),
            ring,
            radius + 0.058,
            Vec2::new(0.012, 0.038),
            48,
        );
        let inner = [
            Vec2::new(radius - 0.075, 0.034),
            Vec2::new(radius - 0.075, -0.034),
        ];
        lathe(
            c.on(Mat::Glyph),
            ring,
            &inner,
            48,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
        for i in 0..4 {
            let a = i as f32 * FRAC_PI_2;
            let d = ring.transform_vector3(Vec3::new(a.sin(), 0.0, a.cos()));
            let side = ring.transform_vector3(Vec3::Y);
            // Blade-like finials outside, prongs towards the crystal.
            feather(
                c.on(Mat::Silver),
                d * (radius + 0.02),
                d * (radius + 0.30),
                side,
                0.075,
                0.035,
            );
            feather(
                c.on(Mat::Gold),
                d * (radius - 0.04),
                d * (radius - 0.26),
                side,
                0.040,
                0.022,
            );
        }
    }
    canvas
}

/// Curtain of hanging light. One model serves both arena doors: 13.2 m wide, rising 6.2 m from
/// 4 m below the centre with a ragged hem on top; the surplus vanishes inside the door frames.
fn barrier() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let r = &mut Rng::new(0xBA2);
    let (half, floor, top) = (6.6f32, -4.0f32, 2.2f32);
    // Vertical strands that sway around each other; the gaps let the arena show through.
    let strands = 88;
    for i in 0..strands {
        let x = -half + (i as f32 + 0.5) / strands as f32 * half * 2.0;
        let reach = top - 1.5 * r.unit() * r.unit() - 0.25 * (x * 1.7).sin().abs();
        let (phase, sway) = (r.range(0.0, TAU), r.range(0.03, 0.09));
        let z = r.range(-0.10, 0.10);
        let path = curve(14, |t| {
            let y = floor + (reach - floor) * t;
            Vec3::new(
                x + sway * (y * 1.3 + phase).sin(),
                y,
                z + 0.05 * (y * 0.9 + phase * 1.7).cos(),
            )
        });
        let w = r.range(0.008, 0.020);
        let mat = if i % 4 == 0 { Mat::Glyph } else { Mat::Aether };
        sweep(
            c.on(mat),
            &path,
            4,
            |t| w * (1.0 - t * 0.75),
            |_, _| [1.0; 4],
        );
    }
    // Interlocked rings and runes, the lock itself.
    for i in 0..6 {
        let x = -5.5 + i as f32 * 2.2;
        for turn in [0.0f32, PI] {
            let xf = Mat4::from_rotation_y(turn) * at(Vec3::new(x, -1.7, 0.16));
            stroke(
                c.on(Mat::Glyph),
                xf,
                &circle(Vec2::ZERO, 1.16, 48),
                0.045,
                true,
            );
            stroke(
                c.on(Mat::Aether),
                xf,
                &circle(Vec2::ZERO, 0.86, 40),
                0.022,
                true,
            );
            rune(c.on(Mat::Glyph), xf, 1.1, i);
        }
    }
    for (y, w) in [(floor + 0.05, 0.10), (floor + 0.34, 0.03), (-0.35, 0.03)] {
        for turn in [0.0f32, PI] {
            let xf = Mat4::from_rotation_y(turn) * at(Vec3::new(0.0, y, 0.14));
            stroke(
                c.on(Mat::Glyph),
                xf,
                &[Vec2::new(-half, 0.0), Vec2::new(half, 0.0)],
                w,
                false,
            );
        }
    }
    canvas
}

/// Slab of the collapsing bridge: paved deck with a different broken belly for every index.
fn bridge_slab(index: u8) -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let r = &mut Rng::new(0xB41D + index as u64 * 977);
    let half = layout()
        .dynamics
        .iter()
        .find(|d| d.id == DynamicId::Bridge(index))
        .map_or(Vec3::new(2.7, 0.45, 2.0), |d| d.half);
    let gap = 0.03;
    deck(
        c,
        Vec2::new(-half.x, -half.z + gap),
        Vec2::new(half.x, half.z - gap),
        half.y,
        half.y * 2.0,
        r,
    );
    // Torn vault ribs underneath.
    let turn = Mat4::from_rotation_y(FRAC_PI_2);
    let ribs = 3;
    for k in 0..ribs {
        let x = -half.x * 0.72 + half.x * 1.44 * k as f32 / (ribs - 1) as f32;
        let radius = half.z * r.range(1.1, 1.4);
        let frame = at(Vec3::new(x, -half.y - radius * 0.93, 0.0)) * turn;
        let lean = r.range(-0.25, 0.25);
        let arch = Arch {
            frame,
            radius,
            ring: 0.42,
            z: (-0.34, 0.34),
            from: FRAC_PI_2 - r.range(0.25, 0.72) + lean,
            to: FRAC_PI_2 + r.range(0.25, 0.72) + lean,
            stones: 5,
            carved: None,
        };
        arch.build(c, r);
    }
    for _ in 0..6 + index as usize % 3 {
        let p = Vec3::new(
            r.range(-0.8, 0.8) * half.x,
            -half.y - r.range(0.1, 0.55),
            r.range(-0.8, 0.8) * half.z,
        );
        debris(c, p, r.range(0.5, 1.1), r);
    }
    for _ in 0..5 {
        let p = Vec3::new(
            r.range(-0.9, 0.9) * half.x,
            -half.y,
            r.range(-0.9, 0.9) * half.z,
        );
        root(c, p, Vec3::NEG_Y, r.range(0.7, 1.9), r.range(0.02, 0.05), r);
    }
    if index % 2 == 1 {
        let side = if index % 4 == 1 { 1.0 } else { -1.0 };
        let xf = basis(
            Vec3::new(side * (half.x + 0.085), -0.12, 0.0),
            Vec3::X * side,
            Vec3::Y,
        );
        rune(c.on(Mat::Aether), xf, 0.52, index as usize);
    }
    canvas
}

/// Heart of the regulator: a great crystal in a silver cage, 3.4 m across.
fn core() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let r = &mut Rng::new(0xC02E);
    for s in [1.0f32, -1.0] {
        crystal(c, Vec3::Y * -0.25 * s, Vec3::Y * s, 2.05, 0.66, r);
    }
    for i in 0..7 {
        let a = i as f32 / 7.0 * TAU;
        let d = Vec3::new(a.sin(), r.range(-0.25, 0.25), a.cos());
        crystal(c, d * 0.35, d, r.range(0.75, 1.05), 0.20, r);
    }
    for i in 0..3 {
        let xf = Mat4::from_rotation_y(i as f32 / 3.0 * PI) * Mat4::from_rotation_x(FRAC_PI_2);
        hoop(c.on(Mat::Silver), xf, 1.66, Vec2::new(0.045, 0.09), 56);
        let seam = [Vec2::new(1.605, 0.03), Vec2::new(1.605, -0.03)];
        lathe(
            c.on(Mat::Glyph),
            xf,
            &seam,
            56,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
    }
    hoop(
        c.on(Mat::Gold),
        Mat4::IDENTITY,
        1.72,
        Vec2::new(0.06, 0.13),
        56,
    );
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        feather(
            c.on(Mat::Gold),
            d * 1.74,
            d * (2.05 + 0.22 * (i % 2) as f32),
            Vec3::Y,
            0.10,
            0.035,
        );
    }
    for s in [1.0f32, -1.0] {
        let cap = [
            (0.24, 1.50),
            (0.30, 1.62),
            (0.18, 1.74),
            (0.05, 2.15),
            (0.001, 2.32),
        ]
        .map(|(x, y)| Vec2::new(x, y));
        let xf = if s > 0.0 {
            Mat4::IDENTITY
        } else {
            Mat4::from_rotation_x(PI)
        };
        lathe(
            c.on(Mat::Gold),
            xf,
            &cap,
            16,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
    }
    for i in 0..9 {
        // Splinters caught in its field.
        let a = i as f32 * 2.4;
        let p = Vec3::new(a.sin(), r.range(-0.75, 0.75), a.cos()).normalize() * r.range(2.35, 2.9);
        crystal(
            c,
            p,
            r.in_sphere() + Vec3::Y * 0.4,
            r.range(0.22, 0.42),
            0.055,
            r,
        );
    }
    canvas
}

/// Healing vial, 0.34 m tall and hovering at its centre.
fn vial() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let glass = [
        (0.004, -0.150),
        (0.045, -0.138),
        (0.074, -0.095),
        (0.080, -0.045),
        (0.066, 0.010),
        (0.036, 0.055),
        (0.026, 0.085),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        c.on(Mat::Crystal),
        Mat4::IDENTITY,
        &glass,
        18,
        RowUv::World,
        |_, _| 1.0,
        |_| [0.75, 1.05, 1.0, 1.0],
    );
    // The remedy glows through a window of bright liquid.
    let liquid = [
        Vec2::new(0.0805, -0.080),
        Vec2::new(0.0835, -0.045),
        Vec2::new(0.0765, -0.015),
    ];
    lathe(
        c.on(Mat::Aether),
        Mat4::IDENTITY,
        &liquid,
        18,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    let neck = [
        (0.034, 0.078),
        (0.040, 0.086),
        (0.040, 0.098),
        (0.030, 0.106),
        (0.030, 0.128),
        (0.036, 0.138),
        (0.022, 0.160),
        (0.001, 0.182),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        c.on(Mat::Gold),
        Mat4::IDENTITY,
        &neck,
        14,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    for i in 0..4 {
        let q = Mat4::from_rotation_y(i as f32 * FRAC_PI_2);
        let rib = curve(12, |t| {
            let y = 0.082 - 0.236 * t;
            let k = (t * PI * 0.94 + 0.12).sin();
            q.transform_point3(Vec3::new(0.0, y, 0.028 + 0.060 * k))
        });
        tube(c, Mat::Silver, &rib, |_| 0.0055);
    }
    let foot = [(0.050, -0.158), (0.052, -0.146), (0.030, -0.136)].map(|(x, y)| Vec2::new(x, y));
    lathe(
        c.on(Mat::Gold),
        Mat4::IDENTITY,
        &foot,
        14,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    canvas
}

/// Drowned relic: a small Meridian with a missing arc between two wings.
fn relic() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let r = &mut Rng::new(0x2E11C);
    let arc = curve(40, |t| {
        let a = FRAC_PI_2 + 0.42 + (TAU - 0.84) * t;
        Vec3::new(a.cos(), a.sin(), 0.0) * 0.27
    });
    tube(c, Mat::Gold, &arc, |t| {
        0.026 - 0.010 * (2.0 * t - 1.0).abs()
    });
    let seam = curve(40, |t| {
        let a = FRAC_PI_2 + 0.50 + (TAU - 1.0) * t;
        Vec3::new(a.cos(), a.sin(), 0.0) * 0.232
    });
    tube(c, Mat::Glyph, &seam, |_| 0.0055);
    crystal(c, Vec3::Y * -0.16, Vec3::Y, 0.34, 0.055, r);
    for s in [-1.0f32, 1.0] {
        for k in 0..5 {
            let f = k as f32;
            let root = Vec3::new(s * 0.25, 0.02 - 0.035 * f, 0.0);
            let tip = root + Vec3::new(s * (0.26 - 0.03 * f), 0.21 - 0.085 * f, 0.0);
            feather(c.on(Mat::Silver), root, tip, Vec3::Z, 0.034, 0.012);
        }
    }
    let foot = [
        (0.001, -0.42),
        (0.030, -0.34),
        (0.050, -0.30),
        (0.028, -0.26),
        (0.001, -0.245),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        c.on(Mat::Gold),
        Mat4::IDENTITY,
        &foot,
        12,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    canvas
}

/// Tower shield of the Warden. Strap at the origin, face towards +Z, ring at `y = 0.175`, the same
/// layout as the shield he carries.
fn warden_shield() -> Canvas {
    let mut canvas = Canvas::default();
    let c = &mut canvas;
    let curve_radius = 1.15f32;
    let face = |x: f32, y: f32, off: f32| {
        let a = x / curve_radius;
        let k = curve_radius + off;
        Vec3::new(
            k * a.sin(),
            y,
            k * a.cos() - curve_radius + 0.175 - 0.05 * (y / 0.95).powi(2),
        )
    };
    let half = |y: f32| 0.40 + 0.055 * ((y + 0.9) / 1.8 * PI).sin().max(0.0);
    let (columns, rows) = (12, 18);
    // Pointed at both ends: the vertical range depends on the column.
    let range = |u: f32| {
        let k = (1.0 - u.abs()).powf(0.78);
        (-0.66 - 0.31 * k, 0.80 + 0.13 * k)
    };
    let mut shell = Mesh::default();
    for off in [0.0f32, -0.05] {
        let base = shell.vertices.len() as u32;
        for i in 0..=columns {
            let u = i as f32 / columns as f32 * 2.0 - 1.0;
            let (low, high) = range(u);
            for k in 0..=rows {
                let y = low + (high - low) * k as f32 / rows as f32;
                let p = face(u * half(y), y, off);
                shell.vertex(p, Vec3::Z, Vec2::new(p.x, -p.y), [0.98, 0.97, 0.93, 1.0]);
            }
        }
        let s = rows as u32 + 1;
        for i in 0..columns as u32 {
            for k in 0..rows as u32 {
                let v = base + i * s + k;
                if off == 0.0 {
                    shell.quad(v, v + s, v + s + 1, v + 1)
                } else {
                    shell.quad(v + s, v, v + 1, v + s + 1)
                }
            }
        }
    }
    shell.smooth_normals();
    c.on(Mat::Stone).append(&shell);
    // Border: a gold tube around the outline hides the open edge of the shell.
    let outline: Vec<Vec3> = {
        let mut p = Vec::new();
        for i in 0..=columns {
            let u = i as f32 / columns as f32 * 2.0 - 1.0;
            let y = range(u).1;
            p.push(face(u * half(y), y, -0.02));
        }
        for k in 1..rows {
            let (low, high) = range(1.0);
            let y = high + (low - high) * k as f32 / rows as f32;
            p.push(face(half(y), y, -0.02));
        }
        for i in 0..=columns {
            let u = 1.0 - i as f32 / columns as f32 * 2.0;
            let y = range(u).0;
            p.push(face(u * half(y), y, -0.02));
        }
        for k in 1..=rows {
            let (low, high) = range(1.0);
            let y = low + (high - low) * k as f32 / rows as f32;
            p.push(face(-half(y), y, -0.02));
        }
        p
    };
    tube(c, Mat::Gold, &outline, |_| 0.036);
    let sun = at(face(0.0, 0.175, 0.0)) * Mat4::from_rotation_x(FRAC_PI_2);
    let disc = [
        (0.25, -0.01),
        (0.25, 0.022),
        (0.22, 0.032),
        (0.14, 0.026),
        (0.12, 0.044),
        (0.07, 0.052),
        (0.001, 0.054),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    lathe(
        c.on(Mat::Stone),
        sun,
        &disc,
        32,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    hoop(
        c.on(Mat::Gold),
        sun * at(Vec3::Y * 0.022),
        0.246,
        Vec2::new(0.013, 0.016),
        32,
    );
    hoop(
        c.on(Mat::Silver),
        sun * at(Vec3::Y * 0.070),
        0.108,
        Vec2::new(0.018, 0.018),
        28,
    );
    let glow = [Vec2::new(0.062, 0.0545), Vec2::new(0.001, 0.060)];
    lathe(
        c.on(Mat::Aether),
        sun,
        &glow,
        20,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
    for k in 0..9 {
        let a = (12.0 + 156.0 * k as f32 / 8.0f32).to_radians();
        let reach = if k % 2 == 0 { 0.43f32 } else { 0.35 };
        let reach = if a.cos().abs() > 0.7 {
            reach.min(0.315 / a.cos().abs())
        } else {
            reach
        };
        let p = |q: f32| face(a.cos() * q, 0.175 + a.sin() * q, 0.012);
        feather(
            c.on(if k % 2 == 0 { Mat::Gold } else { Mat::Stone }),
            p(0.26),
            p(reach),
            Vec3::Z,
            0.026,
            0.014,
        );
    }
    for s in [-1.0f32, 1.0] {
        for k in 0..3 {
            let f = k as f32;
            let root = face(s * (0.10 + 0.012 * f), -0.02 - 0.155 * f, 0.010);
            let tip = face(s * (0.345 - 0.02 * f), 0.10 - 0.155 * f, 0.012);
            feather(c.on(Mat::Stone), root, tip, Vec3::Z, 0.045, 0.024);
        }
    }
    rune(c.on(Mat::Aether), at(face(0.0, -0.40, 0.010)), 0.26, 1);
    // Strap and grip.
    let strap = curve(12, |t| {
        Vec3::new(-0.11 + 0.22 * t, 0.0, 0.11 - 0.17 * (t * PI).sin())
    });
    tube(c, Mat::Bark, &strap, |_| 0.022);
    let grip = curve(8, |t| {
        Vec3::new(0.0, -0.30 + 0.16 * t, 0.10 - 0.09 * (t * PI).sin())
    });
    tube(c, Mat::Gold, &grip, |_| 0.014);
    for y in [-0.55f32, 0.52] {
        let brace = arc_path(
            Vec3::new(0.0, y, -curve_radius + 0.175 - 0.05 * (y / 0.95).powi(2)),
            curve_radius - 0.055,
            -0.33,
            0.33,
            10,
        );
        let path: Vec<Vec3> = brace.iter().map(|n| n.0).collect();
        tube(c, Mat::Gold, &path, |_| 0.018);
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Silver sits up between the wings of the pod: open, they leave the whole bed free.
    #[test]
    fn open_wings_leave_room_to_get_up() {
        for side in 0..2 {
            let kind = PropKind::PodWing(side);
            let open = pose(kind, 1.0, 0.0);
            let shut = pose(kind, 0.0, 0.0);
            let model = build(kind);
            let points = || {
                model
                    .parts
                    .iter()
                    .flat_map(|part| &part.vertices)
                    .map(|v| Vec3::from(v.position))
            };
            let over_the_bed = |p: Vec3| p.x.abs() < 0.6 && p.z.abs() < 1.2 && p.y > 0.2;
            assert!(points().any(|p| over_the_bed(shut.transform_point3(p))));
            for p in points() {
                let p = open.transform_point3(p);
                assert!(!over_the_bed(p), "in her way at {p}");
                assert!(p.y > -0.2, "through the dais at {p}");
                // The view follows her from behind and above.
                assert!(p.y < 1.1, "in the picture at {p}");
            }
        }
    }
}
