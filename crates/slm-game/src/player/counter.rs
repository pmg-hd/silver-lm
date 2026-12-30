//! Answers to melee blows.
//!
//! The press only starts the turn; whether it was in time is still judged when the blow lands, in
//! [`Player::receive`]. So a counter asks for exactly the timing of a parry.

use glam::Vec3;
use slm_core::duet::{DuetId, DuetRole, Mark, duet};
use slm_core::events::GameEvent;
use slm_core::math::{smoothstep, wrap_angle, yaw_of};
use slm_core::view::{ActorId, Quarter};

use super::{Attack, Cancel, Ctx, Grip, Player, State};
use crate::combat::aim::{self, Foe};
use crate::combat::tuning as t;
use crate::combat::{Strike, StrikeKind};
use crate::motor::Stance;
use crate::physics::group;

/// Her half before the blow may run this much faster than it is written, no more.
const HURRY: f32 = 2.0;
/// A very late press ends the turn this long after the blow.
const CATCH_UP: f32 = 0.08;
/// The frame of the pair still follows him this fast before the blow, in radians per second.
const FOLLOW: f32 = 6.0;
/// The blade is heard this long before it answers.
const SWISH: f32 = 0.06;

/// A light melee blow on its way, as it was when she raised her guard.
#[derive(Clone, Copy, Debug)]
pub struct Threat {
    pub owner: ActorId,
    /// Seconds until it lands.
    pub contact: f32,
    /// Horizontal direction from her to whoever strikes.
    pub toward: Vec3,
    /// The same as seen from her.
    pub quarter: Quarter,
}

impl Threat {
    /// The first light melee blow that will land on somebody at `feet`.
    pub fn soonest(foes: &[Foe], feet: Vec3, yaw: f32) -> Option<Self> {
        foes.iter()
            .filter(|f| f.light && !f.unblockable)
            .filter_map(|f| Some((f, f.contact.filter(|s| *s <= t::COUNTER_SIGHT)?)))
            // A blow that will fall short is no reason to turn round.
            .filter(|(f, _)| f.gap(feet) + f.radius < f.blow_range && f.level_with(feet))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(foe, contact)| {
                let toward = foe.toward(feet);
                Self {
                    owner: foe.id,
                    contact,
                    toward,
                    quarter: Quarter::of(yaw, toward),
                }
            })
    }
}

/// She turns under the blow and answers. Half of a duet; the other half joins at contact.
#[derive(Clone, Copy, Debug)]
pub struct Counter {
    pub(super) sword: bool,
    pub against: Threat,
    pub duet: DuetId,
    /// Frame of the pair.
    pub anchor: Vec3,
    pub yaw: f32,
    /// Authored seconds.
    pub clock: f32,
    /// The blow has landed on her guard.
    pub met: bool,
    /// How far her heading was from the written one when she began. It fades during the turn.
    twist: f32,
}

impl Player {
    /// A successful hand parry spends the riposte on this attacker. The next
    /// button and its direction still belong to the player.
    pub(crate) fn answer_brawler(&mut self, owner: ActorId) {
        self.combo.serial += 1;
        self.combo.next = 1;
        self.combo.launched = false;
        self.combo.riposte = 0.0;
        self.vel = Vec3::ZERO;
        self.enter(State::Attack(Attack::riposte(owner, self.facing())));
    }

    /// A front or side counter, unlike the duet, has no grip on the attacker.
    /// A body or wall moving between the two can spoil the return.
    pub(super) fn riposte_reaches(&self, ctx: &Ctx, attack: Attack, foe: Option<Foe>) -> bool {
        foe.is_some_and(|f| {
            f.gap(self.pos) <= attack.cut.reach
                && f.level_with(self.pos)
                && !f.flying
                && !f.floored
                && ctx.physics.clear(self.center(), f.center, group::OPAQUE)
        })
    }

