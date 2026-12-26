//! Implicit sculpting for organic shapes (statues, reliefs), meshed with surface nets.

use glam::{Quat, Vec2, Vec3};
use rayon::prelude::*;

use super::mesh::Mesh;

/// Polynomial smooth union with blend radius `k`.
pub fn blend(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

pub fn ellipsoid(p: Vec3, center: Vec3, radii: Vec3) -> f32 {
    let q = p - center;
    let k0 = (q / radii).length();
    let k1 = (q / (radii * radii)).length();
    if k1 < 1e-6 {
        -radii.min_element()
    } else {
        k0 * (k0 - 1.0) / k1
    }
}

/// Capsule whose radius goes from `ra` at `a` to `rb` at `b`.
pub fn limb(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let t = (pa.dot(ba) / ba.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (pa - ba * t).length() - (ra + (rb - ra) * t)
}

pub fn cuboid(p: Vec3, center: Vec3, rotation: Quat, half: Vec3, round: f32) -> f32 {
    let q = (rotation.inverse() * (p - center)).abs() - half + Vec3::splat(round);
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - round
}

/// Flat leaf or feather lying in the plane of `along`/`side`: pointed at `tip`.
pub fn feather(p: Vec3, root: Vec3, tip: Vec3, face: Vec3, width: f32, thickness: f32) -> f32 {
    let along = tip - root;
    let length = along.length();
    let d = along / length;
    let n = (face - d * face.dot(d)).normalize_or(d.any_orthonormal_vector());
    let s = d.cross(n);
    let q = p - root;
    let t = (q.dot(d) / length).clamp(0.0, 1.0);
    // Widest at 60 % of the length, rounded tip.
    let w = width
        * (0.35 + 0.65 * (t * 1.35).min(1.0))
        * (1.0 - ((t - 0.62).max(0.0) / 0.38).powi(3)).max(0.02);
    let along_excess = (q.dot(d) - length * t).abs();
    let across = Vec2::new(
        (q.dot(s).abs() - w).max(0.0),
        (q.dot(n).abs() - thickness).max(0.0),
    );
    let inside = (q.dot(s).abs() - w)
        .max(q.dot(n).abs() - thickness)
        .min(0.0);
    (across.length_squared() + along_excess * along_excess).sqrt() + inside
}

/// Meshes the zero level of `f` inside a box. Colours are white; UVs are left to triplanar mapping.
pub fn surface(min: Vec3, max: Vec3, cell: f32, f: &(dyn Fn(Vec3) -> f32 + Sync)) -> Mesh {
    let dims = ((max - min) / cell).ceil().as_uvec3() + 1;
    let (nx, ny, nz) = (dims.x as usize, dims.y as usize, dims.z as usize);
    let at = |x: usize, y: usize, z: usize| min + Vec3::new(x as f32, y as f32, z as f32) * cell;
    let values: Vec<f32> = (0..nz)
        .into_par_iter()
        .flat_map_iter(|z| (0..ny * nx).map(move |i| (i % nx, i / nx, z)))
        .map(|(x, y, z)| f(at(x, y, z)))
        .collect();
    let value = |x: usize, y: usize, z: usize| values[(z * ny + y) * nx + x];
    let mut mesh = Mesh::default();
    let mut ids = vec![u32::MAX; values.len()];
    for z in 0..nz - 1 {
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let corner = |i: usize| (x + (i & 1), y + (i >> 1 & 1), z + (i >> 2));
                let v: [f32; 8] = std::array::from_fn(|i| {
                    let (a, b, c) = corner(i);
                    value(a, b, c)
                });
                let inside = v.iter().filter(|d| **d < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                for i in 0..8usize {
                    for bit in [1usize, 2, 4] {
                        let j = i | bit;
                        if j != i && (v[i] < 0.0) != (v[j] < 0.0) {
                            let t = v[i] / (v[i] - v[j]);
                            let ((ax, ay, az), (bx, by, bz)) = (corner(i), corner(j));
                            sum += at(ax, ay, az).lerp(at(bx, by, bz), t);
                            count += 1.0;
                        }
                    }
                }
                ids[(z * ny + y) * nx + x] =
                    mesh.vertex(sum / count, Vec3::Y, Vec2::ZERO, [1.0; 4]);
            }
        }
    }
    let cell_id = |x: usize, y: usize, z: usize| ids[(z * ny + y) * nx + x];
    for z in 1..nz - 1 {
        for y in 1..ny - 1 {
            for x in 1..nx - 1 {
                let here = value(x, y, z) < 0.0;
                let mut face = |other: bool, q: [u32; 4]| {
                    if here == other || q.contains(&u32::MAX) {
                        return;
                    }
                    if here {
                        mesh.quad(q[0], q[1], q[2], q[3]);
                    } else {
                        mesh.quad(q[3], q[2], q[1], q[0]);
                    }
                };
                let (a, b, c) = (x - 1, y - 1, z - 1);
                face(
                    value(x + 1, y, z) < 0.0,
                    [
                        cell_id(x, b, c),
                        cell_id(x, y, c),
                        cell_id(x, y, z),
                        cell_id(x, b, z),
                    ],
                );
                face(
                    value(x, y + 1, z) < 0.0,
                    [
                        cell_id(a, y, c),
                        cell_id(a, y, z),
                        cell_id(x, y, z),
                        cell_id(x, y, c),
                    ],
                );
                face(
                    value(x, y, z + 1) < 0.0,
                    [
                        cell_id(a, b, z),
                        cell_id(x, b, z),
                        cell_id(x, y, z),
                        cell_id(a, y, z),
                    ],
                );
            }
        }
    }
    let e = cell * 0.35;
    let gradient = |p: Vec3| {
        Vec3::new(
            f(p + Vec3::X * e) - f(p - Vec3::X * e),
            f(p + Vec3::Y * e) - f(p - Vec3::Y * e),
            f(p + Vec3::Z * e) - f(p - Vec3::Z * e),
        ) / (2.0 * e)
    };
    mesh.vertices.par_iter_mut().for_each(|v| {
        let mut p = Vec3::from(v.position);
        // One relaxed Newton step pulls the averaged vertex back onto the surface.
        let g = gradient(p);
        let step = (f(p) / g.length_squared().max(0.25)).clamp(-cell * 0.5, cell * 0.5);
        p -= g * step;
        v.position = p.into();
        v.normal = gradient(p).normalize_or(Vec3::Y).into();
    });
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sphere_is_round_and_faces_out() {
        let mesh = surface(Vec3::splat(-1.3), Vec3::splat(1.3), 0.1, &|p| {
            p.length() - 1.0
        });
        assert!(mesh.indices.len() > 3000);
        for t in mesh.indices.chunks_exact(3) {
            let [a, b, c] =
                [t[0], t[1], t[2]].map(|i| Vec3::from(mesh.vertices[i as usize].position));
            assert!((a.length() - 1.0).abs() < 0.02);
            assert!((b - a).cross(c - a).dot(a) >= 0.0);
        }
    }
}
