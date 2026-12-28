//! Echoes: aether memories of the Silver Valkyries that show a move instead of explaining it.
//!
//! A running echo is a second [`Player`] steered by a short script, so what it performs is the very
//! move Silver can do, with the same speeds, reach and [`Motion`]s. Moves that would change the
//! level or need an opponent are posed instead.

use glam::{Quat, Vec2, Vec3};
use slm_core::input::{Buttons, InputFrame};
use slm_core::math::{damp_angle, flat, smoothstep, yaw_forward, yaw_of};
use slm_core::view::{ActorKind, ActorView, BeamView, BodyState, Fx, Loadout, Motion};
use slm_level::{
    Lesson,
    causeway::{LANDING, LEDGE, TAKEOFF},
    metrics,
};

use crate::input::Controls;
use crate::player::{Ctx, Player, State, ViewDir};
use crate::sim::Sim;

use super::lessons::Topic;

/// Seconds an echo takes to gather and to fall apart.
const GATHER: f32 = 0.35;
const FADE: f32 = 0.7;
/// Dissolves faster when Silver has understood.
const FULFIL: f32 = 0.45;
/// A performance that takes longer than this went wrong; the echo fades away.
const PATIENCE: f32 = 12.0;
/// Ids of echoes, far from those of Silver and the enemies.
const FIRST_ID: u32 = 0x4000_0000;

#[derive(Clone, Copy)]
enum Until {
    PastZ(f32),
    /// Standing on something beyond this `z`.
    Landed(f32),
    Motion(fn(&State) -> bool),
    Time(f32),
}

/// One instruction of a script.
#[derive(Clone, Copy)]
struct Act {
    toward: Vec3,
    hold: Buttons,
    look: Option<Vec3>,
    until: Until,
}

fn go(toward: [f32; 3], until: Until) -> Act {
    Act {
        toward: toward.into(),
        hold: Buttons::empty(),
        look: None,
        until,
    }
}

impl Act {
    fn hold(self, hold: Buttons) -> Self {
        Self { hold, ..self }
    }

    fn look(self, at: Vec3) -> Self {
        Self {
            look: Some(at),
            ..self
        }
    }
}

/// What the echo of `lesson` does, from where it appears to where it waits.
fn script(lesson: Lesson) -> Option<(Vec3, Vec<Act>)> {
    use Until::*;
    let jump = Buttons::JUMP;
    let from = |lesson| {
        let site = slm_level::layout()
            .lessons
            .iter()
            .find(|s| s.lesson == lesson);
        site.expect("traversal lessons have a site").from
    };
    let running = |s: &State| matches!(s, State::WallRun(_));
    let acts = match lesson {
        Lesson::Move => {
            let start = Vec3::new(1.7, 0.0, 100.6);
            return Some((start, vec![go([0.4, 0.0, 86.0], PastZ(89.0))]));
        }
        Lesson::Stealth => {
            // Along the western grass, out of sight of the patrol.
            let spot = |x, z| slm_level::terrain::point(x, z);
            let acts = vec![
                go(spot(-14.0, -148.0).to_array(), PastZ(-146.5)).hold(Buttons::CROUCH),
                go(spot(-15.0, -154.0).to_array(), PastZ(-151.5)).hold(Buttons::CROUCH),
            ];
            return Some((spot(-10.5, -143.6), acts));
        }
        Lesson::Vault => vec![go([-1.8, 0.0, -20.0], PastZ(-17.3))],
        Lesson::Jump => vec![
            go([1.4, 0.0, -42.0], PastZ(-33.3)),
            go([1.4, 0.0, -42.0], Landed(-37.4)).hold(jump),
            go([1.4, -0.3, -42.0], PastZ(-38.6)),
        ],
        Lesson::Slide => vec![
            go([1.2, -0.3, -46.0], PastZ(-38.0)),
            go([1.2, -0.3, -46.0], PastZ(-43.4)).hold(Buttons::CROUCH),
            go([1.2, -0.3, -46.0], PastZ(-44.4)),
        ],
        Lesson::WallRun => vec![
            go([1.9, -0.3, TAKEOFF - 1.0], PastZ(TAKEOFF + 0.8)),
            go([2.0, -0.3, LANDING - 0.6], Motion(running)).hold(jump),
            go([1.6, -0.3, LEDGE + 2.0], Landed(LANDING)),
            go([0.6, -0.3, LEDGE + 2.0], PastZ(LANDING - 2.1)),
        ],
        Lesson::Climb => vec![
            go([1.4, -0.3, LEDGE - 1.0], PastZ(LEDGE + 1.7)),
            go([1.4, 2.9, LEDGE - 4.0], Landed(LEDGE - 0.2)).hold(jump),
            go([1.4, 2.9, LEDGE - 4.0], PastZ(LEDGE - 1.8)),
        ],
        Lesson::Swing => {
            let ring = slm_level::layout().grapples[0].position;
            vec![
                go([0.4, 2.9, -84.0], PastZ(-79.3)),
                go([0.0, 2.9, -94.0], Time(0.25)).hold(jump),
                go([0.0, 2.1, -112.0], Motion(|s| matches!(s, State::Swing(_))))
                    .hold(Buttons::GRAPPLE)
                    .look(ring),
                // Lets go early: a short, flat arc that lands where Silver can see it.
                go([0.0, 2.1, -112.0], PastZ(-100.5))
                    .hold(Buttons::GRAPPLE)
                    .look(ring),
                go([0.0, 2.1, -130.0], Landed(-105.5)),
                go([0.0, 2.1, -130.0], PastZ(-109.0)),
            ]
        }
        _ => return None,
    };
    Some((from(lesson), acts))
}

