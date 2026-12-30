//! Shared water level, banks and submerged terrain of the chapter one river.
//! The distant water plane continues well past the navigable reach.

use glam::{Vec2, Vec3};
use slm_core::{math::smoothstep, scene::WaterBody};

use crate::{aurelia, road};

pub const RIVER: WaterBody = WaterBody {
    center: Vec2::new(0., -290.),
    half_extent: Vec2::new(235., 760.),
    level: -27.,
};

pub const SOUTH: f32 = -376.;
pub const NORTH: f32 = aurelia::GATE;
pub const HALF: f32 = 49.;
pub const BED: f32 = -30.;

/// The entire fall to a reachable surface is safe. Leave room for the
/// diver's feet below the lifted swimming capsule, but rescue below the bed.
pub fn surface(point: Vec3) -> Option<f32> {
    let canal = aurelia::CANAL;
    if (point.x - canal.center.x).abs() < canal.half_extent.x
        && (point.z - canal.center.y).abs() < canal.half_extent.y
        && point.y > aurelia::CANAL_BED - 1.0
    {
        return Some(canal.level);
    }
    ((NORTH..=SOUTH).contains(&point.z) && point.x.abs() <= HALF && point.y > BED - 2.0)
        .then_some(RIVER.level)
}

/// Lower the spoil banks towards a few beaches on either side. Leave the
/// trail, quarry blocks, mill and orchard at their original elevations.
pub fn shore(x: f32, z: f32, y: f32) -> f32 {
    let d = x.abs();
    let mut surface = y;
    for (center, top) in [(-454., -9.), (-530., -11.), (-578., -13.), (-634., -14.)] {
        let delta = (z - center).abs();
        if delta < 13. {
            let weight = smoothstep(13., 4., delta) * smoothstep(5., 9., d);
            let slope = ((d - 9.) / (road::HALF - 9.)).clamp(0., 1.);
            let beach = top + (BED - top) * slope + 0.10 * (z + d).sin();
            surface += (beach - surface).min(0.) * weight;
        }
    }
    // Longitudinal slipways down to the two crossings. A swimmer returning
    // from under a bridge can walk straight up the bank facing the deck.
    let lane = smoothstep(6., 10., d) * smoothstep(22., 16., d);
    let ramp = if z > -462. {
        BED + (road::SLUICE - z) * 0.77
    } else if z < -630. {
        BED + (z - aurelia::BRIDGE) * 0.61
    } else {
        return surface;
    };
    surface + (ramp - surface).min(0.) * lane
}

/// The centre sits just beneath the two terrain meshes. A submerged bench
/// curls up into steep outcrops on both sides and at the upstream end.
pub fn mesh() -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mut vertices = vec![];
    let mut faces = vec![];
    let stride = HALF as u32 + 1;
    for z in (NORTH as i32..=SOUTH as i32).step_by(2) {
        for x in (-(HALF as i32)..=HALF as i32).step_by(2) {
            let i = vertices.len() as u32;
            let (x, z) = (x as f32, z as f32);
            let bar = (x * 0.7 + z * 0.19).sin() + 0.45 * (x + z * 0.43).cos();
            let lip = 43. + 1.55 * (z * 0.09 + x.signum()).cos() + 0.55 * bar;
            let rise = smoothstep(lip, lip + 3.8, x.abs()).max(smoothstep(SOUTH - 5., SOUTH, z));
            let floor = BED - 0.5 + 0.22 * bar;
            let rock = -17. + 2.8 * (z * 0.093 + x * 0.18).cos() + 0.84 * bar;
            let y = floor + (rock - floor) * rise;
            vertices.push(Vec3::new(x, y, z));
            if i >= stride && x > -HALF {
                faces.extend([[i - stride - 1, i - 1, i], [i - stride - 1, i, i - stride]]);
            }
        }
    }
    (vertices, faces)
}
