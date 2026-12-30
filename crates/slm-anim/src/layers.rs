//! Procedural layers that work on any pose: posture, arms, grips, aim, gaze and breathing.
//!
//! Directions are in model space: x right, y up, -z forward. Limb targets are given relative to
//! the length of the limb, so they fit every body.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec3};
use slm_core::math::smoothstep;

use crate::ik::{self, Reach, hand_rotation, hand_with_palm};
use crate::skeleton::{Humanoid, LEFT, RIGHT, Rig};

/// -1 for the left side, +1 for the right one.
pub fn sign(side: usize) -> f32 {
    if side == RIGHT { 1.0 } else { -1.0 }
}

/// Mirrors a direction authored for the right side.
pub fn mirrored(side: usize, v: Vec3) -> Vec3 {
    Vec3::new(v.x * sign(side), v.y, v.z)
}

pub fn arm_length(rig: &Rig, h: &Humanoid, side: usize) -> f32 {
    let joints = &rig.skeleton.joints;
    joints[h.lowerarm[side]].translation.length() + joints[h.hand[side]].translation.length()
}

/// An arm pose authored relative to the shoulder.
#[derive(Clone, Copy, Debug)]
pub struct ArmPose {
    /// Shoulder to wrist, in arm lengths, authored for the right side.
    pub hand: Vec3,
    /// Where the elbow points, authored for the right side.
    pub elbow: Vec3,
    /// Model-space hand orientation.
    pub rotation: Quat,
}

impl ArmPose {
    pub fn apply(&self, rig: &mut Rig, h: &Humanoid, side: usize, weight: f32) {
        let shoulder = rig.position(h.upperarm[side]);
        let target = shoulder + mirrored(side, self.hand) * arm_length(rig, h, side);
        let pole = Some(mirrored(side, self.elbow));
        ik::arm(
            rig,
            h,
            side,
            &Reach {
                target,
                pole,
                rotation: Some(self.rotation),
                weight,
            },
        );
    }

    /// Hanging loosely beside the hips, palms in.
    pub fn relaxed(side: usize) -> Self {
        Self {
            hand: Vec3::new(0.25, -0.93, -0.10),
            elbow: Vec3::new(0.55, 0.0, 1.0),
            rotation: hand_with_palm(
                side,
                mirrored(side, Vec3::new(0.10, -1.0, -0.12)),
                mirrored(side, Vec3::new(-1.0, 0.0, 0.35)),
            ),
        }
    }

    /// Right arm with the sword low and to the side, tip forward and down.
    pub fn sword_low() -> Self {
        let blade = Vec3::new(0.42, -0.66, -0.62);
        Self {
            hand: Vec3::new(0.36, -0.88, 0.02),
            elbow: Vec3::new(0.7, 0.0, 1.0),
            rotation: hand_rotation(Vec3::new(0.05, -0.75, 0.6), blade),
        }
    }

    /// Low ready. Keep the two muzzles outside the legs and let the wrists follow the stride.
    pub fn pistol_low(side: usize, stride: f32, run: f32) -> Self {
        let swing = sign(side) * stride;
        let direction = Vec3::new(0.15, -0.82, -0.56 - 0.22 * run + 0.22 * swing);
        Self {
            hand: Vec3::new(0.31, -0.82 + 0.23 * run, -0.29 - 0.10 * run + 0.20 * swing),
            elbow: Vec3::new(0.58, -0.35, 1.0),
            rotation: hand_rotation(mirrored(side, direction), Vec3::new(0.0, 0.56, -0.82)),
        }
    }

    /// Turn each pistol inward and seat the fresh magazine at the belt.
    pub fn reload(side: usize, seat: f32) -> Self {
        Self {
            hand: Vec3::new(0.06, -0.49 - 0.23 * seat, -0.47 + 0.18 * seat),
            elbow: Vec3::new(0.92, -0.28, 0.78),
            rotation: hand_rotation(
                mirrored(side, Vec3::new(0.24, 0.65, -0.78)),
                Vec3::new(0.0, 0.78, 0.65),
            ),
        }
    }

    /// A heavy blade carried low, tip ahead of the feet.
    pub fn heavy_low() -> Self {
        Self {
            hand: Vec3::new(0.40, -0.84, -0.06),
            elbow: Vec3::new(0.8, 0.0, 1.0),
            rotation: hand_rotation(Vec3::new(0.05, -0.90, 0.35), Vec3::new(0.34, -0.36, -0.87)),
        }
    }

