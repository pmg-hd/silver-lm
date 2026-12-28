//! What surrounds the walkable slabs: fallen arcades, islets and stones held by broken gravity.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Vec2, Vec3};
use slm_core::math::Rng;

use crate::dress::{deck, floating_tablet, pier_shaft};
use crate::kit::{Canvas, at, at_yaw};
use crate::masonry::{Arch, ColumnSpec, column, debris};
use crate::organic::{hanging_rock, ivy_curtain, root};

pub fn build() -> Canvas {
    let mut canvas = Canvas::default();
    let r = &mut Rng::new(0xCA05);
    arcade(&mut canvas, r);
    drifting_stones(&mut canvas, r);
    chasm(&mut canvas, r);
    fracture(&mut canvas, r);
    canvas
}

/// Side arcade along the vista terrace. It stands on its own piers, more than a metre away from
/// the walkable edge, and opens towards the temple.
fn arcade(canvas: &mut Canvas, r: &mut Rng) {
    let columns = [
        (-9.4f32, -23.2f32, 9.0f32),
        (-9.4, -28.4, 9.0),
        (-9.4, -33.6, 5.2),
        (9.6, -23.6, 6.4),
        (9.6, -33.2, 9.0),
    ];
    for (i, (x, z, height)) in columns.into_iter().enumerate() {
        let base = Vec3::new(x, -1.6, z);
        pier_shaft(canvas, base, Vec2::splat(1.05), -31.0, r);
        let whole = height > 8.0;
        column(
            canvas,
            base,
            ColumnSpec {
                radius: 0.62,
                height,
                whole,
                band: i as u32 % 4,
                remote: false,
            },
            r,
        );
    }
    // Arch between the two whole columns on the left; frame +X runs along -Z.
    let span = 5.2;
    let frame = |z: f32| at_yaw(Vec3::new(-9.4, 7.4, z), FRAC_PI_2);
    let radius = span * 0.5 - 0.35;
    Arch::full(frame(-25.8), radius, 0.62, (-0.55, 0.55))
        .carved(0)
        .build(canvas, r);
    Arch::full(frame(-31.0), radius, 0.62, (-0.55, 0.55))
        .broken(PI * 0.56, PI)
        .carved(0)
        .build(canvas, r);
    let top = Vec2::new(0.62, 5.6);
    deck(
        canvas,
        Vec2::new(-9.4 - top.x, -25.8 - top.y * 0.5),
        Vec2::new(-9.4 + top.x, -25.8 + top.y * 0.5),
        10.95,
        0.75,
        r,
    );
    for z in [-23.8, -25.4, -27.6] {
        ivy_curtain(
            canvas,
            Vec3::new(-8.72, 10.4, z),
            Vec3::X,
            r.range(1.2, 1.9),
            r.range(1.6, 3.4),
            r,
        );
    }
    Arch::full(
        at_yaw(Vec3::new(9.6, 7.4, -30.6), FRAC_PI_2),
        radius,
        0.62,
        (-0.55, 0.55),
    )
    .broken(0.0, PI * 0.36)
    .carved(0)
    .build(canvas, r);
}

/// Fragments of the lost spans, frozen in mid-air well below the jump line.
fn drifting_stones(canvas: &mut Canvas, r: &mut Rng) {
    for (z0, z1, count) in [
        (-34.0f32, -37.4f32, 7),
        (
            slm_level::causeway::TAKEOFF,
            slm_level::causeway::LANDING,
            22,
        ),
        (-80.0, -107.0, 34),
        (-252.0, -255.6, 7),
        (-263.6, -275.0, 18),
        (-284.0, -311.0, 30),
        (-317.5, -333.0, 16),
    ] {
        let ground = if z0 < -200.0 { 4.0 } else { 0.0 };
        for _ in 0..count {
            let side = r.range(-1.0, 1.0);
            let p = Vec3::new(
                side * 7.0,
                ground - r.range(3.2, 9.5) + side.abs() * 1.2,
                r.range(z1, z0),
            );
            debris(canvas, p, r.range(0.35, 1.5), r);
        }
    }
}

