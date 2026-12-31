//! Parrying, dodging in time, and what happens otherwise.

use glam::Vec3;
use slm_core::duet::{Mark, duet};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{approach, damp_vec3, flat};
use slm_core::view::{ActorId, CombatStyle, Quarter};
use slm_level::metrics;

use super::{Air, Ctx, Player, State, Threat};
use crate::combat::shots::Body;
use crate::combat::{PlayerActs, tuning as t};
use crate::motor::Stance;

/// An attack that reached Silver.
#[derive(Clone, Copy, Debug)]
pub struct Incoming {
    pub damage: f32,
    /// Horizontal direction it travels in.
    pub dir: Vec3,
    pub unblockable: bool,
    /// Throws her to the floor.
    pub knocks: bool,
    /// Whose blow it is; `None` for a bullet.
    pub striker: Option<ActorId>,
}

/// What became of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    /// She cannot be touched right now.
    Ignored,
    Evaded {
        perfect: bool,
    },
    /// Perfect parry.
    Deflected,
    /// She turned under it. He stood in this quarter of her when she began.
    Countered {
        quarter: Quarter,
    },
    /// Late block.
    Blocked,
    Hurt {
        amount: f32,
    },
}

impl Player {
    /// Body that bullets hit.
    pub fn hull(&self) -> Body {
        Body {
            feet: self.pos,
            height: self.stance.height,
            radius: metrics::PLAYER_RADIUS,
        }
    }

    /// Where the current dodge began, while it still counts as a perfect one.
    pub fn dodge_origin(&self, assist: f32) -> Option<Vec3> {
        let fresh = matches!(self.state, State::Dodge(_)) && self.time <= t::DODGE_WINDOW * assist;
        fresh.then_some(self.dodge_from)
    }

    pub fn receive(&mut self, hit: &Incoming, assist: f32, immortal: bool) -> Answer {
        self.timing_assist = assist;
        match self.state {
            State::Wake { .. } | State::Fallen | State::Takedown(_) | State::TakeSword | State::TakePistols => {
                return Answer::Ignored;
            }
            State::Dodge(_) if self.invulnerable > 0.0 => {
                let perfect = self.dodge_origin(assist).is_some() && !self.dodge_spent;
                self.dodge_spent |= perfect;
                return Answer::Evaded { perfect };
            }
            _ => {}
        }
        if !hit.unblockable {
            // A second blow or bullet glances off on the way out. It neither
            // starts another counter nor extends this one.
            if let State::Attack(a) = self.state
                && a.is_riposte()
                && self.time <= t::DEFLECT_GRACE
            {
                return Answer::Deflected;
            }
            let raised = match self.state {
                State::Guard { fresh, .. } => fresh && self.time <= t::PARRY_WINDOW * assist,
                State::Deflect => self.time <= t::DEFLECT_GRACE,
                _ => false,
            };
            if let State::Counter(counter) = &mut self.state {
                let his = hit.striker == Some(counter.against.owner) && !counter.met;
                if his {
                    counter.met = true;
                    self.combo.riposte = 0.0;
                    return Answer::Countered {
                        quarter: counter.against.quarter,
                    };
                }
                // The duet turns her, so whatever else arrives meanwhile only glances off.
                if counter.clock < duet(counter.duet).mark(Mark::Answer) {
                    return Answer::Deflected;
                }
            }
            if raised {
                self.face_now(-hit.dir);
                self.combo.riposte = t::RIPOSTE_TIME;
                self.vel = hit.dir * 1.6 + Vec3::Y * self.vel.y.max(0.0);
                self.enter(State::Deflect);
                return Answer::Deflected;
            }
            if let State::Guard { met, .. } = &mut self.state {
                *met = true;
                self.face_now(-hit.dir);
                self.unhurt = 0.0;
                // A block never kills.
                let covered = self.style == CombatStyle::Sword && hit.striker.is_some();
                let leak = if covered {
                    t::BLOCK_LEAK * 0.5
                } else {
                    t::BLOCK_LEAK
                };
                self.health = (self.health - hit.damage * leak).max(0.02);
                self.vel = hit.dir * 4.5 + Vec3::Y * self.vel.y.max(0.0);
                return Answer::Blocked;
            }
        }
        if self.is_invulnerable() {
            return Answer::Ignored;
        }
        self.unhurt = 0.0;
        self.drinking = None;
        self.flow.end();
        let left = self.health - hit.damage;
        self.health = if immortal {
            left.max(0.05)
        } else {
            left.max(0.0)
        };
        self.grapple = Default::default();
        self.invulnerable = t::MERCY;
        if self.health == 0.0 {
            self.vel = hit.dir * 2.5;
            self.fall();
        } else if matches!(self.state, State::Swim | State::Dive { .. }) {
            // Water carries her: she is pushed and keeps swimming.
            self.vel += hit.dir * 2.0;
        } else if hit.knocks {
            self.face_now(-hit.dir);
            self.invulnerable = t::FLOORED_TIME + 0.25;
            self.vel = hit.dir * 7.5;
            self.enter(State::Floored);
        } else {
            self.vel = hit.dir * 3.2 + Vec3::Y * self.vel.y.min(0.0);
            self.enter(State::Hurt);
        }
        Answer::Hurt { amount: hit.damage }
    }

