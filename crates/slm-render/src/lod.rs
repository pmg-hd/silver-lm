//! Automatic levels of detail: vertex clustering with quadric error placement.
//!
//! All parts of a group share the clusters, so different materials never drift apart. A level is only
//! used while its cells are about a pixel (or a shadow texel) wide, which hides the change.

use std::collections::HashMap;

use glam::{IVec3, Mat3, Vec2, Vec3, Vec4};
use slm_core::mesh::{MeshPart, SkinnedVertex, Vertex};

/// Cluster size of the first simplified level in metres; every level is this much coarser.
const FIRST_CELL: f32 = 0.02;
const STEP: f32 = 1.8;
const MAX_LEVELS: usize = 8;
/// Levels must at least remove this fraction of the triangles to be worth keeping.
const WORTHWHILE: f32 = 0.8;
const FEWEST_TRIANGLES: usize = 60;

/// Simplified copy of a group. `indices` has one list per part, all into the same vertices.
pub struct Level<V> {
    pub cell: f32,
    pub vertices: Vec<V>,
    pub indices: Vec<Vec<u32>>,
}

impl<V> Level<V> {
    fn triangles(&self) -> usize {
        self.indices.iter().map(|i| i.len() / 3).sum()
    }
}

/// Position that minimises the distance to the planes meeting in a cell.
#[derive(Default)]
struct Quadric {
    a: Mat3,
    b: Vec3,
    sum: Vec3,
    count: f32,
}

impl Quadric {
    fn solve(&self, cell: f32) -> Vec3 {
        let mean = self.sum / self.count.max(1.0);
        let trace = self.a.x_axis.x + self.a.y_axis.y + self.a.z_axis.z;
        let pull = trace * 0.01;
        if pull <= f32::MIN_POSITIVE {
            return mean;
        }
        let a = self.a + Mat3::from_diagonal(Vec3::splat(pull));
        let x = a.inverse() * (self.b + mean * pull);
        let limit = Vec3::splat(cell * 0.6);
        if x.is_finite() {
            x.clamp(-limit, limit)
        } else {
            mean
        }
    }
}

/// Groups positions around seeds. Unlike a plain grid this never splits two close vertices just
/// because a cell border runs between them, so chamfers disappear completely.
struct Clusters {
    radius: f32,
    seeds: Vec<Vec3>,
    buckets: HashMap<IVec3, Vec<u32>>,
    known: HashMap<[u32; 3], u32>,
}

impl Clusters {
    fn new(cell: f32) -> Self {
        Self {
            radius: cell * 0.62,
            seeds: Vec::new(),
            buckets: HashMap::new(),
            known: HashMap::new(),
        }
    }

    fn assign(&mut self, position: [f32; 3]) -> u32 {
        let exact = position.map(f32::to_bits);
        if let Some(&id) = self.known.get(&exact) {
            return id;
        }
        let p = Vec3::from(position);
        let bucket = (p / self.radius).floor().as_ivec3();
        let mut best = (self.radius * self.radius, None);
        for z in -1..=1 {
            for y in -1..=1 {
                for x in -1..=1 {
                    let Some(list) = self.buckets.get(&(bucket + IVec3::new(x, y, z))) else {
                        continue;
                    };
                    for &seed in list {
                        let d = self.seeds[seed as usize].distance_squared(p);
                        if d <= best.0 {
                            best = (d, Some(seed));
                        }
                    }
                }
            }
        }
        let id = best.1.unwrap_or_else(|| {
            self.seeds.push(p);
            let id = self.seeds.len() as u32 - 1;
            self.buckets.entry(bucket).or_default().push(id);
            id
        });
        self.known.insert(exact, id);
        id
    }
}

/// About forty degrees per bucket: keeps both sides of an edge apart.
fn facing(n: Vec3) -> IVec3 {
    (n * 1.5).round().as_ivec3()
}

