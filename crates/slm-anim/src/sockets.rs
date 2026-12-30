//! Attachment frames for weapons and effects.

use glam::{Mat3, Mat4, Quat, Vec3};
use slm_core::math::smoothstep;
use slm_core::view::{ActorKind, ActorView, Motion};

use crate::asset::CharacterAsset;
use crate::ik::{self, Reach};
use crate::layers;
use crate::skeleton::{Humanoid, LEFT, RIGHT, Rig};
use crate::springs::Frame;

/// World-space attachment frames. -Z of a hand socket points along the held weapon's barrel/blade.
///
/// The frames are rigid (no scale). `+Y` is the upper side of whatever is held:
///
/// * swords: the guard side on which the knuckles are, so the cutting edge faces the swing;
/// * pistols and rifles: the sights;
/// * `holster_*`: outer side of each thigh, barrel down, sights forward;
/// * `hip`: scabbard on the left hip, tip backwards and down;
/// * `forearm_left`: inside the middle of the forearm, -Z out of the back of the arm (the face of
///   a shield), +Y on the thumb side, which is up when the arm lies across the chest;
/// * `head`: centre of the head, -Z out of the face. `chest`: sternum, -Z forwards.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sockets {
    pub hand_right: Mat4,
    pub hand_left: Mat4,
    pub holster_right: Mat4,
    pub holster_left: Mat4,
    pub hip: Mat4,
    pub forearm_left: Mat4,
    pub head: Mat4,
    pub chest: Mat4,
    /// Plane through the shoulder and belt mounts, +Z away from the back.
    pub back: Mat4,
}

// The hand settles on the grip for a beat. The weapon changes parent only during that beat,
// so the same reversible movement works when the player changes their mind halfway through.
const CONTACT: f32 = 0.40;
const LIFT: f32 = 0.46;

fn sword_rest(pistols: f32) -> Mat4 {
    use std::f32::consts::FRAC_PI_2;
    // Tuck the hilt inward when the pistols come up, clear of the reticle.
    let t = smoothstep(0.0, 1.0, pistols);
    let offset = Vec3::new(0.300, 0.115, 0.0).lerp(Vec3::new(-0.02, 0.045, 0.0), t);
    Mat4::from_translation(offset)
        * Mat4::from_rotation_z(-0.80 + 0.22 * t)
        * Mat4::from_rotation_x(-FRAC_PI_2)
        * Mat4::from_rotation_z(FRAC_PI_2)
}

impl Sockets {
    /// Stowed above the right shoulder. The hand reaches for this same transform.
    pub fn sword_on_back(&self, pistols: f32) -> Mat4 {
        self.back * sword_rest(pistols)
    }

    /// Only the physical blade at rest obstructs the hair and cloth. A fading
    /// copy during a scripted action or a blade in the hand must not push them.
    pub(crate) fn stowed_blade(&self, actor: &ActorView) -> Option<(Frame, f32)> {
        let load = &actor.loadout;
        (actor.kind == ActorKind::Silver
            && load.has_sword
            && load.sword_out < LIFT
            && actor.body.motion != Motion::TakeSword)
            .then(|| {
                let (_, rotation, position) = self
                    .sword_on_back(load.pistols_out)
                    .to_scale_rotation_translation();
                let weight = 1.0 - smoothstep(CONTACT, LIFT, load.sword_out);
                (Frame { rotation, position }, weight)
            })
    }

    /// Share carried by the hand. Scripted actions already have their own hand choreography.
    pub fn transfer(actor: &ActorView, progress: f32) -> Option<f32> {
        let free = actor.kind == ActorKind::Silver
            && actor.body.reach.is_none()
            && actor.body.switch_attack.is_none()
            && matches!(
                actor.body.motion,
                Motion::Ground
                    | Motion::Crouch
                    | Motion::JumpStart
                    | Motion::Air
                    | Motion::Land { .. }
            );
        free.then(|| smoothstep(CONTACT, LIFT, progress))
    }
}

/// A frame fixed to a joint.
#[derive(Clone, Copy, Debug)]
struct Mount {
    joint: usize,
    position: Vec3,
    rotation: Quat,
}

impl Mount {
    fn on_rig(&self, rig: &Rig) -> Mat4 {
        rig.transform(self.joint) * Mat4::from_rotation_translation(self.rotation, self.position)
    }

    fn place(&self, frames: &[Frame]) -> Mat4 {
        let frame = &frames[self.joint];
        let rotation = (frame.rotation * self.rotation).normalize();
        Mat4::from_rotation_translation(rotation, frame.position + frame.rotation * self.position)
    }
}

