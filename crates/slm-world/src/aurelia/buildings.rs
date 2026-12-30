use super::*;

pub(super) fn house(color: Vec3) -> Canvas {
    shell(color, false)
}

fn shell(color: Vec3, open: bool) -> Canvas {
    let mut c = Canvas::default();
    let stone = Vec3::new(1.16, 1.07, 0.9);
    if open {
        for (center, half) in town::heights::walls() {
            block(&mut c, Mat::Marble, center, half, stone);
        }
    } else {
        block(
            &mut c,
            Mat::Marble,
            Vec3::Y * 3.55,
            Vec3::new(4., 3.55, 3.5),
            stone,
        );
    }
    for y in [0.4, 3.45, 6.94] {
        if open && y < 1. {
            continue;
        }
        block(
            &mut c,
            Mat::Stone,
            Vec3::Y * y,
            Vec3::new(4.15, if y < 1. { 0.4 } else { 0.15 }, 3.65),
            WHITE,
        );
    }
    // Tiled roof with two broad slopes and copper seams.
    for side in [-1., 1.] {
        let slope = at(Vec3::new(0., 8., side * 1.97)) * Mat4::from_rotation_x(side * 0.44);
        beam(
            &mut c,
            Mat::Stone,
            slope,
            Vec3::new(4.46, 0.16, 2.19),
            color,
        );
        for i in -5..=5 {
            beam(
                &mut c,
                Mat::Stone,
                slope * at(Vec3::new(i as f32 * 0.87, 0.155, 0.)),
                Vec3::new(0.04, 0.055, 2.2),
                color * 0.55,
            );
        }
    }
    for side in [-1., 1.] {
        let gable = c.on(Mat::Marble);
        let n = Vec3::X * side;
        let v = [
            Vec3::new(4. * side, 7., 3.66 * side),
            Vec3::new(4. * side, 7., -3.66 * side),
            Vec3::new(4. * side, 8.87, 0.),
        ]
        .map(|p| gable.vertex(p, n, Vec2::new(p.z, p.y), stone.extend(1.).to_array()));
        gable.triangle(v[0], v[1], v[2]);
        block(
            &mut c,
            Mat::Bark,
            Vec3::new(4.02 * side, 7.85, 0.),
            Vec3::new(0.07, 0.84, 0.08),
            OAK,
        );
    }
    block(
        &mut c,
        Mat::Copper,
        Vec3::Y * 8.98,
        Vec3::new(4.5, 0.15, 0.15),
        WHITE,
    );
    block(
        &mut c,
        Mat::Ashlar,
        Vec3::new(-2.8, 8.6, -1.),
        Vec3::new(0.47, 1.55, 0.47),
        WHITE,
    );
    block(
        &mut c,
        Mat::Copper,
        Vec3::new(-2.8, 10.18, -1.),
        Vec3::new(0.58, 0.12, 0.58),
        WHITE,
    );
    for i in 0..4 {
        let yaw = Mat4::from_rotation_y(FRAC_PI_2 * i as f32);
        let face = yaw * at(Vec3::Z * if i % 2 == 0 { 3.51 } else { 4.01 });
        for x in [-2.15, 0., 2.15] {
            for y in [1.85, 5.18] {
                if x == 0. && y < 2. && i == 0 {
                    if open {
                        continue;
                    }
                    beam(
                        &mut c,
                        Mat::Bark,
                        face * at(Vec3::Y * 1.36),
                        Vec3::new(0.81, 1.36, 0.11),
                        OAK,
                    );
                    for dy in [0.27, 2.42] {
                        beam(
                            &mut c,
                            Mat::Copper,
                            face * at(Vec3::new(0., dy, 0.12)),
                            Vec3::new(0.77, 0.055, 0.04),
                            WHITE,
                        );
                    }
                    continue;
                }
                let frame = face * at(Vec3::new(x, y, 0.));
                beam(&mut c, Mat::Bark, frame, Vec3::new(0.61, 0.96, 0.085), DARK);
                beam(
                    &mut c,
                    Mat::Lantern,
                    frame * at(Vec3::Z * 0.09),
                    Vec3::new(0.45, 0.73, 0.02),
                    Vec3::splat(0.36),
                );
                for h in [Vec3::new(0.04, 0.75, 0.04), Vec3::new(0.47, 0.04, 0.04)] {
                    beam(&mut c, Mat::Bark, frame * at(Vec3::Z * 0.14), h, OAK);
                }
                for side in [-1., 1.] {
                    beam(
                        &mut c,
                        Mat::Stone,
                        frame * at(Vec3::new(side * 0.79, 0., 0.05)),
                        Vec3::new(0.15, 0.91, 0.075),
                        color,
                    );
                }
                beam(
                    &mut c,
                    Mat::Marble,
                    frame * at(Vec3::new(0., -0.97, 0.12)),
                    Vec3::new(0.81, 0.10, 0.27),
                    WHITE,
                );
            }
        }
    }
    block(
        &mut c,
        Mat::Stone,
        Vec3::new(0., 3.83, 4.04),
        Vec3::new(3.56, 0.14, 0.72),
        WHITE,
    );
    for i in -8..=8 {
        block(
            &mut c,
            Mat::Bark,
            Vec3::new(i as f32 * 0.43, 4.28, 4.64),
            Vec3::new(0.045, 0.42, 0.045),
            OAK,
        );
    }
    block(
        &mut c,
        Mat::Bark,
        Vec3::new(0., 4.74, 4.64),
        Vec3::new(3.54, 0.07, 0.07),
        OAK,
    );
    c
}

