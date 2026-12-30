//! Walk-in interiors. The counter and room shell are instanced at both addresses.
use super::*;

pub(super) fn common(c: &mut Canvas) {
    let wood = Mat::Bark;
    for i in -8..=8 {
        block(
            c,
            Mat::Marble,
            Vec3::new(i as f32 * 0.43, 0.021, 0.),
            Vec3::new(0.212, 0.01, 3.29),
            OAK * (0.68 + 0.08 * (i % 3) as f32),
        );
    }
    for side in [-1., 1.] {
        for z in [-3., 0., 3.] {
            block(
                c,
                wood,
                Vec3::new(3.61 * side, 1.62, z),
                Vec3::new(0.11, 1.64, 0.10),
                OAK,
            );
        }
        for y in [0.23, 1.05, 3.02] {
            block(
                c,
                wood,
                Vec3::new(3.64 * side, y, 0.),
                Vec3::new(0.11, 0.07, 3.2),
                OAK,
            );
        }
        for z in [-1.5, 1.5] {
            let frame = at_yaw(Vec3::new(3.67 * side, 1.94, z), -side * FRAC_PI_2);
            beam(
                c,
                Mat::Lantern,
                frame,
                Vec3::new(0.64, 0.7, 0.02),
                Vec3::new(0.53, 0.65, 0.78),
            );
            for x in [-0.65, 0., 0.65] {
                beam(
                    c,
                    wood,
                    frame * at(Vec3::X * x),
                    Vec3::new(0.038, 0.77, 0.065),
                    OAK,
                );
            }
            for y in [-0.72, 0., 0.72] {
                beam(
                    c,
                    wood,
                    frame * at(Vec3::Y * y),
                    Vec3::new(0.72, 0.036, 0.07),
                    OAK,
                );
            }
        }
        block(
            c,
            wood,
            Vec3::new(side * 1.3, 1.62, 3.36),
            Vec3::new(0.1, 1.62, 0.24),
            OAK,
        );
        block(
            c,
            Mat::Copper,
            Vec3::new(side * 1.3, 2.89, 3.36),
            Vec3::new(0.13, 0.09, 0.27),
            WHITE,
        );
    }
    for z in [-3., -1.5, 0., 1.5, 3.] {
        block(
            c,
            wood,
            Vec3::new(0., 3.15, z),
            Vec3::new(3.75, 0.14, 0.10),
            OAK,
        );
    }
    for y in [1.45, 2.06, 2.67] {
        block(
            c,
            wood,
            Vec3::new(0., y, -3.04),
            Vec3::new(3.35, 0.047, 0.21),
            OAK,
        );
    }
    let lamp = Mat4::from_translation(Vec3::Y * 2.62);
    turn(
        c,
        Mat::Lantern,
        lamp,
        &[(0.05, -0.28), (0.27, 0.), (0.18, 0.23)],
        10,
        WHITE,
    );
    turn(
        c,
        Mat::Copper,
        lamp,
        &[(0.22, 0.23), (0.03, 0.35), (0.03, 0.58)],
        10,
        WHITE,
    );
    block(
        c,
        wood,
        Vec3::new(0., 0.48, -2.35),
        Vec3::new(2.94, 0.48, 0.48),
        OAK,
    );
    block(
        c,
        Mat::Marble,
        Vec3::new(0., 0.95, -2.35),
        Vec3::new(3., 0.05, 0.56),
        WHITE,
    );
    for x in -2..=2 {
        block(
            c,
            Mat::Marble,
            Vec3::new(x as f32 * 1.15, 0.5, -1.84),
            Vec3::new(0.5, 0.34, 0.035),
            TEAL,
        );
        beam(
            c,
            Mat::Gold,
            at(Vec3::new(x as f32 * 1.15, 0.5, -1.79)) * Mat4::from_rotation_z(PI * 0.25),
            Vec3::new(0.11, 0.11, 0.024),
            WHITE,
        );
    }
}

