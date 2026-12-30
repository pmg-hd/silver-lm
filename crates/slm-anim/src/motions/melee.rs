//! Silver's close combat. Arms use the same shoulder, elbow and grip solver as the duets.
//! The two balls of the feet start at fixed marks, so the hips can drive each strike.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};
use slm_core::duet::{ArmPosture, LegPosture, Posture};
use slm_core::math::{flat, smoothstep};

use super::{Footing, LEFT, RIGHT, Rig, Shot, Take, duet, layers, sign};

/// Ease in, keep the shape through contact, then release it.
fn pulse(p: f32, start: f32, full: f32, until: f32, end: f32) -> f32 {
    smoothstep(start, full, p) * (1.0 - smoothstep(until, end, p))
}

/// The foot turns about the ball. Its offset in the pose is relative to the turning hips.
fn plant(side: usize, hip_yaw: f32, heading: f32, heel: f32) -> LegPosture {
    let mark = if side == LEFT {
        Vec3::new(-0.16, 0.0, -0.29)
    } else {
        Vec3::new(0.21, 0.0, 0.09)
    };
    LegPosture {
        ball: Quat::from_rotation_y(-hip_yaw) * mark,
        out: (hip_yaw - heading) * sign(side),
        heel,
        aloft: 0.0,
        hang: Vec3::NEG_Y,
        knee: Vec3::NEG_Z,
        point: 0.0,
    }
}

/// Both hands in front of the jaw. Distances are fractions of the arm's length.
fn fist(side: usize) -> ArmPosture {
    let s = sign(side);
    ArmPosture {
        at: Vec3::new(-0.07 * s, 0.065, if side == LEFT { -0.53 } else { -0.45 }),
        elbow: Vec3::new(0.35 * s, -1.0, 0.15),
        palm: Vec3::new(-s, 0.0, 0.25),
        blade: None,
        grip: 1.0,
    }
}

fn base(clock: f32) -> Posture<'static> {
    let shift = (clock * 4.4).sin();
    Posture {
        hips: Vec3::new(-0.015, -0.09 + 0.008 * shift, -0.012 * shift),
        turn: Vec3::new(-0.055, -0.28, 0.0),
        chest: Vec3::new(-0.055, -0.12, 0.0),
        head: Vec3::ZERO,
        arms: [fist(LEFT), fist(RIGHT)],
        legs: [
            plant(LEFT, -0.28, 0.04, 0.0),
            plant(RIGHT, -0.28, -0.52, 0.12),
        ],
        joints: Vec::new(),
    }
}

fn solve<'a>(shot: &'a Shot<'a>, pose: &Posture) -> Rig<'a> {
    let mut rig = duet::pose(shot, pose);
    if shot.actor.loadout.unarmed {
        // Close the space normally occupied by the hilt, thumb outside the folded fingers.
        let closed = layers::Grip {
            index: 1.40,
            others: 1.35,
            thumb: 0.68,
        };
        for side in [LEFT, RIGHT] {
            closed.apply(&mut rig, shot.h, side, pose.arms[side].grip);
        }
    }
    rig
}

/// Shoulder-relative targets are written facing the opponent. Convert into the chest frame
/// before solving, so that the rear fist stays on guard when the other shoulder punches through.
fn facing<'a>(shot: &'a Shot<'a>, mut pose: Posture) -> Rig<'a> {
    let undo = Quat::from_rotation_y(-pose.turn.y - pose.chest.y);
    for arm in &mut pose.arms {
        arm.at = undo * arm.at;
        arm.elbow = undo * arm.elbow;
        arm.palm = undo * arm.palm;
        arm.blade = arm.blade.map(|blade| undo * blade);
    }
    let mut rig = solve(shot, &pose);
    layers::face_direction(&mut rig, shot.h, Vec3::NEG_Z, 0.0, 0.96);
    rig
}

pub(super) fn ready<'a>(shot: &'a Shot<'a>) -> Rig<'a> {
    facing(shot, base(shot.clock))
}

