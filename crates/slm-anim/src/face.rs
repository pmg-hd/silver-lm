//! Facial shapes expressed as extra skinning joints.
//!
//! The renderer only receives a matrix palette, so morph targets are converted at load time: every
//! shape gets a few virtual joints that slide with the head along the main directions in which the
//! shape moves its vertices. A vertex that a shape displaces by `d` borrows some of its head weight
//! for the joints whose directions add up to `d`. Skinning is linear in the joint matrices, so the
//! result equals the morph target wherever those directions span the displacement, for any mix of
//! shapes, and costs nothing at run time.

use glam::{Mat3, Mat4, Vec3};
use slm_core::math::Rng;
use slm_core::view::Expression;

use crate::asset::SkinnedPart;
use crate::skeleton::Skeleton;

/// Named per-vertex displacements of one primitive.
pub(crate) type MorphTargets = Vec<(String, Vec<Vec3>)>;

const SHAPES: [&str; 5] = ["blink", "smile", "focus", "pain", "mouth_open"];
/// Virtual joints per shape.
const DIRECTIONS: usize = 6;
/// Displacements below this are numerical noise.
const EPSILON: f32 = 2e-5;

#[derive(Clone, Copy, Debug)]
struct FaceJoint {
    shape: usize,
    /// Translation in bind space at full weight.
    offset: Vec3,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct FaceRig {
    joints: Vec<FaceJoint>,
    head: usize,
}

impl FaceRig {
    /// Rewrites the influences of every vertex moved by a known shape.
    pub fn build(skeleton: &Skeleton, head: usize, parts: &mut [SkinnedPart]) -> Self {
        let mut directions: Vec<(usize, Vec3)> = Vec::new();
        let mut ranges = [(0, 0); SHAPES.len()];
        for (shape, name) in SHAPES.iter().enumerate() {
            let offsets: Vec<Vec3> = parts
                .iter()
                .flat_map(|p| p.morphs.iter().filter(|(n, _)| matches_shape(n, name)))
                .flat_map(|(_, offsets)| offsets.iter().copied().filter(|d| d.length() > EPSILON))
                .collect();
            let start = directions.len();
            directions.extend(main_directions(&offsets).into_iter().map(|d| (shape, d)));
            ranges[shape] = (start, directions.len());
        }
        if directions.is_empty() {
            return Self {
                joints: Vec::new(),
                head,
            };
        }

        // Coefficients of every displaced vertex, in metres along the chosen directions.
        let mut edits = Vec::new();
        let mut largest = 0.0f32;
        for (p, part) in parts.iter().enumerate() {
            for v in 0..part.mesh.vertices.len() {
                let mut moved: Vec<(usize, Vec3)> = SHAPES
                    .iter()
                    .enumerate()
                    .filter_map(|(shape, name)| {
                        let (_, offsets) =
                            part.morphs.iter().find(|(n, _)| matches_shape(n, name))?;
                        (offsets[v].length() > EPSILON).then_some((shape, offsets[v]))
                    })
                    .collect();
                if moved.is_empty() {
                    continue;
                }
                moved.sort_by(|a, b| b.1.length().total_cmp(&a.1.length()));
                // Three influences are available next to the head: one shape can use them all.
                let slots: &[usize] = match moved.len() {
                    1 => &[3],
                    2 => &[2, 1],
                    _ => &[1, 1, 1],
                };
                let mut influences = Vec::new();
                for (&(shape, offset), &slots) in moved.iter().zip(slots) {
                    let (start, end) = ranges[shape];
                    let basis: Vec<Vec3> = directions[start..end].iter().map(|&(_, d)| d).collect();
                    let fitted = fit(&basis, offset, slots);
                    influences.extend(fitted.into_iter().map(|(i, c)| (start + i, c)));
                }
                largest = largest.max(influences.iter().map(|&(_, c)| c).sum());
                edits.push((p, v, influences));
            }
        }

        // Every joint travels `reach` metres at full weight so that coefficients stay below one.
        let reach = largest * 1.25;
        for (p, v, influences) in edits {
            let vertex = &mut parts[p].mesh.vertices[v];
            let borrowed: f32 = influences.iter().map(|&(_, c)| c / reach).sum();
            // Keep the strongest original influence of the vertex: face meshes follow the head.
            vertex.joints = [head as u16, 0, 0, 0];
            vertex.weights = [1.0 - borrowed, 0.0, 0.0, 0.0];
            for (slot, (joint, coefficient)) in influences.into_iter().enumerate() {
                vertex.joints[slot + 1] = (skeleton.joint_count() + joint) as u16;
                vertex.weights[slot + 1] = coefficient / reach;
            }
        }
        let joints = directions
            .into_iter()
            .map(|(shape, d)| FaceJoint {
                shape,
                offset: d * reach,
            })
            .collect();
        Self { joints, head }
    }

