//! Surfaces of revolution, tubes and extruded mouldings.

use std::f32::consts::TAU;

use glam::{Mat4, Vec2, Vec3};

use super::mesh::Mesh;

/// How a moulding or band picks its texture row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowUv {
    /// Metres along the length and across the profile.
    World,
    /// The whole profile shows one frieze of the `CarvedTrim` sheet: 0 plait, 1 meander,
    /// 2 vine, 3 lozenges and stars.
    Frieze(u32),
}

impl RowUv {
    /// `t` runs 0 at the bottom to 1 at the top, `across` is the same in metres.
    pub fn v(self, t: f32, across: f32) -> f32 {
        match self {
            RowUv::World => -across,
            RowUv::Frieze(row) => 0.5 * (row as f32 + 1.0 - 0.01 - t * 0.98),
        }
    }
}

/// Emits a `rows x cols` grid with smooth normals. Points are `f(row, col)`; the surface faces the
/// side from which rows go up and columns go right. `closed` joins the last column to the first
/// (which must coincide) for the normals.
fn grid(
    mesh: &mut Mesh,
    rows: usize,
    cols: usize,
    closed: bool,
    point: impl Fn(usize, usize) -> Vec3,
    uv: impl Fn(usize, usize) -> Vec2,
    color: impl Fn(usize, usize) -> [f32; 4],
) {
    let points: Vec<Vec3> = (0..rows * cols)
        .map(|i| point(i / cols, i % cols))
        .collect();
    let p = |r: usize, c: usize| points[r * cols + c];
    let base = mesh.vertices.len() as u32;
    for r in 0..rows {
        for c in 0..cols {
            let (left, right) = if closed {
                (
                    if c == 0 { cols - 2 } else { c - 1 },
                    if c == cols - 1 { 1 } else { c + 1 },
                )
            } else {
                (c.saturating_sub(1), (c + 1).min(cols - 1))
            };
            let (mut across, mut along) = (
                p(r, right) - p(r, left),
                p((r + 1).min(rows - 1), c) - p(r.saturating_sub(1), c),
            );
            // Collapsed rows (tips) borrow the direction of their neighbour.
            if across.length_squared() < 1e-10 {
                let near = if r == 0 { 1.min(rows - 1) } else { r - 1 };
                across = p(near, right) - p(near, left);
            }
            if along.length_squared() < 1e-10 {
                along = Vec3::Y;
            }
            mesh.vertex(
                p(r, c),
                across.cross(along).normalize_or(Vec3::Y),
                uv(r, c),
                color(r, c),
            );
        }
    }
    for r in 0..rows as u32 - 1 {
        for c in 0..cols as u32 - 1 {
            let i = base + r * cols as u32 + c;
            let (a, b, d, e) = (i, i + 1, i + 1 + cols as u32, i + cols as u32);
            let (r, c) = (r as usize, c as usize);
            if p(r, c).distance_squared(p(r, c + 1)) > 1e-10 {
                mesh.triangle(a, b, d);
            }
            if p(r + 1, c).distance_squared(p(r + 1, c + 1)) > 1e-10 {
                mesh.triangle(a, d, e);
            }
        }
    }
}

/// Surface of revolution around local +Y. `profile` holds `(radius, y)` from bottom to top; bends
/// sharper than ~35 degrees become hard edges. `shape(angle, y)` multiplies the radius.
pub fn lathe(
    mesh: &mut Mesh,
    xf: Mat4,
    profile: &[Vec2],
    segments: usize,
    uv: RowUv,
    shape: impl Fn(f32, f32) -> f32,
    color: impl Fn(Vec3) -> [f32; 4],
) {
    let mut start = 0;
    let mut length = vec![0.0f32; profile.len()];
    for i in 1..profile.len() {
        length[i] = length[i - 1] + profile[i].distance(profile[i - 1]);
    }
    let total = length[profile.len() - 1].max(1e-6);
    let widest = profile.iter().map(|p| p.x).fold(0.0, f32::max);
    while start + 1 < profile.len() {
        let mut end = start + 1;
        while end + 1 < profile.len() {
            let (a, b) = (
                (profile[end] - profile[end - 1]).normalize_or_zero(),
                (profile[end + 1] - profile[end]).normalize_or_zero(),
            );
            if a.dot(b) < 0.82 {
                break;
            }
            end += 1;
        }
        let place = |r: usize, c: usize| {
            let angle = c as f32 / segments as f32 * TAU;
            let q = profile[start + r];
            let radius = q.x * shape(angle, q.y);
            xf.transform_point3(Vec3::new(angle.sin() * radius, q.y, angle.cos() * radius))
        };
        grid(
            mesh,
            end - start + 1,
            segments + 1,
            true,
            place,
            |r, c| {
                Vec2::new(
                    c as f32 / segments as f32 * TAU * widest,
                    uv.v(length[start + r] / total, length[start + r]),
                )
            },
            |r, c| color(place(r, c)),
        );
        start = end;
    }
}