/// Small island with a ruined colonnade; the building block of the flanks.
pub fn islet(canvas: &mut Canvas, center: Vec3, radius: f32, columns: usize, r: &mut Rng) {
    let extent = move |a: f32| radius * (1.0 + 0.14 * (a * 3.0 + center.x).sin());
    hanging_rock(canvas, center, &extent, radius * 2.3, 26, r);
    crate::garden::turf(canvas, center + Vec3::Y * 0.1, radius * 1.02, r);
    for i in 0..columns {
        let a = (i as f32 + 0.3) / columns as f32 * TAU;
        let p = center + Vec3::new(a.sin(), 0.0, a.cos()) * radius * 0.62;
        let height = if i % 3 == 0 {
            radius * 1.35
        } else {
            radius * r.range(0.4, 0.9)
        };
        column(
            canvas,
            p,
            ColumnSpec {
                radius: radius * 0.105,
                height,
                whole: i % 3 == 0,
                band: i as u32 % 4,
                remote: true,
            },
            r,
        );
    }
    for _ in 0..7 {
        let a = r.range(0.0, TAU);
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        root(
            canvas,
            center + d * radius * 0.7 - Vec3::Y * 1.5,
            d * 0.4 - Vec3::Y,
            radius * 0.9,
            0.08,
            r,
        );
    }
}

/// Flanks of the swing: two islets and the stumps of the span that used to cross.
fn chasm(canvas: &mut Canvas, r: &mut Rng) {
    islet(canvas, Vec3::new(-15.5, 0.5, -90.0), 4.4, 4, r);
    islet(canvas, Vec3::new(16.5, -2.0, -99.0), 5.2, 5, r);
    floating_tablet(
        canvas,
        Vec3::new(-11.4, -2.6, -92.4),
        Vec3::new(0.75, 0.05, 0.66),
        2.8,
        0,
        r,
    );
    floating_tablet(
        canvas,
        Vec3::new(11.7, -4.8, -95.6),
        Vec3::new(-0.7, 0.05, 0.7),
        3.2,
        1,
        r,
    );
    // Lone pier in the middle of the gap, broken far below the arc of the swing.
    pier_shaft(
        canvas,
        Vec3::new(0.0, -7.2, -93.5),
        Vec2::new(2.6, 1.7),
        -31.0,
        r,
    );
    let xf = at(Vec3::new(0.0, -8.4, -93.5));
    let frame = xf * Mat4::from_rotation_y(-FRAC_PI_2) * at(Vec3::new(-7.2, 0.0, 0.0));
    Arch::full(frame, 5.4, 0.7, (-2.2, 2.2))
        .broken(0.0, 0.62)
        .build(canvas, r);
}

/// Ruins that flank the collapsing bridge.
fn fracture(canvas: &mut Canvas, r: &mut Rng) {
    for (x, z, height) in [
        (-6.6f32, -243.0f32, 9.5f32),
        (6.6, -246.5, 6.0),
        (6.8, -254.0, 9.5),
        (7.2, -270.0, 5.2),
        (-7.0, -281.0, 9.5),
        (7.0, -282.0, 7.0),
    ] {
        let base = Vec3::new(x, 1.6, z);
        pier_shaft(canvas, base, Vec2::splat(1.05), -31.0, r);
        column(
            canvas,
            base,
            ColumnSpec {
                radius: 0.62,
                height,
                whole: height > 9.0,
                band: 1,
                remote: false,
            },
            r,
        );
    }
    islet(canvas, Vec3::new(-16.0, 3.5, -296.0), 5.0, 5, r);
    islet(canvas, Vec3::new(18.0, 1.5, -306.0), 5.6, 4, r);
    floating_tablet(
        canvas,
        Vec3::new(-11.4, 0.0, -293.0),
        Vec3::new(0.7, 0.05, 0.7),
        3.0,
        2,
        r,
    );
    for z in [-290.0f32, -322.5] {
        pier_shaft(
            canvas,
            Vec3::new(0.0, -3.0, z),
            Vec2::new(2.2, 1.6),
            -31.0,
            r,
        );
    }
}
