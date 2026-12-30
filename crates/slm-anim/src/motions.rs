//! Turns every [`Motion`] into a full body pose.
//!
//! The simulation owns timing: clips are warped onto its `progress` through short tables of
//! [`Cut`]s, and looping motions advance with the distance really covered.

use glam::{Quat, Vec3};
use slm_core::duet::{SoloId, solo};
use slm_core::math::{damp, flat, smoothstep};
use slm_core::view::{ActorKind, ActorView, BodyState, LeapStyle, Motion, Side, SwitchAttack};

use crate::clips::{ClipId, ClipLibrary, Retarget};
use crate::duet;
use crate::feet::{Footing, Placement};
#[cfg(test)]
use crate::gait::Contacts;
use crate::gait::{Gait, GaitStyle};
use crate::ik::{self, Reach, hand_rotation, hand_with_palm};
use crate::layers::{self, ArmPose, Grip, mirrored, sign};
use crate::skeleton::{Humanoid, LEFT, Pose, RIGHT, Rig, Skeleton, nlerp};

mod melee;
mod residents;

/// How a kind of actor carries itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bearing {
    /// Silver and the Valkyrie echoes: light, upright, elegant.
    Heroine,
    /// Stone guardians: wide and ponderous.
    Colossus,
    /// Troopers: rifle always in both hands.
    Soldier,
    /// Soren: composed.
    Gentleman,
}

impl Bearing {
    pub fn of(kind: ActorKind) -> Self {
        match kind {
            ActorKind::Resident(slm_core::view::Resident::Teo) | ActorKind::Passerby(slm_core::view::Passerby::Porter) => Bearing::Gentleman,
            ActorKind::Silver | ActorKind::Echo | ActorKind::Resident(_) | ActorKind::Passerby(_) => Bearing::Heroine,
            ActorKind::Guardian | ActorKind::Warden => Bearing::Colossus,
            ActorKind::Trooper | ActorKind::Drone => Bearing::Soldier,
            ActorKind::Soren => Bearing::Gentleman,
        }
    }

    pub fn gait(self) -> GaitStyle {
        match self {
            Bearing::Heroine => GaitStyle {
                walk: ClipId::WalkFormal,
                width: 0.62,
                step: 1.0,
                bounce: 0.5,
                rise: 0.022,
            },
            Bearing::Colossus => GaitStyle {
                walk: ClipId::Walk,
                width: 1.35,
                step: 1.12,
                bounce: 0.9,
                rise: 0.0,
            },
            Bearing::Soldier => GaitStyle {
                walk: ClipId::Walk,
                width: 1.05,
                step: 0.96,
                bounce: 0.75,
                rise: 0.0,
            },
            Bearing::Gentleman => GaitStyle {
                walk: ClipId::WalkFormal,
                width: 0.9,
                step: 1.0,
                bounce: 0.7,
                rise: 0.015,
            },
        }
    }
}

/// Part of a clip played over part of a motion.
#[derive(Clone, Copy, Debug)]
struct Cut {
    until: f32,
    clip: ClipId,
    from: f32,
    to: f32,
}

const fn cut(until: f32, clip: ClipId, from: f32, to: f32) -> Cut {
    Cut {
        until,
        clip,
        from,
        to,
    }
}

/// Clip and clip time at `progress`.
fn locate(cuts: &[Cut], progress: f32) -> (ClipId, f32) {
    let mut start = 0.0;
    for c in cuts {
        if progress <= c.until {
            let t = (progress - start) / (c.until - start).max(1e-6);
            return (c.clip, c.from + (c.to - c.from) * t.clamp(0.0, 1.0));
        }
        start = c.until;
    }
    let last = cuts[cuts.len() - 1];
    (last.clip, last.to)
}

/// The blade crosses the target between 25 % and 40 % of a light attack.
const LIGHT: [&[Cut]; 4] = [
    &[
        cut(0.46, ClipId::SwordA, 0.05, 0.43),
        cut(1.0, ClipId::SwordARecover, 0.0, 0.62),
    ],
    &[
        cut(0.46, ClipId::SwordB, 0.05, 0.50),
        cut(1.0, ClipId::SwordBRecover, 0.0, 0.66),
    ],
    &[
        cut(0.52, ClipId::SwordC, 0.14, 0.92),
        cut(1.0, ClipId::SwordC, 0.92, 1.62),
    ],
    &[
        cut(0.55, ClipId::SwordHeavy, 2.02, 2.78),
        cut(1.0, ClipId::SwordHeavy, 2.78, 3.75),
    ],
];
const LAUNCHER: &[Cut] = &[
    cut(0.42, ClipId::SwordA, 0.10, 0.40),
    cut(1.0, ClipId::SwordARecover, 0.0, 0.55),
];
const AIR_LIGHT: [&[Cut]; 3] = [
    &[
        cut(0.55, ClipId::SwordA, 0.10, 0.43),
        cut(1.0, ClipId::SwordARecover, 0.0, 0.25),
    ],
    &[
        cut(0.55, ClipId::SwordB, 0.05, 0.50),
        cut(1.0, ClipId::SwordBRecover, 0.0, 0.30),
    ],
    &[
        cut(0.70, ClipId::SwordC, 0.16, 0.90),
        cut(1.0, ClipId::SwordC, 0.90, 1.12),
    ],
];
/// Wind-up, blow and recovery take 55 %, 13 % and 32 % of an enemy attack.
const ENEMY_ATTACKS: [&[Cut]; 5] = [
    // Overhead chop.
    &[
        cut(0.40, ClipId::SwordAttack, 0.0, 0.34),
        cut(0.55, ClipId::SwordAttack, 0.34, 0.37),
        cut(0.68, ClipId::SwordAttack, 0.37, 0.53),
        cut(1.0, ClipId::SwordAttack, 0.53, 1.25),
    ],
    // Wide horizontal slash.
    &[
        cut(0.38, ClipId::SwordB, 0.0, 0.08),
        cut(0.55, ClipId::SwordB, 0.08, 0.14),
        cut(0.68, ClipId::SwordB, 0.14, 0.34),
        cut(1.0, ClipId::SwordBRecover, 0.0, 0.75),
    ],
    // Leaping slam.
    &[
        cut(0.40, ClipId::SwordHeavy, 2.0, 2.36),
        cut(0.55, ClipId::SwordHeavy, 2.36, 2.46),
        cut(0.68, ClipId::SwordHeavy, 2.46, 2.78),
        cut(1.0, ClipId::SwordHeavy, 2.78, 3.75),
    ],
    // Shield or shoulder charge.
    &[
        cut(0.45, ClipId::ShieldDash, 0.0, 0.02),
        cut(0.55, ClipId::ShieldDash, 0.02, 0.05),
        cut(0.68, ClipId::ShieldDash, 0.05, 0.22),
        cut(1.0, ClipId::ShieldDash, 0.22, 0.85),
    ],
    // Hook with the rifle butt or the fist.
    &[
        cut(0.40, ClipId::Hook, 0.04, 0.13),
        cut(0.55, ClipId::Hook, 0.13, 0.17),
        cut(0.68, ClipId::Hook, 0.17, 0.32),
        cut(1.0, ClipId::HookRecover, 0.05, 0.6),
    ],
];
const TAKEDOWN: &[Cut] = &[
    cut(0.30, ClipId::SwordAttack, 0.12, 0.34),
    cut(0.50, ClipId::SwordAttack, 0.34, 0.53),
    cut(0.72, ClipId::SwordAttack, 0.53, 0.70),
    cut(1.0, ClipId::SwordAttack, 0.70, 1.20),
];

/// Everything a motion may read.
pub struct Shot<'a> {
    pub library: &'a ClipLibrary,
    pub retarget: &'a Retarget,
    pub skeleton: &'a Skeleton,
    pub h: &'a Humanoid,
    pub bearing: Bearing,
    pub actor: &'a ActorView,
    pub place: Placement,
    /// Velocity in model space.
    pub velocity: Vec3,
    pub clock: f32,
    pub dt: f32,
}

impl Shot<'_> {
    fn body(&self) -> &BodyState {
        &self.actor.body
    }

    pub fn scale(&self) -> f32 {
        self.retarget.scale
    }

    fn holds_sword(&self) -> bool {
        self.actor.loadout.sword_out > 0.5
    }

    fn rest(&self) -> Pose {
        self.skeleton.rest_pose(self.h.pelvis)
    }

    fn clip(&self, id: ClipId, time: f32) -> Pose {
        self.sample(id, time, false)
    }

    fn cycle(&self, id: ClipId, time: f32) -> Pose {
        self.sample(id, time, true)
    }

    fn sample(&self, id: ClipId, time: f32, looped: bool) -> Pose {
        let mut pose = self.rest();
        self.retarget
            .sample(self.library.get(id), time, looped, &mut pose);
        pose
    }

    fn cuts(&self, cuts: &[Cut], progress: f32) -> Pose {
        let (clip, time) = locate(cuts, progress);
        self.clip(clip, time)
    }

    fn rig(&self, pose: Pose) -> Rig<'_> {
        Rig::new(self.skeleton, self.h.pelvis, pose)
    }

    /// Direction from the right shoulder to a world point, model space.
    fn toward(&self, rig: &Rig, point: Vec3) -> Vec3 {
        (self.place.to_model(point) - rig.position(self.h.upperarm[RIGHT]))
            .normalize_or(Vec3::NEG_Z)
    }
}

/// A posed body and how the later layers may touch it.
pub struct Take<'a> {
    pub rig: Rig<'a>,
    pub footing: Footing,
    /// How much of the gaze layer applies.
    pub look: f32,
    /// How much the arms may be taken over by weapons being aimed or carried.
    pub arms: f32,
    /// How much the body leans with acceleration.
    pub lean: f32,
    /// How much breathing shows.
    pub breath: f32,
    /// How firmly each hand holds something of the world: it stays there during transitions.
    pub hands: [f32; 2],
}

impl<'a> Take<'a> {
    fn new(rig: Rig<'a>, footing: Footing) -> Self {
        Self {
            rig,
            footing,
            look: 1.0,
            arms: 1.0,
            lean: 0.0,
            breath: 1.0,
            hands: [0.0; 2],
        }
    }

    /// A motion that owns the whole body.
    pub fn action(rig: Rig<'a>, footing: Footing) -> Self {
        Self {
            rig,
            footing,
            look: 0.35,
            arms: 0.0,
            lean: 0.0,
            breath: 0.0,
            hands: [0.0; 2],
        }
    }
}

/// Memory of the motion layer of one actor.
#[derive(Clone, Debug, Default)]
pub struct Performer {
    pub gait: Gait,
    /// Seconds standing still.
    idle: f32,
    /// 0 relaxed .. 1 braced behind drawn pistols.
    ready: f32,
    /// Seconds since sliding ended, to play the way up over the first strides.
    since_slide: f32,
    /// Alternates reactions so repeated hits do not look alike.
    reaction: u32,
    /// The leap in progress, as the simulation times it.
    leap: Option<Airtime>,
    /// Was already flying when it was floored.
    dropped: bool,
}

/// How long a leap really takes, found out from its progress.
#[derive(Clone, Copy, Debug)]
struct Airtime {
    /// Second at which she left the floor and what the written leap showed then.
    from: (f32, f32),
    contact: f32,
}

impl Performer {
    /// Called when `motion` starts, before the first [`Performer::perform`].
    pub fn enter(&mut self, motion: Motion, previous: Option<Motion>) {
        self.since_slide = match (previous, motion) {
            (Some(Motion::Slide), Motion::Ground) => 0.0,
            _ => f32::MAX,
        };
        match motion {
            Motion::Hurt | Motion::Stagger => self.reaction += 1,
            Motion::Leap { .. } => self.leap = None,
            Motion::Knockdown => {
                self.dropped = matches!(previous, Some(Motion::Thrown | Motion::Juggled));
            }
            // Landing and running on starts with the leg that reached for the ground.
            Motion::Ground if matches!(previous, Some(Motion::Air | Motion::Vault)) => {
                self.gait.restart(true)
            }
            _ => {}
        }
        if motion != Motion::Ground {
            self.idle = 0.0;
        }
    }