/// Where the sockets of one model sit, measured from its bind pose.
#[derive(Clone, Debug)]
pub(crate) struct Mounts {
    /// Closed fist around a hilt, blade out of the thumb side.
    sword: Mount,
    /// Barrel along the pointing direction of the hand.
    pistols: [Mount; 2],
    holsters: [Mount; 2],
    hip: Mount,
    forearm: Mount,
    head: Mount,
    chest: Mount,
    back: [Mount; 2],
}

/// A rigid carrier bears on both the shoulder plate and the belt. Sharing the
/// twist between them keeps the long blade from amplifying the arm swing.
fn carrier([upper, lower]: [Mat4; 2]) -> Mat4 {
    let up = (upper.w_axis - lower.w_axis)
        .truncate()
        .normalize_or(upper.y_axis.truncate());
    let across = upper.x_axis.lerp(lower.x_axis, 0.5).truncate();
    let out = across.cross(up).normalize_or(upper.z_axis.truncate());
    // When the right shoulder swings back in a run, the pauldron lifts
    // the guard. Keep the belt end planted as the top tips out.
    let lift = 0.30 * (upper.x_axis.truncate().dot(out) - 0.09).clamp(0.0, 0.27);
    let top = upper.w_axis + (out * lift).extend(0.0);
    let up = (top - lower.w_axis).truncate().normalize_or(up);
    let out = across.cross(up).normalize_or(out);
    Mat4::from_cols(
        up.cross(out).extend(0.0),
        up.extend(0.0),
        out.extend(0.0),
        top,
    )
}

