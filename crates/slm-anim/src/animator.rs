//! Per actor animation state: picks and blends motions, adds the procedural layers, and produces
//! the skinning palette and the weapon sockets.

use std::f32::consts::TAU;
use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};
use slm_core::math::{Spring, damp, damp_vec3, flat, smoothstep, wrap_angle, yaw_of};
use slm_core::settings::PhysicsRate;
use slm_core::view::{ActorView, Expression, Motion, SwitchAttack};

use crate::asset::CharacterAsset;
use crate::clips::{ClipLibrary, Retarget};
use crate::duet;
use crate::face::Blinker;
use crate::feet::{Feet, Footing, Placement};
use crate::ik::{self, Reach, hand_with_palm};
use crate::inertia::Inertia;
use crate::layers::{self, ArmPose, Grip, LOOK_LIMIT};
#[cfg(test)]
use crate::motions::planted;
use crate::motions::{Bearing, FLOAT_LINE, Performer, Shot, Take};
use crate::skeleton::{Humanoid, LEFT, RIGHT, Rig};
use crate::sockets::{Mounts, Sockets};
use crate::springs::{Cradle, Frame, SpringEnv, Springs};

use crate::tread::{Clearance, Footfall, Tread};
use crate::tumble::{LYING, Thud, Tumble};

/// Final place of a joint of somebody else, by name, in the world.
pub type FindJoint<'a> = &'a dyn Fn(&str) -> Option<Mat4>;

/// Surroundings of an actor.
pub struct AnimEnv<'a> {
    pub wind: Vec3,
    pub time: f32,
    /// Submerged characters get buoyant, slow hair.
    pub underwater: bool,
    pub physics: PhysicsRate,
    /// Ground under a point: `(height, normal)`, for foot placement. Queried from knee height.
    pub ground: &'a dyn Fn(Vec3) -> Option<(f32, Vec3)>,
    /// The other body of a duet. He has to be updated before whoever holds him.
    pub partner: Option<FindJoint<'a>>,
}

/// Moving further than its velocity explains by this much is a teleport.
const TELEPORT: f32 = 1.5;
/// Longest step the pose advances at once.
const MAX_STEP: f32 = 0.1;
/// Fastest turn a body shows as it comes, in rad/s. The simulation turns her at once to whoever she
/// strikes; the picture takes [`CATCH_UP`] seconds for the rest.
const QUICK_TURN: f32 = 16.0;
const CATCH_UP: f32 = 0.10;
/// Share of the usual carry of hair and cloth in the air between two enemies.
const LOOSE: f32 = 0.18;

/// Per-actor animation state: blending, IK and spring bones.
pub struct Animator {
    retarget: Arc<Retarget>,
    mounts: Mounts,
    performer: Performer,
    inertia: Inertia,
    feet: Feet,
    springs: Springs,
    blinker: Blinker,
    motion: Option<Motion>,
    /// Switching to fists changes her stance even if she is standing still.
    unarmed: bool,
    motion_time: f32,
    /// Seconds since the current motion started, in animation time.
    since: f32,
    clock: f32,
    breath: f32,
    /// How much the breathing of the current motion shows.
    lung: f32,
    position: Vec3,
    velocity: Vec3,
    /// Velocity measured from the last two positions.
    observed: Vec3,
    acceleration: Vec3,
    look: Gaze,
    aim: Smoothed,
    reach: Smoothed,
    arms: f32,
    shield: f32,
    guard: f32,
    lean: f32,
    /// 0 in the hands of somebody or with nothing in his own, 1 armed.
    armed: f32,
    /// How much hair and cloth share the motion of the body, see [`SpringEnv::carry`].
    carry: f32,
    /// Heading of the actor in the last update.
    heading: f32,
    /// How far the gaze target counts and how much the motion lets the head turn.
    gaze_target: f32,
    gaze_weight: f32,
    expression: Expression,
    #[cfg(test)]
    contacts: [bool; 2],
    treads: [Tread; 2],
    /// Where the heel and the ball of each foot were.
    soles: [[Vec3; 2]; 2],
    footfalls: [Option<Footfall>; 2],
    /// Hips and back of a body going down. Its head is too light to be heard over them.
    tumbles: [Tumble; 2],
    thuds: [Option<Thud>; 2],
    frames: Vec<Frame>,
    palette: Vec<Mat4>,
    sockets: Sockets,
}

/// Head direction as smoothed angles relative to the body.
#[derive(Clone, Copy, Debug)]
struct Gaze {
    yaw: Spring,
    pitch: Spring,
}

/// A model-space direction that appears, moves and disappears without jumps.
#[derive(Clone, Copy, Debug)]
struct Smoothed {
    direction: Vec3,
    weight: f32,
}

