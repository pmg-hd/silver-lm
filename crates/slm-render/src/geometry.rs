//! Vertex packing and the shared vertex/index buffers every mesh lives in.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};
use slm_core::mesh::{SkinnedVertex, Vertex};

/// 32 bytes instead of the 48 of [`Vertex`].
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GpuVertex {
    position: [f32; 3],
    normal: u32,
    uv: [f32; 2],
    color: [u16; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GpuSkinnedVertex {
    position: [f32; 3],
    normal: u32,
    uv: [f32; 2],
    color: [u16; 4],
    smooth_normal: u32,
    /// Direction of increasing V (along the strand for hair), handedness in the 2-bit alpha.
    tangent: u32,
    joints: [u16; 4],
    weights: [u16; 4],
}

impl GpuVertex {
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Unorm10_10_10_2, 2 => Float32x2, 3 => Float16x4
    ];
}

impl GpuSkinnedVertex {
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Unorm10_10_10_2, 2 => Float32x2, 3 => Float16x4,
        4 => Unorm10_10_10_2, 5 => Unorm10_10_10_2, 6 => Uint16x4, 7 => Unorm16x4
    ];
}

/// Per-instance vertex stream: index into the instance storage buffer.
pub const INSTANCE_ATTRIBUTE: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![8 => Uint32];

fn pack_unit(v: Vec3, w: f32) -> u32 {
    let v = (v.normalize_or(Vec3::Y) * 0.5 + 0.5) * 1023.0 + 0.5;
    let w = (w.clamp(0.0, 1.0) * 3.0 + 0.5) as u32;
    v.x as u32 | (v.y as u32) << 10 | (v.z as u32) << 20 | w << 30
}

/// IEEE 754 binary16, enough for colour multipliers (denormals flush to zero).
pub fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    if value.is_nan() {
        return sign | 0x7e00;
    }
    if exponent <= 0 {
        return sign;
    }
    if exponent >= 31 {
        return sign | 0x7bff;
    }
    let packed = ((exponent as u32) << 10) + (((bits & 0x7f_ffff) + 0x1000) >> 13);
    sign | packed.min(0x7bff) as u16
}

fn pack_color(c: [f32; 4]) -> [u16; 4] {
    c.map(half)
}

pub fn pack_static(vertices: &[Vertex]) -> Vec<GpuVertex> {
    vertices
        .iter()
        .map(|v| GpuVertex {
            position: v.position,
            normal: pack_unit(v.normal.into(), 0.0),
            uv: v.uv,
            color: pack_color(v.color),
        })
        .collect()
}

/// Preserve the affine sum after UNORM16 quantization. A one-unit discrepancy
/// scales the world translation too, displacing a cheek by 6 mm at the sluice.
fn pack_weights(weights: [f32; 4]) -> [u16; 4] {
    let sum: f32 = weights.iter().sum();
    if sum <= 1e-6 {
        return [u16::MAX, 0, 0, 0];
    }
    let mut packed = weights.map(|w| (w / sum * 65535.0).round() as u16);
    let total: i32 = packed.iter().copied().map(i32::from).sum();
    let largest = packed.iter_mut().max().unwrap();
    *largest = (i32::from(*largest) + 65535 - total) as u16;
    packed
}

pub fn pack_skinned(vertices: &[SkinnedVertex], indices: &[u32]) -> Vec<GpuSkinnedVertex> {
    let tangents = tangents(vertices, indices);
    vertices
        .iter()
        .zip(tangents)
        .map(|(v, t)| {
            GpuSkinnedVertex {
                position: v.position,
                normal: pack_unit(v.normal.into(), 0.0),
                uv: v.uv,
                color: pack_color(v.color),
                smooth_normal: pack_unit(v.smooth_normal.into(), 0.0),
                tangent: pack_unit(t.truncate(), t.w),
                joints: v.joints,
                weights: pack_weights(v.weights),
            }
        })
        .collect()
}

/// Per-vertex direction of increasing V, area weighted; w = 1 when the UVs are mirrored.
fn tangents(vertices: &[SkinnedVertex], indices: &[u32]) -> Vec<Vec4> {
    let mut along_u = vec![Vec3::ZERO; vertices.len()];
    let mut along_v = vec![Vec3::ZERO; vertices.len()];
    for tri in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|k| &vertices[tri[k] as usize]);
        let origin = Vec3::from(a.position);
        let (e1, e2) = (
            Vec3::from(b.position) - origin,
            Vec3::from(c.position) - origin,
        );
        let (d1, d2) = (
            Vec2::from(b.uv) - Vec2::from(a.uv),
            Vec2::from(c.uv) - Vec2::from(a.uv),
        );
        let det = d1.x * d2.y - d2.x * d1.y;
        if det.abs() < 1e-12 {
            continue;
        }
        // Normalise per triangle but keep an area weight, so tiny UV islands do not explode.
        let area = e1.cross(e2).length();
        let u = ((e1 * d2.y - e2 * d1.y) / det).normalize_or_zero() * area;
        let v = ((e2 * d1.x - e1 * d2.x) / det).normalize_or_zero() * area;
        for &i in tri {
            along_u[i as usize] += u;
            along_v[i as usize] += v;
        }
    }
    vertices
        .iter()
        .zip(along_u.iter().zip(&along_v))
        .map(|(vertex, (&u, &v))| {
            let n = Vec3::from(vertex.normal).normalize_or(Vec3::Y);
            let ortho = v - n * n.dot(v);
            // Without usable UVs fall back to "downwards", which suits hanging hair and cloth.
            let fallback = Vec3::NEG_Y + n * n.y;
            let t = ortho
                .try_normalize()
                .or(fallback.try_normalize())
                .unwrap_or(Vec3::X);
            let mirrored = t.cross(n).dot(u) < 0.0;
            t.extend(if mirrored { 1.0 } else { 0.0 })
        })
        .collect()
}

