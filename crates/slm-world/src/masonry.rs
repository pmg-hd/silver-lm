//! Limestone architecture: faced walls, arches, columns, paving and broken platforms.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::math::{Rng, smoothstep};

use crate::kit::noise::{fbm2, noise2};
use crate::kit::poly::{NX, NY, NZ, PX, PY};
use crate::kit::{
    Canvas, Mat, Mesh, Moulding, Poly, RowUv, Skin, Tag, arc_path, at, lathe, moulding, sweep,
};

/// Colour of one stone: warm cream with a few cool and a few ochre pieces.
pub fn stone_tint(r: &mut Rng) -> Vec3 {
    let pick = r.unit();
    let base = if pick < 0.55 {
        Vec3::new(1.0, 0.965, 0.905)
    } else if pick < 0.80 {
        Vec3::new(0.945, 0.945, 0.935)
    } else if pick < 0.92 {
        Vec3::new(0.88, 0.905, 0.935)
    } else {
        Vec3::new(1.0, 0.90, 0.78)
    };
    base * r.range(0.86, 1.04)
}

fn rgba(c: Vec3) -> [f32; 4] {
    [c.x, c.y, c.z, 1.0]
}

/// Dress the exposed face of a block without consuming any of the stream used
/// to lay the next course. Only the inset face moves; joints keep their footprint.
fn weathered_stone(
    mesh: &mut Mesh,
    piece: &mut Poly,
    frame: Mat4,
    mut skin: Skin,
    face: Vec3,
    seed: u64,
) {
    let mut r = Rng::new(seed ^ 0x853a_6197_9ced);
    let floor = face == Vec3::Y;
    skin.bevel *= r.range(0.65, 1.55);
    if floor {
        // Random fractures can start underneath a slab. Keep their footprint,
        // but carry it down to the bed instead of extending an undercut past it.
        for side in &mut piece.faces {
            if side.tag == Tag::Cut {
                side.tag = Tag::Joint;
            }
        }
    }

    // A grazing blow at a front corner removes a long sliver, often just a
    // few centimetres deep. Unlike a random chip this cannot hit the buried side.
    if r.unit() < 0.32 {
        let mut slope = || r.range(0.10, 0.42) * if r.unit() < 0.5 { -1.0 } else { 1.0 };
        let n = (face + Vec3::X * slope() + face.cross(Vec3::X) * slope()).normalize();
        let support = piece
            .points
            .iter()
            .map(|p| n.dot(*p))
            .fold(f32::NEG_INFINITY, f32::max);
        let loss = if floor {
            r.range(0.014, 0.032)
        } else {
            r.range(0.024, 0.058)
        };
        piece.clip_tagged(n, support - loss, if floor { Tag::Joint } else { Tag::Cut });
    }
    if r.unit() < if floor { 0.62 } else { 0.22 } {
        erode_edge(piece, face, &mut r);
    }

    piece.emit_faces(mesh, frame, &skin, &mut |mesh, tag, local, ids| {
        if tag != Tag::Skin || local.dot(face) < 0.995 || ids.len() < 3 {
            mesh.fan(ids);
            return;
        }
        let normal = Vec3::from(mesh.vertices[ids[0] as usize].normal);
        let mut center = Vec3::ZERO;
        let mut uv = Vec2::ZERO;
        for &id in ids {
            let v = &mut mesh.vertices[id as usize];
            let lift = if floor {
                r.range(0.0, 0.006)
            } else {
                r.range(-0.014, 0.0)
            };
            let p = Vec3::from(v.position) + normal * lift;
            v.position = p.into();
            center += p;
            uv += Vec2::from(v.uv);
        }
        if let Ok(corners) = ids.try_into()
            && r.unit() < 0.26
            && fissure(mesh, corners, normal, floor, &mut r)
        {
            return;
        }
        // A shallow dish or crown breaks up the flat reflection. Share the
        // rim with the bevel, and soften the transition across the broad facets.
        let center = center / ids.len() as f32
            + normal
                * if floor {
                    r.range(-0.004, 0.003)
                } else {
                    r.range(-0.014, 0.0)
                };
        let color = mesh.vertices[ids[0] as usize].color;
        let hub = mesh.vertex(center, normal, uv / ids.len() as f32, color);
        for i in 0..ids.len() {
            let (a, b) = (ids[i], ids[(i + 1) % ids.len()]);
            let p = Vec3::from(mesh.vertices[a as usize].position);
            let q = Vec3::from(mesh.vertices[b as usize].position);
            let n = (p - center).cross(q - center).normalize_or(normal);
            for id in [a, b] {
                let v = &mut mesh.vertices[id as usize];
                v.normal = (Vec3::from(v.normal) + n).normalize_or(normal).into();
            }
            mesh.triangle(hub, a, b);
        }
    });
}

/// Take a shallow scallop out of one long arris. The two faces share every
/// new vertex so the bevel and the skirt follow the same chipped silhouette.
fn erode_edge(piece: &mut Poly, normal: Vec3, r: &mut Rng) {
    let Some(front) = piece.faces.iter().position(|f| {
        f.tag == Tag::Skin && f.corners.len() >= 4 && {
            let [a, b, c] = [0, 1, 2].map(|i| piece.points[f.corners[i] as usize]);
            (b - a).cross(c - a).dot(normal) > 0.03
        }
    }) else {
        return;
    };
    let rim = &piece.faces[front].corners;
    let start = r.next_u64() as usize % rim.len();
    let center = rim.iter().map(|&i| piece.points[i as usize]).sum::<Vec3>() / rim.len() as f32;
    for k in 0..rim.len() {
        let i = (k + start) % rim.len();
        let a = rim[i];
        let b = rim[(i + 1) % rim.len()];
        let p = piece.points[a as usize];
        let q = piece.points[b as usize];
        let inward = normal.cross(q - p).normalize_or_zero();
        if p.distance(q) < 0.52 || inward.dot(center - p) < 0.15 {
            continue;
        }
        let Some((side, j)) = piece
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| f.tag == Tag::Joint)
            .find_map(|(side, f)| {
                let ids = &f.corners;
                (0..ids.len())
                    .find(|&j| ids[j] == b && ids[(j + 1) % ids.len()] == a)
                    .map(|j| (side, j))
            })
        else {
            continue;
        };
        let t = r.range(0.28, 0.72);
        let bite = r.range(0.012, 0.052);
        let points = [
            p.lerp(q, t - r.range(0.12, 0.23)),
            p.lerp(q, t) + inward * bite - normal * r.range(0.002, 0.010),
            p.lerp(q, t + r.range(0.12, 0.23)),
        ];
        let index = piece.points.len() as u16;
        piece.points.extend(points);
        piece.faces[front]
            .corners
            .splice(i + 1..i + 1, index..index + 3);
        piece.faces[side]
            .corners
            .splice(j + 1..j + 1, (index..index + 3).rev());
        break;
    }
}

/// A tapering fault starts at one corner and dies out inside the stone. Each
/// station has two lips and a lower vertex. Use the original UV plane right
/// through the cut, with separate normals on its sloping facets.
fn fissure(mesh: &mut Mesh, mut corners: [u32; 4], normal: Vec3, floor: bool, r: &mut Rng) -> bool {
    corners.rotate_left((r.next_u64() & 3) as usize);
    let p = corners.map(|id| Vec3::from(mesh.vertices[id as usize].position));
    let uv = corners.map(|id| Vec2::from(mesh.vertices[id as usize].uv));
    let size = (0..4)
        .map(|i| p[i].distance(p[(i + 1) % 4]))
        .fold(f32::MAX, f32::min);
    if size < 0.32 {
        return false;
    }
    let span = p[3].distance(p[1]);
    let point = |along: f32, across: f32, drop: f32| {
        let offset = across / span;
        (
            p[0].lerp(p[2], along) + (p[3] - p[1]) * offset - normal * drop,
            uv[0].lerp(uv[2], along) + (uv[3] - uv[1]) * offset,
        )
    };
    let length = r.range(0.42, 0.90);
    let drift = r.range(-0.22, 0.22) * size;
    let depth = if floor {
        r.range(0.008, 0.014)
    } else {
        r.range(0.018, 0.035)
    };
    let width = r.range(0.009, 0.024);
    let mut nodes: Vec<_> = p.into_iter().zip(uv).collect();
    let mut faces = Vec::with_capacity(22);
    let mut last = [0; 3];
    for k in 1..=4 {
        let start = nodes.len();
        let next = if k == 4 {
            nodes.push(point(length, drift, 0.0));
            [start; 3]
        } else {
            let t = (k as f32 + r.range(-0.20, 0.20)) / 4.0;
            let bend = drift * t + size * r.range(-0.095, 0.095);
            let w = width * (1.2 - t) * r.range(0.60, 1.65);
            nodes.push(point(t * length, bend - w, 0.0));
            nodes.push(point(t * length, bend, depth * (1.0 - 0.45 * t)));
            nodes.push(point(t * length, bend + w * r.range(0.6, 1.4), 0.0));
            [start, start + 1, start + 2]
        };
        faces.push([1, next[0], last[0]]);
        faces.push([3, last[2], next[2]]);
        for side in 0..2 {
            if k < 4 {
                faces.push([last[side], next[side], next[side + 1]]);
            }
            if k > 1 {
                faces.push([last[side], next[side + 1], last[side + 1]]);
            }
        }
        last = next;
    }
    faces.extend([[1, 2, last[0]], [2, 3, last[0]]]);
    // Reject an overhang on a skewed or already split slab before emitting
    // anything. The ordinary face still closes the entire boundary in that case.
    let winding = |[a, b, c]: [usize; 3]| (nodes[b].0 - nodes[a].0).cross(nodes[c].0 - nodes[a].0);
    if faces.iter().any(|&f| winding(f).dot(normal) < 1e-6) {
        return false;
    }
    let color = mesh.vertices[corners[0] as usize].color;
    for face in faces {
        let n = winding(face).normalize();
        let [a, b, c] = face.map(|i| mesh.vertex(nodes[i].0, n, nodes[i].1, color));
        mesh.triangle(a, b, c);
    }
    true
}