impl Smoothed {
    const NONE: Smoothed = Smoothed {
        direction: Vec3::NEG_Z,
        weight: 0.0,
    };

    /// `rise` and `fall` are response rates in 1/s.
    fn update(&mut self, wanted: Option<Vec3>, rise: f32, fall: f32, dt: f32) {
        match wanted {
            Some(direction) => {
                self.direction = if self.weight < 0.05 {
                    direction
                } else {
                    let next = damp_vec3(self.direction, direction, 26.0, dt);
                    next.try_normalize().unwrap_or(direction)
                };
                self.weight = damp(self.weight, 1.0, rise, dt);
            }
            None => self.weight = damp(self.weight, 0.0, fall, dt),
        }
        if self.weight < 0.002 {
            self.weight = 0.0;
        }
    }
}

impl Animator {
    pub fn new(asset: &CharacterAsset, clips: &ClipLibrary) -> Self {
        let retarget = Arc::new(Retarget::new(clips, &asset.skeleton, &asset.humanoid));
        let mounts = Mounts::new(asset, retarget.scale);
        let rest = |j: &crate::skeleton::Joint| {
            let (_, rotation, position) = j.inverse_bind.inverse().to_scale_rotation_translation();
            Frame { position, rotation }
        };
        let mut animator = Self {
            retarget,
            sockets: Sockets::default(),
            mounts,
            performer: Performer::default(),
            inertia: Inertia::default(),
            feet: Feet::default(),
            springs: Springs::default(),
            blinker: Blinker::new(1),
            motion: None,
            unarmed: false,
            motion_time: 0.0,
            since: 0.0,
            clock: 0.0,
            breath: 0.0,
            lung: 1.0,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            observed: Vec3::ZERO,
            acceleration: Vec3::ZERO,
            look: Gaze {
                yaw: Spring::at(0.0),
                pitch: Spring::at(0.0),
            },
            aim: Smoothed::NONE,
            reach: Smoothed::NONE,
            arms: 1.0,
            shield: 0.0,
            guard: 0.0,
            lean: 0.0,
            armed: 1.0,
            carry: 1.0,
            heading: 0.0,
            gaze_target: 0.0,
            gaze_weight: 0.0,
            expression: Expression::default(),
            #[cfg(test)]
            contacts: [true; 2],
            treads: [Tread::default(); 2],
            soles: [[Vec3::ZERO; 2]; 2],
            footfalls: [None; 2],
            tumbles: [Tumble::default(); 2],
            thuds: [None; 2],
            frames: asset.skeleton.joints.iter().map(rest).collect(),
            palette: vec![Mat4::IDENTITY; asset.model.joint_count],
        };
        animator.sockets = animator.mounts.place(&animator.frames, 0.0);
        animator
    }