    pub fn perform<'a>(&mut self, shot: &'a Shot<'a>) -> Take<'a> {
        let body = shot.body();
        let ground_speed = flat(shot.velocity);
        let style = shot.bearing.gait();
        self.gait.struck = [false; 2];
        match body.motion {
            Motion::Ground | Motion::Crouch | Motion::EnemyAim | Motion::Search => {
                self.gait
                    .advance(ground_speed, shot.scale(), &style, shot.dt);
            }
            Motion::WallRun { .. } => {
                // The wall carries no weight: quicker steps than on the floor.
                self.gait
                    .advance(ground_speed * 0.94, shot.scale(), &style, shot.dt);
            }
            _ => self.gait.moving = damp(self.gait.moving, 0.0, 10.0, shot.dt),
        }
        let p = body.progress.clamp(0.0, 1.0);
        let t = body.time.max(0.0);
        if let Some(attack) = body.switch_attack {
            return match attack {
                SwitchAttack::RisingSlash => melee::draw_cut(shot, p, true),
                SwitchAttack::LungeSlash => melee::draw_cut(shot, p, false),
                SwitchAttack::SpinKick => melee::strike(shot, 2, p),
                SwitchAttack::Backflip => melee::backflip(shot, p),
            };
        }
        let mut take = match body.motion {
            Motion::Ground => self.ground(shot),
            Motion::Crouch => self.crouch(shot),
            Motion::EnemyAim => self.enemy_aim(shot),
            Motion::Search => self.search(shot),
            Motion::JumpStart => air(shot, 0.0),
            Motion::Air => air(shot, t),
            Motion::Land { hard } => land(shot, hard, t),
            Motion::LandRoll => roll(shot, p, 0.44, 1.06),
            Motion::Slide => slide(shot, t),
            Motion::WallRun { side } => self.wall_run(shot, side),
            Motion::LedgeHang => ledge_hang(shot, t),
            Motion::LedgeClimb => ledge_climb(shot, p),
            Motion::Vault => vault(shot, p),
            Motion::Swing => swing(shot, t),
            Motion::Zip => zip(shot, p),
            Motion::Pull => pull(shot, t, p),
            Motion::Swim => swim(shot),
            Motion::Dive => dive(shot),
            Motion::Melee { step } => melee::strike(shot, step, p),
            Motion::Light { step } => light(shot, step, p),
            Motion::Launcher => launcher(shot, p),
            Motion::AirLight { step } => air_light(shot, step, p),
            Motion::Plunge => plunge(shot, t),
            Motion::ParryStance => melee::guard(shot, None),
            Motion::ParryDeflect => melee::guard(shot, Some(t)),
            Motion::Dodge { dir } => dodge(shot, dir, p),
            Motion::Takedown => Take::action(shot.rig(shot.cuts(TAKEDOWN, p)), Footing::Clip),
            Motion::Hurt => hurt(shot, t, self.reaction),
            Motion::Knockdown => knockdown(shot, p, self.dropped),
            Motion::Death => death(shot, t),
            Motion::Wake => wake(shot, p),
            Motion::Interact => interact(shot, t),
            Motion::TakePistols => take_pistols(shot,p),
            Motion::TakeSword => take_sword(shot, p),
            Motion::Drink => self.drink(shot, t, p),
            Motion::Dormant => dormant(shot),
            Motion::EnemyAttack { variant } => enemy_attack(shot, variant, p),
            Motion::Stagger => stagger(shot, t, p),
            Motion::Juggled => juggled(shot, t),
            Motion::Talk => talk(shot, t),
            Motion::Leap { style } => self.leap(shot, style, t, p),
            Motion::Duet { id, role } => {
                duet::act(shot, id, role, duet::clock(body.duet.as_ref(), t))
            }
            Motion::Thrown => thrown(shot, t),
        };
        flinch(shot, &mut take.rig);
        take
    }

    /// Through the air to the next enemy, landing in a cut. The simulation knows how long the way
    /// is; the written leap is stretched between take-off and landing and never elsewhere.
    fn leap<'a>(
        &mut self,
        shot: &'a Shot<'a>,
        style: LeapStyle,
        time: f32,
        progress: f32,
    ) -> Take<'a> {
        let solo = solo(match style {
            LeapStyle::Spin => SoloId::Spin,
            LeapStyle::Flip | LeapStyle::Over => SoloId::Flip,
        });
        let contact = if (0.01..1.0).contains(&progress) {
            time / progress - (solo.length - solo.landing)
        } else {
            self.leap.map_or(solo.landing, |l| l.contact)
        };
        let airborne = !shot.body().grounded;
        let mut leap = self.leap.unwrap_or(Airtime {
            from: (solo.takeoff, solo.takeoff),
            contact,
        });
        if airborne && self.leap.is_none() {
            leap.from = (time.min(solo.takeoff), time.min(solo.takeoff));
            self.leap = Some(leap);
        }
        leap.contact = contact.max(leap.from.0 + 0.05);
        if let Some(known) = &mut self.leap {
            known.contact = leap.contact;
        }
        let (left, shown) = leap.from;
        let clock = if time <= left {
            time
        } else if time < leap.contact {
            shown + (time - left) / (leap.contact - left) * (solo.landing - shown)
        } else {
            solo.landing + time - leap.contact
        };
        let rig = duet::pose(shot, &solo.posture(clock));
        let footing = if airborne {
            Footing::Free
        } else {
            Footing::Clip
        };
        Take {
            look: if clock > solo.landing { 0.6 } else { 0.0 },
            ..Take::action(rig, footing)
        }
    }

    fn ground<'a>(&mut self, shot: &'a Shot<'a>) -> Take<'a> {
        let moving = self.gait.moving;
        let speed = flat(shot.velocity).length();
        let bracing = shot.body().aim.is_some() && shot.bearing == Bearing::Heroine;
        self.ready = damp(self.ready, if bracing { 1.0 } else { 0.0 }, 9.0, shot.dt);
        self.idle = if speed < 0.25 {
            self.idle + shot.dt
        } else {
            0.0
        };
        self.since_slide += shot.dt;
        let mut take = Take::new(self.idle_rig(shot), Footing::Stand);
        take.lean = 1.0;
        if moving > 0.01 {
            let style = shot.bearing.gait();
            let (mut walk, contacts) = self.gait.pose(
                shot.library,
                shot.retarget,
                shot.h,
                &style,
                false,
                shot.rig(shot.rest()),
            );
            self.dress_gait(shot, &mut walk, speed);
            // Coming out of a slide the first strides grow out of the way up.
            let rise = smoothstep(0.12, 0.30, self.since_slide);
            if rise < 1.0 && speed > 2.0 {
                let mut pose = shot.clip(ClipId::SlideExit, 0.14 + self.since_slide * 1.25);
                pose.blend(&walk.pose, rise);
                walk = shot.rig(pose);
            }
            take.rig.pose.blend(&walk.pose, moving);
            take.rig.refresh();
            if speed > 0.25 {
                take.footing = Footing::Gait(if rise < 1.0 { [false; 2] } else { contacts });
            }
        }
        residents::pose(shot, &mut take.rig, 0.0);
        take
    }

    /// Per character touches over the walk and run cycles.
    fn dress_gait(&self, shot: &Shot, rig: &mut Rig, speed: f32) {
        let h = shot.h;
        let run = smoothstep(2.5, 5.0, speed);
        let wave = (self.gait.phase * std::f32::consts::TAU).sin();
        match shot.bearing {
            Bearing::Heroine => {
                // Long neck, open chest, and hips that move over the standing leg.
                let walk = 1.0 - run;
                rig.turn(h.pelvis, Quat::from_rotation_z(-0.075 * wave * walk));
                layers::bend_spine(
                    rig,
                    h,
                    Quat::from_rotation_z(0.10 * wave * walk)
                        * Quat::from_rotation_x(0.10 * walk + 0.09 * run),
                );
                for side in [LEFT, RIGHT] {
                    let relaxed = ArmPose::relaxed(side);
                    let swing = Vec3::Z * 0.26 * wave * sign(side);
                    let pose = ArmPose {
                        hand: relaxed.hand + swing,
                        ..relaxed
                    };
                    pose.apply(rig, h, side, 0.75 * walk);
                    // Runs with her elbows close to the body.
                    rig.turn(
                        h.upperarm[side],
                        Quat::from_rotation_z(-sign(side) * 0.24 * run),
                    );
                    Grip::RELAXED.apply(rig, h, side, 1.0 - 0.35 * run);
                }
            }
            Bearing::Colossus => {
                rig.turn(h.pelvis, Quat::from_rotation_z(-0.05 * wave));
                layers::bend_spine(
                    rig,
                    h,
                    Quat::from_rotation_x(-0.12) * Quat::from_rotation_y(0.12 * wave),
                );
            }
            Bearing::Soldier => layers::bend_spine(rig, h, Quat::from_rotation_x(-0.10)),
            Bearing::Gentleman => layers::bend_spine(rig, h, Quat::from_rotation_x(0.06)),
        }
    }

    fn idle_rig<'a>(&self, shot: &'a Shot<'a>) -> Rig<'a> {
        match shot.bearing {
            Bearing::Heroine if shot.actor.loadout.unarmed && shot.body().aim.is_none() => {
                melee::ready(shot)
            }
            Bearing::Heroine => heroine_idle(shot, self.idle, self.ready),
            Bearing::Colossus => colossus_idle(shot),
            Bearing::Soldier => {
                let mut rig = shot.rig(shot.cycle(ClipId::Idle, shot.clock));
                stance(
                    shot,
                    &mut rig,
                    spot(0.15, 0.10, 0.45),
                    spot(0.13, -0.13, 0.1),
                    0.02,
                );
                rig
            }
            Bearing::Gentleman => gentleman_idle(shot),
        }
    }

    fn crouch<'a>(&mut self, shot: &'a Shot<'a>) -> Take<'a> {
        let h = shot.h;
        let speed = flat(shot.velocity).length();
        let mut rig = shot.rig(shot.cycle(ClipId::CrouchIdle, shot.clock));
        let mut footing = Footing::Stand;
        if self.gait.moving > 0.01 {
            let style = shot.bearing.gait();
            let style = GaitStyle {
                width: style.width.max(0.8),
                step: style.step * 0.92,
                ..style
            };
            let (walk, contacts) = self.gait.pose(
                shot.library,
                shot.retarget,
                h,
                &style,
                true,
                shot.rig(shot.rest()),
            );
            rig.pose.blend(&walk.pose, self.gait.moving);
            rig.refresh();
            if speed > 0.25 {
                footing = Footing::Gait(contacts);
            }
        }
        if shot.bearing == Bearing::Heroine {
            // Poised, not ape-like: back longer, elbows in, hands ready in front of the thighs.
            layers::bend_spine(&mut rig, h, Quat::from_rotation_x(0.58));
            let wave = (self.gait.phase * std::f32::consts::TAU).sin() * self.gait.moving;
            for side in [LEFT, RIGHT] {
                let pose = ArmPose {
                    hand: Vec3::new(0.13, -0.80, -0.32 + 0.12 * wave * sign(side)),
                    elbow: Vec3::new(0.8, -0.2, 1.0),
                    rotation: hand_with_palm(
                        side,
                        mirrored(side, Vec3::new(-0.15, -0.7, -0.7)),
                        mirrored(side, Vec3::new(-0.8, -0.3, 0.3)),
                    ),
                };
                pose.apply(&mut rig, h, side, 0.85);
                Grip::RELAXED.apply(&mut rig, h, side, 1.0);
            }
            layers::face_direction(
                &mut rig,
                h,
                Vec3::new(0.0, 0.03, -1.0).normalize(),
                0.0,
                0.8,
            );
        }
        Take {
            lean: 0.5,
            ..Take::new(rig, footing)
        }
    }

    fn enemy_aim<'a>(&mut self, shot: &'a Shot<'a>) -> Take<'a> {
        let mut take = self.ground(shot);
        // Feet apart, weight forward behind the weapon.
        take.rig.shift(Vec3::NEG_Y * 0.05 * shot.scale());
        layers::bend_spine(&mut take.rig, shot.h, Quat::from_rotation_x(-0.10));
        Take { lean: 0.3, ..take }
    }

    fn search<'a>(&mut self, shot: &'a Shot<'a>) -> Take<'a> {
        let take = self.ground(shot);
        let mut rig = take.rig;
        // Slow sweeps with a pause at each end.
        let sweep = (shot.clock * 1.1).sin();
        let sweep = sweep.signum() * smoothstep(0.0, 0.8, sweep.abs()) * 0.75;
        layers::bend_spine(
            &mut rig,
            shot.h,
            Quat::from_rotation_y(sweep * 0.45) * Quat::from_rotation_x(-0.08),
        );
        let gaze = Quat::from_rotation_y(sweep) * Vec3::new(0.0, -0.08, -1.0).normalize();
        layers::face_direction(&mut rig, shot.h, gaze, 0.0, 0.9);
        Take {
            rig,
            look: 0.0,
            ..take
        }
    }

    fn wall_run<'a>(&mut self, shot: &'a Shot<'a>, side: Side) -> Take<'a> {
        let h = shot.h;
        let scale = shot.scale();
        let style = GaitStyle {
            width: 0.7,
            ..shot.bearing.gait()
        };
        let (mut rig, _) = self.gait.pose(
            shot.library,
            shot.retarget,
            h,
            &style,
            false,
            shot.rig(shot.rest()),
        );
        let (wall, dir) = match side {
            Side::Left => (LEFT, -1.0),
            Side::Right => (RIGHT, 1.0),
        };
        let settle = smoothstep(0.0, 0.16, shot.body().time);
        // Head away from the wall, soles towards it, hips turned to face where she is going.
        rig.turn_body(Vec3::ZERO, Quat::from_rotation_z(dir * 0.52 * settle));
        rig.shift(Vec3::new(dir * 0.30, 0.08, 0.0) * scale * settle);
        layers::bend_spine(&mut rig, h, Quat::from_rotation_z(-dir * 0.30 * settle));
        // Inner hand brushes the stone ahead, outer arm balances.
        let reach = ArmPose {
            hand: Vec3::new(0.62, 0.02, -0.48),
            elbow: Vec3::new(0.2, -1.0, 0.6),
            rotation: hand_with_palm(
                wall,
                Vec3::new(dir * 0.25, 0.55, -0.80),
                Vec3::new(dir, 0.0, -0.1),
            ),
        };
        reach.apply(&mut rig, h, wall, 0.9 * settle);
        Grip::FLAT.apply(&mut rig, h, wall, settle);
        let outer = 1 - wall;
        let swing = (self.gait.phase * std::f32::consts::TAU).sin() * 0.14;
        let balance = ArmPose {
            hand: Vec3::new(0.80, -0.18, 0.22 + swing),
            elbow: Vec3::new(0.3, -0.6, 1.0),
            rotation: hand_with_palm(
                outer,
                Vec3::new(-dir * 0.85, -0.25, 0.25),
                Vec3::new(0.0, -1.0, -0.2),
            ),
        };
        if !(shot.holds_sword() && outer == RIGHT) {
            balance.apply(&mut rig, h, outer, 0.8 * settle);
        }
        layers::face_direction(
            &mut rig,
            h,
            Vec3::new(0.0, 0.08, -1.0).normalize(),
            -dir * 0.10,
            0.8,
        );
        Take {
            look: 0.25,
            arms: 0.0,
            ..Take::action(rig, Footing::Free)
        }
    }

    fn drink<'a>(&mut self, shot: &'a Shot<'a>, t: f32, p: f32) -> Take<'a> {
        // Drinks on the move: legs keep walking under the gesture.
        self.gait.advance(
            flat(shot.velocity),
            shot.scale(),
            &shot.bearing.gait(),
            shot.dt,
        );
        let mut take = self.ground(shot);
        let h = shot.h;
        let p = if p > 0.0 { p } else { (t / 1.0).min(1.0) };
        let raise = smoothstep(0.05, 0.30, p) * (1.0 - smoothstep(0.74, 1.0, p));
        let tilt = smoothstep(0.28, 0.45, p) * (1.0 - smoothstep(0.62, 0.78, p));
        let rig = &mut take.rig;
        layers::bend_spine(rig, h, Quat::from_rotation_x(0.10 * tilt));
        rig.turn(h.head, Quat::from_rotation_x(0.38 * tilt));
        let mouth = rig.position(h.head)
            + rig.rotation(h.head)
                * layers::rest_rotation(rig, h.head).inverse()
                * Vec3::new(-0.015, 0.035, -0.115)
                * shot.scale();
        // The vial sits in the fist: the wrist stays below and in front of the lips.
        let wrist = mouth + Vec3::new(-0.075, -0.075 + 0.05 * tilt, -0.055) * shot.scale();
        let rotation = hand_rotation(
            Vec3::new(0.80, 0.35, 0.10),
            Vec3::new(-0.30, 0.85 - 0.5 * tilt, 0.35 + 0.4 * tilt),
        );
        let pole = Some(Vec3::new(-0.9, -0.8, -0.2));
        ik::arm(
            rig,
            h,
            LEFT,
            &Reach {
                target: wrist,
                pole,
                rotation: Some(rotation),
                weight: raise,
            },
        );
        Grip::HILT.apply(
            rig,
            h,
            LEFT,
            smoothstep(0.0, 0.2, p) * (1.0 - smoothstep(0.85, 1.0, p)),
        );
        Take { look: 0.2, ..take }
    }
}

