//! Shared plan of the mill road and Aurelia's south quarter. North is -Z.
use super::{Builder, Checkpoint, CheckpointId, Look, Zone, road};
use glam::{Vec2, Vec3};
use slm_core::{math::smoothstep, scene::WaterBody};

pub const BRIDGE: f32 = -662.;
pub const GATE: f32 = -696.;
pub const NORTH: f32 = -784.;
pub const Y: f32 = -14.;
pub const BAG: Vec3 = Vec3::new(7., Y, -605.);
pub const MILL: Vec3 = Vec3::new(0., Y, -600.);
pub const SUNDIAL: Vec3 = Vec3::new(0., Y, -750.);
pub const FIRST_LAMP: Vec3 = Vec3::new(-3.82, Y, -679.);
pub const LIGHTER: Vec3 = Vec3::new(-2.45, Y, -683.);
pub mod heights;
pub const HOST: Vec3 = Vec3::new(-21.5, Y, -730.5);
pub const WRIGHT: Vec3 = Vec3::new(21., Y, -712.);
pub const CLERK: Vec3 = Vec3::new(6., Y, -745.);
pub const CANAL: WaterBody = WaterBody {
    center: Vec2::new(-10., -715.),
    half_extent: Vec2::new(3., 19.),
    level: Y - 0.7,
};

pub fn trail(z: f32) -> f32 {
    -7.2 * smoothstep(-544., -567., z) * smoothstep(-590., -567., z)
        + 4.2 * smoothstep(-610., -631., z) * smoothstep(-657., -631., z)
}

/// Blend out the last quarry slope at the exact row where the two meshes meet.
pub fn height(x: f32, z: f32) -> f32 {
    let d = (x - trail(z)).abs();
    let ravine = smoothstep(-544., -558., z) * smoothstep(-593., -576., z);
    let yard = smoothstep(-579., -592., z) * smoothstep(-621., -607., z);
    let hill = smoothstep(3.2 + yard * 10., 23., d);
    let folds = (0.27 * x + z * 0.16).cos() + 0.55 * (z * 0.44 - 0.13 * x).sin();
    let field = Y
        + 3. * smoothstep(-590., -548., z)
        + hill * (4.2 + ravine * 8. + folds * 1.6)
        + 0.21 * folds * (1. - yard) * smoothstep(-662., -646., z);
    let shore = smoothstep(34., 25., x.abs())
        * smoothstep(-662., -647., z).max(smoothstep(7., 4., x.abs()));
    let t = smoothstep(road::END, road::END - 12., z);
    road::height(x, road::END) * (1. - t) + (-30. + (field + 30.) * shore) * t
}

pub fn mesh() -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mut vs = vec![];
    let mut faces = vec![];
    // Two metre rows, with full detail along the common boundary.
    let stride = 2 * road::HALF as u32 + 1;
    for z in (BRIDGE as i32..=road::END as i32).step_by(2) {
        for x in -(road::HALF as i32)..=road::HALF as i32 {
            let i = vs.len() as u32;
            let (x, z) = (x as f32, z as f32);
            vs.push(Vec3::new(x, height(x, z), z));
            if x > -road::HALF && z > BRIDGE {
                faces.extend([[i - stride - 1, i - 1, i], [i - stride - 1, i, i - stride]]);
            }
        }
    }
    (vs, faces)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Structure {
    Paving,
    Bridge,
    Rail,
    House,
    Inn,
    Weaver,
    Pergola,
    Stall,
    Lamp,
    Fountain,
    Mill,
    Pier,
    Tree,
    Bench,
}

pub struct Plot {
    pub kind: Structure,
    pub foot: Vec3,
    pub half: Vec3,
    pub yaw: f32,
}