    /// A long gun over the right shoulder, held by its grip in front of the chest.
    pub fn shouldered() -> Self {
        Self {
            hand: Vec3::new(0.12, -0.32, -0.52),
            elbow: Vec3::new(0.7, -1.0, 0.1),
            rotation: hand_rotation(Vec3::new(0.10, 0.62, 0.78), Vec3::new(0.0, -0.78, 0.62)),
        }
    }

    /// Left forearm across the chest, back of the hand to the enemy: a shield in front.
    pub fn shield() -> Self {
        Self {
            hand: Vec3::new(-0.40, -0.36, -0.62),
            elbow: Vec3::new(1.0, -1.15, -0.2),
            rotation: hand_with_palm(
                LEFT,
                Vec3::new(0.98, 0.10, -0.12),
                Vec3::new(0.12, 0.0, 0.99),
            ),
        }
    }

    /// Right arm trailing the sword behind while running.
    pub fn sword_trail(swing: f32) -> Self {
        Self {
            hand: Vec3::new(0.46, -0.74, 0.30 + 0.12 * swing),
            elbow: Vec3::new(1.0, 0.1, 0.5),
            rotation: hand_rotation(
                Vec3::new(0.25, -0.95, 0.05),
                Vec3::new(0.30, -0.16 + 0.10 * swing, 0.94),
            ),
        }
    }
}

/// Finger curl in radians per phalanx, index to pinky, plus the thumb.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    pub index: f32,
    pub others: f32,
    pub thumb: f32,
}

impl Grip {
    pub const RELAXED: Grip = Grip {
        index: 0.16,
        others: 0.32,
        thumb: 0.10,
    };
    pub const HILT: Grip = Grip {
        index: 1.12,
        others: 1.22,
        thumb: 0.62,
    };
    pub const PISTOL: Grip = Grip {
        index: 0.55,
        others: 1.22,
        thumb: 0.45,
    };
    /// Fingers hooked over an edge.
    pub const EDGE: Grip = Grip {
        index: 0.62,
        others: 0.66,
        thumb: 0.15,
    };
    pub const FLAT: Grip = Grip {
        index: 0.05,
        others: 0.08,
        thumb: 0.0,
    };

    pub fn apply(self, rig: &mut Rig, h: &Humanoid, side: usize, weight: f32) {
        if weight <= 0.0 {
            return;
        }
        for (f, bones) in h.fingers[side].iter().enumerate() {
            let base = match f {
                0 => self.thumb,
                1 => self.index,
                _ => self.others * (1.0 + 0.10 * (f as f32 - 2.0)),
            };
            for (k, joint) in bones.iter().enumerate() {
                let Some(joint) = *joint else { continue };
                // The middle phalanx bends the most.
                let curl = base
                    * if f == 0 {
                        [0.35, 1.0, 1.0][k]
                    } else {
                        [0.92, 1.18, 0.78][k]
                    };
                let target = rig.skeleton.joints[joint].rotation * Quat::from_rotation_x(curl);
                let current = rig.pose.rotations[joint];
                rig.pose.rotations[joint] = crate::skeleton::nlerp(current, target, weight);
            }
        }
        rig.refresh_limb(h.hand[side]);
    }
}

/// Bends the spine by a model-space rotation spread over its three bones.
pub fn bend_spine(rig: &mut Rig, h: &Humanoid, rotation: Quat) {
    let part = Quat::IDENTITY.slerp(rotation, 1.0 / 3.0);
    for joint in h.spine {
        rig.turn(joint, part);
    }
}

/// Turns the head to look along `direction` (unit, model space) with a natural split between
/// chest, neck and head. `tilt` leans the head to the side.
pub fn face_direction(rig: &mut Rig, h: &Humanoid, direction: Vec3, tilt: f32, weight: f32) {
    let rest = rig.skeleton.joints[h.head].inverse_bind.inverse();
    let (_, rest, _) = rest.to_scale_rotation_translation();
    let yaw = (-direction.x).atan2(-direction.z);
    let pitch = direction.y.clamp(-1.0, 1.0).asin();
    let level = Quat::from_rotation_y(yaw)
        * Quat::from_rotation_x(pitch)
        * Quat::from_rotation_z(tilt)
        * rest;
    let delta = level * rig.rotation(h.head).inverse();
    let delta = if delta.w < 0.0 { -delta } else { delta };
    rig.turn(h.neck, Quat::IDENTITY.slerp(delta, 0.42 * weight));
    let level = crate::skeleton::nlerp(rig.rotation(h.head), level, weight);
    rig.set_rotation(h.head, level);
}

