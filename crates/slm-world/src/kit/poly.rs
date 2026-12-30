//! Convex polyhedra: the clay of every block, slab, voussoir and rock.
//!
//! A piece starts as a box or a prism, gets cut by planes (chips, fractures, facets) and is
//! emitted with rounded bevels. Bevels reuse the face vertices, so a clean block costs only 24
//! vertices and still catches the light on its edges.

use glam::{Mat4, Vec2, Vec3};
use slm_core::math::Rng;

use super::mesh::Mesh;

/// Where a face comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    /// Original face.
    Skin,
    /// Exposed by a cut.
    Cut,
    /// Side that faces a neighbour across a joint: only the bevels that lead into it are emitted.
    Joint,
    /// Never emitted (buried or facing another block).
    Hidden,
}

#[derive(Clone, Debug)]
pub struct Face {
    pub corners: Vec<u16>,
    pub tag: Tag,
}

/// Closed convex polyhedron, faces counter-clockwise from outside.
#[derive(Clone, Debug, Default)]
pub struct Poly {
    pub points: Vec<Vec3>,
    pub faces: Vec<Face>,
}

/// How a polyhedron is painted.
#[derive(Clone, Copy, Debug)]
pub struct Skin {
    pub tint: Vec3,
    /// Multiplier of [`Tag::Cut`] faces: fresh fractures are lighter.
    pub cut: f32,
    pub bevel: f32,
    /// Extra brightness of the bevels; 0 shares vertices with the faces.
    pub wear: f32,
    pub uv: Vec2,
    pub ao: f32,
    /// Local offset from the original rim to the bed of a [`Tag::Joint`].
    /// Neighbouring sides share the same offset so the skirt meets at each corner.
    pub skirt: Vec3,
}

impl Default for Skin {
    fn default() -> Self {
        Self {
            tint: Vec3::ONE,
            cut: 1.06,
            bevel: 0.03,
            wear: 0.0,
            uv: Vec2::ZERO,
            ao: 1.0,
            skirt: Vec3::ZERO,
        }
    }
}

impl Skin {
    pub fn tinted(tint: Vec3, bevel: f32) -> Self {
        Self {
            tint,
            bevel,
            ..Self::default()
        }
    }

    /// Random texture offset so repeated blocks never show the same patch.
    pub fn shuffled(mut self, r: &mut Rng) -> Self {
        self.uv = Vec2::new(r.range(0.0, 8.0), r.range(0.0, 8.0));
        self
    }
}

/// Faces of a box that callers hide, see [`Poly::hexahedron`] for the order.
pub const PX: usize = 0;
pub const NX: usize = 1;
pub const PY: usize = 2;
pub const NY: usize = 3;
pub const NZ: usize = 5;

impl Poly {
    /// Faces are ordered `PX, NX, PY, NY, PZ, NZ`. Corner bits: 1 = +X, 2 = +Y, 4 = +Z.
    pub fn hexahedron(corners: [Vec3; 8]) -> Self {
        let faces = [
            [1, 3, 7, 5],
            [0, 4, 6, 2],
            [2, 6, 7, 3],
            [0, 1, 5, 4],
            [4, 5, 7, 6],
            [0, 2, 3, 1],
        ];
        Self {
            points: corners.to_vec(),
            faces: faces
                .iter()
                .map(|f| Face {
                    corners: f.to_vec(),
                    tag: Tag::Skin,
                })
                .collect(),
        }
    }

    pub fn cuboid(half: Vec3) -> Self {
        Self::hexahedron(std::array::from_fn(|i| {
            half * Vec3::new(
                if i & 1 > 0 { 1.0 } else { -1.0 },
                if i & 2 > 0 { 1.0 } else { -1.0 },
                if i & 4 > 0 { 1.0 } else { -1.0 },
            )
        }))
    }

    /// Axis aligned box between two corners.
    pub fn span(min: Vec3, max: Vec3) -> Self {
        let mut p = Self::cuboid((max - min) * 0.5);
        p.shift((min + max) * 0.5);
        p
    }

