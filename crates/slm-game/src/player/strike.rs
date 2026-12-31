//! Silver's hand-to-hand and sword attacks: the light combo, the launcher, the air, the plunge and takedowns.
//!
//! A move owns its timing (see [`Cut`]); the target only bends it. She turns to whoever the player
//! means and closes the distance during the wind-up, so a press always becomes a hit if there is
//! somebody to hit. While the blade is dangerous [`Player::strike`] is set and the combat system
//! decides who it touched.

use glam::Vec3;
use slm_core::events::{GameEvent, PropSound};
use slm_core::input::Buttons;
use slm_core::math::{damp, damp_vec3, flat, yaw_of};
use slm_core::view::{ActorId, CombatStyle, SwitchAttack};
use slm_level::metrics;

use super::{Air, Ctx, Grip, Player, State};
use crate::combat::aim::{self, Foe};
use crate::combat::tuning::{self as t, Cut};
use crate::combat::{PlayerActs, Strike, StrikeKind};
use crate::motor::{self, Stance};
use crate::physics::group;

/// Length of pulling the sword out of the altar, and when it is hers.
pub(super) const TAKE_SWORD_TIME: f32 = 2.2;
pub(super) const TAKE_SWORD_GRAB: f32 = 0.95;
/// Moving cuts it from here on.
const TAKE_SWORD_CUT: f32 = 1.5;
/// Lowest height a plunge starts from; a press below it becomes a launcher after landing.
const PLUNGE_HEIGHT: f32 = 0.35;
/// Distance to the altar at which the weapons can be taken.
const ALTAR_REACH: f32 = 2.1;
/// Distance from which the hand gets to the grip.
const ALTAR_ARM: f32 = 0.78;

/// Angle to the stick within which a takedown in a crowd finds its victim.
const TAKEDOWN_CONE: f32 = 0.6;

// Light attacks off a draw preserve the combo index. Their contact frames
// follow the rising and lunging poses, with the same normal cancel windows.
const RISING: Cut = Cut {
    contact: 0.34 * t::LIGHT[0].duration,
    ..t::LIGHT[0]
};
const LUNGE: Cut = Cut {
    contact: 0.42 * t::LIGHT[0].duration,
    ..t::LIGHT[0]
};

const TAKEDOWN_CUT: Cut = Cut {
    duration: t::TAKEDOWN_TIME,
    contact: t::TAKEDOWN_TIME * t::TAKEDOWN_CONTACT,
    damage: t::TAKEDOWN_DAMAGE,
    stagger: 0.0,
    hitstop: 0.13,
    push: 0.0,
    ..t::PLUNGE
};

#[derive(Clone, Copy, Debug)]
pub struct Attack {
    /// Chosen at the press, even if the player switches style before impact.
    pub unarmed: bool,
    pub kind: StrikeKind,
    pub cut: &'static Cut,
    pub dir: Vec3,
    pub target: Option<ActorId>,
    /// Damage factor: above 1 for a riposte.
    pub bonus: f32,
    /// Seconds the wind-up was held to reach a distant target.
    dash: f32,
    pub(crate) charge: f32,
}

impl Attack {
    pub fn is_riposte(&self) -> bool {
        matches!(self.kind, StrikeKind::Counter(_))
    }

    /// A spinning kick can graze a circle, but only the intended target
    /// takes the weight of the kick and can bowl over the next soldier.
    pub(crate) fn launches(&self, id: ActorId) -> bool {
        self.target == Some(id)
            && match self.kind {
                StrikeKind::Light(3) => true,
                StrikeKind::Light(2) | StrikeKind::Counter(_) => self.unarmed,
                _ => false,
            }
    }