/// The merged original followed by its simplified levels, fine to coarse.
pub fn rigid(parts: &[&MeshPart<Vertex>], radius: f32) -> Vec<Level<Vertex>> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for part in parts {
        let base = vertices.len() as u32;
        vertices.extend_from_slice(&part.vertices);
        indices.push(part.indices.iter().map(|i| i + base).collect());
    }
    let textured: Vec<bool> = parts
        .iter()
        .map(|p| {
            let m = &p.material;
            let by_uv = m
                .surface
                .is_some_and(|s| s.1 == slm_core::material::Mapping::Uv);
            by_uv || m.base_texture.is_some() || m.normal_texture.is_some()
        })
        .collect();
    let original = Level {
        cell: 0.0,
        vertices,
        indices,
    };
    chain(original, radius, |from, cell| {
        cluster_rigid(from, &textured, cell)
    })
}

/// Same for skinned meshes. Vertices are picked, not merged, because skin weights do not average.
pub fn skinned(parts: &[&MeshPart<SkinnedVertex>], radius: f32) -> Vec<Level<SkinnedVertex>> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for part in parts {
        let base = vertices.len() as u32;
        vertices.extend_from_slice(&part.vertices);
        indices.push(part.indices.iter().map(|i| i + base).collect());
    }
    let original = Level {
        cell: 0.0,
        vertices,
        indices,
    };
    chain(original, radius, cluster_skinned)
}

fn chain<V>(
    original: Level<V>,
    radius: f32,
    cluster: impl Fn(&Level<V>, f32) -> Level<V>,
) -> Vec<Level<V>> {
    let mut levels = vec![original];
    for i in 0..MAX_LEVELS {
        let cell = FIRST_CELL * STEP.powi(i as i32);
        let from = &levels[levels.len() - 1];
        let before = from.triangles();
        if before < FEWEST_TRIANGLES || cell > radius * 0.4 {
            break;
        }
        let next = cluster(from, cell);
        if (next.triangles() as f32) < before as f32 * WORTHWHILE && next.triangles() > 0 {
            levels.push(next);
        }
    }
    levels
}

fn cluster_rigid(from: &Level<Vertex>, textured: &[bool], cell: f32) -> Level<Vertex> {
    let mut clusters = Clusters::new(cell);
    let cells: Vec<u32> = from
        .vertices
        .iter()
        .map(|v| clusters.assign(v.position))
        .collect();
    let mut quadrics: Vec<Quadric> = Vec::new();
    quadrics.resize_with(clusters.seeds.len(), Quadric::default);
    for tri in from.indices.iter().flat_map(|list| list.as_chunks::<3>().0) {
        let p = tri.map(|i| Vec3::from(from.vertices[i as usize].position));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let area = n.length();
        if area <= 0.0 {
            continue;
        }
        let n = n / area;
        let outer = Mat3::from_cols(n * n.x, n * n.y, n * n.z) * area;
        for (k, &i) in tri.iter().enumerate() {
            let cell = cells[i as usize];
            let local = p[k] - clusters.seeds[cell as usize];
            let q = &mut quadrics[cell as usize];
            q.a += outer;
            q.b += n * (n.dot(local) * area);
            q.sum += local;
            q.count += 1.0;
        }
    }
    let places: Vec<Vec3> = quadrics
        .iter()
        .zip(&clusters.seeds)
        .map(|(q, seed)| *seed + q.solve(cell))
        .collect();

    struct Sum {
        cell: u32,
        normal: Vec3,
        uv: Vec2,
        color: Vec4,
        count: f32,
    }
    let mut sums: Vec<Sum> = Vec::new();
    let mut merged: HashMap<(u32, u32, IVec3, IVec3), u32> = HashMap::new();
    let mut indices = Vec::with_capacity(from.indices.len());
    for (part, list) in from.indices.iter().enumerate() {
        let mut out = Vec::new();
        for tri in list.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| cells[i as usize]);
            if a == b || b == c || a == c {
                continue;
            }
            for &i in tri {
                let v = &from.vertices[i as usize];
                let normal = Vec3::from(v.normal);
                let uv = Vec2::from(v.uv);
                let uv_key = if textured[part] {
                    (uv / (cell * 5.0)).round().as_ivec2().extend(0)
                } else {
                    IVec3::ZERO
                };
                let key = (cells[i as usize], part as u32, facing(normal), uv_key);
                let index = *merged.entry(key).or_insert_with(|| {
                    sums.push(Sum {
                        cell: key.0,
                        normal: Vec3::ZERO,
                        uv: Vec2::ZERO,
                        color: Vec4::ZERO,
                        count: 0.0,
                    });
                    sums.len() as u32 - 1
                });
                let sum = &mut sums[index as usize];
                sum.normal += normal;
                sum.uv += uv;
                sum.color += Vec4::from(v.color);
                sum.count += 1.0;
                out.push(index);
            }
        }
        indices.push(out);
    }
    let vertices = sums
        .iter()
        .map(|s| Vertex {
            position: places[s.cell as usize].into(),
            normal: s.normal.normalize_or(Vec3::Y).into(),
            uv: (s.uv / s.count).into(),
            color: (s.color / s.count).into(),
        })
        .collect();
    Level {
        cell,
        vertices,
        indices,
    }
}

