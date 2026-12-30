//! The sanctum where Silver sleeps and the collapsed corridor that leads out of it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::math::{Rng, smoothstep, wrap_angle};
use slm_level::layout;

use crate::SUN;
use crate::kit::noise::fbm2;
use crate::kit::poly::{NX, NY, PX, PY};
use crate::kit::{
    Canvas, Mat, Mesh, Moulding, Poly, RowUv, Skin, Tag, arc_path, at, at_yaw, basis, lathe,
    moulding, sweep,
};
use crate::masonry::{Arch, Facing, Opening, crown_profile, debris, stone_tint};
use crate::organic::{circle, ivy_curtain, ivy_patch, root, stroke};
use crate::ornament::{crystal, feather};

pub fn build() -> Canvas {
    let mut canvas = Canvas::default();
    let r = &mut Rng::new(0x5A7C);
    dome(&mut canvas, r);
    corridor(&mut canvas, r);
    pod_base(&mut canvas, r);
    crystals(&mut canvas, r);
    fallen_dome(&mut canvas, r);
    let mut moved = Canvas::default();
    moved.place(&canvas, at(Vec3::Z * slm_level::SANCTUM_Z));
    moved
}

const DOME_RADIUS: f32 = 9.75;
const DOME_RISE: f32 = 6.0;
const DOME_BASE: f32 = 8.0;

/// 1 where the dome still stands, 0 inside the breach. `a` is 0 at +Z and grows towards +X,
/// `e` is the elevation inside the dome, 0..PI/2.
pub(crate) fn dome_stands(a: f32, e: f32) -> f32 {
    let sun = SUN.x.atan2(SUN.z);
    // The breach opens around the sun and widens towards the crown.
    let away = wrap_angle(a - sun).abs();
    let ragged = fbm2(Vec2::new(a.cos() * 2.6, a.sin() * 2.6 + e * 2.2), 17, 3) * 0.42;
    let width = 0.62 + 0.85 * smoothstep(0.25, 1.15, e);
    smoothstep(-0.02, 0.02, away - width - ragged) * smoothstep(1.32, 1.28, e)
}

