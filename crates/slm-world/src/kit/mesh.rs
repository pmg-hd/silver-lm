//! Triangle soup with shared vertices, and a canvas holding one mesh per palette entry.

use std::collections::{BTreeMap, HashMap};

use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use slm_core::mesh::{MeshPart, ModelData, Vertex};

use super::palette::Mat;

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Transform that moves the origin to `p`.
pub fn at(p: Vec3) -> Mat4 {
    Mat4::from_translation(p)
}

pub fn at_yaw(p: Vec3, yaw: f32) -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), p)
}

/// Frame whose +Z points along `z` and whose +Y is as close as possible to `up`.
pub fn basis(origin: Vec3, z: Vec3, up: Vec3) -> Mat4 {
    let z = z.normalize();
    let x = if up.cross(z).length_squared() > 1e-8 {
        up.cross(z).normalize()
    } else {
        z.any_orthonormal_vector()
    };
    Mat4::from_mat3_translation(Mat3::from_cols(x, z.cross(x), z), origin)
}

impl Mesh {
    pub fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2, color: [f32; 4]) -> u32 {
        self.vertices.push(Vertex {
            position: position.into(),
            normal: normal.into(),
            uv: uv.into(),
            color,
        });
        self.vertices.len() as u32 - 1
    }

    pub fn triangle(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend([a, b, c]);
    }

    /// Counter-clockwise seen from the front.
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// Fan over a convex loop of existing vertices.
    pub fn fan(&mut self, ids: &[u32]) {
        for k in 1..ids.len().saturating_sub(1) {
            self.triangle(ids[0], ids[k], ids[k + 1]);
        }
    }

    /// Flat quad with its own vertices; `uvs` follow the corners.
    pub fn flat_quad(&mut self, corners: [Vec3; 4], uvs: [Vec2; 4], color: [f32; 4]) {
        let n = (corners[1] - corners[0])
            .cross(corners[3] - corners[0])
            .normalize_or(Vec3::Y);
        let ids: [u32; 4] = std::array::from_fn(|i| self.vertex(corners[i], n, uvs[i], color));
        self.quad(ids[0], ids[1], ids[2], ids[3]);
    }

    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    pub fn place(&mut self, other: &Mesh, m: Mat4) {
        let base = self.vertices.len() as u32;
        let normal_matrix = Mat3::from_mat4(m).inverse().transpose();
        self.vertices.extend(other.vertices.iter().map(|v| {
            Vertex {
                position: m.transform_point3(v.position.into()).into(),
                normal: (normal_matrix * Vec3::from(v.normal))
                    .normalize_or_zero()
                    .into(),
                ..*v
            }
        }));
        if m.determinant() >= 0.0 {
            self.indices.extend(other.indices.iter().map(|i| i + base));
        } else {
            self.indices.extend(
                other
                    .indices
                    .chunks_exact(3)
                    .flat_map(|t| [t[0] + base, t[2] + base, t[1] + base]),
            );
        }
    }

    /// Smooth normals weighted by triangle area.
    pub fn smooth_normals(&mut self) {
        let mut sums = vec![Vec3::ZERO; self.vertices.len()];
        for t in self.indices.chunks_exact(3) {
            let [a, b, c] =
                [t[0], t[1], t[2]].map(|i| Vec3::from(self.vertices[i as usize].position));
            let n = (b - a).cross(c - a);
            for &i in t {
                sums[i as usize] += n;
            }
        }
        for (v, n) in self.vertices.iter_mut().zip(sums) {
            v.normal = n.normalize_or(Vec3::Y).into();
        }
    }

    pub fn tint(&mut self, f: impl Fn(Vec3, Vec3) -> Vec3) {
        for v in &mut self.vertices {
            let t = f(v.position.into(), v.normal.into());
            for k in 0..3 {
                v.color[k] *= t[k];
            }
        }
    }
}

/// One mesh per material.
#[derive(Clone, Debug, Default)]
pub struct Canvas {
    pub meshes: BTreeMap<Mat, Mesh>,
}

impl Canvas {
    pub fn on(&mut self, mat: Mat) -> &mut Mesh {
        self.meshes.entry(mat).or_default()
    }

    pub fn append(&mut self, other: &Canvas) {
        for (mat, mesh) in &other.meshes {
            self.on(*mat).append(mesh);
        }
    }

    pub fn place(&mut self, other: &Canvas, m: Mat4) {
        for (mat, mesh) in &other.meshes {
            self.on(*mat).place(mesh, m);
        }
    }

    #[cfg(test)]
    pub fn triangle_count(&self) -> usize {
        self.meshes.values().map(|m| m.indices.len() / 3).sum()
    }

    pub fn into_model(self, name: impl Into<String>) -> ModelData {
        let parts = self
            .meshes
            .into_iter()
            .filter(|(_, mesh)| !mesh.indices.is_empty())
            .map(|(mat, mesh)| MeshPart {
                vertices: mesh.vertices,
                indices: mesh.indices,
                material: mat.material(),
            })
            .collect();
        ModelData {
            name: name.into(),
            parts,
        }
    }

    /// Splits the triangles into compact boxes of at most `limit` triangles or `smallest` metres, so
    /// the renderer can cull them and choose their level of detail one by one.
    pub fn split(self, limit: usize, smallest: f32) -> Vec<Canvas> {
        let mut pieces: Vec<Piece> = Vec::new();
        for (mat, mesh) in &self.meshes {
            pieces.extend(mesh.indices.chunks_exact(3).map(|t| {
                let t = [t[0], t[1], t[2]];
                let center = t
                    .iter()
                    .map(|&i| Vec3::from(mesh.vertices[i as usize].position))
                    .sum::<Vec3>()
                    / 3.0;
                Piece {
                    mat: *mat,
                    triangle: t,
                    center,
                }
            }));
        }
        let mut out = Vec::new();
        self.halve(&mut pieces, limit, smallest, &mut out);
        out
    }

    fn halve(&self, pieces: &mut [Piece], limit: usize, smallest: f32, out: &mut Vec<Canvas>) {
        let (min, max) = pieces.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| {
            (a.min(p.center), b.max(p.center))
        });
        let size = max - min;
        let axis = size.max_position();
        if pieces.len() <= limit || size[axis] <= smallest {
            out.extend((!pieces.is_empty()).then(|| self.gather(pieces)));
            return;
        }
        let middle = (min[axis] + max[axis]) * 0.5;
        // Stable, so the order inside a material does not depend on the cuts.
        pieces.sort_by_key(|p| p.center[axis] >= middle);
        let (low, high) = pieces.split_at_mut(pieces.partition_point(|p| p.center[axis] < middle));
        self.halve(low, limit, smallest, out);
        self.halve(high, limit, smallest, out);
    }

    fn gather(&self, pieces: &[Piece]) -> Canvas {
        let mut out = Canvas::default();
        let mut ids: HashMap<(Mat, u32), u32> = HashMap::new();
        for piece in pieces {
            let (source, mesh) = (&self.meshes[&piece.mat], out.on(piece.mat));
            for i in piece.triangle {
                let id = *ids.entry((piece.mat, i)).or_insert_with(|| {
                    mesh.vertices.push(source.vertices[i as usize]);
                    mesh.vertices.len() as u32 - 1
                });
                mesh.indices.push(id);
            }
        }
        out
    }
}

struct Piece {
    mat: Mat,
    triangle: [u32; 3],
    center: Vec3,
}