fn cluster_skinned(from: &Level<SkinnedVertex>, cell: f32) -> Level<SkinnedVertex> {
    let mut clusters = Clusters::new(cell);
    let cells: Vec<u32> = from
        .vertices
        .iter()
        .map(|v| clusters.assign(v.position))
        .collect();
    // One representative position per cell keeps the surface closed.
    let mut places: Vec<Option<[f32; 3]>> = vec![None; clusters.seeds.len()];
    for (v, &c) in from.vertices.iter().zip(&cells) {
        places[c as usize].get_or_insert(v.position);
    }
    let mut vertices: Vec<SkinnedVertex> = Vec::new();
    let mut merged: HashMap<(u32, u32, IVec3), u32> = HashMap::new();
    let mut indices = Vec::with_capacity(from.indices.len());
    for (part, list) in from.indices.iter().enumerate() {
        let mut out = Vec::new();
        for tri in list.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| cells[i as usize]);
            if a == b || b == c || a == c {
                continue;
            }
            for &i in tri {
                let v = &from.vertices[i as usize];
                let key = (cells[i as usize], part as u32, facing(v.normal.into()));
                out.push(*merged.entry(key).or_insert_with(|| {
                    let position = places[key.0 as usize].unwrap_or(v.position);
                    vertices.push(SkinnedVertex { position, ..*v });
                    vertices.len() as u32 - 1
                }));
            }
        }
        indices.push(out);
    }
    Level {
        cell,
        vertices,
        indices,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unit cube whose faces are finely subdivided.
    fn cube(n: u32) -> MeshPart<Vertex> {
        let mut part = MeshPart {
            vertices: Vec::new(),
            indices: Vec::new(),
            material: Default::default(),
        };
        for axis in 0..3 {
            for side in [-1.0f32, 1.0] {
                let normal = Vec3::AXES[axis] * side;
                let (u, v) = (
                    Vec3::AXES[(axis + 1) % 3],
                    Vec3::AXES[(axis + 2) % 3] * side,
                );
                let base = part.vertices.len() as u32;
                for j in 0..=n {
                    for i in 0..=n {
                        let (s, t) = (
                            i as f32 / n as f32 * 2.0 - 1.0,
                            j as f32 / n as f32 * 2.0 - 1.0,
                        );
                        part.vertices.push(Vertex::new(
                            normal + u * s + v * t,
                            normal,
                            Vec2::new(s, t),
                        ));
                    }
                }
                for j in 0..n {
                    for i in 0..n {
                        let a = base + j * (n + 1) + i;
                        part.indices
                            .extend([a, a + 1, a + n + 2, a, a + n + 2, a + n + 1]);
                    }
                }
            }
        }
        part
    }

    #[test]
    fn flat_faces_and_corners_survive() {
        let part = cube(40);
        let levels = rigid(&[&part], 1.7);
        assert!(levels.len() >= 3);
        let last = levels.last().unwrap();
        assert!(last.indices[0].len() < part.indices.len() / 20);
        for level in &levels {
            for v in &level.vertices {
                let p = Vec3::from(v.position).abs();
                assert!(
                    (p.max_element() - 1.0).abs() < 0.02,
                    "{p} at cell {}",
                    level.cell
                );
                assert!((Vec3::from(v.normal).abs().max_element() - 1.0).abs() < 1e-3);
            }
            let corner = level
                .vertices
                .iter()
                .map(|v| Vec3::from(v.position).distance(Vec3::ONE))
                .fold(9.0, f32::min);
            assert!(
                corner < 0.03,
                "corner moved {corner} at cell {}",
                level.cell
            );
        }
    }
}
