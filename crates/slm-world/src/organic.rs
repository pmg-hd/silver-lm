//! Rocks, roots, runes and plants.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::math::{Rng, smoothstep};

use crate::kit::noise::noise3;
use crate::kit::{Canvas, Mat, Mesh, Poly, Skin, Tag, sweep};

// --- Rock -----------------------------------------------------------------------------------

/// Crags that grow into each other. Faces buried in a neighbour are dropped.
#[derive(Default)]
pub struct Rocks(Vec<Crag>);

struct Crag {
    body: Poly,
    skin: Skin,
    top: f32,
    height: f32,
}

impl Rocks {
    /// Vertical crag with chiselled faces that narrows towards the bottom. `top` is the centre of
    /// its upper end; `half` the half extents.
    pub fn crag(&mut self, top: Vec3, half: Vec3, lean: Vec3, r: &mut Rng) {
        let mut p = Poly::cuboid(half);
        for i in 0..9 {
            let a = (i as f32 + r.unit()) / 9.0 * TAU;
            let d = Vec3::new(a.cos(), -r.range(0.02, 0.42), a.sin()).normalize();
            let support = (d * half * Vec3::new(1.0, 0.62, 1.0)).length();
            p.clip_tagged(d, support * r.range(0.78, 1.05), Tag::Skin);
        }
        for _ in 0..3 {
            let a = r.unit() * TAU;
            let d = Vec3::new(a.cos() * 0.75, -1.0, a.sin() * 0.75).normalize();
            p.clip_tagged(d, (d * half).length() * r.range(0.62, 0.90), Tag::Skin);
        }
        for _ in 0..2 {
            let a = r.unit() * TAU;
            let d = Vec3::new(a.cos(), r.range(0.8, 1.6), a.sin()).normalize();
            p.clip_tagged(d, (d * half).length() * r.range(0.80, 0.98), Tag::Skin);
        }
        for q in &mut p.points {
            *q += lean * ((half.y - q.y) / (2.0 * half.y));
        }
        p.shift(top - Vec3::Y * half.y);
        let skin = Skin {
            tint: Vec3::splat(r.range(0.92, 1.08)),
            bevel: half.min_element() * 0.10,
            wear: 0.09,
            ..Skin::default()
        };
        self.0.push(Crag {
            body: p,
            skin,
            top: top.y,
            height: 2.0 * half.y,
        });
    }

    /// Bedrock below a flat footprint that something else covers. `extent`
    /// maps a direction to the radius of the footprint, `depth` is the length of the longest crag.
    pub fn hang(
        &mut self,
        center: Vec3,
        extent: &dyn Fn(f32) -> f32,
        depth: f32,
        count: usize,
        r: &mut Rng,
    ) {
        for i in 0..count {
            let t = ((i as f32 + 0.5) / count as f32).sqrt();
            let a = i as f32 * 2.399_963 + r.range(-0.2, 0.2);
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let rim = extent(a);
            let size = (rim * r.range(0.26, 0.40)).clamp(0.8, 5.5);
            // Tangent-aligned slabs read as rock strata wrapped around the mass.
            let radius = (rim - size * 0.55).max(0.0) * t;
            let long = (depth * (1.0 - 0.72 * t.powf(1.4)) * r.range(0.72, 1.08))
                .max(center.y + 36.0);
            let half = Vec3::new(
                size * r.range(0.8, 1.2),
                long * 0.5,
                size * r.range(0.7, 1.0),
            );
            let top = center + d * radius - Vec3::Y * r.range(0.0, 0.35);
            self.crag(top, half, d * size * 0.55 * t, r);
            if t < 0.8
                && let Some(crag) = self.0.last_mut()
            {
                crag.body.hide_towards(Vec3::Y);
                // The heart of the mass is only ever seen from far below.
                crag.skin.bevel = 0.0;
            }
        }
    }

    pub fn emit(self, canvas: &mut Canvas) {
        let planes: Vec<_> = self.0.iter().map(|c| c.body.planes()).collect();
        let mesh = canvas.on(Mat::Rock);
        for (i, mut crag) in self.0.into_iter().enumerate() {
            for (_, other) in planes.iter().enumerate().filter(|(k, _)| *k != i) {
                crag.body.bury(other);
            }
            let first = mesh.vertices.len();
            crag.body.emit(mesh, Mat4::IDENTITY, &crag.skin);
            for v in &mut mesh.vertices[first..] {
                // Warm sunlit tops, cool misty feet.
                let t = ((crag.top - v.position[1]) / crag.height).clamp(0.0, 1.0);
                let shade = Vec3::new(1.04, 1.0, 0.94).lerp(Vec3::new(0.62, 0.68, 0.80), t);
                for k in 0..3 {
                    v.color[k] *= shade[k];
                }
            }
        }
    }
}

/// Loose boulder of cliff rock.
pub fn boulder(canvas: &mut Canvas, position: Vec3, half: Vec3, r: &mut Rng) {
    let p = Poly::rock(half, 11, r);
    let xf = Mat4::from_rotation_translation(Quat::from_rotation_y(r.range(0.0, TAU)), position);
    let tint = Vec3::new(1.06, 1.02, 0.95) * r.range(0.9, 1.06);
    p.emit(
        canvas.on(Mat::Rock),
        xf,
        &Skin {
            tint,
            bevel: half.min_element() * 0.13,
            wear: 0.10,
            ..Skin::default()
        },
    );
}