// --- Standing ---------------------------------------------------------------------------------

/// Where a standing foot goes, for a 1.8 m skeleton: `x` outwards, `z` backwards, and how far the
/// toes turn out.
#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    z: f32,
    out: f32,
}

const fn spot(x: f32, z: f32, out: f32) -> Spot {
    Spot { x, z, out }
}

/// Places both feet flat with the knees over the toes. `drop` lowers the hips.
fn stance(shot: &Shot, rig: &mut Rig, right: Spot, left: Spot, drop: f32) {
    let (h, scale) = (shot.h, shot.scale());
    let standing = layers::rest_height(rig, h.pelvis) - drop * scale;
    rig.shift(Vec3::Y * (standing - rig.position(h.pelvis).y));
    for (side, at) in [(RIGHT, right), (LEFT, left)] {
        let target =
            Vec3::new(sign(side) * at.x, 0.0, at.z) * scale + Vec3::Y * shot.retarget.ankle();
        let turn = Quat::from_rotation_y(-sign(side) * at.out);
        let rotation = Some(turn * layers::rest_rotation(rig, h.foot[side]));
        let pole = Some(turn * Vec3::NEG_Z);
        ik::leg(
            rig,
            h,
            side,
            &Reach {
                target,
                pole,
                rotation,
                weight: 1.0,
            },
        );
    }
}

/// Silver at rest: weight on the right leg, left foot forward, chest open, chin level. After a
/// while the left hand settles on the hip.
fn heroine_idle<'a>(shot: &'a Shot<'a>, idle: f32, ready: f32) -> Rig<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let mut rig = shot.rig(shot.cycle(ClipId::Idle, shot.clock));
    let sway = (shot.clock * 0.9).sin();
    let rest = 1.0 - ready;
    // Start from a neutral, straight torso; the clip only lends its small movements.
    for joint in [
        h.pelvis,
        h.spine[0],
        h.spine[1],
        h.spine[2],
        h.clavicle[LEFT],
        h.clavicle[RIGHT],
    ] {
        let straight = layers::rest_rotation(&rig, joint);
        let goal = nlerp(rig.rotation(joint), straight, 0.86);
        rig.set_rotation(joint, goal);
    }
    let tilt = (0.095 + 0.008 * sway) * rest;
    rig.turn(
        h.pelvis,
        Quat::from_rotation_y(0.16)
            * Quat::from_rotation_z(tilt)
            * Quat::from_rotation_x(-0.05 - 0.10 * ready),
    );
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_y(-0.10)
            * Quat::from_rotation_z(-1.55 * tilt)
            * Quat::from_rotation_x(0.11 - 0.06 * ready),
    );
    let pelvis = rig.position(h.pelvis);
    let over = Vec3::new((0.042 * rest) * scale + 0.004 * sway, 0.0, 0.004 * scale);
    rig.shift(Vec3::new(over.x - pelvis.x, 0.0, over.z - pelvis.z));
    let brace = |a: f32, b: f32| a + (b - a) * ready;
    stance(
        shot,
        &mut rig,
        spot(brace(0.100, 0.145), brace(0.040, 0.17), brace(0.22, 0.42)),
        spot(brace(0.150, 0.125), brace(-0.125, -0.20), brace(0.46, 0.10)),
        brace(0.010, 0.065),
    );
    for side in [LEFT, RIGHT] {
        // Shoulders back and down.
        rig.turn(
            h.clavicle[side],
            Quat::from_rotation_y(-sign(side) * 0.09) * Quat::from_rotation_z(-sign(side) * 0.05),
        );
        let mut arm = ArmPose::relaxed(side);
        if shot.actor.kind == ActorKind::Resident(slm_core::view::Resident::Iria) {
            // Leave room for a flared skirt and the tools on the belt.
            arm.hand = Vec3::new(0.49, -0.865, -0.18);
        }
        arm.apply(&mut rig, h, side, 1.0);
        Grip::RELAXED.apply(&mut rig, h, side, 1.0);
    }
    let rest_hand =
        smoothstep(4.0, 4.9, idle) * (1.0 - smoothstep(0.0, 0.4, shot.actor.loadout.pistols_out));
    if rest_hand > 0.0 && !matches!(shot.actor.kind, ActorKind::Resident(_)) {
        hand_on_hip(shot, &mut rig, rest_hand);
    }
    layers::face_direction(
        &mut rig,
        h,
        Vec3::new(0.02, 0.02, -1.0).normalize(),
        0.045 * rest,
        0.9,
    );
    rig
}

fn hand_on_hip(shot: &Shot, rig: &mut Rig, weight: f32) {
    let (h, scale) = (shot.h, shot.scale());
    let hips = rig.rotation(h.pelvis) * layers::rest_rotation(rig, h.pelvis).inverse();
    let target = rig.position(h.thigh[LEFT]) + hips * Vec3::new(-0.115, 0.125, 0.035) * scale;
    let rotation = hand_with_palm(
        LEFT,
        hips * Vec3::new(0.35, -0.50, -0.80),
        hips * Vec3::new(0.95, -0.1, 0.35),
    );
    let pole = Some(Vec3::new(-1.0, 0.1, 0.45));
    ik::arm(
        rig,
        h,
        LEFT,
        &Reach {
            target,
            pole,
            rotation: Some(rotation),
            weight,
        },
    );
    Grip {
        index: 0.42,
        others: 0.5,
        thumb: 0.0,
    }
    .apply(rig, h, LEFT, weight);
}

fn gentleman_idle<'a>(shot: &'a Shot<'a>) -> Rig<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let mut rig = shot.rig(shot.cycle(ClipId::Idle, shot.clock * 0.8));
    for joint in [h.pelvis, h.spine[0], h.spine[1], h.spine[2]] {
        let goal = nlerp(rig.rotation(joint), layers::rest_rotation(&rig, joint), 0.9);
        rig.set_rotation(joint, goal);
    }
    layers::bend_spine(&mut rig, h, Quat::from_rotation_x(0.06));
    stance(
        shot,
        &mut rig,
        spot(0.11, 0.03, 0.24),
        spot(0.12, -0.05, 0.24),
        0.008,
    );
    // Left hand resting behind his back.
    let target = rig.position(h.pelvis) + Vec3::new(-0.03, 0.12, 0.17) * scale;
    let rotation = hand_with_palm(LEFT, Vec3::new(0.95, 0.1, 0.1), Vec3::new(0.0, 0.0, 1.0));
    let pole = Some(Vec3::new(-1.0, -0.2, 0.6));
    ik::arm(
        &mut rig,
        h,
        LEFT,
        &Reach {
            target,
            pole,
            rotation: Some(rotation),
            weight: 1.0,
        },
    );
    Grip::RELAXED.apply(&mut rig, h, LEFT, 1.0);
    layers::face_direction(&mut rig, h, Vec3::NEG_Z, 0.0, 0.9);
    rig
}

fn colossus_idle<'a>(shot: &'a Shot<'a>) -> Rig<'a> {
    let mut rig = shot.rig(shot.cycle(ClipId::SwordIdle, shot.clock * 0.55));
    stance(
        shot,
        &mut rig,
        spot(0.21, 0.15, 0.50),
        spot(0.19, -0.19, 0.18),
        0.075,
    );
    // The clip stoops like a duellist; a statue stands over its enemies.
    layers::bend_spine(&mut rig, shot.h, Quat::from_rotation_x(0.16));
    layers::face_direction(
        &mut rig,
        shot.h,
        Vec3::new(0.0, -0.08, -1.0).normalize(),
        0.0,
        0.7,
    );
    rig
}

// --- Traversal --------------------------------------------------------------------------------

