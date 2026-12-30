//! Plays a drill of the arena for the videos, with inputs only.
//!
//! Shows what somebody who knows the moves would do: one move leads to the next, blows are answered
//! late enough to be perfect, and the camera is mostly left to look after itself.

use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3};
use slm_core::input::{Buttons, InputDevice, InputFrame};
use slm_core::math::{Rng, approach, damp_vec3, flat, wrap_angle, yaw_of};
use slm_core::view::{ActorId, CombatStyle};

use super::{Detour, Taps};
use crate::Game;
use crate::enemies::{Act, Encounter, Enemy};
use crate::level::{Crate, Place};
use crate::scenario::Drill;
use crate::sim::Sim;

/// Raises the guard this long before contact, give or take.
const ANSWER: f32 = 0.13;
/// Stops cutting when a blow is this close.
const WATCH: f32 = 0.7;
/// A cut that starts here reaches him without a leap.
const NEAR: f32 = 2.2;
/// Leaps begin a little further than cuts end, and go this far.
const LEAP: [f32; 2] = [2.6, 6.6];
const GRAB: f32 = 2.0;
/// She waits this long with her back open before she goes to them.
const PATIENCE: f32 = 0.45;
/// The beam needs some room.
const BEAM: [f32; 2] = [4.0, 9.0];
/// Seconds she stands still after the last enemy, to see how the move ends.
const REST: f32 = 6.0;

/// A throw between the press and the release: the stick shows where he has to go.
#[derive(Clone, Copy, Debug)]
struct Aim {
    at: Vec3,
    left: f32,
}

pub struct Showcase {
    pub drill: Drill,
    encounter: Encounter,
    center: Vec3,
    rng: Rng,
    taps: Taps,
    detour: Detour,
    held: Buttons,
    /// Where the thumb pushes, in the world. It moves fast but it does not jump.
    stick: Vec3,
    /// Turn of the right thumb, in radians per second.
    turn: f32,
    /// Seconds until the next idea.
    rest: f32,
    /// Seconds until the next throw, and until the next beam.
    grab: f32,
    beam: f32,
    aim: Option<Aim>,
    /// Whom she visited last, so that she goes on to somebody else.
    last: Option<ActorId>,
    /// Plain cuts left before she goes on.
    cuts: u32,
    /// The blow already answered, and the error of this answer in seconds.
    answered: Option<ActorId>,
    late: f32,
    /// Seconds in which whoever struck in vain is worth a cut.
    chance: f32,
    /// Seconds in which nobody has dared to strike at her open back.
    wait: f32,
    /// Seconds with nobody left.
    quiet: f32,
    side: f32,
    turn_side: f32,
}

/// What the hands do in this frame.
#[derive(Default)]
struct Hands {
    go: Vec3,
    /// Point the camera should turn to, if it does not by itself.
    look: Option<Vec3>,
    /// The thumb jumps there at once: a flick that means somebody.
    flick: bool,
}

impl Showcase {
    pub(super) fn mill(seed:u64)->Self {
        Self { encounter: Encounter::Mill, center: slm_level::aurelia::MILL, ..Self::new(Drill::Waves,seed) }
    }

    pub(super) fn quarry(seed: u64) -> Self {
        Self {
            encounter: Encounter::Quarry,
            center: slm_level::road::YARD,
            ..Self::new(Drill::Waves, seed)
        }
    }

    pub(super) fn relief(seed: u64) -> Self {
        Self {
            encounter: Encounter::Relief,
            center: super::fight::meeting(Encounter::Relief),
            ..Self::new(Drill::Waves, seed)
        }
    }

    pub fn new(drill: Drill, seed: u64) -> Self {
        Self {
            drill,
            encounter: Encounter::Arena,
            center: slm_level::layout().arena_center,
            rng: Rng::new(seed ^ 0x51),
            taps: Taps::default(),
            detour: Detour::default(),
            held: Buttons::empty(),
            stick: Vec3::ZERO,
            turn: 0.0,
            rest: 0.8,
            grab: 0.0,
            beam: 2.0,
            aim: None,
            last: None,
            cuts: 1,
            answered: None,
            late: 0.0,
            chance: 0.0,
            wait: 0.0,
            quiet: 0.0,
            side: 1.0,
            turn_side: 0.0,
        }
    }

