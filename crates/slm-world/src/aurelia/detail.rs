//! Local stonework and planting shared across the river district.
use super::*;
use crate::{masonry, organic};
use slm_core::math::Rng;
use slm_level::{river, road};

pub(super) fn paving() -> Canvas {
    let mut c = Canvas::default();
    let mut r = Rng::new(741);
    for k in 0..7 {
        let z = k as f32 * 6. / 7. - 3.;
        let mut x = -3.;
        while x < 2.99 {
            let mut end = x + r.range(0.86, 1.55);
            if end > 2.34 {
                end = 3.;
            }
            let offset = r.range(-0.01, 0.01);
            let outline = [
                Vec2::new(x + 0.008, z + 0.007),
                Vec2::new(end - 0.006, z + 0.007),
                Vec2::new(end - 0.008, z + 0.85),
                Vec2::new(x + 0.008, z + 0.85 + offset),
            ];
            let tint = Vec3::new(1.07, 1.09, 1.15) * r.range(0.75, 1.04);
            masonry::flagstone(&mut c, &outline, 0.024, 0.085, tint, &mut r);
            x = end;
        }
    }
    c
}

pub(super) fn district(art: &mut Vec<Grove>) {
    let mut r = Rng::new(28854);
    let mut vines = vec![];
    let mut boxes = vec![];
    let mut flowers = vec![];
    let mut masonry = vec![];
    let mut pots = vec![];
    let mut eaves = vec![];
    for p in town::plots() {
        let xf = at_yaw(p.foot, p.yaw);
        match p.kind {
            House | Mill | Inn | Weaver => {
                for i in 0..4 {
                    let face = xf
                        * Mat4::from_rotation_y(i as f32 * FRAC_PI_2)
                        * at(Vec3::Z * if i % 2 == 0 { 3.51 } else { 4.01 });
                    let edge = if i % 2 == 0 { 3.83 } else { 3.33 };
                    for side in [-1., 1.] {
                        masonry.push(face * at(Vec3::X * side * edge));
                        if r.unit() < 0.42 {
                            vines.push(face * at(Vec3::new(side * edge, 6.98, 0.23)));
                        }
                        if i == 0 || r.unit() < 0.4 {
                            let base = face
                                * at(Vec3::new(
                                    side * 2.15,
                                    if i == 0 { 1.0 } else { 4.34 },
                                    0.29,
                                ));
                            boxes.push(base);
                            for x in [-0.46, 0., 0.46] {
                                flowers.push(
                                    base * at_yaw(Vec3::new(x, 0.1, 0.), r.range(0., PI))
                                        * Mat4::from_scale(Vec3::splat(r.range(0.32, 0.55))),
                                );
                            }
                        }
                    }
                    if i % 2 == 0 {
                        eaves.push(
                            face * at(Vec3::new(0., 8., -1.54)) * Mat4::from_rotation_x(0.44),
                        );
                    }
                }
            }
            Lamp | Tree | Stall => {
                let q = xf
                    * at(match p.kind {
                        Lamp => Vec3::X * 0.52,
                        Tree => Vec3::Z * 0.63,
                        _ => Vec3::new(p.half.x + 0.25, 0., 0.72),
                    });
                pots.push(q);
                flowers.push(q * at(Vec3::Y * 0.48) * Mat4::from_scale(Vec3::splat(0.85)));
            }
            _ => {}
        }
    }
    let mut tile = Canvas::default();
    for i in -16..=16 {
        let x = i as f32 * 0.267;
        let tint = Vec3::new(0.72, 0.33, 0.14) * r.range(0.75, 1.24);
        turn(
            &mut tile,
            Mat::Stone,
            at(Vec3::new(x, 0.156, 0.)) * Mat4::from_rotation_x(FRAC_PI_2),
            &[
                (0.01, -2.21),
                (0.072, -2.2),
                (0.085, 2.16),
                (0.108, 2.17),
                (0.103, 2.26),
                (0.05, 2.27),
                (0.018, 2.21),
            ],
            7,
            tint,
        );
    }
    let mut quoin = Canvas::default();
    for j in 0..14 {
        block(
            &mut quoin,
            if j == 6 || j == 13 {
                Mat::Trim
            } else {
                Mat::Stone
            },
            Vec3::Y * (0.25 + 0.495 * j as f32),
            Vec3::new(
                if j % 2 == 0 { 0.32 } else { 0.21 },
                0.234,
                r.range(0.08, 0.16),
            ),
            Vec3::new(0.9, 0.795, 0.66) * r.range(0.76, 1.16),
        );
    }
    let mut boxwood = Canvas::default();
    for j in 0..3 {
        block(
            &mut boxwood,
            Mat::Bark,
            Vec3::Y * (j as f32 - 1.) * 0.095,
            Vec3::new(0.73, 0.044, 0.195),
            OAK,
        );
    }
    for x in [-0.55, 0.55] {
        block(
            &mut boxwood,
            Mat::Copper,
            Vec3::X * x,
            Vec3::new(0.04, 0.155, 0.208),
            WHITE,
        );
    }
    let mut pot = Canvas::default();
    turn(
        &mut pot,
        Mat::Stone,
        Mat4::IDENTITY,
        &[
            (0.24, 0.),
            (0.2, 0.11),
            (0.33, 0.35),
            (0.33, 0.42),
            (0.28, 0.48),
            (0.31, 0.5),
            (0.31, 0.55),
            (0.225, 0.54),
            (0.01, 0.41),
        ],
        12,
        RED * 0.78,
    );
    let mut ivy = Canvas::default();
    organic::ivy_curtain(&mut ivy, Vec3::ZERO, Vec3::Z, 1.34, 2.93, &mut r);
    let mut lilies = vec![];
    for s in [-1., 1.] {
        for i in 0..23 {
            let z = -697. - 1.57 * i as f32;
            let x = -10. + s * r.range(2., 2.64);
            lilies.push(at_yaw(Vec3::new(x, town::CANAL.level, z), r.range(0., PI)));
            if i % 2 == 0 {
                vines.push(
                    at_yaw(Vec3::new(-10. + s * 2.92, town::Y, z), -s * FRAC_PI_2)
                        * Mat4::from_scale(Vec3::new(1.4, 0.54, 1.)),
                );
            }
        }
    }
    art.extend([
        ("window_boxes", boxwood, boxes),
        ("orchard_bloom", organic::bush(0.72, true, 735), flowers),
        ("terracotta", pot, pots),
        ("cornerstones", quoin, masonry),
        ("pantiles", tile, eaves),
        ("hanging_garden", ivy, vines),
    ]);
    let mut ferns = vec![];
    let mut reeds = vec![];
    let mut pebble = vec![];
    let mut islets = vec![];
    for s in [-1., 1.] {
        for i in 0..150 {
            let z = -383. - i as f32 * 2.;
            let x = s * (r.range(42.12, 43.85) + 1.55 * (z * 0.09 + s).cos());
            let xf = at_yaw(Vec3::new(x, river::RIVER.level - 0.18, z), -s * FRAC_PI_2);
            if (z * 0.37 + s).cos() + r.unit() > 0.46 {
                islets.push(
                    xf * Mat4::from_scale(Vec3::new(r.range(0.76, 1.24), r.range(0.42, 1.85), 1.)),
                );
                for j in -1..2 {
                    let q = xf
                        * at_yaw(
                            Vec3::new(j as f32 * 0.69, 0.12, r.range(0.24, 1.39)),
                            r.range(0., PI),
                        );
                    reeds.push(q * Mat4::from_scale(Vec3::splat(r.range(0.61, 1.36))));
                }
                lilies.push(xf * at(Vec3::new(0., 0.18, 2.21)));
            }
        }
        for _ in 0..1600 {
            let z = r.range(-659., -435.);
            let (height, trail) = if z < road::END {
                (town::height as fn(f32, f32) -> f32, town::trail(z))
            } else {
                (road::height as fn(f32, f32) -> f32, road::trail(z))
            };
            let x = trail + s * r.range(1.2, 30.);
            let y = height(x, z);
            if x.abs() > 33. || y < river::RIVER.level - 0.15 {
                continue;
            }
            let q = at_yaw(Vec3::new(x, y - 0.04, z), r.range(0., PI));
            if r.unit() < 0.46 {
                pebble.push(q * Mat4::from_scale(Vec3::splat(r.range(0.32, 1.18))));
            } else if (x - trail).abs() > 3.6
                && (x.abs() > 15. || !(-519. ..-466.).contains(&z))
                && (z * 0.28 + x * 0.4).cos() + r.unit() > 0.16
            {
                ferns.push(q * Mat4::from_scale(Vec3::splat(r.range(0.4, 1.64))));
            }
        }
    }
    let mut gravel = Canvas::default();
    for _ in 0..6 {
        let p = Vec3::new(r.range(-0.42, 0.42), 0., r.range(-0.56, 0.56));
        let size = r.range(0.3, 1.);
        organic::boulder(&mut gravel, p, Vec3::new(0.16, 0.085, 0.13) * size, &mut r);
    }
    let mut bar = Canvas::default();
    for _ in 0..5 {
        let p = Vec3::new(r.range(-1.4, 1.4), 0., r.range(-0.64, 0.45));
        let h = Vec3::new(r.range(0.48, 1.1), r.range(0.27, 0.86), r.range(0.63, 1.25));
        organic::boulder(&mut bar, p, h, &mut r);
    }
    bar.place(&organic::bush(1.17, false, 681), at(Vec3::Y * 0.39));
    art.extend([
        ("shore_alder", bar, islets),
        ("river_sedge", organic::tuft(1, 1.05, 1.26, 6, 913), reeds),
        ("river_lilies", organic::lilies(0.52, 772), lilies),
        ("road_gravel", gravel, pebble),
        ("road_ferns", organic::understory(4508, 4, 4, 2), ferns),
    ]);
}
