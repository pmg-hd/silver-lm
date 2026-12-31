//! Sandstone rotundas above the cloud forest. Shared carved parts in local metres.
use crate::{
    aurelia::turn,
    garden::Grove,
    kit::{Canvas, Mat, RowUv, at, at_yaw, lathe, sweep},
    masonry, organic,
};
use glam::{Mat4, Vec2, Vec3};
use slm_core::math::Rng;
use slm_level::canopy as plan;
use std::f32::consts::{FRAC_PI_2, TAU};

mod interior;
pub use interior::lamps;

const JADE: Vec3 = Vec3::new(0.21, 0.56, 0.46);
const STONE: Vec3 = Vec3::new(0.57, 0.47, 0.34);
const BRASS: Vec3 = Vec3::new(0.93, 0.72, 0.46);
fn rad(a: f32) -> Vec3 {
    Vec3::new(a.sin(), 0., a.cos())
}
fn scale(x: f32, y: f32) -> Mat4 {
    Mat4::from_scale(Vec3::new(x, y, x))
}
fn cord(c: &mut Canvas, material: Mat, path: &[Vec3], radius: f32) {
    sweep(
        c.on(material),
        path,
        7,
        |_| radius,
        |_, _| [0.74, 0.65, 0.46, 1.],
    );
}
fn flute(c: &mut Canvas, xf: Mat4, sections: &[(f32, f32)], color: Vec3) {
    let rows = sections
        .iter()
        .map(|&(x, y)| Vec2::new(x, y))
        .collect::<Vec<_>>();
    lathe(
        c.on(Mat::Sculpted),
        xf,
        &rows,
        36,
        RowUv::World,
        |a, _| 1. + 0.085 * (a * 12.).cos(),
        |_| color.extend(1.).to_array(),
    );
}
fn pier(r: &mut Rng) -> Canvas {
    let mut c = Canvas::default();
    let u = Mat4::IDENTITY;
    turn(
        &mut c,
        Mat::Ashlar,
        u,
        &[
            (0.86, 0.),
            (0.86, 0.28),
            (0.72, 0.33),
            (0.71, 0.59),
            (0.49, 0.85),
            (0.44, 6.12),
            (0.78, 6.53),
            (0.86, 6.9),
            (0.75, 7.),
            (0.001, 7.),
        ],
        16,
        STONE,
    );
    flute(
        &mut c,
        u,
        &[
            (0.53, 0.93),
            (0.57, 1.25),
            (0.47, 5.6),
            (0.66, 6.18),
            (0.58, 6.42),
        ],
        JADE,
    );
    for h in [0.55, 1.14, 5.86, 6.55] {
        turn(
            &mut c,
            Mat::Trim,
            at(Vec3::Y * h),
            &[(0.49, -0.18), (0.72, -0.11), (0.73, 0.14), (0.56, 0.2)],
            18,
            BRASS,
        );
        turn(
            &mut c,
            Mat::Gold,
            at(Vec3::Y * h),
            &[(0.74, -0.03), (0.74, 0.03)],
            18,
            BRASS,
        );
    }
    for i in 0..4 {
        let a = i as f32 * FRAC_PI_2;
        organic::root(
            &mut c,
            rad(a) * 0.57 + Vec3::Y * 6.78,
            rad(a) - Vec3::Y,
            3.,
            0.095,
            r,
        );
    }
    organic::ivy_curtain(&mut c, Vec3::new(0., 6.92, 0.75), Vec3::Z, 1.6, 2.8, r);
    c
}
fn face(c: &mut Canvas, p: Vec3, kind: usize, size: f32) {
    let m = at(p) * Mat4::from_rotation_x(FRAC_PI_2) * scale(size, size);
    turn(
        c,
        Mat::Stone,
        m,
        &[(0.83, -0.13), (1., 0.), (0.88, 0.13), (0.001, 0.13)],
        16,
        JADE * 0.45,
    );
    turn(
        c,
        Mat::Gold,
        m,
        &[(0.98, 0.04), (0.94, 0.19), (0.83, 0.19), (0.8, 0.11)],
        20,
        BRASS,
    );
    organic::rune(
        c.on(Mat::Aether),
        at(p + Vec3::Z * size * 0.15),
        size * 1.26,
        kind,
    );
}
// The rain cat's fangs flank the waterfall, so the source is readable
// from the lower terraces even before the crown is visible.
fn rain_cat() -> Canvas {
    let mut c = Canvas::default();
    let disk = Mat4::from_rotation_x(FRAC_PI_2);
    turn(
        &mut c,
        Mat::Sculpted,
        disk,
        &[
            (1.18, -0.51),
            (1.4, 0.),
            (1.12, 0.51),
            (0.48, 0.72),
            (0.01, 0.71),
        ],
        10,
        STONE,
    );
    for s in [-1., 1.] {
        let eye = at(Vec3::new(0.53 * s, 0.21, 0.64))
            * Mat4::from_rotation_z(s * 0.32)
            * Mat4::from_scale(Vec3::new(1., 0.61, 1.))
            * disk;
        turn(
            &mut c,
            Mat::Gold,
            eye,
            &[(0.52, -0.3), (0.48, 0.12), (0.32, 0.18), (0.26, 0.09)],
            8,
            BRASS,
        );
        turn(
            &mut c,
            Mat::Aether,
            eye,
            &[(0.29, 0.), (0.24, 0.12), (0.01, 0.16)],
            8,
            Vec3::ONE,
        );
        turn(
            &mut c,
            Mat::Sculpted,
            at(Vec3::new(s * 0.99, 0.79, 0.)) * disk,
            &[
                (0.49, -0.3),
                (0.58, 0.19),
                (0.44, 0.49),
                (0.29, 0.34),
                (0.01, 0.26),
            ],
            9,
            JADE,
        );
        turn(
            &mut c,
            Mat::Sculpted,
            at(Vec3::new(s * 0.46, -0.31, 0.62)) * disk,
            &[(0.64, -0.24), (0.56, 0.27), (0.36, 0.52), (0.01, 0.58)],
            8,
            STONE * 1.3,
        );
        turn(
            &mut c,
            Mat::Gold,
            at(Vec3::new(s * 0.54, -0.56, 0.94)),
            &[(0.015, -0.93), (0.14, -0.48), (0.19, 0.)],
            7,
            BRASS,
        );
        cord(
            &mut c,
            Mat::Trim,
            &[
                Vec3::new(0., 0.41, 0.68),
                Vec3::new(s * 0.65, 0.68, 0.61),
                Vec3::new(s * 1.28, 0.58, 0.3),
            ],
            0.15,
        );
    }
    turn(
        &mut c,
        Mat::Sculpted,
        at(Vec3::new(0., -0.13, 0.82)) * disk,
        &[(0.43, -0.22), (0.32, 0.43), (0.01, 0.53)],
        5,
        JADE * 0.45,
    );
    c
}
pub fn spouts() -> impl Iterator<Item = (Mat4, slm_core::scene::Waterfall)> {
    [plan::COURT, plan::NEST, plan::WELL, plan::CROWN]
        .into_iter()
        .flat_map(|p| {
            let radius = if p == plan::COURT {
                10.
            } else if p == plan::NEST {
                5.5
            } else {
                11.
            };
            [-0.65, 0.65].into_iter().map(move |a| {
                let mask = p + rad(a) * radius - Vec3::Y * 2.;
                let top = mask + rad(a) * 0.88 - Vec3::Y * 0.68;
                (
                    at_yaw(mask, a),
                    slm_core::scene::Waterfall {
                        top,
                        bottom: (top + rad(a) * 1.2).with_y(-13.5),
                        width: 0.91,
                    },
                )
            })
        })
}
pub fn runner() -> Canvas {
    let mut c = Canvas::default();
    let axle = Mat4::from_rotation_z(FRAC_PI_2);
    turn(
        &mut c,
        Mat::Steel,
        at(Vec3::Y * 0.12) * axle,
        &[
            (0.002, -0.084),
            (0.113, -0.074),
            (0.113, -0.046),
            (0.071, -0.03),
            (0.071, 0.03),
            (0.113, 0.046),
            (0.113, 0.074),
            (0.002, 0.084),
        ],
        12,
        Vec3::ONE,
    );
    for sign in [-1., 1.] {
        let hub = Vec3::new(sign * 0.094, 0.12, 0.);
        turn(
            &mut c,
            Mat::Gold,
            at(hub) * axle,
            &[
                (0.002, -0.026),
                (0.064, -0.014),
                (0.064, 0.014),
                (0.002, 0.026),
            ],
            10,
            BRASS,
        );
        cord(
            &mut c,
            Mat::Gold,
            &[
                hub,
                hub - Vec3::Y * 0.21,
                Vec3::new(sign * 0.19, -plan::HANDLE_DROP, 0.),
            ],
            0.029,
        );
    }
    turn(
        &mut c,
        Mat::Bark,
        at(-Vec3::Y * plan::HANDLE_DROP) * axle,
        &[
            (0.001, -0.23),
            (0.042, -0.216),
            (0.033, -0.17),
            (0.033, 0.17),
            (0.042, 0.216),
            (0.001, 0.23),
        ],
        9,
        STONE,
    );
    c
}