    /// Advances the pose. `dt` is simulation time (slowed during perfect dodges).
    pub fn update(
        &mut self,
        asset: &CharacterAsset,
        clips: &ClipLibrary,
        actor: &ActorView,
        env: &AnimEnv<'_>,
        dt: f32,
    ) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_STEP)
        } else {
            0.0
        };
        let actor = &sanitised(actor, self.position);
        let body = &actor.body;
        let h = &asset.humanoid;
        let fresh = self.motion.is_none();
        if fresh {
            // Crowds must not breathe, blink or shift their weight in unison.
            self.clock = (actor.id as f32 * 0.618).fract() * 20.0;
            self.breath = (actor.id as f32 * 0.377).fract();
            self.blinker = Blinker::new(u64::from(actor.id) + 7);
            (self.position, self.velocity) = (actor.position, body.velocity);
            self.heading = yaw_of(actor.rotation * Vec3::NEG_Z);
        }
        self.clock += dt;
        let bearing = Bearing::of(actor.kind);
        let place = Placement {
            position: actor.position,
            rotation: actor.rotation,
        };

        let moved = actor.position - self.position;
        // Scripted moves such as climbs do not report a velocity: there, what the actor did in
        // the previous frame is the better guess.
        let error = |velocity: Vec3| moved - velocity * dt;
        let (reported, observed) = (error(body.velocity), error(self.observed));
        let unexplained = if reported.length_squared() <= observed.length_squared() {
            reported
        } else {
            observed
        };
        if unexplained.length() > TELEPORT {
            self.feet.reset();
            self.springs.reset();
            self.heading = yaw_of(actor.rotation * Vec3::NEG_Z);
        } else {
            self.springs.shift(unexplained);
        }
        self.position = actor.position;
        if dt > 1e-5 {
            self.observed = (moved / dt).clamp_length_max(40.0);
            let sudden = (body.velocity - self.velocity) / dt;
            self.acceleration =
                damp_vec3(self.acceleration, sudden.clamp_length_max(40.0), 7.0, dt);
        }
        self.velocity = body.velocity;

        // --- Motion -----------------------------------------------------------------------
        let restarted = body.time + 1e-4 < self.motion_time && body.motion != Motion::Ground;
        // Swapping changes the idle and guard stances. At speed only the arms change,
        // so leave the current stride and the planted foot alone.
        let swapped = self.unarmed != actor.loadout.unarmed
            && (body.motion == Motion::ParryStance
                || (body.motion == Motion::Ground && self.performer.gait.moving < 0.99));
        self.unarmed = actor.loadout.unarmed;
        let changed = !fresh && (self.motion != Some(body.motion) || restarted || swapped);
        if fresh || changed {
            self.performer.enter(body.motion, self.motion);
        }
        let retarget = Arc::clone(&self.retarget);
        let shot = Shot {
            library: clips,
            retarget: &retarget,
            skeleton: &asset.skeleton,
            h,
            bearing,
            actor,
            place,
            velocity: place.direction(body.velocity),
            clock: self.clock,
            dt,
        };
        let mut take = self.performer.perform(&shot);
        let heading = yaw_of(actor.rotation * Vec3::NEG_Z);
        let turned = wrap_angle(heading - std::mem::replace(&mut self.heading, heading));
        // A duet writes its own turn; whatever it is, somebody meant it.
        let written = !changed && matches!(body.motion, Motion::Duet { .. });
        let swift = QUICK_TURN.max(1.3 * body.turn_rate.abs()) * dt.max(1.0 / 240.0);
        if !written && turned.abs() > swift {
            let sudden = turned - turned.signum() * swift;
            self.inertia.rebase(h.root, sudden, CATCH_UP);
        }
        if changed {
            self.inertia
                .start(&take.rig.pose, transition(self.motion, body.motion));
            self.since = 0.0;
        }
        self.since += dt;
        self.motion = Some(body.motion);
        self.motion_time = body.time;
        let hands = [LEFT, RIGHT].map(|side| {
            (
                take.rig.position(h.hand[side]),
                take.rig.rotation(h.hand[side]),
            )
        });
        self.inertia.apply(&mut take.rig.pose, dt);
        take.rig.refresh();
        if body.motion == Motion::LandRoll {
            // Half way between running and tumbling the head would dip into the ground.
            layers::rest_on_floor(&mut take.rig, h, retarget.scale);
        }

        // --- Layers -----------------------------------------------------------------------
        self.arms = settle(self.arms, take.arms, 16.0, dt, fresh);
        self.gaze_weight = settle(self.gaze_weight, take.look, 10.0, dt, fresh);
        if body.switch_attack == Some(SwitchAttack::Backflip) {
            // The flip controls when to turn back to the target and extend both arms.
            self.arms = 0.0;
            self.gaze_weight = 0.0;
        }
        self.lung = settle(self.lung, take.breath, 8.0, dt, fresh);
        // From the trunk to the hands, so nothing moves a weapon after it has been aimed.
        self.turn_to_aim(&mut take.rig, h, actor, bearing, place, dt);
        self.turn_head(&mut take.rig, h, actor, place, dt);
        self.breath = (self.breath + dt * (0.23 + 0.42 * body.exertion)).fract();
        layers::breathe(&mut take.rig, h, self.breath, body.exertion, self.lung);
        for side in [LEFT, RIGHT] {
            // Hands on a ledge or on the beam get there first; the body follows them.
            let weight = take.hands[side] * smoothstep(0.0, 0.12, self.since);
            let (target, rotation) = hands[side];
            ik::arm(
                &mut take.rig,
                h,
                side,
                &Reach {
                    target,
                    pole: None,
                    rotation: Some(rotation),
                    weight,
                },
            );
        }
        self.dress_arms(&mut take, h, actor, bearing, place, dt, fresh);

        // Leaning into a start would throw the aim off.
        self.lean = settle(
            self.lean,
            take.lean * (1.0 - 0.8 * self.aim.weight),
            10.0,
            dt,
            fresh,
        );
        let lean = self.lean_rotation(bearing, place);
        let footing = take.footing;
        let (scale, ankle, soles) = (retarget.scale, retarget.ankle(), &asset.body.soles);
        self.feet.solve(
            &mut take.rig,
            h,
            footing,
            place,
            env.ground,
            scale,
            ankle,
            soles,
            lean,
            dt,
        );
        // Foot placement can turn the thighs. Find the moving holsters only after that solve.
        self.mounts.draw(&mut take.rig, h, actor);
        if let (Some(view), Some(partner)) = (&body.duet, env.partner) {
            // Last, so that nothing moves her hands away from him any more.
            duet::hold(&mut take.rig, h, view, partner, place, scale);
        }
        // The head stays level while the body leans.
        take.rig
            .turn(h.neck, Quat::IDENTITY.slerp(lean.inverse(), 0.6));

        #[cfg(test)]
        {
            self.contacts = planted(footing);
        }

        // --- Output -----------------------------------------------------------------------
        self.finish(asset, &take.rig, actor, env, dt);
        self.listen_to_feet(asset, body.motion, footing, dt);
        self.listen_to_the_fall(asset, body.motion, dt);
    }

    /// World-space skinning matrices: the joints of the skeleton followed by the face joints.
    pub fn palette(&self) -> &[Mat4] {
        &self.palette
    }

    pub fn sockets(&self) -> &Sockets {
        &self.sockets
    }

    /// Feet (`[left, right]`) that came down during the last update, on a floor or on a wall.
    pub fn footfalls(&self) -> [Option<Footfall>; 2] {
        self.footfalls
    }

    /// Parts of a dying body that hit the floor during the last update.
    pub fn thuds(&self) -> [Option<Thud>; 2] {
        self.thuds
    }

    #[cfg(test)]
    pub(crate) fn contacts(&self) -> [bool; 2] {
        self.contacts
    }

    /// Lowest points of the heel and of the ball of a foot after the last update, in the world.
    pub(crate) fn sole(&self, asset: &CharacterAsset, side: usize) -> [Vec3; 2] {
        let h = &asset.humanoid;
        let (foot, ball) = (self.frames[h.foot[side]], self.frames[h.ball[side]]);
        let sole = asset.body.soles[side];
        let at = |frame: Frame, point: Vec3| frame.position + frame.rotation * point;
        let (under, toe) = (at(foot, sole.ball), at(ball, sole.toe));
        [at(foot, sole.heel), under.with_y(under.y.min(toe.y))]
    }

    fn listen_to_the_fall(&mut self, asset: &CharacterAsset, motion: Motion, dt: f32) {
        let h = &asset.humanoid;
        let parts = [h.pelvis, h.spine[2]].map(|joint| self.frames[joint].position);
        self.thuds = std::array::from_fn(|i| {
            if motion != Motion::Death {
                self.tumbles[i].forget();
                return None;
            }
            let speed = self.tumbles[i].watch(parts[i].y, dt)?;
            let height = (parts[i].y - self.position.y) / self.retarget.scale;
            (height < LYING).then_some(Thud {
                position: parts[i],
                speed,
            })
        });
    }

    fn listen_to_feet(
        &mut self,
        asset: &CharacterAsset,
        motion: Motion,
        footing: Footing,
        dt: f32,
    ) {
        // Nothing to touch down on along a wall but the wall itself, which the pose does not know.
        let wall = matches!(motion, Motion::WallRun { .. });
        let airborne = matches!(
            motion,
            Motion::AirLight { .. } | Motion::Plunge | Motion::Leap { .. }
        );
        let grounded = footing != Footing::Free && !airborne;
        let pace = flat(self.velocity).length();
        self.footfalls = [LEFT, RIGHT].map(|side| {
            let points = self.sole(asset, side);
            let before = std::mem::replace(&mut self.soles[side], points);
            let covered = flat(points[0] - before[0])
                .length()
                .min(flat(points[1] - before[1]).length());
            let [heel, ball] = points.map(|p| p.y);
            let floor = self.position.y + self.feet.floor(side);
            let clearance = Clearance {
                heel: (heel - floor) / self.retarget.scale,
                ball: (ball - floor) / self.retarget.scale,
                swinging: match footing {
                    Footing::Gait(contacts) if contacts[side] => false,
                    Footing::Gait(_) => {
                        !self.performer.gait.landing(side) || covered > (0.35 * pace + 0.1) * dt
                    }
                    // Lunges slide the foot into place: any touch counts.
                    _ => false,
                },
            };
            let tread = &mut self.treads[side];
            let touched = tread.watch(clearance, grounded, dt);
            let settling = self.feet.settled[side];
            if settling || self.feet.stepping(side) {
                tread.rest();
            }
            let roll = match touched {
                _ if settling => 0.0,
                _ if wall => self.performer.gait.struck[side].then_some(0.0)?,
                _ if self.feet.stepping(side) => return None,
                touched => touched?,
            };
            Some(Footfall {
                position: points[1],
                roll,
                settling,
            })
        });
    }

    /// Length of the legs, against those of the library.
    #[cfg(test)]
    pub(crate) fn scale(&self) -> f32 {
        self.retarget.scale
    }

    /// Place of a joint in the world after the last update, for whoever holds this body.
    pub fn joint_transform(&self, asset: &CharacterAsset, name: &str) -> Option<Mat4> {
        let frame = self.frames[asset.skeleton.find(name)?];
        Some(Mat4::from_rotation_translation(
            frame.rotation,
            frame.position,
        ))
    }

    /// World position of a joint after the last update, by its name in the skeleton.
    pub fn joint_position(&self, asset: &CharacterAsset, name: &str) -> Option<Vec3> {
        asset.skeleton.find(name).map(|j| self.frames[j].position)
    }

    /// Follows the aim and squares the chest behind it.
    fn turn_to_aim(
        &mut self,
        rig: &mut Rig,
        h: &Humanoid,
        actor: &ActorView,
        bearing: Bearing,
        place: Placement,
        dt: f32,
    ) {
        self.aim
            .update(actor.body.aim.map(|a| place.direction(a)), 20.0, 9.0, dt);
        let weight = self.aim.weight * self.arms;
        let turn = match bearing {
            Bearing::Heroine => 0.88 * weight * actor.loadout.pistols_out.clamp(0.0, 1.0),
            Bearing::Soldier => 0.8 * weight,
            Bearing::Colossus | Bearing::Gentleman => 0.0,
        };
        if turn > 0.0 {
            layers::turn_chest(rig, h, self.aim.direction, turn);
        }
    }

    /// Weapons being carried or aimed, and the hand that reaches for the grapple.
    #[allow(clippy::too_many_arguments)]
    fn dress_arms(
        &mut self,
        take: &mut Take,
        h: &Humanoid,
        actor: &ActorView,
        bearing: Bearing,
        place: Placement,
        dt: f32,
        fresh: bool,
    ) {
        let body = &actor.body;
        let rig = &mut take.rig;
        let scale = self.retarget.scale;
        let speed = flat(body.velocity).length();
        let run = smoothstep(2.6, 5.2, speed);
        match bearing {
            Bearing::Heroine => {
                let sword = actor.loadout.sword_out.clamp(0.0, 1.0);
                let pistols = actor.loadout.pistols_out.clamp(0.0, 1.0);
                let sword = Sockets::transfer(actor, sword).unwrap_or(sword);
                let pistols = Sockets::transfer(actor, pistols).unwrap_or(pistols);
                let aiming = self.aim.weight * pistols * self.arms;
                let carry = sword * self.arms * (1.0 - aiming);
                let swing = (self.performer.gait.phase * TAU).sin();
                if carry > 0.0 {
                    let trail = if body.grounded && body.motion != Motion::Crouch {
                        run
                    } else {
                        1.0
                    };
                    ArmPose::sword_low().apply(rig, h, RIGHT, carry * (1.0 - trail));
                    ArmPose::sword_trail(swing).apply(rig, h, RIGHT, carry * trail);
                }
                if pistols > 0.0 {
                    let stride = swing * self.performer.gait.moving;
                    for side in [LEFT, RIGHT] {
                        let pose = ArmPose::pistol_low(side, stride, run);
                        pose.apply(rig, h, side, pistols * self.arms);
                    }
                }
                if aiming > 0.0 {
                    layers::aim_pistols(rig, h, self.aim.direction, body.recoil, aiming);
                }
                if let Some(p) = body.reload {
                    for side in [LEFT, RIGHT] {
                        let t = p - if side == LEFT { 0.12 } else { 0.0 };
                        let fold = smoothstep(0.02, 0.27, t) * (1.0 - smoothstep(0.62, 0.88, t));
                        let seat = smoothstep(0.3, 0.46, t) * (1.0 - smoothstep(0.46, 0.58, t));
                        ArmPose::reload(side, seat).apply(rig, h, side, fold * pistols * self.arms);
                    }
                }
                Grip::PISTOL.apply(rig, h, LEFT, pistols * (1.0 - take.hands[LEFT]));
                Grip::PISTOL.apply(rig, h, RIGHT, pistols * (1.0 - take.hands[RIGHT]));
                Grip::HILT.apply(rig, h, RIGHT, sword * (1.0 - take.hands[RIGHT]));
            }
            Bearing::Soldier => {
                let armed = if actor.loadout.disarmed { 0.0 } else { 1.0 };
                self.armed = settle(self.armed, armed, 14.0, dt, fresh);
                let arms = self.arms * self.armed;
                if arms > 0.01 {
                    let ready = self.aim.weight;
                    let free = rig.pose.clone();
                    layers::hold_rifle(
                        rig,
                        h,
                        self.aim.direction,
                        ready,
                        body.recoil[RIGHT],
                        scale,
                    );
                    if arms < 0.99 {
                        let held = std::mem::replace(&mut rig.pose, free);
                        rig.pose.blend(&held, arms);
                        rig.refresh();
                    }
                }
                Grip::PISTOL.apply(rig, h, RIGHT, self.armed);
                Grip {
                    index: 0.75,
                    others: 0.8,
                    thumb: 0.3,
                }
                .apply(rig, h, LEFT, arms);
            }
            Bearing::Colossus => {
                ArmPose::heavy_low().apply(rig, h, RIGHT, self.arms);
                Grip::HILT.apply(rig, h, RIGHT, 1.0);
                self.shield = settle(
                    self.shield,
                    if actor.loadout.shield { 1.0 } else { 0.0 },
                    9.0,
                    dt,
                    fresh,
                );
                // The charge clip already holds it in front; everywhere else it guards the chest,
                // even while the other arm swings.
                let guard = match body.motion {
                    Motion::EnemyAttack { variant: 3 }
                    | Motion::Death
                    | Motion::Knockdown
                    | Motion::Juggled
                    | Motion::Thrown => 0.0,
                    Motion::EnemyAttack { .. } => 0.85,
                    _ => 0.45 + 0.55 * self.arms,
                };
                self.guard = settle(self.guard, guard, 14.0, dt, fresh);
                let guard = self.guard * self.shield;
                if guard > 0.002 {
                    ArmPose::shield().apply(rig, h, LEFT, guard);
                    Grip::HILT.apply(rig, h, LEFT, self.shield);
                }
            }
            // Teo and the porter share Soren's gait, but neither carries his gun.
            Bearing::Gentleman if actor.kind != slm_core::view::ActorKind::Soren => {}
            Bearing::Gentleman => {
                ArmPose::shouldered().apply(rig, h, RIGHT, self.arms);
                Grip::PISTOL.apply(rig, h, RIGHT, 1.0);
            }
        }

        // The bracer points at whatever the grapple is flying to.
        let owns_hand =
            take.hands[RIGHT] > 0.0 || matches!(body.motion, Motion::TakeSword | Motion::TakePistols | Motion::Interact);
        let shoulder = rig.position(h.upperarm[RIGHT]);
        let reach = body
            .reach
            .filter(|_| !owns_hand)
            .map(|p| place.to_model(p) - shoulder);
        self.reach
            .update(reach.and_then(Vec3::try_normalize), 24.0, 10.0, dt);
        if self.reach.weight > 0.0 && !owns_hand {
            let direction = self.reach.direction;
            let target = shoulder + direction * layers::arm_length(rig, h, RIGHT) * 0.96;
            let rotation = Some(hand_with_palm(RIGHT, direction, Vec3::NEG_Y));
            let pole = Some(Vec3::new(0.7, -1.0, 0.2));
            ik::arm(
                rig,
                h,
                RIGHT,
                &Reach {
                    target,
                    pole,
                    rotation,
                    weight: self.reach.weight,
                },
            );
        }
    }

    fn turn_head(
        &mut self,
        rig: &mut Rig,
        h: &Humanoid,
        actor: &ActorView,
        place: Placement,
        dt: f32,
    ) {
        let eyes = rig.position(h.head) + Vec3::Y * 0.06 * self.retarget.scale;
        let target = actor
            .body
            .look_at
            .map(|p| place.to_model(p) - eyes)
            .or(actor.body.aim.map(|a| place.direction(a)));
        let direction = target.and_then(Vec3::try_normalize);
        let mut wanted = 0.0;
        if let Some(d) = direction {
            let yaw = (-d.x).atan2(-d.z);
            // Something behind is not worth breaking the neck for.
            wanted = 1.0 - smoothstep(LOOK_LIMIT + 0.25, LOOK_LIMIT + 0.7, yaw.abs());
            let yaw = yaw.clamp(-LOOK_LIMIT, LOOK_LIMIT);
            let pitch = d.y.clamp(-1.0, 1.0).asin().clamp(-0.7, 0.8);
            self.look.yaw.update(yaw, 2.6, 0.95, dt);
            self.look.pitch.update(pitch, 2.6, 0.95, dt);
        } else {
            self.look.yaw.update(0.0, 1.6, 1.0, dt);
            self.look.pitch.update(0.0, 1.6, 1.0, dt);
        }
        self.gaze_target = damp(self.gaze_target, wanted, 6.0, dt);
        let weight = self.gaze_target * self.gaze_weight;
        if weight > 0.002 {
            let (yaw, pitch) = (self.look.yaw.value, self.look.pitch.value);
            // The shoulders follow large turns of the head.
            rig.turn(h.spine[2], Quat::from_rotation_y(yaw * 0.14 * weight));
            let direction = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Vec3::NEG_Z;
            layers::face_direction(rig, h, direction, -yaw * 0.08, 0.9 * weight);
        }
    }

    /// Bodies lean into acceleration: forwards when starting, backwards when stopping, into turns.
    fn lean_rotation(&self, bearing: Bearing, place: Placement) -> Quat {
        let (gain, limit) = match bearing {
            Bearing::Heroine => (0.0125, 0.24),
            Bearing::Colossus => (0.008, 0.12),
            Bearing::Soldier | Bearing::Gentleman => (0.010, 0.16),
        };
        let push = place.direction(flat(self.acceleration)) * gain * self.lean;
        let angle = push.length();
        if angle < 1e-5 {
            return Quat::IDENTITY;
        }
        let axis = Vec3::Y.cross(push / angle).normalize_or(Vec3::X);
        Quat::from_axis_angle(axis, limit * (angle / limit).tanh())
    }

    fn finish(
        &mut self,
        asset: &CharacterAsset,
        rig: &Rig,
        actor: &ActorView,
        env: &AnimEnv<'_>,
        dt: f32,
    ) {
        let skeleton = &asset.skeleton;
        let count = skeleton.body_len;
        for (i, frame) in self.frames[..count].iter_mut().enumerate() {
            *frame = Frame {
                position: actor.position + actor.rotation * rig.position(i),
                rotation: (actor.rotation * rig.rotation(i)).normalize(),
            };
        }
        for i in count..skeleton.joint_count() {
            // Bones outside any known spring family follow rigidly.
            let joint = &skeleton.joints[i];
            let parent = self.frames[joint.parent.unwrap_or(0)];
            self.frames[i] = Frame {
                position: parent.position + parent.rotation * joint.translation,
                rotation: parent.rotation * joint.rotation,
            };
        }
        let reach = 0.6 * self.retarget.scale;
        let floor = (env.ground)(actor.position + Vec3::Y * reach).map(|(height, _)| height);
        // Until she sits up, the pod keeps her hair inside.
        let lying = self.frames[asset.humanoid.head].position.y - actor.position.y
            < 0.55 * self.retarget.scale;
        let cradle = (actor.body.motion == Motion::Wake && lying).then(|| Cradle {
            center: actor.position,
            along: actor.rotation * Vec3::Z,
            half_width: 0.60 * self.retarget.scale,
            half_length: 1.08 * self.retarget.scale,
        });
        let leaping = (matches!(actor.body.motion, Motion::Leap { .. })
            || actor.body.switch_attack == Some(SwitchAttack::Backflip))
            && !actor.body.grounded;
        // The landing would throw loose hair up again, so it takes a while to share the motion of the
        // body, and falls faster than hair does: it frames her face in time for the next move.
        let (carry, haste) = if leaping { (LOOSE, 18.0) } else { (1.0, 5.0) };
        self.carry = damp(self.carry, carry, haste, dt);
        let fallen = if leaping { 0.0 } else { 1.0 - self.carry };
        // Rigid mounts only use animated joints. Resolve them before cloth contact.
        let load = &actor.loadout;
        let pistol = match Bearing::of(actor.kind) {
            Bearing::Heroine if load.sword_out + load.pistols_out > 0.01 => {
                load.pistols_out / (load.sword_out + load.pistols_out)
            }
            Bearing::Heroine => 0.0,
            Bearing::Soldier | Bearing::Gentleman => 1.0,
            Bearing::Colossus => 0.0,
        };
        self.sockets = self.mounts.place(&self.frames, pistol);
        let surroundings = SpringEnv {
            sword: self.sockets.stowed_blade(actor),
            // Upside down her hair hangs far below her feet.
            floor: floor.filter(|height| (-2.0..reach).contains(&(height - actor.position.y))),
            carry: self.carry,
            weight: 1.0 + 2.2 * fallen,
            settling: if actor.body.grounded { 1.0 } else { 0.0 },
            wind: if env.wind.is_finite() {
                env.wind.clamp_length_max(30.0)
            } else {
                Vec3::ZERO
            },
            time: env.time,
            water: match actor.body.motion {
                _ if env.underwater => f32::MAX,
                Motion::Swim => actor.position.y + FLOAT_LINE,
                _ => f32::MIN,
            },
            wetness: actor.fx.wetness,
            rate: env.physics,
            cradle,
        };
        let (animated, simulated) = self.frames.split_at_mut(count);
        self.springs.step(
            &asset.springs,
            &asset.body.capsules,
            animated,
            &surroundings,
            dt,
        );
        for (joint, frame) in self.springs.bones(&asset.springs, animated) {
            simulated[joint - count] = frame;
        }

        self.palette.clear();
        self.palette.extend(
            self.frames
                .iter()
                .zip(&skeleton.joints)
                .map(|(frame, joint)| {
                    Mat4::from_rotation_translation(frame.rotation, frame.position)
                        * joint.inverse_bind
                }),
        );
        self.update_face(actor, dt);
        asset.face.append(&mut self.palette, &self.expression);
    }

    fn update_face(&mut self, actor: &ActorView, dt: f32) {
        let goal = &actor.body.face;
        let blink = self.blinker.update(dt);
        let ease = |current: f32, goal: f32| damp(current, goal.clamp(0.0, 1.0), 16.0, dt);
        let lying = actor.body.motion == Motion::Death;
        self.expression = Expression {
            blink: goal.blink.max(if lying {
                smoothstep(0.6, 1.4, actor.body.time)
            } else {
                blink
            }),
            smile: ease(self.expression.smile, goal.smile),
            focus: ease(self.expression.focus, goal.focus),
            pain: ease(self.expression.pain, goal.pain),
            mouth_open: ease(self.expression.mouth_open, goal.mouth_open),
        };
    }
}

