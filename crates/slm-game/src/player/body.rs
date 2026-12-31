//! Translates the simulation of Silver into what animation, camera and HUD consume.

use glam::{Quat, Vec3};
use slm_core::duet::{DuetId, DuetRole, duet};
use slm_core::events::{Rub, Slider, SurfaceKind};
use slm_core::math::{flat, yaw_forward};
use slm_core::view::{
    ActorKind, ActorView, BeamView, BodyState, DuetView, Expression, Fx, Motion, Side,
};
use slm_level::metrics;

use super::beam::{RAISED_HAND, ZIP_RELEASE, beam_progress};
use super::ground::{dodge_progress, roll_progress};
use super::strike::TAKE_SWORD_TIME;
use super::{Player, State, WAKE_TIME, air};
use crate::combat::{StrikeKind, tuning};
use crate::grapple::Beam;
use crate::physics::{Physics, group};

/// What the camera frames, independent of its own settings.
#[derive(Clone, Copy, Debug)]
pub struct CameraCue {
    /// Feet as drawn.
    pub feet: Vec3,
    pub velocity: Vec3,
    pub facing: f32,
    pub pace: Pace,
    /// Direction the camera drifts to when nobody touches it, with its strength.
    pub align: Option<(Vec3, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    Calm,
    Sprint,
    Low,
    Slide,
    Air,
    Wall(Side),
    Ledge,
    Swing,
    Zip,
    Swim,
    Dive,
}

fn lead(id: DuetId) -> Motion {
    Motion::Duet {
        id,
        role: DuetRole::Lead,
    }
}

impl Player {
    pub(super) fn track_motion(&mut self, dt: f32) {
        let motion = self.current_motion();
        if self.entered || motion != self.motion {
            self.motion_time = 0.0;
        } else {
            self.motion_time += dt;
        }
        self.entered = false;
        self.motion = motion;
    }

    fn current_motion(&self) -> Motion {
        match self.state {
            State::Wake { .. } => Motion::Wake,
            State::Ground if self.drinking.is_some() => Motion::Drink,
            State::Ground => Motion::Ground,
            State::Crouch => Motion::Crouch,
            State::Land { hard } => Motion::Land { hard },
            State::Roll { .. } => Motion::LandRoll,
            State::Dodge(d) => d.motion.unwrap_or(Motion::Dodge { dir: d.local }),
            State::Slide(_) => Motion::Slide,
            State::Air(a) if a.jumped && !a.thrown && self.time < air::TAKE_OFF => {
                Motion::JumpStart
            }
            State::Air(_) => Motion::Air,
            State::Vault(_) => Motion::Vault,
            State::WallRun(w) => Motion::WallRun { side: w.side },
            State::Hang(_) => Motion::LedgeHang,
            State::Climb(_) => Motion::LedgeClimb,
            State::Swing(s) => match s.wall {
                Some(normal) => Motion::WallRun {
                    side: if s.heading.cross(Vec3::Y).dot(normal) > 0. {
                        Side::Left
                    } else {
                        Side::Right
                    },
                },
                None => Motion::Swing,
            },
            State::Zip(z) if beam_progress(self.time, z.duration) < ZIP_RELEASE => Motion::Zip,
            State::Zip(_) => Motion::Air,
            State::Pull(_) => Motion::Pull,
            State::Swim => Motion::Swim,
            State::Dive { .. } => Motion::Dive,
            State::Attack(a) if a.is_riposte() => Motion::Melee { step: 1 },
            State::Attack(a) => match a.kind {
                StrikeKind::Air(step) => Motion::AirLight { step },
                StrikeKind::Launcher => Motion::Launcher,
                StrikeKind::Light(step) if a.unarmed => Motion::Melee { step },
                StrikeKind::Light(step) => Motion::Light { step },
                // These have states of their own.
                StrikeKind::Plunge
                | StrikeKind::Takedown(_)
                | StrikeKind::Leap
                | StrikeKind::Counter(_) => Motion::Plunge,
            },
            State::Plunge { .. } => Motion::Plunge,
            State::Guard { .. } => Motion::ParryStance,
            State::Deflect => Motion::ParryDeflect,
            State::Hurt => Motion::Hurt,
            State::Floored => Motion::Knockdown,
            State::Takedown(_) => Motion::Takedown,
            State::Fallen => Motion::Death,
            State::TakeSword => Motion::TakeSword,
            State::TakePistols => Motion::TakePistols,
            State::Leap(leap) => Motion::Leap { style: leap.style },
            State::Counter(c) => lead(c.duet),
            State::Hold(hold) => lead(hold.duet),
        }
    }