/// Chest rising and falling, stronger with exertion. Statues have no `weight` and never do.
pub fn breathe(rig: &mut Rig, h: &Humanoid, phase: f32, exertion: f32, weight: f32) {
    let wave = (phase * 2.0 * PI).sin();
    let depth = (0.012 + 0.035 * exertion) * weight;
    rig.turn(h.spine[1], Quat::from_rotation_x(depth * wave));
    rig.turn(h.spine[2], Quat::from_rotation_x(depth * 0.6 * wave));
    rig.turn(h.neck, Quat::from_rotation_x(-depth * 1.4 * wave));
    for side in [LEFT, RIGHT] {
        // Shoulders lift with the ribs.
        rig.turn(
            h.clavicle[side],
            Quat::from_rotation_z(sign(side) * depth * 1.1 * wave),
        );
    }
}

/// Fraction of the pistol kick left `t` seconds after a shot.
pub fn kick(t: f32) -> f32 {
    if t < 0.03 {
        smoothstep(0.0, 0.03, t.max(0.0))
    } else {
        (-(t - 0.03) * 11.0).exp()
    }
}

/// Both pistols extended at a target direction, with independent recoil.
pub fn aim_pistols(rig: &mut Rig, h: &Humanoid, aim: Vec3, recoil: [f32; 2], weight: f32) {
    let yaw = (-aim.x).atan2(-aim.z);
    let pitch = aim.y.clamp(-1.0, 1.0).asin();
    let up = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Vec3::Y;
    let across = Quat::from_rotation_y(yaw) * Vec3::X;
    let center = (rig.position(h.upperarm[LEFT]) + rig.position(h.upperarm[RIGHT])) * 0.5;
    let width = rig
        .position(h.upperarm[LEFT])
        .distance(rig.position(h.upperarm[RIGHT]));
    for side in [LEFT, RIGHT] {
        let kick = kick(recoil[side]);
        // The free shoulder drops back a little when the arm jumps.
        rig.turn(
            h.clavicle[side],
            Quat::from_axis_angle(up, sign(side) * -0.05 * kick * weight),
        );
        let length = arm_length(rig, h, side);
        // Both muzzles level and side by side, whichever shoulder is ahead.
        let target = center
            + across * sign(side) * width * 0.42
            + aim * length * (0.93 - 0.15 * kick)
            + up * length * (0.03 + 0.09 * kick);
        let muzzle_up = Quat::from_axis_angle(aim.cross(up).normalize_or(Vec3::X), 0.42 * kick);
        let barrel = muzzle_up * aim;
        // Slight inward cant: elegant, and it keeps the wrists straight.
        let cant = Quat::from_axis_angle(aim, -sign(side) * 0.20);
        let rotation = hand_rotation(barrel, cant * (muzzle_up * up));
        let elbow = Quat::from_rotation_y(yaw) * mirrored(side, Vec3::new(0.75, -1.0, 0.1));
        ik::arm(
            rig,
            h,
            side,
            &Reach {
                target,
                pole: Some(elbow),
                rotation: Some(rotation),
                weight,
            },
        );
    }
}

/// Rifle geometry shared with the weapon model: the support hand holds the handguard this far
/// ahead of the grip and this far above it, in metres for a 1.8 m tall soldier.
pub const RIFLE_SUPPORT: Vec3 = Vec3::new(0.0, 0.035, -0.34);

/// Two handed rifle hold. `ready` 0 = lowered across the body, 1 = shouldered and aimed.
pub fn hold_rifle(rig: &mut Rig, h: &Humanoid, aim: Vec3, ready: f32, recoil: f32, scale: f32) {
    let kick = kick(recoil) * ready;
    let chest = rig.rotation(h.spine[2]) * rest_rotation(rig, h.spine[2]).inverse();
    // Running twists the chest a lot; the weapon only follows part of it.
    let chest = Quat::IDENTITY.slerp(chest, 0.45 + 0.55 * ready);
    let low = chest * Vec3::new(-0.62, -0.48, -0.62).normalize();
    let barrel = low.lerp(aim, ready).normalize_or(aim);
    let barrel =
        Quat::from_axis_angle(barrel.cross(Vec3::Y).normalize_or(Vec3::X), 0.05 * kick) * barrel;
    let up = (Vec3::Y - barrel * barrel.y).normalize_or(Vec3::Z);
    let shoulder = rig.position(h.upperarm[RIGHT]);
    let inward = chest * Vec3::NEG_X;
    // Stock in the shoulder: the grip sits a hand's breadth ahead of it, under the eye line.
    let aimed = shoulder
        + inward * 0.075 * scale
        + barrel * (0.235 - 0.035 * kick) * scale
        + up * 0.01 * scale;
    let lowered = shoulder + chest * Vec3::new(0.03, -0.27, -0.21) * scale;
    let grip = lowered.lerp(aimed, ready);
    let elbows = [
        chest * Vec3::new(-0.6, -1.0, 0.1),
        chest * Vec3::new(1.0, -0.8 + 0.3 * (1.0 - ready), 0.5),
    ];
    grasp_rifle(rig, h, grip, barrel, up, elbows, scale);
}