/// Semicircular opening in the plane of a [`Facing`].
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    /// Springing centre.
    pub center: Vec2,
    pub radius: f32,
    /// Lowest point of the opening.
    pub bottom: f32,
}

impl Opening {
    fn contains(&self, p: Vec2) -> bool {
        let d = p - self.center;
        p.y > self.bottom
            && if d.y > 0.0 {
                d.length() < self.radius
            } else {
                d.x.abs() < self.radius
            }
    }

    /// Cut a stone against the tangent at its centre. Below the spring the same
    /// construction gives a vertical jamb. The cut beds slightly into the ring.
    fn trim(&self, poly: &mut Poly, center: Vec2, reach: f32) -> bool {
        let mut d = center - self.center;
        d.y = d.y.max(0.0);
        if center.y <= self.bottom || d.length() >= self.radius + reach || d == Vec2::ZERO {
            return false;
        }
        let n = -d.normalize();
        poly.clip(n.extend(0.0), n.dot(self.center) - self.radius + 0.05);
        true
    }
}

/// One side of a wall laid in real blocks. `frame`: +X right, +Y up, +Z outwards, origin at the
/// lower left corner of the finished face. Nothing sticks out in front of `z = 0`.
pub struct Facing<'a> {
    pub frame: Mat4,
    pub size: Vec2,
    pub course: f32,
    pub block: (f32, f32),
    pub depth: f32,
    /// Random setback of individual blocks.
    pub relief: f32,
    pub missing: f32,
    /// Lowest and highest masonry at a given x (broken edges).
    pub span: &'a dyn Fn(f32) -> (f32, f32),
    pub openings: &'a [Opening],
    pub tint: Vec3,
    /// Emit block ends and tops, for free-standing silhouettes.
    pub thick: bool,
}

impl Facing<'_> {
    pub fn build(&self, canvas: &mut Canvas, r: &mut Rng) {
        let rows = (self.size.y / self.course).round().max(1.0) as usize;
        let course = self.size.y / rows as f32;
        let mesh = canvas.on(Mat::Stone);
        let mut shift = r.unit();
        for row in 0..rows {
            let y0 = row as f32 * course;
            let mean = (self.block.0 + self.block.1) * 0.5;
            shift = (shift + 0.5 + r.range(-0.12, 0.12)).fract();
            let mut x0 = -mean * shift;
            let mut filled: Option<(f32, f32)> = None;
            while x0 < self.size.x - 0.02 {
                let mut x1 = x0 + r.range(self.block.0, self.block.1);
                if self.size.x - x1 < self.block.0 * 0.45 {
                    x1 = self.size.x;
                }
                let (a, b) = (x0.max(0.0), x1.min(self.size.x));
                x0 = x1;
                if b - a < 0.06 {
                    continue;
                }
                let center = Vec2::new((a + b) * 0.5, y0 + course * 0.5);
                let (lowest, limit) = (self.span)(center.x);
                if center.y > limit || center.y < lowest {
                    continue;
                }
                let gap = 0.008;
                let size = Vec2::new(b - a, course);
                let reach = size.length() * 0.5;
                if let Some(o) = self.openings.iter().find(|o| o.contains(center)) {
                    // A centre inside the opening can still leave a substantial
                    // spandrel outside it. Recover that piece without advancing the
                    // wall's random stream or moving any of the surrounding blocks.
                    let mut d = center - o.center;
                    d.y = d.y.max(0.0);
                    if d.length() + reach > o.radius {
                        let mut piece = Poly::span(
                            Vec3::new(a + gap, y0 + gap, -self.depth),
                            Vec3::new(b - gap, y0 + course - gap, -self.relief * 0.45),
                        )
                        .hide(&[NZ]);
                        if o.trim(&mut piece, center, reach) {
                            self.cut_bed(mesh, center, size);
                            piece.emit(mesh, self.frame, &Skin::tinted(self.tint * 0.95, 0.018));
                        }
                    }
                    continue;
                }
                if r.unit() < self.missing {
                    continue;
                }
                let set_back = r.unit() * r.unit() * self.relief;
                let mut poly = Poly::span(
                    Vec3::new(a + gap, y0 + gap, -self.depth),
                    Vec3::new(b - gap, y0 + course - gap, -set_back),
                );
                let at_top = center.y + course > limit;
                let exposed = self.thick || at_top || center.y - course < lowest;
                poly = poly.hide(&[NZ]);
                let mut skirt = 0.0;
                if !exposed {
                    // Deep in the wall nothing but the rounded edges can be seen.
                    let jamb = |x: f32| {
                        self.openings.iter().any(|o| {
                            center.y < o.center.y
                                && ((x - o.center.x).abs() - o.radius).abs() < b - a
                        })
                    };
                    let open = [
                        b > self.size.x - 0.01 || jamb(b),
                        a < 0.01 || jamb(a),
                        false,
                        false,
                    ];
                    for (face, _) in [PX, NX, PY, NY].into_iter().zip(open).filter(|f| !f.1) {
                        poly = poly.tag(&[face], Tag::Joint);
                    }
                    skirt = if set_back < self.relief * 0.15 {
                        self.relief * 0.6
                    } else {
                        0.0
                    };
                }
                poly.jitter(Vec3::new(0.006, 0.006, 0.0), r);
                let mut whole = true;
                for o in self.openings {
                    whole &= !o.trim(&mut poly, center, reach);
                }
                if whole {
                    match &mut filled {
                        Some((_, end)) if (*end - a).abs() < 1e-3 => *end = b,
                        _ => {
                            self.mortar(mesh, filled.replace((a, b)), y0, y0 + course);
                        }
                    }
                } else {
                    self.cut_bed(mesh, center, size);
                }
                let wear = if at_top { 0.75 } else { 0.16 };
                if r.unit() < wear {
                    poly.chip(1 + at_top as usize, r.range(0.05, 0.16), r);
                }
                let low = 1.0 - 0.10 * smoothstep(1.2, 0.0, y0);
                let skin = Skin {
                    skirt: Vec3::NEG_Z * (0.022 + skirt),
                    ..Skin::tinted(self.tint * stone_tint(r) * low, 0.022)
                }
                .shuffled(r);
                // High, distant pier courses and the traversal glyphs retain
                // their simple surfaces. Give the close wall masonry more relief.
                if !self.thick && self.course <= 0.60 && self.relief <= 0.05 && b - a > 0.32 {
                    weathered_stone(mesh, &mut poly, self.frame, skin, Vec3::Z, r.0);
                } else {
                    poly.emit(mesh, self.frame, &skin);
                }
            }
            self.mortar(mesh, filled, y0, y0 + course);
        }
    }

    /// Continue the bed right up to the arch, including the horizontal joints
    /// over the clipped stones. Use the same plane as the straight courses.
    fn cut_bed(&self, mesh: &mut Mesh, center: Vec2, size: Vec2) {
        let half = size * 0.5;
        let mut bed = Poly::span(
            (center - half).extend(-self.depth),
            (center + half).extend(-0.05 - self.relief),
        )
        .hide(&[NZ, NY, PY, NX, PX]);
        for o in self.openings {
            o.trim(&mut bed, center, half.length());
        }
        bed.emit(
            mesh,
            self.frame,
            &Skin::tinted(Vec3::new(0.42, 0.40, 0.36), 0.0),
        );
    }

    /// Dark filling behind the joints of a run of blocks, so no daylight leaks between the stones.
    fn mortar(&self, mesh: &mut Mesh, run: Option<(f32, f32)>, y0: f32, y1: f32) {
        let Some((x0, x1)) = run else { return };
        let (min, max) = (Vec2::new(x0, y0), Vec2::new(x1, y1));
        let deep = 0.05 + self.relief;
        let corners = |z: f32| {
            [
                (min.x, min.y),
                (max.x, min.y),
                (max.x, max.y),
                (min.x, max.y),
            ]
            .map(|(x, y)| self.frame.transform_point3(Vec3::new(x, y, z)))
        };
        let uv = [
            Vec2::new(min.x, -min.y),
            Vec2::new(max.x, -min.y),
            Vec2::new(max.x, -max.y),
            Vec2::new(min.x, -max.y),
        ];
        mesh.flat_quad(
            corners(-deep.min(self.depth - 0.02)),
            uv,
            [0.42, 0.40, 0.36, 0.7],
        );
    }
}