    /// No health left.
    pub(super) fn fall(&mut self) {
        self.health = 0.0;
        self.grapple = Default::default();
        self.enter(State::Fallen);
    }

    /// Health comes back by itself once nobody is after her.
    pub fn mend(&mut self, safe: bool, dt: f32) {
        self.unhurt += dt;
        if safe && self.unhurt > t::REGEN_DELAY && self.health > 0.0 {
            self.health = approach(self.health, 1.0, t::REGEN_RATE * dt);
        }
    }

    // --- Guard --------------------------------------------------------------------------------

    pub(super) fn try_guard(&mut self, ctx: &mut Ctx) -> bool {
        let press = ctx.controls.take(Buttons::PARRY);
        // Return to cover after a roll, draw or riposte. Only a new press can
        // reflect a shot or start a counter.
        let resume = ctx.controls.guard_shortcuts(self.style).contains(Buttons::AIM)
            && ctx.controls.held(Buttons::AIM)
            && matches!(
                self.state,
                State::Ground | State::Land { .. } | State::Crouch
            );
        if !(self.arms.sword || self.arms.fists) || !(press || resume) {
            return false;
        }
        if matches!(self.state, State::Attack(a) if a.is_riposte() && self.time < a.cut.contact) {
            // A second tap on the same cue must not cancel the return.
            return false;
        }
        let again = matches!(self.state, State::Guard { .. });
        let fresh = press && self.guard_rest == 0.0 && !again;
        self.stance = if self.can_stand(ctx) {
            Stance::STAND
        } else {
            self.stance
        };
        // Clicks from before the guard were meant for before the guard.
        ctx.controls.forget(Buttons::LIGHT);
        ctx.controls.forget(Buttons::HEAVY);
        let against = Threat::soonest(ctx.foes, self.pos, self.yaw);
        self.enter(State::Guard {
            fresh,
            met: false,
            against,
        });
        if !press {
            // Resuming an existing hold must not lock her in for another minimum.
            self.time = t::GUARD_MIN;
        }
        *ctx.acts |= PlayerActs::GUARD;
        if fresh && against.is_some_and(|threat| self.try_counter(ctx, &threat)) {
            return true;
        }
        self.guard_step(ctx);
        true
    }

    pub(crate) fn holding_guard(&self, controls: &crate::input::Controls) -> bool {
        controls.held(Buttons::PARRY | controls.guard_shortcuts(self.style))
    }

    fn guard_recovery(&self) -> f32 {
        if self.style == CombatStyle::Sword {
            t::PARRY_REST * 0.65
        } else {
            t::PARRY_REST
        }
    }

    pub(super) fn guard_step(&mut self, ctx: &mut Ctx) {
        if self.time > ctx.dt * 1.5 && self.try_actions(ctx) {
            self.guard_rest = self.guard_recovery();
            return;
        }
        if self.time >= t::GUARD_MIN && !self.holding_guard(ctx.controls) {
            self.guard_rest = self.guard_recovery();
            return self.resume();
        }
        self.face_threat(ctx, 16.0);
        self.brace(ctx, 1.8);
    }

    pub(super) fn deflect_step(&mut self, ctx: &mut Ctx) {
        if self.try_actions(ctx) {
            return;
        }
        if self.time >= t::DEFLECT_TIME {
            if self.style == CombatStyle::Sword
                && self.arms.sword
                && self.holding_guard(ctx.controls)
            {
                // Continue the same press. It can be released immediately and
                // cannot grant another perfect parry.
                self.enter(State::Guard {
                    fresh: false,
                    met: true,
                    against: None,
                });
                self.time = t::GUARD_MIN;
            } else {
                self.resume();
            }
            return;
        }
        self.brace(ctx, 1.0);
    }