/// Fixed figures, for moves that cannot be performed for real.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    /// Pulls the counterweight ring.
    Pull,
    /// Stands guard beside Silver; [`Echo::strike_in`] tells it when to raise the blade.
    Guard,
    /// Part of the story: looks at a point.
    Wait(Vec3),
    /// Part of the story: talks to whoever stands in front of it.
    Talk,
}

enum Body {
    Runner {
        player: Box<Player>,
        controls: Box<Controls>,
        acts: Vec<Act>,
        act: usize,
        act_time: f32,
    },
    Statue {
        pose: Pose,
        motion: Motion,
        motion_time: f32,
        velocity: Vec3,
        /// Seconds until the blow the echo has to catch, if there is one.
        strike: Option<f32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Performing,
    /// Done since that age; looks back at Silver.
    Waiting(f32),
    /// Falling apart since that age, over so many seconds.
    Fading(f32, f32),
}

pub struct Echo {
    id: u32,
    /// What it is teaching, if anything.
    pub topic: Option<Topic>,
    body: Body,
    phase: Phase,
    age: f32,
    position: Vec3,
    yaw: f32,
}

impl Echo {
    /// Performs `lesson` once. `number` keeps successive echoes apart.
    pub fn perform(lesson: Lesson, number: u32) -> Option<Self> {
        let (start, acts) = script(lesson)?;
        let yaw = yaw_of(acts[0].toward - start);
        let mut player = Box::new(Player::asleep(start, yaw));
        player.place(start, yaw);
        // She arrives already running, or sprinting where there is no room to gather speed.
        player.vel = yaw_forward(yaw)
            * match lesson {
                Lesson::Slide => metrics::SPRINT_SPEED * 0.85,
                _ => metrics::RUN_SPEED,
            };
        Some(Self {
            id: FIRST_ID + number,
            topic: Some(lesson.into()),
            body: Body::Runner {
                player,
                controls: Box::new(Controls::new(Default::default())),
                acts,
                act: 0,
                act_time: 0.0,
            },
            phase: Phase::Performing,
            age: 0.0,
            position: start,
            yaw,
        })
    }