/// Arch ring made of voussoirs. `frame`: +X right, +Y up, +Z outwards, origin at the springing
/// centre. Angles run from 0 (right) to PI (left).
pub struct Arch {
    pub frame: Mat4,
    pub radius: f32,
    pub ring: f32,
    /// Back and front of the ring.
    pub z: (f32, f32),
    pub from: f32,
    pub to: f32,
    pub stones: usize,
    /// Carved band on the front (and back) face.
    pub carved: Option<u32>,
}

impl Arch {
    pub fn full(frame: Mat4, radius: f32, ring: f32, z: (f32, f32)) -> Self {
        let stones = ((PI * (radius + ring * 0.5)) / 0.62).round() as usize | 1;
        Self {
            frame,
            radius,
            ring,
            z,
            from: 0.0,
            to: PI,
            stones,
            carved: None,
        }
    }

    pub fn carved(mut self, row: u32) -> Self {
        self.carved = Some(row);
        self
    }

    /// Keeps only the voussoirs between two angles; the end stones stay ragged.
    pub fn broken(mut self, from: f32, to: f32) -> Self {
        let share = ((to - from) / PI * self.stones as f32).round().max(1.0) as usize;
        (self.from, self.to, self.stones) = (from, to, share);
        self
    }

    pub fn build(&self, canvas: &mut Canvas, r: &mut Rng) {
        let step = (self.to - self.from) / self.stones as f32;
        let point = |a: f32, radius: f32, z: f32| Vec3::new(a.cos() * radius, a.sin() * radius, z);
        for i in 0..self.stones {
            let (a0, a1) = (
                self.from + i as f32 * step + 0.0015,
                self.from + (i + 1) as f32 * step - 0.0015,
            );
            let key = (a0 + a1) * 0.5 - FRAC_PI_2;
            let grow = if key.abs() < step * 0.5 {
                0.10
            } else {
                r.range(0.0, 0.03)
            };
            let (r0, r1) = (
                self.radius - r.range(0.0, 0.012),
                self.radius + self.ring + grow,
            );
            let z1 = self.z.1 - r.range(0.0, 0.02);
            // Corner bits: 1 = +X, 2 = +Y, 4 = +Z of a stone seen with its outside up.
            let corners = std::array::from_fn(|c| {
                point(
                    if c & 1 > 0 { a0 } else { a1 },
                    if c & 2 > 0 { r1 } else { r0 },
                    if c & 4 > 0 { z1 } else { self.z.0 },
                )
            });
            let mut poly = Poly::hexahedron(corners);
            if i == 0 && self.from > 0.05 || i + 1 == self.stones && self.to < PI - 0.05 {
                poly.chip(3, 0.22, r);
            } else if r.unit() < 0.2 {
                poly.chip(1, 0.10, r);
            }
            poly.emit(
                canvas.on(Mat::Stone),
                self.frame,
                &Skin::tinted(stone_tint(r), 0.022).shuffled(r),
            );
        }
        if let Some(row) = self.carved {
            for (front, z) in [(true, self.z.1 + 0.012), (false, self.z.0 - 0.012)] {
                let mesh = canvas.on(Mat::Trim);
                let (r0, r1) = (
                    self.radius + self.ring * 0.14,
                    self.radius + self.ring * 0.86,
                );
                let steps = self.stones * 2;
                let (from, to) = (self.from + 0.02, self.to - 0.02);
                let n = self
                    .frame
                    .transform_vector3(if front { Vec3::Z } else { Vec3::NEG_Z });
                let mut previous: Option<[u32; 2]> = None;
                for k in 0..=steps {
                    let a = from + (to - from) * k as f32 / steps as f32;
                    let u = -a * (r0 + r1) * 0.5;
                    let pair = [r0, r1].map(|radius| {
                        let t = if radius == r0 { 0.0 } else { 1.0 };
                        mesh.vertex(
                            self.frame.transform_point3(point(a, radius, z)),
                            n,
                            Vec2::new(u, RowUv::Frieze(row).v(t, 0.0)),
                            [1.0; 4],
                        )
                    });
                    if let Some(p) = previous {
                        // Angles grow towards the left when seen from the front.
                        if front {
                            mesh.quad(pair[0], p[0], p[1], pair[1]);
                        } else {
                            mesh.quad(p[0], pair[0], pair[1], p[1]);
                        }
                    }
                    previous = Some(pair);
                }
                // Two rolled archivolts frame the carved strip. Use the same angular
                // samples as the strip so the inner edge never cuts across the carving.
                for radius in [r0, r1] {
                    let path: Vec<_> = (0..=steps)
                        .map(|i| {
                            let a = from + (to - from) * i as f32 / steps as f32;
                            (
                                self.frame.transform_point3(point(a, radius, z)),
                                self.frame.transform_vector3(point(a, 1.0, 0.0)),
                            )
                        })
                        .collect();
                    let roll = [(0.11, -0.10), (0.06, 0.10), (-0.04, 0.10), (-0.10, -0.10)]
                        .map(|(x, y)| Vec2::new(x, y) * self.ring);
                    moulding(
                        canvas.on(Mat::Stone),
                        &Moulding {
                            path: &path,
                            profile: &roll,
                            up: n,
                            uv: RowUv::World,
                            color: [1.0, 0.965, 0.90, 1.0],
                            caps: self.from > 0.0 || self.to < PI,
                        },
                    );
                }
                if self.from < FRAC_PI_2 - step && self.to > FRAC_PI_2 + step {
                    let key = self.frame
                        * at(Vec3::new(0.0, self.radius, z))
                        * Mat4::from_rotation_y(if front { 0.0 } else { PI });
                    let h = self.ring;
                    let corners = std::array::from_fn(|i| {
                        let (w, y) = if i & 2 == 0 {
                            (0.37, -0.11)
                        } else {
                            (0.64, 1.21)
                        };
                        Vec3::new(
                            if i & 1 == 0 { -w } else { w },
                            y,
                            if i & 4 == 0 { -0.18 } else { 0.25 },
                        ) * h
                    });
                    Poly::hexahedron(corners).emit(
                        canvas.on(Mat::Stone),
                        key,
                        &Skin::tinted(Vec3::new(1.0, 0.97, 0.91), h * 0.06),
                    );
                    rosette(canvas, key * at(Vec3::new(0.0, 0.55, 0.25) * h), h * 0.41);
                }
            }
        }
    }
}

/// Eight lobes carved around a round boss. The outer edge is bedded into the stone at Z=0.
pub(crate) fn rosette(canvas: &mut Canvas, frame: Mat4, radius: f32) {
    // One ridge and one valley per petal; the round centre closes in a fan.
    let profile = [(1.0, -0.06), (0.79, 0.24), (0.33, 0.12), (0.0, 0.40)]
        .map(|(r, h)| Vec2::new(r, h) * radius);
    lathe(
        canvas.on(Mat::Stone),
        frame * Mat4::from_rotation_x(FRAC_PI_2),
        &profile,
        16,
        RowUv::World,
        |angle, height| {
            if height < 0.0 || height > radius * 0.20 {
                0.83 + 0.17 * (8.0 * angle).cos()
            } else {
                1.0
            }
        },
        |_| [0.96, 0.85, 0.68, 1.0],
    );
}

/// Straight moulding split in blocks with hairline joints, some of them missing or chipped away.
#[allow(clippy::too_many_arguments)]
pub fn cornice(
    canvas: &mut Canvas,
    from: Vec3,
    to: Vec3,
    out: Vec3,
    profile: &[Vec2],
    mat: (Mat, RowUv),
    missing: f32,
    r: &mut Rng,
) {
    let length = from.distance(to);
    let count = (length / 1.3).round().max(1.0) as usize;
    for i in 0..count {
        if r.unit() < missing {
            continue;
        }
        let along = |t: f32| from.lerp(to, t / count as f32);
        let gap = 0.006 * count as f32 / length;
        let path = [
            (along(i as f32 + gap), out),
            (along((i + 1) as f32 - gap), out),
        ];
        let drop = Vec3::Y * -r.range(0.0, 0.012);
        let path = path.map(|(p, o)| (p + drop, o));
        let color = rgba(stone_tint(r) * 1.02);
        moulding(
            canvas.on(mat.0),
            &Moulding {
                path: &path,
                profile,
                up: Vec3::Y,
                uv: mat.1,
                color,
                caps: true,
            },
        );
    }
}