fn forest(r: &mut Rng) -> Canvas {
    // Banana leaves fold over a tapering spine. Each successive pair curls down.
    let mut c = Canvas::default();
    let crown = Vec3::new(0.83, 5.1, 0.);
    let trunk = [Vec3::NEG_Y, Vec3::Y * 1.6, Vec3::new(0.42, 3.5, 0.), crown];
    sweep(
        c.on(Mat::Bark),
        &trunk,
        8,
        |t| 0.34 - t * 0.21,
        |_, _| [0.61, 0.62, 0.39, 1.],
    );
    for i in 0..15 {
        let d = rad(i as f32 * 2.4);
        let side = d.cross(Vec3::Y);
        let len = r.range(2.3, 4.5);
        let up = 1.4 + i as f32 * 0.18;
        let mid = |t: f32| crown + d * t * len + Vec3::Y * (up * t - 3.24 * t * t);
        let path: Vec<_> = (0..8).map(|j| mid(j as f32 / 7.)).collect();
        cord(&mut c, Mat::Bark, &path, 0.024);
        let green = Vec3::new(r.range(0.13, 0.38), r.range(0.62, 1.), 0.14);
        for j in 1..8 {
            let t = j as f32 / 8.;
            let width = (t * std::f32::consts::PI).sin() * r.range(0.36, 0.57);
            for s in [-1., 1.] {
                let tip = (side * s - Vec3::Y * 0.56) * width + d * 0.23;
                let points = [
                    mid(t),
                    mid(t + 0.13),
                    mid(t + 0.115) + tip * 0.83,
                    mid(t) + tip,
                ];
                for back in [false, true] {
                    let mut q = points;
                    if back {
                        q.reverse();
                    }
                    c.on(Mat::Stone).flat_quad(
                        q,
                        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                        (green * (0.54 + t * 0.52)).extend(1.).to_array(),
                    );
                }
            }
        }
    }
    c
}
pub fn build() -> Vec<Grove> {
    let mut r = Rng::new(51984);
    let mut c = Canvas::default();
    let mut floor = Canvas::default();
    masonry::pave_disc(
        &mut floor,
        Vec2::ZERO,
        5.,
        false,
        0.,
        &[(1.05, 1.28, 1), (4.36, 4.63, 2)],
        &mut r,
    );
    for mesh in floor.meshes.values_mut() {
        mesh.tint(|p, _| STONE * 1.18 + Vec3::splat(0.07 * (p.x + p.z).cos()));
    }
    let mut wall = Canvas::default();
    turn(
        &mut wall,
        Mat::Ashlar,
        Mat4::IDENTITY,
        &[
            (4.96, -16.),
            (4.76, -4.),
            (4.98, -3.84),
            (4.96, -2.98),
            (4.68, -2.89),
            (4.81, -0.7),
            (4.99, -0.4),
            (4.99, -0.055),
            (0.001, -0.055),
        ],
        48,
        STONE,
    );
    for h in [-3.6, -0.52] {
        turn(
            &mut wall,
            Mat::Trim,
            at(Vec3::Y * h),
            &[(4.78, -0.34), (5.03, -0.18), (5.05, 0.15), (4.92, 0.23)],
            48,
            JADE,
        );
    }
    let mut ledge = Canvas::default();
    organic::ivy_curtain(&mut ledge, Vec3::ZERO, Vec3::Z, 2.7, 4.1, &mut r);
    for i in -1..2 {
        organic::root(
            &mut ledge,
            Vec3::X * i as f32,
            Vec3::Z - Vec3::Y,
            5.,
            0.13,
            &mut r,
        );
    }
    let (
        mut floors,
        mut shafts,
        mut drapes,
        mut foliage,
        mut trees,
        mut palms,
        mut cliffs,
        mut piers,
    ) = (
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
    );
    for (p, radius) in plan::PADS {
        floors.push(at(p) * scale(radius / 5., 1.));
        shafts.push(at(p) * scale(radius / 5., (p.y + 16.) / 16.));
        for i in 0..(radius * 3.) as usize {
            let a = i as f32 * 2.4;
            if r.unit() < 0.57 {
                drapes.push(
                    at_yaw(p + rad(a) * radius - Vec3::Y * 0.12, a) * scale(1., r.range(0.5, 1.63)),
                );
            }
            if radius > 4. && a.sin().abs() > 0.6 {
                let q = p + rad(a) * (radius - r.range(0.15, 0.72));
                let s = r.range(0.55, 1.57);
                foliage.push(at_yaw(q, a) * scale(s, s));
            }
        }
    }
    for (p, h) in plan::pillars() {
        piers.push(at_yaw(p, r.range(0., TAU)) * scale(1., h / 7.));
        let s = r.range(1., 2.);
        foliage.push(at_yaw(p + Vec3::Y * h, r.range(0., TAU)) * scale(s, s));
    }
    let mut cornice = Canvas::default();
    let mut cornices = vec![];
    let arc: Vec<_> = (-5..=5).map(|i| rad(i as f32 * 0.16) * 10.).collect();
    cord(&mut cornice, Mat::Stone, &arc, 0.64);
    cord(
        &mut cornice,
        Mat::Gold,
        &arc.iter().map(|p| *p + Vec3::Y * 0.6).collect::<Vec<_>>(),
        0.095,
    );
    // Open oculus. Crown petals converge above the site of the second phase.
    for (o, h) in [(plan::COURT, 7.), (plan::WELL, 10.), (plan::CROWN, 14.)] {
        for side in [-1., 1.] {
            let xf = at_yaw(o + Vec3::Y * h, side * FRAC_PI_2);
            cornices.push(xf);
            for p in &arc {
                drapes.push(xf * at(*p) * scale(1., r.range(0.5, 1.3)));
            }
            for i in [-3, 0, 3] {
                let d = rad(side * FRAC_PI_2 + i as f32 * 0.25);
                let end = if o == plan::CROWN { 0.5 } else { 5.8 };
                let path = [
                    o + d * 10. + Vec3::Y * h,
                    o + d * 8. + Vec3::Y * (h + 2.4),
                    o + d * end + Vec3::Y * (h + 3.7),
                ];
                cord(&mut c, Mat::Stone, &path, 0.38);
                turn(
                    &mut c,
                    Mat::Gold,
                    at(path[2]),
                    &[(0.2, -0.87), (0.48, 0.), (0.03, 1.84)],
                    8,
                    BRASS,
                );
            }
        }
    }
    let eye = at(plan::CROWN + Vec3::Y * 12.);
    flute(
        &mut c,
        eye,
        &[
            (0.05, -0.3),
            (1., 0.5),
            (1.2, 1.8),
            (2.4, 4.2),
            (1.7, 5.8),
            (0.001, 8.6),
        ],
        JADE,
    );
    turn(
        &mut c,
        Mat::Aether,
        eye,
        &[(0.01, -0.83), (0.57, 0.25), (0.01, 1.)],
        12,
        Vec3::ONE,
    );

    for (i, p) in plan::BELLS.into_iter().enumerate() {
        face(&mut c, p - Vec3::Z * 0.3, i, 1.04);
        let base = p.with_y(-15.);
        turn(
            &mut c,
            Mat::Ashlar,
            at(base),
            &[
                (1.4, 0.),
                (0.51, p.y + 13.),
                (0.86, p.y + 13.6),
                (0.42, p.y + 14.5),
            ],
            12,
            STONE,
        );
    }
    for (i, p) in plan::ALTARS.into_iter().enumerate() {
        turn(
            &mut c,
            Mat::Trim,
            at(p),
            &[
                (0.69, 0.),
                (0.64, 0.22),
                (0.45, 0.3),
                (0.51, 1.2),
                (0.61, 1.34),
                (0.01, 1.4),
            ],
            12,
            BRASS,
        );
        face(&mut c, p + Vec3::new(0., 0.88, 0.49), i, 0.61);
        let mark = plan::WELL + Vec3::new((i as f32 - 1.) * 2.28, 4.7, -10.4);
        face(&mut c, mark, plan::SONG[i], 1.);
        cord(&mut c, Mat::Bark, &[mark, mark + Vec3::Y * 6.5], 0.066);
    }
    let crest = plan::WELL + Vec3::new(0., 11.2, -10.4);
    cord(
        &mut c,
        Mat::Stone,
        &[crest - Vec3::X * 4., crest + Vec3::X * 4.],
        0.56,
    );
    for s in [-1., 1.] {
        piers.push(at(crest + Vec3::X * 3.64 * s - Vec3::Y * 27.) * scale(1., 27. / 7.));
    }
    let line: Vec<_> = (0..=48)
        .map(|i| plan::ride(i as f32 / 48.) + Vec3::Y * plan::CABLE_HEIGHT)
        .collect();
    cord(&mut c, Mat::Copper, &line, 0.052);
    for p in [plan::EXIT, plan::LAND, plan::FERRY] {
        for s in [-1., 1.] {
            let foot = p + Vec3::X * 1.2 * s;
            turn(
                &mut c,
                Mat::Bark,
                at(foot),
                &[(0.18, 0.), (0.12, 2.6), (0.22, 2.75), (0.014, 2.96)],
                8,
                STONE,
            );
            cord(
                &mut c,
                Mat::Gold,
                &[foot + Vec3::Y * 2.55, p + Vec3::Y * plan::CABLE_HEIGHT],
                0.08,
            );
        }
    }
    face(&mut c, plan::FERRY + Vec3::Y * 2.51, 2, 0.62);
    // Separate fern layer below the crossings. The skyline never intrudes into the cable corridor.
    let mut rock = organic::Rocks::default();
    for i in 0..5 {
        let p = rad(i as f32 * 2.4) * 3. - Vec3::Y * r.range(0., 7.);
        rock.crag(p, Vec3::new(5., 27., 5.), -p * 0.15, &mut r);
    }
    let mut cliff = Canvas::default();
    rock.emit(&mut cliff);
    for i in 0..75 {
        let a = i as f32 * 2.4;
        let d = r.range(1., 1.63);
        let p = plan::at(
            14. + a.sin() * 51. * d,
            r.range(5., 38.),
            -43. + a.cos() * 77. * d,
        );
        cliffs.push(at_yaw(p, a) * scale(r.range(1., 2.3), 1.35));
        for _ in 0..3 {
            let q = p + rad(r.range(0., TAU)) * r.range(0., 4.) - Vec3::Y * 5.;
            let s = r.range(0.75, 2.43);
            trees.push(at_yaw(q, a) * scale(s, s));
        }
    }
    for _ in 0..520 {
        let x = r.range(-41., 69.);
        let z = r.range(-113., 27.);
        let p = plan::at(x, -16., z);
        let outside = x < -20. || x > 51. || z < -107. || z > 19.;
        let h = if outside {
            r.range(1.9, 3.87)
        } else if (11. ..17.).contains(&x) && z < -9. {
            r.range(1.07, 2.06)
        } else {
            r.range(0.84, 1.36)
        };
        if r.unit() < 0.48 {
            palms.push(at_yaw(p, r.range(0., TAU)) * scale(h, h * 1.47));
        } else {
            trees.push(at_yaw(p, r.range(0., TAU)) * scale(h * 0.8, h));
        }
    }
    turn(
        &mut c,
        Mat::Rock,
        at(plan::WELL - Vec3::Y * 23.),
        &[(115., -3.), (115., 0.), (0.001, 0.)],
        40,
        JADE * 0.25,
    );
    let tree = organic::tree(
        organic::TreeSpec {
            species: organic::Species::Broadleaf,
            height: 8.,
            crown: 3.5,
            trunk: 0.41,
            lean: Vec3::X * 0.73,
            clear: 3.8,
        },
        345,
    );
    let mut ribs = vec![];
    for (p, radius) in plan::PADS {
        if radius < 5. {
            continue;
        }
        for i in 0..16 {
            let a = i as f32 * TAU / 16.;
            if i == 2 || i == 14 {
                continue;
            }
            let foot = p.with_y(-15.) + rad(a) * (radius - 0.16);
            ribs.push(at_yaw(foot, a) * scale(radius / 11., (p.y + 14.2) / 7.));
        }
    }
    // Reuse the same fluted buttress under the water line.
    piers.extend(ribs);
    let mut art = vec![
        ("rain_cornice", cornice, cornices),
        (
            "rain_spout",
            rain_cat(),
            spouts().map(|(xf, _)| xf).collect(),
        ),
        ("rain_floor", floor, floors),
        ("rain_steps", wall, shafts),
        ("rain_sandstone", cliff, cliffs),
        ("rain_pier", pier(&mut r), piers),
        ("rain_banyan", tree, trees),
        ("rain_palm", forest(&mut r), palms),
        ("rain_vines", ledge, drapes),
        ("rain_ferns", organic::understory(942, 8, 7, 5), foliage),
        ("rain_sanctuary", c, vec![Mat4::IDENTITY]),
    ];
    interior::dress(&mut art);
    art
}