    /// The short return from a hand parry. The back counter has its own paired motion.
    pub(super) fn riposte(owner: ActorId, dir: Vec3) -> Self {
        const RETURN: Cut = Cut {
            duration: 0.40,
            contact: 0.12,
            chain: 0.18,
            free: 0.22,
            reach: 1.05,
            hitstop: 0.055,
            ..t::COUNTER
        };
        Self {
            kind: StrikeKind::Counter(owner),
            cut: &RETURN,
            dir,
            target: Some(owner),
            unarmed: true,
            bonus: 1.0,
            dash: 0.0,
            charge: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Takedown {
    pub(crate) knockout: bool,
    pub foe: ActorId,
    from: Vec3,
    to: Vec3,
    dir: Vec3,
}

/// Memory between attacks.
#[derive(Clone, Copy, Debug, Default)]
pub struct Combo {
    /// Next step of the ground combo.
    pub(super) next: u8,
    /// Seconds since the last attack ended.
    rest: f32,
    /// Cuts used in this flight.
    air: u8,
    /// Seconds left to answer a perfect parry.
    pub riposte: f32,
    /// Counts swings, so that nobody is hit twice by one.
    pub(super) serial: u32,
    /// The current launcher threw somebody up.
    pub(super) launched: bool,
    /// Who the light attack that is about to start is for, in a crowd.
    pub(super) meant: Option<ActorId>,
}

impl Combo {
    /// Commit at the press so a long flight cannot run out the riposte timer.
    pub(super) fn take_riposte(&mut self) -> f32 {
        if std::mem::take(&mut self.riposte) > 0.0 {
            t::RIPOSTE_BONUS
        } else {
            1.0
        }
    }

    pub(super) fn step(&mut self, attacking: bool, grounded: bool, dt: f32) {
        self.riposte = (self.riposte - dt).max(0.0);
        self.rest = if attacking { 0.0 } else { self.rest + dt };
        if self.rest > t::COMBO_MEMORY {
            self.next = 0;
        }
        if grounded {
            self.air = 0;
        }
    }
}

/// Grip of the sword that waits in the altar.
pub(super) fn altar_grip() -> Vec3 {
    slm_level::layout().altar + Vec3::Y * slm_level::ALTAR_GRIP
}

impl Player {
    /// Starts whatever attack is buffered. The first press next to somebody who does not expect
    /// it, or whose guard is broken, is a takedown.
    pub(super) fn try_attack(&mut self, ctx: &mut Ctx) -> bool {
        if self.try_altar(ctx) {
            return true;
        }
        let sword = self.arms.sword && self.style == CombatStyle::Sword;
        let fists = self.arms.fists && self.style == CombatStyle::Unarmed;
        if !(sword || fists) || self.depth > 0.9 || self.is_swallowing() {
            return false;
        }
        if !self.grounded() {
            return self.try_air_attack(ctx);
        }
        let light = ctx.controls.peek(Buttons::LIGHT, t::ATTACK_BUFFER);
        let use_it = ctx.controls.peek(Buttons::INTERACT, t::ATTACK_BUFFER);
        if (sword && (light || use_it) || fists && use_it)
            && let Some(foe) = self.takedown_target(ctx)
        {
            ctx.controls.take_within(Buttons::LIGHT, t::ATTACK_BUFFER);
            ctx.controls
                .take_within(Buttons::INTERACT, t::ATTACK_BUFFER);
            self.start_takedown(ctx, foe);
            return true;
        }
        if light && self.try_leap(ctx) {
            return true;
        }
        if sword && ctx.controls.take_within(Buttons::HEAVY, t::ATTACK_BUFFER) {
            self.begin(ctx, StrikeKind::Launcher, &t::LAUNCHER);
            *ctx.acts |= PlayerActs::LAUNCHER;
            self.combo.next = 0;
            return true;
        }
        if ctx.controls.take_within(Buttons::LIGHT, t::ATTACK_BUFFER) {
            // A riposte goes straight to the strongest cut.
            let combo: &'static [Cut] = if sword { &t::LIGHT } else { &t::MELEE };
            let length = combo.len() as u8;
            let transition = self.take_follow_up(ctx).filter(|_| {
                self.combo.riposte <= 0.0 && (!sword || self.combo.next < length - 1)
            });
            let step = if self.combo.riposte > 0.0 || transition == Some(SwitchAttack::SpinKick) {
                length - 1
            } else {
                self.combo.next % length
            };
            let cut = match transition {
                Some(SwitchAttack::RisingSlash) => &RISING,
                Some(SwitchAttack::LungeSlash) => &LUNGE,
                _ => &combo[step as usize],
            };
            self.begin(ctx, StrikeKind::Light(step), cut);
            self.switch_attack = transition;
            *ctx.acts |= PlayerActs::LIGHT;
            if step + 1 == length {
                *ctx.acts |= PlayerActs::COMBO;
            }
            self.combo.next = (step + 1) % length;
            return true;
        }
        false
    }

    pub(super) fn try_air_attack(&mut self, ctx: &mut Ctx) -> bool {
        if !self.arms.sword
            || self.style != CombatStyle::Sword
            || self.depth > 0.0
            || self.is_swallowing()
        {
            return false;
        }
        if ctx.controls.peek(Buttons::HEAVY, t::ATTACK_BUFFER) && self.height(ctx) > PLUNGE_HEIGHT {
            ctx.controls.take_within(Buttons::HEAVY, t::ATTACK_BUFFER);
            self.combo.serial += 1;
            self.vel = flat(self.vel) * 0.3;
            self.enter(State::Plunge { landed: false });
            *ctx.acts |= PlayerActs::PLUNGE;
            return true;
        }
        let step = self.combo.air;
        if step as usize >= t::AIR_LIGHT.len()
            || !ctx.controls.take_within(Buttons::LIGHT, t::ATTACK_BUFFER)
        {
            return false;
        }
        self.combo.air += 1;
        self.begin(ctx, StrikeKind::Air(step), &t::AIR_LIGHT[step as usize]);
        true
    }

    /// Free space under the feet, up to a few metres.
    fn height(&self, ctx: &Ctx) -> f32 {
        let from = self.pos + Vec3::Y * 0.2;
        ctx.physics
            .ray(from, Vec3::NEG_Y, 6.0, group::WALKABLE)
            .map_or(6.0, |h| h.distance - 0.2)
    }

    fn begin(&mut self, ctx: &mut Ctx, kind: StrikeKind, cut: &'static Cut) {
        let airborne = matches!(kind, StrikeKind::Air(_));
        let facing = self.facing();
        // In a crowd the direction is the one of the press.
        let wish = match kind {
            StrikeKind::Light(_) if self.crowded => self.lit_towards(ctx),
            _ => ctx.controls.wish,
        };
        let meant = self
            .combo
            .meant
            .take()
            .filter(|_| matches!(kind, StrikeKind::Light(_)));
        let foe = meant
            .and_then(|id| ctx.foes.iter().find(|f| f.id == id).copied())
            .filter(|f| f.gap(self.pos) <= t::MAGNET_RANGE)
            .or_else(|| {
                aim::for_sword(ctx.foes, self.pos, wish, facing, ctx.view.forward, airborne)
            });
        let ahead = if wish.length() > 0.3 {
            wish.normalize()
        } else {
            facing
        };
        let dir = foe.map_or(ahead, |f| flat(f.center - self.pos).normalize_or(ahead));
        self.face_now(dir);
        self.stance = Stance::STAND;
        self.combo.serial += 1;
        self.combo.launched = false;
        let bonus = self.combo.take_riposte();
        let unarmed = self.style == CombatStyle::Unarmed;
        self.enter(State::Attack(Attack {
            unarmed,
            kind,
            cut,
            dir,
            target: foe.map(|f| f.id),
            bonus,
            dash: 0.0,
            charge: 0.0,
        }));
        let combo = match kind {
            StrikeKind::Light(step) | StrikeKind::Air(step) => step,
            _ => 0,
        };
        if unarmed {
            ctx.events.push(GameEvent::MeleeSwing { combo });
            return;
        }
        ctx.events.push(GameEvent::SwordSwing {
            pos: self.center() + dir * 0.6,
            dir,
            combo,
            heavy: matches!(kind, StrikeKind::Launcher),
        });
    }

    pub(super) fn attack_step(&mut self, ctx: &mut Ctx, mut attack: Attack) {
        let crossing_styles = match self.style {
            CombatStyle::Unarmed => !attack.unarmed,
            CombatStyle::Sword => attack.unarmed,
            CombatStyle::Pistols => false,
        };
        if self.crowded || crossing_styles {
            // An early follow-up can arrive before a long finisher reaches its cancel window.
            ctx.controls.keep(self.time);
        }
        if self.combo.launched && self.time > attack.cut.contact + 0.05 {
            let follow = ctx.controls.held(Buttons::HEAVY)
                || ctx.controls.peek(Buttons::JUMP, crate::input::BUFFER);
            if follow && self.grounded() {
                ctx.controls.take(Buttons::JUMP);
                return self.rise(ctx, attack.dir);
            }
        }
        if self.try_actions(ctx) {
            return;
        }
        // Only the original press can hold an opener. A buffered second tap is a combo.
        if matches!(attack.kind, StrikeKind::Light(0))
            && !attack.unarmed
            && self.style == CombatStyle::Sword
            && self.time >= 0.10
            && self.time - ctx.dt < 0.10
            && ctx.controls.held(Buttons::LIGHT)
            && !ctx.controls.peek(Buttons::LIGHT, crate::input::BUFFER)
        {
            attack.charge += ctx.dt;
            if attack.charge < t::SWORD_CHARGE {
                self.time -= ctx.dt;
                self.state = State::Attack(attack);
                self.vel = Vec3::ZERO;
                self.walk(ctx);
                return;
            }
            self.combo.next = 0;
            self.switch_attack = None;
            attack.kind = StrikeKind::Light(3);
            attack.cut = &t::CHARGED;
            ctx.events.push(GameEvent::SwordSwing {
                pos: self.center(),
                dir: attack.dir,
                combo: 3,
                heavy: true,
            });
        } else if matches!(attack.kind, StrikeKind::Light(0)) {
            attack.charge = 0.0;
        }
        let cut = attack.cut;
        if self.guns.raised && self.time > cut.contact + t::CUT_WINDOW {
            return self.resume();
        }
        let foe = attack
            .target
            .and_then(|id| ctx.foes.iter().find(|f| f.id == id).copied());
        if self.time <= cut.contact
            && let Some(foe) = foe
        {
            attack.dir = flat(foe.center - self.pos).normalize_or(attack.dir);
            self.face_now(attack.dir);
            // The blade waits for the legs: a cut that would fall short holds its wind-up.
            let ready = self.time >= cut.contact - 0.02;
            if ready && foe.gap(self.pos) > cut.reach * 0.7 && attack.dash < t::DASH_TIME {
                attack.dash += ctx.dt;
                self.time -= ctx.dt;
            }
        }
        self.state = State::Attack(attack);
        if matches!(attack.kind, StrikeKind::Air(_)) {
            self.hover(ctx, &attack, foe);
        } else {
            self.lunge(ctx, &attack, foe);
        }
        if !matches!(self.state, State::Attack(_)) {
            return;
        }
        if (cut.contact..cut.contact + t::CUT_WINDOW).contains(&self.time)
            && (!attack.is_riposte() || self.riposte_reaches(ctx, attack, foe))
        {
            self.strike = Some(Strike {
                kind: attack.kind,
                cut,
                feet: self.pos,
                dir: attack.dir,
                serial: self.combo.serial,
                bonus: attack.bonus,
            });
        }
        let moving = ctx.controls.wish.length() > 0.3 && self.time >= cut.free;
        if self.time >= cut.duration || moving {
            self.resume();
        }
    }

    /// Closes the distance during the wind-up and stops dead after the blow.
    fn lunge(&mut self, ctx: &mut Ctx, attack: &Attack, foe: Option<Foe>) {
        let left = attack.cut.contact - self.time;
        if left > 0.0 {
            let speed = match foe {
                Some(foe) => {
                    let standoff =
                        if attack.unarmed || self.switch_attack == Some(SwitchAttack::LungeSlash) {
                            0.40
                        } else {
                            t::STANDOFF
                        };
                    let gap = (foe.gap(self.pos) - standoff).max(0.0);
                    (gap / (left + 0.02)).min(t::LUNGE_SPEED)
                }
                None if ctx.controls.wish.length() > 0.3 => 4.6,
                None => 1.8,
            };
            self.vel = attack.dir * speed;
        } else {
            self.vel = damp_vec3(flat(self.vel), Vec3::ZERO, 16.0, ctx.dt);
        }
        let dir = flat(self.vel).normalize_or_zero();
        self.vel = flat(self.vel).clamp_length_max(self.safe_speed(ctx, dir));
        self.walk(ctx);
    }

    /// Cutting in the air keeps her there, next to whoever she is cutting.
    fn hover(&mut self, ctx: &mut Ctx, attack: &Attack, foe: Option<Foe>) {
        let cut = attack.cut;
        if self.time > cut.chain + 0.04 {
            let level = damp_vec3(flat(self.vel), ctx.controls.wish * 2.0, 5.0, ctx.dt);
            self.vel = level + Vec3::Y * self.vel.y;
            self.fly(ctx, metrics::GRAVITY);
            return;
        }
        let (level, climb) = match foe {
            Some(foe) => {
                let gap = foe.gap(self.pos) - t::STANDOFF * 0.8;
                let left = (cut.contact - self.time).max(0.03);
                let speed = (gap / left).clamp(-2.0, t::LUNGE_SPEED);
                let rise = (foe.feet.y - 0.1 - self.pos.y) * 9.0;
                (attack.dir * speed, rise.clamp(-7.0, 9.0))
            }
            None => (attack.dir * 2.5, 0.4),
        };
        let rate = if self.time < cut.contact { 26.0 } else { 10.0 };
        let level = damp_vec3(flat(self.vel), level, rate, ctx.dt);
        self.vel = level + Vec3::Y * damp(self.vel.y, climb, 22.0, ctx.dt);
        self.fly(ctx, 0.0);
    }

    /// Goes up with the enemy she launched.
    fn rise(&mut self, ctx: &mut Ctx, dir: Vec3) {
        self.vel = dir * 1.2 + Vec3::Y * t::FOLLOW_SPEED;
        let surface = self.surface_below(ctx);
        self.take_off(
            ctx,
            Air {
                jumped: true,
                thrown: true,
                committed: 0.25,
            },
        );
        ctx.events.push(GameEvent::Jump {
            pos: self.pos,
            surface,
        });
    }

    /// The launcher threw somebody into the air.
    pub fn launched(&mut self) {
        self.combo.launched = true;
    }

    // --- Plunge -------------------------------------------------------------------------------

    pub(super) fn plunge_step(&mut self, ctx: &mut Ctx, landed: bool) {
        if landed {
            if self.time < t::CUT_WINDOW {
                self.strike = Some(Strike {
                    kind: StrikeKind::Plunge,
                    cut: &t::PLUNGE,
                    feet: self.pos,
                    dir: self.facing(),
                    serial: self.combo.serial,
                    bonus: 1.0,
                });
            }
            if self.try_actions(ctx) {
                return;
            }
            let moving = ctx.controls.wish.length() > 0.3 && self.time >= t::PLUNGE.free;
            if self.time >= t::PLUNGE.duration || moving {
                return self.resume();
            }
            self.vel = Vec3::ZERO;
            return self.walk(ctx);
        }
        // Falls onto somebody if they are close to where she would land.
        let foe = aim::for_sword(
            ctx.foes,
            self.pos,
            ctx.controls.wish,
            self.facing(),
            ctx.view.forward,
            true,
        );
        let drift = match foe {
            Some(foe) if foe.gap(self.pos) < 3.6 => {
                let to = flat(foe.center - self.pos);
                self.face_now(to);
                to.normalize_or_zero() * ((foe.gap(self.pos) - 0.45) * 7.0).clamp(0.0, 11.0)
            }
            _ => ctx.controls.wish * 3.0,
        };
        let level = damp_vec3(flat(self.vel), drift, 14.0, ctx.dt);
        let fall = if self.time < t::PLUNGE_HANG {
            1.2
        } else {
            -t::PLUNGE_SPEED
        };
        self.vel = level + Vec3::Y * fall;
        let delta = self.vel * ctx.dt;
        // Falls through bodies: the shock decides, not a collision with a head.
        let out = motor::slide(
            ctx.physics,
            self.stance,
            self.pos,
            delta,
            false,
            group::WALKABLE,
        );
        self.pos = out.feet;
        let Some(ground) = motor::probe(ctx.physics, self.stance, self.pos, 0.05, group::WALKABLE)
        else {
            return;
        };
        if fall > 0.0 {
            return;
        }
        self.pos.y = ground.height;
        self.ground = Some(ground);
        self.vel = Vec3::ZERO;
        self.last_wall = None;
        self.enter(State::Plunge { landed: true });
        let surface = self.surface_below(ctx);
        ctx.events.push(GameEvent::Land {
            pos: self.pos,
            surface,
            impact: 0.75,
        });
        ctx.events.push(GameEvent::SwordSwing {
            pos: self.pos,
            dir: Vec3::NEG_Y,
            combo: 3,
            heavy: true,
        });
    }

    // --- Takedown -----------------------------------------------------------------------------

    fn takedown_target(&self, ctx: &Ctx) -> Option<Foe> {
        // In a crowd the stick says who: a takedown must not steal the way to the next one.
        let light = ctx.controls.peek(Buttons::LIGHT, t::ATTACK_BUFFER);
        let stick = if light {
            self.lit_towards(ctx)
        } else {
            ctx.controls.meant(Buttons::INTERACT)
        };
        let meant = (self.crowded && stick.length() > aim::STEERED).then_some(stick);
        let whom = meant
            .filter(|_| light)
            .and_then(|stick| self.lit_at(ctx, stick))
            .map(|f| f.id);
        let ahead = if ctx.controls.wish.length() > 0.3 {
            ctx.controls.wish
        } else {
            self.facing()
        };
        ctx.foes
            .iter()
            .filter(|f| (f.unaware || f.open) && !f.juggled)
            .filter(|f| self.style == CombatStyle::Sword || f.can_knock_out(self.pos))
            .filter(|f| {
                let gap = f.gap(self.pos);
                let to = flat(f.center - self.pos);
                gap < t::TAKEDOWN_RANGE
                    && match (whom, meant) {
                        (Some(id), _) => f.id == id,
                        (None, Some(stick)) => to.angle_between(stick) < TAKEDOWN_CONE,
                        _ => gap < 0.8 || to.angle_between(ahead) < 1.2,
                    }
                    && (f.feet.y - self.pos.y).abs() < 1.4
                    && ctx.physics.clear(self.center(), f.center, group::OPAQUE)
            })
            .min_by(|a, b| a.gap(self.pos).total_cmp(&b.gap(self.pos)))
            .copied()
    }

    fn start_takedown(&mut self, ctx: &mut Ctx, foe: Foe) {
        let dir = flat(foe.center - self.pos).normalize_or(self.facing());
        let to = (foe.feet - dir * (foe.radius + 0.78)).with_y(self.pos.y);
        self.combo.serial += 1;
        self.combo.next = 0;
        self.combo.riposte = 0.0;
        self.stance = Stance::STAND;
        ctx.controls.stand_up();
        self.face_now(dir);
        self.grabbed = Some(Grip::Seize {
            id: foe.id,
            facing: if foe.unaware { foe.facing } else { -dir },
        });
        let knockout = self.style == CombatStyle::Unarmed;
        self.enter(State::Takedown(Takedown {
            knockout,
            foe: foe.id,
            from: self.pos,
            to,
            dir,
        }));
        if knockout {
            return;
        }
        ctx.events.push(GameEvent::SwordSwing {
            pos: self.center(),
            dir,
            combo: 3,
            heavy: true,
        });
    }

    pub(super) fn takedown_step(&mut self, ctx: &mut Ctx, down: Takedown) {
        if self.try_actions(ctx) {
            return;
        }
        // Covers the last metre in the first moments, along the ground.
        let approach = (0.16f32).min(TAKEDOWN_CUT.contact * 0.6);
        let speed = if self.time < approach {
            flat(down.to - down.from).length() / approach
        } else {
            0.0
        };
        let travel = flat(down.to - self.pos).normalize_or_zero();
        self.vel = travel * speed.min(self.safe_speed(ctx, travel));
        self.walk(ctx);
        if !matches!(self.state, State::Takedown(_)) {
            return;
        }
        self.face_now(down.dir);
        let window = TAKEDOWN_CUT.contact..TAKEDOWN_CUT.contact + t::CUT_WINDOW;
        if window.contains(&self.time) {
            self.strike = Some(Strike {
                kind: StrikeKind::Takedown(down.foe),
                cut: &TAKEDOWN_CUT,
                feet: self.pos,
                dir: down.dir,
                serial: self.combo.serial,
                bonus: 1.0,
            });
        }
        if self.time >= t::TAKEDOWN_TIME {
            self.resume();
        }
    }

    // --- Altar --------------------------------------------------------------------------------

    /// Takes the weapons out of the altar. Reaching for them with the attack button works too.
    fn try_altar(&mut self, ctx: &mut Ctx) -> bool {
        let twins = self.arms.sword && !self.arms.pistols;
        if (!twins && !ctx.level.sword_in_altar) || !self.grounded() {
            return false;
        }
        let altar = if twins {
            slm_level::PISTOL_ALTAR
        } else {
            slm_level::layout().altar
        };
        let to = flat(altar - self.pos);
        let asked = ctx.controls.peek(Buttons::INTERACT, crate::input::BUFFER)
            || ctx.controls.peek(Buttons::LIGHT, crate::input::BUFFER);
        if !asked || to.length() > ALTAR_REACH || (altar.y - self.pos.y).abs() > 1.6 {
            return false;
        }
        ctx.controls.take(Buttons::INTERACT);
        ctx.controls.take(Buttons::LIGHT);
        self.face_now(to);
        self.vel = Vec3::ZERO;
        self.stance = Stance::STAND;
        self.enter(if twins {
            State::TakePistols
        } else {
            State::TakeSword
        });
        true
    }

    pub(super) fn take_sword_step(&mut self, ctx: &mut Ctx) {
        let before = self.time - ctx.dt;
        let twins = matches!(self.state, State::TakePistols);
        if twins && before < TAKE_SWORD_GRAB && self.time >= TAKE_SWORD_GRAB {
            self.arms.pistols = true;
            ctx.events.push(GameEvent::Prop {
                pos: slm_level::PISTOL_ALTAR,
                sound: PropSound::AltarRelease,
            });
            ctx.events
                .push(GameEvent::PistolDraw { pos: self.center() });
        } else if before < TAKE_SWORD_GRAB && self.time >= TAKE_SWORD_GRAB {
            let altar = slm_level::layout().altar;
            self.equip_sword();
            ctx.level.sword_in_altar = false;
            *ctx.acts |= PlayerActs::TAKE_WEAPONS;
            ctx.events.push(GameEvent::Prop {
                pos: altar,
                sound: PropSound::AltarRelease,
            });
            ctx.events.push(GameEvent::SwordDraw { pos: self.center() });
        }
        if self.try_actions(ctx) {
            return;
        }
        let moving = !twins && ctx.controls.wish != Vec3::ZERO && self.time >= TAKE_SWORD_CUT;
        if self.time >= TAKE_SWORD_TIME || moving {
            return self.resume();
        }
        // Whoever asked from further away steps up while reaching out.
        let altar = if twins {
            slm_level::PISTOL_ALTAR
        } else {
            slm_level::layout().altar
        };
        let to = flat(altar - self.pos);
        let missing = (to.length() - ALTAR_ARM).max(0.0);
        self.vel = if self.time < TAKE_SWORD_GRAB {
            to.normalize_or_zero() * (missing * 9.0).min(3.2)
        } else {
            Vec3::ZERO
        };
        self.walk(ctx);
    }

    pub(super) fn face_now(&mut self, dir: Vec3) {
        if dir.length_squared() > 1e-4 {
            self.yaw = yaw_of(dir);
        }
    }
}