/// Crown moulding: fillet, cove and projecting drip.
pub fn crown_profile(height: f32, reach: f32) -> Vec<Vec2> {
    [
        (-0.05, 0.0),
        (0.10, 0.0),
        (0.10, 0.16),
        (0.24, 0.22),
        (0.42, 0.34),
        (0.55, 0.52),
        (0.88, 0.56),
        (1.0, 0.60),
        (1.0, 0.92),
        (0.90, 1.0),
        (-0.05, 1.0),
    ]
    .map(|(x, y): (f32, f32)| Vec2::new(x * reach, y * height))
    .to_vec()
}

#[derive(Clone, Copy, Debug)]
pub struct ColumnSpec {
    pub radius: f32,
    pub height: f32,
    /// A whole column ends in a capital; a broken one in a jagged fracture.
    pub whole: bool,
    pub band: u32,
    /// Never seen from closer than ten metres.
    pub remote: bool,
}

/// Fluted column that stays inside its collision cylinder up to the height of a jump; only the
/// capital reaches further out.
pub fn column(canvas: &mut Canvas, base: Vec3, spec: ColumnSpec, r: &mut Rng) {
    let ColumnSpec {
        radius,
        height,
        whole,
        band,
        remote,
    } = spec;
    let around = if remote { 10 } else { 24 };
    let xf = at(base) * Mat4::from_rotation_y(r.range(0.0, TAU));
    let tint = stone_tint(r) * 1.02;
    let color = move |p: Vec3| rgba(tint * (0.88 + 0.12 * smoothstep(0.0, 1.2, p.y - base.y)));

    // Octagonal plinth and torus base.
    let plinth = (height * 0.05).clamp(0.16, 0.34);
    let octagon: Vec<Vec2> = (0..8)
        .map(|i| Vec2::from_angle((i as f32 + 0.5) * TAU / 8.0) * radius * 1.03)
        .collect();
    let mut p = Poly::prism(&octagon, 0.0, plinth).open_bottom();
    p.chip(1, 0.08, r);
    p.emit(
        canvas.on(Mat::Stone),
        xf,
        &Skin::tinted(stone_tint(r) * 0.94, 0.03).shuffled(r),
    );
    let s = radius * 0.82;
    let y0 = plinth;
    let torus = radius * 0.16;
    let arcs = if remote { 3 } else { 5 };
    let mut profile: Vec<Vec2> = (0..=arcs)
        .map(|i| {
            let a = -FRAC_PI_2 + PI * i as f32 / arcs as f32;
            Vec2::new(
                radius * 0.90 + a.cos() * torus * 0.55,
                y0 + torus * (1.0 + a.sin()),
            )
        })
        .collect();
    let y1 = y0 + torus * 2.0;
    profile.extend([
        Vec2::new(s * 1.06, y1),
        Vec2::new(s * 1.04, y1 + torus * 0.7),
    ]);
    lathe(
        canvas.on(Mat::Stone),
        xf,
        &profile,
        around,
        RowUv::World,
        |_, _| 1.0,
        color,
    );

    // Knot-work collar above the base, like the concept art.
    let collar = (height * 0.075).clamp(0.22, 0.5);
    let y2 = y1 + torus * 0.7;
    let trim = [Vec2::new(s * 1.05, y2), Vec2::new(s * 1.05, y2 + collar)];
    lathe(
        canvas.on(Mat::Trim),
        xf,
        &trim,
        around,
        RowUv::Frieze(band),
        |_, _| 1.0,
        color,
    );
    let ring = [
        Vec2::new(s * 1.05, y2 + collar),
        Vec2::new(s * 1.08, y2 + collar + 0.02),
        Vec2::new(s * 1.08, y2 + collar + 0.06),
        Vec2::new(s, y2 + collar + 0.07),
    ];
    lathe(
        canvas.on(Mat::Stone),
        xf,
        &ring,
        around,
        RowUv::World,
        |_, _| 1.0,
        color,
    );

    let shaft0 = y2 + collar + 0.07;
    let cap = if whole { radius * 1.15 } else { 0.0 };
    let shaft1 = height - cap;
    if shaft1 <= shaft0 + 0.1 {
        return;
    }
    // Leave a narrow flat fillet between neighbouring scoops. The flutes die into the
    // round neck and foot, but continue right through the fracture on a ruined shaft.
    let segments = if remote { around } else { 72 };
    let runout = (s * 0.36).min((shaft1 - shaft0) * 0.2);
    let fluted = move |a: f32, y: f32| {
        if remote {
            return 1.0;
        }
        let w = (a * 12.0 / TAU).fract() * 2.0 - 1.0;
        let end = if whole {
            (shaft1 - y).min(y - shaft0)
        } else {
            y - shaft0
        };
        1.0 - 0.115 * (1.0 - (w * 1.6).powi(2)).max(0.0).sqrt() * smoothstep(0.0, runout, end)
    };
    // Entasis: slightly swollen at a third of the height, slimmer at the top.
    let swell = |t: f32| s * (1.0 - 0.13 * t * t + 0.035 * (t * PI).sin());
    let rows = ((shaft1 - shaft0) / if remote { 2.8 } else { 1.65 })
        .round()
        .max(1.0) as usize;
    let full = if whole { shaft1 } else { height + radius * 4.0 };
    let slant = Vec2::from_angle(r.range(0.0, TAU)) * r.range(0.35, 0.8);
    let seed = (r.next_u64() & 0xffff) as u32;
    let fracture = |a: f32| {
        let d = Vec2::new(a.sin(), a.cos());
        // Jagged top: a slanted plane plus steps; never above the collider.
        let step = noise2(d * 2.3, seed) * 0.35 + (noise2(d * 6.0, seed + 1) * 2.0).round() * 0.07;
        (d.dot(slant) * radius * 1.3 + step * radius * 1.4 - radius * 1.35).min(0.0)
    };
    let mesh = canvas.on(Mat::Stone);
    let first = mesh.vertices.len();
    let section = |y: f32| Vec2::new(swell((y - shaft0) / (full - shaft0)), y);
    let mut shaft = vec![section(shaft0)];
    if !remote {
        shaft.push(section(shaft0 + runout));
    }
    for i in 1..rows {
        let y = shaft0 + (shaft1 - shaft0) * i as f32 / rows as f32;
        if remote {
            shaft.push(section(y));
        } else {
            // Pair of dressed arrises where the drums meet. A steep V gives each edge
            // its own normal without an extra mesh or a painted line at the joint.
            let depth = (s * 0.05).min(0.026);
            shaft.extend([
                section(y - depth),
                section(y) - Vec2::X * depth,
                section(y + depth),
            ]);
        }
    }
    if !remote && whole {
        shaft.push(section(shaft1 - runout));
    }
    shaft.push(section(shaft1));
    lathe(mesh, xf, &shaft, segments, RowUv::World, fluted, color);
    if whole {
        capital(canvas, xf, (shaft1, height), swell(1.0), spec, r);
    } else {
        // Pull the last rings down to the fracture line and close it with a rough cap.
        let ring = segments + 1;
        let last = mesh.vertices.len() - ring;
        let inverse = xf.inverse();
        // The deepest notch fits into the stretch that gives way, or the wall would fold over.
        let span = ((shaft1 - shaft0) * 0.45).max((radius * 2.4).min(shaft1 - shaft0));
        for v in &mut mesh.vertices[first..] {
            let mut q = inverse.transform_point3(v.position.into());
            let drop =
                fracture(q.x.atan2(q.z)).max(-span * 0.8) * ((q.y - shaft1) / span + 1.0).max(0.0);
            q.y += drop;
            v.uv[1] -= drop;
            v.position = xf.transform_point3(q).into();
        }
        let rim: Vec<Vec3> = mesh.vertices[last..]
            .iter()
            .map(|v| v.position.into())
            .collect();
        let center =
            rim.iter().sum::<Vec3>() / ring as f32 + Vec3::Y * radius * r.range(-0.25, 0.1);
        let fresh = rgba(tint * 1.10);
        for w in 0..segments / 2 {
            let (a, b, c) = (rim[w * 2], rim[w * 2 + 1], rim[(w * 2 + 2) % segments]);
            let n = (b - center).cross(a - center).normalize_or(Vec3::Y);
            let n = if n.y < 0.0 { -n } else { n };
            let hub = mesh.vertex(center, n, Vec2::new(center.x, center.z), fresh);
            let ids = [a, b, c].map(|p| mesh.vertex(p, n, Vec2::new(p.x, p.z), fresh));
            mesh.triangle(hub, ids[0], ids[1]);
            mesh.triangle(hub, ids[1], ids[2]);
        }
    }
}