pub(super) fn strike<'a>(shot: &'a Shot<'a>, step: u8, p: f32) -> Take<'a> {
    if step == 2 {
        return kick(shot, p);
    }
    let mut pose = base(shot.clock);
    let (hand, hit) = if step == 0 {
        (LEFT, 0.29)
    } else {
        (RIGHT, 0.32)
    };
    let s = sign(hand);
    let load = pulse(p, 0.0, 0.08, 0.09, hit);
    let drive = pulse(p, 0.04, hit - 0.05, hit + 0.07, 0.88);
    let punch = pulse(p, 0.10, hit, hit + 0.045, 0.76);
    let yaw = pose.turn.y + s * (if hand == RIGHT { 0.66 } else { 0.26 }) * drive;
    pose.hips += Vec3::new(-0.046 * drive, -0.04 * load, 0.028 * load - 0.082 * drive);
    pose.turn.y = yaw;
    pose.chest.y += s * (0.44 * punch - 0.17 * load);
    pose.chest.x -= 0.10 * drive;
    pose.chest.z = s * 0.07 * punch;
    pose.legs = [
        plant(LEFT, yaw, 0.04, 0.0),
        plant(RIGHT, yaw, -0.52 + 0.45 * drive, 0.12 + 0.38 * drive),
    ];
    // When the simulation closes a gap, step onto the lead foot instead of dragging it.
    let stride = smoothstep(0.5, 3.0, flat(shot.velocity).length());
    let step = stride * pulse(p, 0.0, 0.12, hit - 0.07, hit + 0.04);
    pose.legs[LEFT].ball.y += 0.065 * step;
    let planted = [step < 0.01, stride < 0.01 || p < 0.20];
    let arm = &mut pose.arms[hand];
    arm.at.z += 0.08 * load;
    arm.at = arm.at.lerp(Vec3::new(-s * 0.12, 0.2, -0.96), punch);
    arm.elbow.x += s * 0.7 * drive;
    arm.palm = arm.palm.lerp(Vec3::NEG_Y, punch);
    pose.arms[1 - hand].at += Vec3::new(-0.04 * s, 0.05, -0.15) * drive;
    Take::action(facing(shot, pose), Footing::Plant(planted))
}

/// Cut out of a change of guard. From her fists she sinks and rises behind a vertical arc.
/// From the pistols she steps through a long horizontal draw with the other arm trailing.
pub(super) fn draw_cut<'a>(shot: &'a Shot<'a>, p: f32, rising: bool) -> Take<'a> {
    let mut pose = base(shot.clock);
    let hit = if rising { 0.34 } else { 0.42 };
    let load = pulse(p, 0.0, 0.11, hit - 0.16, hit);
    let drive = pulse(p, hit - 0.23, hit, hit + 0.13, 0.96);
    let swing = smoothstep(hit - 0.20, hit + 0.20, p);
    let recover = smoothstep(hit + 0.23, 1.0, p);
    let yaw = pose.turn.y - 0.32 * load + 0.70 * drive;
    pose.turn.y = yaw;
    pose.chest.y += 0.33 * drive - 0.24 * load;
    pose.chest.x += if rising {
        0.19 * drive - 0.24 * load
    } else {
        -0.22 * drive
    };
    pose.hips.y += if rising {
        0.07 * drive - 0.14 * load
    } else {
        -0.12 * drive
    };
    pose.hips.z += 0.07 * load - if rising { 0.055 } else { 0.17 } * drive;
    let step = pulse(p, 0.02, 0.14, hit - 0.11, hit);
    pose.legs[LEFT] = plant(LEFT, yaw, 0.04, 0.0);
    pose.legs[LEFT].ball.y += 0.10 * step;
    pose.legs[RIGHT] = plant(RIGHT, yaw, -0.52 + 0.46 * drive, 0.12 + 0.50 * drive);
    let axis = if rising {
        Vec3::new(-0.25, 0.97, 0.0)
    } else {
        Vec3::new(-0.98, -0.19, 0.0)
    };
    let angle = 2.45 * (swing - 0.5) + if rising { 0.46 * load } else { 0.0 };
    let blade = Vec3::NEG_Z * angle.cos() + axis * angle.sin();
    let height = if rising { -0.12 + 0.19 * load } else { 0.16 };
    let from = Vec3::new(-0.04, height, -0.52) + axis * (swing - 0.5) * 1.05;
    let reach = pulse(p, hit - 0.18, hit, hit + 0.02, hit + 0.24);
    let right = &mut pose.arms[RIGHT];
    right.at = (from - Vec3::Z * (0.43 * reach)).lerp(Vec3::new(0.30, -0.88, 0.0), recover);
    right.elbow = Vec3::new(0.8, -0.6, 0.25);
    if !rising {
        right.elbow = Vec3::new(0.17, -1.2, 0.0).lerp(right.elbow, recover);
    }
    right.blade = Some(blade.lerp(Vec3::new(0.42, -0.42, -0.72), recover));
    pose.arms[LEFT].at = Vec3::new(-0.16, -0.31, -0.35).lerp(Vec3::new(-0.64, -0.45, 0.41), drive);
    pose.arms[LEFT].grip = 0.25;
    Take::action(facing(shot, pose), Footing::Plant([step < 0.01, p < 0.20]))
}

