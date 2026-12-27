//! Keeps feet on the ground: planted feet stay where they landed, standing feet take small steps
//! instead of sliding, and both follow stairs and slopes.

use glam::{Quat, Vec3};
use slm_core::math::{damp, damp_vec3, flat, smoothstep, wrap_angle, yaw_of};

use crate::body::Sole;
use crate::gait::Contacts;
use crate::ik::{self, Reach};
use crate::skeleton::{Humanoid, LEFT, RIGHT, Rig};

/// How the current motion uses its feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Footing {
    /// In the air, in the water, on a wall: the pose decides.
    Free,
    /// Walking or running; feet on the floor are pinned to it.
    Gait(Contacts),
    /// Standing: feet stay put and step when the body moved away from them.
    Stand,
    /// The clip plants and lifts the feet; only the terrain is corrected.
    Clip,
    /// The same, but these feet carry a turn: their balls stay where they are.
    Plant(Contacts),
}

#[derive(Clone, Copy, Debug)]
struct Step {
    from: Vec3,
    time: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Foot {
    /// World position (at floor level of the actor) this foot is pinned to.
    pin: Option<Vec3>,
    /// The pin holds the ball of a rolling foot instead of the ankle of a standing one.
    rolling: bool,
    pin_yaw: f32,
    step: Option<Step>,
    /// Horizontal correction of the pose, world space.
    offset: Vec3,
    /// Extra height while stepping.
    lift: f32,
    yaw: f32,
    /// Height and slope of the ground relative to the actor.
    ground: f32,
    normal: Vec3,
}

const STEP_TIME: f32 = 0.22;

/// Placement state of both feet of one actor.
#[derive(Clone, Debug)]
pub struct Feet {
    feet: [Foot; 2],
    /// Feet that finished a step of their own during the last [`Feet::solve`].
    pub settled: [bool; 2],
    /// Smoothed blend of the whole layer.
    weight: f32,
    hips: f32,
}

impl Default for Feet {
    fn default() -> Self {
        let foot = Foot {
            normal: Vec3::Y,
            ..Foot::default()
        };
        Self {
            feet: [foot; 2],
            settled: [false; 2],
            weight: 0.0,
            hips: 0.0,
        }
    }
}

/// Where the actor is in the world.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Placement {
    pub fn to_world(self, p: Vec3) -> Vec3 {
        self.position + self.rotation * p
    }

    pub fn to_model(self, p: Vec3) -> Vec3 {
        self.rotation.inverse() * (p - self.position)
    }

    pub fn direction(self, d: Vec3) -> Vec3 {
        self.rotation.inverse() * d
    }
}

impl Feet {
    /// Forgets where the feet were (teleports).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Height given to the floor under a foot, relative to the actor.
    pub fn floor(&self, side: usize) -> f32 {
        self.feet[side].ground
    }

    /// Whether a standing foot is on its way to a better place.
    pub fn stepping(&self, side: usize) -> bool {
        self.feet[side].step.is_some()
    }

