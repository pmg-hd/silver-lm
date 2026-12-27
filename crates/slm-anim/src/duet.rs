//! Moves written by hand: duets, and leaps of one body in the same notation.
//!
//! The simulation owns where both bodies stand and the clock; see [`slm_core::duet`]. The partner is
//! posed first and his held arm goes where both are to meet; her hands then close on his final
//! joints ([`crate::AnimEnv::partner`]), whatever the layers in between did to either.

use glam::{EulerRot, Quat, Vec3};
use slm_core::duet::{ArmPosture, Contact, DuetId, DuetRole, LegPosture, Posture, duet};
use slm_core::math::smoothstep;
use slm_core::view::{DuetView, Side};

use crate::animator::FindJoint;
use crate::feet::{Footing, Placement};
use crate::ik::{self, Reach, hand_rotation, hand_with_palm};
use crate::layers::{self, Grip, sign};
use crate::motions::{Shot, Take};
use crate::skeleton::{Humanoid, LEFT, RIGHT, Rig};

/// Half of a duet at a moment.
pub(crate) fn act<'a>(shot: &'a Shot<'a>, id: DuetId, role: DuetRole, clock: f32) -> Take<'a> {
    let duet = duet(id);
    let posture = duet.posture(role, clock);
    let aloft = posture.legs[LEFT].aloft.min(posture.legs[RIGHT].aloft);
    let mut rig = pose(shot, &posture);
    if role == DuetRole::Partner {
        for contact in duet.contacts(DuetRole::Lead, clock) {
            give_arm(shot, &mut rig, contact, clock);
        }
    }
    let footing = if aloft > 0.5 {
        Footing::Free
    } else {
        Footing::Plant(duet.planted(role, clock))
    };
    Take {
        look: 0.0,
        ..Take::action(rig, footing)
    }
}

/// The whole body as it is written.
pub(crate) fn pose<'a>(shot: &'a Shot<'a>, posture: &Posture) -> Rig<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let mut rig = Rig::new(shot.skeleton, h.pelvis, shot.skeleton.rest_pose(h.pelvis));
    let balance = mass_center(|joint| rig.position(joint), h);
    let hips = euler(posture.turn);
    rig.shift(posture.hips * scale);
    rig.turn(h.pelvis, hips);

    // Every vertebra takes its part in the frame of the one below.
    let part = Quat::IDENTITY.slerp(euler(posture.chest), 1.0 / 3.0);
    let mut chest = hips;
    for joint in h.spine {
        rig.turn(joint, chest * part * chest.inverse());
        chest *= part;
    }
    let nod = Quat::IDENTITY.slerp(euler(posture.head), 0.5);
    rig.turn(h.neck, chest * nod * chest.inverse());
    let neck = chest * nod;
    rig.turn(h.head, neck * nod * neck.inverse());

    let armed = shot.actor.loadout.sword_out > 0.5;
    for side in [LEFT, RIGHT] {
        let holds = side == RIGHT && armed;
        arm(&mut rig, h, side, &posture.arms[side], chest, holds);
    }

    // In the air the body turns around its centre of mass and not around its hips. The legs move
    // that centre and hang from the hips, so they come first.
    let aloft = posture.legs[LEFT].aloft.min(posture.legs[RIGHT].aloft);
    if aloft > 0.0 {
        for side in [LEFT, RIGHT] {
            hang(&mut rig, h, side, &posture.legs[side], hips);
        }
        let goal = balance + posture.hips * scale;
        let error = goal - mass_center(|joint| rig.position(joint), h);
        rig.shift(error * smoothstep(0.0, 1.0, aloft));
    }
    for side in [LEFT, RIGHT] {
        leg(
            shot,
            &mut rig,
            side,
            &posture.legs[side],
            hips,
            posture.turn.y,
        );
    }
    for (name, turn) in &posture.joints {
        if let Some(joint) = shot.skeleton.find(name) {
            rig.turn(joint, chest * euler(*turn) * chest.inverse());
        }
    }
    rig
}

fn euler(turn: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, turn.y, turn.x, turn.z)
}

/// Centre of mass of a body with its joints `at` these places, from the usual shares of its parts.
pub(crate) fn mass_center(at: impl Fn(usize) -> Vec3, h: &Humanoid) -> Vec3 {
    let mut sum = Vec3::ZERO;
    let mut total = 0.0;
    let mut add = |point: Vec3, mass: f32| {
        sum += point * mass;
        total += mass;
    };
    add(at(h.pelvis).lerp(at(h.spine[1]), 0.3), 0.24);
    add(at(h.spine[1]).lerp(at(h.neck), 0.5), 0.27);
    add(at(h.head) + (at(h.head) - at(h.neck)) * 0.6, 0.08);
    for side in [LEFT, RIGHT] {
        add(at(h.upperarm[side]).lerp(at(h.lowerarm[side]), 0.45), 0.027);
        add(at(h.lowerarm[side]).lerp(at(h.hand[side]), 0.6), 0.023);
        add(at(h.thigh[side]).lerp(at(h.calf[side]), 0.43), 0.10);
        add(at(h.calf[side]).lerp(at(h.foot[side]), 0.5), 0.055);
    }
    sum / total
}