fn rug(c: &mut Canvas, color: Vec3) {
    for (y, w, tint) in [
        (0.035, 1.17, color),
        (0.04, 1.04, Vec3::new(1.3, 0.86, 0.33)),
        (0.045, 0.98, color),
    ] {
        block(
            c,
            Mat::Marble,
            Vec3::new(0., y, 0.85),
            Vec3::new(w, 0.002, w * 1.75),
            tint,
        );
    }
}

pub(super) fn kitchen() -> Canvas {
    let mut c = Canvas::default();
    rug(&mut c, RED);
    for (p, h) in town::heights::tables() {
        block(
            &mut c,
            Mat::Marble,
            p + Vec3::Y * 0.34,
            h.with_y(0.05),
            OAK * 0.6,
        );
        for side in [-1., 1.] {
            for end in [-1., 1.] {
                block(
                    &mut c,
                    Mat::Bark,
                    p + Vec3::new(side * 0.54, -0.04, end * 0.78),
                    Vec3::new(0.07, 0.35, 0.07),
                    OAK,
                );
            }
            let bowl = at(p + Vec3::new(0., 0.40, side * 0.49));
            turn(
                &mut c,
                Mat::Marble,
                bowl,
                &[(0.095, 0.), (0.21, 0.13), (0.17, 0.13)],
                10,
                WHITE,
            );
            turn(
                &mut c,
                Mat::Marble,
                bowl,
                &[(0.17, 0.124), (0.001, 0.124)],
                10,
                RED,
            );
        }
    }
    for i in -5..=5 {
        let dye = [RED, TEAL, BLUE][(i + 5) as usize % 3];
        let p = Vec3::new(i as f32 * 0.56, 1.5, -3.02);
        turn(
            &mut c,
            Mat::Marble,
            at(p),
            &[(0.12, 0.), (0.17, 0.17), (0.067, 0.29), (0.067, 0.4)],
            8,
            dye,
        );
        turn(
            &mut c,
            Mat::Copper,
            at(p),
            &[(0.076, 0.38), (0.076, 0.44), (0.01, 0.44)],
            8,
            WHITE,
        );
    }
    turn(
        &mut c,
        Mat::Copper,
        at(Vec3::new(1.49, 1., -2.34)),
        &[
            (0.27, 0.),
            (0.36, 0.31),
            (0.34, 0.4),
            (0.41, 0.41),
            (0.01, 0.55),
        ],
        12,
        WHITE,
    );
    c
}

pub(super) fn workshop() -> Canvas {
    let mut c = Canvas::default();
    rug(&mut c, TEAL);
    for i in -6..=6 {
        for j in 0..2 {
            let p = Vec3::new(i as f32 * 0.46, 1.664 + j as f32 * 0.61, -3.);
            let dye = [BLUE, TEAL, RED, WHITE][(i + 6 + j) as usize % 4];
            turn(
                &mut c,
                Mat::Marble,
                at(p) * Mat4::from_rotation_x(FRAC_PI_2),
                &[(0.16, -0.18), (0.16, 0.21), (0.055, 0.21)],
                8,
                dye,
            );
        }
    }
    let xf = at_yaw(Vec3::new(-2.65, 0., 0.34), FRAC_PI_2);
    for s in [-1., 1.] {
        beam(
            &mut c,
            Mat::Bark,
            xf * at(Vec3::new(s, 1.2, 0.)),
            Vec3::new(0.07, 1.2, 0.12),
            OAK,
        );
        beam(
            &mut c,
            Mat::Bark,
            xf * at(Vec3::new(0., 1.47 + s * 0.78, 0.)),
            Vec3::new(1.18, 0.07, 0.12),
            OAK,
        );
    }
    for i in -13..=13 {
        let x = 0.067 * i as f32;
        beam(
            &mut c,
            Mat::Marble,
            xf * at(Vec3::new(x, 1.46, 0.)),
            Vec3::new(0.012, 0.8, 0.016),
            WHITE,
        );
        beam(
            &mut c,
            Mat::Marble,
            xf * at(Vec3::new(x, 1., 0.02)),
            Vec3::new(0.034, 0.29 + 0.1 * (x * 8.).cos(), 0.02),
            if i % 5 == 0 { RED } else { TEAL },
        );
    }
    c
}