    pub fn pose(pose: Pose, topic: Option<Topic>, position: Vec3, yaw: f32, number: u32) -> Self {
        Self {
            id: FIRST_ID + number,
            topic,
            body: Body::Statue {
                pose,
                motion: Motion::Ground,
                motion_time: 0.0,
                velocity: Vec3::ZERO,
                strike: None,
            },
            phase: Phase::Performing,
            age: 0.0,
            position,
            yaw,
        }
    }

    pub fn position(&self) -> Vec3 {
        self.position
    }

    pub fn age(&self) -> f32 {
        self.age
    }

    /// The performance is over and only the figure remains.
    pub fn is_waiting(&self) -> bool {
        matches!(self.phase, Phase::Waiting(_))
    }

    /// Seconds since the performance ended.
    pub fn waited(&self) -> f32 {
        match self.phase {
            Phase::Waiting(since) => self.age - since,
            _ => 0.0,
        }
    }

    pub fn is_fading(&self) -> bool {
        matches!(self.phase, Phase::Fading(..))
    }

    pub fn is_gone(&self) -> bool {
        matches!(self.phase, Phase::Fading(since, length) if self.age - since >= length)
    }

    pub fn fade(&mut self) {
        if !self.is_fading() {
            self.phase = Phase::Fading(self.age, FADE);
        }
    }

    /// Silver did it herself: the echo lets go at once.
    pub fn fulfil(&mut self) {
        if !self.is_fading() {
            self.phase = Phase::Fading(self.age, FULFIL);
        }
    }

    /// Seconds until the next blow lands, for a guarding echo.
    pub fn strike_in(&mut self, seconds: Option<f32>) {
        if let Body::Statue { strike, .. } = &mut self.body {
            *strike = seconds;
        }
    }

    /// Walks a posed echo to where the scene needs it.
    pub fn stand_at(&mut self, position: Vec3, yaw: f32, dt: f32) {
        let before = self.position;
        self.position = slm_core::math::damp_vec3(before, position, 5.0, dt);
        if let Body::Statue { velocity, .. } = &mut self.body {
            *velocity = (self.position - before) / dt;
        }
        self.yaw = damp_angle(self.yaw, yaw, 8.0, dt);
    }

    pub fn step(&mut self, sim: &mut Sim, dt: f32) {
        self.age += dt;
        let silver = sim.player.pos;
        match &mut self.body {
            Body::Runner {
                player,
                controls,
                acts,
                act,
                act_time,
            } => {
                *act_time += dt;
                while acts.get(*act).is_some_and(|a| a.over(player, *act_time)) {
                    *act += 1;
                    *act_time = 0.0;
                }
                let (input, view) = match acts.get(*act) {
                    Some(now) => now.input(player.pos),
                    None => {
                        if self.phase == Phase::Performing {
                            self.phase = Phase::Waiting(self.age);
                        }
                        player.yaw = damp_angle(player.yaw, yaw_of(silver - player.pos), 5.0, dt);
                        (InputFrame::default(), looking(player.pos, player.facing()))
                    }
                };
                controls.frame(&input);
                controls.step(view.yaw, dt);
                let hooks: Vec<_> = sim.level.hooks().collect();
                // A memory makes no noise.
                let mut unheard = Vec::new();
                player.step(&mut Ctx {
                    dt,
                    controls,
                    physics: &sim.physics,
                    level: &mut sim.level,
                    events: &mut unheard,
                    hooks: &hooks,
                    foes: &[],
                    acts: &mut Default::default(),
                    view,
                });
                self.position = player.pos;
                self.yaw = player.yaw;
                if self.phase == Phase::Performing && self.age > PATIENCE {
                    self.fade();
                }
            }
            Body::Statue {
                pose,
                motion,
                motion_time,
                strike,
                ..
            } => {
                if *pose == Pose::Pull && self.phase == Phase::Performing && self.age > PULLED {
                    self.phase = Phase::Waiting(self.age);
                }
                let next = match pose {
                    Pose::Wait(_) => Motion::Ground,
                    Pose::Talk => Motion::Talk,
                    Pose::Pull if pull_time(self.age).is_some() => Motion::Pull,
                    Pose::Pull => Motion::Ground,
                    Pose::Guard => match *strike {
                        // The blade meets the blow in the same instant it lands. Nobody announces a
                        // blow any more once it has landed, so this is the last step before.
                        Some(t) if t <= dt * 1.5 => Motion::ParryDeflect,
                        Some(t) if t < 0.32 => Motion::ParryStance,
                        _ if *motion == Motion::ParryDeflect && *motion_time < 0.55 => *motion,
                        _ => Motion::Ground,
                    },
                };
                if next == *motion {
                    *motion_time += dt;
                } else {
                    (*motion, *motion_time) = (next, 0.0);
                }
            }
        }
    }