/// Angle between a blade and the forearm that no wrist goes beyond, in radians.
const WRIST: f32 = 0.62;

fn arm(rig: &mut Rig, h: &Humanoid, side: usize, arm: &ArmPosture, chest: Quat, holds: bool) {
    // The shoulder blade follows the arm: up with a raised hand, round the ribs with a crossed one.
    let way = arm.at.normalize_or(Vec3::NEG_Y);
    let out = sign(side);
    let raise = 0.42 * smoothstep(-0.25, 1.0, way.y);
    let cross = 0.24 * (-way.z).max(0.0) - 0.22 * way.z.max(0.0) + 0.12 * (-way.x * out).max(0.0);
    let shrug = Quat::from_rotation_z(out * raise) * Quat::from_rotation_y(out * cross);
    rig.turn(h.clavicle[side], chest * shrug * chest.inverse());

    let shoulder = rig.position(h.upperarm[side]);
    let target = shoulder + chest * arm.at * layers::arm_length(rig, h, side);
    let reach = Reach {
        target,
        pole: Some(chest * arm.elbow),
        rotation: None,
        weight: 1.0,
    };
    ik::arm(rig, h, side, &reach);
    let forearm = (rig.position(h.hand[side]) - rig.position(h.lowerarm[side])).normalize();
    let rotation = match arm.blade {
        Some(blade) if holds => {
            let blade = (chest * blade).normalize_or(Vec3::Y);
            let away = blade.angle_between(forearm);
            let axis = forearm
                .cross(blade)
                .normalize_or(forearm.any_orthonormal_vector());
            let open = away.clamp(WRIST, std::f32::consts::PI - WRIST);
            let blade = Quat::from_axis_angle(axis, open - away) * blade;
            hand_rotation(forearm - blade * forearm.dot(blade), blade)
        }
        _ => {
            let palm = chest * arm.palm;
            let palm = palm - forearm * palm.dot(forearm);
            hand_with_palm(
                side,
                forearm,
                palm.normalize_or(forearm.any_orthonormal_vector()),
            )
        }
    };
    let hand = rig.position(h.hand[side]);
    ik::arm(
        rig,
        h,
        side,
        &Reach {
            target: hand,
            rotation: Some(rotation),
            ..reach
        },
    );
    if holds {
        return;
    }
    let (open, fist) = (Grip::RELAXED, Grip::HILT);
    let mix = |a: f32, b: f32| a + (b - a) * arm.grip;
    Grip {
        index: mix(open.index, fist.index),
        others: mix(open.others, fist.others),
        thumb: mix(open.thumb, fist.thumb),
    }
    .apply(rig, h, side, 1.0);
}

/// A leg that hangs from the hips.
fn hang(rig: &mut Rig, h: &Humanoid, side: usize, leg: &LegPosture, hips: Quat) {
    let length = leg_length(rig, h, side);
    let target = rig.position(h.thigh[side]) + hips * leg.hang * length;
    ik::leg(
        rig,
        h,
        side,
        &Reach {
            target,
            pole: Some(hips * leg.knee),
            rotation: None,
            weight: 1.0,
        },
    );
    // The foot follows the shin.
    let shin = rig.rotation(h.calf[side]) * layers::rest_rotation(rig, h.calf[side]).inverse();
    let toes = Quat::from_rotation_x(-0.95 * leg.point);
    let foot = shin * toes * layers::rest_rotation(rig, h.foot[side]);
    rig.set_rotation(h.foot[side], foot);
    let curl = shin * toes * Quat::from_rotation_x(-0.25 * leg.point);
    rig.set_rotation(
        h.ball[side],
        curl * layers::rest_rotation(rig, h.ball[side]),
    );
}

fn leg_length(rig: &Rig, h: &Humanoid, side: usize) -> f32 {
    let joints = &rig.skeleton.joints;
    joints[h.calf[side]].translation.length() + joints[h.foot[side]].translation.length()
}