fn air<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let h = shot.h;
    let speed = flat(shot.velocity).length();
    let rising = smoothstep(-3.5, 3.5, shot.velocity.y);
    let falling = smoothstep(-4.0, -13.0, shot.velocity.y);
    // Standing jumps tuck like a cat, running ones stretch into a leap.
    let leap = smoothstep(2.5, 5.0, speed);
    let mut pose = shot.clip(ClipId::NinjaStart, 0.10 + (t * 1.1).min(0.45));
    let stretch = shot.clip(ClipId::Jog, 0.36 - 0.05 * rising);
    pose.blend(&stretch, leap * (0.35 + 0.65 * rising));
    let hover = shot.cycle(ClipId::JumpLoop, shot.clock);
    pose.blend(&hover, (1.0 - rising) * 0.8);
    let mut rig = shot.rig(pose);

    // The clip crouches around its own hips; the simulation carries the feet.
    let rest = layers::rest_height(&rig, h.pelvis);
    rig.shift(Vec3::Y * (rest * (0.985 - 0.02 * rising) - rig.position(h.pelvis).y));
    if shot.bearing == Bearing::Heroine {
        layers::bend_spine(&mut rig, h, Quat::from_rotation_x(0.16 * (1.0 - rising)));
        aerial_legs(
            &mut rig,
            h,
            0.55 + 0.45 * rising,
            (1.0 - leap * rising) * smoothstep(0.0, 0.10, t),
        );
        for side in [LEFT, RIGHT] {
            // Arms open like wings while she floats, the left one leading.
            let ahead = if side == LEFT { -0.30 } else { 0.26 };
            let pose = ArmPose {
                hand: Vec3::new(0.62, -0.52 + 0.24 * falling, ahead),
                elbow: Vec3::new(0.25, -0.8, 1.0),
                rotation: hand_with_palm(
                    side,
                    mirrored(side, Vec3::new(0.78, -0.30 + 0.30 * falling, 1.4 * ahead)),
                    mirrored(side, Vec3::new(0.1, -1.0, -0.15)),
                ),
            };
            pose.apply(
                &mut rig,
                h,
                side,
                (1.0 - 0.75 * rising * leap) * smoothstep(0.0, 0.12, t),
            );
            Grip::RELAXED.apply(&mut rig, h, side, 0.8);
        }
    }
    // Legs reach for the ground before touching it.
    if falling > 0.0 {
        let hips = rig.position(h.pelvis);
        for side in [LEFT, RIGHT] {
            let spot = mirrored(
                side,
                Vec3::new(0.11, 0.06, if side == LEFT { -0.16 } else { 0.10 }),
            ) * shot.scale();
            let target = Vec3::new(hips.x, shot.retarget.ankle(), hips.z) + spot;
            let toes = layers::rest_rotation(&rig, h.foot[side]);
            let rotation = Some(Quat::from_rotation_x(-0.45) * toes);
            ik::leg(
                &mut rig,
                h,
                side,
                &Reach {
                    target,
                    pole: None,
                    rotation,
                    weight: falling * 0.8,
                },
            );
        }
    }
    Take {
        look: 0.8,
        arms: 1.0,
        breath: 0.0,
        lean: 0.4,
        ..Take::new(rig, Footing::Free)
    }
}

/// One knee drawn up, the other leg trailing: a clean silhouette from every side.
fn aerial_legs(rig: &mut Rig, h: &Humanoid, tuck: f32, weight: f32) {
    let hips = rig.rotation(h.pelvis) * layers::rest_rotation(rig, h.pelvis).inverse();
    let hips = Quat::from_rotation_y(slm_core::math::yaw_of(
        flat(hips * Vec3::NEG_Z).normalize_or(Vec3::NEG_Z),
    ));
    for (side, hip, knee, toes) in [
        (LEFT, 1.15 * tuck, 1.55 * tuck, -0.45),
        (RIGHT, 0.02, 0.62 * tuck + 0.12, -0.75),
    ] {
        let thigh = hips * Quat::from_rotation_z(sign(side) * 0.05) * Quat::from_rotation_x(hip);
        let shin = thigh * Quat::from_rotation_x(-knee);
        for (joint, goal) in [
            (h.thigh[side], thigh),
            (h.calf[side], shin),
            (h.foot[side], shin * Quat::from_rotation_x(toes)),
        ] {
            let goal = goal * layers::rest_rotation(rig, joint);
            let goal = nlerp(rig.rotation(joint), goal, weight);
            rig.set_rotation(joint, goal);
        }
    }
}

fn land<'a>(shot: &'a Shot<'a>, hard: bool, t: f32) -> Take<'a> {
    let time = if hard {
        0.13 + t * 1.25
    } else {
        0.42 + t * 1.9
    };
    let mut rig = shot.rig(shot.clip(ClipId::NinjaLand, time));
    if shot.bearing == Bearing::Heroine {
        layers::bend_spine(&mut rig, shot.h, Quat::from_rotation_x(0.30));
    }
    Take {
        look: 0.6,
        arms: 0.6,
        ..Take::new(rig, Footing::Clip)
    }
}

/// Part of the roll clip.
fn roll<'a>(shot: &'a Shot<'a>, p: f32, from: f32, to: f32) -> Take<'a> {
    let mut rig = shot.rig(shot.clip(ClipId::Roll, from + (to - from) * p));
    // The first frames of the clip still dive: pull them down to the ground.
    let dive = 1.0 - smoothstep(0.0, 0.35, p);
    rig.shift(Vec3::NEG_Y * 0.10 * dive * shot.scale());
    layers::rest_on_floor(&mut rig, shot.h, shot.scale());
    if shot.holds_sword() {
        // Blade tucked along the forearm side, away from the rolling body.
        let blade =
            rig.rotation(shot.h.pelvis) * layers::rest_rotation(&rig, shot.h.pelvis).inverse();
        let shoulder = rig.position(shot.h.upperarm[RIGHT]);
        let target = shoulder
            + blade * Vec3::new(0.42, -0.55, -0.35) * layers::arm_length(&rig, shot.h, RIGHT);
        let rotation = hand_rotation(
            blade * Vec3::new(0.2, -0.5, -0.8),
            blade * Vec3::new(0.95, -0.2, 0.3),
        );
        let pole = Some(blade * Vec3::new(1.0, -0.2, 0.4));
        ik::arm(
            &mut rig,
            shot.h,
            RIGHT,
            &Reach {
                target,
                pole,
                rotation: Some(rotation),
                weight: 1.0,
            },
        );
    }
    Take {
        look: 0.0,
        ..Take::action(rig, Footing::Free)
    }
}

/// Feet first and leaning back, one hand brushing the floor behind.
fn slide<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let start = 0.16 + t * 1.9;
    let pose = if start < 0.80 {
        shot.clip(ClipId::SlideStart, start)
    } else {
        shot.cycle(ClipId::SlideLoop, t)
    };
    let mut rig = shot.rig(pose);
    let down = smoothstep(0.45, 0.75, start);
    let feet = [LEFT, RIGHT].map(|side| rig.position(h.foot[side]));
    // The clip lies on its elbow; she stays up, ready to spring.
    rig.turn(h.pelvis, Quat::from_rotation_x(-0.38 * down));
    layers::bend_spine(&mut rig, h, Quat::from_rotation_x(-0.42 * down));
    for side in [LEFT, RIGHT] {
        let reach = Reach {
            target: feet[side],
            pole: None,
            rotation: None,
            weight: down,
        };
        ik::leg(&mut rig, h, side, &reach);
    }
    let hips = rig.position(h.pelvis);
    let floor = Vec3::new(hips.x - 0.30 * scale, 0.035 * scale, hips.z + 0.34 * scale);
    let rotation = hand_with_palm(LEFT, Vec3::new(-0.45, -0.15, 0.85), Vec3::NEG_Y);
    let pole = Some(Vec3::new(-0.8, 0.3, 0.8));
    ik::arm(
        &mut rig,
        h,
        LEFT,
        &Reach {
            target: floor,
            pole,
            rotation: Some(rotation),
            weight: down,
        },
    );
    Grip::FLAT.apply(&mut rig, h, LEFT, down);
    let balance = ArmPose {
        hand: Vec3::new(0.60, -0.28, -0.52),
        elbow: Vec3::new(0.6, -0.8, 0.6),
        rotation: hand_with_palm(
            RIGHT,
            Vec3::new(0.45, 0.05, -0.85),
            Vec3::new(-0.2, -1.0, 0.0),
        ),
    };
    if shot.holds_sword() {
        ArmPose::sword_trail(0.0).apply(&mut rig, h, RIGHT, down);
    } else {
        balance.apply(&mut rig, h, RIGHT, 0.8 * down);
    }
    layers::rest_on_floor(&mut rig, h, scale);
    layers::face_direction(
        &mut rig,
        h,
        Vec3::new(0.0, 0.04, -1.0).normalize(),
        0.0,
        0.8,
    );
    Take {
        look: 0.5,
        arms: if shot.body().aim.is_some() { 1.0 } else { 0.0 },
        ..Take::action(rig, Footing::Free)
    }
}

/// Body hanging under both hands, one knee drawn up against the wall.
fn hanging_rig<'a>(shot: &'a Shot<'a>, t: f32) -> Rig<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let mut rig = shot.rig(shot.rest());
    let settle = (-t * 5.0).exp() * (t * 11.0).cos();
    // Legs swing in after the catch and come to rest.
    rig.turn_body(
        rig.position(h.upperarm[LEFT]),
        Quat::from_rotation_x(-0.10 + 0.22 * settle),
    );
    layers::bend_spine(&mut rig, h, Quat::from_rotation_x(0.14));
    let thighs = [(LEFT, 0.55, 0.95), (RIGHT, 0.12, 0.42)];
    for (side, hip, knee) in thighs {
        rig.turn(h.thigh[side], Quat::from_rotation_x(hip - 0.12 * settle));
        rig.turn(h.calf[side], Quat::from_rotation_x(-knee));
        rig.turn(h.foot[side], Quat::from_rotation_x(-0.45));
    }
    rig.shift(Vec3::Z * 0.03 * scale);
    rig
}

/// Both hands over an edge given by world points; the body is dragged along when out of reach.
fn grab_edge(shot: &Shot, rig: &mut Rig, holds: [Vec3; 2], weight: f32) {
    let h = shot.h;
    if weight <= 0.0 {
        return;
    }
    let length = layers::arm_length(rig, h, LEFT);
    let holds = holds.map(|p| shot.place.to_model(p));
    let shoulders = (rig.position(h.upperarm[LEFT]) + rig.position(h.upperarm[RIGHT])) * 0.5;
    let center = (holds[LEFT] + holds[RIGHT]) * 0.5;
    let offset = center - shoulders;
    let excess = offset.length() - length * 0.97;
    if excess > 0.0 {
        rig.shift(offset.normalize_or(Vec3::Y) * excess.min(0.5 * shot.scale()) * weight);
    }
    for side in [LEFT, RIGHT] {
        // Palms on top of the edge, wrists just below and behind it.
        let fingers = Vec3::new(0.0, 0.42, -0.90);
        let rotation = hand_with_palm(side, fingers, Vec3::new(0.0, -0.9, -0.42));
        let wrist = holds[side] + Vec3::new(0.0, 0.015, 0.075) * shot.scale();
        let pole = Some(mirrored(side, Vec3::new(0.75, -1.0, 0.25)));
        ik::arm(
            rig,
            h,
            side,
            &Reach {
                target: wrist,
                pole,
                rotation: Some(rotation),
                weight,
            },
        );
        Grip::EDGE.apply(rig, h, side, weight);
    }
}

fn ledge_hang<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let mut rig = hanging_rig(shot, t);
    let hands = shot.body().hand_holds.map_or([0.0; 2], |holds| {
        grab_edge(shot, &mut rig, holds, 1.0);
        [1.0; 2]
    });
    layers::face_direction(
        &mut rig,
        shot.h,
        Vec3::new(0.0, 0.42, -0.9).normalize(),
        0.0,
        0.7,
    );
    Take {
        look: 0.5,
        breath: 0.6,
        hands,
        ..Take::action(rig, Footing::Free)
    }
}

fn ledge_climb<'a>(shot: &'a Shot<'a>, p: f32) -> Take<'a> {
    let h = shot.h;
    // Pull up with bent arms, then a knee over the edge, then stand into the next step.
    let mut pose = hanging_rig(shot, 1.0).pose;
    let tuck = shot.clip(ClipId::ClimbUp, 0.20 + 0.34 * smoothstep(0.35, 0.95, p));
    pose.blend(&tuck, smoothstep(0.18, 0.55, p));
    pose.blend(&self_standing(shot), smoothstep(0.78, 1.0, p) * 0.6);
    let mut rig = shot.rig(pose);
    // The clip hops with its hips high; here the simulation lifts the feet.
    let low = smoothstep(0.35, 0.62, p) * (1.0 - smoothstep(0.62, 1.0, p));
    rig.shift(Vec3::NEG_Y * 0.24 * low * shot.scale());
    let mut hands = [0.0; 2];
    if let Some(holds) = shot.body().hand_holds {
        hands = [1.0 - smoothstep(0.52, 0.72, p); 2];
        grab_edge(shot, &mut rig, holds, hands[LEFT]);
    }
    layers::face_direction(&mut rig, h, Vec3::new(0.0, 0.1, -1.0).normalize(), 0.0, 0.6);
    Take {
        look: 0.2,
        hands,
        ..Take::action(rig, Footing::Free)
    }
}

fn self_standing(shot: &Shot) -> Pose {
    match shot.bearing {
        Bearing::Heroine => heroine_idle(shot, 0.0, 0.0).pose,
        _ => shot.cycle(ClipId::Idle, shot.clock),
    }
}

