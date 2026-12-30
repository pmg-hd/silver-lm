//! The riverside district is built from the same plots as the collision plan.
//! Street furniture and houses are local meshes instanced along the streets.
mod buildings;
mod countryside;
mod rooms;
mod square;
mod terrace;

use crate::{
    garden::Grove,
    kit::{Canvas, Mat, RowUv, at, at_yaw, lathe},
};
use glam::{Mat4, Vec2, Vec3};
use slm_level::aurelia::{self as town, Structure::*};
use std::f32::consts::{FRAC_PI_2, PI};

const WHITE: Vec3 = Vec3::ONE;
const BLUE: Vec3 = Vec3::new(0.065, 0.32, 0.72);
const TEAL: Vec3 = Vec3::new(0.065, 0.58, 0.56);
const RED: Vec3 = Vec3::new(1.16, 0.22, 0.09);
const OAK: Vec3 = Vec3::new(0.68, 0.4, 0.26);
const DARK: Vec3 = Vec3::new(0.08, 0.095, 0.15);

fn panel(c: &mut Canvas, m: Mat, points: [Vec3; 4], color: Vec3) {
    let u = Vec2::X * points[0].distance(points[1]);
    let v = Vec2::Y * points[0].distance(points[3]);
    c.on(m).flat_quad(
        points,
        [Vec2::ZERO, u, u + v, v],
        color.extend(1.).to_array(),
    );
}

// Sharp corners on trim and timber. Real UV lengths also work on rotated pieces.
fn beam(c: &mut Canvas, m: Mat, xf: Mat4, h: Vec3, color: Vec3) {
    let [x, y, z] = [Vec3::X * h.x, Vec3::Y * h.y, Vec3::Z * h.z];
    for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
        for s in [-1., 1.] {
            let (o, a) = (s * n, s * u);
            panel(
                c,
                m,
                [o - a - v, o + a - v, o + a + v, o - a + v].map(|p| xf.transform_point3(p)),
                color,
            );
        }
    }
}

fn block(c: &mut Canvas, m: Mat, p: Vec3, h: Vec3, color: Vec3) {
    beam(c, m, at(p), h, color);
}
fn turn(c: &mut Canvas, m: Mat, xf: Mat4, profile: &[(f32, f32)], n: usize, color: Vec3) {
    let curve: Vec<_> = profile.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    lathe(
        c.on(m),
        xf,
        &curve,
        n,
        RowUv::World,
        |_, _| 1.,
        |_| color.extend(1.).to_array(),
    );
}

pub fn build() -> Vec<Grove> {
    let mut art = countryside::build();
    let mut street = Canvas::default();
    let mut houses = [vec![], vec![]];
    let mut stalls = [vec![], vec![]];
    let mut lamps = vec![];
    let mut trees = vec![];
    let mut balusters = vec![];
    let mut paving = vec![];
    for (i, p) in town::plots().into_iter().enumerate() {
        let xf = at_yaw(p.foot, p.yaw);
        let h = p.half;
        match p.kind {
            Bench => {} // Built with the planters in square::decorate.
            House => houses[i % 2].push(xf),
            Stall => stalls[i % 2].push(xf),
            Tree => trees.push(xf),
            Lamp if p.foot == town::FIRST_LAMP => street.place(&square::lamp(false), xf),
            Lamp => lamps.push(xf),
            Inn | Weaver => art.push(if p.kind == Inn {
                ("soup_kitchen", rooms::kitchen(), vec![xf])
            } else {
                ("loom", rooms::workshop(), vec![xf])
            }),
            Pergola => art.push(("vine_walk", terrace::pergola(), vec![xf])),
            Mill => {
                houses[1].push(xf);
                art.push(("sawmill", buildings::mill(), vec![xf]));
            }
            Fountain => art.push(("sundial", square::fountain(), vec![xf])),
            Rail => {
                for y in [0.1, h.y * 2. - 0.09] {
                    beam(
                        &mut street,
                        Mat::Marble,
                        xf * at(Vec3::Y * y),
                        Vec3::new(h.x, 0.1, h.z),
                        WHITE,
                    );
                }
                let n = (h.z * 2.1).ceil() as usize;
                for j in 0..n {
                    balusters.push(
                        xf * at(Vec3::Z * h.z * ((j as f32 + 0.5) * 2. / n as f32 - 1.))
                            * Mat4::from_scale(Vec3::new(1., h.y * 2., 1.)),
                    );
                }
            }
            Paving | Bridge | Pier => {
                let deck = p.foot + Vec3::Y * h.y * 2.;
                let cross = p.kind == Paving && h.x == 3.;
                let thick = if cross { 0.58 } else { h.y };
                block(
                    &mut street,
                    Mat::Ashlar,
                    deck - Vec3::Y * thick,
                    Vec3::new(h.x, thick, h.z),
                    Vec3::splat(0.66),
                );
                if p.kind == Pier {
                    for j in 0..20 {
                        block(
                            &mut street,
                            Mat::Bark,
                            deck + Vec3::Z * (j as f32 * 0.5 - 4.75),
                            Vec3::new(h.x, 0.04, 0.24),
                            OAK,
                        );
                    }
                    for x in [-3., 3.] {
                        for z in [-4., 0., 4.] {
                            block(
                                &mut street,
                                Mat::Bark,
                                deck + Vec3::new(x, -7., z),
                                Vec3::new(0.19, 7.8, 0.19),
                                OAK,
                            );
                        }
                    }
                } else {
                    // Lay street stones in repeated panels instead of stretching one UV over a block.
                    let nx = (h.x / 3.).round().max(1.) as i32;
                    let nz = (h.z / 3.).round().max(1.) as i32;
                    let span = Vec3::new(h.x / nx as f32, 1., h.z / nz as f32);
                    for i in 0..nx {
                        for k in 0..nz {
                            let offset = Vec3::new(
                                (2 * i + 1) as f32 * span.x - h.x,
                                0.,
                                (2 * k + 1) as f32 * span.z - h.z,
                            );
                            paving.push(at(deck + offset) * Mat4::from_scale(span));
                        }
                    }
                }
            }
        }
    }
    square::decorate(&mut street);
    use town::heights::*;
    art.push(("lantern_inn", buildings::inn(), vec![at(INN), at(LOOM)]));
    terrace::build(&mut art);
    let mut tile = Canvas::default();
    for i in 0..4 {
        for k in 0..6 {
            let center = Vec3::new(i as f32 * 0.5 - 0.75, 0.009, (k as f32 - 2.5) / 3.);
            let (x, z) = (Vec3::X * 0.247, Vec3::Z * 0.164);
            let color = Vec3::new(0.94, 0.91, 0.83) * (0.86 + 0.04 * ((i + 2 * k) % 5) as f32);
            panel(
                &mut tile,
                Mat::Marble,
                [
                    center - x - z,
                    center - x + z,
                    center + x + z,
                    center + x - z,
                ],
                color,
            );
        }
    }
    let mut rail = Canvas::default();
    turn(
        &mut rail,
        Mat::Marble,
        Mat4::IDENTITY,
        &[
            (0.17, 0.12),
            (0.17, 0.26),
            (0.09, 0.42),
            (0.115, 0.64),
            (0.17, 0.76),
            (0.17, 0.87),
        ],
        7,
        WHITE,
    );
    let [azure, ochre] = houses;
    let [fruit, cloth] = stalls;
    art.extend([
        ("south_quarter", street, vec![Mat4::IDENTITY]),
        ("canal_parapet", rail, balusters),
        ("quay_paving", tile, paving),
        ("south_lantern", square::lamp(true), lamps),
        ("lemon_trees", countryside::orchard(), trees),
        ("sea_houses", buildings::house(BLUE), azure),
        ("clay_houses", buildings::house(RED), ochre),
        ("fruit_stall", buildings::stall(RED), fruit),
        ("cloth_stall", buildings::stall(TEAL), cloth),
    ]);
    art
}

