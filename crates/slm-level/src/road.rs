//! Shared geography of the regions beyond the temple.
//! Each owns its footprint. The threshold is shared and traversable both ways.
use super::{AQUEDUCT_Y, Builder, Checkpoint, CheckpointId, Look, Zone};
use glam::Vec3;
use slm_core::math::smoothstep;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Region {
    #[default]
    Temple,
    Aqueduct,
    Quarry,
    Mill,
    Aurelia,
}

impl Region {
    pub fn at(feet: Vec3) -> Self {
        if feet.z <= super::aurelia::BRIDGE {
            Self::Aurelia
        } else if feet.z <= END {
            Self::Mill
        } else if feet.z <= SLUICE {
            Self::Quarry
        } else if feet.z <= -376.0 {
            Self::Aqueduct
        } else {
            Self::Temple
        }
    }
}

impl CheckpointId {
    pub fn on_road(self) -> bool {
        matches!(
            self,
            Self::Aqueduct | Self::Quarry | Self::Mill | Self::Aurelia
        )
    }
}

pub const SLUICE: f32 = -432.;
pub const END: f32 = -548.;
pub const HALF: f32 = 34.;
pub const BOARD: Vec3 = Vec3::new(2., AQUEDUCT_Y, -416.);
pub const KEEPER: Vec3 = Vec3::new(-1.88, AQUEDUCT_Y, -421.);
pub const YARD: Vec3 = Vec3::new(0., -11., -492.);
pub const LENS: Vec3 = Vec3::new(-9., -11., -483.);
pub const PRISM: Vec3 = Vec3::new(9., -11., -503.);
pub const CONTACT: f32 = -467.;
pub const POSTS: [(f32, f32); 7] = [
    (-4., -484.),
    (4., -486.),
    (0., -490.),
    (-10., -500.),
    (-7., -503.),
    (6., -500.),
    (11., -498.),
];

/// The maintenance lane winds through the spoil banks and levels out on the
/// cutting floor. Several beaches descend to the river.
pub fn trail(z: f32) -> f32 {
    6. * ((z + 432.) * 0.10).sin() * smoothstep(-432., -448., z) * smoothstep(-476., -458., z)
}

pub fn height(x: f32, z: f32) -> f32 {
    let d = (x - trail(z)).abs();
    let descent = smoothstep(-435., -476., z);
    let yard = smoothstep(-467., -480., z) * smoothstep(-522., -507., z);
    let erosion = (x * 0.41 + z * 0.12).sin() * 0.6 + (z * 0.38).cos() * 0.42;
    let hills =
        smoothstep(3. + yard * 11., 21., d) * (5.5 + 2.3 * (z * 0.15 + x * 0.17).cos() + erosion);
    let base = AQUEDUCT_Y - 3. * descent
        + hills
        + 0.44 * erosion * (1. - yard) * smoothstep(-434., -447., z);
    let edge = smoothstep(34., 26., x.abs())
        * smoothstep(-432., -448., z).max(smoothstep(7., 3.5, x.abs()));
    super::river::shore(x, z, -30. + (base + 30.) * edge)
}

pub fn point(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, height(x, z), z)
}

/// Exactly the same vertices for Rapier, shading and prop placement.
pub fn mesh() -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mut vertices = Vec::new();
    let mut faces = Vec::new();
    let stride = 2 * HALF as u32 + 1;
    for z in END as i32..=SLUICE as i32 {
        for x in -(HALF as i32)..=HALF as i32 {
            let i = vertices.len() as u32;
            vertices.push(point(x as f32, z as f32));
            if x > -(HALF as i32) && z > END as i32 {
                faces.extend([[i - stride - 1, i - 1, i], [i - stride - 1, i, i - stride]]);
            }
        }
    }
    (vertices, faces)
}

pub fn block(sign: f32, i: usize, row: usize) -> (Vec3, Vec3) {
    let x = sign * (15.8 + 2.6 * row as f32);
    let z = -478. - i as f32 * 3.9;
    let top = -9. + row as f32 * 2.2 + (x + z * 2.4).sin();
    (Vec3::new(x, top - 3., z), Vec3::new(1.36, 3., 1.93))
}

pub(super) fn build(b: &mut Builder) {
    b.floor("aqueduct", [-3.5, 3.5], [SLUICE, -376.], AQUEDUCT_Y, 1.2);
    b.aabb(
        "notice_board",
        Look::Wall,
        [0.98, 3.02],
        [-8., -5.6],
        [-416.18, -415.82],
    );
    for x in [[-3.5, -3.1], [3.1, 3.5]] {
        b.aabb(
            "channel_wall",
            Look::Railing,
            x,
            [AQUEDUCT_Y, AQUEDUCT_Y + 0.8],
            [SLUICE, -376.],
        );
    }
    for x in [[-3.6, -2.6], [2.6, 3.6]] {
        b.aabb("sluice_gate", Look::Wall, x, [-8., -1.2], [-432., -431.2]);
    }
    b.aabb(
        "sluice_gate",
        Look::Wall,
        [-2.6, 2.6],
        [-2.2, -1.2],
        [-432., -431.2],
    );
    for (x, z) in [(-8., -484.), (8., -490.), (7., -491.), (-6., -498.)] {
        b.aabb(
            "quarry_cargo",
            Look::Crate,
            [x - 0.5, x + 0.5],
            [-11., -10.],
            [z - 0.5, z + 0.5],
        );
    }
    for sign in [-1., 1.] {
        for i in 0..10 {
            for row in 0..3 {
                let (p, h) = block(sign, i, row);
                b.aabb(
                    "quarry_face",
                    Look::Wall,
                    [p.x - h.x, p.x + h.x],
                    [p.y - h.y, p.y + h.y],
                    [p.z - h.z, p.z + h.z],
                );
            }
        }
    }
    for x in [-12., 12.] {
        b.aabb(
            "cut_stone",
            Look::LowWall,
            [x - 0.8, x + 0.8],
            [-11., -9.9],
            [-495., -489.],
        );
    }
}

pub(super) fn checkpoint() -> Checkpoint {
    Checkpoint {
        id: CheckpointId::Quarry,
        zone: Zone::new(Vec3::new(-HALF, -15., END), Vec3::new(HALF, 6., -441.)),
        spawn: point(-3., -446.),
        yaw: 0.,
    }
}