    /// Vertical prism over a convex outline given as `(x, z)`; any winding.
    pub fn prism(outline: &[Vec2], bottom: f32, top: f32) -> Self {
        let n = outline.len();
        // A flake can be a centimetre across and hundreds of metres from the
        // origin. Compute signed areas in its own frame to retain the winding.
        let origin = outline[0];
        let area: f32 = (0..n)
            .map(|i| (outline[i] - origin).perp_dot(outline[(i + 1) % n] - origin))
            .sum();
        // Counter-clockwise seen from +Y means clockwise in (x, z).
        let ordered: Vec<Vec2> = if area > 0.0 {
            outline.iter().rev().copied().collect()
        } else {
            outline.to_vec()
        };
        let mut points: Vec<Vec3> = ordered
            .iter()
            .map(|p| Vec3::new(p.x, bottom, p.y))
            .collect();
        points.extend(ordered.iter().map(|p| Vec3::new(p.x, top, p.y)));
        let n = n as u16;
        let mut faces = vec![
            Face {
                corners: (n..2 * n).collect(),
                tag: Tag::Skin,
            },
            Face {
                corners: (0..n).rev().collect(),
                tag: Tag::Skin,
            },
        ];
        for i in 0..n {
            let j = (i + 1) % n;
            faces.push(Face {
                corners: vec![i, j, n + j, n + i],
                tag: Tag::Skin,
            });
        }
        Self { points, faces }
    }

    /// Hides the bottom of a [`Poly::prism`].
    pub fn open_bottom(mut self) -> Self {
        self.faces[1].tag = Tag::Hidden;
        self
    }

    pub fn hide(self, faces: &[usize]) -> Self {
        self.tag(faces, Tag::Hidden)
    }

    pub fn tag(mut self, faces: &[usize], tag: Tag) -> Self {
        for &f in faces {
            self.faces[f].tag = tag;
        }
        self
    }

    /// Hides the faces that look towards `direction`.
    pub fn hide_towards(&mut self, direction: Vec3) {
        for i in 0..self.faces.len() {
            if self.normal(&self.faces[i]).dot(direction) > 0.95 {
                self.faces[i].tag = Tag::Hidden;
            }
        }
    }

    /// Outward planes `(normal, offset)` of all faces.
    pub fn planes(&self) -> Vec<(Vec3, f32)> {
        self.faces
            .iter()
            .map(|f| {
                let n = self.normal(f);
                (n, n.dot(self.points[f.corners[0] as usize]))
            })
            .collect()
    }

    /// Hides the faces that lie completely inside the convex body bounded by `planes`.
    pub fn bury(&mut self, planes: &[(Vec3, f32)]) {
        let points = &self.points;
        for face in &mut self.faces {
            if planes.iter().all(|(n, d)| {
                face.corners
                    .iter()
                    .all(|&c| n.dot(points[c as usize]) < d - 0.02)
            }) {
                face.tag = Tag::Hidden;
            }
        }
    }

    pub fn shift(&mut self, offset: Vec3) {
        self.points.iter_mut().for_each(|p| *p += offset);
    }

    pub fn transform(&mut self, m: Mat4) {
        self.points
            .iter_mut()
            .for_each(|p| *p = m.transform_point3(*p));
    }