pub(super) fn inn() -> Canvas {
    let mut c = shell(TEAL, true);
    super::rooms::common(&mut c);
    awning(&mut c, 3.85, 3.4, 4.15, BLUE);
    for x in [-2.9, 2.9] {
        block(
            &mut c,
            Mat::Bark,
            Vec3::new(x, 1.5, 5.),
            Vec3::new(0.095, 1.5, 0.095),
            OAK,
        );
        turn(
            &mut c,
            Mat::Lantern,
            at(Vec3::new(x, 2.44, 5.32)),
            &[(0.11, -0.3), (0.25, 0.), (0.12, 0.27)],
            8,
            WHITE,
        );
    }
    c
}

fn awning(c: &mut Canvas, w: f32, y: f32, z: f32, color: Vec3) {
    for i in 0..13 {
        let tint = if i % 2 == 0 {
            color
        } else {
            Vec3::new(1.3, 1.16, 0.89)
        };
        let x = (i - 6) as f32 * w * 2. / 13.;
        let half = w / 13.;
        beam(
            c,
            Mat::Marble,
            at(Vec3::new(x, y, z)) * Mat4::from_rotation_x(0.24),
            Vec3::new(half, 0.05, 1.55),
            tint,
        );
        block(
            c,
            Mat::Marble,
            Vec3::new(x, y - 0.51, z + 1.49),
            Vec3::new(half, 0.16, 0.045),
            tint,
        );
    }
}

pub(super) fn stall(color: Vec3) -> Canvas {
    let mut c = Canvas::default();
    awning(&mut c, 2.48, 2.88, 0., color);
    block(
        &mut c,
        Mat::Bark,
        Vec3::Y * 0.5,
        Vec3::new(2.25, 0.5, 1.1),
        OAK,
    );
    for x in [-2.15, 2.15] {
        for z in [-1., 1.] {
            block(
                &mut c,
                Mat::Bark,
                Vec3::new(x, 1.37, z),
                Vec3::new(0.065, 1.44, 0.065),
                OAK,
            );
        }
    }
    for i in 0..4 {
        let p = Vec3::new(i as f32 - 1.5, 1.05, 0.32);
        block(&mut c, Mat::Bark, p, Vec3::new(0.47, 0.115, 0.56), WHITE);
        let tint = [
            RED,
            Vec3::new(1.4, 0.86, 0.13),
            TEAL,
            Vec3::new(0.48, 0.72, 0.10),
        ][i];
        for j in 0..6 {
            let offset = Vec3::new(
                (j % 3) as f32 * 0.27 - 0.27,
                0.24,
                (j / 3) as f32 * 0.39 - 0.11,
            );
            turn(
                &mut c,
                Mat::Marble,
                at(p + offset),
                &[(0.08, -0.13), (0.14, 0.), (0.09, 0.1), (0.01, 0.12)],
                6,
                tint,
            );
        }
    }
    c
}

pub(super) fn mill() -> Canvas {
    let mut c = Canvas::default();
    let hub = at(Vec3::new(0., 2.94, 4.56)) * Mat4::from_rotation_x(FRAC_PI_2);
    for i in 0..16 {
        let xf = hub * Mat4::from_rotation_y(i as f32 * PI / 8.);
        beam(
            &mut c,
            Mat::Bark,
            xf * at(Vec3::X * 1.35),
            Vec3::new(1.4, 0.085, 0.09),
            OAK,
        );
        beam(
            &mut c,
            Mat::Bark,
            xf * at(Vec3::X * 2.68),
            Vec3::new(0.34, 0.64, 0.08),
            WHITE,
        );
        for side in [-1., 1.] {
            beam(
                &mut c,
                Mat::Copper,
                xf * at(Vec3::new(2.53, side * 0.51, 0.)),
                Vec3::new(0.095, 0.09, 0.52),
                WHITE,
            );
        }
    }
    turn(
        &mut c,
        Mat::Gold,
        hub,
        &[(0.4, -0.7), (0.4, 0.7), (0.01, 0.71)],
        12,
        WHITE,
    );
    c
}