    /// Input for the next frame of `dt` seconds.
    pub fn input(&mut self, game: &Game, dt: f32) -> InputFrame {
        let sim = game.sim();
        for clock in [
            &mut self.rest,
            &mut self.grab,
            &mut self.beam,
            &mut self.turn_side,
            &mut self.chance,
        ] {
            *clock = (*clock - dt).max(0.0);
        }
        if self.turn_side <= 0.0 {
            self.side = -self.side;
            self.turn_side = self.rng.range(1.8, 3.6);
        }
        let hands = self.think(sim, dt);
        let go = self.detour.steer(game, hands.go, dt);
        self.stick = if hands.flick {
            go
        } else {
            damp_vec3(self.stick, go, 16.0, dt)
        };
        let view = game.view();
        let camera = view.camera.rotation * Vec3::NEG_Z;
        let yaw = yaw_of(camera);
        let angle = yaw_of(self.stick) - yaw;
        let tilt = self.stick.length().min(1.0);
        let move_axis = if tilt > 0.04 {
            Vec2::new(-angle.sin(), angle.cos()) * tilt
        } else {
            Vec2::ZERO
        };
        let look = Vec2::new(self.look(view.camera.position, yaw, hands.look, dt), 0.0);
        // These are hand-to-hand drills. Put away whatever the previous fight left out.
        let holster = match sim.player.style {
            CombatStyle::Sword => Buttons::SWORD,
            CombatStyle::Pistols => Buttons::PISTOLS,
            CombatStyle::Unarmed => Buttons::empty(),
        };
        let held = self.taps.step(dt) | holster;
        let input = InputFrame {
            move_axis,
            look,
            device: InputDevice::XboxPad,
            held,
            pressed: held - self.held,
            released: self.held - held,
        };
        self.held = held;
        input
    }

    /// Everybody is down and she has had time to breathe.
    pub fn done(&self) -> bool {
        self.quiet > REST
    }

    fn think(&mut self, sim: &Sim, dt: f32) -> Hands {
        let mut hands = Hands::default();
        let feet = sim.player.pos;
        let foes: Vec<&Enemy> = sim
            .enemies
            .of(self.encounter)
            .filter(|e| e.alive() && e.alert)
            .collect();
        let over = sim.enemies.alive(self.encounter) == 0;
        self.quiet = if over { self.quiet + dt } else { 0.0 };
        if foes.is_empty() {
            self.aim = None;
            return hands;
        }
        if let Some(aim) = &mut self.aim {
            aim.left -= dt;
            if aim.left > 0.0 {
                hands.go = flat(aim.at - feet).normalize_or_zero();
                hands.flick = true;
                return hands;
            }
            self.aim = None;
        }

        let blow = blow(&foes, feet);
        match blow {
            Some((foe, left, unblockable)) => {
                if self.answered != Some(foe.id) {
                    if left < ANSWER + self.late {
                        self.answered = Some(foe.id);
                        self.late = self.rng.range(-0.03, 0.05);
                        // The stick rests: raising her guard is enough, wherever it comes from.
                        if unblockable {
                            hands.go = across(foe.pos - feet) * self.side;
                            hands.flick = true;
                            self.taps.tap(Buttons::DODGE);
                        } else {
                            self.taps.tap(Buttons::PARRY);
                        }
                        self.rest = 0.28;
                        self.cuts = 1;
                        self.chance = 1.6;
                        return hands;
                    }
                    if left < WATCH {
                        // Strolls away from him as if she had not noticed: he strikes at her back.
                        if matches!(self.drill, Drill::Counter | Drill::Waves) {
                            hands.go = flat(feet - foe.pos).normalize_or_zero() * 0.2;
                        }
                        return hands;
                    }
                }
            }
            None => self.answered = None,
        }

        let hurt = sim.player.health < 0.45 && sim.player.vials > 0;
        if hurt && blow.is_none_or(|(_, left, _)| left > 1.0) {
            self.taps.tap(Buttons::HEAL);
        }
        match self.drill {
            Drill::Leap => self.dance(&foes, feet, &mut hands),
            Drill::Counter => self.bait(&foes, feet, &mut hands, dt),
            Drill::Throw => {
                if !self.wrestle(sim, &foes, feet, &mut hands) {
                    self.approach(&foes, feet, 0.8, &mut hands);
                }
            }
            Drill::Waves => {
                let crowded = foes.len() > 1;
                if !(crowded && self.wrestle(sim, &foes, feet, &mut hands)) {
                    self.dance(&foes, feet, &mut hands);
                }
            }
        }
        hands
    }

