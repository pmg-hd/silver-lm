//! CPU-side geometry handed to the renderer.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

use crate::material::Material;

/// Static vertex. `color` is a free multiplier over the material (rgb = tint, a = ambient
/// occlusion baked by the generator, 1.0 = open).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

impl Vertex {
    pub fn new(position: Vec3, normal: Vec3, uv: Vec2) -> Self {
        Self { position: position.into(), normal: normal.into(), uv: uv.into(), color: [1.0; 4] }
    }
}

/// Skinned vertex.
///
/// `smooth_normal` is used to extrude the outline hull: it is averaged over all vertices that
/// share a position so hard edges do not split the outline. Its alpha channel in `color` keeps
/// the per-vertex outline width (0 = no outline).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SkinnedVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub smooth_normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct MeshPart<V> {
    pub vertices: Vec<V>,
    pub indices: Vec<u32>,
    pub material: Material,
}

/// A static model: a list of parts, one draw per part.
#[derive(Clone, Debug, Default)]
pub struct ModelData {
    pub name: String,
    pub parts: Vec<MeshPart<Vertex>>,
}

/// A skinned model. `joint_count` matrices are expected in the palette of every instance.
#[derive(Clone, Debug, Default)]
pub struct SkinnedModelData {
    pub name: String,
    pub parts: Vec<MeshPart<SkinnedVertex>>,
    pub joint_count: usize,
}

impl ModelData {
    /// Bounding sphere `(center, radius)` of all parts in model space.
    pub fn bounds(&self) -> (Vec3, f32) {
        bounds(self.parts.iter().flat_map(|p| p.vertices.iter().map(|v| Vec3::from(v.position))))
    }

    /// Bakes a transform into the vertices.
    pub fn transform(&mut self, m: Mat4) {
        let normal_matrix = glam::Mat3::from_mat4(m).inverse().transpose();
        for v in self.parts.iter_mut().flat_map(|p| p.vertices.iter_mut()) {
            v.position = m.transform_point3(v.position.into()).into();
            v.normal = (normal_matrix * Vec3::from(v.normal)).normalize_or_zero().into();
        }
    }
}

fn bounds(points: impl Iterator<Item = Vec3> + Clone) -> (Vec3, f32) {
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in points.clone() {
        min = min.min(p);
        max = max.max(p);
    }
    if min.x > max.x {
        return (Vec3::ZERO, 0.0);
    }
    let center = (min + max) * 0.5;
    (center, points.map(|p| p.distance(center)).fold(0.0, f32::max))
}