    pub fn jitter(&mut self, amount: Vec3, r: &mut Rng) {
        for p in &mut self.points {
            *p += Vec3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0)) * amount;
        }
    }

    pub fn center(&self) -> Vec3 {
        self.points.iter().sum::<Vec3>() / self.points.len().max(1) as f32
    }

    pub fn is_empty(&self) -> bool {
        self.faces.len() < 4
    }

    fn normal(&self, face: &Face) -> Vec3 {
        let mut n = Vec3::ZERO;
        let origin = self.points[face.corners[0] as usize];
        let k = face.corners.len();
        for i in 0..k {
            let (a, b) = (
                self.points[face.corners[i] as usize],
                self.points[face.corners[(i + 1) % k] as usize],
            );
            n += (a - origin).cross(b - origin);
        }
        n.normalize_or_zero()
    }

    /// Keeps the half space `normal . p <= offset`; the exposed section becomes a [`Tag::Cut`] face.
    pub fn clip(&mut self, normal: Vec3, offset: f32) {
        self.clip_tagged(normal, offset, Tag::Cut);
    }

    pub fn clip_tagged(&mut self, normal: Vec3, offset: f32, tag: Tag) {
        let side: Vec<f32> = self
            .points
            .iter()
            .map(|p| {
                let d = normal.dot(*p) - offset;
                if d.abs() < 1e-4 { -1e-4 } else { d }
            })
            .collect();
        if side.iter().all(|d| *d < 0.0) {
            return;
        }
        if side.iter().all(|d| *d > 0.0) {
            *self = Self::default();
            return;
        }
        let mut points = Vec::with_capacity(self.points.len() + 8);
        let mut kept = vec![u16::MAX; self.points.len()];
        for (i, p) in self.points.iter().enumerate() {
            if side[i] < 0.0 {
                kept[i] = points.len() as u16;
                points.push(*p);
            }
        }
        let mut crossings: Vec<(u16, u16, u16)> = Vec::new();
        let mut cross = |a: u16, b: u16, points: &mut Vec<Vec3>| {
            let key = (a.min(b), a.max(b));
            if let Some(c) = crossings.iter().find(|c| (c.0, c.1) == key) {
                return c.2;
            }
            let (pa, pb) = (self.points[key.0 as usize], self.points[key.1 as usize]);
            let (da, db) = (side[key.0 as usize], side[key.1 as usize]);
            points.push(pa + (pb - pa) * (da / (da - db)));
            let id = points.len() as u16 - 1;
            crossings.push((key.0, key.1, id));
            id
        };
        let mut faces = Vec::with_capacity(self.faces.len() + 1);
        let mut links: Vec<(u16, u16)> = Vec::new();
        for face in &self.faces {
            let k = face.corners.len();
            let mut corners = Vec::with_capacity(k + 2);
            let (mut leave, mut enter) = (None, None);
            for i in 0..k {
                let (a, b) = (face.corners[i], face.corners[(i + 1) % k]);
                let (inside_a, inside_b) = (side[a as usize] < 0.0, side[b as usize] < 0.0);
                if inside_a {
                    corners.push(kept[a as usize]);
                }
                if inside_a != inside_b {
                    let id = cross(a, b, &mut points);
                    corners.push(id);
                    if inside_a {
                        leave = Some(id);
                    } else {
                        enter = Some(id);
                    }
                }
            }
            if corners.len() >= 3 {
                faces.push(Face {
                    corners,
                    tag: face.tag,
                });
            }
            if let (Some(l), Some(e)) = (leave, enter) {
                links.push((e, l));
            }
        }
        // The cap walks the section against the direction of the clipped faces.
        if links.len() >= 3 {
            let start = links[0].0;
            let mut corners = vec![start];
            let mut current = links[0].1;
            while current != start && corners.len() <= links.len() {
                corners.push(current);
                match links.iter().find(|l| l.0 == current) {
                    Some(l) => current = l.1,
                    None => break,
                }
            }
            if corners.len() >= 3 {
                faces.push(Face { corners, tag });
            }
        }
        *self = Self { points, faces };
    }

    /// Cuts random corners off, as deep as `depth`.
    pub fn chip(&mut self, count: usize, depth: f32, r: &mut Rng) {
        for _ in 0..count {
            if self.is_empty() {
                return;
            }
            let c = self.center();
            let p = self.points[(r.unit() * self.points.len() as f32) as usize % self.points.len()];
            let n = ((p - c).normalize_or(Vec3::Y) + r.in_sphere() * 0.55).normalize_or(Vec3::Y);
            self.clip(n, n.dot(p) - depth * r.range(0.35, 1.0));
        }
    }

    /// Faceted boulder: a box cut by random planes. `half` is the approximate half extent.
    pub fn rock(half: Vec3, cuts: usize, r: &mut Rng) -> Self {
        let mut p = Self::cuboid(half);
        for f in &mut p.faces {
            f.tag = Tag::Skin;
        }
        for _ in 0..cuts {
            let d = r.in_sphere().normalize_or(Vec3::Y);
            // Support distance of the ellipsoid along the direction, pulled in a little.
            let support = (d * half).length();
            p.clip_tagged(d, support * r.range(0.72, 1.05), Tag::Skin);
        }
        p
    }

    /// Emits the piece through `xf`.
    pub fn emit(&self, mesh: &mut Mesh, xf: Mat4, skin: &Skin) {
        self.emit_faces(mesh, xf, skin, &mut |m, _, _, ids| m.fan(ids));
    }

    /// Fill the inset faces separately from their bevels. The callback gets the
    /// local normal and an outward loop of world vertices. Keep the boundary
    /// edges intact so the adjoining bevels still match the tessellated surface.
    pub fn emit_faces(
        &self,
        mesh: &mut Mesh,
        xf: Mat4,
        skin: &Skin,
        fill: &mut dyn FnMut(&mut Mesh, Tag, Vec3, &[u32]),
    ) {
        if self.is_empty() {
            return;
        }
        let normal_matrix = glam::Mat3::from_mat4(xf).inverse().transpose();
        let mirrored = xf.determinant() < 0.0;
        let normals: Vec<Vec3> = self.faces.iter().map(|f| self.normal(f)).collect();
        // Inset copies of every corner, per face.
        let mut inset: Vec<Vec<Vec3>> = Vec::with_capacity(self.faces.len());
        for face in &self.faces {
            let k = face.corners.len();
            let p = |i: usize| self.points[face.corners[i % k] as usize];
            // Slivers left by a cut are too narrow for the full bevel.
            let n = self.normal(face);
            let width = (0..k)
                .map(|i| {
                    let side = n.cross(p(i + 1) - p(i)).normalize_or_zero();
                    (0..k).map(|j| side.dot(p(j) - p(i))).fold(0.0, f32::max)
                })
                .fold(f32::MAX, f32::min);
            let bevel = skin.bevel.min(width * 0.4);
            inset.push(
                (0..k)
                    .map(|i| {
                        let (prev, here, next) = (p(i + k - 1), p(i), p(i + 1));
                        let (d1, d2) = (here - prev, next - here);
                        let (l1, l2) = (d1.length(), d2.length());
                        let (d1, d2) = (d1.normalize_or_zero(), d2.normalize_or_zero());
                        let sin = d1.cross(d2).length().max(0.35);
                        let b = bevel.min(l1 * 0.32).min(l2 * 0.32);
                        // A weathered rim may have a shallow concave bend. Keep
                        // its bevel on the interior side of the edge, even where
                        // the tangents are collinear or change curvature.
                        if skin.skirt != Vec3::ZERO
                            && (d1.dot(d2) > 0.5 || d1.cross(d2).dot(n) < 0.0)
                        {
                            here + n.cross(d1 + d2).normalize_or_zero() * b
                        } else {
                            here + (d2 - d1) * (b / sin)
                        }
                    })
                    .collect(),
            );
        }
        let uv = |p: Vec3, n: Vec3| {
            let a = n.abs();
            let uv = if a.y >= a.x && a.y >= a.z {
                Vec2::new(p.x, p.z)
            } else if a.x >= a.z {
                Vec2::new(-p.z * n.x.signum(), -p.y)
            } else {
                Vec2::new(p.x * n.z.signum(), -p.y)
            };
            uv + skin.uv
        };
        let color = |tag: Tag, boost: f32| {
            let t = skin.tint * if tag == Tag::Cut { skin.cut } else { 1.0 } * boost;
            [t.x, t.y, t.z, skin.ao]
        };
        let mut ids: Vec<Vec<u32>> = Vec::with_capacity(self.faces.len());
        let emit_loop = |mesh: &mut Mesh, loop_ids: &mut Vec<u32>| {
            if mirrored {
                loop_ids.reverse();
            }
            mesh.fan(loop_ids);
        };
        for (f, face) in self.faces.iter().enumerate() {
            if matches!(face.tag, Tag::Hidden | Tag::Joint) {
                ids.push(Vec::new());
                continue;
            }
            let n = (normal_matrix * normals[f]).normalize_or(Vec3::Y);
            let c = color(face.tag, 1.0);
            let list: Vec<u32> = inset[f]
                .iter()
                .map(|p| mesh.vertex(xf.transform_point3(*p), n, uv(*p, normals[f]), c))
                .collect();
            if mirrored {
                let reversed: Vec<_> = list.iter().copied().rev().collect();
                fill(mesh, face.tag, normals[f], &reversed);
            } else {
                fill(mesh, face.tag, normals[f], &list);
            }
            ids.push(list);
        }
        if skin.bevel <= 0.0 {
            return;
        }
        // Directed edge -> (face, position of its first corner).
        let mut edges: Vec<(u16, u16, usize, usize)> = Vec::with_capacity(self.faces.len() * 4);
        for (f, face) in self.faces.iter().enumerate() {
            let k = face.corners.len();
            for i in 0..k {
                edges.push((face.corners[i], face.corners[(i + 1) % k], f, i));
            }
        }
        let tag = |f: usize| self.faces[f].tag;
        // `key` is the visible face the bevel belongs to.
        let corner_vertex = |mesh: &mut Mesh, f: usize, i: usize, key: usize| {
            if skin.wear > 0.0 || tag(f) == Tag::Joint {
                let p = if tag(f) == Tag::Joint && skin.skirt != Vec3::ZERO {
                    self.points[self.faces[f].corners[i] as usize] + skin.skirt
                } else {
                    inset[f][i]
                };
                let n = (normal_matrix * normals[f]).normalize_or(Vec3::Y);
                mesh.vertex(
                    xf.transform_point3(p),
                    n,
                    uv(p, normals[key]),
                    color(self.faces[f].tag, 1.0 + skin.wear),
                )
            } else {
                ids[f][i]
            }
        };
        for &(a, b, f, i) in &edges {
            if a > b {
                continue;
            }
            let Some(&(_, _, g, j)) = edges.iter().find(|e| e.0 == b && e.1 == a) else {
                continue;
            };
            let key = match (tag(f), tag(g)) {
                (Tag::Hidden, _) | (_, Tag::Hidden) | (Tag::Joint, Tag::Joint) => continue,
                (Tag::Joint, _) => g,
                _ => f,
            };
            let (kf, kg) = (self.faces[f].corners.len(), self.faces[g].corners.len());
            let mut quad = vec![
                corner_vertex(mesh, f, (i + 1) % kf, key),
                corner_vertex(mesh, f, i, key),
                corner_vertex(mesh, g, (j + 1) % kg, key),
                corner_vertex(mesh, g, j, key),
            ];
            emit_loop(mesh, &mut quad);
        }
        for v in 0..self.points.len() as u16 {
            let outgoing: Vec<_> = edges.iter().filter(|e| e.0 == v).collect();
            // With two joint faces the bevel edges already converge. With one
            // joint and two solid faces (e.g. a chip), close the remaining wedge.
            let joints = outgoing.iter().filter(|e| tag(e.2) == Tag::Joint).count();
            if outgoing.len() < 3
                || outgoing.iter().any(|e| tag(e.2) == Tag::Hidden)
                || joints > 1
                || (joints == 1 && skin.skirt == Vec3::ZERO)
            {
                continue;
            }
            let mut ring = vec![(outgoing[0].2, outgoing[0].3)];
            let mut to = outgoing[0].1;
            while ring.len() < outgoing.len() {
                // The face across edge (v, to) enters the vertex from `to`.
                let Some(e) = edges.iter().find(|e| e.0 == to && e.1 == v) else {
                    break;
                };
                let k = self.faces[e.2].corners.len();
                let i = (e.3 + 1) % k;
                ring.push((e.2, i));
                to = self.faces[e.2].corners[(i + 1) % k];
            }
            if ring.len() == outgoing.len() {
                let key = ring.iter().find(|&&(f, _)| tag(f) != Tag::Joint).unwrap().0;
                let mut cap: Vec<u32> = ring
                    .iter()
                    .rev()
                    .map(|&(f, i)| corner_vertex(mesh, f, i, key))
                    .collect();
                emit_loop(mesh, &mut cap);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signed volume; positive when every triangle faces outwards.
    fn volume(mesh: &Mesh) -> f32 {
        mesh.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] =
                    [t[0], t[1], t[2]].map(|i| Vec3::from(mesh.vertices[i as usize].position));
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    /// Every directed edge must have its opposite (by position).
    fn is_closed(mesh: &Mesh) -> bool {
        let key = |i: u32| {
            mesh.vertices[i as usize]
                .position
                .map(|v| (v * 1e4).round() as i64)
        };
        let mut edges = std::collections::HashMap::new();
        for t in mesh.indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
                if a != b {
                    *edges.entry((a, b)).or_insert(0) += 1;
                    *edges.entry((b, a)).or_insert(0) -= 1;
                }
            }
        }
        edges.values().all(|v| *v == 0)
    }

    #[test]
    fn bevelled_box_is_closed_and_outward() {
        for wear in [0.0, 0.1] {
            let mut mesh = Mesh::default();
            Poly::cuboid(Vec3::new(1.0, 0.5, 2.0)).emit(
                &mut mesh,
                Mat4::IDENTITY,
                &Skin {
                    wear,
                    ..Skin::default()
                },
            );
            assert_eq!(mesh.indices.len() / 3, 44);
            assert!(is_closed(&mesh));
            let v = volume(&mesh);
            assert!(v > 7.8 && v < 8.0, "{v}");
        }
    }

    #[test]
    fn joint_skirts_meet_at_the_bed() {
        // A flagstone surrounded by joints has no vertical side faces. Once
        // the bed is added, even the acute corners must have no open edges.
        let outline = [
            Vec2::new(-0.8, -0.4),
            Vec2::new(0.7, -0.5),
            Vec2::new(0.4, 0.3),
            Vec2::new(-0.5, 0.6),
        ];
        let mut mesh = Mesh::default();
        let bed = -0.055;
        Poly::prism(&outline, bed, 0.0)
            .open_bottom()
            .tag(&[2, 3, 4, 5], Tag::Joint)
            .emit(
                &mut mesh,
                Mat4::IDENTITY,
                &Skin {
                    skirt: Vec3::Y * bed,
                    ..Skin::default()
                },
            );
        mesh.flat_quad(outline.map(|p| Vec3::new(p.x, bed, p.y)), outline, [1.0; 4]);
        assert!(is_closed(&mesh));
        assert!(volume(&mesh) > 0.0);
    }

    #[test]
    fn mirrored_transforms_keep_the_winding() {
        let mut mesh = Mesh::default();
        let m = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        Poly::cuboid(Vec3::ONE).emit(&mut mesh, m, &Skin::default());
        assert!(volume(&mesh) > 7.5);
    }

    #[test]
    fn random_cuts_stay_closed() {
        let mut r = Rng::new(3);
        for _ in 0..200 {
            let mut p = Poly::rock(Vec3::new(1.0, 1.4, 0.8), 9, &mut r);
            p.chip(2, 0.3, &mut r);
            let mut mesh = Mesh::default();
            p.emit(&mut mesh, Mat4::IDENTITY, &Skin::default());
            assert!(is_closed(&mesh));
            assert!(volume(&mesh) > 0.5);
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| Vec3::from(v.position).is_finite())
            );
        }
    }

    #[test]
    fn prism_faces_up() {
        let outline = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        let mut mesh = Mesh::default();
        Poly::prism(&outline, 0.0, 1.0).emit(&mut mesh, Mat4::IDENTITY, &Skin::default());
        assert!(is_closed(&mesh) && volume(&mesh) > 0.9);
    }
}