    /// From one to the next: a leap, a cut or two, and away again.
    fn dance(&mut self, foes: &[&Enemy], feet: Vec3, hands: &mut Hands) {
        let close = nearest(foes, feet, standing);
        if let Some((foe, gap)) = close
            && gap < NEAR
            && self.cuts > 0
        {
            hands.go = flat(foe.pos - feet).normalize_or_zero() * 0.6;
            hands.flick = true;
            if self.rest <= 0.0 && self.taps.tap(Buttons::LIGHT) {
                self.cuts -= 1;
                self.last = Some(foe.id);
                self.rest = self.rng.range(0.24, 0.30);
            }
            return;
        }
        let next = foes
            .iter()
            .filter(|e| standing(e) && Some(e.id) != self.last)
            .map(|e| (e, flat(e.pos - feet).length()))
            .filter(|(_, gap)| (LEAP[0]..LEAP[1]).contains(gap))
            // The first in her way, or she would run into him.
            .filter(|(e, gap)| {
                foes.iter().all(|o| {
                    let to = flat(o.pos - feet);
                    let dir = flat(e.pos - feet) / *gap;
                    let along = to.dot(dir);
                    o.id == e.id || along < 0.3 || along > *gap || (to - dir * along).length() > 0.9
                })
            })
            // A long way makes the best picture, but not into a corner.
            .max_by(|a, b| {
                let worth =
                    |(e, gap): &(&&Enemy, f32)| gap - 0.7 * flat(e.pos - self.center).length();
                worth(a).total_cmp(&worth(b))
            });
        if let Some((foe, _)) = next {
            hands.go = flat(foe.pos - feet).normalize_or_zero();
            hands.look = Some(foe.center());
            hands.flick = true;
            if self.rest <= 0.0 && self.taps.tap(Buttons::LIGHT) {
                self.last = Some(foe.id);
                self.cuts = if self.rng.unit() < 0.45 { 2 } else { 1 };
                self.rest = self.rng.range(0.52, 0.62);
            }
            return;
        }
        if self.cuts == 0 {
            self.cuts = 1;
        }
        self.approach(foes, feet, 0.9, hands);
        if self.rest <= 0.0
            && let Some((foe, gap)) = close
            && gap < NEAR
        {
            self.last = Some(foe.id);
        }
    }

    /// Stands in the middle with her back open, and only cuts when nobody is about to strike.
    fn bait(&mut self, foes: &[&Enemy], feet: Vec3, hands: &mut Hands, dt: f32) {
        let Some((foe, gap)) = nearest(foes, feet, standing) else {
            return;
        };
        // Right after an answer he is open: one or two cuts, then she waits again.
        if self.cuts > 0 && gap < NEAR + 0.4 && self.chance > 0.0 {
            hands.go = flat(foe.pos - feet).normalize_or_zero() * 0.6;
            hands.flick = true;
            if self.rest <= 0.0 && self.taps.tap(Buttons::LIGHT) {
                self.cuts -= 1;
                self.rest = 0.28;
            }
            return;
        }
        let middle = foes.iter().map(|e| e.pos).sum::<Vec3>() / foes.len() as f32;
        let to = flat(middle - feet);
        hands.go = if to.length() > 1.2 {
            to.normalize() * 0.5
        } else {
            Vec3::ZERO
        };
        hands.look = Some(foe.center());
        // Not for ever: whoever does not dare gets a visit.
        if self.rest <= 0.0 && !foes.iter().any(|e| e.is_attacking()) {
            self.wait += dt;
            if self.wait > PATIENCE {
                self.dance(foes, feet, hands);
            }
        } else {
            self.wait = 0.0;
        }
    }