    /// Her half of a move for two.
    fn duet(&self) -> Option<DuetView> {
        let (id, partner, anchor, yaw, clock) = match self.state {
            State::Counter(c) => (c.duet, c.against.owner, c.anchor, c.yaw, c.clock),
            State::Hold(h) => (h.duet, h.foe, h.anchor, h.yaw, h.clock),
            _ => return None,
        };
        Some(DuetView {
            id,
            role: DuetRole::Lead,
            partner,
            anchor,
            yaw,
            clock,
        })
    }

    fn progress(&self) -> f32 {
        match self.state {
            State::Wake { .. } => (self.time / WAKE_TIME).min(1.0),
            State::Land { hard } => (self.time / if hard { 0.55 } else { 0.22 }).min(1.0),
            State::Roll { .. } => roll_progress(self.time),
            State::Dodge(_) => dodge_progress(self.time),
            State::Slide(_) => (self.time / metrics::SLIDE_TIME).min(1.0),
            State::Air(_) if self.backflipping() => (self.time / air::FLIP_TIME).min(1.0),
            State::Air(_) if self.motion == Motion::JumpStart => {
                (self.time / air::TAKE_OFF).min(1.0)
            }
            State::Vault(v) => (self.time / v.duration).min(1.0),
            State::WallRun(_) => (self.time / metrics::WALL_RUN_TIME).min(1.0),
            State::Climb(c) => (self.time / c.duration).min(1.0),
            State::Zip(z) => beam_progress(self.time, z.duration),
            State::Pull(p) => beam_progress(self.time, p.duration),
            State::Swim | State::Dive { .. } => self.stroke,
            State::Ground => self
                .drinking
                .map_or(0.0, |t| (t / tuning::DRINK_TIME).min(1.0)),
            State::Attack(a) => (self.time / a.cut.duration).min(1.0),
            State::Deflect => (self.time / tuning::DEFLECT_TIME).min(1.0),
            State::Hurt => (self.time / tuning::HURT_TIME).min(1.0),
            State::Floored => (self.time / tuning::FLOORED_TIME).min(1.0),
            State::Takedown(_) => (self.time / tuning::TAKEDOWN_TIME).min(1.0),
            State::TakeSword | State::TakePistols => (self.time / TAKE_SWORD_TIME).min(1.0),
            State::Leap(leap) => leap.progress(self.time),
            State::Counter(c) => (c.clock / duet(c.duet).length).min(1.0),
            State::Hold(h) => (h.clock / duet(h.duet).length).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    pub fn drawn_feet(&self) -> Vec3 {
        self.pos + self.visual_offset
    }

    pub fn rotation(&self) -> Quat {
        self.tilt * Quat::from_rotation_y(self.yaw)
    }

    /// What she slides along right now.
    pub fn rub(&self, physics: &Physics) -> Option<Rub> {
        let (what, key, pos, ground) = match self.state {
            State::Slide(_) => {
                let from = self.pos + Vec3::Y * 0.4;
                let floor = physics.ray(from, Vec3::NEG_Y, 0.9, group::OPAQUE)?;
                (Slider::Boots, 1, floor.point, floor)
            }
            State::WallRun(run) => {
                let from = self.pos + Vec3::Y * 1.25;
                let wall = physics.ray(from, -run.normal, 1.6, group::OPAQUE)?;
                (Slider::Hand, 2, wall.point, wall)
            }
            _ => return None,
        };
        Some(Rub {
            key,
            what,
            surface: if super::depth_at(pos) > 0.02 {
                SurfaceKind::Water
            } else {
                physics.surface(ground.collider, pos)
            },
            pos,
            velocity: self.vel,
            slip: 1.0,
        })
    }

    pub fn view(&self, camera_forward: Vec3) -> ActorView {
        let rotation = self.rotation();
        let up = rotation * Vec3::Y;
        let feet = self.drawn_feet();
        let head = feet + up * 1.55;
        let (hand_holds, reach) = match self.state {
            State::Hang(h) => (Some(h.ledge.hands()), None),
            // Hands leave the edge once the hips are over it.
            State::Climb(c) if self.time < c.duration * 0.7 => (Some(c.ledge.hands()), None),
            State::Vault(v) if (0.12..0.72).contains(&(self.time / v.duration)) => {
                (Some(v.hands), None)
            }
            State::TakePistols => (None, Some(slm_level::PISTOL_ALTAR + Vec3::Y * 0.15)),
            State::TakeSword => (None, Some(super::strike::altar_grip())),
            State::Swing(s) if s.wall.is_some() => (None, Some(s.anchor)),
            State::Swing(_) => (None, Some(feet + up * RAISED_HAND)),
            _ => (None, self.beam_target().map(|to| self.arm_towards(to))),
        };
        let body = BodyState {
            motion: self.motion,
            switch_attack: self.switch_attack,
            time: self.motion_time,
            progress: self.progress(),
            velocity: self.vel,
            grounded: self.grounded() || matches!(self.state, State::Wake { .. }),
            ground_normal: self.ground.map_or(Vec3::Y, |g| g.normal),
            aim: self.guns.aim(),
            recoil: self.guns.recoil(),
            reload: self.guns.reload(),
            look_at: self.gaze(head, camera_forward),
            reach,
            hand_holds,
            turn_rate: self.turn_rate,
            exertion: self.exertion,
            face: self.expression(),
            duet: self.duet(),
            ..BodyState::default()
        };
        ActorView {
            id: 0,
            kind: ActorKind::Silver,
            position: feet,
            rotation,
            body,
            loadout: slm_core::view::Loadout {
                unarmed: self.arms.fists
                    && !self.using_sword()
                    && (self.style == slm_core::view::CombatStyle::Unarmed
                        || matches!(
                            self.state,
                            State::Attack(_) | State::Leap(_) | State::Counter(_)
                        )),
                ..self.arms.view()
            },
            fx: Fx {
                wetness: self.wetness,
                hero: 1.0,
                ..Fx::default()
            },
        }
    }

    /// Where the beam ends while it is pulling on something or flying to it.
    fn beam_target(&self) -> Option<Vec3> {
        match self.grapple.beam {
            Beam::Flying { hook, .. } | Beam::Attached { hook } => Some(hook.position),
            Beam::Idle | Beam::Fading { .. } => None,
        }
    }

    /// Hand position with the arm stretched from the right shoulder towards `target`.
    fn arm_towards(&self, target: Vec3) -> Vec3 {
        let right = yaw_forward(self.yaw - std::f32::consts::FRAC_PI_2);
        let shoulder = self.drawn_feet() + Vec3::Y * (self.stance.height * 0.82) + right * 0.17;
        shoulder + (target - shoulder).normalize_or(self.facing()) * 0.58
    }

    fn gaze(&self, head: Vec3, camera_forward: Vec3) -> Option<Vec3> {
        if matches!(
            self.state,
            State::Wake { .. }
                | State::Roll { .. }
                | State::Climb(_)
                | State::Dodge(super::Dodge {
                    motion: Some(Motion::LandRoll),
                    ..
                })
        ) {
            return None;
        }
        let ahead = self.facing();
        // In a move of two her eyes are on him: the head is the first thing to come back.
        let him = match self.state {
            State::Leap(leap) => Some(leap.eyes_on()),
            State::Counter(c) => Some(self.pos + c.against.toward * 1.2),
            State::Hold(h) if h.over() => Some(self.pos + ahead * 6.0),
            State::Hold(_) => return None,
            _ => None,
        };
        if let Some(feet) = him {
            let point = feet.with_y(self.pos.y + 1.5);
            let toward = (point - head).normalize_or(ahead);
            return (toward.dot(ahead) > 0.1).then_some(point);
        }
        if let Some(point) = self.watched {
            let toward = (point - head).normalize_or(ahead);
            return (toward.dot(ahead) > -0.2).then_some(point);
        }
        // Something she can hook catches her eye, then whatever the player looks at.
        let hook = self.grapple.marker.map(|m| m.hook.position);
        let point = hook.unwrap_or(head + camera_forward * 12.0);
        let toward = (point - head).normalize_or(ahead);
        (toward.dot(ahead) > 0.1).then_some(point)
    }

    fn expression(&self) -> Expression {
        // Blinks at slightly irregular intervals.
        let phase = (self.clock + 0.9 * (self.clock * 0.37).sin()) % 3.7;
        let blink = if phase < 0.16 {
            1.0 - (phase / 0.08 - 1.0).abs()
        } else {
            0.0
        };
        let asleep = match self.state {
            State::Wake { awake: false } => 1.0,
            State::Wake { .. } => 1.0 - slm_core::math::smoothstep(0.5, 1.3, self.time),
            _ => 0.0,
        };
        let effort = !matches!(
            self.state,
            State::Wake { .. } | State::Ground | State::Crouch | State::Swim
        );
        Expression {
            blink: f32::max(blink, asleep),
            smile: 0.0,
            focus: if effort { 0.7 } else { self.exertion * 0.5 },
            pain: if matches!(self.state, State::Hurt | State::Floored | State::Fallen) {
                1.0
            } else if self.oxygen < 0.2 {
                1.0 - self.oxygen * 5.0
            } else {
                0.0
            },
            mouth_open: (self.exertion - 0.45).max(0.0) * 0.8,
        }
    }

    pub fn beam_view(&self) -> Option<BeamView> {
        match self.grapple.beam {
            Beam::Idle => None,
            Beam::Flying { hook, extension } => Some(BeamView {
                from: None,
                to: hook.position,
                extension,
                slack: 0.5 * (1.0 - extension),
            }),
            Beam::Attached { hook } => Some(BeamView {
                from: None,
                to: hook.position,
                extension: 1.0,
                slack: 0.0,
            }),
            Beam::Fading { tip, extension } => Some(BeamView {
                from: None,
                to: tip,
                extension: extension.max(0.0),
                slack: 1.0,
            }),
        }
    }

    pub fn camera_cue(&self, sprinting: bool) -> CameraCue {
        let travel = flat(self.vel);
        let speed = travel.length();
        let along = (speed > 1.5).then(|| travel / speed);
        let (pace, align) = match self.state {
            State::Crouch => (Pace::Low, along.map(|d| (d, 0.4))),
            State::Slide(s) => (Pace::Slide, Some((s.dir, 0.9))),
            State::Ground | State::Dodge(_) | State::Land { .. } | State::Roll { .. } => {
                let fast = sprinting || speed > metrics::RUN_SPEED + 1.2;
                let pace = if fast { Pace::Sprint } else { Pace::Calm };
                (pace, along.map(|d| (d, if fast { 1.0 } else { 0.55 })))
            }
            State::Air(_) => (Pace::Air, along.map(|d| (d, 0.6))),
            State::WallRun(w) => (Pace::Wall(w.side), Some((w.along, 1.2))),
            State::Hang(h) => (Pace::Ledge, Some((-h.ledge.normal, 0.4))),
            State::Climb(c) => (Pace::Ledge, Some((-c.ledge.normal, 0.6))),
            State::Swing(s) => (Pace::Swing, Some((s.heading, 1.3))),
            State::Zip(_) => (Pace::Zip, along.map(|d| (d, 1.3))),
            State::Swim => (Pace::Swim, along.map(|d| (d, 0.4))),
            State::Dive { .. } => (Pace::Dive, along.map(|d| (d, 0.5))),
            State::Wake { .. } | State::Vault(_) => (Pace::Calm, None),
            State::Pull(_) => (Pace::Calm, None),
            // The fight never turns the camera by itself.
            State::Attack(_) if !self.grounded() => (Pace::Air, None),
            State::Plunge { landed: false } => (Pace::Air, None),
            // The way through the air is short: the view stays where it is.
            State::Leap(_) | State::Counter(_) | State::Hold(_) => (Pace::Calm, None),
            State::Attack(_)
            | State::Plunge { .. }
            | State::Guard { .. }
            | State::Deflect
            | State::Hurt
            | State::Floored
            | State::Takedown(_)
            | State::Fallen
            | State::TakeSword
            | State::TakePistols => (Pace::Calm, None),
        };
        CameraCue {
            feet: self.drawn_feet(),
            velocity: self.vel,
            facing: self.yaw,
            pace,
            align,
        }
    }
}
