//! The dressed surface follows the collision grid down to the last cut.
use crate::garden::Grove;
use crate::kit::{Canvas, Mat, Poly, Skin, at, at_yaw, noise::noise2};
use crate::organic::{boulder, bush, tuft};
use glam::{Mat4, Vec2, Vec3};
use slm_core::math::{Rng, smoothstep};
use slm_level::road;

fn beam(c: &mut Canvas, mat: Mat, xf: Mat4, half: Vec3, tint: Vec3) {
    Poly::cuboid(half).emit(
        c.on(mat),
        xf,
        &Skin::tinted(tint, half.min_element().min(0.045) * 0.65),
    );
}

fn notices() -> Canvas {
    let mut c = Canvas::default();
    let wood = Vec3::new(0.65, 0.48, 0.42);
    for x in [-0.91, 0.91] {
        beam(
            &mut c,
            Mat::Bark,
            at(Vec3::new(x, 1.18, 0.)),
            Vec3::new(0.09, 1.18, 0.12),
            wood,
        );
        for y in [0.42, 2.16] {
            beam(
                &mut c,
                Mat::Copper,
                at(Vec3::new(x, y, 0.)),
                Vec3::new(0.1, 0.05, 0.13),
                Vec3::ONE,
            );
        }
    }
    for i in 0..6 {
        beam(
            &mut c,
            Mat::Bark,
            at(Vec3::new(0., 0.91 + i as f32 * 0.22, 0.)),
            Vec3::new(0.84, 0.108, 0.065),
            wood,
        );
    }
    beam(
        &mut c,
        Mat::Copper,
        at(Vec3::Y * 2.34),
        Vec3::new(1.1, 0.075, 0.26),
        Vec3::ONE,
    );
    for (x, y, r) in [(-0.39, 1.49, -0.08), (0.3, 1.41, 0.12)] {
        let page = at(Vec3::new(x, y, 0.08)) * Mat4::from_rotation_z(r);
        beam(
            &mut c,
            Mat::Marble,
            page,
            Vec3::new(0.255, 0.376, 0.012),
            Vec3::new(1., 0.81, 0.54),
        );
        for i in 0..5 {
            beam(
                &mut c,
                Mat::Bark,
                page * at(Vec3::new(0., 0.17 - i as f32 * 0.061, 0.014)),
                Vec3::new(0.17, 0.009, 0.002),
                wood,
            );
        }
        beam(
            &mut c,
            Mat::Gold,
            page * at(Vec3::new(0., 0.31, 0.024)),
            Vec3::splat(0.032),
            Vec3::ONE,
        );
        beam(
            &mut c,
            Mat::RedAether,
            page * at(Vec3::new(0.11, -0.24, 0.02)) * Mat4::from_rotation_z(0.78),
            Vec3::new(0.052, 0.052, 0.01),
            Vec3::ONE,
        );
    }
    c
}

fn crane() -> Canvas {
    let mut c = Canvas::default();
    let mut add = |mat, p, h, r| beam(&mut c, mat, at(p) * Mat4::from_rotation_z(r), h, Vec3::ONE);
    for z in [-0.48, 0.48] {
        add(
            Mat::Bark,
            Vec3::new(0., 3., z),
            Vec3::new(0.18, 4.2, 0.19),
            0.,
        );
        add(
            Mat::Bark,
            Vec3::new(1.6, 5., z),
            Vec3::new(0.14, 2.38, 0.13),
            -0.79,
        );
    }
    add(
        Mat::Bark,
        Vec3::new(1.8, 6.77, 0.),
        Vec3::new(4., 0.21, 0.4),
        0.,
    );
    for x in [-1.5, 0., 3.3, 5.41] {
        add(
            Mat::Copper,
            Vec3::new(x, 6.77, 0.),
            Vec3::new(0.14, 0.25, 0.73),
            0.,
        );
    }
    add(
        Mat::Steel,
        Vec3::new(5.41, 5.23, 0.),
        Vec3::new(0.038, 1.56, 0.038),
        0.,
    );
    add(
        Mat::Stone,
        Vec3::new(5.41, 3.48, 0.),
        Vec3::new(0.9, 0.45, 0.63),
        0.,
    );
    for x in [4.86, 5.96] {
        add(
            Mat::Copper,
            Vec3::new(x, 3.48, 0.),
            Vec3::new(0.07, 0.46, 0.64),
            0.,
        );
    }
    c
}

pub fn build() -> Vec<Grove> {
    let mut c = Canvas::default();
    let mesh = c.on(Mat::Highland);
    let (points, faces) = road::mesh();
    for p in points {
        let uv = Vec2::new(p.x, p.z);
        let n = noise2(uv * 0.36, 47);
        let grass = smoothstep(2., 8., (p.x - road::trail(p.z)).abs() + n * 3.)
            * smoothstep(-19., -10., p.y)
            * (1.
                - smoothstep(-469., -485., p.z)
                    * smoothstep(-522., -506., p.z)
                    * smoothstep(17., 10., p.x.abs()));
        let tint =
            Vec3::new(1.09, 0.88, 0.61).lerp(Vec3::new(0.48, 0.8, 0.31), grass) * (1. + n * 0.2);
        mesh.vertex(p, Vec3::Y, uv, tint.extend(1.).to_array());
    }
    mesh.indices.extend(faces.into_iter().flatten());
    mesh.smooth_normals();
    let mut rng = Rng::new(4103);
    let (mut shrubs, mut flowers, mut grass, mut cranes) = (vec![], vec![], vec![], vec![]);
    for sign in [-1., 1.] {
        for i in 0..320 {
            let z = rng.range(-533., -448.);
            let d = if z < -473. && z > -514. { 14. } else { 3.6 };
            let x = road::trail(z) + sign * rng.range(d, 22.);
            let p = road::point(x, z);
            let xf = at_yaw(p, rng.range(0., std::f32::consts::TAU));
            if i % 9 == 0 && x.abs() > 12. {
                boulder(
                    &mut c,
                    p,
                    Vec3::new(1.9, 1.5, 2.3) * rng.range(0.4, 1.2),
                    &mut rng,
                );
            } else if i % 5 == 0 {
                shrubs.push(xf);
            } else if i % 7 == 0 {
                flowers.push(xf);
            } else {
                grass.push(xf);
            }
        }
        for i in 0..10 {
            for row in 0..3 {
                let (point, half) = road::block(sign, i, row);
                beam(
                    &mut c,
                    Mat::Stone,
                    at(point),
                    half,
                    Vec3::splat(rng.range(0.77, 1.08)),
                );
            }
        }
        cranes.push(at_yaw(
            Vec3::new(sign * 16., -8., -492. - sign * 12.),
            if sign < 0. { 0. } else { std::f32::consts::PI },
        ));
    }
    vec![
        ("quarry", c, vec![Mat4::IDENTITY]),
        ("quarry_hoist", crane(), cranes),
        ("notices", notices(), vec![at(road::BOARD)]),
        ("quarry_broom", bush(0.75, false, 72), shrubs),
        ("quarry_flowers", bush(0.44, true, 40), flowers),
        ("quarry_grass", tuft(1, 1., 0.64, 4, 13), grass),
    ]
}