/// [`damp`], except that the first update starts at the target.
fn settle(current: f32, target: f32, rate: f32, dt: f32, fresh: bool) -> f32 {
    if fresh {
        target
    } else {
        damp(current, target, rate, dt)
    }
}

/// Seconds until a new motion has completely taken over.
fn transition(from: Option<Motion>, to: Motion) -> f32 {
    use Motion::*;
    match (from, to) {
        // The first jab reaches him in about a tenth of a second.
        (_, Melee { .. }) => 0.07,
        (Some(Melee { .. }), Ground | Crouch) => 0.17,
        (
            Some(Light { .. } | AirLight { .. } | Launcher),
            Light { .. } | AirLight { .. } | Launcher,
        ) => 0.13,
        // Out of a dance the legs are far from where any other move wants them.
        (Some(Duet { .. }), Light { .. } | Launcher | Takedown | ParryStance) => 0.15,
        (_, Light { .. } | AirLight { .. } | Launcher | Plunge | Takedown) => 0.11,
        (_, Leap { .. } | Duet { .. }) => 0.10,
        (_, Dodge { .. } | ParryStance | ParryDeflect) => 0.09,
        // Limbs that were flying reach the floor after the back does.
        (Some(Thrown | Juggled | Duet { .. }), Knockdown) => 0.24,
        (Some(Duet { .. }), Thrown) | (_, Juggled) => 0.16,
        (_, Hurt | Stagger | Knockdown | Thrown) => 0.10,
        (_, JumpStart) => 0.12,
        (_, Land { hard: true } | LandRoll) => 0.12,
        (_, Land { hard: false }) => 0.16,
        (_, Slide | WallRun { .. } | Vault) => 0.18,
        (_, LedgeHang | LedgeClimb | Swing | Zip) => 0.20,
        (Some(Light { .. } | AirLight { .. } | Launcher | Plunge | Takedown), Ground | Crouch) => {
            0.32
        }
        (Some(Air | JumpStart), Air) => 0.25,
        // Whoever is struck down falls at once.
        (_, Death) => 0.18,
        (Some(Wake | Talk | Dormant | TakeSword | TakePistols), _) | (_, Dormant | Talk | Wake) => 0.45,
        (_, Swim | Dive) => 0.40,
        (Some(Swim | Dive), _) => 0.35,
        _ => 0.26,
    }
}