/// [`Rocks::hang`] on its own.
pub fn hanging_rock(
    canvas: &mut Canvas,
    center: Vec3,
    extent: &dyn Fn(f32) -> f32,
    depth: f32,
    count: usize,
    r: &mut Rng,
) {
    let mut rocks = Rocks::default();
    rocks.hang(center, extent, depth, count, r);
    rocks.emit(canvas);
}

/// Bare root wandering down from `start`.
pub fn root(
    canvas: &mut Canvas,
    start: Vec3,
    direction: Vec3,
    length: f32,
    radius: f32,
    r: &mut Rng,
) {
    let steps = 9;
    let mut path = vec![start];
    let mut heading = direction.normalize_or(Vec3::NEG_Y);
    let seed = (r.next_u64() & 0xffff) as u32;
    for i in 0..steps {
        let p = path[i];
        let n = Vec3::new(
            noise3(p * 0.9, seed),
            noise3(p * 0.9, seed + 7) - 0.35,
            noise3(p * 0.9, seed + 13),
        );
        heading = (heading + n * 0.55 + Vec3::NEG_Y * 0.25).normalize();
        path.push(p + heading * length / steps as f32);
    }
    let tint = r.range(0.75, 1.0);
    sweep(
        canvas.on(Mat::Bark),
        &path,
        5,
        |t| radius * (1.0 - t).powf(0.7) + 0.004,
        |_, t| {
            let v = tint * (1.0 - 0.25 * t);
            [v, v, v * 0.95, 1.0]
        },
    );
}

// --- Light drawings -------------------------------------------------------------------------

