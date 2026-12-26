//! Analytic two bone inverse kinematics and limb helpers. Everything is in model space.

use glam::{Mat3, Quat, Vec3};

use crate::skeleton::{Humanoid, RIGHT, Rig, nlerp};

/// Where the end of a limb should go.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub target: Vec3,
    /// Direction the elbow or knee points to. `None` keeps the bend plane of the pose.
    pub pole: Option<Vec3>,
    /// Model-space orientation of the hand or foot. `None` keeps its orientation in the pose.
    pub rotation: Option<Quat>,
    pub weight: f32,
}

/// Bends `chain` (shoulder, elbow, wrist or hip, knee, ankle) so that its end reaches the target.
///
/// The limb eases into full extension instead of snapping straight, and never overstretches.
pub fn two_bone(rig: &mut Rig, chain: [usize; 3], reach: &Reach) {
    if reach.weight <= 0.001 || !reach.target.is_finite() {
        return;
    }
    let [a, b, c] = chain;
    let end_rotation = rig.rotation(c);
    let (start, middle, end) = (rig.position(a), rig.position(b), rig.position(c));
    let (upper, lower) = (start.distance(middle), middle.distance(end));
    let length = upper + lower;
    let goal = end.lerp(reach.target, reach.weight);
    let offset = goal - start;
    let distance = offset.length();
    if distance < 1e-4 || upper < 1e-5 || lower < 1e-5 {
        return;
    }
    let axis = offset / distance;
    let shortest = (upper - lower).abs() + 0.02 * length;
    let distance = soften(distance, length).max(shortest);

    // Swing the chain onto the target first so the bend keeps its relation to the limb.
    let current = (end - start).normalize_or(axis);
    let swing = Quat::from_rotation_arc(current, axis);
    let bend = swing * (middle - start);
    let natural = bend - axis * bend.dot(axis);
    let side = match reach.pole {
        Some(pole) => {
            let wanted = (pole - axis * pole.dot(axis))
                .normalize_or(natural.normalize_or(axis.any_orthonormal_vector()));
            natural
                .normalize_or(wanted)
                .lerp(wanted, reach.weight)
                .normalize_or(wanted)
        }
        None => natural.normalize_or(axis.any_orthonormal_vector()),
    };
    let cos = ((upper * upper + distance * distance - lower * lower) / (2.0 * upper * distance))
        .clamp(-1.0, 1.0);
    let sin = (1.0 - cos * cos).sqrt();
    let new_middle = start + (axis * cos + side * sin) * upper;
    let new_end = start + axis * distance;

    rig.turn(
        a,
        Quat::from_rotation_arc((middle - start) / upper, (new_middle - start) / upper),
    );
    let lower_now = (rig.position(c) - rig.position(b)).normalize_or(axis);
    let lower_goal = (new_end - rig.position(b)).normalize_or(lower_now);
    rig.turn(b, Quat::from_rotation_arc(lower_now, lower_goal));
    let rotation = reach
        .rotation
        .map_or(end_rotation, |r| nlerp(end_rotation, r, reach.weight));
    rig.set_rotation(c, rotation);
}

/// Maps the wanted distance to a reachable one, approaching full length asymptotically.
fn soften(distance: f32, length: f32) -> f32 {
    let margin = 0.022 * length;
    let knee = length - margin;
    if distance <= knee {
        distance
    } else {
        knee + margin * 0.98 * (1.0 - (-(distance - knee) / margin).exp())
    }
}

pub fn arm(rig: &mut Rig, h: &Humanoid, side: usize, reach: &Reach) {
    let chain = [h.upperarm[side], h.lowerarm[side], h.hand[side]];
    two_bone(rig, chain, reach);
    if reach.rotation.is_some() {
        relax_wrist(rig, h, side);
    }
}

pub fn leg(rig: &mut Rig, h: &Humanoid, side: usize, reach: &Reach) {
    two_bone(rig, [h.thigh[side], h.calf[side], h.foot[side]], reach);
}

/// Moves half of the twist of the wrist into the forearm, as anatomy does.
fn relax_wrist(rig: &mut Rig, h: &Humanoid, side: usize) {
    let (forearm, hand) = (h.lowerarm[side], h.hand[side]);
    let rest = rig.skeleton.joints[hand].rotation;
    let local = rig.pose.rotations[hand] * rest.inverse();
    let twist = 2.0 * local.y.atan2(local.w);
    let twist = slm_core::math::wrap_angle(twist);
    let world = rig.rotation(hand);
    rig.turn_local(forearm, Quat::from_rotation_y(twist * 0.5));
    rig.set_rotation(hand, world);
}

/// Orientation of a hand from the direction of the fingers and of the thumb side of the fist.
///
/// In the library skeleton the fingers of both hands extend along +Y, the index finger sits on
/// the +Z side, and the palms face each other (-X on the right hand, +X on the left).
pub fn hand_rotation(fingers: Vec3, thumb: Vec3) -> Quat {
    let y = fingers.normalize_or(Vec3::Y);
    let z = (thumb - y * thumb.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
}

/// Hand orientation that leaves the palm facing `palm`.
pub fn hand_with_palm(side: usize, fingers: Vec3, palm: Vec3) -> Quat {
    let x = if side == RIGHT { -palm } else { palm };
    // x = y cross z, hence z = x cross y.
    hand_rotation(fingers, x.cross(fingers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn arm_reaches_targets_and_never_stretches() {
        let library = testing::library();
        let (skeleton, h) = (&library.skeleton, &library.humanoid);
        let mut rng = slm_core::math::Rng::new(5);
        for i in 0..200 {
            let mut rig = Rig::new(skeleton, h.pelvis, skeleton.rest_pose(h.pelvis));
            let shoulder = rig.position(h.upperarm[RIGHT]);
            let upper = shoulder.distance(rig.position(h.lowerarm[RIGHT]));
            let lower = rig
                .position(h.lowerarm[RIGHT])
                .distance(rig.position(h.hand[RIGHT]));
            let target = shoulder + rng.in_sphere() * if i % 4 == 0 { 3.0 } else { 0.5 };
            let reach = Reach {
                target,
                pole: Some(Vec3::NEG_Y),
                rotation: Some(Quat::IDENTITY),
                weight: 1.0,
            };
            arm(&mut rig, h, RIGHT, &reach);
            let hand = rig.position(h.hand[RIGHT]);
            assert!(hand.is_finite());
            let distance = target.distance(shoulder);
            if distance < 0.9 * (upper + lower) && distance > 0.06 {
                assert!(
                    hand.distance(target) < 2e-3,
                    "missed by {}",
                    hand.distance(target)
                );
            }
            assert!(hand.distance(shoulder) <= upper + lower + 1e-3);
            assert!((rig.position(h.lowerarm[RIGHT]).distance(shoulder) - upper).abs() < 1e-3);
            assert!(rig.rotation(h.hand[RIGHT]).angle_between(Quat::IDENTITY) < 1e-2);
        }
    }

    #[test]
    fn palms_face_where_asked() {
        for side in [crate::skeleton::LEFT, RIGHT] {
            let q = hand_with_palm(side, Vec3::NEG_Y, Vec3::X);
            let palm = q * if side == RIGHT { Vec3::NEG_X } else { Vec3::X };
            assert!(palm.distance(Vec3::X) < 1e-5);
            assert!((q * Vec3::Y).distance(Vec3::NEG_Y) < 1e-5);
        }
    }
}