/// Bell with a carved band, corner volutes and a square abacus.
fn capital(
    canvas: &mut Canvas,
    xf: Mat4,
    (y0, y1): (f32, f32),
    neck: f32,
    spec: ColumnSpec,
    r: &mut Rng,
) {
    let ColumnSpec {
        radius,
        band,
        remote,
        ..
    } = spec;
    let (around, coil, sides) = if remote { (10, 5, 3) } else { (20, 9, 4) };
    let h = y1 - y0;
    let tint = stone_tint(r) * 1.03;
    let color = move |_: Vec3| rgba(tint);
    let bell = [
        (1.0, 0.0),
        (1.10, 0.03),
        (1.10, 0.09),
        (1.0, 0.11),
        (1.02, 0.16),
    ]
    .map(|(x, y)| Vec2::new(neck * x, y0 + h * y));
    lathe(
        canvas.on(Mat::Stone),
        xf,
        &bell,
        around,
        RowUv::World,
        |_, _| 1.0,
        color,
    );
    let frieze = [
        Vec2::new(neck * 1.03, y0 + h * 0.16),
        Vec2::new(neck * 1.12, y0 + h * 0.52),
    ];
    lathe(
        canvas.on(Mat::Trim),
        xf,
        &frieze,
        around,
        RowUv::Frieze(band),
        |_, _| 1.0,
        color,
    );
    let flare = [
        (1.12, 0.52),
        (1.20, 0.55),
        (1.20, 0.59),
        (1.14, 0.61),
        (1.28, 0.70),
        (1.52, 0.78),
    ]
    .map(|(x, y)| Vec2::new(neck * x, y0 + h * y));
    lathe(
        canvas.on(Mat::Stone),
        xf,
        &flare,
        around,
        RowUv::World,
        |_, _| 1.0,
        color,
    );
    let half = radius * 1.28;
    let mut abacus = Poly::span(
        Vec3::new(-half, y0 + h * 0.78, -half),
        Vec3::new(half, y1, half),
    );
    abacus.chip(1, 0.14, r);
    abacus.emit(
        canvas.on(Mat::Stone),
        xf,
        &Skin::tinted(stone_tint(r), 0.035).shuffled(r),
    );
    for i in 0..4 {
        // Scrolls under the corners of the abacus.
        let a = PI * 0.25 + i as f32 * FRAC_PI_2;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let c = d * half * 1.10 + Vec3::Y * (y0 + h * 0.66);
        let path: Vec<Vec3> = (0..=coil)
            .map(|k| {
                let t = k as f32 / coil as f32;
                let angle = FRAC_PI_2 * 1.2 - t * TAU * 1.1;
                let rad = h * 0.17 * (1.0 - 0.72 * t);
                xf.transform_point3(c + d * angle.cos() * rad + Vec3::Y * angle.sin() * rad)
            })
            .collect();
        sweep(
            canvas.on(Mat::Stone),
            &path,
            sides,
            |t| h * 0.07 * (1.0 - 0.4 * t),
            |_, _| rgba(tint),
        );
    }
}

/// How far the bed reaches under the border stones around a pavement.
const BED_REACH: f32 = 0.44;

/// Visible depth of a flagstone over that bed.
const PAVED: f32 = 0.055;

/// Soil in recessed joints. Moss and ferns grow in the larger openings.
fn paving_bed(canvas: &mut Canvas, outline: &[Vec2], y: f32) {
    let c = outline.iter().sum::<Vec2>() / outline.len() as f32;
    let mesh = canvas.on(Mat::Dirt);
    // Runoff leaves finer gravel between slabs than on the open path.
    let vertex = |p: Vec2| (Vec3::new(p.x, y, p.y), p * 1.65);
    let color = [0.56, 0.62, 0.51, 0.70];
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        // Sectors are subdivided so baked occlusion has vertices to live on.
        let steps = ((c.distance(a) / 1.5).ceil() as usize).max(1);
        let mut previous: Option<[u32; 2]> = None;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let pair = [c.lerp(a, t), c.lerp(b, t)].map(|p| {
                let (p, uv) = vertex(p);
                mesh.vertex(p, Vec3::Y, uv, color)
            });
            if let Some(q) = previous {
                let up = (vertex(b).0 - vertex(c).0)
                    .cross(vertex(a).0 - vertex(c).0)
                    .y
                    > 0.0;
                if up {
                    mesh.quad(q[0], q[1], pair[1], pair[0]);
                } else {
                    mesh.quad(q[1], q[0], pair[0], pair[1]);
                }
            }
            previous = Some(pair);
        }
    }
}

/// A pocket of moss, loose limestone flakes and young ferns in a lost flagstone.
/// The seed is a copy so dressing the hollows never moves the next slab.
fn paving_gap(canvas: &mut Canvas, center: Vec2, half: Vec2, top: f32, seed: u64) {
    if half.min_element() < 0.15 {
        return;
    }
    let mut r = Rng::new(seed ^ 0xfa41_76de);
    let bed = top - 0.045;
    let at_height = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let drift = r.in_circle(0.38);
    let core = center + half * drift;
    let moss = canvas.on(Mat::Meadow);
    let tip = moss.vertex(
        at_height(core, bed + 0.024),
        Vec3::Y,
        core * 2.8,
        [0.8, 0.88, 0.7, 1.0],
    );
    // A lobed cushion with a dark, ragged skirt buried in the soil. Use
    // a second stream to preserve the locations of the spalls and roots.
    let mut hummock = Rng::new(seed ^ 0xbef7_95c2);
    let rim: [[u32; 2]; 16] = std::array::from_fn(|i| {
        let d = Vec2::from_angle(i as f32 * TAU / 16.0);
        let radius = half * d * r.range(0.52, 1.18);
        let a = core + radius * hummock.range(0.45, 0.79);
        let b = core + radius * hummock.range(0.91, 1.09);
        let slope = Vec3::new(d.x, 0.0, d.y);
        [
            moss.vertex(
                at_height(a, bed + hummock.range(0.008, 0.036)),
                (Vec3::Y + slope * 0.08).normalize(),
                a * 2.8,
                [0.66, 0.75, 0.54, 0.93],
            ),
            moss.vertex(
                at_height(b, bed - hummock.range(0.005, 0.022)),
                (Vec3::Y + slope * 0.27).normalize(),
                b * 2.8,
                [0.67, 0.39, 0.23, 0.69],
            ),
        ]
    });
    for i in 0..rim.len() {
        let [a, b] = rim[i];
        let [c, d] = rim[(i + 1) % rim.len()];
        moss.triangle(tip, c, a);
        moss.quad(a, c, d, b);
    }

    // One large fragment on the opposite edge, with smaller spalls around it.
    let size = half.min_element().min(0.55);
    for i in 0..6 {
        let offset = if i == 0 {
            -drift * 1.6
        } else {
            r.in_circle(0.91)
        };
        let p = center + half * offset;
        let radius = size
            * if i == 0 {
                r.range(0.40, 0.84)
            } else {
                r.range(0.07, 0.26)
            };
        let angle = r.range(0.0, TAU);
        let outline: [Vec2; 5] = std::array::from_fn(|j| {
            let d = Vec2::from_angle(angle + (j as f32 + r.range(-0.24, 0.24)) * TAU / 5.0);
            p + d * radius * Vec2::new(1.0, 0.75)
        });
        let height = if i == 0 { 0.042 } else { r.range(0.01, 0.037) };
        let piece = Poly::prism(&outline, bed - 0.012, bed + height)
            .open_bottom()
            .tag(&[2, 3, 4, 5, 6], Tag::Joint);
        let tint = stone_tint(&mut r) * r.range(0.53, 0.91);
        // A single sloped edge per side reaches into the bed, as on the slabs.
        let skin = Skin {
            skirt: Vec3::NEG_Y * (height + 0.008),
            ..Skin::tinted(tint, 0.008_f32.min(radius * 0.19)).shuffled(&mut r)
        };
        piece.emit(canvas.on(Mat::Slab), Mat4::IDENTITY, &skin);
    }
    for i in 0..4 {
        let p = core + half * r.in_circle(0.62);
        let span = size * if i == 0 { 0.85 } else { r.range(0.3, 0.64) };
        let fern = crate::organic::tuft(1, span, span * r.range(0.34, 0.57), 3, r.next_u64());
        canvas.place(&fern, at(at_height(p, bed + 0.005)));
    }
}