/// A copy of the actor that cannot poison the animation state with invalid numbers.
fn sanitised(actor: &ActorView, last: Vec3) -> ActorView {
    let mut actor = actor.clone();
    let point = |p: Option<Vec3>| p.filter(|p| p.is_finite());
    let body = &mut actor.body;
    if !actor.position.is_finite() {
        actor.position = last;
    }
    actor.rotation = match actor.rotation.length_squared() {
        l if l.is_finite() && l > 1e-6 => actor.rotation.normalize(),
        _ => Quat::IDENTITY,
    };
    body.velocity = if body.velocity.is_finite() {
        body.velocity.clamp_length_max(60.0)
    } else {
        Vec3::ZERO
    };
    body.aim = body.aim.and_then(Vec3::try_normalize);
    body.look_at = point(body.look_at);
    body.reach = point(body.reach);
    body.hand_holds = body.hand_holds.filter(|h| h.iter().all(|p| p.is_finite()));
    body.time = if body.time.is_finite() {
        body.time.max(0.0)
    } else {
        0.0
    };
    body.progress = if body.progress.is_finite() {
        body.progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    body.exertion = if body.exertion.is_finite() {
        body.exertion.clamp(0.0, 1.0)
    } else {
        0.0
    };
    body.recoil = body
        .recoil
        .map(|r| if r.is_finite() { r.max(0.0) } else { 10.0 });
    actor
}