    pub fn view(&self, silver: Vec3) -> ActorView {
        let head = silver + Vec3::Y * 1.5;
        let mut view = match &self.body {
            Body::Runner { player, .. } => {
                let mut view = player.view(player.facing());
                if self.phase != Phase::Performing {
                    view.body.look_at = Some(head);
                }
                view
            }
            Body::Statue {
                pose,
                motion,
                motion_time,
                velocity,
                ..
            } => {
                let armed = *pose == Pose::Guard;
                let body = BodyState {
                    motion: *motion,
                    time: *motion_time,
                    velocity: *velocity,
                    progress: match motion {
                        Motion::Pull => pull_time(self.age).unwrap_or(0.0),
                        Motion::ParryDeflect => (motion_time / 0.55).min(1.0),
                        _ => 0.0,
                    },
                    reach: (*motion == Motion::Pull).then(|| self.hand(gate_ring())),
                    look_at: match pose {
                        Pose::Wait(point) => Some(*point),
                        Pose::Talk if self.phase != Phase::Performing => Some(head),
                        _ => None,
                    },
                    ..BodyState::default()
                };
                ActorView {
                    id: self.id,
                    kind: ActorKind::Echo,
                    position: self.position,
                    rotation: Quat::from_rotation_y(self.yaw),
                    body,
                    loadout: Loadout {
                        has_sword: armed,
                        sword_out: if armed { 1.0 } else { 0.0 },
                        ..Loadout::default()
                    },
                    fx: Fx::default(),
                }
            }
        };
        view.id = self.id;
        view.kind = ActorKind::Echo;
        view.fx = Fx {
            ghost: 1.0,
            dissolve: self.dissolve(),
            ..Fx::default()
        };
        view
    }

    fn dissolve(&self) -> f32 {
        let gathering = 1.0 - smoothstep(0.0, GATHER, self.age);
        match self.phase {
            Phase::Fading(since, length) => {
                smoothstep(0.0, length, self.age - since).max(gathering)
            }
            _ => gathering,
        }
    }

    /// Right hand with the arm stretched towards `target`.
    fn hand(&self, target: Vec3) -> Vec3 {
        let right = yaw_forward(self.yaw - std::f32::consts::FRAC_PI_2);
        let shoulder = self.position + Vec3::Y * (metrics::PLAYER_HEIGHT * 0.82) + right * 0.17;
        shoulder + (target - shoulder).normalize_or(yaw_forward(self.yaw)) * 0.58
    }

