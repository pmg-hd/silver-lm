//! A broad staircase and two side flights connect the neighbourhoods.
use super::*;
use town::heights::*;

pub(super) fn build(art: &mut Vec<Grove>) {
    let mut steps = Canvas::default();
    let (q, len) = incline();
    let xf = Mat4::from_quat(q);
    beam(
        &mut steps,
        Mat::Ashlar,
        xf * at(-Vec3::Y * 0.49),
        Vec3::new(HALF, 0.36, len),
        WHITE,
    );
    for side in [-1., 1.] {
        for (y, width, h, color) in [(0., 0.18, 0.89, WHITE), (0.89, 0.21, 0.065, TEAL)] {
            beam(
                &mut steps,
                Mat::Marble,
                at(Vec3::new(side * 3.82, y, 0.)) * xf,
                Vec3::new(width, h, len),
                color,
            );
        }
    }
    for i in 0..48 {
        let p = Vec3::new(0., (i as f32 - 23.5) / 6., (23.5 - i as f32) * 0.5);
        block(
            &mut steps,
            Mat::Marble,
            p - Vec3::Y * 0.15,
            Vec3::new(3.7, 0.15, 0.25),
            WHITE,
        );
        block(
            &mut steps,
            Mat::Stone,
            p + Vec3::new(0., -0.03, 0.25),
            Vec3::new(3.66, 0.025, 0.012),
            if i % 6 == 0 { TEAL } else { OAK },
        );
    }
    art.push((
        "terrace_steps",
        steps,
        FLIGHTS.map(|x| at(center(x))).to_vec(),
    ));
    let mut line = Canvas::default();
    for s in [-1., 1.] {
        block(
            &mut line,
            Mat::Bark,
            Vec3::new(4.4 * s, 2.46, 0.),
            Vec3::new(0.065, 2.46, 0.065),
            OAK,
        );
    }
    for i in -4..=4 {
        let x = i as f32;
        let p = Vec3::new(x, 4.04 + 0.04 * x * x, 0.);
        beam(
            &mut line,
            Mat::Bark,
            at(p) * Mat4::from_rotation_z(0.08 * x),
            Vec3::new(0.52, 0.02, 0.02),
            OAK,
        );
        let xf = at(p) * Mat4::from_rotation_x(0.18 + 0.1 * x.cos());
        let dye = [TEAL, RED, WHITE, BLUE][(i + 4) as usize % 4];
        beam(
            &mut line,
            Mat::Marble,
            xf * at(-Vec3::Y * 0.68),
            Vec3::new(0.34, 0.69, 0.018),
            dye,
        );
        beam(
            &mut line,
            Mat::Gold,
            xf * at(-Vec3::Y * 1.24),
            Vec3::new(0.34, 0.027, 0.021),
            WHITE,
        );
    }
    art.push((
        "dye_lines",
        line,
        LINES.map(|x| at(Vec3::new(x, TOP, -822.))).to_vec(),
    ));
    let mut pot = Canvas::default();
    turn(
        &mut pot,
        Mat::Marble,
        Mat4::IDENTITY,
        &[
            (0.36, 0.),
            (0.55, 0.67),
            (0.61, 0.71),
            (0.61, 0.78),
            (0.02, 0.78),
        ],
        9,
        RED,
    );
    for i in 0..12 {
        let xf = Mat4::from_rotation_y(i as f32 * 2.4)
            * at(Vec3::new(0.33, 0.81, 0.))
            * Mat4::from_rotation_z(-0.81);
        beam(
            &mut pot,
            Mat::Stone,
            xf,
            Vec3::new(0.11, 0.39, 0.1),
            Vec3::new(0.13, 0.71, 0.19),
        );
        turn(
            &mut pot,
            Mat::Marble,
            xf * at(Vec3::Y * 0.4),
            &[(0.01, -0.14), (0.19, 0.), (0.01, 0.18)],
            6,
            if i % 2 == 0 {
                Vec3::new(1.42, 0.22, 0.48)
            } else {
                WHITE
            },
        );
    }
    let pots = planters().map(at).collect();
    art.push(("garden_roses", pot, pots));
}

pub(super) fn pergola() -> Canvas {
    let mut c = Canvas::default();
    for (p, h) in fixtures(Pergola) {
        block(&mut c, Mat::Marble, p, h, WHITE);
        for y in [0.23, 3.39] {
            block(
                &mut c,
                Mat::Stone,
                p.with_y(y),
                Vec3::new(0.28, 0.19, 0.28),
                TEAL,
            );
        }
    }
    for side in [-1., 1.] {
        block(
            &mut c,
            Mat::Bark,
            Vec3::new(0., 3.67, side * 3.),
            Vec3::new(5.86, 0.17, 0.21),
            OAK,
        );
    }
    for i in -9..=9 {
        let x = 0.61 * i as f32;
        block(
            &mut c,
            Mat::Bark,
            Vec3::new(x, 3.9, 0.),
            Vec3::new(0.083, 0.16, 3.62),
            OAK,
        );
        for side in [-1., 1.] {
            let len = 0.21 + 0.18 * (x * 3.1 + side).cos();
            let xf = at(Vec3::new(x, 3.8, side * 3.24));
            turn(
                &mut c,
                Mat::Stone,
                xf,
                &[(0.08, -0.18), (0.59, 0.12), (0.2, 0.48)],
                6,
                Vec3::new(0.19, 0.67, 0.16),
            );
            turn(
                &mut c,
                Mat::Marble,
                xf,
                &[(0.01, -0.49 - len), (0.15, -0.22), (0.09, 0.)],
                6,
                Vec3::new(0.61, 0.29, 1.14),
            );
        }
    }
    c
}