    pub fn joint_count(&self) -> usize {
        self.joints.len()
    }

    /// Appends the virtual joints. `palette` already holds the skeleton.
    pub fn append(&self, palette: &mut Vec<Mat4>, expression: &Expression) {
        let head = palette[self.head];
        let weights = [
            expression.blink,
            expression.smile,
            expression.focus,
            expression.pain,
            expression.mouth_open,
        ];
        for joint in &self.joints {
            let weight = weights[joint.shape].clamp(0.0, 1.0);
            palette.push(head * Mat4::from_translation(joint.offset * weight));
        }
    }
}

fn matches_shape(target: &str, shape: &str) -> bool {
    target.eq_ignore_ascii_case(shape)
}

/// Up to [`DIRECTIONS`] unit vectors that span the given displacements (weighted k-means on the
/// sphere, seeded with the farthest directions).
fn main_directions(offsets: &[Vec3]) -> Vec<Vec3> {
    let Some(first) = offsets
        .iter()
        .copied()
        .max_by(|a, b| a.length().total_cmp(&b.length()))
    else {
        return Vec::new();
    };
    let mut centers = vec![first.normalize()];
    while centers.len() < DIRECTIONS {
        let distance = |d: &Vec3| {
            centers
                .iter()
                .map(|c| 1.0 - c.dot(d.normalize()))
                .fold(f32::MAX, f32::min)
        };
        let far = offsets
            .iter()
            .max_by(|a, b| (distance(a) * a.length()).total_cmp(&(distance(b) * b.length())));
        match far {
            Some(d) if distance(d) > 0.02 => centers.push(d.normalize()),
            _ => break,
        }
    }
    for _ in 0..12 {
        let mut sums = vec![Vec3::ZERO; centers.len()];
        for d in offsets {
            let direction = d.normalize();
            let nearest = (0..centers.len()).max_by(|&a, &b| {
                centers[a]
                    .dot(direction)
                    .total_cmp(&centers[b].dot(direction))
            });
            sums[nearest.unwrap_or(0)] += *d;
        }
        for (center, sum) in centers.iter_mut().zip(&sums) {
            *center = sum.normalize_or(*center);
        }
    }
    centers
}

/// Best non-negative combination of at most `slots` basis vectors.
fn fit(basis: &[Vec3], target: Vec3, slots: usize) -> Vec<(usize, f32)> {
    let mut best: (f32, Vec<(usize, f32)>) = (target.length_squared(), Vec::new());
    let mut consider = |candidate: Vec<(usize, f32)>| {
        if candidate.iter().any(|&(_, c)| c < 0.0 || !c.is_finite()) {
            return;
        }
        let sum: Vec3 = candidate.iter().map(|&(i, c)| basis[i] * c).sum();
        let error = (target - sum).length_squared();
        // A longer combination must earn its place.
        if error < best.0 * 0.98 - 1e-14 {
            best = (error, candidate);
        }
    };
    for (i, axis) in basis.iter().enumerate() {
        consider(vec![(i, axis.dot(target))]);
    }
    if slots >= 2 {
        for i in 0..basis.len() {
            for j in i + 1..basis.len() {
                let (a, b) = (basis[i], basis[j]);
                let k = a.dot(b);
                let det = 1.0 - k * k;
                if det > 0.01 {
                    let (x, y) = (a.dot(target), b.dot(target));
                    consider(vec![(i, (x - k * y) / det), (j, (y - k * x) / det)]);
                }
            }
        }
    }
    if slots >= 3 {
        for i in 0..basis.len() {
            for j in i + 1..basis.len() {
                for k in j + 1..basis.len() {
                    let m = Mat3::from_cols(basis[i], basis[j], basis[k]);
                    if m.determinant().abs() > 0.05 {
                        let c = m.inverse() * target;
                        consider(vec![(i, c.x), (j, c.y), (k, c.z)]);
                    }
                }
            }
        }
    }
    best.1
}

/// Automatic blinking: irregular intervals, now and then a double blink.
#[derive(Clone, Debug)]
pub(crate) struct Blinker {
    rng: Rng,
    /// Time until the next blink starts.
    wait: f32,
    /// Time since the current blink started.
    phase: f32,
}

const BLINK_CLOSE: f32 = 0.06;
const BLINK_HOLD: f32 = 0.04;
const BLINK_OPEN: f32 = 0.13;

impl Blinker {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let wait = rng.range(0.5, 4.0);
        Self {
            rng,
            wait,
            phase: f32::MAX,
        }
    }