fn vault<'a>(shot: &'a Shot<'a>, p: f32) -> Take<'a> {
    let h = shot.h;
    let scale = shot.scale();
    let mut rig = shot.rig(shot.clip(ClipId::ClimbUp, 0.05 + 0.56 * p));
    let over = smoothstep(0.08, 0.40, p) * (1.0 - smoothstep(0.62, 0.95, p));
    // Hips swing up and sideways over the planted hand, legs together.
    let hips = rig.position(h.pelvis);
    let height = layers::rest_height(&rig, h.pelvis);
    rig.shift(Vec3::Y * (height * (0.93 - 0.18 * over) - hips.y));
    rig.turn_body(
        rig.position(h.pelvis),
        Quat::from_rotation_z(-0.42 * over) * Quat::from_rotation_y(-0.30 * over),
    );
    let hips = rig.position(h.pelvis);
    for side in [LEFT, RIGHT] {
        let spot = Vec3::new(0.24 + 0.10 * sign(side), -0.42 + 0.05 * sign(side), -0.16) * scale;
        let target = hips + spot;
        ik::leg(
            &mut rig,
            h,
            side,
            &Reach {
                target,
                pole: None,
                rotation: None,
                weight: over * 0.8,
            },
        );
    }
    let planted = smoothstep(0.05, 0.18, p) * (1.0 - smoothstep(0.55, 0.74, p));
    let mut hands = [0.0; 2];
    if let Some(holds) = shot.body().hand_holds {
        hands[LEFT] = planted;
        let hold = shot.place.to_model(holds[LEFT]);
        let rotation = hand_with_palm(LEFT, Vec3::new(-0.35, 0.12, -0.92), Vec3::NEG_Y);
        let target = hold + Vec3::new(0.0, 0.03, 0.09) * scale;
        let pole = Some(Vec3::new(-1.0, 0.0, 0.6));
        ik::arm(
            &mut rig,
            h,
            LEFT,
            &Reach {
                target,
                pole,
                rotation: Some(rotation),
                weight: planted,
            },
        );
        Grip::FLAT.apply(&mut rig, h, LEFT, planted);
    }
    layers::face_direction(&mut rig, h, Vec3::NEG_Z, 0.0, 0.7);
    Take {
        look: 0.3,
        hands,
        ..Take::action(rig, Footing::Free)
    }
}

fn swing<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let mut rig = shot.rig(shot.cycle(ClipId::JumpLoop, shot.clock * 0.6));
    for joint in h.spine {
        let goal = nlerp(rig.rotation(joint), layers::rest_rotation(&rig, joint), 0.8);
        rig.set_rotation(joint, goal);
    }
    let rest = layers::rest_height(&rig, h.pelvis);
    rig.shift(Vec3::Y * (rest - rig.position(h.pelvis).y));

    // The body lines up with the arm that holds the beam. The simulation may already have tilted
    // the actor, in which case nothing is left to correct.
    let anchor = shot
        .body()
        .reach
        .map_or(Vec3::new(0.1, 2.02 * scale, 0.0), |p| {
            shot.place.to_model(p)
        });
    let pivot = Vec3::new(0.0, rest, 0.0);
    let line = (anchor - pivot).normalize_or(Vec3::Y);
    let tilt = Quat::from_rotation_arc(Vec3::Y, line);
    let tilt = Quat::IDENTITY.slerp(
        tilt,
        (0.9 / tilt.angle_between(Quat::IDENTITY).max(0.9)).min(1.0),
    );
    rig.turn_body(pivot, tilt);

    // Legs trail behind the arc and straighten when it is fast.
    let trail = (-shot.velocity.z * 0.045).clamp(-0.5, 0.75);
    let sideways = (shot.velocity.x * 0.04).clamp(-0.35, 0.35);
    let sway = (t * 2.3).sin() * 0.05;
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_x(0.18 + 0.12 * trail) * Quat::from_rotation_z(-0.10),
    );
    let legs = [(LEFT, 0.16, 0.42), (RIGHT, -0.10, 0.88)];
    for (side, hip, knee) in legs {
        let straight = layers::rest_rotation(&rig, h.thigh[side]);
        let shin = layers::rest_rotation(&rig, h.calf[side]);
        let sole = layers::rest_rotation(&rig, h.foot[side]);
        let base =
            tilt * Quat::from_rotation_z(sideways) * Quat::from_rotation_x(hip - trail + sway);
        rig.set_rotation(h.thigh[side], base * straight);
        let bent = base * Quat::from_rotation_x(-knee * (1.0 - 0.45 * trail.abs()));
        rig.set_rotation(h.calf[side], bent * shin);
        rig.set_rotation(h.foot[side], bent * Quat::from_rotation_x(-0.55) * sole);
    }

    // Right arm straight up to the beam, chest stretched along it.
    let shoulder = rig.position(h.upperarm[RIGHT]);
    let to_anchor = anchor - shoulder;
    let along = to_anchor.normalize_or(Vec3::Y);
    rig.turn(h.clavicle[RIGHT], Quat::from_rotation_z(0.32));
    let shoulder = rig.position(h.upperarm[RIGHT]);
    let length = layers::arm_length(&rig, h, RIGHT);
    let target = shoulder + along * length * 0.985;
    let rotation = hand_with_palm(RIGHT, along, tilt * Vec3::new(-0.3, 0.0, -1.0));
    let pole = Some(tilt * Vec3::new(1.0, -0.2, 0.3));
    ik::arm(
        &mut rig,
        h,
        RIGHT,
        &Reach {
            target,
            pole,
            rotation: Some(rotation),
            weight: 1.0,
        },
    );
    Grip::HILT.apply(&mut rig, h, RIGHT, 0.9);
    // Free arm drags behind for balance.
    let back = tilt * Vec3::new(-0.62, -0.52, 0.10 + 0.7 * trail.max(0.0));
    let shoulder = rig.position(h.upperarm[LEFT]);
    let target = shoulder + back.normalize() * length * 0.88;
    let rotation = hand_with_palm(LEFT, back, tilt * Vec3::new(0.2, -0.6, -0.6));
    let pole = Some(tilt * Vec3::new(-0.6, 0.2, 1.0));
    ik::arm(
        &mut rig,
        h,
        LEFT,
        &Reach {
            target,
            pole,
            rotation: Some(rotation),
            weight: 1.0,
        },
    );
    Grip::RELAXED.apply(&mut rig, h, LEFT, 1.0);
    layers::face_direction(
        &mut rig,
        h,
        Vec3::new(0.0, 0.12, -1.0).normalize(),
        0.0,
        0.7,
    );
    Take {
        look: 0.5,
        hands: [0.0, 1.0],
        ..Take::action(rig, Footing::Free)
    }
}

/// Reeled in: an arrow along the beam, legs streaming behind.
fn zip<'a>(shot: &'a Shot<'a>, p: f32) -> Take<'a> {
    let h = shot.h;
    let mut pose = shot.clip(ClipId::NinjaStart, 0.09);
    pose.blend(&shot.cycle(ClipId::JumpLoop, 0.4), 0.55);
    let mut rig = shot.rig(pose);
    let rest = layers::rest_height(&rig, h.pelvis);
    rig.shift(Vec3::Y * (rest - rig.position(h.pelvis).y));
    let direction = shot.velocity.normalize_or(Vec3::NEG_Z);
    let ahead = flat(direction).length().max(0.2);
    let pitch = -(0.95 - 0.8 * direction.y.max(0.0))
        * ahead
        * smoothstep(0.0, 0.25, p)
        * (1.0 - smoothstep(0.72, 1.0, p));
    rig.turn_body(Vec3::new(0.0, rest, 0.0), Quat::from_rotation_x(pitch));
    layers::bend_spine(&mut rig, h, Quat::from_rotation_x(0.28));
    let to = shot
        .body()
        .reach
        .map_or(direction, |r| shot.toward(&rig, r));
    let length = layers::arm_length(&rig, h, RIGHT);
    let target = rig.position(h.upperarm[RIGHT]) + to * length * 0.97;
    let rotation = hand_with_palm(RIGHT, to, Vec3::NEG_Y);
    let pole = Some(Vec3::new(1.0, -0.6, 0.2));
    ik::arm(
        &mut rig,
        h,
        RIGHT,
        &Reach {
            target,
            pole,
            rotation: Some(rotation),
            weight: 1.0,
        },
    );
    Grip::HILT.apply(&mut rig, h, RIGHT, 1.0);
    let back = Vec3::new(-0.45, -0.35, 0.8).normalize();
    let target = rig.position(h.upperarm[LEFT]) + back * length * 0.9;
    let rotation = hand_with_palm(LEFT, back, Vec3::new(0.3, -0.9, -0.3));
    let pole = Some(Vec3::new(-0.8, 0.6, 0.2));
    ik::arm(
        &mut rig,
        h,
        LEFT,
        &Reach {
            target,
            pole,
            rotation: Some(rotation),
            weight: 1.0,
        },
    );
    layers::face_direction(
        &mut rig,
        h,
        (direction + Vec3::Y * 0.1).normalize(),
        0.0,
        0.8,
    );
    Take {
        look: 0.0,
        hands: [0.0, 1.0],
        ..Take::action(rig, Footing::Free)
    }
}

/// Low braced stance, both hands on the beam, body thrown back in heaves.
fn pull<'a>(shot: &'a Shot<'a>, t: f32, p: f32) -> Take<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let mut rig = shot.rig(shot.clip(ClipId::SwordBlock, 0.40));
    let effort = smoothstep(0.0, 0.25, t);
    let heave = 0.5 - 0.5 * (t * 7.5).cos();
    let give = smoothstep(0.75, 1.0, p);
    let back = (0.30 + 0.16 * heave - 0.12 * give) * effort;
    stance(
        shot,
        &mut rig,
        spot(0.16, 0.20, 0.55),
        spot(0.14, -0.34, 0.05),
        0.17 + 0.03 * heave,
    );
    let hips = rig.position(h.pelvis);
    let feet = [LEFT, RIGHT].map(|side| (rig.position(h.foot[side]), rig.rotation(h.foot[side])));
    rig.shift(Vec3::new(
        -hips.x,
        0.0,
        (0.10 + 0.09 * heave) * effort * scale - hips.z,
    ));
    for joint in h.spine {
        let goal = nlerp(
            rig.rotation(joint),
            layers::rest_rotation(&rig, joint),
            0.85,
        );
        rig.set_rotation(joint, goal);
    }
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_y(-0.30) * Quat::from_rotation_x(back),
    );
    for side in [LEFT, RIGHT] {
        let (target, rotation) = feet[side];
        ik::leg(
            &mut rig,
            h,
            side,
            &Reach {
                target,
                pole: None,
                rotation: Some(rotation),
                weight: 1.0,
            },
        );
    }
    let to = shot
        .body()
        .reach
        .map_or(Vec3::NEG_Z, |r| shot.toward(&rig, r));
    let length = layers::arm_length(&rig, h, RIGHT);
    let center = (rig.position(h.upperarm[LEFT]) + rig.position(h.upperarm[RIGHT])) * 0.5;
    let grip = center + to * length * (0.86 - 0.20 * heave * effort) + Vec3::NEG_Y * 0.19 * scale;
    let hold =
        |side: usize| hand_rotation(Vec3::new(-sign(side) * 0.75, 0.1, 0.0) + to * 0.6, Vec3::Y);
    for (side, along) in [(RIGHT, 0.04), (LEFT, -0.08)] {
        let target = grip + to * along * scale + Vec3::X * sign(side) * 0.055 * scale;
        let pole = Some(mirrored(side, Vec3::new(1.0, -0.8, 0.3)));
        ik::arm(
            &mut rig,
            h,
            side,
            &Reach {
                target,
                pole,
                rotation: Some(hold(side)),
                weight: 1.0,
            },
        );
        Grip::HILT.apply(&mut rig, h, side, 1.0);
    }
    layers::face_direction(&mut rig, h, to, 0.0, 0.8);
    Take {
        look: 0.2,
        breath: 0.5,
        hands: [1.0; 2],
        ..Take::action(rig, Footing::Stand)
    }
}

/// Height of the calm surface over the feet while floating.
pub const FLOAT_LINE: f32 = 1.40;

/// The simulation integrates the stroke phase and emits its splash. A speed
/// change must never retime elapsed strokes or separate the kick from the pull.
fn swimming_pose(shot: &Shot, forward: f32, idle_rate: f32) -> Pose {
    let mut pose = shot.cycle(ClipId::SwimIdle, shot.clock * idle_rate);
    if forward > 0.0 {
        let clip = ClipId::SwimForward;
        let time = shot.body().progress * shot.library.get(clip).duration;
        pose.blend(&shot.cycle(clip, time), forward);
    }
    pose
}