/// Tube along `path`; `radius` maps the parameter 0..1 to metres.
pub fn sweep(
    mesh: &mut Mesh,
    path: &[Vec3],
    sides: usize,
    radius: impl Fn(f32) -> f32,
    color: impl Fn(Vec3, f32) -> [f32; 4],
) {
    if path.len() < 2 {
        return;
    }
    let last = path.len() - 1;
    // Parallel transport keeps the tube from twisting.
    let mut frames = Vec::with_capacity(path.len());
    let mut side = (path[1] - path[0])
        .normalize_or(Vec3::Y)
        .any_orthonormal_vector();
    let mut length = vec![0.0f32; path.len()];
    for i in 0..=last {
        let tangent = (path[(i + 1).min(last)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        side = (side - tangent * side.dot(tangent)).normalize_or(tangent.any_orthonormal_vector());
        frames.push((side, tangent.cross(side)));
        if i > 0 {
            length[i] = length[i - 1] + path[i].distance(path[i - 1]);
        }
    }
    let t = |r: usize| r as f32 / last as f32;
    grid(
        mesh,
        path.len(),
        sides + 1,
        true,
        |r, c| {
            let angle = c as f32 / sides as f32 * TAU;
            path[r] + (frames[r].0 * angle.cos() + frames[r].1 * angle.sin()) * radius(t(r))
        },
        |r, c| Vec2::new(c as f32 / sides as f32 * TAU * radius(0.0), -length[r]),
        |r, _| color(path[r], t(r)),
    );
}

/// Path node of a [`moulding`]: position and outward vector (longer than 1 at mitred corners).
pub type Node = (Vec3, Vec3);

/// Horizontal arc around `center`; angle 0 looks at +Z and grows towards +X.
pub fn arc_path(center: Vec3, radius: f32, from: f32, to: f32, steps: usize) -> Vec<Node> {
    (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            let out = Vec3::new(a.sin(), 0.0, a.cos());
            (center + out * radius, out)
        })
        .collect()
}

/// Extrudes a profile of `(outwards, up)` offsets, listed bottom to top, along a path.
pub struct Moulding<'a> {
    pub path: &'a [Node],
    pub profile: &'a [Vec2],
    pub up: Vec3,
    pub uv: RowUv,
    pub color: [f32; 4],
    /// Closes both ends with flat caps.
    pub caps: bool,
}

pub fn moulding(mesh: &mut Mesh, m: &Moulding<'_>) {
    let (path, profile) = (m.path, m.profile);
    if path.len() < 2 || profile.len() < 2 {
        return;
    }
    let direction = path[1].0 - path[0].0;
    let forward = direction.cross(m.up).dot(path[0].1) >= 0.0;
    let nodes: Vec<Node> = if forward {
        path.to_vec()
    } else {
        path.iter().rev().copied().collect()
    };
    let mut along = vec![0.0f32; nodes.len()];
    for i in 1..nodes.len() {
        along[i] = along[i - 1] + nodes[i].0.distance(nodes[i - 1].0);
    }
    let mut across = vec![0.0f32; profile.len()];
    for i in 1..profile.len() {
        across[i] = across[i - 1] + profile[i].distance(profile[i - 1]);
    }
    let total = across[profile.len() - 1].max(1e-6);
    let at = |i: usize, k: usize| nodes[i].0 + nodes[i].1 * profile[k].x + m.up * profile[k].y;
    for k in 0..profile.len() - 1 {
        grid(
            mesh,
            2,
            nodes.len(),
            false,
            |r, c| at(c, k + r),
            |r, c| Vec2::new(along[c], m.uv.v(across[k + r] / total, across[k + r])),
            |_, _| m.color,
        );
    }
    if m.caps {
        for end in [0, nodes.len() - 1] {
            let t =
                (nodes[1].0 - nodes[0].0).normalize_or(Vec3::X) * if end == 0 { -1.0 } else { 1.0 };
            let ids: Vec<u32> = (0..profile.len())
                .map(|k| mesh.vertex(at(end, k), t, profile[k] * Vec2::new(1.0, -1.0), m.color))
                .collect();
            // The profile runs counter-clockwise when its two axes and the cap are right-handed.
            let ahead = nodes[end].1.cross(m.up).dot(t) > 0.0;
            for [a, b, c] in ears(profile) {
                let [a, b, c] = [a, b, c].map(|k| ids[k]);
                if ahead {
                    mesh.triangle(a, b, c)
                } else {
                    mesh.triangle(a, c, b)
                }
            }
        }
    }
}

