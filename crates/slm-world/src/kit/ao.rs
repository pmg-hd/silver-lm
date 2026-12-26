//! Large-scale ambient occlusion baked into the vertices.
//!
//! The renderer computes small-scale occlusion per frame; what it cannot see is how enclosed a
//! corridor or the space under an arch is. The whole level is voxelised once and every vertex looks
//! around itself through the softened grid.

use glam::{IVec3, Mat4, Vec3};
use rayon::prelude::*;

use super::mesh::Mesh;

const REACH: [f32; 5] = [1.0, 2.3, 4.0, 6.2, 9.0];

pub struct Voxels {
    origin: Vec3,
    cell: f32,
    dims: IVec3,
    density: Vec<u8>,
}

impl Voxels {
    pub fn new(min: Vec3, max: Vec3, cell: f32) -> Self {
        let dims = ((max - min) / cell).ceil().as_ivec3() + 1;
        Self {
            origin: min,
            cell,
            dims,
            density: vec![0; (dims.x * dims.y * dims.z) as usize],
        }
    }

    fn index(&self, c: IVec3) -> Option<usize> {
        (c.cmpge(IVec3::ZERO).all() && c.cmplt(self.dims).all())
            .then(|| ((c.z * self.dims.y + c.y) * self.dims.x + c.x) as usize)
    }

    pub fn add(&mut self, mesh: &Mesh, xf: Mat4) {
        for t in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]]
                .map(|i| xf.transform_point3(mesh.vertices[i as usize].position.into()));
            let longest = (b - a).length().max((c - a).length()).max((c - b).length());
            let steps = ((longest / (self.cell * 0.8)).ceil() as i32).clamp(1, 64);
            for i in 0..=steps {
                for j in 0..=steps - i {
                    let p = a
                        + (b - a) * (i as f32 / steps as f32)
                        + (c - a) * (j as f32 / steps as f32);
                    if let Some(k) = self.index(((p - self.origin) / self.cell).floor().as_ivec3())
                    {
                        self.density[k] = 255;
                    }
                }
            }
        }
    }

    /// Box blur along the three axes; call once after the last [`Voxels::add`].
    pub fn soften(&mut self) {
        let (nx, ny) = (self.dims.x as usize, self.dims.y as usize);
        let layer = nx * ny;
        for step in [1, nx, layer] {
            let source = self.density.clone();
            self.density
                .par_iter_mut()
                .enumerate()
                .for_each(|(i, out)| {
                    let before = i.checked_sub(step).map_or(0, |k| source[k] as u32);
                    let after = source.get(i + step).copied().unwrap_or(0) as u32;
                    *out = ((before + 2 * source[i] as u32 + after) / 4) as u8;
                });
        }
    }

    fn sample(&self, p: Vec3) -> f32 {
        let q = (p - self.origin) / self.cell - 0.5;
        let base = q.floor();
        let f = q - base;
        let base = base.as_ivec3();
        let mut sum = 0.0;
        for i in 0..8 {
            let d = IVec3::new(i & 1, i >> 1 & 1, i >> 2);
            if let Some(k) = self.index(base + d) {
                let w = Vec3::select(d.cmpeq(IVec3::ONE), f, Vec3::ONE - f);
                sum += self.density[k] as f32 * w.x * w.y * w.z;
            }
        }
        sum / 255.0
    }

    /// 1 = open, 0 = buried.
    pub fn openness(&self, p: Vec3, n: Vec3) -> f32 {
        let start = p + n * self.cell * 2.4;
        let (mut open, mut total) = (0.0, 0.0);
        for i in 0..26 {
            let k = if i >= 13 { i + 1 } else { i };
            let d = Vec3::new(
                (k % 3 - 1) as f32,
                (k / 3 % 3 - 1) as f32,
                (k / 9 - 1) as f32,
            )
            .normalize();
            let weight = d.dot(n) + 0.15;
            if weight <= 0.0 {
                continue;
            }
            let mut through = 1.0;
            for t in REACH {
                let blocked = self.sample(start + d * t * self.cell) * (1.0 - 0.07 * t);
                through *= 1.0 - (blocked * 2.0).min(1.0);
            }
            open += through * weight;
            total += weight;
        }
        open / total
    }

    /// Multiplies the baked occlusion of a mesh, keeping `floor` of the light in closed corners.
    pub fn bake(&self, mesh: &mut Mesh, xf: Mat4, floor: f32, into_alpha: bool) {
        let normal_matrix = glam::Mat3::from_mat4(xf).inverse().transpose();
        mesh.vertices.par_iter_mut().for_each(|v| {
            let n = (normal_matrix * Vec3::from(v.normal)).normalize_or(Vec3::Y);
            let ao = floor
                + (1.0 - floor)
                    * self
                        .openness(xf.transform_point3(v.position.into()), n)
                        .powf(0.8);
            if into_alpha {
                v.color[3] *= ao;
            } else {
                for c in &mut v.color[..3] {
                    *c *= 0.35 + 0.65 * ao;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{Poly, Skin};

    #[test]
    fn corners_are_darker_than_open_ground() {
        let mut mesh = Mesh::default();
        Poly::span(Vec3::new(-10.0, -1.0, -10.0), Vec3::new(10.0, 0.0, 10.0)).emit(
            &mut mesh,
            Mat4::IDENTITY,
            &Skin::default(),
        );
        Poly::span(Vec3::new(-10.0, 0.0, -11.0), Vec3::new(10.0, 6.0, -10.0)).emit(
            &mut mesh,
            Mat4::IDENTITY,
            &Skin::default(),
        );
        let mut voxels = Voxels::new(Vec3::splat(-14.0), Vec3::splat(14.0), 0.4);
        voxels.add(&mesh, Mat4::IDENTITY);
        voxels.soften();
        let open = voxels.openness(Vec3::new(0.0, 0.0, 6.0), Vec3::Y);
        let corner = voxels.openness(Vec3::new(0.0, 0.0, -9.6), Vec3::Y);
        assert!(open > 0.95, "{open}");
        assert!(corner < 0.8, "{corner}");
    }
}