fn swim<'a>(shot: &'a Shot<'a>) -> Take<'a> {
    let h = shot.h;
    let speed = flat(shot.velocity).length();
    let forward = smoothstep(0.4, 2.2, speed);
    let mut rig = shot.rig(swimming_pose(shot, forward, 1.0));
    // The origin of the swimming clips is the surface.
    rig.shift(Vec3::Y * (FLOAT_LINE - 0.04 * forward) * shot.scale());
    if shot.bearing == Bearing::Heroine {
        layers::bend_spine(&mut rig, h, Quat::from_rotation_x(0.08));
    }
    layers::face_direction(
        &mut rig,
        h,
        Vec3::new(0.0, 0.10, -1.0).normalize(),
        0.0,
        0.7,
    );
    Take {
        look: 0.5,
        breath: 0.5,
        ..Take::action(rig, Footing::Free)
    }
}

fn dive<'a>(shot: &'a Shot<'a>) -> Take<'a> {
    let h = shot.h;
    let speed = shot.velocity.length();
    let forward = smoothstep(0.3, 1.8, speed);
    let mut rig = shot.rig(swimming_pose(shot, forward, 0.8));
    let center = Vec3::Y * layers::rest_height(&rig, h.pelvis);
    rig.shift(center - rig.position(h.pelvis));
    // The clip swims level: pitch it along the path. Zero when the actor is already tilted.
    let direction = shot.velocity.normalize_or(Vec3::NEG_Z);
    let level = flat(direction).length().max(0.05);
    let pitch = direction.y.atan2(level) * forward;
    rig.turn_body(center, Quat::from_rotation_x(pitch));
    let gaze = Quat::from_rotation_x(pitch * 0.9) * Vec3::NEG_Z;
    layers::face_direction(&mut rig, h, gaze, 0.0, 0.6 * forward);
    Take {
        look: 0.25,
        ..Take::action(rig, Footing::Free)
    }
}

// --- Combat -----------------------------------------------------------------------------------

/// Silver fights with a straight back and her chin up, whatever the clip says.
fn refine(shot: &Shot, rig: &mut Rig) {
    if shot.bearing == Bearing::Heroine {
        layers::bend_spine(rig, shot.h, Quat::from_rotation_x(0.07));
        rig.turn(shot.h.neck, Quat::from_rotation_x(0.12));
    }
}

fn light<'a>(shot: &'a Shot<'a>, step: u8, p: f32) -> Take<'a> {
    let mut rig = shot.rig(shot.cuts(LIGHT[step as usize % LIGHT.len()], p));
    refine(shot, &mut rig);
    Take::action(rig, Footing::Clip)
}

fn launcher<'a>(shot: &'a Shot<'a>, p: f32) -> Take<'a> {
    let h = shot.h;
    let mut rig = shot.rig(shot.cuts(LAUNCHER, p));
    // Coil low, then the whole body extends behind the blade.
    let coil = 1.0 - smoothstep(0.0, 0.20, p);
    let rise = smoothstep(0.18, 0.40, p) * (1.0 - smoothstep(0.55, 0.95, p));
    rig.shift(Vec3::Y * (0.12 * rise - 0.05 * coil) * shot.scale());
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_x(0.30 * rise - 0.12 * coil),
    );
    rig.turn(h.upperarm[RIGHT], Quat::from_rotation_x(0.25 * rise));
    Take::action(rig, Footing::Clip)
}

/// Upper body of `upper` on the hips and legs of `rig`, keeping the orientation of the chest.
fn overlay_upper(shot: &Shot, rig: &mut Rig, upper: &Rig, weight: f32) {
    let h = shot.h;
    let base = h.spine[0];
    for joint in rig.skeleton.subtree(base) {
        rig.pose.rotations[joint] = nlerp(
            rig.pose.rotations[joint],
            upper.pose.rotations[joint],
            weight,
        );
    }
    rig.refresh_limb(base);
    let goal = nlerp(rig.rotation(base), upper.rotation(base), weight * 0.85);
    rig.set_rotation(base, goal);
}

fn air_light<'a>(shot: &'a Shot<'a>, step: u8, p: f32) -> Take<'a> {
    let h = shot.h;
    let step = step as usize % AIR_LIGHT.len();
    let strike = shot.rig(shot.cuts(AIR_LIGHT[step], p));
    let mut rig = if step == 2 {
        // The spinning cut is already airborne.
        strike
    } else {
        let mut rig = shot.rig(shot.clip(ClipId::NinjaStart, 0.17 + 0.06 * p));
        let swing = if step == 0 { 0.25 } else { -0.25 } * smoothstep(0.1, 0.5, p);
        rig.turn(h.pelvis, Quat::from_rotation_y(swing));
        aerial_legs(&mut rig, h, 0.9, 0.85);
        overlay_upper(shot, &mut rig, &strike, 1.0);
        rig
    };
    let rest = layers::rest_height(&rig, h.pelvis);
    rig.shift(Vec3::Y * (rest * 1.02 - rig.position(h.pelvis).y));
    refine(shot, &mut rig);
    Take::action(rig, Footing::Free)
}

/// Blade first: raise, then fall behind the point with both hands on the hilt.
fn plunge<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let (h, scale) = (shot.h, shot.scale());
    if shot.body().grounded {
        // Impact: kneel into the ground and recover from there.
        let mut rig = shot.rig(shot.clip(ClipId::SwordHeavy, 2.80 + (t * 0.35).min(0.5)));
        refine(shot, &mut rig);
        return Take::action(rig, Footing::Clip);
    }
    let mut rig = shot.rig(shot.clip(ClipId::NinjaStart, 0.22));
    aerial_legs(&mut rig, h, 1.15, 0.9);
    let rest = layers::rest_height(&rig, h.pelvis);
    rig.shift(Vec3::Y * (rest * 1.08 - rig.position(h.pelvis).y));
    let drop = smoothstep(0.08, 0.24, t);
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_x(0.35 * (1.0 - drop) - 0.10 * drop),
    );
    let chest = (rig.position(h.upperarm[LEFT]) + rig.position(h.upperarm[RIGHT])) * 0.5;
    let raised = chest + Vec3::new(0.05, 0.40, -0.06) * scale;
    let thrust = chest + Vec3::new(0.02, -0.20, -0.36) * scale;
    let grip = raised.lerp(thrust, drop);
    let blade = Vec3::new(0.05, 0.6, 0.8)
        .normalize()
        .lerp(Vec3::new(0.0, -0.96, -0.28), drop)
        .normalize_or(Vec3::NEG_Y);
    let fingers = Vec3::new(-0.75, 0.0, -0.65);
    let pole = Some(Vec3::new(1.0, 0.1, -0.1));
    let rotation = Some(hand_rotation(fingers, blade));
    ik::arm(
        &mut rig,
        h,
        RIGHT,
        &Reach {
            target: grip,
            pole,
            rotation,
            weight: 1.0,
        },
    );
    // Left hand closes around the pommel.
    let target = grip - blade * 0.09 * scale + Vec3::new(-0.10, 0.0, 0.0) * scale;
    let pole = Some(Vec3::new(-1.0, 0.1, -0.1));
    let rotation = Some(hand_rotation(Vec3::new(0.75, 0.0, -0.65), blade));
    ik::arm(
        &mut rig,
        h,
        LEFT,
        &Reach {
            target,
            pole,
            rotation,
            weight: 1.0,
        },
    );
    Grip::HILT.apply(&mut rig, h, LEFT, 1.0);
    layers::face_direction(
        &mut rig,
        h,
        Vec3::new(0.0, -0.55 * drop, -0.85).normalize(),
        0.0,
        0.8,
    );
    Take {
        look: 0.0,
        ..Take::action(rig, Footing::Free)
    }
}

/// Evasive dash: a low lunge that skims the floor. Backwards she hops away facing the danger.
fn dodge<'a>(shot: &'a Shot<'a>, dir: Vec3, p: f32) -> Take<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let dir = flat(dir).normalize_or(Vec3::Z);
    // 0 straight ahead, positive to the left.
    let yaw = (-dir.x).atan2(-dir.z);
    let out = smoothstep(0.62, 1.0, p);
    if yaw.abs() > 2.0 {
        let mut pose = shot.clip(ClipId::NinjaStart, 0.055 + 0.12 * smoothstep(0.0, 0.5, p));
        pose.blend(
            &shot.clip(ClipId::NinjaLand, 0.16),
            smoothstep(0.45, 0.85, p),
        );
        let mut rig = shot.rig(pose);
        let hop = (p * std::f32::consts::PI).sin();
        rig.turn_body(
            rig.position(h.pelvis),
            Quat::from_rotation_x(-0.16 - 0.22 * hop),
        );
        layers::bend_spine(&mut rig, h, Quat::from_rotation_x(0.22));
        // Skims the floor: the lower foot decides the height.
        let lowest = rig
            .position(h.foot[LEFT])
            .y
            .min(rig.position(h.foot[RIGHT]).y);
        rig.shift(Vec3::Y * (shot.retarget.ankle() + 0.07 * hop * scale - lowest));
        return Take {
            look: 0.8,
            ..Take::action(rig, Footing::Free)
        };
    }
    let mut rig = shot.rig(shot.clip(
        ClipId::SwordDash,
        0.30 + 0.16 * smoothstep(0.0, 0.4, p) + 0.55 * out,
    ));
    // A sidestep pushes off the trailing leg, then braces over the leading foot.
    // Unwind before returning to the facing used by the locked walk.
    let hips = yaw * 0.75 * (1.0 - 0.7 * out);
    rig.turn_body(Vec3::ZERO, Quat::from_rotation_y(hips));
    layers::bend_spine(&mut rig, h, Quat::from_rotation_y(-hips * 0.7));
    let low = smoothstep(0.0, 0.25, p) * (1.0 - out);
    let bank = dir.x * (0.14 * smoothstep(0.52, 0.8, p) - 0.20 * low) * (1.0 - out);
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_z(bank) * Quat::from_rotation_x(0.16 * low),
    );
    // Arms keep trailing to the end: running on or stopping both start from there.
    let swept = smoothstep(0.0, 0.25, p);
    for side in [LEFT, RIGHT] {
        // Arms swept back like wings.
        let pose = ArmPose {
            hand: Vec3::new(0.55, -0.42, 0.66),
            elbow: Vec3::new(0.6, 0.2, -0.3),
            rotation: hand_with_palm(
                side,
                mirrored(side, Vec3::new(0.45, -0.35, 0.8)),
                mirrored(side, Vec3::new(-0.2, -0.95, -0.2)),
            ),
        };
        if !(side == RIGHT && shot.holds_sword()) {
            pose.apply(&mut rig, h, side, 0.9 * swept);
            Grip::RELAXED.apply(&mut rig, h, side, swept);
        } else {
            ArmPose::sword_trail(0.0).apply(&mut rig, h, side, swept);
        }
    }
    layers::face_direction(&mut rig, h, Vec3::NEG_Z, 0.0, 0.75);
    Take {
        look: 0.4,
        ..Take::action(rig, Footing::Clip)
    }
}

/// The body gives way to a blow, wherever it came from and whatever else it is doing. Only men:
/// stone and armour have their own weight, and Silver her own clips.
fn flinch(shot: &Shot, rig: &mut Rig) {
    let (body, h) = (shot.body(), shot.h);
    let strength = match body.motion {
        Motion::Hurt => 0.75,
        Motion::Death => 0.85,
        Motion::Stagger => 0.45,
        Motion::Ground | Motion::EnemyAim | Motion::EnemyAttack { .. } => 0.55,
        _ => return,
    };
    let push = shot.place.direction(body.blow);
    if shot.bearing != Bearing::Soldier || push.length_squared() < 0.01 {
        return;
    }
    let t = body.since_blow.max(0.0);
    // There at once, gone in half a second.
    let jolt = strength * smoothstep(0.0, 0.05, t) * (-5.5 * (t - 0.05).max(0.0)).exp();
    if jolt < 0.01 {
        return;
    }
    let bend = |angle: f32| Quat::from_scaled_axis(Vec3::Y.cross(push) * angle * jolt);
    // The hips are pushed, the chest folds back over them and the head follows late.
    rig.shift((push * 0.16 + Vec3::NEG_Y * 0.09) * jolt * shot.scale());
    layers::bend_spine(rig, h, bend(0.95));
    let late = smoothstep(0.03, 0.12, t);
    rig.turn(h.head, bend(0.9 * late - 0.35 * (1.0 - late)));
}

fn hurt<'a>(shot: &'a Shot<'a>, t: f32, reaction: u32) -> Take<'a> {
    let h = shot.h;
    let clip = if reaction.is_multiple_of(2) {
        ClipId::HitChest
    } else {
        ClipId::HitHead
    };
    let mut rig = shot.rig(shot.clip(clip, t * 0.9));
    let jolt = (-t * 7.0).exp();
    let turn = if reaction % 4 < 2 { 0.55 } else { -0.55 };
    // Whoever knows where the blow came from bends that way instead, see `flinch`.
    let known = shot.bearing == Bearing::Soldier && shot.body().blow != Vec3::ZERO;
    let back = if known { 0.0 } else { jolt };
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_y(turn * jolt) * Quat::from_rotation_x(0.55 * back),
    );
    rig.turn(h.head, Quat::from_rotation_z(-0.6 * turn * jolt));
    rig.shift(Vec3::new(0.0, -0.13, 0.16) * back * shot.scale());
    Take {
        look: 0.2,
        ..Take::action(rig, Footing::Clip)
    }
}