    /// Starts the counter that suits `against` if raising the guard now is perfect timing.
    pub(super) fn try_counter(&mut self, ctx: &mut Ctx, against: &Threat) -> bool {
        let in_time = against.contact <= t::PARRY_WINDOW * self.timing_assist;
        // Only the back needs a duet. Other angles can be answered after contact.
        if !in_time || against.quarter != Quarter::Back || !self.grounded() || self.depth > 0.5 {
            return false;
        }
        let id = DuetId::CounterBack;
        let yaw = yaw_of(against.toward);
        let (_, first) = duet(id).root(DuetRole::Lead, 0.0);
        let counter = Counter {
            sword: self.style == slm_core::view::CombatStyle::Sword,
            against: *against,
            duet: id,
            anchor: self.pos,
            yaw,
            clock: 0.0,
            met: false,
            twist: wrap_angle(self.yaw - yaw - first),
        };
        self.stance = Stance::STAND;
        self.enter(State::Counter(counter));
        self.counter_step(ctx, counter);
        true
    }

    pub(super) fn counter_step(&mut self, ctx: &mut Ctx, mut counter: Counter) {
        ctx.controls.keep(self.time);
        if self.try_actions(ctx) {
            return;
        }
        let dt = ctx.dt;
        let duet = duet(counter.duet);
        let (contact, answer) = (duet.mark(Mark::Contact), duet.mark(Mark::Answer));
        let before = counter.clock;
        let foe = ctx.foes.iter().find(|f| f.id == counter.against.owner);
        if counter.met {
            // The turn never waits for the end of a late press.
            let rate = if before < contact {
                HURRY.max((contact - before) / CATCH_UP)
            } else {
                1.0
            };
            counter.clock = if before < contact {
                (before + dt * rate).min(contact)
            } else {
                before + dt
            };
        } else {
            let coming = foe.and_then(|f| Some((f, f.contact?)));
            let Some((foe, left)) = coming else {
                // It never came: the guard is still up, and as old as the press.
                let time = self.time;
                self.enter(State::Guard {
                    fresh: true,
                    met: false,
                    against: None,
                });
                self.time = time;
                return self.guard_step(ctx);
            };
            // What is written before the blow fits into the steps that are left until it lands.
            let steps = (left / crate::STEP).max(1.0);
            counter.clock += ((contact - before) / steps).min(HURRY * dt);
            let off = wrap_angle(yaw_of(foe.toward(counter.anchor)) - counter.yaw);
            counter.yaw += off.clamp(-FOLLOW * dt, FOLLOW * dt);
        }
        let clock = counter.clock;
        let (feet, heading) = duet.place(DuetRole::Lead, clock, counter.anchor, counter.yaw);
        self.glide_to(ctx, feet);
        let left_over = counter.twist * (1.0 - smoothstep(0.0, contact, clock));
        self.yaw = wrap_angle(heading + left_over);
        self.state = State::Counter(counter);
        if counter.met && clock < answer {
            self.grabbed = Some(Grip::Hold {
                id: counter.against.owner,
                duet: counter.duet,
                anchor: counter.anchor,
                yaw: counter.yaw,
                clock,
            });
        }
        let passed = |moment: f32| before < moment && clock >= moment;
        let dir = super::hold::toward(counter.yaw);
        if passed(answer - SWISH) {
            if counter.sword {
                ctx.events.push(GameEvent::SwordSwing {
                    pos: self.center() + dir * 0.6,
                    dir,
                    combo: 3,
                    heavy: false,
                });
            } else {
                ctx.events.push(GameEvent::MeleeSwing { combo: 2 });
            }
        }
        if passed(answer) {
            self.combo.serial += 1;
            self.combo.next = 1;
            self.strike = Some(Strike {
                kind: StrikeKind::Counter(counter.against.owner),
                cut: &t::COUNTER,
                feet: self.pos,
                dir,
                serial: self.combo.serial,
                bonus: 1.0,
            });
        }
        let moving = ctx.controls.wish.length() > aim::STEERED && self.cancels() == Cancel::all();
        if clock >= duet.length || moving {
            self.resume();
        }
    }
}