pub(crate) fn mailbag() -> Canvas {
    let mut c = Canvas::default();
    block(
        &mut c,
        Mat::Bark,
        Vec3::ZERO,
        Vec3::new(0.39, 0.25, 0.135),
        OAK,
    );
    block(
        &mut c,
        Mat::Marble,
        Vec3::new(0., 0.105, 0.132),
        Vec3::new(0.38, 0.146, 0.02),
        RED,
    );
    for x in [-0.24, 0.24] {
        block(
            &mut c,
            Mat::Bark,
            Vec3::X * x,
            Vec3::new(0.04, 0.265, 0.16),
            DARK,
        );
        block(
            &mut c,
            Mat::Gold,
            Vec3::new(x, -0.07, 0.16),
            Vec3::new(0.066, 0.052, 0.014),
            WHITE,
        );
    }
    block(
        &mut c,
        Mat::Marble,
        Vec3::new(0., 0.25, -0.03),
        Vec3::new(0.23, 0.09, 0.05),
        WHITE,
    );
    beam(
        &mut c,
        Mat::Gold,
        at(Vec3::new(0., 0., 0.16)) * Mat4::from_rotation_z(PI / 4.),
        Vec3::new(0.083, 0.083, 0.02),
        WHITE,
    );
    c
}

pub(crate) fn wick() -> Canvas {
    let mut c = Canvas::default();
    turn(
        &mut c,
        Mat::Lantern,
        Mat4::IDENTITY,
        &[(0.18, 2.71), (0.27, 3.29), (0.09, 3.4)],
        8,
        WHITE,
    );
    c
}

pub(crate) fn kite() -> Canvas {
    let mut c = Canvas::default();
    let xf = Mat4::from_rotation_z(PI / 4.);
    beam(&mut c, Mat::Marble, xf, Vec3::new(0.315, 0.315, 0.016), RED);
    for z in [-0.024, 0.024] {
        beam(
            &mut c,
            Mat::Marble,
            xf * at(Vec3::Z * z),
            Vec3::new(0.205, 0.205, 0.01),
            TEAL,
        );
        for a in [0., FRAC_PI_2] {
            beam(
                &mut c,
                Mat::Gold,
                at(Vec3::Z * (z * 1.7)) * Mat4::from_rotation_z(a),
                Vec3::new(0.45, 0.013, 0.007),
                WHITE,
            );
        }
    }
    for i in 0..3 {
        let xf = at(Vec3::new(0., -0.43 - 0.1 * i as f32, 0.)) * Mat4::from_rotation_z(PI / 4.);
        beam(
            &mut c,
            Mat::Marble,
            xf,
            Vec3::new(0.046, 0.046, 0.02),
            if i == 1 { TEAL } else { RED },
        );
    }
    c
}

pub(crate) fn spool() -> Canvas {
    let mut c = Canvas::default();
    turn(
        &mut c,
        Mat::Marble,
        Mat4::IDENTITY,
        &[(0.18, -0.18), (0.18, 0.18)],
        14,
        TEAL,
    );
    for s in [-1., 1.] {
        turn(
            &mut c,
            Mat::Copper,
            at(Vec3::Y * s * 0.2),
            &[
                (0.001, -0.025),
                (0.23, -0.025),
                (0.23, 0.025),
                (0.001, 0.025),
            ],
            14,
            WHITE,
        );
    }
    c
}