/// Folded over his own hips, limbs trailing.
fn thrown<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let rig = duet::pose(shot, &solo(SoloId::Thrown).posture(t));
    Take {
        look: 0.0,
        ..Take::action(rig, Footing::Free)
    }
}

/// Seconds of the bounce of a body that hits the floor.
const HOP: f32 = 0.24;

/// `dropped` bodies come out of the air: they are down already and only have to get up.
fn knockdown<'a>(shot: &'a Shot<'a>, p: f32, dropped: bool) -> Take<'a> {
    const DOWN: &[Cut] = &[
        // The clip drops him like a stone: let him topple first.
        cut(0.20, ClipId::Knockback, 0.02, 0.30),
        cut(0.36, ClipId::Knockback, 0.30, 0.83),
        cut(0.44, ClipId::LayToIdle, 0.0, 0.05),
        cut(1.0, ClipId::LayToIdle, 0.05, 1.42),
    ];
    let hop = if dropped {
        (std::f32::consts::PI * (shot.actor.body.time / HOP).min(1.0)).sin()
    } else {
        0.0
    };
    // Flat from the start, and up again like everybody else.
    let p = if dropped { p.max(0.36 + 0.1 * p) } else { p };
    let mut pose = shot.cuts(DOWN, p);
    // The two clips lie down slightly differently.
    if (0.36..0.44).contains(&p) {
        let mut lying = shot.clip(ClipId::Knockback, 0.83);
        lying.blend(&pose, smoothstep(0.36, 0.44, p));
        pose = lying;
    }
    let mut rig = shot.rig(pose);
    // The back bounces off the floor; head, arms and legs are dragged after it.
    layers::bend_spine(&mut rig, shot.h, Quat::from_rotation_x(-0.45 * hop));
    for side in [LEFT, RIGHT] {
        let legs = Quat::from_rotation_x(0.35 * hop);
        rig.turn(shot.h.thigh[side], legs);
    }
    layers::rest_on_floor(&mut rig, shot.h, shot.scale());
    rig.shift(Vec3::Y * 0.10 * hop * shot.scale());
    Take {
        look: 0.0,
        ..Take::action(rig, Footing::Free)
    }
}

fn death<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let pace = if shot.bearing == Bearing::Colossus {
        0.85
    } else {
        1.25
    };
    let mut rig = shot.rig(shot.clip(ClipId::Death, 0.1 + t * pace));
    layers::rest_on_floor(&mut rig, shot.h, shot.scale());
    Take {
        look: 0.0,
        ..Take::action(rig, Footing::Free)
    }
}

fn stagger<'a>(shot: &'a Shot<'a>, t: f32, p: f32) -> Take<'a> {
    let h = shot.h;
    let time = if p > 0.0 { p * 1.07 } else { t.min(1.07) };
    let mut rig = shot.rig(shot.clip(ClipId::ShieldBreak, 0.04 + time));
    let reel = (1.0 - smoothstep(0.35, 0.95, time)) * (t * 9.0).sin() * 0.06;
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_z(reel) * Quat::from_rotation_y(reel),
    );
    Take {
        look: 0.1,
        ..Take::action(rig, Footing::Clip)
    }
}

/// Helpless in the air after the launcher: chest up, head and limbs dragging behind.
fn juggled<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let h = shot.h;
    let mut rig = shot.rig(shot.rest());
    let limp = |phase: f32| (t * 5.0 + phase * 1.9).sin();
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_y(0.12 * limp(0.5)) * Quat::from_rotation_x(0.42 + 0.08 * limp(0.0)),
    );
    rig.turn(h.head, Quat::from_rotation_x(0.35));
    // Rising drags the limbs down, falling lets them float up.
    let float = (-shot.velocity.y / 7.0).clamp(-1.0, 1.0);
    for side in [LEFT, RIGHT] {
        let i = side as f32;
        rig.turn(
            h.thigh[side],
            Quat::from_rotation_x(0.70 - 0.45 * i + 0.25 * float + 0.10 * limp(i + 1.0)),
        );
        rig.turn(
            h.calf[side],
            Quat::from_rotation_x(-0.75 - 0.35 * i - 0.15 * limp(i + 2.0)),
        );
        rig.turn(h.foot[side], Quat::from_rotation_x(-0.5));
        let pose = ArmPose {
            hand: Vec3::new(
                0.72,
                0.18 * float + 0.08 * limp(i + 3.0) - 0.10,
                -0.42 + 0.20 * i,
            ),
            elbow: Vec3::new(0.2, -0.6, 0.8),
            rotation: hand_with_palm(
                side,
                mirrored(side, Vec3::new(0.8, -0.2, -0.5)),
                mirrored(side, Vec3::new(0.0, -1.0, -0.2)),
            ),
        };
        pose.apply(&mut rig, h, side, 1.0);
        Grip::RELAXED.apply(&mut rig, h, side, 1.0);
    }
    let pivot = rig.position(h.pelvis);
    let roll = Quat::from_rotation_y(0.45 * (t * 1.3 + 0.6).sin())
        * Quat::from_rotation_z(0.18 * (t * 1.7).sin());
    rig.turn_body(
        pivot,
        roll * Quat::from_rotation_x(0.85 + 0.20 * (t * 1.1).sin()),
    );
    Take {
        look: 0.0,
        ..Take::action(rig, Footing::Free)
    }
}

fn enemy_attack<'a>(shot: &'a Shot<'a>, variant: u8, p: f32) -> Take<'a> {
    let variant = if shot.bearing == Bearing::Soldier {
        4
    } else {
        variant as usize % ENEMY_ATTACKS.len()
    };
    let mut rig = shot.rig(shot.cuts(ENEMY_ATTACKS[variant], p));
    if shot.bearing == Bearing::Colossus {
        // Weight: the wind-up trembles, the blow buries itself.
        let strain = smoothstep(0.30, 0.55, p) * (1.0 - smoothstep(0.55, 0.60, p));
        layers::bend_spine(&mut rig, shot.h, Quat::from_rotation_x(0.10 * strain));
        rig.shift(Vec3::Y * 0.02 * strain * shot.scale());
    }
    if shot.bearing == Bearing::Soldier {
        rifle_butt(shot, &mut rig, p);
    }
    Take {
        look: 0.25,
        ..Take::action(rig, Footing::Clip)
    }
}

/// Rifle drawn back beside the hip with both hands, then the stock whips round into the target.
fn rifle_butt(shot: &Shot, rig: &mut Rig, p: f32) {
    let (h, scale) = (shot.h, shot.scale());
    let load = smoothstep(0.0, 0.38, p);
    let blow = smoothstep(0.53, 0.66, p);
    let back = smoothstep(0.76, 1.0, p);
    let chest = (rig.position(h.upperarm[LEFT]) + rig.position(h.upperarm[RIGHT])) * 0.5;
    let path = |rest: Vec3, drawn: Vec3, hit: Vec3| {
        rest.lerp(drawn, load).lerp(hit, blow).lerp(rest, back)
    };
    let grip = path(
        Vec3::new(0.17, -0.27, -0.21),
        Vec3::new(0.30, -0.26, 0.02),
        Vec3::new(0.02, -0.06, -0.44),
    );
    let barrel = path(
        Vec3::new(-0.62, -0.48, -0.62),
        Vec3::new(-0.60, 0.50, -0.62),
        Vec3::new(-0.52, 0.34, 0.78),
    );
    let barrel = barrel.normalize_or(Vec3::NEG_X);
    let up = path(Vec3::Y, Vec3::new(0.0, 0.8, 0.6), Vec3::new(0.0, 1.0, 0.1));
    let up = (up - barrel * up.dot(barrel)).normalize_or(Vec3::Y);
    let elbows = [
        Vec3::new(-0.8, -0.8, -0.1),
        Vec3::new(1.0, -0.3 + 0.5 * blow, 0.4),
    ];
    layers::grasp_rifle(rig, h, chest + grip * scale, barrel, up, elbows, scale);
    Grip {
        index: 0.75,
        others: 0.8,
        thumb: 0.3,
    }
    .apply(rig, h, LEFT, 1.0);
}

// --- Story ------------------------------------------------------------------------------------

/// Asleep with the hands folded over the belly, then a slow way up.
fn wake<'a>(shot: &'a Shot<'a>, p: f32) -> Take<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let rise = smoothstep(0.10, 0.30, p) * 0.28 + ((p - 0.24) / 0.76).clamp(0.0, 1.0) * 1.25;
    let mut rig = shot.rig(shot.clip(ClipId::LayToIdle, rise.min(1.53)));
    let asleep = 1.0 - smoothstep(0.06, 0.22, p);
    if asleep > 0.0 {
        for side in [LEFT, RIGHT] {
            // Legs together, one knee slightly raised.
            let foot = rig.position(h.foot[side]);
            let target = Vec3::new(
                sign(side) * 0.055 * scale,
                foot.y,
                foot.z + if side == LEFT { 0.05 } else { 0.0 } * scale,
            );
            let pole = Some(Vec3::new(sign(side) * 0.2, 1.0, 0.0));
            ik::leg(
                &mut rig,
                h,
                side,
                &Reach {
                    target,
                    pole,
                    rotation: None,
                    weight: asleep,
                },
            );
        }
        let belly =
            rig.position(h.spine[1]).lerp(rig.position(h.spine[2]), 0.2) + Vec3::Y * 0.145 * scale;
        for side in [RIGHT, LEFT] {
            // Lying on her back, "forward" for the hands is up and the head is towards +Z.
            let over = if side == LEFT { 0.022 } else { 0.0 };
            let target = belly + Vec3::new(sign(side) * 0.085, over, 0.0) * scale;
            let rotation = hand_with_palm(
                side,
                Vec3::new(-sign(side) * 0.95, 0.05, -0.30),
                Vec3::NEG_Y,
            );
            let pole = Some(Vec3::new(sign(side) * 1.0, -0.35, 0.0));
            ik::arm(
                &mut rig,
                h,
                side,
                &Reach {
                    target,
                    pole,
                    rotation: Some(rotation),
                    weight: asleep,
                },
            );
            Grip::RELAXED.apply(&mut rig, h, side, asleep);
        }
    }
    if p > 0.72 {
        // Arrive in her own stance instead of the neutral one of the library.
        let mut pose = rig.pose.clone();
        pose.blend(&heroine_idle(shot, 0.0, 0.0).pose, smoothstep(0.72, 1.0, p));
        rig = shot.rig(pose);
    }
    layers::rest_on_floor(&mut rig, h, scale);
    Take {
        look: smoothstep(0.7, 1.0, p),
        breath: 0.8,
        ..Take::action(rig, Footing::Free)
    }
}

/// Lays the left palm on something in front.
fn interact<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let h = shot.h;
    let mut rig = match shot.bearing {
        Bearing::Heroine => heroine_idle(shot, 0.0, 0.0),
        _ => shot.rig(shot.cycle(ClipId::Idle, shot.clock)),
    };
    let weight = smoothstep(0.0, 0.22, t) * (1.0 - smoothstep(0.65, 1.0, t));
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_y(-0.22 * weight) * Quat::from_rotation_x(-0.08 * weight),
    );
    let shoulder = rig.position(h.upperarm[LEFT]);
    let length = layers::arm_length(&rig, h, LEFT);
    let target = match shot.body().reach {
        Some(point) => shot.place.to_model(point),
        None => shoulder + Vec3::new(0.10, -0.16, -0.86) * length,
    };
    let rotation = Some(hand_with_palm(
        LEFT,
        Vec3::new(0.15, 0.85, -0.45),
        Vec3::new(0.0, -0.4, -0.9),
    ));
    let pole = Some(Vec3::new(-0.6, -1.0, 0.2));
    ik::arm(
        &mut rig,
        h,
        LEFT,
        &Reach {
            target,
            pole,
            rotation,
            weight,
        },
    );
    Grip::FLAT.apply(&mut rig, h, LEFT, weight);
    Take {
        look: 0.6,
        arms: 1.0,
        ..Take::action(rig, Footing::Stand)
    }
}

