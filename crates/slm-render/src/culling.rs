//! Frustum tests on bounding spheres.

use glam::{Mat4, Vec3, Vec4, Vec4Swizzles};

#[derive(Clone, Copy, Debug)]
pub struct Frustum {
    /// Left, right, bottom, top, near; normals point inwards.
    planes: [Vec4; 5],
}

impl Frustum {
    /// Planes of a reverse-Z, infinite far projection.
    pub fn from_view_proj(m: &Mat4) -> Self {
        let (x, y, z, w) = (m.row(0), m.row(1), m.row(2), m.row(3));
        let planes = [w + x, w - x, w + y, w - y, w - z].map(|p| p / p.xyz().length().max(1e-6));
        Self { planes }
    }

    pub fn intersects_sphere(&self, center: Vec3, radius: f32) -> bool {
        self.planes
            .iter()
            .all(|p| p.dot(center.extend(1.0)) >= -radius)
    }
}

/// Orthographic light volume, open towards the light so distant casters are kept.
#[derive(Clone, Copy, Debug)]
pub struct LightVolume {
    pub matrix: Mat4,
    /// World length that maps to one unit of clip space in x/y and z.
    pub half_width: f32,
    pub depth: f32,
}

impl LightVolume {
    pub fn intersects_sphere(&self, center: Vec3, radius: f32) -> bool {
        let p = self.matrix.transform_point3(center);
        let r = radius / self.half_width;
        p.x.abs() <= 1.0 + r && p.y.abs() <= 1.0 + r && p.z <= 1.0 + radius / self.depth
    }

    /// Whether the shadow of a sphere only reaches receivers that sample this cascade, with a
    /// margin of [`LightVolume::SLACK`] for the frames a coarser cascade is reused.
    pub fn owns_shadow_of(&self, center: Vec3, radius: f32) -> bool {
        let p = self.matrix.transform_point3(center);
        let reach = p.x.abs().max(p.y.abs()) + radius / self.half_width;
        reach < 0.84 - Self::SLACK
    }

    /// How far `other` may drift from this volume, in half widths, before a cascade that left out
    /// casters because of [`LightVolume::owns_shadow_of`] must be redrawn.
    pub const SLACK: f32 = 0.10;

    pub fn drift(&self, other: &LightVolume) -> f32 {
        let centre = other.matrix.inverse().transform_point3(Vec3::ZERO);
        let p = self.matrix.transform_point3(centre);
        p.x.abs().max(p.y.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slm_core::view::CameraView;

    #[test]
    fn spheres_against_the_frustum() {
        let cam = crate::frame::Camera::new(&CameraView::default(), 1.5);
        let f = Frustum::from_view_proj(&cam.view_proj());
        let ahead = cam.position + cam.forward * 10.0;
        assert!(f.intersects_sphere(ahead, 0.1));
        assert!(!f.intersects_sphere(cam.position - cam.forward * 3.0, 1.0));
        assert!(f.intersects_sphere(cam.position - cam.forward * 3.0, 4.0));
        assert!(!f.intersects_sphere(ahead + Vec3::X * 30.0, 2.0));
        assert!(f.intersects_sphere(cam.position + cam.forward * 5000.0, 1.0));
    }
}