/// Both hands on a rifle whose grip is at `grip`. `elbows` are the directions they point to.
pub fn grasp_rifle(
    rig: &mut Rig,
    h: &Humanoid,
    grip: Vec3,
    barrel: Vec3,
    up: Vec3,
    elbows: [Vec3; 2],
    scale: f32,
) {
    let rotation = Some(hand_rotation(barrel, up));
    ik::arm(
        rig,
        h,
        RIGHT,
        &Reach {
            target: grip,
            pole: Some(elbows[RIGHT]),
            rotation,
            weight: 1.0,
        },
    );
    let side = barrel.cross(up);
    let support = rig.position(h.hand[RIGHT])
        + (barrel * -RIFLE_SUPPORT.z + up * RIFLE_SUPPORT.y + side * RIFLE_SUPPORT.x) * scale;
    // Palm under the handguard, fingers wrapping from the left.
    let palm = (up + side * 0.35).normalize();
    let fingers = (barrel * 0.75 + side * 0.65).normalize();
    let wrist = support - fingers * 0.085 * scale - palm * 0.03 * scale;
    let rotation = hand_with_palm(LEFT, fingers, palm);
    ik::arm(
        rig,
        h,
        LEFT,
        &Reach {
            target: wrist,
            pole: Some(elbows[LEFT]),
            rotation: Some(rotation),
            weight: 1.0,
        },
    );
}

/// Bind pose orientation of a joint in model space.
pub fn rest_rotation(rig: &Rig, joint: usize) -> Quat {
    let (_, rotation, _) = rig.skeleton.joints[joint]
        .inverse_bind
        .inverse()
        .to_scale_rotation_translation();
    rotation
}

/// Moves the chest halfway to an aim direction so the arms do not twist out of their sockets.
pub fn turn_chest(rig: &mut Rig, h: &Humanoid, aim: Vec3, weight: f32) {
    let forward = rig.rotation(h.spine[2]) * rest_rotation(rig, h.spine[2]).inverse() * Vec3::NEG_Z;
    let current = (-forward.x).atan2(-forward.z);
    let yaw = slm_core::math::wrap_angle((-aim.x).atan2(-aim.z) - current).clamp(-1.3, 1.3);
    let pitch =
        (aim.y.clamp(-1.0, 1.0).asin() - forward.y.clamp(-1.0, 1.0).asin()).clamp(-0.9, 0.9);
    let axis = Quat::from_rotation_y(current + yaw) * Vec3::X;
    let rotation =
        Quat::from_axis_angle(axis, pitch * 0.55 * weight) * Quat::from_rotation_y(yaw * weight);
    bend_spine(rig, h, rotation);
}

/// Largest yaw the head turns before giving up on a target.
pub const LOOK_LIMIT: f32 = FRAC_PI_2 * 0.85;

/// Bind pose height of a joint over the ground.
pub fn rest_height(rig: &Rig, joint: usize) -> f32 {
    rig.skeleton.joints[joint].inverse_bind.inverse().w_axis.y
}

/// Raises the body until nothing is under the floor (`y` = 0), for motions that lie or roll.
pub fn rest_on_floor(rig: &mut Rig, h: &Humanoid, scale: f32) {
    let points = [
        (h.head, 0.115),
        (h.neck, 0.075),
        (h.spine[2], 0.125),
        (h.spine[0], 0.12),
        (h.pelvis, 0.12),
        (h.thigh[LEFT], 0.10),
        (h.thigh[RIGHT], 0.10),
        (h.calf[LEFT], 0.06),
        (h.calf[RIGHT], 0.06),
        (h.foot[LEFT], 0.05),
        (h.foot[RIGHT], 0.05),
        (h.lowerarm[LEFT], 0.045),
        (h.lowerarm[RIGHT], 0.045),
        (h.hand[LEFT], 0.055),
        (h.hand[RIGHT], 0.055),
    ];
    let upright = rig.rotation(h.head) * rest_rotation(rig, h.head).inverse();
    let crown = rig.position(h.head) + upright * Vec3::Y * 0.14 * scale;
    let depth = points
        .iter()
        .map(|&(joint, radius)| radius * scale - rig.position(joint).y)
        .fold(0.115 * scale - crown.y, f32::max)
        .max(0.0);
    if depth > 0.0 {
        rig.shift(Vec3::Y * depth);
    }
}