/// Reach for both grips, raise the pair, then sweep the hands down to the thigh clips.
fn take_pistols<'a>(shot: &'a Shot<'a>, p: f32) -> Take<'a> {
    let h = shot.h;
    let scale = shot.scale();
    let mut rig = heroine_idle(shot,0.,0.);
    let grab = smoothstep(0.05,0.39,p);
    let draw = smoothstep(0.43,0.69,p);
    let store = smoothstep(0.74,0.96,p);
    let lean = grab*(1.-draw);
    stance(shot,&mut rig,spot(0.14,0.13,0.2),spot(0.14,-0.12,0.1),0.015+lean*0.09);
    layers::bend_spine(&mut rig,h,Quat::from_rotation_x(-0.38*lean));
    let at = shot.place.to_model(shot.body().reach.unwrap_or(shot.actor.position));
    for (side,s) in [(LEFT,-1.),(RIGHT,1.)] {
        let grip = at+Vec3::X*s*0.23*scale;
        let high = rig.position(h.upperarm[side])+Vec3::new(s*0.17,0.09,-0.40)*scale;
        let hip = rig.position(h.thigh[side])+Vec3::new(s*0.15,-0.08,0.02)*scale;
        let target=grip.lerp(high,draw).lerp(hip,store);
        let dir=Vec3::NEG_Z.lerp(Vec3::new(0.,0.82,-0.55),draw).lerp(Vec3::NEG_Y,store);
        let rotation=Some(hand_with_palm(side,dir.normalize(),Vec3::X * -s));
        ik::arm(&mut rig,h,side,&Reach {target,rotation,pole:Some(Vec3::new(s,-0.45,0.4)),weight:grab});
        Grip::PISTOL.apply(&mut rig,h,side,grab*(1.-store));
    }
    layers::face_direction(&mut rig,h,Vec3::new(0.,-0.48*lean,-1.).normalize(),0.,0.8);
    Take {look:0.,breath:0.5,..Take::action(rig,Footing::Clip)}
}

/// Takes the hilt with the right hand, strains, and draws the sword up into the light.
fn take_sword<'a>(shot: &'a Shot<'a>, p: f32) -> Take<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let mut rig = heroine_idle(shot, 0.0, 0.0);
    let grab = smoothstep(0.02, 0.22, p);
    let draw = smoothstep(0.42, 0.66, p);
    let lower = smoothstep(0.80, 1.0, p);
    let strain = smoothstep(0.22, 0.40, p) * (1.0 - smoothstep(0.42, 0.52, p));
    let crouch = grab * (1.0 - draw);
    stance(
        shot,
        &mut rig,
        spot(0.13, 0.12, 0.35),
        spot(0.12, -0.16, 0.12),
        0.012 + 0.10 * crouch + 0.03 * strain,
    );
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_x(-0.32 * crouch + 0.14 * draw * (1.0 - lower)),
    );
    let hilt = match shot.body().reach {
        Some(point) => shot.place.to_model(point),
        None => Vec3::new(0.03, 0.98, -0.44) * scale,
    };
    let shoulder = rig.position(h.upperarm[RIGHT]);
    let length = layers::arm_length(&rig, h, RIGHT);
    rig.turn(
        h.clavicle[RIGHT],
        Quat::from_rotation_z(0.30 * draw * (1.0 - lower)),
    );
    let shoulder = shoulder.lerp(rig.position(h.upperarm[RIGHT]), draw);
    let high = shoulder + Vec3::new(0.20, 0.93, -0.30) * length;
    let low_pose = ArmPose::sword_low();
    let low = shoulder + low_pose.hand * length;
    let target = hilt.lerp(high, draw).lerp(low, lower) + Vec3::Y * 0.015 * strain * scale;
    // In the altar the blade points down; it comes out pointing at the sky.
    let down = hand_rotation(Vec3::new(-0.70, 0.0, -0.70), Vec3::NEG_Y);
    let up = hand_rotation(Vec3::new(-0.55, 0.25, -0.80), Vec3::new(0.05, 0.98, 0.15));
    let rotation = nlerp(nlerp(down, up, draw), low_pose.rotation, lower);
    let pole = Some(Vec3::new(0.9, -0.6, 0.5));
    ik::arm(
        &mut rig,
        h,
        RIGHT,
        &Reach {
            target,
            pole,
            rotation: Some(rotation),
            weight: grab.max(draw),
        },
    );
    Grip::HILT.apply(&mut rig, h, RIGHT, grab);
    // The other hand steadies the altar and lets go when the blade gives.
    let brace = grab * (1.0 - smoothstep(0.40, 0.55, p));
    let target = hilt + Vec3::new(-0.20, -0.10, 0.08) * scale;
    let rotation = Some(hand_with_palm(
        LEFT,
        Vec3::new(0.5, -0.25, -0.8),
        Vec3::new(0.2, -0.95, 0.0),
    ));
    let pole = Some(Vec3::new(-0.9, -0.6, 0.5));
    ik::arm(
        &mut rig,
        h,
        LEFT,
        &Reach {
            target,
            pole,
            rotation,
            weight: brace,
        },
    );
    let gaze = Vec3::new(0.0, -0.45, -0.9)
        .lerp(Vec3::new(0.08, 0.55, -0.8), draw)
        .lerp(Vec3::NEG_Z, lower);
    layers::face_direction(&mut rig, h, gaze.normalize(), 0.0, 0.8 * grab);
    Take {
        look: 0.0,
        breath: 0.6,
        ..Take::action(rig, Footing::Clip)
    }
}

/// Grip to tip of the sword of the guardians, metres.
const GUARDIAN_BLADE: f32 = 1.285;

/// A guardian asleep on its feet, head bowed and perfectly still: both hands on the sword that
/// rests on the floor, or behind the shield.
fn dormant<'a>(shot: &'a Shot<'a>) -> Take<'a> {
    let (h, scale) = (shot.h, shot.scale());
    let mut rig = shot.rig(shot.rest());
    stance(
        shot,
        &mut rig,
        spot(0.19, 0.0, 0.28),
        spot(0.19, 0.0, 0.28),
        0.012,
    );
    layers::bend_spine(&mut rig, h, Quat::from_rotation_x(-0.10));
    layers::face_direction(
        &mut rig,
        h,
        Vec3::new(0.0, -0.50, -0.86).normalize(),
        0.0,
        1.0,
    );
    if shot.actor.loadout.shield {
        return Take {
            look: 0.0,
            arms: 1.0,
            breath: 0.0,
            ..Take::action(rig, Footing::Clip)
        };
    }
    let grip = Vec3::new(
        0.0,
        GUARDIAN_BLADE - 0.02,
        rig.position(h.pelvis).z - 0.33 * scale,
    );
    for (side, up) in [(RIGHT, 0.0), (LEFT, 0.075)] {
        let rotation = hand_rotation(Vec3::new(-sign(side) * 0.72, 0.0, -0.68), Vec3::NEG_Y);
        // The hilt runs through the palms, not through the wrists.
        let fist = rotation * Vec3::new(-sign(side) * 0.031, 0.088, 0.0) * scale;
        let target = grip + Vec3::Y * up * scale - fist;
        let pole = Some(mirrored(side, Vec3::new(1.0, -0.7, 0.3)));
        ik::arm(
            &mut rig,
            h,
            side,
            &Reach {
                target,
                pole,
                rotation: Some(rotation),
                weight: 1.0,
            },
        );
        Grip::HILT.apply(&mut rig, h, side, 1.0);
    }
    Take {
        look: 0.0,
        breath: 0.0,
        ..Take::action(rig, Footing::Clip)
    }
}

/// Folded arms with an explaining hand now and then. Soren keeps his weapon shouldered and talks
/// with the free hand.
fn talk<'a>(shot: &'a Shot<'a>, t: f32) -> Take<'a> {
    let h = shot.h;
    let gesture = smoothstep(0.15, 0.75, (t * 0.75 + 0.6).sin());
    let mut rig = if shot.actor.kind == ActorKind::Resident(slm_core::view::Resident::Iria) {
        // Iria leaves the lamp and key visible. The free hand describes the
        // ferry route while the other rests just above her belt.
        let mut rig = heroine_idle(shot, 0.0, 0.0);
        ArmPose {
            hand: Vec3::new(0.13, -0.42, -0.24),
            elbow: Vec3::new(1.0, -0.6, 0.65),
            rotation: hand_with_palm(RIGHT, Vec3::new(-0.65, -0.42, -0.8), Vec3::new(-0.95, -0.1, 0.35)),
        }.apply(&mut rig, h, RIGHT, 0.94);
        let wave = (t * 2.8).sin();
        ArmPose {
            hand: Vec3::new(0.26 + 0.16 * wave, -0.28 + 0.09 * wave, -0.66),
            elbow: Vec3::new(0.5, -1.0, 0.45),
            rotation: hand_with_palm(LEFT, Vec3::new(-0.4, 0.18, -0.9), Vec3::Y),
        }.apply(&mut rig, h, LEFT, gesture);
        rig
    } else if matches!(shot.actor.kind, ActorKind::Resident(_)) {
        if shot.bearing == Bearing::Gentleman {
            gentleman_idle(shot)
        } else {
            heroine_idle(shot, 0.0, 0.0)
        }
    } else if shot.bearing == Bearing::Gentleman {
        let mut rig = gentleman_idle(shot);
        let wave = (t * 2.3).sin();
        let open = ArmPose {
            hand: Vec3::new(0.18 + 0.10 * wave, -0.52 + 0.05 * (t * 3.1).sin(), -0.58),
            elbow: Vec3::new(0.7, -1.0, 0.4),
            rotation: hand_with_palm(
                LEFT,
                Vec3::new(-0.30 - 0.2 * wave, 0.12, -0.92),
                Vec3::new(0.45, 0.80, -0.2),
            ),
        };
        open.apply(&mut rig, h, LEFT, gesture);
        rig
    } else {
        let mut pose = shot.cycle(ClipId::FoldArms, t);
        pose.blend(&shot.cycle(ClipId::Talking, t), gesture);
        shot.rig(pose)
    };
    layers::bend_spine(
        &mut rig,
        h,
        Quat::from_rotation_x(0.05) * Quat::from_rotation_y(-0.10 * gesture),
    );
    layers::face_direction(&mut rig, h, Vec3::NEG_Z, 0.04 * gesture, 0.6);
    residents::pose(shot, &mut rig, gesture);
    let arms = if shot.bearing == Bearing::Gentleman {
        1.0
    } else {
        0.0
    };
    Take {
        look: 0.9,
        arms,
        breath: 1.0,
        ..Take::action(rig, Footing::Stand)
    }
}

/// Feet that the current motion keeps on the floor.
#[cfg(test)]
pub fn planted(footing: Footing) -> Contacts {
    match footing {
        Footing::Gait(contacts) | Footing::Plant(contacts) => contacts,
        Footing::Stand | Footing::Clip => [true; 2],
        Footing::Free => [false; 2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swimming_hands_and_feet_follow_the_stroke_even_after_a_speed_change() {
        let library = crate::testing::library();
        let h = &library.humanoid;
        let skeleton = &library.skeleton;
        let retarget = Retarget::new(library, skeleton, h);
        let limbs = |motion, phase, speed: f32, clock| {
            let mut actor = crate::testing::actor(ActorKind::Silver);
            actor.body.motion = motion;
            actor.body.progress = phase;
            let shot = Shot {
                library,
                retarget: &retarget,
                skeleton,
                h,
                bearing: Bearing::Heroine,
                actor: &actor,
                place: Placement {
                    position: Vec3::ZERO,
                    rotation: Quat::IDENTITY,
                },
                velocity: Vec3::NEG_Z * speed,
                clock,
                dt: 1.0 / 60.0,
            };
            let take = Performer::default().perform(&shot);
            [h.hand[LEFT], h.hand[RIGHT], h.foot[LEFT], h.foot[RIGHT]]
                .map(|joint| take.rig.position(joint))
        };
        for motion in [Motion::Swim, Motion::Dive] {
            let pull = limbs(motion, 0.60, 3.3, 1.0);
            let sprint = limbs(motion, 0.60, 4.7, 1800.0);
            let glide = limbs(motion, 0.40, 3.3, 1.0);
            assert!(pull[0].distance(pull[1]) > glide[0].distance(glide[1]) + 0.60);
            for i in 0..4 {
                assert!(pull[i].distance(sprint[i]) < 1e-4);
                assert!(pull[i].distance(glide[i]) > 0.01);
            }
        }
    }

    #[test]
    fn cuts_cover_the_whole_motion() {
        let tables = LIGHT
            .iter()
            .chain(&AIR_LIGHT)
            .chain(&ENEMY_ATTACKS)
            .chain([&LAUNCHER, &TAKEDOWN]);
        for cuts in tables {
            assert_eq!(cuts.last().unwrap().until, 1.0);
            assert!(cuts.windows(2).all(|w| w[0].until < w[1].until));
            let (_, start) = locate(cuts, 0.0);
            assert_eq!(start, cuts[0].from);
            let (clip, end) = locate(cuts, 1.5);
            assert_eq!(
                (clip, end),
                (cuts.last().unwrap().clip, cuts.last().unwrap().to)
            );
        }
    }
}