/// Flat polyline in the XY plane of `frame`.
pub fn stroke(mesh: &mut Mesh, frame: Mat4, points: &[Vec2], width: f32, closed: bool) {
    let n = points.len();
    if n < 2 {
        return;
    }
    let normal = frame.transform_vector3(Vec3::Z).normalize();
    let at = |i: isize| -> Vec2 {
        if closed {
            points[i.rem_euclid(n as isize) as usize]
        } else {
            points[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let count = if closed { n + 1 } else { n };
    let (mut previous, mut length): (Option<[u32; 2]>, f32) = (None, 0.0);
    for i in 0..count as isize {
        let (before, here, after) = (at(i - 1), at(i), at(i + 1));
        let d1 = (here - before).normalize_or_zero();
        let d2 = (after - here).normalize_or_zero();
        let tangent = (d1 + d2).normalize_or(if d1 == Vec2::ZERO { d2 } else { d1 });
        let miter = 1.0
            / tangent
                .dot(if d2 == Vec2::ZERO { d1 } else { d2 })
                .abs()
                .max(0.5);
        let side = tangent.perp() * width * 0.5 * miter;
        if i > 0 {
            length += here.distance(before);
        }
        let pair = [here - side, here + side].map(|p| {
            mesh.vertex(
                frame.transform_point3(p.extend(0.0)),
                normal,
                Vec2::new(length, 0.0),
                [1.0; 4],
            )
        });
        mesh.vertices[pair[1] as usize].uv[1] = 1.0;
        if let Some(q) = previous {
            mesh.quad(q[0], pair[0], pair[1], q[1]);
        }
        previous = Some(pair);
    }
}

pub fn circle(center: Vec2, radius: f32, steps: usize) -> Vec<Vec2> {
    (0..steps)
        .map(|i| center + Vec2::from_angle(i as f32 / steps as f32 * TAU) * radius)
        .collect()
}

/// Runes of the concept art, about one unit tall. `kind` cycles through four signs.
pub fn rune(mesh: &mut Mesh, frame: Mat4, size: f32, kind: usize) {
    let frame = frame * Mat4::from_scale(Vec3::splat(size));
    let w = 0.045;
    let v = Vec2::new;
    match kind % 4 {
        0 => {
            // Eye of the Meridian with its tail.
            stroke(mesh, frame, &circle(v(0.0, 0.15), 0.27, 28), w, true);
            stroke(mesh, frame, &circle(v(0.0, 0.15), 0.10, 16), w, true);
            stroke(mesh, frame, &[v(0.0, -0.12), v(0.0, -0.50)], w, false);
            stroke(
                mesh,
                frame,
                &[v(-0.36, 0.40), v(-0.40, 0.15), v(-0.36, -0.10)],
                w * 0.7,
                false,
            );
            stroke(
                mesh,
                frame,
                &[v(0.36, -0.10), v(0.40, 0.15), v(0.36, 0.40)],
                w * 0.7,
                false,
            );
        }
        1 => {
            // Aether lozenge.
            stroke(
                mesh,
                frame,
                &[v(0.0, 0.50), v(-0.28, 0.12), v(0.0, -0.26), v(0.28, 0.12)],
                w,
                true,
            );
            stroke(mesh, frame, &circle(v(0.0, 0.12), 0.09, 14), w, true);
            stroke(mesh, frame, &[v(0.0, -0.26), v(0.0, -0.50)], w, false);
            stroke(
                mesh,
                frame,
                &[v(-0.12, -0.38), v(0.0, -0.50), v(0.12, -0.38)],
                w * 0.8,
                false,
            );
        }
        2 => {
            // Wings.
            for s in [-1.0, 1.0] {
                for k in 0..3 {
                    let y = 0.30 - k as f32 * 0.22;
                    stroke(
                        mesh,
                        frame,
                        &[
                            v(s * 0.05, y - 0.16),
                            v(s * (0.38 - 0.07 * k as f32), y + 0.12),
                        ],
                        w,
                        false,
                    );
                }
            }
            stroke(mesh, frame, &[v(0.0, 0.46), v(0.0, -0.48)], w, false);
        }
        _ => {
            // Broken path.
            stroke(
                mesh,
                frame,
                &[
                    v(-0.18, 0.50),
                    v(-0.18, 0.16),
                    v(0.16, 0.0),
                    v(0.16, -0.30),
                    v(-0.08, -0.48),
                ],
                w,
                false,
            );
            stroke(mesh, frame, &[v(0.16, 0.44), v(0.16, 0.20)], w, false);
            stroke(mesh, frame, &[v(-0.18, -0.02), v(-0.18, -0.26)], w, false);
        }
    }
}

/// Bead of aether running down from a rune: crooked strip that thins out.
pub fn drip(mesh: &mut Mesh, top: Vec3, length: f32, width: f32, r: &mut Rng) {
    let steps = 6;
    let mut x = 0.0;
    let points: Vec<Vec2> = (0..=steps)
        .map(|i| {
            if i > 0 {
                x += r.range(-0.6, 0.6) * width * 2.0;
            }
            Vec2::new(x, -length * i as f32 / steps as f32)
        })
        .collect();
    for turn in [0.0, FRAC_PI_2] {
        let frame = Mat4::from_rotation_translation(Quat::from_rotation_y(turn), top);
        for (i, w) in points.windows(2).enumerate() {
            // Interrupted towards the end, like drops leaving the strand.
            let gap = i as f32 / steps as f32 * 0.55;
            let w = [w[0].lerp(w[1], gap * 0.5), w[1].lerp(w[0], gap * 0.5)];
            stroke(
                mesh,
                frame,
                &w,
                width * (1.0 - 0.75 * i as f32 / steps as f32),
                false,
            );
        }
    }
}

// --- Foliage --------------------------------------------------------------------------------

/// UV rectangle of one card in a 2x2 atlas, slightly inset.
fn cell(index: usize) -> (Vec2, Vec2) {
    let o = Vec2::new((index % 2) as f32, (index / 2 % 2) as f32) * 0.5;
    (o + 0.004, o + 0.496)
}

/// Single textured quad. `axes` are the half extents along the image's right and up.
#[allow(clippy::too_many_arguments)]
fn card(
    mesh: &mut Mesh,
    center: Vec3,
    right: Vec3,
    up: Vec3,
    index: usize,
    normals: [Vec3; 4],
    tints: [Vec3; 4],
    loose: [f32; 4],
) {
    let (a, b) = cell(index);
    let corners = [
        (-1.0, -1.0, Vec2::new(a.x, b.y)),
        (1.0, -1.0, b),
        (1.0, 1.0, Vec2::new(b.x, a.y)),
        (-1.0, 1.0, a),
    ];
    let ids: [u32; 4] = std::array::from_fn(|i| {
        let (x, y, uv) = corners[i];
        let t = tints[i];
        mesh.vertex(
            center + right * x + up * y,
            normals[i],
            uv,
            [t.x, t.y, t.z, loose[i]],
        )
    });
    mesh.quad(ids[0], ids[1], ids[2], ids[3]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    /// White and pink canopy: the source of the petals in the wind.
    Blossom,
    Broadleaf,
    /// Tall and narrow.
    Poplar,
}

struct Leafage {
    mat: Mat,
    light: Vec3,
    shade: Vec3,
    card: f32,
    /// Rows and columns of the core.
    core: (u32, u32),
}

impl Species {
    fn leafage(self) -> Leafage {
        match self {
            Species::Blossom => Leafage {
                mat: Mat::Blossom,
                light: Vec3::new(1.0, 0.97, 0.97),
                shade: Vec3::new(0.66, 0.46, 0.66),
                card: 0.62,
                core: (4, 8),
            },
            Species::Broadleaf => Leafage {
                mat: Mat::Leaves,
                light: Vec3::new(1.06, 1.06, 0.72),
                shade: Vec3::new(0.30, 0.48, 0.40),
                card: 0.66,
                core: (4, 8),
            },
            Species::Poplar => Leafage {
                mat: Mat::Leaves,
                light: Vec3::new(0.88, 0.98, 0.70),
                shade: Vec3::new(0.26, 0.44, 0.40),
                card: 0.50,
                core: (4, 7),
            },
        }
    }
}

/// Fluffy volume: an opaque dark core wrapped in cards whose normals follow the volume.
fn clump(
    canvas: &mut Canvas,
    center: Vec3,
    radii: Vec3,
    crown: Vec3,
    leaf: &Leafage,
    density: f32,
    loose: f32,
    r: &mut Rng,
) {
    let mesh = canvas.on(leaf.mat);
    // Core: reuses an opaque texel of the first card.
    let (rows, cols) = leaf.core;
    let base = mesh.vertices.len() as u32;
    let opaque = Vec2::splat(0.25);
    for i in 0..=rows {
        for k in 0..=cols {
            let (phi, a) = (PI * i as f32 / rows as f32, TAU * k as f32 / cols as f32);
            let d = Vec3::new(phi.sin() * a.sin(), -phi.cos(), phi.sin() * a.cos());
            let t = leaf.shade * (0.62 + 0.22 * (d.y * 0.5 + 0.5));
            mesh.vertex(
                center + d * radii * 0.72,
                d,
                opaque,
                [t.x, t.y, t.z, loose * 0.25],
            );
        }
    }
    let stride = cols + 1;
    for i in 0..rows {
        for k in 0..cols {
            let a = base + i * stride + k;
            // One of the triangles is empty at the poles.
            if i > 0 {
                mesh.triangle(a, a + 1, a + 1 + stride);
            }
            if i + 1 < rows {
                mesh.triangle(a, a + 1 + stride, a + stride);
            }
        }
    }
    let area = 4.0 * PI * ((radii.x * radii.y + radii.y * radii.z + radii.x * radii.z) / 3.0);
    let count = (area / (leaf.card * leaf.card) * density).round().max(6.0) as usize;
    for i in 0..count {
        // Even cover by a spherical spiral with some noise.
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        let a = i as f32 * 2.399_963 + r.range(-0.3, 0.3);
        let s = (1.0 - y * y).max(0.0).sqrt();
        let d = Vec3::new(a.sin() * s, y, a.cos() * s);
        let position = center + d * radii * r.range(0.84, 1.02);
        let facing = (d + r.in_sphere() * 0.55).normalize_or(d);
        let roll = r.range(0.0, TAU);
        let q = Quat::from_rotation_arc(Vec3::Z, facing) * Quat::from_rotation_z(roll);
        let size = leaf.card * r.range(0.78, 1.18);
        let (right, up) = (q * Vec3::X * size, q * Vec3::Y * size);
        let corners = [-right - up, right - up, right + up, up - right].map(|o| position + o);
        let normals = corners.map(|p| {
            let own = ((p - center) / radii).normalize_or(d);
            let whole = (p - crown).normalize_or(d);
            (own * 0.65 + whole * 0.45 + Vec3::Y * 0.12).normalize_or(d)
        });
        let speck = r.range(0.92, 1.06);
        let tints = corners.map(|p| {
            let h = ((p.y - center.y) / radii.y * 0.5 + 0.5).clamp(0.0, 1.0);
            let out = ((p - crown).dot(d) * 0.12 + 0.75).clamp(0.55, 1.0);
            leaf.shade
                .lerp(leaf.light, smoothstep(0.02, 0.95, h * 0.75 + 0.25 * out))
                * speck
        });
        card(mesh, position, right, up, i % 4, normals, tints, [loose; 4]);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TreeSpec {
    pub species: Species,
    pub height: f32,
    pub crown: f32,
    pub trunk: f32,
    /// Sideways drift of the top.
    pub lean: Vec3,
    /// Height below which nothing leaves the trunk.
    pub clear: f32,
}

/// Tree standing at the origin.
pub fn tree(spec: TreeSpec, seed: u64) -> Canvas {
    let mut r = Rng::new(seed);
    let mut canvas = Canvas::default();
    let leaf = spec.species.leafage();
    let TreeSpec {
        height,
        crown,
        trunk,
        lean,
        clear,
        ..
    } = spec;
    let steps = 10;
    let bend = (r.next_u64() & 0xffff) as u32;
    let trunk_top = if spec.species == Species::Poplar {
        0.92
    } else {
        0.72
    };
    let path: Vec<Vec3> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let y = height * trunk_top * t;
            let wobble = Vec3::new(
                noise3(Vec3::Y * y * 0.45, bend),
                0.0,
                noise3(Vec3::Y * y * 0.45, bend + 3),
            );
            let free = smoothstep(clear * 0.5, clear * 1.5 + 0.5, y);
            Vec3::Y * (y - 0.3 * (1.0 - t)) + lean * t * t + wobble * trunk * 2.2 * free
        })
        .collect();
    let bark = |v: f32| move |_: Vec3, t: f32| [v, v * (0.98 + 0.02 * t), v * 0.96, 1.0];
    let tone = if spec.species == Species::Blossom {
        0.92
    } else {
        0.82
    };
    let flare = move |t: f32| trunk * (1.0 - 0.62 * t) * (1.0 + 0.55 * (-t * 16.0).exp());
    sweep(canvas.on(Mat::Bark), &path, 9, flare, bark(tone));
    for i in 0..5 {
        // Surface roots hug the ground.
        let a = i as f32 / 5.0 * TAU + r.range(-0.3, 0.3);
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let reach = trunk * r.range(2.2, 3.2);
        let knee = [
            d * trunk * 0.6 + Vec3::Y * trunk * 1.1,
            d * trunk * 1.25 + Vec3::Y * trunk * 0.35,
            d * reach - Vec3::Y * trunk * 0.4,
        ];
        sweep(
            canvas.on(Mat::Bark),
            &knee,
            5,
            |t| trunk * 0.36 * (1.0 - 0.7 * t),
            bark(tone * 0.92),
        );
    }
    let sample = |t: f32| {
        let f = (t * steps as f32).clamp(0.0, steps as f32 - 0.001);
        path[f as usize].lerp(path[f as usize + 1], f.fract())
    };
    let crown_center = sample(1.0) + Vec3::Y * (height * (1.0 - trunk_top) * 0.15);
    if spec.species == Species::Poplar {
        let layers = 7;
        for i in 0..layers {
            let t = i as f32 / (layers - 1) as f32;
            let c = sample(0.22 + 0.76 * t) + Vec3::Y * height * 0.05 * t;
            let w = crown * (0.55 + 0.75 * (t * PI * 0.86 + 0.32).sin()) * (1.0 - 0.45 * t);
            let radii = Vec3::new(w, height * 0.115, w);
            clump(
                &mut canvas,
                c,
                radii,
                sample(0.6),
                &leaf,
                0.75,
                0.25 + 0.35 * t,
                &mut r,
            );
        }
        return canvas;
    }
    let arms = 6;
    let mut blobs = vec![(crown_center + Vec3::Y * crown * 0.30, crown * 0.56)];
    for i in 0..arms {
        let a = (i as f32 + r.range(-0.25, 0.25)) / arms as f32 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let start_t = r
            .range(0.55, 0.92)
            .max((clear / (height * trunk_top)).min(0.95));
        let from = sample(start_t);
        let spread = crown * r.range(0.55, 0.78);
        let to = crown_center + d * spread + Vec3::Y * crown * r.range(-0.30, 0.16);
        let mid = from.lerp(to, 0.5) + Vec3::Y * crown * 0.10;
        let q: Vec<Vec3> = (0..=6)
            .map(|k| {
                let t = k as f32 / 6.0;
                from.lerp(mid, t).lerp(mid.lerp(to, t), t)
            })
            .collect();
        let thick = trunk * (1.0 - 0.6 * start_t) * 0.62;
        sweep(
            canvas.on(Mat::Bark),
            &q,
            6,
            |t| thick * (1.0 - 0.75 * t),
            bark(tone * 0.95),
        );
        blobs.push((to, crown * r.range(0.38, 0.52)));
        if i % 2 == 0 {
            let twig = to + d * crown * 0.34 - Vec3::Y * crown * r.range(0.10, 0.26);
            blobs.push((twig, crown * r.range(0.24, 0.32)));
        }
    }
    for (c, radius) in blobs {
        let radii = Vec3::new(radius, radius * r.range(0.66, 0.80), radius);
        clump(
            &mut canvas,
            c,
            radii,
            crown_center,
            &leaf,
            0.62,
            0.45,
            &mut r,
        );
    }
    canvas
}

/// Rounded shrub up to `size` metres wide.
pub fn bush(size: f32, blossom: bool, seed: u64) -> Canvas {
    let mut r = Rng::new(seed);
    let mut canvas = Canvas::default();
    let mut leaf = if blossom {
        Species::Blossom.leafage()
    } else {
        Species::Broadleaf.leafage()
    };
    leaf.card = size * 0.24;
    leaf.core = (3, 6);
    let center = Vec3::Y * size * 0.12;
    for i in 0..4 {
        let a = i as f32 / 4.0 * TAU + r.range(-0.4, 0.4);
        let k = if i == 0 { 0.0 } else { 0.26 };
        let c = center + Vec3::new(a.cos() * k, 0.10 * (i == 0) as i32 as f32, a.sin() * k) * size;
        let radius = size * r.range(0.22, 0.32);
        clump(
            &mut canvas,
            c,
            Vec3::new(radius, radius * 0.78, radius),
            center - Vec3::Y * size * 0.2,
            &leaf,
            0.75,
            0.18,
            &mut r,
        );
    }
    canvas
}

/// Upright cards of the `plants` atlas crossing at the origin (reeds, ferns).
pub fn tuft(index: usize, width: f32, height: f32, cards: usize, seed: u64) -> Canvas {
    let mut r = Rng::new(seed);
    let mut canvas = Canvas::default();
    let mesh = canvas.on(Mat::Plants);
    for i in 0..cards {
        let a = (i as f32 + r.range(-0.2, 0.2)) / cards as f32 * PI;
        let right = Vec3::new(a.cos(), 0.0, a.sin()) * width * 0.5 * r.range(0.85, 1.1);
        let h = height * r.range(0.85, 1.1);
        let offset = Vec3::new(r.range(-0.12, 0.12), 0.0, r.range(-0.12, 0.12)) * width;
        let up = Vec3::Y * h * 0.5 + Vec3::new(r.range(-0.06, 0.06), 0.0, r.range(-0.06, 0.06)) * h;
        let (low, high) = (Vec3::new(0.52, 0.58, 0.46), Vec3::new(1.0, 1.0, 0.9));
        card(
            mesh,
            offset + up,
            right,
            up,
            index,
            [Vec3::Y; 4],
            [low, low, high, high],
            [0.0, 0.0, 0.5, 0.5],
        );
    }
    canvas
}

/// A clump with a crown of arched fronds and lanceolate leaves below them.
/// Alpha is the wind lever, zero at the root and longest on the outer tips.
pub fn understory(seed: u64, fronds: usize, leaves: usize, flowers: usize) -> Canvas {
    let mut canvas = Canvas::default();
    let mesh = canvas.on(Mat::Plants);
    let mut r = Rng::new(seed);
    let (a, b) = cell(1);
    // On small offsets the fan is still short. Two sections describe the
    // curve, reserving the denser mesh for the mature crowns.
    let rows = if fronds > 2 { 3 } else { 2 };
    for i in 0..fronds {
        let yaw = i as f32 * 2.39996 + r.range(-0.25, 0.25);
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let right = Vec3::Y.cross(dir);
        let reach = r.range(0.26, 0.55);
        let rise = r.range(0.35, 0.67) - 0.35 * reach;
        let span = r.range(0.24, 0.40);
        let tint = Vec3::new(0.72, 0.89, 1.03) * r.range(0.80, 1.08);
        // Curl the fan away from the stem. Two halves meet at a raised midrib.
        for row in 0..=rows {
            let t = row as f32 / rows as f32;
            let p = dir * reach * t * t + Vec3::Y * rise * t * (2.25 - 1.45 * t);
            let n = dir * (rise * (2.25 - 2.90 * t)) - Vec3::Y * (2.0 * reach * t);
            let bases = mesh.vertices.len() as u32;
            for side in [-1.0f32, 0.0, 1.0] {
                let normal = (n + right * side * 0.18).normalize();
                let q = p + right * side * span - dir * (side.abs() * 0.075);
                let uv = a + (b - a) * Vec2::new(0.5 + 0.5 * side, 1.0 - t);
                let c = tint * (0.33 + 0.88 * t);
                mesh.vertex(q, normal, uv, c.extend(t * 0.45).to_array());
            }
            if row > 0 {
                for j in bases..bases + 2 {
                    mesh.quad(j - 3, j - 2, j + 1, j);
                }
            }
        }
    }
    // An opaque green sample at the centre of the second lily pad.
    let green = Vec2::new(0.36, 0.81);
    for i in 0..leaves {
        let yaw = i as f32 * 2.39996;
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let right = Vec3::Y.cross(dir);
        let width = r.range(0.036, 0.082);
        let reach = r.range(0.21, 0.48);
        let h = r.range(0.12, 0.26);
        let tip = dir * reach + Vec3::Y * h * r.range(0.31, 1.27);
        let mid = dir * reach * 0.48 + Vec3::Y * h;
        let tint = Vec3::new(r.range(0.86, 1.32), 1.17, r.range(0.84, 1.25));
        let mut v = |p, n, light, bend| {
            let rgb: Vec3 = tint * light;
            mesh.vertex(p, n, green, rgb.extend(bend).to_array())
        };
        let root = v(Vec3::ZERO, -dir, 0.29, 0.0);
        let ridge = v(mid, Vec3::Y, 1.16, 0.20);
        let end = v(tip, (Vec3::Y + dir).normalize(), 0.94, 0.36);
        let mut side = |d: Vec3| {
            v(
                mid + (d - Vec3::Y * 0.45) * width,
                (Vec3::Y + d).normalize(),
                0.74,
                0.20,
            )
        };
        let (left, right) = (side(-right), side(right));
        // Split each side from its margin to the rib so the tip can droop.
        mesh.quad(left, end, ridge, root);
        mesh.quad(right, root, ridge, end);
    }
    for i in 0..flowers {
        let yaw = i as f32 * 2.39996;
        let d = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let head = Vec3::Y * r.range(0.33, 0.59) + d * r.range(0.15, 0.32);
        let right = Vec3::Y.cross(d);
        let stem = [(-1., false), (1., false), (1., true), (-1., true)].map(|(s, high)| {
            let p = if high { head } else { Vec3::ZERO };
            let w = if high { 0.45 } else { 0.0 };
            mesh.vertex(p + right * (s * 0.004), d, green, [0.72, 0.91, 0.78, w])
        });
        mesh.quad(stem[0], stem[1], stem[2], stem[3]);
        // Turn the blossom towards the sky on a shallow cup.
        let up = (Vec3::Y + d * r.range(0.4, 1.2)).normalize();
        let radius = r.range(0.055, 0.092);
        let paint = [1.0, 0.90, 1.0, 0.45];
        let center = mesh.vertex(head, up, Vec2::splat(0.75), paint);
        for j in 0..=6 {
            let uv = Vec2::from_angle(j as f32 * TAU / 6.0);
            let ray = right * uv.x + right.cross(up) * uv.y;
            let p = head + (ray + up * 0.42) * radius;
            let v = mesh.vertex(p, (up - ray * 0.40).normalize(), 0.75 + uv * 0.248, paint);
            if j > 0 {
                mesh.triangle(center, v, v - 1);
            }
        }
    }
    canvas
}

/// Group of lily pads floating at the origin; some carry a lotus.
pub fn lilies(size: f32, seed: u64) -> Canvas {
    let mut r = Rng::new(seed);
    let mut canvas = Canvas::default();
    let mesh = canvas.on(Mat::Plants);
    for i in 0..3 {
        let a = r.range(0.0, TAU);
        let c = Vec3::new(
            r.range(-0.7, 0.7) * size,
            0.015 + i as f32 * 0.004,
            r.range(-0.7, 0.7) * size,
        );
        let right = Vec3::new(a.cos(), 0.0, a.sin()) * size * r.range(0.45, 0.6);
        let up = Vec3::Y.cross(right);
        card(
            mesh,
            c,
            right,
            up,
            2,
            [Vec3::Y; 4],
            [Vec3::splat(r.range(0.8, 1.0)); 4],
            [0.0; 4],
        );
    }
    for _ in 0..2 {
        let c = Vec3::new(r.range(-0.6, 0.6) * size, 0.10, r.range(-0.6, 0.6) * size);
        let s = size * 0.17;
        card(
            mesh,
            c,
            Vec3::X * s,
            Vec3::NEG_Z * s,
            3,
            [Vec3::Y; 4],
            [Vec3::ONE; 4],
            [0.0; 4],
        );
        for k in 0..3 {
            let a = k as f32 / 3.0 * PI;
            let right = Vec3::new(a.cos(), 0.0, a.sin()) * s * 0.8;
            card(
                mesh,
                c + Vec3::Y * s * 0.15,
                right,
                Vec3::Y * s * 0.55,
                3,
                [Vec3::Y; 4],
                [Vec3::new(1.0, 0.94, 0.96); 4],
                [0.0; 4],
            );
        }
    }
    canvas
}

/// Strands hanging from a ledge. `out` points away from the wall.
pub fn ivy_curtain(
    canvas: &mut Canvas,
    top: Vec3,
    out: Vec3,
    width: f32,
    length: f32,
    r: &mut Rng,
) {
    let right = Vec3::Y.cross(out).normalize_or(Vec3::X);
    let count = (width / 0.30).round().max(2.0) as usize;
    let lead = r.range(-0.5, 0.5);
    for i in 0..count {
        let across = (i as f32 + r.range(0.2, 0.8)) / count as f32 * 2.0 - 1.0;
        // One bunch reaches the full length, the others fall short of it by chance and distance.
        let reach = (1.0 - 0.62 * (across - lead).abs().powf(0.8)) * r.range(0.72, 1.05);
        let hang = (length * reach).max(0.35);
        let start = top + right * across * width * 0.5 + out * r.range(0.0, 0.07);
        // Long growth is a relay of shoots; a single card would be stretched.
        let shoots = (hang / 2.2).ceil() as usize;
        for k in 0..shoots {
            let from = k as f32 / shoots as f32 * 0.85;
            let to = ((k + 1) as f32 / shoots as f32 * 1.1).min(1.0);
            let p = start + right * r.range(-0.10, 0.10) * k as f32
                - Vec3::Y * hang * from
                - out * 0.03 * k as f32;
            ivy_shoot(canvas.on(Mat::Ivy), p, out, (hang * (to - from), from), r);
        }
    }
    // Leaves that spill over the edge the growth hangs from.
    for i in 0..count {
        let x = (i as f32 + r.unit()) / count as f32 - 0.5;
        let s = r.range(0.22, 0.34) * width.clamp(0.8, 1.4);
        let p = top
            + right * x * width * 1.1
            + out * r.range(0.04, 0.12)
            + Vec3::Y * r.range(-0.12, 0.04);
        let q = Quat::from_rotation_arc(Vec3::Z, (out + Vec3::Y * r.range(0.1, 0.6)).normalize())
            * Quat::from_rotation_z(r.range(-0.6, 0.6));
        let tint = Vec3::new(1.0, 1.0, 0.88) * r.range(0.82, 1.05);
        let normal = (out * 0.7 + Vec3::Y * 0.6).normalize();
        card(
            canvas.on(Mat::Ivy),
            p,
            q * Vec3::X * s,
            q * Vec3::Y * s * 0.8,
            2 + i % 2,
            [normal; 4],
            [tint * 0.86, tint * 0.86, tint, tint],
            [0.08; 4],
        );
    }
}

/// One hanging shoot of leaves. `hang` is its length and where in the whole growth it starts (0..1).
fn ivy_shoot(mesh: &mut Mesh, top: Vec3, out: Vec3, hang: (f32, f32), r: &mut Rng) {
    const STRANDS: usize = 4;
    let (length, from) = hang;
    let turn = Quat::from_rotation_y(r.range(-0.55, 0.55));
    let (out, right) = (turn * out, turn * Vec3::Y.cross(out).normalize_or(Vec3::X));
    let (a, b) = cell((r.unit() * 2.0) as usize);
    let column = (b.x - a.x) / STRANDS as f32;
    let u0 = a.x + column * (r.unit() * STRANDS as f32).floor();
    let flip = r.unit() < 0.5;
    let half = (length * 0.155).clamp(0.17, 0.32);
    let (drift, bow) = (r.range(-0.12, 0.12) * length, r.range(0.10, 0.20));
    let tint = r.range(0.80, 1.05);
    let rows = 4;
    let base = mesh.vertices.len() as u32;
    for i in 0..=rows {
        let t = i as f32 / rows as f32;
        // Leaves the stone, then hangs plumb.
        let p = top
            + out * (0.03 + bow * smoothstep(0.0, 0.6, t))
            + right * drift * t * t
            + Vec3::Y * (0.05 - length * t);
        let shade = tint * (1.0 - 0.16 * t);
        for side in [-1.0f32, 1.0] {
            // The normals wrap around the bunch, which gives it body in the light.
            let n = (out + Vec3::Y * 0.35 + right * side * 0.55).normalize();
            let u = if (side > 0.0) != flip {
                u0 + column
            } else {
                u0
            };
            let v = a.y + (b.y - a.y) * t;
            mesh.vertex(
                p + right * half * side,
                n,
                Vec2::new(u, v),
                [shade, shade, shade * 0.92, 0.42 * (from + (1.0 - from) * t)],
            );
        }
        if i > 0 {
            let k = base + i * 2;
            mesh.quad(k, k + 1, k - 1, k - 2);
        }
    }
}

/// Ivy climbing a wall: crooked stems fan out from below `center` and carry overlapping leaves.
pub fn ivy_patch(canvas: &mut Canvas, center: Vec3, out: Vec3, size: f32, r: &mut Rng) {
    let right = Vec3::Y.cross(out).normalize_or(Vec3::X);
    let up = out.cross(right);
    let foot = center - up * size * 0.75;
    let normal = (out * 0.8 + Vec3::Y * 0.45).normalize();
    let stems = (size * 2.0).round().clamp(2.0, 5.0) as usize;
    for i in 0..stems {
        let fan = (i as f32 + 0.5) / stems as f32 * 2.0 - 1.0;
        let length = size * r.range(1.0, 1.7) * (1.0 - 0.35 * fan.abs());
        let steps = (length / 0.26).ceil() as usize;
        let (mut p, mut lean) = (Vec2::new(fan * size * 0.10, 0.0), fan * 0.55);
        let mut stem = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let place = foot + right * p.x + up * p.y;
            stem.push(place + out * 0.02);
            // Dense and wide near the foot, single leaves at the tip.
            let s = (0.46 - 0.22 * t) * r.range(0.85, 1.15) * (0.7 + 0.3 * size.min(1.0));
            let q = Quat::from_rotation_arc(Vec3::Z, (out + r.in_sphere() * 0.22).normalize())
                * Quat::from_rotation_z(r.range(-0.9, 0.9));
            let tint = Vec3::new(1.0, 1.0, 0.88) * r.range(0.70, 1.02);
            let c = place + right * r.range(-0.12, 0.12) + out * r.range(0.04, 0.10);
            let mesh = canvas.on(Mat::Ivy);
            card(
                mesh,
                c,
                q * Vec3::X * s,
                q * Vec3::Y * s,
                2 + (r.unit() * 2.0) as usize,
                [normal; 4],
                [tint * 0.82, tint * 0.82, tint, tint],
                [0.05; 4],
            );
            lean = (lean + r.range(-0.45, 0.45)).clamp(-0.9, 0.9);
            p += Vec2::new(lean.sin(), lean.cos()) * length / steps as f32;
        }
        sweep(
            canvas.on(Mat::Bark),
            &stem,
            4,
            |t| 0.016 * (1.0 - t * 0.7),
            |_, _| [0.7, 0.7, 0.62, 1.0],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understory_has_pinned_roots_and_consistent_leaf_folds() {
        let canvas = understory(0xf02, 2, 9, 3);
        let mesh = &canvas.meshes[&Mat::Plants];
        assert!(mesh.vertices.iter().any(|v| v.color[3] > 0.4));
        for v in &mesh.vertices {
            if v.position[1] == 0.0 {
                assert_eq!(v.color[3], 0.0);
            }
        }
        for tri in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| &mesh.vertices[tri[i] as usize]);
            let [p, q, r] = [a, b, c].map(|v| Vec3::from(v.position));
            let n = [a, b, c].map(|v| Vec3::from(v.normal)).into_iter().sum();
            assert!((q - p).cross(r - p).dot(n) > 0.0, "{tri:?}");
        }
    }

    #[test]
    fn trees_keep_their_clear_height() {
        let spec = TreeSpec {
            species: Species::Blossom,
            height: 8.0,
            crown: 3.6,
            trunk: 0.4,
            lean: Vec3::ZERO,
            clear: 3.0,
        };
        let canvas = tree(spec, 5);
        let lowest = canvas.meshes[&Mat::Blossom]
            .vertices
            .iter()
            .map(|v| v.position[1])
            .fold(f32::MAX, f32::min);
        assert!(lowest > 2.4, "{lowest}");
        assert!(
            canvas.triangle_count() < 9000,
            "{}",
            canvas.triangle_count()
        );
        for v in canvas.meshes.values().flat_map(|m| &m.vertices) {
            assert!(
                Vec3::from(v.position).is_finite()
                    && (Vec3::from(v.normal).length() - 1.0).abs() < 1e-3
            );
        }
    }

    #[test]
    fn cores_and_strokes_face_the_viewer() {
        let mut mesh = Mesh::default();
        stroke(
            &mut mesh,
            Mat4::IDENTITY,
            &[Vec2::ZERO, Vec2::X],
            0.1,
            false,
        );
        let [a, b, c] =
            [0, 1, 2].map(|i| Vec3::from(mesh.vertices[mesh.indices[i] as usize].position));
        assert!((b - a).cross(c - a).z > 0.0);
    }
}
