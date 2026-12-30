use super::*;

pub(super) fn lamp(lit: bool) -> Canvas {
    let mut c = Canvas::default();
    turn(
        &mut c,
        Mat::Copper,
        Mat4::IDENTITY,
        &[
            (0.28, 0.),
            (0.24, 0.42),
            (0.10, 0.55),
            (0.075, 2.55),
            (0.28, 2.75),
        ],
        8,
        WHITE,
    );
    if lit {
        c.append(&super::wick());
    }
    turn(
        &mut c,
        Mat::Gold,
        Mat4::IDENTITY,
        &[(0.39, 3.28), (0.39, 3.33), (0.08, 3.62), (0.012, 3.87)],
        8,
        WHITE,
    );
    for i in 0..4 {
        let xf = Mat4::from_rotation_y(i as f32 * FRAC_PI_2) * at(Vec3::new(0.235, 3.01, 0.));
        beam(
            &mut c,
            Mat::Copper,
            xf,
            Vec3::new(0.035, 0.34, 0.035),
            WHITE,
        );
    }
    c
}

pub(super) fn fountain() -> Canvas {
    let mut c = Canvas::default();
    let origin = Mat4::IDENTITY;
    turn(
        &mut c,
        Mat::Marble,
        origin,
        &[
            (3.3, 0.),
            (3.3, 0.25),
            (3.1, 0.3),
            (2.84, 0.78),
            (3.05, 0.91),
            (3.05, 1.1),
            (2.74, 1.12),
            (2.66, 0.8),
        ],
        36,
        WHITE,
    );
    turn(
        &mut c,
        Mat::Gold,
        origin,
        &[(3.065, 0.93), (3.065, 1.)],
        36,
        WHITE,
    );
    turn(
        &mut c,
        Mat::Crystal,
        origin,
        &[(2.73, 0.92), (0.14, 0.92)],
        36,
        TEAL,
    );
    turn(
        &mut c,
        Mat::Marble,
        origin,
        &[
            (1.1, 0.8),
            (0.52, 1.53),
            (1.64, 2.07),
            (1.64, 2.22),
            (0.6, 2.22),
            (0.29, 2.76),
        ],
        24,
        WHITE,
    );
    let dial = at(Vec3::Y * 4.48) * Mat4::from_rotation_x(1.14);
    for rad in [1.83, 1.57] {
        turn(
            &mut c,
            Mat::Gold,
            dial,
            &[
                (rad, -0.08),
                (rad, 0.08),
                (rad - 0.07, 0.08),
                (rad - 0.07, -0.08),
                (rad, -0.08),
            ],
            40,
            WHITE,
        );
    }
    for i in 0..12 {
        let xf = dial * Mat4::from_rotation_y(PI * i as f32 / 6.);
        beam(
            &mut c,
            Mat::Gold,
            xf * at(Vec3::X * 1.59),
            Vec3::new(0.25, 0.1, 0.048),
            WHITE,
        );
        let drop = Mat4::from_rotation_y(PI * i as f32 / 6.)
            * at(Vec3::new(1.58, 1.48, 0.))
            * Mat4::from_rotation_z(0.16);
        beam(
            &mut c,
            Mat::Crystal,
            drop,
            Vec3::new(0.035, 0.61, 0.035),
            TEAL,
        );
    }
    beam(
        &mut c,
        Mat::Gold,
        dial * Mat4::from_rotation_y(0.63),
        Vec3::new(1.79, 0.06, 0.07),
        WHITE,
    );
    turn(
        &mut c,
        Mat::Crystal,
        dial,
        &[(0.012, -0.46), (0.48, 0.), (0.012, 0.46)],
        10,
        WHITE,
    );
    c
}

