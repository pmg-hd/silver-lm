//! Walk, jog and sprint cycles: measured from the clips and blended at the real speed.

use glam::{Quat, Vec3};
use slm_core::math::{damp, damp_angle, smoothstep, wrap_angle};

use crate::clips::{Clip, ClipId, ClipLibrary, Retarget};
use crate::ik::{self, Reach};
use crate::skeleton::{Humanoid, LEFT, RIGHT, Rig};

/// What a cyclic clip does with its feet, measured once when the library loads.
#[derive(Clone, Copy, Debug)]
pub struct Cycle {
    /// Phase at which each foot lands.
    pub contact: [f32; 2],
    /// Fraction of the cycle each foot stays down.
    pub duty: f32,
    /// Distance covered by one cycle at the speed for which it was made, for the library
    /// skeleton.
    pub length: f32,
    /// Mean height of the hips, for the library skeleton.
    pub hips: f32,
}

impl Cycle {
    pub fn measure(library: &ClipLibrary, id: ClipId) -> Self {
        const SAMPLES: usize = 96;
        let clip = library.get(id);
        let (skeleton, h) = (&library.skeleton, &library.humanoid);
        let identity = Retarget::new(library, skeleton, h);
        let mut tracks = [[Vec3::ZERO; 2]; SAMPLES];
        let mut hips = 0.0;
        for (i, feet) in tracks.iter_mut().enumerate() {
            let mut pose = skeleton.rest_pose(h.pelvis);
            identity.sample(
                clip,
                clip.duration * i as f32 / SAMPLES as f32,
                true,
                &mut pose,
            );
            let rig = Rig::new(skeleton, h.pelvis, pose);
            hips += rig.position(h.pelvis).y / SAMPLES as f32;
            for side in [LEFT, RIGHT] {
                feet[side] = rig.position(h.ball[side]);
            }
        }
        let dt = clip.duration / SAMPLES as f32;
        let mut contact = [0.0; 2];
        let mut duty = 0.0;
        let mut speeds = Vec::new();
        for side in [LEFT, RIGHT] {
            let track = tracks.map(|feet| feet[side]);
            let floor = track.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            // Characters face -Z, so a planted foot travels towards +Z.
            let back = |i: usize| {
                (track[(i + 1) % SAMPLES].z - track[(i + SAMPLES - 1) % SAMPLES].z) / (2.0 * dt)
            };
            let down = |i: usize| track[i % SAMPLES].y < floor + 0.042 && back(i % SAMPLES) > 0.2;
            // Longest run of planted samples, allowing it to wrap around the end of the clip.
            let run = |start: usize| (0..SAMPLES).take_while(|k| down(start + k)).count();
            let start = (0..SAMPLES).max_by_key(|&i| run(i)).unwrap_or(0);
            let length = run(start).max(1);
            contact[side] = start as f32 / SAMPLES as f32;
            duty += 0.5 * length as f32 / SAMPLES as f32;
            speeds.extend((0..length).map(|k| back((start + k) % SAMPLES)));
        }
        speeds.sort_by(f32::total_cmp);
        let speed = speeds[speeds.len() / 2];
        Self {
            contact,
            duty,
            length: speed * clip.duration,
            hips,
        }
    }

    /// Clip time for a normalised phase in which the left foot lands at 0 and the right at 0.5.
    fn time(&self, clip: &Clip, phase: f32) -> f32 {
        let [left, right] = self.contact;
        let half = (right - left).rem_euclid(1.0);
        let local = if phase < 0.5 {
            phase * 2.0 * half
        } else {
            half + (phase - 0.5) * 2.0 * (1.0 - half)
        };
        (left + local).rem_euclid(1.0) * clip.duration
    }
}

/// Distance covered by one step (half a cycle) at `speed` m/s for a 0.83 m leg.
pub fn step_length(speed: f32) -> f32 {
    0.30 + 0.29 * speed
}

/// Style of walking of a character.
#[derive(Clone, Copy, Debug)]
pub struct GaitStyle {
    pub walk: ClipId,
    /// Multiplies the distance between feet across the body.
    pub width: f32,
    /// Longer steps read heavier.
    pub step: f32,
    /// How much of the rise and fall of the clips stays. They were made for heavier runners.
    pub bounce: f32,
    /// Raises the hips while walking: straighter legs, prouder gait. Metres for a 1.8 m skeleton.
    pub rise: f32,
}

/// Which feet are on the floor.
pub type Contacts = [bool; 2];

/// Phase and direction of the locomotion cycle of one actor.
#[derive(Clone, Debug, Default)]
pub struct Gait {
    /// 0 = left foot lands, 0.5 = right foot lands.
    pub phase: f32,
    /// 0 standing .. 1 moving.
    pub moving: f32,
    speed: f32,
    /// Direction of travel relative to the hips, in `(-PI/2, PI/2]` once `backwards` is applied.
    heading: f32,
    backwards: bool,
    /// Feet whose landing the cycle passed during the last [`Gait::advance`].
    pub struck: Contacts,
}