/// Lays one flagstone; may crack it. Tops stay within 3 cm of `top`, the edges reach `depth` into
/// the bed.
pub fn flagstone(
    canvas: &mut Canvas,
    outline: &[Vec2],
    top: f32,
    depth: f32,
    tint: Vec3,
    r: &mut Rng,
) {
    let center = outline.iter().sum::<Vec2>() / outline.len() as f32;
    let y = top + r.range(-0.022, 0.006);
    let sides: Vec<usize> = (2..outline.len() + 2).collect();
    let slab = Poly::prism(outline, y - depth, y)
        .open_bottom()
        .tag(&sides, Tag::Joint);
    let bevel = 0.022;
    let mut pieces = vec![slab];
    if r.unit() < 0.20 {
        let a = r.range(0.0, PI);
        let n = Vec3::new(a.cos(), 0.0, a.sin());
        let d = n.dot(Vec3::new(center.x, 0.0, center.y)) + r.range(-0.12, 0.12);
        let mut other = pieces[0].clone();
        pieces[0].clip_tagged(n, d - 0.010, Tag::Joint);
        other.clip_tagged(-n, -d - 0.010, Tag::Joint);
        pieces.push(other);
    }
    let tone = stone_tint(r) * tint;
    for mut piece in pieces {
        if piece.is_empty() {
            continue;
        }
        if r.unit() < 0.22 {
            piece.chip(1, 0.16, r);
        }
        piece.transform(at(Vec3::Y * r.range(-0.008, 0.0)));
        let skin = Skin {
            skirt: Vec3::NEG_Y * depth,
            ..Skin::tinted(tone * r.range(0.96, 1.03), bevel)
        }
        .shuffled(r);
        weathered_stone(
            canvas.on(Mat::Slab),
            &mut piece,
            Mat4::IDENTITY,
            skin,
            Vec3::Y,
            r.0,
        );
    }
}

/// Paves a rectangle `min..max` in `(x, z)`; courses run across the direction of travel (Z).
pub fn pave_rect(canvas: &mut Canvas, min: Vec2, max: Vec2, top: f32, r: &mut Rng) {
    // The bed runs on under the coping, so its joints are not holes.
    let (low, high) = (min - BED_REACH, max + BED_REACH);
    paving_bed(
        canvas,
        &[
            low,
            Vec2::new(high.x, low.y),
            high,
            Vec2::new(low.x, high.y),
        ],
        top - 0.045,
    );
    let size = max - min;
    let rows = (size.y / 1.05).round().max(1.0) as usize;
    let mut bounds: Vec<f32> = (0..=rows)
        .map(|i| {
            min.y
                + size.y
                    * (i as f32
                        + if i == 0 || i == rows {
                            0.0
                        } else {
                            r.range(-0.16, 0.16)
                        })
                    / rows as f32
        })
        .collect();
    bounds[0] = min.y;
    let edge = |p: Vec2| (p - min).min(max - p).min_element();
    for row in 0..rows {
        let (z0, z1) = (bounds[row], bounds[row + 1]);
        let mut x = min.x - r.range(0.0, 0.8);
        while x < max.x - 0.02 {
            let mut end = x + r.range(0.85, 1.75);
            if max.x - end < 0.45 {
                end = max.x;
            }
            let (a, b) = (x.max(min.x), end.min(max.x));
            x = end;
            if b - a < 0.12 {
                continue;
            }
            let center = Vec2::new((a + b) * 0.5, (z0 + z1) * 0.5);
            let lost = 0.05
                + 0.10 * smoothstep(1.6, 0.3, edge(center))
                + 0.12 * smoothstep(0.25, 0.7, fbm2(center * 0.35, 77, 2));
            if r.unit() < lost {
                paving_gap(canvas, center, Vec2::new(b - a, z1 - z0) * 0.5, top, r.0);
                continue;
            }
            let g = 0.016;
            let mut j = || r.range(-0.018, 0.018);
            let outline = [
                Vec2::new((a + g + j()).max(min.x), (z0 + g + j()).max(min.y)),
                Vec2::new((b - g + j()).min(max.x), (z0 + g + j()).max(min.y)),
                Vec2::new((b - g + j()).min(max.x), (z1 - g + j()).min(max.y)),
                Vec2::new((a + g + j()).max(min.x), (z1 - g + j()).min(max.y)),
            ];
            flagstone(canvas, &outline, top, PAVED, Vec3::ONE, r);
        }
    }
}

/// Paves a disc with concentric rings of flagstones. `bands` are radii at which a carved frieze
/// ring (inner, outer) replaces the stones. `bordered` discs continue under a [`riser`].
pub fn pave_disc(
    canvas: &mut Canvas,
    center: Vec2,
    radius: f32,
    bordered: bool,
    top: f32,
    bands: &[(f32, f32, u32)],
    r: &mut Rng,
) {
    let reach = if bordered { BED_REACH } else { 0.0 };
    let rim: Vec<Vec2> = (0..48)
        .map(|i| center + Vec2::from_angle(i as f32 / 48.0 * TAU) * (radius + reach))
        .collect();
    paving_bed(canvas, &rim, top - 0.045);
    let mut stops: Vec<(f32, f32, Option<u32>)> = Vec::new();
    let mut inner = 0.0f32;
    let fill = |from: f32, to: f32, stops: &mut Vec<(f32, f32, Option<u32>)>| {
        let span = to - from;
        if span < 0.05 {
            return;
        }
        let count = (span / 1.05).round().max(1.0) as usize;
        for i in 0..count {
            stops.push((
                from + span * i as f32 / count as f32,
                from + span * (i + 1) as f32 / count as f32,
                None,
            ));
        }
    };
    for &(a, b, row) in bands {
        fill(inner, a, &mut stops);
        stops.push((a, b, Some(row)));
        inner = b;
    }
    fill(inner, radius, &mut stops);
    for (r0, r1, band) in stops {
        if let Some(row) = band {
            inlay_ring(canvas, center, (r0, r1), top - 0.004, row);
            continue;
        }
        if r0 < 0.05 {
            // Hub stone.
            let hub: Vec<Vec2> = (0..12)
                .map(|i| center + Vec2::from_angle(i as f32 / 12.0 * TAU) * (r1 - 0.012))
                .collect();
            flagstone(canvas, &hub, top, PAVED, Vec3::ONE, r);
            continue;
        }
        let around = TAU * (r0 + r1) * 0.5;
        let count = ((around / r.range(1.1, 1.45)).round() as usize).max(6);
        let start = r.unit() * TAU;
        for i in 0..count {
            let p = center
                + Vec2::from_angle(start + (i as f32 + 0.5) / count as f32 * TAU) * (r0 + r1) * 0.5;
            if r.unit() < 0.03 + 0.12 * smoothstep(0.25, 0.7, fbm2(p * 0.35, 78, 2)) {
                let half = Vec2::splat((r1 - r0).min(around / count as f32) * 0.5);
                paving_gap(canvas, p, half, top, r.0);
                continue;
            }
            let mut j = || r.range(-0.006, 0.006);
            let (a0, a1) = (
                start + (i as f32 + 0.012 + j()) / count as f32 * TAU,
                start + ((i + 1) as f32 - 0.012 + j()) / count as f32 * TAU,
            );
            let (q0, q1) = (r0 + 0.014, r1 - 0.014);
            let arc = if r1 > 4.0 { 2 } else { 3 };
            let mut outline: Vec<Vec2> = (0..=arc)
                .map(|k| center + Vec2::from_angle(a0 + (a1 - a0) * k as f32 / arc as f32) * q1)
                .collect();
            outline.push(center + Vec2::from_angle(a1) * q0);
            outline.push(center + Vec2::from_angle(a0) * q0);
            flagstone(canvas, &outline, top, PAVED, Vec3::ONE, r);
        }
    }
}

/// Flat carved ring set into a floor.
pub fn inlay_ring(canvas: &mut Canvas, center: Vec2, (r0, r1): (f32, f32), y: f32, row: u32) {
    let steps = ((r1 * TAU / 0.7) as usize).max(24);
    let mesh = canvas.on(Mat::Trim);
    // Whole repeats of the 2 m tile so the seam closes.
    let repeats = ((r0 + r1) * 0.5 * TAU / 2.0 * 0.5 / (r1 - r0))
        .round()
        .max(1.0);
    let mut previous: Option<[u32; 2]> = None;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let d = Vec2::from_angle(t * TAU);
        let pair = [(r0, 1.0), (r1, 0.0)].map(|(radius, k)| {
            let p = center + d * radius;
            mesh.vertex(
                Vec3::new(p.x, y, p.y),
                Vec3::Y,
                Vec2::new(t * repeats * 2.0, RowUv::Frieze(row).v(1.0 - k, 0.0)),
                [0.97, 0.95, 0.90, 1.0],
            )
        });
        if let Some(p) = previous {
            mesh.quad(p[0], pair[0], pair[1], p[1]);
        }
        previous = Some(pair);
    }
}