    /// Solves both legs of `rig`. `scale` is the leg length ratio and `ankle` the standing height
    /// of the ankles over the `soles`. `lean` tilts the body over its feet.
    #[allow(clippy::too_many_arguments)]
    pub fn solve(
        &mut self,
        rig: &mut Rig,
        h: &Humanoid,
        footing: Footing,
        place: Placement,
        ground: &dyn Fn(Vec3) -> Option<(f32, Vec3)>,
        scale: f32,
        ankle: f32,
        soles: &[Sole; 2],
        lean: Quat,
        dt: f32,
    ) {
        let grounded = footing != Footing::Free;
        self.settled = [false; 2];
        self.weight = damp(
            self.weight,
            if grounded { 1.0 } else { 0.0 },
            if grounded { 24.0 } else { 16.0 },
            dt,
        );
        let posed =
            [LEFT, RIGHT].map(|side| (rig.position(h.foot[side]), rig.rotation(h.foot[side])));
        rig.turn_body(Vec3::ZERO, lean);
        if !grounded {
            for foot in &mut self.feet {
                (foot.pin, foot.step) = (None, None);
                foot.offset = damp_vec3(foot.offset, Vec3::ZERO, 14.0, dt);
                foot.lift = damp(foot.lift, 0.0, 14.0, dt);
                foot.yaw = damp(foot.yaw, 0.0, 14.0, dt);
                foot.ground = damp(foot.ground, 0.0, 14.0, dt);
                foot.normal = damp_vec3(foot.normal, Vec3::Y, 14.0, dt);
            }
            self.hips = damp(self.hips, 0.0, 14.0, dt);
            if self.weight < 0.02 {
                return;
            }
        } else {
            for side in [LEFT, RIGHT] {
                self.place_foot(side, posed[side].0, rig, h, footing, place, scale, dt);
                self.probe(side, posed[side].0, place, ground, scale, dt);
            }
            // Sink until the lower foot reaches the floor, rise a little when both are up.
            let (low, high) = (
                self.feet[0].ground.min(self.feet[1].ground),
                self.feet[0].ground.max(self.feet[1].ground),
            );
            let target = low.min(0.0) + low.max(0.0) * 0.8 + (high - low) * 0.08;
            self.hips = damp(
                self.hips,
                target.clamp(-0.42 * scale, 0.3 * scale),
                13.0,
                dt,
            );
        }

        rig.shift(Vec3::Y * self.hips * self.weight);
        for side in [LEFT, RIGHT] {
            let foot = self.feet[side];
            let (position, rotation) = posed[side];
            let planted = 1.0 - smoothstep(0.03, 0.16, (position.y - ankle) / scale);
            let slope = Quat::IDENTITY.slerp(
                Quat::from_rotation_arc(
                    Vec3::Y,
                    place.direction(foot.normal).normalize_or(Vec3::Y),
                ),
                planted * self.weight,
            );
            // Rolling over heels and toes must not push them into the floor: the clips were made
            // for flat shoes.
            let ball = h.ball[side];
            let toes = rotation * rig.pose.rotations[ball];
            let depth = soles[side].depth(rotation, rig.skeleton.joints[ball].translation, toes);
            let position = position + Vec3::Y * (depth - position.y).max(0.0) * self.weight;
            let target = position
                + (place.direction(foot.offset) + Vec3::Y * (foot.ground + foot.lift))
                    * self.weight;
            let yaw = Quat::from_rotation_y(foot.yaw * self.weight);
            let reach = Reach {
                target,
                pole: None,
                rotation: Some(slope * yaw * rotation),
                weight: 1.0,
            };
            ik::leg(rig, h, side, &reach);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn place_foot(
        &mut self,
        side: usize,
        position: Vec3,
        rig: &Rig,
        h: &Humanoid,
        footing: Footing,
        place: Placement,
        scale: f32,
        dt: f32,
    ) {
        let rolling = matches!(footing, Footing::Gait(_) | Footing::Plant(_));
        let position = if rolling {
            rig.position(h.ball[side])
        } else {
            position
        };
        let posed = place.to_world(position.with_y(0.0));
        // Feet turned out in the pose keep that angle; only the drift since landing counts.
        let toes = rig.position(h.ball[side]) - rig.position(h.foot[side]);
        let posed_yaw = yaw_of(place.rotation * flat(toes).normalize_or(Vec3::NEG_Z));
        let other_busy = self.feet[1 - side].step.is_some();
        let foot = &mut self.feet[side];
        foot.lift = damp(foot.lift, 0.0, 20.0, dt);
        if foot.rolling != rolling {
            (foot.rolling, foot.pin) = (rolling, None);
        }
        match footing {
            Footing::Gait(contacts) => {
                foot.step = None;
                foot.yaw = damp(foot.yaw, 0.0, 16.0, dt);
                if contacts[side] {
                    let pin = *foot.pin.get_or_insert(posed + foot.offset);
                    let offset = flat(pin - posed);
                    if offset.length() < 0.26 * scale {
                        foot.offset = offset;
                        return;
                    }
                }
                foot.pin = None;
                foot.offset = damp_vec3(foot.offset, Vec3::ZERO, 15.0, dt);
            }
            Footing::Stand => {
                if let Some(step) = &mut foot.step {
                    step.time += dt / STEP_TIME;
                    let t = step.time.min(1.0);
                    let s = smoothstep(0.0, 1.0, t);
                    foot.offset = flat(step.from - posed) * (1.0 - s);
                    foot.yaw = wrap_angle(foot.pin_yaw - posed_yaw) * (1.0 - s);
                    let span = flat(step.from - posed).length().min(0.5 * scale);
                    foot.lift = (0.03 * scale + 0.16 * span) * (std::f32::consts::PI * t).sin();
                    if t >= 1.0 {
                        foot.step = None;
                        self.settled[side] = true;
                        foot.pin = Some(posed);
                        foot.pin_yaw = posed_yaw;
                    }
                    return;
                }
                let current = posed + foot.offset;
                let pin = *foot.pin.get_or_insert_with(|| {
                    foot.pin_yaw = posed_yaw + foot.yaw;
                    current
                });
                foot.offset = flat(pin - posed);
                foot.yaw = wrap_angle(foot.pin_yaw - posed_yaw);
                let far = foot.offset.length() / scale;
                let turned = foot.yaw.abs();
                if ((far > 0.07 || turned > 0.45) && !other_busy) || far > 0.32 || turned > 1.2 {
                    foot.step = Some(Step {
                        from: pin,
                        time: 0.0,
                    });
                }
            }
            Footing::Plant(planted) if planted[side] => {
                foot.step = None;
                foot.yaw = damp(foot.yaw, 0.0, 16.0, dt);
                let pin = *foot.pin.get_or_insert(posed + foot.offset);
                foot.offset = flat(pin - posed).clamp_length_max(0.35 * scale);
            }
            Footing::Clip | Footing::Plant(_) => {
                (foot.pin, foot.step) = (None, None);
                foot.offset = damp_vec3(foot.offset, Vec3::ZERO, 16.0, dt);
                foot.yaw = damp(foot.yaw, 0.0, 16.0, dt);
            }
            Footing::Free => {}
        }
    }

    fn probe(
        &mut self,
        side: usize,
        position: Vec3,
        place: Placement,
        ground: &dyn Fn(Vec3) -> Option<(f32, Vec3)>,
        scale: f32,
        dt: f32,
    ) {
        let foot = &mut self.feet[side];
        let point = place.to_world(position.with_y(0.0)) + foot.offset;
        // Asked from knee height, so steps up are found and ceilings are not.
        let hit = ground(point + Vec3::Y * 0.5 * scale);
        let limit = 0.45 * scale;
        let (height, normal) = hit
            .map(|(y, normal)| (y - place.position.y, normal))
            .filter(|(height, normal)| height.abs() < limit && normal.y > 0.55)
            .unwrap_or((0.0, Vec3::Y));
        foot.ground = damp(foot.ground, height, 20.0, dt);
        foot.normal = damp_vec3(foot.normal, normal, 16.0, dt);
    }
}