fn dome(canvas: &mut Canvas, r: &mut Rng) {
    let point = |a: f32, e: f32, grow: f32| {
        let radius = (DOME_RADIUS + grow) * e.cos();
        Vec3::new(
            a.sin() * radius,
            DOME_BASE + (DOME_RISE + grow) * e.sin(),
            a.cos() * radius,
        )
    };
    let rows = 12;
    let step = 1.34 / rows as f32;
    for row in 0..rows {
        let (e0, e1) = (row as f32 * step, (row + 1) as f32 * step);
        let around = DOME_RADIUS * TAU * ((e0 + e1) * 0.5).cos();
        let count = (around / 1.15).round().max(6.0) as usize;
        let start = r.unit();
        for i in 0..count {
            let (a0, a1) = (
                (start + i as f32) / count as f32 * TAU,
                (start + (i + 1) as f32) / count as f32 * TAU,
            );
            let (a, e) = ((a0 + a1) * 0.5, (e0 + e1) * 0.5);
            if dome_stands(a, e) < 0.5 {
                continue;
            }
            let g = 0.006 / e.cos().max(0.2);
            // Coffer: the middle of every other stone sits deeper on the inside.
            let inner = if (i + row) % 2 == 0 { 0.06 } else { 0.0 };
            let corners = std::array::from_fn(|c| {
                let (aa, ee) = (
                    if c & 1 > 0 { a1 - g } else { a0 + g },
                    if c & 2 > 0 { e1 - 0.004 } else { e0 + 0.004 },
                );
                // Bits: 1 = +angle, 2 = +elevation, 4 = outside.
                point(aa, ee, if c & 4 > 0 { 0.42 } else { inner })
            });
            let mut p = Poly::hexahedron(corners);
            // Mortar shell behind the joints, visible from both sides.
            let shell = [(a0, e0), (a1, e0), (a1, e1), (a0, e1)].map(|(a, e)| point(a, e, 0.20));
            let grout = [0.42, 0.40, 0.36, 0.7];
            canvas
                .on(Mat::Stone)
                .flat_quad(shell, [Vec2::ZERO; 4], grout);
            canvas.on(Mat::Stone).flat_quad(
                [shell[1], shell[0], shell[3], shell[2]],
                [Vec2::ZERO; 4],
                grout,
            );
            let edge =
                dome_stands(a + 0.16, e) * dome_stands(a - 0.16, e) * dome_stands(a, e + step);
            if edge < 0.5 {
                p.chip(2, 0.30, r);
            } else {
                p = p.tag(&[PX, NX, PY, NY], Tag::Joint);
            }
            p.emit(
                canvas.on(Mat::Stone),
                Mat4::IDENTITY,
                &Skin::tinted(stone_tint(r) * 0.98, 0.025).shuffled(r),
            );
        }
    }
    // Ribs with a carved underside climb from every pilaster of the ring.
    for k in 0..16 {
        let a = PI + (k as f32) * TAU / 16.0;
        let last = (0..14)
            .take_while(|i| dome_stands(a, *i as f32 * 0.09) > 0.5)
            .count();
        if last < 2 {
            continue;
        }
        let side = Vec3::new(a.cos(), 0.0, -a.sin());
        for i in 0..last {
            let (e0, e1) = (i as f32 * 0.09 + 0.002, (i + 1) as f32 * 0.09 - 0.002);
            let w = 0.24 * (1.0 - 0.35 * e0);
            let corners = std::array::from_fn(|c| {
                let e = if c & 2 > 0 { e1 } else { e0 };
                point(a, e, if c & 4 > 0 { 0.05 } else { -0.22 })
                    + side * if c & 1 > 0 { w } else { -w }
            });
            let mut p = Poly::hexahedron(corners);
            if i + 1 == last {
                p.chip(2, 0.2, r);
            }
            p.emit(
                canvas.on(Mat::Stone),
                Mat4::IDENTITY,
                &Skin::tinted(stone_tint(r) * 1.03, 0.03).shuffled(r),
            );
        }
    }
    // The springing cornice survives where the wall below did.
    for i in 0..16 {
        let (a0, a1) = (i as f32 / 16.0 * TAU, (i + 1) as f32 / 16.0 * TAU);
        if dome_stands((a0 + a1) * 0.5, 0.05) < 0.5 {
            continue;
        }
        let path = arc_path(
            Vec3::Y * (DOME_BASE - 0.12),
            DOME_RADIUS + 0.38,
            a0 + 0.004,
            a1 - 0.004,
            6,
        );
        let profile = crown_profile(0.5, 0.34);
        moulding(
            canvas.on(Mat::Stone),
            &Moulding {
                path: &path,
                profile: &profile,
                up: Vec3::Y,
                uv: RowUv::World,
                color: [1.0, 0.98, 0.93, 1.0],
                caps: true,
            },
        );
        // The springing sits outboard of the inside wall face. A return across
        // the wall head carries the first row of coffers over the polygonal ring.
        let mut path = arc_path(Vec3::Y * (DOME_BASE - 0.21), 9.08, a0, a1, 6);
        for (_, out) in &mut path {
            *out = -*out;
        }
        let mut profile = crown_profile(0.32, 0.28);
        profile.first_mut().unwrap().x = -0.86;
        profile.last_mut().unwrap().x = -0.86;
        moulding(
            canvas.on(Mat::Stone),
            &Moulding {
                path: &path,
                profile: &profile,
                up: Vec3::Y,
                uv: RowUv::World,
                color: [1.0, 0.965, 0.90, 1.0],
                caps: false,
            },
        );
    }
    // Ivy and roots pour over the lips of the breach.
    for i in 0..46 {
        let a = i as f32 / 46.0 * TAU;
        let Some(e) = (1..14)
            .map(|k| k as f32 * 0.09)
            .find(|e| dome_stands(a, *e) < 0.5)
        else {
            continue;
        };
        if e < 0.12 {
            continue;
        }
        let p = point(a, e - 0.02, 0.0);
        let inward = Vec3::new(-a.sin(), 0.0, -a.cos());
        ivy_curtain(canvas, p, inward, r.range(0.9, 1.7), r.range(1.0, 2.8), r);
        if i % 3 == 0 {
            root(
                canvas,
                p,
                inward * 0.4 - Vec3::Y,
                r.range(1.2, 2.6),
                0.035,
                r,
            );
        }
    }
}