/// The simulation owns the jump arc. Turn around the body's centre of mass, pull the knees
/// in to spin, then open the legs and reacquire the target before the descending shot.
pub(super) fn backflip<'a>(shot: &'a Shot<'a>, p: f32) -> Take<'a> {
    let mut pose = base(shot.clock);
    let tuck = pulse(p, 0.12, 0.32, 0.48, 0.70);
    let open = smoothstep(0.50, 0.73, p);
    let reach = smoothstep(0.58, 0.72, p);
    pose.hips = Vec3::ZERO;
    pose.turn = Vec3::X * (TAU * smoothstep(0.02, 0.76, p));
    pose.chest = Vec3::X * (-0.50 * tuck);
    pose.head = Vec3::X * (-0.18 * tuck);
    for side in [LEFT, RIGHT] {
        let s = sign(side);
        let leg = &mut pose.legs[side];
        leg.aloft = 1.0;
        leg.hang = Vec3::new(0.06 * s, -0.95 + 0.12 * open, s * (0.14 + 0.14 * open))
            .lerp(Vec3::new(0.12 * s, -0.22, -0.40 + 0.09 * s), tuck);
        leg.knee = Vec3::new(0.10 * s, tuck, -1.0);
        leg.point = 0.66 * (1.0 - open);
        let arm = &mut pose.arms[side];
        arm.at = Vec3::new(0.52 * s, 0.66, -0.18)
            .lerp(Vec3::new(0.27 * s, -0.64, -0.44), tuck)
            .lerp(Vec3::new(0.13 * s, -0.05, -0.84), open);
    }
    let mut rig = solve(shot, &pose);
    let direction = shot
        .body()
        .aim
        .map_or(Vec3::NEG_Z, |aim| shot.place.direction(aim));
    if reach > 0.0 {
        layers::turn_chest(&mut rig, shot.h, direction, 0.82 * reach);
        layers::face_direction(&mut rig, shot.h, direction, 0.0, reach);
        layers::aim_pistols(&mut rig, shot.h, direction, shot.body().recoil, reach);
    }
    Take {
        look: 0.0,
        ..Take::action(rig, Footing::Free)
    }
}