    /// Hit: a short loss of control that a dodge or a parry can cut.
    pub(super) fn hurt_step(&mut self, ctx: &mut Ctx) {
        if self.try_actions(ctx) {
            return;
        }
        if self.time >= t::HURT_TIME {
            return self.resume();
        }
        self.brace(ctx, 0.0);
    }

    pub(super) fn floored_step(&mut self, ctx: &mut Ctx) {
        if self.try_actions(ctx) {
            return;
        }
        if self.time >= t::FLOORED_TIME {
            return self.resume();
        }
        self.brace(ctx, 0.0);
    }

    pub(super) fn fallen_step(&mut self, ctx: &mut Ctx) {
        self.brace(ctx, 0.0);
    }

    /// Standing her ground: at most a slow step, or a fall if there is no ground.
    fn brace(&mut self, ctx: &mut Ctx, speed: f32) {
        let target = ctx.controls.wish * speed;
        let level = damp_vec3(flat(self.vel), target, 9.0, ctx.dt);
        if !self.grounded() {
            self.vel = level + Vec3::Y * self.vel.y;
            self.tumble(ctx, metrics::GRAVITY * metrics::FALL_GRAVITY_SCALE);
            return;
        }
        // Nobody is pushed over an edge by a blow she took on the ground.
        let speed = level.length();
        let dir = level.normalize_or_zero();
        self.vel = dir * speed.min(self.safe_speed(ctx, dir));
        self.walk(ctx);
    }

    /// Back to the plain state that fits.
    pub(super) fn resume(&mut self) {
        self.enter(if self.grounded() {
            State::Ground
        } else {
            State::Air(Air::default())
        });
    }

    /// Watch the incoming blow, then the sword's locked target or the closest threat.
    fn face_threat(&mut self, ctx: &Ctx, rate: f32) {
        // The blow she raised the guard against comes first, whoever is closer.
        let coming = match self.state {
            State::Guard {
                met: false,
                against: Some(threat),
                ..
            } => ctx
                .foes
                .iter()
                .find(|f| f.id == threat.owner && f.contact.is_some()),
            _ => None,
        };
        let threat = coming
            .or_else(|| {
                ctx.foes
                    .iter()
                    .find(|f| f.locked && self.style == CombatStyle::Sword)
            })
            .or_else(|| {
                ctx.foes
                    .iter()
                    .filter(|f| f.alert && f.gap(self.pos) < 9.0)
                    .min_by(|a, b| a.gap(self.pos).total_cmp(&b.gap(self.pos)))
            });
        if let Some(foe) = threat {
            self.face(flat(foe.center - self.pos), rate, ctx.dt);
        }
    }

    // --- Vials --------------------------------------------------------------------------------

    /// Swallowing: weapons wait for this short moment, defence does not.
    pub(super) fn is_swallowing(&self) -> bool {
        self.drinking.is_some_and(|time| time < t::DRINK_WORKS)
    }

    /// Drinks on the move; only a fight for her life interrupts it.
    pub(super) fn drink_step(&mut self, ctx: &mut Ctx) {
        let calm = matches!(
            self.state,
            State::Ground | State::Crouch | State::Land { .. } | State::Air(_)
        );
        if self.drinking.is_none()
            && calm
            && self
                .mana_drink
                .unwrap_or(self.vials > 0 && self.health < 1.0)
            && ctx.controls.take_within(Buttons::HEAL, t::HEAL_BUFFER)
        {
            self.drinking = Some(0.0);
            // One hand is enough for a vial, not for a vial and two pistols.
            self.holster();
        }
        let Some(before) = self.drinking else {
            return;
        };
        if !calm || self.guns.raised {
            self.drinking = None;
            if before < t::DRINK_WORKS {
                // A dodge or a parry goes first, but the vial is not forgotten.
                ctx.controls.renew(Buttons::HEAL);
            }
            return;
        }
        let now = before + ctx.dt;
        if before < t::DRINK_WORKS && now >= t::DRINK_WORKS {
            if self.mana_drink.is_some() {
                self.used_mana_drink = true;
            } else {
                self.vials -= 1;
                self.health = (self.health + t::VIAL_HEALTH).min(1.0);
            }
            ctx.events.push(GameEvent::Heal { pos: self.center() });
            *ctx.acts |= PlayerActs::HEAL;
        }
        self.drinking = (now < t::DRINK_TIME).then_some(now);
    }
}