/// Dome stones that lie along the walls, out of the walking area.
fn fallen_dome(canvas: &mut Canvas, r: &mut Rng) {
    let sun = SUN.x.atan2(SUN.z);
    for i in 0..13 {
        let a = sun + (i as f32 / 12.0 - 0.5) * 1.5;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        // Behind the wall line: a scree outside the breach.
        debris(
            canvas,
            d * r.range(10.2, 11.4) - Vec3::Y * r.range(0.4, 1.0),
            r.range(0.8, 1.7),
            r,
        );
    }
}

fn corridor(canvas: &mut Canvas, r: &mut Rng) {
    // Portal wall that closes the ring around the corridor mouth.
    let half = 4.2;
    let (spring, radius) = (3.3, 2.45);
    for (z, turn) in [(-8.84, 0.0), (-9.95, PI)] {
        let frame = at_yaw(Vec3::new(0.0, 0.0, z), turn) * at(Vec3::new(-half, 0.0, 0.0));
        let opening = Opening {
            center: Vec2::new(half, spring),
            radius: radius + 0.5,
            bottom: -0.5,
        };
        Facing {
            frame,
            size: Vec2::new(half * 2.0, 8.0),
            course: 0.52,
            block: (0.75, 1.35),
            depth: 0.45,
            relief: 0.05,
            missing: 0.0,
            span: &|_| (0.0, 8.0),
            openings: &[opening],
            tint: Vec3::ONE,
            thick: false,
        }
        .build(canvas, r);
    }
    let portal = |z: f32| Mat4::from_translation(Vec3::new(0.0, spring, z));
    Arch::full(portal(-9.40), radius, 0.55, (-0.60, 0.68))
        .carved(0)
        .build(canvas, r);
    // Transverse arches: the second one has lost its crown, which now lies on the floor.
    Arch::full(portal(-12.6), radius, 0.45, (-0.32, 0.32)).build(canvas, r);
    Arch::full(portal(-15.9), radius, 0.45, (-0.32, 0.32))
        .broken(0.0, 0.85)
        .build(canvas, r);
    Arch::full(portal(-15.9), radius, 0.45, (-0.32, 0.32))
        .broken(PI - 0.55, PI)
        .build(canvas, r);
    Arch::full(portal(-18.8), radius, 0.45, (-0.32, 0.32))
        .broken(0.0, 1.9)
        .build(canvas, r);
    Arch::full(portal(-21.55), radius, 0.62, (-0.45, 0.48))
        .carved(0)
        .build(canvas, r);
    // Imposts carry every arch above head height.
    for (z, depth) in [
        (-9.40, 0.68),
        (-12.6, 0.36),
        (-15.9, 0.36),
        (-18.8, 0.36),
        (-21.55, 0.5),
    ] {
        for s in [-1.0f32, 1.0] {
            let x = s * (radius + 0.28);
            // The jambs close the gap between the dressed walls and the two portal
            // reveals. The intermediate ribs spring directly from the corridor walls.
            let axis = s * 2.90;
            if depth > 0.4 {
                let stone = Skin::tinted(Vec3::new(0.99, 0.95, 0.88), 0.023);
                for i in 0..5 {
                    let y = i as f32 * 0.55;
                    let (half, d) = if i == 0 {
                        (0.30, depth)
                    } else {
                        (0.26, depth - 0.05)
                    };
                    Poly::span(
                        Vec3::new(axis - half, if i == 0 { -0.03 } else { y }, z - d),
                        Vec3::new(axis + half, y + 0.544, z + d),
                    )
                    .emit(canvas.on(Mat::Stone), Mat4::IDENTITY, &stone);
                }
            }
            let path = [-1.0, 1.0].map(|side| {
                (
                    Vec3::new(s * 2.72, spring - 0.82, z + side * (depth - 0.024)),
                    Vec3::X * -s,
                )
            });
            let bracket = crown_profile(0.53, 0.30);
            moulding(
                canvas.on(Mat::Stone),
                &Moulding {
                    path: &path,
                    profile: &bracket,
                    up: Vec3::Y,
                    uv: RowUv::World,
                    color: [1.0, 0.97, 0.91, 1.0],
                    caps: true,
                },
            );
            let p = Poly::span(
                Vec3::new(x - 0.33, spring - 0.30, z - depth),
                Vec3::new(x + 0.33, spring - 0.005, z + depth),
            );
            p.emit(
                canvas.on(Mat::Stone),
                Mat4::IDENTITY,
                &Skin::tinted(stone_tint(r) * 1.03, 0.05).shuffled(r),
            );
        }
    }
    // What is left of the barrel vault between the portal and the breach.
    let rows = 13;
    for (z0, z1, keep) in [
        (-12.3f32, -10.05f32, 1.0f32),
        (-15.6, -12.9, 0.55),
        (-21.1, -19.1, 0.35),
    ] {
        for row in 0..rows {
            let (a0, a1) = (
                row as f32 / rows as f32 * PI,
                (row + 1) as f32 / rows as f32 * PI,
            );
            let mut z = z0;
            while z < z1 - 0.05 {
                let mut end = z + r.range(0.7, 1.15);
                if z1 - end < 0.4 {
                    end = z1;
                }
                let mid = (a0 + a1) * 0.5;
                let hold = fbm2(Vec2::new(mid * 1.6, (z + end) * 0.45), 23, 2) * 0.5 + 0.5;
                let near_wall = (mid / PI - 0.5).abs() * 2.0;
                let stay = keep + near_wall * 0.35;
                if hold < stay {
                    let corners = std::array::from_fn(|c| {
                        let a = if c & 1 > 0 { a0 + 0.004 } else { a1 - 0.004 };
                        let radius = if c & 2 > 0 {
                            radius + 0.62
                        } else {
                            radius + 0.24
                        };
                        Vec3::new(
                            a.cos() * radius,
                            spring + a.sin() * radius,
                            if c & 4 > 0 { end - 0.006 } else { z + 0.006 },
                        )
                    });
                    let mut p = Poly::hexahedron(corners);
                    p.chip((hold > stay - 0.12) as usize * 2, 0.22, r);
                    p.emit(
                        canvas.on(Mat::Stone),
                        Mat4::IDENTITY,
                        &Skin::tinted(stone_tint(r) * 0.95, 0.025).shuffled(r),
                    );
                }
                z = end;
            }
        }
    }
    for i in 0..10 {
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        let z = -13.0 - i as f32 * 0.9;
        ivy_curtain(
            canvas,
            Vec3::new(s * 2.55, r.range(4.2, 5.0), z),
            Vec3::X * -s,
            r.range(0.9, 1.6),
            r.range(1.0, 2.3),
            r,
        );
    }
}