    pub fn beam(&self) -> Option<BeamView> {
        if self.is_fading() {
            return None;
        }
        match &self.body {
            Body::Runner { player, .. } => player.beam_view().map(|beam| BeamView {
                from: player.view(player.facing()).body.reach,
                ..beam
            }),
            Body::Statue { motion, .. } if *motion == Motion::Pull => {
                let ring = gate_ring();
                Some(BeamView {
                    from: Some(self.hand(ring)),
                    to: ring,
                    extension: (pull_time(self.age)? * 6.0).min(1.0),
                    slack: 0.0,
                })
            }
            Body::Statue { .. } => None,
        }
    }
}

/// Age at which a pulling echo has shown everything.
const PULLED: f32 = 2.4;

/// Progress of the pull while the echo is at it.
fn pull_time(age: f32) -> Option<f32> {
    let t = (age - 0.7) / 1.5;
    (0.0..1.0).contains(&t).then_some(t)
}

fn gate_ring() -> Vec3 {
    slm_level::layout().gate_ring
}

fn looking(feet: Vec3, forward: Vec3) -> ViewDir {
    ViewDir {
        eye: feet + Vec3::Y * 1.6 - forward * 2.5,
        forward,
        yaw: yaw_of(forward),
        pitch: forward.y.asin(),
    }
}

impl Act {
    fn over(&self, player: &Player, time: f32) -> bool {
        match self.until {
            Until::PastZ(z) => player.pos.z < z,
            Until::Landed(z) => player.pos.z < z && player.grounded(),
            Until::Motion(test) => test(&player.state),
            Until::Time(seconds) => time >= seconds,
        }
    }

    fn input(&self, feet: Vec3) -> (InputFrame, ViewDir) {
        let toward = flat(self.toward - feet).normalize_or(Vec3::NEG_Z);
        let eye = feet + Vec3::Y * 1.6;
        let forward = self
            .look
            .map_or(toward, |at| (at - eye).normalize_or(toward));
        let view = looking(feet, forward);
        let turn = yaw_of(toward) - view.yaw;
        let input = InputFrame {
            move_axis: Vec2::new(-turn.sin(), turn.cos()),
            held: self.hold,
            ..InputFrame::default()
        };
        (input, view)
    }
}

/// Where a companion echo stands: to the right of Silver, half a step behind, seen from her
/// towards `opponent`.
pub fn beside(silver: Vec3, opponent: Vec3) -> Vec3 {
    let ahead = flat(opponent - silver).normalize_or(Vec3::NEG_Z);
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    silver + right * 1.5 - ahead * 0.35
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STEP;

    /// Every scripted move is performed for real and ends where the level says it does.
    #[test]
    fn echoes_complete_their_moves() {
        type Performs = fn(Motion) -> bool;
        let expected: [(Lesson, Performs); 8] = [
            (Lesson::Move, |m| m == Motion::Ground),
            (Lesson::Vault, |m| m == Motion::Vault),
            (Lesson::Jump, |m| m == Motion::JumpStart),
            (Lesson::Slide, |m| m == Motion::Slide),
            (Lesson::WallRun, |m| matches!(m, Motion::WallRun { .. })),
            (Lesson::Climb, |m| m == Motion::LedgeClimb),
            (Lesson::Swing, |m| m == Motion::Swing),
            (Lesson::Stealth, |m| m == Motion::Crouch),
        ];
        let mut sim = Sim::new(Default::default(), Default::default());
        for (lesson, test) in expected {
            let mut echo = Echo::perform(lesson, 0).unwrap();
            let mut seen = false;
            while !echo.is_waiting() {
                echo.step(&mut sim, STEP);
                seen |= test(echo.view(Vec3::ZERO).body.motion);
                assert!(
                    !echo.is_fading(),
                    "{lesson:?} got lost at {:.2}",
                    echo.position()
                );
            }
            // Comes to a stop.
            for _ in 0..90 {
                echo.step(&mut sim, STEP);
            }
            println!(
                "{lesson:?}: {:.2} s, waits at {:.2}",
                echo.age(),
                echo.position()
            );
            assert!(seen, "{lesson:?} was not shown");
            assert!(echo.age() < 8.0);
            if let Some(site) = slm_level::layout()
                .lessons
                .iter()
                .find(|s| s.lesson == lesson)
            {
                // A swing ends wherever its momentum takes it.
                let slack = if lesson == Lesson::Swing { 9.0 } else { 2.5 };
                assert!(
                    flat(echo.position() - site.to).length() < slack,
                    "{lesson:?}"
                );
                assert!(echo.position().z < site.done_z);
            }
        }
    }
}
