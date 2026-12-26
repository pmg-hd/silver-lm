//! Rough volume of a character, measured from its mesh: collision capsules for hair and cloth.

use glam::{Quat, Vec3};
use slm_core::material::Shading;

use crate::asset::SkinnedPart;
use crate::skeleton::{Humanoid, LEFT, RIGHT, Skeleton};

/// A capsule attached to a joint; both ends are in joint space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Capsule {
    pub joint: usize,
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct BodyShape {
    /// Head, neck, chest, waist, hips, thighs, shins, upper arms, forearms.
    pub capsules: Vec<Capsule>,
    pub soles: [Sole; 2],
}

/// The points a foot stands on: high heels and pointed boots touch the ground far from the bones.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sole {
    /// Lowest point behind the ankle, in the space of the foot joint.
    pub heel: Vec3,
    /// Lowest point under the toes, in the space of the ball joint.
    pub toe: Vec3,
    /// Lowest point under the ball of the foot, in the space of the foot joint.
    pub ball: Vec3,
}

impl Sole {
    fn measure(skeleton: &Skeleton, h: &Humanoid, side: usize, parts: &[SkinnedPart]) -> Self {
        let (foot, ball) = (
            &skeleton.joints[h.foot[side]],
            &skeleton.joints[h.ball[side]],
        );
        let (ankle, ball_at) = (
            foot.inverse_bind.inverse().w_axis.truncate(),
            ball.inverse_bind.inverse().w_axis.truncate(),
        );
        let owned = |joint: usize| {
            parts
                .iter()
                .flat_map(|p| &p.mesh.vertices)
                .filter(move |v| dominant_joint(v) == joint)
                .map(|v| Vec3::from(v.position))
                .collect::<Vec<_>>()
        };
        let (rear, front) = (owned(h.foot[side]), owned(h.ball[side]));
        // The outermost point of the vertices that touch the floor in the bind pose.
        let contact = |points: &[Vec3], direction: Vec3, fallback: Vec3| {
            let floor = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let touching = points.iter().filter(|p| p.y < floor + 0.012);
            touching
                .copied()
                .max_by(|a, b| a.dot(direction).total_cmp(&b.dot(direction)))
                .unwrap_or(fallback)
        };
        let reach = ankle.distance(ball_at);
        let heel = contact(&rear, Vec3::Z, ankle.with_y(0.0) + Vec3::Z * 0.3 * reach);
        let toe = contact(
            &front,
            Vec3::NEG_Z,
            ball_at.with_y(0.0) + Vec3::NEG_Z * 0.45 * reach,
        );
        Self {
            heel: foot.inverse_bind.transform_point3(heel),
            toe: ball.inverse_bind.transform_point3(toe),
            ball: foot.inverse_bind.transform_point3(ball_at.with_y(toe.y)),
        }
    }

    /// How far the lowest point hangs below the ankle, given both joint orientations.
    pub fn depth(&self, foot: Quat, ball_offset: Vec3, ball: Quat) -> f32 {
        let toe = foot * ball_offset + ball * self.toe;
        -(foot * self.heel).y.min((foot * self.ball).y).min(toe.y)
    }
}

