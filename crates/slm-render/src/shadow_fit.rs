//! Cascade placement: every cascade is a bounding sphere of a slice of the view frustum, snapped
//! to whole shadow texels so shadows do not shimmer while the camera moves or turns.

use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec3, Vec4};
use slm_core::settings::Quality;

use crate::culling::LightVolume;
use crate::frame::Camera;

pub const MAX_CASCADES: usize = 4;
/// Casters this far towards the sun still reach the cascade.
const CASTER_REACH: f32 = 90.0;
/// Receivers this far behind the slice still sample the cascade, so that everything under its
/// footprint belongs to it and coarser cascades may skip the casters inside.
const RECEIVER_REACH: f32 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowQuality {
    pub cascades: usize,
    pub resolution: u32,
    pub distance: f32,
}

impl ShadowQuality {
    pub fn of(quality: Quality) -> Self {
        let (cascades, resolution, distance) = match quality {
            Quality::Low => (2, 1024, 45.0),
            Quality::Medium => (3, 1536, 80.0),
            Quality::High => (4, 2048, 130.0),
            Quality::Ultra => (4, 3072, 180.0),
        };
        Self {
            cascades,
            resolution,
            distance,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cascades {
    pub count: usize,
    pub matrices: [Mat4; MAX_CASCADES],
    pub volumes: [LightVolume; MAX_CASCADES],
    pub texel: Vec4,
    pub range: Vec4,
    pub distance: f32,
}

/// Practical split scheme: blend of logarithmic and uniform.
fn split(i: usize, count: usize, near: f32, far: f32) -> f32 {
    let t = i as f32 / count as f32;
    let log = near * (far / near).powf(t);
    let uniform = near + (far - near) * t;
    log * 0.82 + uniform * 0.18
}

pub fn fit(camera: &Camera, to_sun: Vec3, quality: &ShadowQuality) -> Cascades {
    let up = if to_sun.y.abs() > 0.99 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let light_view = look_to_mat4(Vec3::ZERO, -to_sun, up);
    let mut out = Cascades {
        count: quality.cascades,
        matrices: [Mat4::IDENTITY; MAX_CASCADES],
        volumes: [LightVolume {
            matrix: Mat4::IDENTITY,
            half_width: 1.0,
            depth: 1.0,
        }; MAX_CASCADES],
        texel: Vec4::ONE,
        range: Vec4::ONE,
        distance: quality.distance,
    };
    let spread = 1.0 + camera.tan_half.length_squared();
    for i in 0..quality.cascades {
        let near = if i == 0 {
            0.2
        } else {
            split(i, quality.cascades, 1.6, quality.distance)
        };
        let far = split(i + 1, quality.cascades, 1.6, quality.distance);
        // Smallest sphere around the slice, centred on the view axis. It only depends on the
        // projection, so its size is constant while the camera moves.
        let along = ((near + far) * 0.5 * spread).min(far);
        let radius = ((far - along).powi(2) + far * far * (spread - 1.0))
            .sqrt()
            .ceil();
        let center = camera.position + camera.forward * along;

        let texel = 2.0 * radius / (quality.resolution as f32 - 4.0);
        let mut origin = light_view.transform_point3(center);
        origin.x = (origin.x / texel).round() * texel;
        origin.y = (origin.y / texel).round() * texel;

        // Light view looks along -Z: nearest caster has the largest z.
        let z_near = origin.z + radius + CASTER_REACH;
        let depth = 2.0 * radius + CASTER_REACH + RECEIVER_REACH;
        let half = radius + texel * 2.0;
        let ortho = Mat4::from_cols(
            Vec4::new(1.0 / half, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0 / half, 0.0, 0.0),
            Vec4::new(0.0, 0.0, -1.0 / depth, 0.0),
            Vec4::new(-origin.x / half, -origin.y / half, z_near / depth, 1.0),
        );
        let matrix = ortho * light_view;
        out.matrices[i] = matrix;
        out.volumes[i] = LightVolume {
            matrix,
            half_width: half,
            depth,
        };
        out.texel[i] = texel;
        out.range[i] = depth;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;
    use slm_core::view::CameraView;

    fn cascades(position: Vec3, yaw: f32) -> (Camera, Cascades) {
        let view = CameraView {
            position,
            rotation: Quat::from_rotation_y(yaw),
            fov_y: 0.95,
            focus: None,
        };
        let camera = Camera::new(&view, 16.0 / 9.0);
        let sun = Vec3::new(0.4, 0.7, 0.3).normalize();
        (camera, fit(&camera, sun, &ShadowQuality::of(Quality::High)))
    }

    #[test]
    fn every_visible_point_is_inside_a_cascade() {
        let (camera, c) = cascades(Vec3::new(3.0, 5.0, -40.0), 0.7);
        let inverse = camera.view.inverse();
        for step in 1..120 {
            let d = step as f32;
            for (sx, sy) in [(-1.0, -1.0), (1.0, 1.0), (0.0, 0.0), (1.0, -1.0)] {
                let local = Vec3::new(sx * camera.tan_half.x * d, sy * camera.tan_half.y * d, -d);
                let world = inverse.transform_point3(local);
                let inside = c.matrices[..c.count].iter().any(|m| {
                    let p = m.transform_point3(world);
                    p.x.abs() < 1.0 && p.y.abs() < 1.0 && (0.0..1.0).contains(&p.z)
                });
                assert!(inside, "distance {d} corner {sx},{sy}");
            }
        }
    }

    #[test]
    fn cascades_move_in_whole_texels() {
        let (_, a) = cascades(Vec3::new(0.0, 2.0, 0.0), 0.0);
        let (_, b) = cascades(Vec3::new(0.013, 2.0, -0.021), 0.01);
        let p = Vec3::new(1.0, 0.0, -5.0);
        for i in 0..a.count {
            let shift = b.matrices[i].transform_point3(p) - a.matrices[i].transform_point3(p);
            let texels = shift * a.volumes[i].half_width / a.texel[i];
            for t in [texels.x, texels.y] {
                assert!((t - t.round()).abs() < 0.02, "cascade {i} moved {t} texels");
            }
        }
    }
}
