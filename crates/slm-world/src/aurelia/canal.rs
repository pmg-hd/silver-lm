//! The upper canal, its water stairs and the footings of the lower river crossing.
use super::*;
use crate::kit::sweep;

pub(super) fn draw(c: &mut Canvas, plot: &town::Plot) {
    let h = plot.half;
    let center = plot.foot + Vec3::Y * h.y;
    let top = center + Vec3::Y * h.y;
    match plot.kind {
        Foundation => block(c, Mat::Ashlar, center, h, Vec3::new(0.38, 0.46, 0.44)),
        CanalBed => {
            block(c, Mat::LakeBed, center, h, Vec3::new(0.6, 0.8, 0.74));
            // A darker course at the waterline carries the damp colour along both banks.
            for side in [-1., 1.] {
                let p = Vec3::new(
                    center.x + side * (h.x - 0.01),
                    town::CANAL.level - 0.28,
                    center.z,
                );
                block(
                    c,
                    Mat::Ashlar,
                    p,
                    Vec3::new(0.025, 0.42, h.z),
                    Vec3::new(0.31, 0.48, 0.39),
                );
            }
        }
        WaterStep => {
            block(c, Mat::Slab, center, h, WHITE);
            // Glazed nosing makes the submerged treads readable through the water.
            let dir = (town::CANAL.center.x - center.x).signum();
            let edge = top + Vec3::new(dir * (h.x - 0.025), -0.018, 0.);
            block(c, Mat::Marble, edge, Vec3::new(0.032, 0.024, h.z), TEAL);
        }
        Sluice => sluice(c, center, h),
        Corbel => {
            block(c, Mat::Stone, center, h, WHITE);
            block(
                c,
                Mat::Marble,
                top - Vec3::Y * 0.11,
                Vec3::new(h.x + 0.045, 0.08, h.z),
                BLUE,
            );
        }
        BridgePier => {
            block(c, Mat::Ashlar, center, h, WHITE);
            for y in [top.y - 0.3, top.y - 0.74] {
                block(
                    c,
                    Mat::Marble,
                    center.with_y(y),
                    Vec3::new(h.x + 0.12, 0.105, h.z + 0.12),
                    WHITE,
                );
            }
        }
        Pile => {
            block(c, Mat::Bark, center, h, OAK);
            for dy in [0.09, 0.53] {
                block(
                    c,
                    Mat::Copper,
                    top - Vec3::Y * dy,
                    Vec3::new(h.x + 0.02, 0.043, h.z + 0.02),
                    WHITE,
                );
            }
        }
        _ => unreachable!(),
    }
}

/// Bronze ties and an inset strip mark the two deck edges without reducing headroom.
pub(super) fn fascia(c: &mut Canvas, deck: Vec3, h: Vec3) {
    for side in [-1., 1.] {
        let p = deck + Vec3::new(0., -h.y, h.z * side);
        block(c, Mat::Marble, p, Vec3::new(h.x, 0.082, 0.02), TEAL);
        for i in -5..=5 {
            let tie = p + Vec3::X * (i as f32 * 0.5);
            block(c, Mat::Gold, tie, Vec3::new(0.036, h.y, 0.029), WHITE);
        }
    }
}

fn sluice(c: &mut Canvas, center: Vec3, h: Vec3) {
    block(c, Mat::Ashlar, center, h, Vec3::splat(0.6));
    let crest = center + Vec3::Y * h.y;
    block(
        c,
        Mat::Marble,
        crest - Vec3::Y * 0.095,
        Vec3::new(h.x, 0.095, h.z + 0.045),
        WHITE,
    );
    for side in [-1., 1.] {
        let face = crest + Vec3::Z * (side * h.z);
        // Paired oak leaves, with a longer tail on the river side of the lock.
        let length = if side > 0. {
            13.8
        } else {
            crest.y - town::CANAL_BED
        };
        for i in -6..6 {
            let p = face + Vec3::new((i as f32 + 0.5) * 0.415, -length * 0.5 - 0.2, 0.);
            block(c, Mat::Bark, p, Vec3::new(0.204, length * 0.5, 0.023), OAK);
        }
        for x in [-2.56, 0., 2.56] {
            let p = face + Vec3::new(x, -length * 0.5 - 0.2, 0.);
            block(
                c,
                Mat::Copper,
                p,
                Vec3::new(0.075, length * 0.5, 0.05),
                WHITE,
            );
        }
        for i in 0..(length / 1.5).ceil() as i32 {
            let p = face + Vec3::new(0., -0.45 - 1.5 * i as f32, 0.);
            block(c, Mat::Copper, p, Vec3::new(2.64, 0.059, 0.064), WHITE);
        }
        for x in [-1.28, 1.28] {
            let boss = face + Vec3::new(x, -0.76, 0.07 * side);
            block(c, Mat::Gold, boss, Vec3::new(0.06, 0.095, 0.063), WHITE);
            let ring: Vec<_> = (0..=16)
                .map(|i| {
                    let (s, t) = (i as f32 * PI / 8.).sin_cos();
                    boss + Vec3::new(s * 0.18, (t - 1.) * 0.18, 0.027 * side)
                })
                .collect();
            sweep(c.on(Mat::Copper), &ring, 6, |_| 0.029, |_, _| [1.; 4]);
        }
    }
}