pub fn plots() -> Vec<Plot> {
    use Structure::*;
    let mut plots = vec![];
    let mut add = |kind, foot, half, yaw| {
        plots.push(Plot {
            kind,
            foot,
            half,
            yaw,
        })
    };
    let p = |x, z| Vec3::new(x, Y, z);
    let half_turn = std::f32::consts::PI;
    let turn = half_turn * 0.5;
    let house = Vec3::new(4., 3.55, 3.5);
    add(Mill, p(-13., -601.), house, turn);
    add(Bridge, p(0., -679.) - Vec3::Y, Vec3::new(4., 0.5, 17.), 0.);
    for x in [-3.82, 3.82] {
        add(Rail, p(x, -679.), Vec3::new(0.18, 0.48, 17.), 0.);
        for i in 0..5 {
            add(
                Lamp,
                p(x, -663. - 8. * i as f32),
                Vec3::new(0.22, 1.5, 0.22),
                0.,
            );
        }
    }
    // Market bank, quay, square and two cross streets over the canal.
    for (x0, x1, z0, z1) in [
        (-52., -13., -734., GATE),
        (-7., 52., -734., GATE),
        (-52., 52., NORTH, -734.),
        (-13., -7., -711., -705.),
        (-13., -7., -726., -720.),
    ] {
        add(
            Paving,
            p((x0 + x1) * 0.5, (z0 + z1) * 0.5) - Vec3::Y * 14.,
            Vec3::new((x1 - x0) * 0.5, 7., (z1 - z0) * 0.5),
            0.,
        );
    }
    add(
        Pier,
        p(23., -691.) - Vec3::Y * 0.5,
        Vec3::new(3.5, 0.25, 5.),
        0.,
    );
    for x in [-13.15, -6.85] {
        for (a, b) in [(-705., -696.), (-720., -711.), (-734., -726.)] {
            add(
                Rail,
                p(x, (a + b) * 0.5),
                Vec3::new(0.15, 0.4, (b - a) * 0.5),
                0.,
            );
        }
    }
    for (x0, x1) in [(-52., -13.), (-7., -4.), (4., 19.5), (26.5, 52.)] {
        add(
            Rail,
            p((x0 + x1) * 0.5, -696.2),
            Vec3::new(0.18, 0.43, (x1 - x0) * 0.5),
            turn,
        );
    }
    for side in [-1., 1.] {
        add(Rail, p(side * 51.8, -740.), Vec3::new(0.18, 0.42, 44.), 0.);
        for i in 0..6 {
            let z = -715. - i as f32 * 11.5;
            add(House, p(side * 43., z), house, -side * turn);
        }
        for z in [-701., -731., -762.] {
            add(Lamp, p(4.7 * side, z), Vec3::new(0.2, 1.5, 0.2), 0.);
        }
        for z in [-740., -760.] {
            for x in [14., 26., 34.] {
                add(Tree, p(side * x, z), Vec3::new(0.33, 2., 0.33), 0.);
            }
        }
        for x in [11., 33., 44.] {
            add(House, p(side * x, -777.), house, 0.);
        }
    }
    heights::plan(&mut add);
    for x in [-32., -21., 15., 26.] {
        add(if x == -21. { Inn } else { House }, p(x, -730.), house, 0.);
    }
    for (x, z, yaw) in [
        (-17., -702., half_turn),
        (-27., -702., half_turn),
        (-30., -718., 0.),
        (13., -702., half_turn),
        (31., -715., -turn),
    ] {
        add(Stall, p(x, z), Vec3::new(2.3, 1.25, 1.2), yaw);
    }
    for side in [-1., 1.] {
        for z in [-742., -758.] {
            add(Bench, p(side * 13., z), Vec3::new(2.8, 0.25, 0.45), turn);
        }
    }
    add(Fountain, SUNDIAL, Vec3::new(3.2, 0.55, 3.2), 0.);
    for (x, z) in [
        (-21., -712.),
        (-33., -711.),
        (8., -714.),
        (35., -708.),
        (-10., -748.),
        (10., -748.),
    ] {
        add(Lamp, p(x, z), Vec3::new(0.2, 1.5, 0.2), 0.);
    }
    plots
}

pub fn orchard_row(side: f32) -> impl Iterator<Item = Vec3> {
    (0..8).map(move |i| {
        let z = -621. - i as f32 * 4.5;
        let x = trail(z) + side * (6.8 + 0.58 * (z * 0.7).sin());
        Vec3::new(x, height(x, z) - 0.09, z)
    })
}

pub(super) fn build(b: &mut Builder) {
    // Waterwheel on the mill's eastern wall and stacks of logs across the yard.
    b.aabb(
        "south_quarter",
        Look::Wall,
        [-9.15, -7.8],
        [Y, Y + 5.4],
        [-603.65, -598.35],
    );
    b.aabb(
        "south_quarter",
        Look::Wall,
        [11.2, 12.75],
        [Y, Y + 0.55],
        [-606.9, -591.1],
    );
    for side in [-1., 1.] {
        for base in orchard_row(side) {
            b.drum("south_quarter", Look::Wall, base, 0.27, 2.5);
        }
    }
    heights::build(b);
    for plot in plots() {
        let p = plot.foot;
        let mut h = plot.half;
        if matches!(
            plot.kind,
            Structure::Inn | Structure::Weaver | Structure::Pergola
        ) {
            for (center, half) in heights::fixtures(plot.kind) {
                let c = p + center;
                b.push(
                    "south_quarter",
                    Look::Wall,
                    super::Shape::Box(half),
                    c,
                    glam::Quat::IDENTITY,
                );
            }
            continue;
        }
        if plot.kind == Structure::Fountain {
            b.drum("south_quarter", Look::Wall, p, h.x, 2. * h.y);
            continue;
        }
        if plot.yaw.sin().abs() > 0.5 {
            std::mem::swap(&mut h.x, &mut h.z);
        }
        let look = match plot.kind {
            Structure::Bridge | Structure::Paving | Structure::Pier => Look::Floor,
            Structure::Rail => Look::Railing,
            _ => Look::Wall,
        };
        b.aabb(
            "south_quarter",
            look,
            [p.x - h.x, p.x + h.x],
            [p.y, p.y + 2. * h.y],
            [p.z - h.z, p.z + h.z],
        );
    }
}

pub(super) fn checkpoints() -> [Checkpoint; 2] {
    [
        Checkpoint {
            id: CheckpointId::Mill,
            zone: Zone::new(Vec3::new(-34., -18., BRIDGE), Vec3::new(34., 8., -552.)),
            spawn: Vec3::new(-6., height(-6., -562.), -562.),
            yaw: 0.,
        },
        Checkpoint {
            id: CheckpointId::Aurelia,
            zone: Zone::new(
                Vec3::new(-68., -16., heights::BACK),
                Vec3::new(68., 6., -666.),
            ),
            spawn: Vec3::new(0., Y, -669.),
            yaw: 0.,
        },
    ]
}