/// Chunk of fallen masonry: a cut block, or an irregular boulder of the same stone.
pub fn debris(canvas: &mut Canvas, position: Vec3, size: f32, r: &mut Rng) {
    let rotation = Quat::from_rotation_y(r.range(0.0, TAU))
        * Quat::from_rotation_x(r.range(-0.35, 0.35))
        * Quat::from_rotation_z(r.range(-0.35, 0.35));
    let half = Vec3::new(r.range(0.7, 1.2), r.range(0.4, 0.7), r.range(0.5, 0.9)) * size * 0.5;
    let mut p = if r.unit() < 0.55 {
        Poly::cuboid(half)
    } else {
        Poly::rock(half * 1.15, 7, r)
    };
    p.chip(2, size * 0.28, r);
    let xf = Mat4::from_rotation_translation(rotation, position);
    p.emit(
        canvas.on(Mat::Stone),
        xf,
        &Skin {
            wear: 0.06,
            ..Skin::tinted(stone_tint(r) * 0.97, size * 0.045)
        }
        .shuffled(r),
    );
}

/// A fluted face between the foot and the capital. The fillets stand flush with the
/// collision face and both grooves are cut into it, even at the foot of the shaft.
fn pilaster(canvas: &mut Canvas, frame: Mat4, foot: f32, top: f32, trim: f32) {
    let path = |lo: f32, hi: f32| {
        [lo, hi].map(|y| {
            (
                frame.transform_point3(Vec3::Y * y),
                frame.transform_vector3(Vec3::Z),
            )
        })
    };
    let intact = top >= trim + 0.73 && trim - foot > 1.2;
    let end = if intact { trim - 0.24 } else { top - 0.10 };
    let stone = Vec3::new(1.0, 0.96, 0.90);
    if end > foot + 0.45 {
        let profile = [
            (-0.09, -0.26),
            (-0.015, -0.26),
            (0.0, -0.23),
            (0.0, -0.19),
            (-0.031, -0.15),
            (-0.038, -0.11),
            (-0.031, -0.07),
            (0.0, -0.03),
            (0.0, 0.03),
            (-0.031, 0.07),
            (-0.038, 0.11),
            (-0.031, 0.15),
            (0.0, 0.19),
            (0.0, 0.23),
            (-0.015, 0.26),
            (-0.09, 0.26),
        ]
        .map(|(z, x)| Vec2::new(z, x));
        moulding(
            canvas.on(Mat::Stone),
            &Moulding {
                path: &path(foot + 0.17, end),
                profile: &profile,
                up: frame.transform_vector3(Vec3::X),
                uv: RowUv::World,
                color: rgba(stone),
                caps: !intact,
            },
        );
        Poly::span(
            Vec3::new(-0.31, foot, -0.14),
            Vec3::new(0.31, foot + 0.19, -0.005),
        )
        .hide(&[NZ, NY])
        .emit(canvas.on(Mat::Stone), frame, &Skin::tinted(stone, 0.025));
    }
    if intact {
        // The stone pad takes the weight of the architrave; the square tablet
        // interrupts the running frieze above it.
        let profile = [
            Vec2::new(-0.06, 0.0),
            Vec2::new(0.08, 0.08),
            Vec2::new(0.10, 0.16),
            Vec2::new(0.16, 0.18),
            Vec2::new(0.16, 0.27),
            Vec2::new(-0.06, 0.27),
        ];
        let path = [-0.39, 0.39].map(|x| {
            (
                frame.transform_point3(Vec3::new(x, end - 0.015, -0.035)),
                frame.transform_vector3(Vec3::Z),
            )
        });
        moulding(
            canvas.on(Mat::Stone),
            &Moulding {
                path: &path,
                profile: &profile,
                up: Vec3::Y,
                uv: RowUv::World,
                color: rgba(stone),
                caps: true,
            },
        );
        Poly::span(
            Vec3::new(-0.32, trim, -0.12),
            Vec3::new(0.32, trim + 0.57, 0.07),
        )
        .hide(&[NZ])
        .emit(canvas.on(Mat::Stone), frame, &Skin::tinted(stone, 0.034));
        rosette(canvas, frame * at(Vec3::new(0.0, trim + 0.28, 0.07)), 0.236);
    }
}

/// Wall seen from both sides. Local frame: X along the wall, Y up from the base, Z across, origin
/// at the centre of the base. Stays inside the box `length x height x thickness` except for thin
/// mouldings high above the floor.
pub struct Wall<'a> {
    pub frame: Mat4,
    pub length: f32,
    /// The last pilaster on each face can be shared with a neighbouring sector.
    pub shared_end: [bool; 2],
    pub height: f32,
    pub thickness: f32,
    /// Height of the walking surface above the base; sockets and friezes start there.
    pub floor: f32,
    /// How far the top may have crumbled, in metres.
    pub ruin: f32,
    /// Extra collapse at a world position, 0..1 of `ruin`.
    pub collapse: &'a (dyn Fn(Vec3) -> f32 + Sync),
    /// Spacing of the pilasters on the (+Z, -Z) faces; `None` leaves the face plain.
    pub bays: [Option<f32>; 2],
    pub frieze: u32,
    /// Centres are measured from the left end of the +Z face.
    pub openings: &'a [Opening],
    pub seed: u32,
}