/// Orientation whose -Z is `forward` and whose +Y is close to `up`.
fn facing(forward: Vec3, up: Vec3) -> Quat {
    let z = -forward.normalize_or(Vec3::NEG_Z);
    let y = (up - z * up.dot(z)).normalize_or(z.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
}

impl Mounts {
    /// Meet the actual grip on the animated back or thigh, allowing for the wrist-to-fist
    /// offset. The sword arm sweeps out around the shoulder, both gun hands lift clear of
    /// the thigh clips before turning the muzzles forward.
    pub fn draw(&self, rig: &mut Rig, h: &Humanoid, actor: &ActorView) {
        let blade = actor.loadout.sword_out > 0.0;
        let p = actor.loadout.sword_out.max(actor.loadout.pistols_out);
        if p <= 0.0 || p >= 1.0 || Sockets::transfer(actor, p).is_none() {
            return;
        }
        let weight = smoothstep(0.0, CONTACT, p) * (1.0 - smoothstep(LIFT, 1.0, p));
        for side in [RIGHT, LEFT] {
            let (mount, grip, arc, pole) = if blade {
                if side == LEFT {
                    break;
                }
                (
                    self.sword,
                    carrier(self.back.map(|m| m.on_rig(rig))) * sword_rest(0.0),
                    Vec3::new(1.65, if p > LIFT { 1.65 } else { 0.18 }, -0.05),
                    Vec3::new(1.0, 0.4, -0.25),
                )
            } else {
                let lift = if p > LIFT { 0.92 } else { 0.0 };
                (
                    self.pistols[side],
                    self.holsters[side].on_rig(rig),
                    layers::mirrored(side, Vec3::new(0.35, lift, 0.0)),
                    layers::mirrored(side, Vec3::new(0.8, -0.1, 1.0)),
                )
            };
            let (_, turn, center) = grip.to_scale_rotation_translation();
            let rotation = turn * mount.rotation.inverse();
            let wrist = center - rotation * mount.position;
            let length = layers::arm_length(rig, h, side);
            let target = wrist + arc * length * (1.0 - weight);
            // A running thigh can carry a grip just beyond the wrist. Let the shoulder
            // follow it instead of stretching the arm or pulling the gun out of its clip.
            if !blade {
                let shoulder = rig.position(h.upperarm[side]);
                let toward = wrist - shoulder;
                let joint = h.clavicle[side];
                let axis = (shoulder - rig.position(joint))
                    .cross(toward)
                    .normalize_or_zero();
                let stretch = smoothstep(0.90, 1.08, toward.length() / length);
                rig.turn(
                    joint,
                    Quat::from_scaled_axis(axis * (0.42 * stretch * weight)),
                );
            }
            ik::arm(
                rig,
                h,
                side,
                &Reach {
                    target,
                    rotation: Some(rotation),
                    pole: Some(pole),
                    weight,
                },
            );
        }
    }

    pub fn new(asset: &CharacterAsset, scale: f32) -> Self {
        let (skeleton, h) = (&asset.skeleton, &asset.humanoid);
        let bind = |joint: usize| skeleton.joints[joint].inverse_bind.inverse();
        let at = |joint: usize| bind(joint).w_axis.truncate();
        let rotation_of = |joint: usize| bind(joint).to_scale_rotation_translation().1;
        // Mounts below are placed in the bind pose and stored relative to their joint.
        let fixed = |joint: usize, position: Vec3, rotation: Quat| Mount {
            joint,
            position: skeleton.joints[joint]
                .inverse_bind
                .transform_point3(position),
            rotation: (rotation_of(joint).inverse() * rotation).normalize(),
        };
        let radius = |joint: usize, fallback: f32| {
            let capsule = asset.body.capsules.iter().find(|c| c.joint == joint);
            capsule.map_or(fallback * scale, |c| c.radius)
        };

        // Distance from the wrist to the middle of a closed fist.
        let palm = |side: usize| {
            let knuckle = h.fingers[side][2][0].map(|j| skeleton.joints[j].translation.length());
            knuckle.unwrap_or(0.095 * scale)
        };
        let fist = |side: usize| {
            let inward = if side == RIGHT { Vec3::NEG_X } else { Vec3::X };
            Vec3::Y * palm(side) * 0.93 + inward * palm(side) * 0.33
        };
        let sword = Mount {
            joint: h.hand[RIGHT],
            position: fist(RIGHT),
            rotation: facing(Vec3::Z, Vec3::Y),
        };
        let pistols = [LEFT, RIGHT].map(|side| Mount {
            joint: h.hand[side],
            position: fist(side),
            rotation: facing(Vec3::Y, Vec3::Z),
        });
        let holsters = [LEFT, RIGHT].map(|side| {
            let (hip, knee) = (at(h.thigh[side]), at(h.calf[side]));
            let down = (knee - hip).normalize_or(Vec3::NEG_Y);
            let out = if side == RIGHT { Vec3::X } else { Vec3::NEG_X };
            let out = (out - down * out.dot(down)).normalize();
            // Centre the barrel over the armour band, leaving the grip behind the hip.
            let position = hip.lerp(knee, 0.12)
                + out * (radius(h.thigh[side], 0.085) + 0.033 * scale)
                + Vec3::Z * (0.054 * scale);
            fixed(h.thigh[side], position, facing(down, Vec3::NEG_Z))
        });
        let pelvis = at(h.pelvis);
        let side = at(h.thigh[LEFT]).x - pelvis.x;
        let hip = Vec3::new(
            pelvis.x + side - radius(h.pelvis, 0.11) - 0.01 * scale,
            pelvis.y + 0.03 * scale,
            pelvis.z,
        );
        let (elbow, wrist) = (at(h.lowerarm[LEFT]), at(h.hand[LEFT]));
        // The back of the hand continues into the outer side of the forearm.
        let hand = rotation_of(h.hand[LEFT]);
        let chest = at(h.spine[2]).lerp(at(h.neck), 0.35);
        Self {
            sword,
            pistols,
            holsters,
            hip: fixed(
                h.pelvis,
                hip,
                facing(Vec3::new(-0.10, -0.55, 0.83), Vec3::Y),
            ),
            forearm: fixed(
                h.lowerarm[LEFT],
                elbow.lerp(wrist, 0.55),
                facing(hand * Vec3::NEG_X, hand * Vec3::Z),
            ),
            head: fixed(
                h.head,
                at(h.head) + Vec3::new(0.0, 0.075, -0.02) * scale,
                Quat::IDENTITY,
            ),
            chest: fixed(
                h.spine[2],
                chest + Vec3::NEG_Z * 0.10 * scale,
                Quat::IDENTITY,
            ),
            back: [
                fixed(h.spine[2], chest + Vec3::Z * 0.140 * scale, Quat::IDENTITY),
                fixed(h.pelvis, pelvis + Vec3::Z * 0.153 * scale, Quat::IDENTITY),
            ],
        }
    }

    /// `pistol` 0 = the right hand holds a hilt, 1 = a firearm; in between while swapping.
    pub fn place(&self, frames: &[Frame], pistol: f32) -> Sockets {
        let right = Mount {
            rotation: self
                .sword
                .rotation
                .slerp(self.pistols[RIGHT].rotation, pistol),
            ..self.sword
        };
        Sockets {
            hand_right: right.place(frames),
            hand_left: self.pistols[LEFT].place(frames),
            holster_right: self.holsters[RIGHT].place(frames),
            holster_left: self.holsters[LEFT].place(frames),
            hip: self.hip.place(frames),
            forearm_left: self.forearm.place(frames),
            head: self.head.place(frames),
            chest: self.chest.place(frames),
            back: carrier(self.back.map(|m| m.place(frames))),
        }
    }
}