impl Gait {
    /// Advances the cycle. `velocity` is horizontal and in model space.
    pub fn advance(&mut self, velocity: Vec3, scale: f32, style: &GaitStyle, dt: f32) {
        let speed = velocity.length();
        self.speed = damp(self.speed, speed, 22.0, dt);
        let moving = if speed > 0.25 { 1.0 } else { 0.0 };
        self.moving = damp(
            self.moving,
            moving,
            if moving > 0.5 { 16.0 } else { 11.0 },
            dt,
        );
        if speed < 0.25 {
            return;
        }
        // 0 = forward, positive to the left.
        let angle = (-velocity.x).atan2(-velocity.z);
        let limit = if self.backwards { 1.75 } else { 2.0 };
        self.backwards = angle.abs() > limit;
        let folded = if self.backwards {
            wrap_angle(angle + std::f32::consts::PI)
        } else {
            angle
        };
        self.heading = if self.moving < 0.2 {
            folded
        } else {
            damp_angle(self.heading, folded, 13.0, dt)
        };
        let step = scale * style.step * step_length(speed / scale);
        let direction = if self.backwards { -1.0 } else { 1.0 };
        let rate = speed / (2.0 * step);
        self.struck = [0.0, 0.5]
            .map(|landing| (direction * (landing - self.phase)).rem_euclid(1.0) < rate * dt);
        self.phase = (self.phase + direction * rate * dt).rem_euclid(1.0);
    }

    /// Whether a foot may already be coming down: walkers touch with the heel a little before the
    /// foot is planted. Right after leaving the floor its toes skim over it as well.
    pub fn landing(&self, side: usize) -> bool {
        let landing = [0.0, 0.5][side];
        self.backwards || (landing - self.phase).rem_euclid(1.0) < 0.17
    }

    /// Makes the next movement start with the foot that is already ahead.
    pub fn restart(&mut self, left_ahead: bool) {
        self.phase = if left_ahead { 0.02 } else { 0.52 };
    }

    /// Poses the whole body for the current speed. Returns the planted feet.
    pub fn pose<'a>(
        &self,
        library: &ClipLibrary,
        retarget: &Retarget,
        h: &Humanoid,
        style: &GaitStyle,
        crouched: bool,
        mut rig: Rig<'a>,
    ) -> (Rig<'a>, Contacts) {
        let speed = self.speed / retarget.scale;
        let upright = [
            (style.walk, 1.0),
            (ClipId::Jog, smoothstep(1.7, 3.4, speed)),
            (ClipId::Sprint, smoothstep(6.0, 8.2, speed)),
        ];
        let low = [(ClipId::CrouchWalk, 1.0)];
        let layers: &[(ClipId, f32)] = if crouched { &low } else { &upright };
        let (mut length, mut duty, mut height) = (0.0, 0.0, 0.0);
        let mut pose = rig.pose.clone();
        let mut layer = rig.pose.clone();
        for (i, &(id, weight)) in layers.iter().enumerate() {
            if weight <= 0.0 {
                continue;
            }
            let (clip, cycle) = (library.get(id), library.cycle(id));
            retarget.sample(clip, cycle.time(clip, self.phase), true, &mut layer);
            if i == 0 {
                pose.clone_from(&layer);
            } else {
                pose.blend(&layer, weight);
            }
            length += (cycle.length - length) * weight;
            duty += (cycle.duty - duty) * weight;
            height += (cycle.hips - height) * weight;
        }
        rig.pose = pose;
        rig.refresh();
        let rise = if crouched {
            0.0
        } else {
            style.rise * (1.0 - smoothstep(1.9, 3.4, speed))
        };
        let middle = height * retarget.scale + retarget.heel;
        let swing = rig.position(h.pelvis).y - middle;
        let raised = Vec3::Y * (swing * (style.bounce - 1.0) + rise * retarget.scale);
        rig.shift(raised);

        // Hips turn part of the way towards the direction of travel, the chest stays on target.
        let hips = self.heading * 0.55;
        if hips.abs() > 1e-3 {
            rig.turn(h.pelvis, Quat::from_rotation_y(hips));
            for joint in h.spine {
                rig.turn(joint, Quat::from_rotation_y(-hips / 3.0));
            }
        }

        // Scale the stride of the clip to the distance the body really covers, and steer it.
        let covered = 2.0 * style.step * step_length(speed);
        let ratio = (covered / length).clamp(0.0, 1.6);
        let forward = Quat::from_rotation_y(hips) * Vec3::NEG_Z;
        let right = Quat::from_rotation_y(hips) * Vec3::X;
        let travel = Quat::from_rotation_y(self.heading) * Vec3::NEG_Z;
        let pelvis = rig.position(h.pelvis);
        let ankle_rest = retarget.ankle();
        for side in [LEFT, RIGHT] {
            let ankle = rig.position(h.foot[side]) - raised;
            let offset = ankle - pelvis;
            let across = offset.dot(right) * style.width;
            let along = offset.dot(forward) * ratio;
            let lift = (ankle.y - ankle_rest).max(0.0) * smoothstep(0.0, 0.7, ratio).max(0.35);
            let target = Vec3::new(pelvis.x, 0.0, pelvis.z)
                + right * across
                + travel * along
                + Vec3::Y
                    * if ankle.y > ankle_rest {
                        ankle_rest + lift
                    } else {
                        ankle.y
                    };
            ik::leg(
                &mut rig,
                h,
                side,
                &Reach {
                    target,
                    pole: None,
                    rotation: None,
                    weight: 1.0,
                },
            );
        }
        // Let go just before the leg runs out of reach.
        let planted = |start: f32| (self.phase - start).rem_euclid(1.0) < duty * 0.92;
        (rig, [planted(0.0), planted(0.5)])
    }
}