/// Triangulates a simple polygon that runs counter-clockwise.
fn ears(outline: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut out = Vec::with_capacity(outline.len());
    let turn =
        |a: usize, b: usize, c: usize| (outline[b] - outline[a]).perp_dot(outline[c] - outline[a]);
    while left.len() >= 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
            let inside =
                |p: usize| turn(a, b, p) >= 0.0 && turn(b, c, p) >= 0.0 && turn(c, a, p) >= 0.0;
            turn(a, b, c) > 1e-9
                && !left
                    .iter()
                    .any(|&p| p != a && p != b && p != c && inside(p))
        });
        // Only slivers are left when no corner can be cut.
        let Some(i) = ear else { break };
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outward(mesh: &Mesh, center: impl Fn(Vec3) -> Vec3) -> bool {
        mesh.indices.chunks_exact(3).all(|t| {
            let [a, b, c] =
                [t[0], t[1], t[2]].map(|i| Vec3::from(mesh.vertices[i as usize].position));
            let n = (b - a).cross(c - a);
            let m = (a + b + c) / 3.0;
            let vn = Vec3::from(mesh.vertices[t[0] as usize].normal);
            n.length() < 1e-9 || (n.dot(m - center(m)) > 0.0 && n.dot(vn) > 0.0)
        })
    }

    #[test]
    fn lathe_faces_out() {
        let mut mesh = Mesh::default();
        let profile = [
            Vec2::new(1.0, 0.0),
            Vec2::new(0.8, 1.0),
            Vec2::new(0.8, 2.0),
        ];
        lathe(
            &mut mesh,
            Mat4::IDENTITY,
            &profile,
            16,
            RowUv::World,
            |_, _| 1.0,
            |_| [1.0; 4],
        );
        assert!(outward(&mesh, |m| Vec3::new(0.0, m.y, 0.0)));
    }

    #[test]
    fn sweep_faces_out() {
        let mut mesh = Mesh::default();
        let path: Vec<Vec3> = (0..8)
            .map(|i| Vec3::new(0.0, i as f32 * -0.5, 0.0))
            .collect();
        sweep(&mut mesh, &path, 6, |t| 0.3 * (1.0 - t), |_, _| [1.0; 4]);
        assert!(outward(&mesh, |m| Vec3::new(0.0, m.y, 0.0)));
        assert!(
            mesh.vertices
                .iter()
                .all(|v| Vec3::from(v.normal).is_normalized())
        );
    }

    #[test]
    fn moulding_faces_out_whatever_the_path_direction() {
        for flip in [1.0, -1.0] {
            let path = [
                (Vec3::new(-flip, 0.0, 0.0), Vec3::Z),
                (Vec3::new(flip, 0.0, 0.0), Vec3::Z),
            ];
            let mut mesh = Mesh::default();
            let profile = [Vec2::new(0.1, 0.0), Vec2::new(0.1, 0.5)];
            let m = Moulding {
                path: &path,
                profile: &profile,
                up: Vec3::Y,
                uv: RowUv::World,
                color: [1.0; 4],
                caps: false,
            };
            moulding(&mut mesh, &m);
            assert!(mesh.vertices.iter().all(|v| v.normal[2] > 0.99));
            assert!(outward(&mesh, |m| m - Vec3::Z));
        }
    }
}