    /// Seizes whoever is close, or brings somebody with the beam, and sends him to somebody else.
    fn wrestle(&mut self, sim: &Sim, foes: &[&Enemy], feet: Vec3, hands: &mut Hands) -> bool {
        if self.rest > 0.0 || self.grab > 0.0 {
            return false;
        }
        let Some((foe, gap)) = nearest(foes, feet, |e| standing(e) && !e.is_attacking()) else {
            return false;
        };
        let to = flat(foe.pos - feet).normalize_or_zero();
        if gap < GRAB {
            hands.go = to;
            hands.flick = true;
            if self.taps.press(Buttons::GRAPPLE, 0.12) {
                let at = goal(sim, foes, foe, feet).unwrap_or(feet - to * 6.0);
                self.aim = Some(Aim { at, left: 0.75 });
                self.grab = if self.drill == Drill::Throw {
                    1.3
                } else {
                    self.rng.range(4.0, 7.0)
                };
                self.rest = 0.9;
                self.cuts = 1;
            }
            return true;
        }
        let marked = sim.player.grapple.marker.is_some_and(|m| {
            m.ready >= 1.0 && m.hook.target == crate::grapple::Target::Foe(foe.id)
        });
        if self.beam <= 0.0 && marked && (BEAM[0]..BEAM[1]).contains(&gap) {
            // Kept down, he arrives in her hands.
            if self.taps.press(Buttons::GRAPPLE, 0.95) {
                let at = goal(sim, foes, foe, feet).unwrap_or(feet - to * 6.0);
                self.aim = Some(Aim { at, left: 1.5 });
                self.beam = self.rng.range(3.5, 6.0);
                self.grab = 1.9;
                self.rest = 1.5;
            }
            return true;
        }
        if self.drill == Drill::Throw && flat(feet - self.center).length() < 7.5 {
            hands.go = to * if gap > 3.5 { 1.0 } else { 0.6 };
            hands.look = Some(foe.center());
            return true;
        }
        false
    }

    fn approach(&self, foes: &[&Enemy], feet: Vec3, pace: f32, hands: &mut Hands) {
        let Some((foe, gap)) = nearest(foes, feet, |e| !matches!(e.act, Act::Thrown { .. })) else {
            return;
        };
        let to = flat(foe.pos - feet).normalize_or_zero();
        hands.look = Some(foe.center());
        // Room behind her is what the camera needs: she waits for them away from the walls.
        let home = flat(self.center - feet);
        hands.go = if home.length() > 7.5 {
            home.normalize() * pace
        } else if gap > NEAR {
            (to + across(to) * self.side * 0.35).normalize_or_zero() * pace
        } else {
            across(to) * self.side * 0.35
        };
    }

    /// Helps the camera only when the enemy she goes for is far outside the picture.
    fn look(&mut self, eye: Vec3, yaw: f32, at: Option<Vec3>, dt: f32) -> f32 {
        const SLACK: f32 = 0.75;
        let off = at.map_or(0.0, |at| wrap_angle(yaw_of(flat(at - eye)) - yaw));
        let wanted = if off.abs() > SLACK {
            -(off - off.signum() * SLACK * 0.6) * 2.2
        } else {
            0.0
        };
        self.turn = approach(self.turn, wanted.clamp(-1.9, 1.9), 7.0 * dt);
        self.turn * dt
    }
}

/// On his feet and within reach of any move.
fn standing(e: &Enemy) -> bool {
    !matches!(
        e.act,
        Act::Juggled
            | Act::Floored { .. }
            | Act::Hauled { .. }
            | Act::Held { .. }
            | Act::Thrown { .. }
    )
}

fn across(dir: Vec3) -> Vec3 {
    let dir = flat(dir).normalize_or(Vec3::NEG_Z);
    glam::Quat::from_rotation_y(FRAC_PI_2) * dir
}

fn nearest<'a>(
    foes: &[&'a Enemy],
    feet: Vec3,
    fits: impl Fn(&Enemy) -> bool,
) -> Option<(&'a Enemy, f32)> {
    foes.iter()
        .filter(|e| fits(e))
        .map(|e| (*e, flat(e.pos - feet).length()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Next blow that will reach her: `(who, seconds, unblockable)`.
fn blow<'a>(foes: &[&'a Enemy], feet: Vec3) -> Option<(&'a Enemy, f32, bool)> {
    foes.iter()
        .filter_map(|e| {
            let near = flat(e.pos - feet).length() < e.blow_range()? + 0.2;
            let (left, unblockable) = e.blow_in().filter(|_| near)?;
            Some((*e, left, unblockable))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Where a throw looks best: into somebody else, into a crate, or against the wall.
fn goal(sim: &Sim, foes: &[&Enemy], thrown: &Enemy, feet: Vec3) -> Option<Vec3> {
    let far = |at: Vec3| flat(at - feet).length();
    let others = foes
        .iter()
        .filter(|e| e.id != thrown.id && standing(e))
        .map(|e| e.pos)
        .filter(|at| (2.5..7.0).contains(&far(*at)));
    let crates = &mut sim.world.query::<(&Place, &Crate)>();
    let crates = crates
        .iter()
        .map(|(place, _)| place.position)
        .filter(|at| (1.5..7.0).contains(&far(*at)));
    let near = |a: &Vec3, b: &Vec3| far(*a).total_cmp(&far(*b));
    others.min_by(near).or_else(|| crates.min_by(near))
}