/// Growable GPU buffer that only ever appends.
struct Arena {
    buffer: wgpu::Buffer,
    used: u64,
    label: &'static str,
}

impl Arena {
    fn new(
        device: &wgpu::Device,
        label: &'static str,
        usage: wgpu::BufferUsages,
        size: u64,
    ) -> Self {
        let usage = usage | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            used: 0,
            label,
        }
    }

    /// Appends and returns the byte offset.
    fn push(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) -> u64 {
        let needed = self.used + data.len() as u64;
        if needed > self.buffer.size() {
            let size = needed.max(self.buffer.size() * 3 / 2).next_multiple_of(256);
            let mut grown = Arena::new(device, self.label, self.buffer.usage(), size);
            let mut encoder = device.create_command_encoder(&Default::default());
            encoder.copy_buffer_to_buffer(&self.buffer, 0, &grown.buffer, 0, self.used);
            queue.submit([encoder.finish()]);
            grown.used = self.used;
            *self = grown;
        }
        let offset = self.used;
        queue.write_buffer(&self.buffer, offset, data);
        self.used = needed;
        offset
    }
}

/// All vertices and indices, merged so passes bind each buffer once.
pub struct Geometry {
    rigid: Arena,
    skinned: Arena,
    indices: Arena,
}

impl Geometry {
    pub fn new(device: &wgpu::Device) -> Self {
        use wgpu::BufferUsages as U;
        Self {
            rigid: Arena::new(device, "vertices", U::VERTEX, 8 << 20),
            skinned: Arena::new(device, "skinned vertices", U::VERTEX, 2 << 20),
            indices: Arena::new(device, "indices", U::INDEX, 4 << 20),
        }
    }

    /// Appends vertices and returns the base vertex of their draws.
    pub fn add_rigid(&mut self, gpu: &crate::gpu::Gpu, vertices: &[Vertex]) -> i32 {
        let packed = pack_static(vertices);
        let offset = self
            .rigid
            .push(&gpu.device, &gpu.queue, bytemuck::cast_slice(&packed));
        (offset / size_of::<GpuVertex>() as u64) as i32
    }

    pub fn add_skinned(
        &mut self,
        gpu: &crate::gpu::Gpu,
        vertices: &[SkinnedVertex],
        indices: &[u32],
    ) -> i32 {
        let packed = pack_skinned(vertices, indices);
        let offset = self
            .skinned
            .push(&gpu.device, &gpu.queue, bytemuck::cast_slice(&packed));
        (offset / size_of::<GpuSkinnedVertex>() as u64) as i32
    }

    pub fn add_indices(&mut self, gpu: &crate::gpu::Gpu, indices: &[u32]) -> Range<u32> {
        let offset = self
            .indices
            .push(&gpu.device, &gpu.queue, bytemuck::cast_slice(indices));
        let first = (offset / 4) as u32;
        first..first + indices.len() as u32
    }

    pub fn vertices(&self, skinned: bool) -> wgpu::BufferSlice<'_> {
        if skinned {
            self.skinned.buffer.slice(..)
        } else {
            self.rigid.buffer.slice(..)
        }
    }

    pub fn indices(&self) -> wgpu::BufferSlice<'_> {
        self.indices.buffer.slice(..)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skinning_preserves_world_translation_after_packing() {
        for weights in [
            [0.25; 4],
            [0.0, 0.5, 0.5, 0.0],
            [0.28, 0.49, 0.11, 0.12],
            [0.0; 4],
        ] {
            let packed = pack_weights(weights);
            assert_eq!(packed.into_iter().map(u32::from).sum::<u32>(), 65535);
        }
    }

    #[test]
    fn half_floats() {
        for (value, bits) in [
            (0.0, 0),
            (1.0, 0x3c00),
            (-2.0, 0xc000),
            (0.5, 0x3800),
            (65504.0, 0x7bff),
        ] {
            assert_eq!(half(value), bits, "{value}");
        }
        assert_eq!(half(1e9), 0x7bff);
        assert_eq!(half(1e-9), 0);
    }

    #[test]
    fn tangent_follows_v_and_flags_mirrored_uvs() {
        let vertex = |x: f32, y: f32, u: f32, v: f32| SkinnedVertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            smooth_normal: [0.0, 0.0, 1.0],
            uv: [u, v],
            color: [1.0; 4],
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        let straight = [
            vertex(0., 0., 0., 1.),
            vertex(1., 0., 1., 1.),
            vertex(0., 1., 0., 0.),
        ];
        let mirrored = [
            vertex(0., 0., 1., 1.),
            vertex(1., 0., 0., 1.),
            vertex(0., 1., 1., 0.),
        ];
        let a = tangents(&straight, &[0, 1, 2]);
        let b = tangents(&mirrored, &[0, 1, 2]);
        assert!(a[0].truncate().distance(Vec3::NEG_Y) < 1e-4);
        assert!(b[0].truncate().distance(Vec3::NEG_Y) < 1e-4);
        assert_ne!(a[0].w, b[0].w);
    }
}
