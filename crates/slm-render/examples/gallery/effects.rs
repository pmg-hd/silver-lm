//! Contact sheets of effects: every row is one burst, seen at four ages from left to right.

use glam::Vec3;
use slm_core::glam;
use slm_core::scene::{FxBurst, FxKind, Ribbon, RibbonKind, SceneFrame};

/// A burst and how many frames before the picture it goes off.
pub type Cue = (u32, FxBurst);

struct Row {
    kind: FxKind,
    height: f32,
    direction: Vec3,
    scale: f32,
}

fn row(kind: FxKind, height: f32, direction: Vec3, scale: f32) -> Row {
    Row {
        kind,
        height,
        direction,
        scale,
    }
}

fn sheet(origin: Vec3, spacing: f32, ages: [u32; 4], rows: &[Row]) -> Vec<Cue> {
    let mut cues = Vec::new();
    for r in rows {
        for (column, age) in ages.into_iter().enumerate() {
            let x = (column as f32 - 1.5) * spacing;
            let position = origin + Vec3::new(x, r.height, 0.0);
            cues.push((
                age,
                FxBurst {
                    kind: r.kind,
                    position,
                    direction: r.direction,
                    scale: r.scale,
                },
            ));
        }
    }
    cues
}

/// `(name, cues)`; all of them happen around `origin`, which lies on the ground.
pub fn sheets(origin: Vec3) -> Vec<(&'static str, Vec<Cue>)> {
    let (up, none) = (Vec3::Y, Vec3::ZERO);
    vec![
        (
            "fx_combat",
            sheet(
                origin,
                2.1,
                [1, 3, 6, 11],
                &[
                    row(FxKind::MetalSparks, 0.5, Vec3::X, 1.6),
                    row(FxKind::ParryFlash, 1.7, Vec3::X, 1.0),
                    row(FxKind::TelegraphGlint, 2.9, none, 1.0),
                    row(FxKind::TelegraphGlint, 3.6, none, -1.0),
                ],
            ),
        ),
        (
            "fx_aether",
            sheet(
                origin,
                2.1,
                [1, 3, 7, 14],
                &[
                    row(FxKind::HealMotes, 1.0, up, 1.0),
                    row(FxKind::MuzzleFlashBlue, 2.2, Vec3::X, 1.0),
                    row(FxKind::MuzzleFlashRed, 2.7, Vec3::X, 1.0),
                    row(FxKind::AetherBurst, 3.6, up, 1.2),
                ],
            ),
        ),
        (
            "fx_moves",
            sheet(
                origin,
                2.1,
                [1, 4, 8, 14],
                &[
                    row(FxKind::DodgeAfterimage, 1.0, none, 1.5),
                    row(FxKind::GrappleSpark, 2.8, Vec3::NEG_Y, 1.0),
                    row(FxKind::DodgeAfterimage, 3.9, none, 0.7),
                ],
            ),
        ),
        (
            "fx_ground",
            sheet(
                origin,
                2.1,
                [2, 6, 12, 20],
                &[
                    row(FxKind::LandDust, 0.02, up, 1.2),
                    row(FxKind::StoneChips, 1.5, up, 1.2),
                    row(FxKind::GrassClippings, 2.4, up, 1.0),
                    row(FxKind::FootDust, 3.4, up, 1.0),
                ],
            ),
        ),
        (
            "fx_blast",
            sheet(
                origin,
                4.4,
                [1, 4, 10, 22],
                &[row(FxKind::Explosion, 1.0, up, 1.2)],
            ),
        ),
        (
            "fx_collapse",
            sheet(
                origin,
                4.4,
                [2, 8, 16, 30],
                &[row(FxKind::Collapse, 3.5, Vec3::NEG_Y, 1.0)],
            ),
        ),
    ]
}

/// Sword arc, grapple beam and projectiles.
pub fn ribbons(frame: &mut SceneFrame, origin: Vec3) {
    let swing = |center: Vec3, from: f32, to: f32, tilt: f32| {
        let steps = 40;
        let points = (0..=steps)
            .map(|i| {
                let t = i as f32 / steps as f32;
                let a = from + (to - from) * t;
                let d = Vec3::new(a.cos(), a.sin() * tilt.sin(), a.sin() * tilt.cos());
                (center + d * 0.55, center + d * 1.45, 1.0 - t)
            })
            .collect();
        Ribbon {
            kind: RibbonKind::SwordTrail,
            points,
            color: Vec3::new(0.35, 1.5, 3.2),
        }
    };
    frame
        .ribbons
        .push(swing(origin + Vec3::new(-2.0, 1.2, 0.0), -0.4, 2.9, 1.1));
    frame
        .ribbons
        .push(swing(origin + Vec3::new(1.6, 1.1, 0.0), 3.6, 0.2, 0.35));
    let (from, to) = (
        origin + Vec3::new(-3.6, 1.0, 0.6),
        origin + Vec3::new(3.6, 3.9, -1.5),
    );
    let points = (0..=28)
        .map(|i| {
            let t = i as f32 / 28.0;
            let p = from.lerp(to, t) - Vec3::Y * (t * (1.0 - t)) * 0.5;
            (p, p, 0.0)
        })
        .collect();
    frame.ribbons.push(Ribbon {
        kind: RibbonKind::EnergyBeam,
        points,
        color: Vec3::new(0.5, 2.0, 4.6),
    });
    for (i, color) in [Vec3::new(5.0, 0.7, 0.3), Vec3::new(0.6, 2.4, 5.0)]
        .into_iter()
        .enumerate()
    {
        let head = origin + Vec3::new(2.8, 2.0 + 0.45 * i as f32, 0.8);
        let tail = head - Vec3::new(1.0, -0.1, 0.3).normalize() * 1.1;
        let points = vec![(tail, tail, 1.0), (head, head, 0.0)];
        frame.ribbons.push(Ribbon {
            kind: RibbonKind::Tracer,
            points,
            color,
        });
    }
}