pub(super) fn decorate(c: &mut Canvas) {
    // Delineate the main street without placing a curb across the walking line.
    for side in [-1., 1.] {
        for (a, b) in [(-696., -662.), (-777., -696.)] {
            block(
                c,
                Mat::Stone,
                Vec3::new(side * 3.05, town::Y + 0.005, (a + b) * 0.5),
                Vec3::new(0.16, 0.011, (b - a) * 0.5),
                BLUE,
            );
        }
    }
    for rad in [5.2, 6., 9.] {
        turn(
            c,
            if rad == 6. { Mat::Gold } else { Mat::Stone },
            at(town::SUNDIAL),
            &[(rad, 0.022), (rad - 0.19, 0.022)],
            48,
            BLUE,
        );
    }
    for z in [-670., -681., -692.] {
        for x in [-3., 3.] {
            block(
                c,
                Mat::Ashlar,
                Vec3::new(x, -22., z),
                Vec3::new(0.85, 7.2, 0.84),
                WHITE,
            );
        }
    }
    // Blue and ochre festival pennants over the market.
    for x in [-19., -29.] {
        for j in 0..13 {
            let t = j as f32 / 12.;
            let p = Vec3::new(x, town::Y + 5.2 - 1.46 * (t * PI).sin(), -705. - 21. * t);
            block(c, Mat::Bark, p, Vec3::new(0.032, 0.032, 0.91), OAK);
            beam(
                c,
                Mat::Marble,
                at(p - Vec3::Y * 0.43) * Mat4::from_rotation_x(PI / 4.),
                Vec3::new(0.026, 0.39, 0.39),
                [RED, TEAL, BLUE][j % 3],
            );
        }
        block(
            c,
            Mat::Bark,
            Vec3::new(x, town::Y + 2.63, -704.2),
            Vec3::new(0.08, 2.63, 0.08),
            OAK,
        );
    }
    // Benches along both sides of the sundial, with glazed planters.
    for side in [-1., 1.] {
        for z in [-742., -758.] {
            let seat = at_yaw(Vec3::new(side * 13., town::Y, z), -side * FRAC_PI_2);
            for leg in [-1.18, 1.18] {
                beam(
                    c,
                    Mat::Stone,
                    seat * at(Vec3::new(leg, 0.21, 0.)),
                    Vec3::new(0.17, 0.21, 0.35),
                    WHITE,
                );
            }
            for j in 0..4 {
                beam(
                    c,
                    Mat::Bark,
                    seat * at(Vec3::new(0., 0.44, j as f32 * 0.2 - 0.3)),
                    Vec3::new(1.56, 0.06, 0.093),
                    WHITE,
                );
            }
            for k in [-1., 1.] {
                let pot = seat * at(Vec3::X * (k * 2.24));
                turn(
                    c,
                    Mat::Marble,
                    pot,
                    &[(0.26, 0.), (0.56, 0.78), (0.6, 0.88), (0.14, 0.9)],
                    10,
                    TEAL,
                );
                for i in 0..8 {
                    let flower = pot
                        * Mat4::from_rotation_y(i as f32 * PI / 4.)
                        * at(Vec3::new(0.27, 0.99, 0.));
                    turn(
                        c,
                        Mat::Marble,
                        flower,
                        &[(0.16, -0.15), (0.21, 0.07), (0.02, 0.19)],
                        5,
                        if i % 2 == 0 { RED } else { WHITE },
                    );
                }
            }
        }
    }
    // Two timber skiffs moored under the landing.
    for x in [17., 29.] {
        let p = Vec3::new(x, -27., -689.);
        block(c, Mat::Bark, p, Vec3::new(1.45, 0.37, 4.), OAK);
        for side in [-1., 1.] {
            block(
                c,
                Mat::Bark,
                p + Vec3::new(side * 1.41, 0.48, 0.),
                Vec3::new(0.11, 0.39, 4.1),
                WHITE,
            );
        }
        block(
            c,
            Mat::Bark,
            p + Vec3::Y * 4.,
            Vec3::new(0.1, 4., 0.1),
            WHITE,
        );
        beam(
            c,
            Mat::Marble,
            at(p + Vec3::new(0.12, 5., 1.34)) * Mat4::from_rotation_y(0.12),
            Vec3::new(0.04, 2.5, 1.24),
            if x < 20. { TEAL } else { RED },
        );
    }
}