    /// Returns the eyelid closure, 0..1.
    pub fn update(&mut self, dt: f32) -> f32 {
        self.wait -= dt;
        self.phase = (self.phase + dt).min(1e6);
        if self.wait <= 0.0 {
            self.phase = 0.0;
            self.wait = if self.rng.unit() < 0.18 {
                0.3
            } else {
                self.rng.range(1.6, 6.0)
            };
        }
        let t = self.phase;
        if t < BLINK_CLOSE {
            t / BLINK_CLOSE
        } else if t < BLINK_CLOSE + BLINK_HOLD {
            1.0
        } else {
            let open = ((t - BLINK_CLOSE - BLINK_HOLD) / BLINK_OPEN).min(1.0);
            (1.0 - open) * (1.0 - open)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slm_core::material::Material;
    use slm_core::mesh::{MeshPart, SkinnedVertex};

    use crate::skeleton::Joint;

    fn head_only() -> Skeleton {
        let (skeleton, _) = Skeleton::new(vec![Joint {
            name: "Head".into(),
            parent: None,
            translation: Vec3::ZERO,
            rotation: glam::Quat::IDENTITY,
            inverse_bind: Mat4::IDENTITY,
        }]);
        skeleton
    }

    fn part(morphs: MorphTargets) -> SkinnedPart {
        let n = morphs[0].1.len();
        let vertices = (0..n)
            .map(|i| SkinnedVertex {
                position: [i as f32 * 0.01, 0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                smooth_normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                color: [1.0; 4],
                joints: [0; 4],
                weights: [1.0, 0.0, 0.0, 0.0],
            })
            .collect();
        SkinnedPart {
            mesh: MeshPart {
                vertices,
                indices: vec![],
                material: Material::default(),
            },
            morphs,
        }
    }

    fn skin(vertex: &SkinnedVertex, palette: &[Mat4]) -> Vec3 {
        (0..4)
            .map(|i| {
                palette[vertex.joints[i] as usize].transform_point3(vertex.position.into())
                    * vertex.weights[i]
            })
            .sum()
    }

    #[test]
    fn virtual_joints_reproduce_the_morph_targets() {
        let blink = vec![
            Vec3::new(0.0, -0.012, 0.001),
            Vec3::new(0.001, -0.009, 0.0),
            Vec3::new(0.0, 0.003, 0.0),
            Vec3::new(-0.004, -0.002, 0.003),
        ];
        let smile = vec![
            Vec3::ZERO,
            Vec3::new(0.004, 0.006, 0.0),
            Vec3::new(-0.004, 0.006, 0.001),
            Vec3::ZERO,
        ];
        let mut parts = [part(vec![
            ("blink".into(), blink.clone()),
            ("smile".into(), smile.clone()),
        ])];
        let skeleton = head_only();
        let rig = FaceRig::build(&skeleton, 0, &mut parts);

        let expression = Expression {
            blink: 0.6,
            smile: 0.9,
            ..Default::default()
        };
        let head = Mat4::from_rotation_translation(
            glam::Quat::from_rotation_y(0.7),
            Vec3::new(1.0, 2.0, 3.0),
        );
        let mut palette = vec![head];
        rig.append(&mut palette, &expression);
        assert_eq!(palette.len(), 1 + rig.joint_count());
        for (i, vertex) in parts[0].mesh.vertices.iter().enumerate() {
            let morphed = Vec3::from(vertex.position) + blink[i] * 0.6 + smile[i] * 0.9;
            let error = skin(vertex, &palette).distance(head.transform_point3(morphed));
            assert!(error < 0.0012, "vertex {i} is off by {error} m");
            assert!((vertex.weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
            assert!(vertex.weights.iter().all(|&w| w >= 0.0));
        }
    }

    #[test]
    fn blinks_are_irregular_and_short() {
        let mut blinker = Blinker::new(3);
        let dt = 1.0 / 60.0;
        let (mut starts, mut closed, mut was_open) = (Vec::new(), 0, true);
        for i in 0..60 * 60 {
            let lid = blinker.update(dt);
            assert!((0.0..=1.0).contains(&lid));
            closed += usize::from(lid > 0.5);
            if lid > 0.5 && was_open {
                starts.push(i);
            }
            was_open = lid <= 0.5;
        }
        assert!(
            (8..40).contains(&starts.len()),
            "{} blinks per minute",
            starts.len()
        );
        assert!(closed < 60 * 60 / 12);
        let gaps: Vec<_> = starts.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().max() > gaps.iter().min());
    }
}