impl Wall<'_> {
    fn top_at(&self, x: f32) -> f32 {
        if self.ruin <= 0.0 {
            return self.height;
        }
        let p = Vec2::new(
            x * 0.42 + self.frame.w_axis.x * 0.7,
            self.frame.w_axis.z * 0.42,
        );
        let n = fbm2(p, self.seed, 3) * 0.5 + 0.5;
        // Whole stretches survive; others lose several courses.
        let extra = (self.collapse)(self.frame.transform_point3(Vec3::new(x, self.height, 0.0)));
        self.height - self.ruin * smoothstep(0.42, 0.80, n).max(extra)
    }

    pub fn build(&self, canvas: &mut Canvas, r: &mut Rng) {
        let half = Vec3::new(self.length * 0.5, 0.0, self.thickness * 0.5);
        let recess = 0.09;
        // Core, one box per stretch so that it follows the broken top.
        let steps = (self.length / 0.8).ceil() as usize;
        for i in 0..steps {
            let (x0, x1) = (
                -half.x + self.length * i as f32 / steps as f32,
                -half.x + self.length * (i + 1) as f32 / steps as f32,
            );
            let top = self
                .top_at(x0)
                .min(self.top_at(x1))
                .min(self.top_at((x0 + x1) * 0.5))
                - 0.12;
            let blocked = self
                .openings
                .iter()
                .any(|o| ((x0 + x1) * 0.5 + half.x - o.center.x).abs() < o.radius + 0.4);
            if blocked {
                continue;
            }
            // Its ends stay inside the wall, or they would flicker through whatever the wall runs into.
            let inside = half.x - 0.05;
            let core = Poly::span(
                Vec3::new(x0.max(-inside), 0.02, -half.z + 0.2),
                Vec3::new(x1.min(inside), top, half.z - 0.2),
            );
            let hide: &[usize] = if i == 0 {
                &[NY, PX]
            } else if i + 1 == steps {
                &[NY, NX]
            } else {
                &[NY, PX, NX]
            };
            core.hide(hide).emit(
                canvas.on(Mat::Ashlar),
                self.frame,
                &Skin::tinted(Vec3::splat(0.72), 0.0),
            );
        }
        for (side, bay) in self.bays.iter().enumerate() {
            // Face frame with its origin at the lower left corner.
            let turn = if side == 0 {
                Mat4::IDENTITY
            } else {
                Mat4::from_rotation_y(PI)
            };
            let face = self.frame * turn * at(Vec3::new(-half.x, 0.0, half.z));
            let mirror = |x: f32| if side == 0 { x - half.x } else { half.x - x };
            let openings: Vec<Opening> = self
                .openings
                .iter()
                .map(|o| Opening {
                    center: Vec2::new(
                        if side == 0 {
                            o.center.x
                        } else {
                            self.length - o.center.x
                        },
                        o.center.y,
                    ),
                    ..*o
                })
                .collect();
            let top = |x: f32| self.top_at(mirror(x));
            let plinth = self.floor + 0.5;
            // The dressed socle covers the field below it. Leave an overlap
            // of half a course so that the two masonry grids meet cleanly.
            let field = |x: f32| (if bay.is_some() { plinth - 0.28 } else { 0.0 }, top(x));
            let rear = bay.is_none() && self.bays[1 - side].is_some();
            Facing {
                frame: face * at(Vec3::Z * -recess),
                size: Vec2::new(self.length, self.height),
                course: if rear { 0.72 } else { 0.52 },
                block: if rear { (1.15, 1.85) } else { (0.75, 1.35) },
                depth: 0.32,
                relief: 0.05,
                missing: 0.012,
                span: &field,
                openings: &openings,
                tint: Vec3::ONE,
                thick: false,
            }
            .build(canvas, r);
            if bay.is_some() {
                // The ashlar core carries the buried foundation. Only face the
                // top metre and a half below the path, enough for the garden slope.
                let socle = |x: f32| ((self.floor - 1.5).max(0.0), top(x).min(plinth));
                Facing {
                    frame: face,
                    size: Vec2::new(self.length, plinth),
                    course: if self.floor > 0.0 { 0.5 } else { 0.25 },
                    block: (0.9, 1.6),
                    depth: 0.16,
                    relief: 0.015,
                    missing: 0.03,
                    span: &socle,
                    openings: &openings,
                    tint: Vec3::splat(0.95),
                    thick: false,
                }
                .build(canvas, r);
            }
            let Some(spacing) = *bay else { continue };
            let count = (self.length / spacing).round().max(1.0) as usize;
            let width = 0.62;
            let trim_y = self.floor + (self.height - self.floor) * 0.62;
            for i in 0..=count {
                let x = (self.length * i as f32 / count as f32)
                    .clamp(width * 0.5, self.length - width * 0.5);
                if openings
                    .iter()
                    .any(|o| (x - o.center.x).abs() < o.radius + width * 0.5)
                {
                    continue;
                }
                let limit = top(x);
                let lift = plinth;
                if limit < lift + 0.6 {
                    continue;
                }
                let blocks = ((limit.min(self.height) - lift) / 0.72).ceil() as usize;
                let mut built_to = lift;
                for k in 0..blocks {
                    let (y0, y1) = (
                        lift + k as f32 * 0.72,
                        (lift + (k + 1) as f32 * 0.72).min(self.height),
                    );
                    if y1 - y0 < 0.1 || (y0 + y1) * 0.5 > limit {
                        continue;
                    }
                    built_to = y1;
                    let mut p = Poly::span(
                        Vec3::new(x - width * 0.5, y0 + 0.006, -0.2),
                        Vec3::new(x + width * 0.5, y1 - 0.006, -r.range(0.056, 0.068)),
                    );
                    p = p
                        .hide(&[NZ])
                        .tag(if k + 1 < blocks { &[PY, NY] } else { &[NY] }, Tag::Joint);
                    if k + 1 == blocks && self.ruin > 0.0 {
                        p.chip(2, 0.2, r);
                    }
                    p.emit(
                        canvas.on(Mat::Stone),
                        face,
                        &Skin::tinted(stone_tint(r) * 1.02, 0.03).shuffled(r),
                    );
                }
                if i < count || !self.shared_end[side] {
                    pilaster(canvas, face * at(Vec3::X * x), lift, built_to, trim_y);
                }
            }
            // Carved frieze between the pilasters and crown moulding where the top survives.
            let runs = (self.length / 1.3).round().max(1.0) as usize;
            for i in 0..runs {
                let (x0, x1) = (
                    self.length * i as f32 / runs as f32,
                    self.length * (i + 1) as f32 / runs as f32,
                );
                let reach = top(x0).min(top(x1)).min(top((x0 + x1) * 0.5));
                let hit = openings.iter().any(|o| {
                    let d = Vec2::new(
                        ((x0 + x1) * 0.5 - o.center.x).abs() - (x1 - x0) * 0.5,
                        trim_y - o.center.y,
                    );
                    d.x < o.radius && d.y < o.radius + 0.7
                });
                let node = |x: f32, y: f32, z: f32| face.transform_point3(Vec3::new(x, y, z));
                let out = face.transform_vector3(Vec3::Z);
                if reach > trim_y + 0.55 && !hit && r.unit() > 0.05 {
                    let path = [
                        (node(x0 + 0.004, trim_y, -0.05), out),
                        (node(x1 - 0.004, trim_y, -0.05), out),
                    ];
                    let color = rgba(stone_tint(r));
                    let profile = [Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.5)];
                    moulding(
                        canvas.on(Mat::Trim),
                        &Moulding {
                            path: &path,
                            profile: &profile,
                            up: Vec3::Y,
                            uv: RowUv::Frieze(self.frieze),
                            color,
                            caps: false,
                        },
                    );
                    let lip = [
                        Vec2::new(-0.08, 0.0),
                        Vec2::new(0.05, 0.02),
                        Vec2::new(0.05, 0.08),
                        Vec2::new(-0.08, 0.10),
                    ];
                    for y in [trim_y - 0.10, trim_y + 0.50] {
                        let path = path.map(|(p, o)| (p + Vec3::Y * (y - trim_y), o));
                        moulding(
                            canvas.on(Mat::Stone),
                            &Moulding {
                                path: &path,
                                profile: &lip,
                                up: Vec3::Y,
                                uv: RowUv::World,
                                color,
                                caps: true,
                            },
                        );
                    }
                }
                if reach > self.height - 0.05 && r.unit() > 0.08 {
                    let path = [
                        (node(x0 + 0.004, self.height - 0.42, -recess), out),
                        (node(x1 - 0.004, self.height - 0.42, -recess), out),
                    ];
                    let profile = crown_profile(0.42, 0.20);
                    moulding(
                        canvas.on(Mat::Stone),
                        &Moulding {
                            path: &path,
                            profile: &profile,
                            up: Vec3::Y,
                            uv: RowUv::World,
                            color: rgba(stone_tint(r) * 1.03),
                            caps: true,
                        },
                    );
                }
            }
        }
        // Quoins close exposed ends. Adjacent sectors already overlap through
        // the entire wall thickness and bury the end faces.
        for end in [-1.0f32, 1.0] {
            if self.shared_end[(end < 0.0) as usize] {
                continue;
            }
            let x = end * half.x;
            let limit = self.top_at(x);
            let rows = (self.height / 0.52).round() as usize;
            for k in 0..rows {
                let (y0, y1) = (
                    k as f32 * self.height / rows as f32,
                    (k + 1) as f32 * self.height / rows as f32,
                );
                if (y0 + y1) * 0.5 > limit {
                    continue;
                }
                let depth = if k % 2 == 0 { 0.5 } else { 0.3 };
                let (a, b) = if end < 0.0 {
                    (x, x + depth)
                } else {
                    (x - depth, x)
                };
                let mut p = Poly::span(
                    Vec3::new(a, y0 + 0.006, -half.z + 0.055),
                    Vec3::new(b, y1 - 0.006, half.z - 0.055),
                );
                p = p
                    .hide(&[if end < 0.0 { PX } else { NX }])
                    .tag(if y1 < limit { &[PY, NY] } else { &[NY] }, Tag::Joint);
                p.chip((r.unit() < 0.4) as usize, 0.12, r);
                p.emit(
                    canvas.on(Mat::Stone),
                    self.frame,
                    &Skin::tinted(stone_tint(r), 0.028).shuffled(r),
                );
            }
        }
    }
}

/// Depth of the ring of stones laid by [`riser`].
pub const RISER_DEPTH: f32 = 0.60;

/// Ring band standing upright on a cylinder, e.g. the riser of a step.
pub fn riser(canvas: &mut Canvas, base: Vec3, radius: f32, height: f32, r: &mut Rng) {
    let count = (radius * TAU / 1.25).round().max(8.0) as usize;
    let start = r.unit() * TAU;
    for i in 0..count {
        let (a0, a1) = (
            start + (i as f32 + 0.006) / count as f32 * TAU,
            start + (i as f32 + 0.994) / count as f32 * TAU,
        );
        let inner = radius - RISER_DEPTH;
        let steps = 2;
        let mut outline: Vec<Vec2> = (0..=steps)
            .map(|k| Vec2::from_angle(a0 + (a1 - a0) * k as f32 / steps as f32) * radius)
            .collect();
        outline.push(Vec2::from_angle(a1) * inner);
        outline.push(Vec2::from_angle(a0) * inner);
        let mut p = Poly::prism(&outline, 0.0, height - r.range(0.0, 0.015)).open_bottom();
        if r.unit() < 0.3 {
            p.chip(1, 0.10, r);
        }
        p.emit(
            canvas.on(Mat::Stone),
            at(base),
            &Skin::tinted(stone_tint(r), 0.03).shuffled(r),
        );
    }
}

/// Carved band around a cylinder.
pub fn collar(canvas: &mut Canvas, center: Vec3, radius: f32, height: f32, row: u32) {
    let steps = ((radius * TAU / 0.5) as usize).max(16);
    let path = arc_path(center, radius, 0.0, TAU, steps);
    let profile = [Vec2::ZERO, Vec2::new(0.0, height)];
    moulding(
        canvas.on(Mat::Trim),
        &Moulding {
            path: &path,
            profile: &profile,
            up: Vec3::Y,
            uv: RowUv::Frieze(row),
            color: [1.0; 4],
            caps: false,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_flagstones_keep_the_walking_surface_clear() {
        for seed in 0..32 {
            let mut canvas = Canvas::default();
            let half = Vec2::new(0.16 + seed as f32 * 0.025, 0.48);
            let top = -0.30;
            paving_gap(&mut canvas, Vec2::ZERO, half, top, seed);
            for material in [Mat::Meadow, Mat::Slab] {
                let mesh = &canvas.meshes[&material];
                assert!(!mesh.indices.is_empty());
                assert!(mesh.vertices.iter().all(|v| v.position[1] <= top));
            }
        }
    }
}