/// Cradle of the stasis pod. Silver lies along Z with her feet towards the door; her back rests on
/// the dais level, so the bed is a shallow basin.
fn pod_base(canvas: &mut Canvas, r: &mut Rng) {
    let c = layout().pod - Vec3::Z * slm_level::SANCTUM_Z;
    let xf = at(c);
    // Superellipse outline shared by basin and rim.
    let outline = |t: f32, w: f32, l: f32| {
        let (s, k) = t.sin_cos();
        Vec3::new(
            s.signum() * s.abs().powf(0.62) * w,
            0.0,
            k.signum() * k.abs().powf(0.80) * l,
        )
    };
    let steps = 56;
    // The rim is high around the head (+Z) and opens at the feet.
    let rim_height = |t: f32| 0.10 + 0.30 * smoothstep(-0.55, 0.75, t.cos());
    let profile = |t: f32| {
        let h = rim_height(t);
        [
            (outline(t, 0.80, 1.36), 0.0),
            (outline(t, 0.86, 1.42), 0.05),
            (outline(t, 0.84, 1.40), h * 0.55),
            (outline(t, 0.78, 1.34), h * 0.92),
            (outline(t, 0.72, 1.28), h),
            (outline(t, 0.60, 1.14), h * 0.94),
            (outline(t, 0.55, 1.08), h * 0.40 + 0.01),
        ]
    };
    let shell = |mesh: &mut Mesh, bands: std::ops::Range<usize>, tint: f32| {
        for b in bands {
            let base = mesh.vertices.len() as u32;
            for i in 0..=steps {
                let t = i as f32 / steps as f32 * TAU;
                let (p, q) = (profile(t)[b], profile(t)[b + 1]);
                for (p, y) in [p, q] {
                    mesh.vertex(
                        c + p + Vec3::Y * y,
                        Vec3::Y,
                        Vec2::new(t * 1.2, -y),
                        [tint, tint, tint, 1.0],
                    );
                }
            }
            for i in 0..steps as u32 {
                let k = base + i * 2;
                mesh.quad(k, k + 2, k + 3, k + 1);
            }
        }
    };
    let mut silver = Mesh::default();
    shell(&mut silver, 1..3, 1.0);
    shell(&mut silver, 5..6, 0.85);
    silver.smooth_normals();
    canvas.on(Mat::Silver).append(&silver);
    let mut gold = Mesh::default();
    shell(&mut gold, 0..1, 1.0);
    shell(&mut gold, 3..5, 1.0);
    gold.smooth_normals();
    canvas.on(Mat::Gold).append(&gold);
    // Quilted bed, flush with the dais.
    let bed = canvas.on(Mat::Marble);
    let hub = bed.vertex(
        c + Vec3::Y * 0.004,
        Vec3::Y,
        Vec2::ZERO,
        [0.62, 0.72, 0.95, 1.0],
    );
    let ring: Vec<u32> = (0..=steps)
        .map(|i| {
            bed.vertex(
                c + outline(i as f32 / steps as f32 * TAU, 0.60, 1.14) + Vec3::Y * 0.004,
                Vec3::Y,
                Vec2::ZERO,
                [0.42, 0.52, 0.80, 1.0],
            )
        })
        .collect();
    for w in ring.windows(2) {
        bed.triangle(hub, w[0], w[1]);
    }
    let floor = xf
        * Mat4::from_cols(
            Vec3::X.extend(0.0),
            Vec3::NEG_Z.extend(0.0),
            Vec3::Y.extend(0.0),
            (Vec3::Y * 0.010).extend(1.0),
        );
    let glow = canvas.on(Mat::Aether);
    let seam: Vec<Vec2> = (0..steps)
        .map(|i| outline(i as f32 / steps as f32 * TAU, 0.535, 1.06))
        .map(|p| Vec2::new(p.x, -p.z))
        .collect();
    stroke(glow, floor, &seam, 0.022, true);
    for z in [-0.7f32, -0.35, 0.0, 0.35, 0.7] {
        stroke(
            glow,
            floor,
            &[Vec2::new(-0.34, z), Vec2::new(-0.12, z + 0.05)],
            0.012,
            false,
        );
        stroke(
            glow,
            floor,
            &[Vec2::new(0.12, z + 0.05), Vec2::new(0.34, z)],
            0.012,
            false,
        );
    }
    // Conduits feed the pod from six crystal sockets on the dais.
    for i in 0..6 {
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        let z = -0.55 + (i / 2) as f32 * 0.72;
        let to = c + Vec3::new(s * 0.84, 0.14, z);
        let from = c + Vec3::new(s * (1.62 + 0.12 * (i / 2) as f32), 0.03, z + 0.28);
        let mid = (from + to) * 0.5 + Vec3::Y * 0.22;
        let path: Vec<Vec3> = (0..=10)
            .map(|k| {
                let t = k as f32 / 10.0;
                from.lerp(mid, t).lerp(mid.lerp(to, t), t)
            })
            .collect();
        sweep(
            canvas.on(Mat::Silver),
            &path,
            8,
            |_| 0.034,
            |_, _| [0.9, 0.92, 0.95, 1.0],
        );
        for t in [0.2f32, 0.5, 0.8] {
            let k = (t * 10.0) as usize;
            let node = basis(path[k], path[k + 1] - path[k], Vec3::Y)
                * Mat4::from_quat(Quat::from_rotation_x(FRAC_PI_2));
            let band = [
                Vec2::new(0.036, -0.022),
                Vec2::new(0.050, -0.016),
                Vec2::new(0.050, 0.016),
                Vec2::new(0.036, 0.022),
            ];
            lathe(
                canvas.on(Mat::Gold),
                node,
                &band,
                10,
                RowUv::World,
                |_, _| 1.0,
                |_| [1.0; 4],
            );
        }
        let socket =
            [(0.16, 0.0), (0.16, 0.05), (0.12, 0.09), (0.07, 0.10)].map(|(x, y)| Vec2::new(x, y));
        lathe(
            canvas.on(Mat::Silver),
            at(from - Vec3::Y * 0.03),
            &socket,
            14,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
        crystal(
            canvas,
            from + Vec3::Y * 0.02,
            Vec3::new(s * 0.18, 1.0, r.range(-0.15, 0.15)),
            r.range(0.24, 0.36),
            0.055,
            r,
        );
    }
    // Headpiece: a lozenge crystal between two silver wings, the crest of the Order.
    let head = c + Vec3::new(0.0, 0.40, 1.42);
    crystal(canvas, head - Vec3::Y * 0.02, Vec3::Y, 0.42, 0.085, r);
    for s in [-1.0f32, 1.0] {
        for k in 0..4 {
            let f = k as f32;
            let root = head + Vec3::new(s * 0.10, 0.02 + 0.05 * f, -0.02);
            let tip = root + Vec3::new(s * (0.52 - 0.07 * f), 0.10 + 0.13 * f, -0.10);
            feather(
                canvas.on(Mat::Silver),
                root,
                tip,
                Vec3::NEG_Z + Vec3::Y * 0.3,
                0.065,
                0.012,
            );
        }
    }
}

/// Clusters of wild aether crystals behind the pod, where the stasis leaked for decades.
fn crystals(canvas: &mut Canvas, r: &mut Rng) {
    for (a, distance, count) in [
        (0.0f32, 8.55f32, 9),
        (0.55, 8.6, 5),
        (-0.62, 8.5, 7),
        (-1.45, 8.6, 4),
        (2.35, 8.65, 4),
    ] {
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let side = Vec3::new(a.cos(), 0.0, -a.sin());
        for i in 0..count {
            let t = i as f32 / count as f32;
            let offset = side * r.range(-0.8, 0.8) * (0.4 + 0.6 * t) + d * r.range(-0.12, 0.25);
            let lean = Vec3::new(
                offset.x * 0.5 - d.x * 0.25,
                1.0,
                offset.z * 0.5 - d.z * 0.25,
            );
            let height = r.range(0.55, 1.5) * (1.15 - 0.6 * t);
            crystal(
                canvas,
                d * distance + offset,
                lean,
                height,
                height * 0.13,
                r,
            );
        }
        debris(canvas, d * distance + side * r.range(-0.9, 0.9), 0.5, r);
        ivy_patch(
            canvas,
            d * 8.93 + Vec3::Y * r.range(2.0, 4.0) + side * 0.8,
            -d,
            1.4,
            r,
        );
    }
    let mesh = canvas.on(Mat::Aether);
    // Veins from the clusters to the pod.
    let floor = Mat4::from_cols(
        Vec3::X.extend(0.0),
        Vec3::NEG_Z.extend(0.0),
        Vec3::Y.extend(0.0),
        (Vec3::Y * 0.008).extend(1.0),
    );
    for a in [0.0f32, 0.55, -0.62] {
        let from = Vec2::new(a.sin() * 8.3, -a.cos() * 8.3);
        let to = Vec2::new(a.sin() * 2.7, -(3.6 + a.cos() * 2.7));
        let points: Vec<Vec2> = (0..=9)
            .map(|k| {
                from.lerp(to, k as f32 / 9.0)
                    + if k % 9 == 0 {
                        Vec2::ZERO
                    } else {
                        r.in_circle(0.10)
                    }
            })
            .collect();
        stroke(mesh, floor, &points, 0.028, false);
    }
    stroke(
        mesh,
        floor,
        &circle(Vec2::new(0.0, -3.6), 2.72, 64),
        0.022,
        true,
    );
}