/// A clockwise turn on the lead foot. Chamber the rear knee before extending the heel, pull
/// it back under the hip, then complete the turn before taking weight on that leg again.
fn kick<'a>(shot: &'a Shot<'a>, p: f32) -> Take<'a> {
    let mut pose = base(shot.clock);
    let pivot = smoothstep(0.035, 0.4, p);
    let finish = smoothstep(0.49, 0.86, p);
    let balance = pulse(p, 0.0, 0.25, 0.61, 0.94);
    let lift = pulse(p, 0.05, 0.19, 0.65, 0.86);
    let chamber = pulse(p, 0.12, 0.30, 0.54, 0.75);
    let extend = pulse(p, 0.27, 0.40, 0.44, 0.62);
    let yaw = -0.28 - 4.43 * pivot - (TAU - 4.43) * finish;
    let toe = 0.04 - 3.5 * smoothstep(0.02, 0.34, p) - (TAU - 3.5) * finish;
    pose.hips += Vec3::new(-0.115, 0.01, -0.16) * balance;
    pose.hips.y += 0.075 * extend - 0.06 * pulse(p, 0.63, 0.80, 0.84, 1.0);
    pose.turn = Vec3::new(-0.055, yaw, 0.29 * extend);
    pose.chest = Vec3::new(-0.055, -0.12 - 0.22 * chamber, 0.23 * extend);
    pose.head.y = 0.4 - 1.5 * pulse(p, 0.0, 0.12, 0.53, 0.82);
    pose.head.z = -0.37 * extend;
    pose.legs[LEFT] = plant(LEFT, yaw, toe, 0.42 * balance);
    // At speed she skips into the turn and sets the pivot foot down just before the hit.
    let skip = smoothstep(2.0, 5.0, flat(shot.velocity).length()) * pulse(p, 0.0, 0.14, 0.20, 0.38);
    pose.legs[LEFT].ball.y += 0.11 * skip;
    pose.hips.y += 0.07 * skip;
    let rear = &mut pose.legs[RIGHT];
    *rear = plant(RIGHT, yaw, -0.52, 0.12 + 0.4 * lift);
    rear.aloft = lift;
    rear.knee = Vec3::new(0.48, 0.42, -0.95);
    rear.hang = Vec3::new(0.19, -0.75, 0.26)
        .lerp(Vec3::new(0.41, -0.24, 0.11), chamber)
        .lerp(Vec3::new(0.99, 0.07, 0.0), extend);
    for side in [LEFT, RIGHT] {
        let arm = &mut pose.arms[side];
        let balance_arm = if side == LEFT {
            Vec3::new(-0.78, -0.40, 0.06)
        } else {
            Vec3::new(-0.18, 0.05, -0.48)
        };
        arm.at = Quat::from_rotation_y(0.4) * arm.at;
        arm.at = arm.at.lerp(balance_arm, chamber);
        arm.grip -= 0.55 * chamber;
    }
    let mut rig = solve(shot, &pose);
    layers::face_direction(&mut rig, shot.h, Vec3::NEG_Z, 0.12, extend);
    Take {
        look: 0.0,
        ..Take::action(rig, Footing::Plant([skip < 0.01, lift == 0.0]))
    }
}

/// Catch the impact close to the body, then sweep across the line of fire and recover.
pub(super) fn guard<'a>(shot: &'a Shot<'a>, deflect: Option<f32>) -> Take<'a> {
    let mut pose = base(shot.clock);
    let hit = deflect.map_or(0.0, |t| (-t * 23.0).exp());
    let sweep = deflect.map_or(0.0, |t| pulse(t, 0.02, 0.14, 0.19, 0.42));
    pose.hips += Vec3::new(-0.035, -0.045 - 0.035 * hit, 0.04 * hit);
    pose.chest.y += 0.32 + 0.22 * hit - 0.44 * sweep;
    if shot.actor.loadout.unarmed {
        for side in [LEFT, RIGHT] {
            let s = sign(side);
            let arm = &mut pose.arms[side];
            arm.at = Vec3::new(-0.13 * s, 0.24, -0.42 + 0.06 * hit);
            arm.elbow.x = s * 0.12;
            arm.at.x += s * 0.46 * sweep;
        }
    } else {
        let right = &mut pose.arms[RIGHT];
        right.at = Vec3::new(
            0.07 + 0.31 * sweep,
            -0.32 + 0.18 * sweep,
            -0.78 + 0.15 * hit,
        );
        right.blade = Some(Vec3::new(-0.78 + 1.08 * sweep, 0.68, -0.22 - 0.46 * sweep));
        let left = &mut pose.arms[LEFT];
        left.at = Vec3::new(0.21, 0.04, -0.45);
        left.grip = 0.48;
    }
    let mut rig = facing(shot, pose);
    if shot.holds_sword() && !shot.actor.loadout.unarmed {
        // Show the flat of the blade to the shot rather than catching it edge-on.
        rig.turn_local(shot.h.hand[RIGHT], Quat::from_rotation_z(-0.43));
    }
    Take {
        look: 0.55,
        breath: 0.35,
        ..Take::action(rig, Footing::Plant([true, true]))
    }
}