/// A leg on the floor, in the air or on its way from one to the other.
fn leg(shot: &Shot, rig: &mut Rig, side: usize, leg: &LegPosture, hips: Quat, yaw: f32) {
    let (h, scale) = (shot.h, shot.scale());
    if leg.aloft > 0.0 {
        hang(rig, h, side, leg, hips);
    }
    if leg.aloft >= 1.0 {
        return;
    }
    let ankle = rig.skeleton.joints[h.foot[side]]
        .inverse_bind
        .inverse()
        .w_axis
        .truncate();
    let ball = rig.skeleton.joints[h.ball[side]]
        .inverse_bind
        .inverse()
        .w_axis
        .truncate();
    let heading = Quat::from_rotation_y(yaw - sign(side) * leg.out);
    // The sole turns around its ball; the toes stay flat until the foot leaves the floor.
    let roll = heading * Quat::from_rotation_x(-leg.heel);
    let floor = Quat::from_rotation_y(yaw) * leg.ball * scale + Vec3::Y * ball.y;
    let target = floor + roll * (ankle - ball);
    let weight = 1.0 - leg.aloft;
    let knee = heading * Vec3::new(0.12 * sign(side), 0.0, -1.0);
    let reach = Reach {
        target,
        pole: Some(knee),
        rotation: Some(roll * layers::rest_rotation(rig, h.foot[side])),
        weight,
    };
    ik::leg(rig, h, side, &reach);
    let toes = crate::skeleton::nlerp(
        rig.rotation(h.ball[side]),
        heading * layers::rest_rotation(rig, h.ball[side]),
        weight,
    );
    rig.set_rotation(h.ball[side], toes);
}

// --- Holding each other -------------------------------------------------------------------------

/// His arm goes where both hands are to meet.
fn give_arm(shot: &Shot, rig: &mut Rig, contact: &Contact, clock: f32) {
    let Some((view, meeting)) = shot.actor.body.duet.zip(contact.meeting(clock)) else {
        return;
    };
    let h = shot.h;
    let Some(joint) = shot.skeleton.find(&contact.on.1) else {
        return;
    };
    let Some(side) = [LEFT, RIGHT].into_iter().find(|&s| h.lowerarm[s] == joint) else {
        return;
    };
    let duet = duet(view.id);
    let (feet, heading) = duet.place(contact.who, clock, view.anchor, view.yaw);
    // Her hips may face elsewhere than she is heading.
    let heading = heading + duet.posture(contact.who, clock).turn.y;
    let point = shot
        .place
        .to_model(feet + Quat::from_rotation_y(heading) * meeting);
    let shoulder = rig.position(h.upperarm[side]);
    let past = rig.skeleton.joints[h.hand[side]].translation.length() - contact.on.2.length();
    let way = (point - shoulder).normalize_or(Vec3::NEG_Z);
    let hand = rig.rotation(h.hand[side]);
    ik::arm(
        rig,
        h,
        side,
        &Reach {
            target: point + way * past,
            pole: None,
            rotation: Some(hand),
            weight: contact.weight(clock),
        },
    );
}

/// From the axis of a limb to the wrist of the hand around it, in metres for legs of the library:
/// along the fingers and out of the palm.
pub(crate) const PALM: [f32; 2] = [0.080, 0.050];

/// Closes her hands on the final joints of whoever she dances with.
pub(crate) fn hold(
    rig: &mut Rig,
    h: &Humanoid,
    view: &DuetView,
    partner: FindJoint,
    place: Placement,
    scale: f32,
) {
    for contact in duet(view.id).contacts(view.role, view.clock) {
        let Some(joint) = partner(&contact.on.1) else {
            continue;
        };
        let side = if contact.hand == Side::Left {
            LEFT
        } else {
            RIGHT
        };
        let point = place.to_model(joint.transform_point3(contact.on.2));
        let limb = place
            .direction(joint.y_axis.truncate())
            .normalize_or(Vec3::Y);
        let weight = contact.weight(view.clock);
        let shoulder = rig.position(h.upperarm[side]);
        // The fingers point on from the arm and wrap around the limb.
        let way = point - shoulder;
        let fingers = (way - limb * way.dot(limb)).normalize_or(limb.any_orthonormal_vector());
        let written = rig.rotation(h.hand[side]);
        let (rotation, palm) = [1.0, -1.0]
            .map(|turn| {
                let palm = fingers.cross(limb) * turn;
                (hand_with_palm(side, fingers, palm), palm)
            })
            .into_iter()
            .min_by(|a, b| {
                let strain = |q: Quat| q.angle_between(written);
                strain(a.0).total_cmp(&strain(b.0))
            })
            .expect("two ways to hold");
        let target = point - (fingers * PALM[0] + palm * PALM[1]) * scale;
        ik::arm(
            rig,
            h,
            side,
            &Reach {
                target,
                pole: None,
                rotation: Some(rotation),
                weight,
            },
        );
        Grip {
            index: 0.75,
            others: 0.85,
            thumb: 0.35,
        }
        .apply(rig, h, side, weight);
    }
}

/// Seconds into the duet. Without the numbers of the simulation the motion counts for itself.
pub(crate) fn clock(view: Option<&DuetView>, time: f32) -> f32 {
    view.map_or(time, |view| view.clock)
}