impl BodyShape {
    pub fn measure(skeleton: &Skeleton, h: &Humanoid, parts: &[SkinnedPart]) -> Self {
        let rest = RestSpace::new(skeleton);
        // Every segment: owning joint, ends in model space, joints whose vertices define its
        // thickness, fallback radius and accepted range (fractions of the character height).
        let at = |j: usize| rest.position(j);
        let height = at(h.head).y + 0.2 * (at(h.head).y / 1.5);
        let mut segments = Vec::new();
        let head = at(h.head);
        let up = Vec3::Y * height;
        segments.push((
            h.head,
            head + up * 0.045,
            head + up * 0.075,
            vec![h.head],
            0.058,
            0.045,
            0.075,
        ));
        segments.push((h.neck, at(h.neck), head, vec![h.neck], 0.032, 0.022, 0.045));
        let shoulders = (at(h.upperarm[LEFT]) + at(h.upperarm[RIGHT])) * 0.5;
        for side in [LEFT, RIGHT] {
            // Two vertical capsules side by side describe a chest better than a round one.
            let lean = (at(h.upperarm[side]) - shoulders) * 0.38;
            let top = shoulders - up * 0.03 + lean;
            let bottom = at(h.spine[1]) + lean * 0.75;
            segments.push((
                h.spine[2],
                top,
                bottom,
                vec![h.spine[2]],
                0.058,
                0.04,
                0.085,
            ));
            let hip = (at(h.thigh[side]) - at(h.pelvis)) * 0.45;
            segments.push((
                h.pelvis,
                at(h.pelvis) + hip,
                at(h.thigh[side]),
                vec![h.pelvis],
                0.065,
                0.05,
                0.085,
            ));
        }
        segments.push((
            h.spine[0],
            at(h.spine[0]),
            at(h.spine[1]),
            vec![h.spine[0], h.spine[1]],
            0.06,
            0.04,
            0.085,
        ));
        for side in [LEFT, RIGHT] {
            let limb = |from: [usize; 2], to: [usize; 2], fallback, min, max| {
                (
                    from[side],
                    at(from[side]),
                    at(to[side]),
                    vec![from[side]],
                    fallback,
                    min,
                    max,
                )
            };
            segments.push(limb(h.thigh, h.calf, 0.046, 0.034, 0.066));
            segments.push(limb(h.calf, h.foot, 0.034, 0.024, 0.052));
            segments.push(limb(h.upperarm, h.lowerarm, 0.027, 0.018, 0.045));
            segments.push(limb(h.lowerarm, h.hand, 0.024, 0.016, 0.04));
        }
        let capsules = segments
            .into_iter()
            .map(|(joint, a, b, sources, fallback, min, max)| {
                let radius = thickness(parts, &sources, a, b)
                    .unwrap_or(fallback * height)
                    .clamp(min * height, max * height);
                let inverse = skeleton.joints[joint].inverse_bind;
                Capsule {
                    joint,
                    a: inverse.transform_point3(a),
                    b: inverse.transform_point3(b),
                    radius,
                }
            })
            .collect();
        Self {
            capsules,
            soles: [LEFT, RIGHT].map(|side| Sole::measure(skeleton, h, side, parts)),
        }
    }
}

/// Bind pose joint positions in model space.
pub(crate) struct RestSpace {
    positions: Vec<Vec3>,
}

impl RestSpace {
    pub fn new(skeleton: &Skeleton) -> Self {
        let positions = skeleton
            .joints
            .iter()
            .map(|j| j.inverse_bind.inverse().w_axis.truncate())
            .collect();
        Self { positions }
    }

    pub fn position(&self, joint: usize) -> Vec3 {
        self.positions[joint]
    }
}

/// Distance from a segment that encloses most of the vertices owned by `joints`.
pub(crate) fn thickness(parts: &[SkinnedPart], joints: &[usize], a: Vec3, b: Vec3) -> Option<f32> {
    let mut distances: Vec<f32> = parts
        .iter()
        // Hair caps, ornaments and gems would inflate the head and the chest.
        .filter(|p| {
            !matches!(
                p.mesh.material.shading,
                Shading::Hair | Shading::Crystal | Shading::Emissive
            )
        })
        .flat_map(|p| &p.mesh.vertices)
        .filter(|v| joints.contains(&dominant_joint(v)))
        .map(|v| distance_to_segment(v.position.into(), a, b))
        .collect();
    if distances.len() < 12 {
        return None;
    }
    distances.sort_by(f32::total_cmp);
    Some(distances[distances.len() * 3 / 4])
}

pub(crate) fn dominant_joint(v: &slm_core::mesh::SkinnedVertex) -> usize {
    let slot = (0..4)
        .max_by(|&a, &b| v.weights[a].total_cmp(&v.weights[b]))
        .unwrap_or(0);
    v.joints[slot] as usize
}

pub(crate) fn closest_on_segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    a + ab * t
}

fn distance_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    p.distance(closest_on_segment(p, a, b))
}
