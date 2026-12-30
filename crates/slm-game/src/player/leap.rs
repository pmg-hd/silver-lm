//! Leaps from one enemy to the next.
//!
//! A leap is planned once, at the press: who, where she lands and that nothing is on the way. From
//! then on she steers to that place, so a step never moves her farther than her speed allows,
//! whatever happens to him meanwhile. She pushes off in the very step of the press.

use glam::{Quat, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{damp_vec3, flat, wrap_angle, yaw_of};
use slm_core::view::{ActorId, LeapStyle};
use slm_level::metrics;

use super::{Ctx, Player, State, depth_at};
use crate::combat::aim::{self, Foe};
use crate::combat::tuning as t;
use crate::combat::{PlayerActs, Strike, StrikeKind};
use crate::input::{BUFFER, LATE_STICK};
use crate::motor::{self, Stance};
use crate::physics::group;

/// Seconds on the ground before she takes off. The same for every leap of a style: together with
/// [`flight`] they place take-off and landing in the animation.
pub const fn drive(style: LeapStyle) -> f32 {
    match style {
        LeapStyle::Spin | LeapStyle::Over => 0.10,
        LeapStyle::Flip => 0.12,
    }
}

/// Seconds in the air.
pub const fn flight(style: LeapStyle) -> f32 {
    match style {
        LeapStyle::Spin => 0.24,
        LeapStyle::Flip | LeapStyle::Over => 0.46,
    }
}

/// Sides of him where she may come down, away from the straight way.
const RING: [f32; 5] = [0.0, 0.61, -0.61, 1.22, -1.22];
/// She keeps this far from the axis of everybody else on the way.
const CLEAR: f32 = 0.7;
/// She follows him until this long before she lands, and no farther than this.
const AIM_UNTIL: f32 = 0.12;
const AIM_SHIFT: f32 = 0.8;
/// Share of the speed of the flight she already has when she leaves the floor.
const PUSH_OFF: f32 = 0.45;
const TOP_SPEED: f32 = 24.0;
/// The blade is heard this long before it lands.
const SWISH: f32 = 0.07;

/// Drive on the ground, flight, contact and settling.
#[derive(Clone, Copy, Debug)]
pub struct Leap {
    pub(super) sword: bool,
    pub style: LeapStyle,
    pub target: ActorId,
    /// Where she takes off and where she comes down.
    pub from: Vec3,
    pub to: Vec3,
    /// Seconds on the ground before she takes off, and in the air.
    pub drive: f32,
    pub flight: f32,
    /// The place she lands at, as seen from him, and where it was at first.
    beside: Vec3,
    first: Vec3,
    /// The player gave no direction at the press.
    blind: bool,
    /// The feet are down again.
    landed: bool,
    /// A perfect parry may be answered across the circle.
    pub(super) bonus: f32,
}

impl Leap {
    pub fn contact(&self) -> f32 {
        self.drive + self.flight
    }

    /// Untouchable, and out of reach of the player: between take-off and landing.
    pub fn airborne(&self, time: f32) -> bool {
        (self.drive..self.contact()).contains(&time)
    }

    /// The middle of the one she is going to.
    pub fn eyes_on(&self) -> Vec3 {
        self.to - self.beside
    }

    pub fn progress(&self, time: f32) -> f32 {
        (time / (self.contact() + t::LEAP_SETTLE)).min(1.0)
    }
}

impl Player {
    /// Farthest gap she leaps over now.
    fn leap_range(&self) -> f32 {
        t::LEAP_RANGE[usize::from(self.flow.links() >= t::LEAP_LINKS)]
    }

    /// Starts a leap when the player means somebody out of reach of a plain cut, in a crowd.
    /// Consumes the press only if it does. Otherwise [`super::Combo::meant`] tells the plain cut
    /// who it is for.
    pub(super) fn try_leap(&mut self, ctx: &mut Ctx) -> bool {
        self.combo.meant = None;
        if !self.crowded || self.depth > 0.5 {
            return false;
        }
        let stick = self.lit_towards(ctx);
        let Some(mut leap) = self.choose_leap(ctx, stick) else {
            return false;
        };
        ctx.controls.take_within(Buttons::LIGHT, t::ATTACK_BUFFER);
        ctx.controls.stand_up();
        leap.bonus = self.combo.take_riposte();
        self.combo.launched = false;
        self.stance = Stance::STAND;
        *ctx.acts |= PlayerActs::LIGHT;
        self.enter(State::Leap(leap));
        self.leap_step(ctx, leap);
        true
    }

    /// The direction of the light attack that is about to start. A press that had to wait for the
    /// end of a move follows the stick if it still points somewhere: that is the newer wish.
    pub(super) fn lit_towards(&self, ctx: &Ctx) -> Vec3 {
        let waited = ctx.controls.since(Buttons::LIGHT) > BUFFER;
        if waited && ctx.controls.wish.length() > aim::STEERED {
            ctx.controls.wish
        } else {
            ctx.controls.meant(Buttons::LIGHT)
        }
    }

    /// Who the player means with it. Somebody pointed at in flight is the one who was in that
    /// direction at the press, not whoever is there once she has landed somewhere else.
    pub(super) fn lit_at(&self, ctx: &Ctx, stick: Vec3) -> Option<Foe> {
        let (last, range) = (self.flow.last(), self.leap_range());
        let from = |feet| aim::for_crowd(ctx.foes, feet, stick, ctx.view.forward, range, last);
        let waited = stick == ctx.controls.meant(Buttons::LIGHT) && stick != Vec3::ZERO;
        waited
            .then(|| from(self.lit_from))
            .flatten()
            .filter(|f| f.gap(self.pos) <= range)
            .or_else(|| from(self.pos))
    }

    fn choose_leap(&mut self, ctx: &Ctx, stick: Vec3) -> Option<Leap> {
        let mut foe = self.lit_at(ctx, stick)?;
        // Whoever stands in the way of the one she means is the one she meets.
        for _ in 0..3 {
            self.combo.meant = Some(foe.id);
            // The draw lunge can cover a wider gap without breaking into a leap.
            let reach = if self.arms.follow_up == Some(slm_core::view::SwitchAttack::LungeSlash) {
                t::MAGNET_RANGE
            } else {
                t::LEAP_FROM
            };
            if foe.gap(self.pos) <= reach {
                return None;
            }
            match self.plan_leap(ctx, &foe) {
                Ok(mut leap) => {
                    leap.blind = stick.length() <= aim::STEERED;
                    return Some(leap);
                }
                Err(Some(blocker)) => foe = blocker,
                Err(None) => return None,
            }
        }
        None
    }

    /// A way to him that touches nobody else, or whoever stands in it.
    fn plan_leap(&self, ctx: &Ctx, foe: &Foe) -> Result<Leap, Option<Foe>> {
        let style = if foe.gap(self.pos) < t::LEAP_FLIP {
            LeapStyle::Spin
        } else {
            LeapStyle::Flip
        };
        let (drive, flight) = (drive(style), flight(style));
        // Where he will be when she arrives, if he goes on as he does.
        let world = (drive + flight) * crate::STEP / ctx.dt;
        let ahead = (flat(foe.velocity) * world).clamp_length_max(AIM_SHIFT);
        let there = foe.feet + ahead;
        let back = flat(self.pos - there).normalize_or(-foe.toward(self.pos));
        let ring = foe.radius + t::STANDOFF;
        for turn in RING {
            let beside = Quat::from_rotation_y(turn) * back * ring;
            let Some(to) = self.landing(ctx, there + beside) else {
                continue;
            };
            if !self.way_is_free(ctx, to, drive, flight)
                || self.blocker(ctx, foe, to, world).is_some()
            {
                continue;
            }
            return Ok(Leap {
                sword: self.style == slm_core::view::CombatStyle::Sword,
                style,
                target: foe.id,
                from: self.pos,
                to,
                drive,
                flight,
                beside,
                first: to,
                blind: false,
                landed: false,
                bonus: 1.0,
            });
        }
        Err(self.blocker(ctx, foe, there + back * ring, world))
    }

    /// Firm, dry and roomy ground at `spot`, a little higher or lower.
    fn landing(&self, ctx: &Ctx, spot: Vec3) -> Option<Vec3> {
        let ground = motor::probe(ctx.physics, Stance::STAND, spot, 0.9, group::WALKABLE)?;
        let to = spot.with_y(ground.height);
        let good = ground.walkable()
            && depth_at(to) < 0.5
            && motor::fits(ctx.physics, Stance::STAND, to, group::WALKABLE);
        good.then_some(to)
    }

    fn way_is_free(&self, ctx: &Ctx, to: Vec3, drive: f32, flight: f32) -> bool {
        (1..=6).all(|i| {
            let s = i as f32 / 7.0;
            let share = drive / (drive + flight);
            let up = arc(((s - share) / (1.0 - share)).max(0.0), flight);
            let feet = self.pos.lerp(to, s) + Vec3::Y * up;
            motor::fits(ctx.physics, Stance::STAND, feet, group::WALKABLE)
        })
    }

    /// The first body that somebody on her way from here to `to` would touch.
    fn blocker(&self, ctx: &Ctx, target: &Foe, to: Vec3, seconds: f32) -> Option<Foe> {
        let way = flat(to - self.pos);
        let others = ctx
            .foes
            .iter()
            .filter(|f| f.id != target.id && !f.flying)
            .filter(|f| (f.feet.y - self.pos.y).abs() < 2.0);
        others
            .filter_map(|f| {
                let start = flat(f.center - self.pos).length();
                // Whoever already leans on her is no obstacle unless she goes through him.
                let clear = CLEAR.min(start - 0.05);
                (0..=12)
                    .map(|i| i as f32 / 12.0)
                    .find(|s| {
                        let feet = self.pos + way * *s;
                        let now = flat(f.center - feet);
                        let then = now + flat(f.velocity) * seconds * *s;
                        now.length().min(then.length()) < clear
                    })
                    .map(|s| (s, *f))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, f)| f)
    }

    pub(super) fn leap_step(&mut self, ctx: &mut Ctx, mut leap: Leap) {
        // What is pressed on the way comes out when she lands.
        ctx.controls.keep(self.time);
        if self.try_actions(ctx) {
            return;
        }
        let late = ctx.controls.meant(Buttons::LIGHT);
        if leap.blind && self.time <= LATE_STICK && late.length() > aim::STEERED {
            leap.blind = false;
            if let Some(better) = self.choose_leap(ctx, late) {
                leap = Leap {
                    sword: leap.sword,
                    bonus: leap.bonus,
                    ..better
                };
            }
        }
        let foe = ctx.foes.iter().find(|f| f.id == leap.target).copied();
        let left = leap.contact() - (self.time - ctx.dt);
        if let Some(foe) = &foe
            && left > AIM_UNTIL
        {
            self.follow(ctx, &mut leap, foe, left);
        }
        // She faces him well before she lands: there is time for the head to come first.
        let to_him = foe.map_or(leap.to - leap.beside, |f| f.feet) - self.pos;
        let turn = wrap_angle(yaw_of(to_him) - self.yaw);
        let until = (leap.drive + leap.flight * 0.4 - self.time).max(ctx.dt);
        self.yaw = wrap_angle(self.yaw + turn * (ctx.dt / until).min(1.0));

        self.state = State::Leap(leap);
        if self.time < leap.drive {
            return self.push_off(ctx, &leap);
        }
        if !leap.landed {
            if self.time - ctx.dt < leap.drive {
                leap.from = self.pos;
                self.ground = None;
                self.coyote = 0.0;
                ctx.events.push(GameEvent::Leap {
                    pos: self.center(),
                    dir: flat(leap.to - self.pos).normalize_or(self.facing()),
                });
            }
            let swish = leap.contact() - SWISH;
            if self.time >= swish && self.time - ctx.dt < swish {
                if leap.sword {
                    let dir = self.facing();
                    ctx.events.push(GameEvent::SwordSwing {
                        pos: self.center() + dir * 0.6,
                        dir,
                        combo: 2,
                        heavy: false,
                    });
                } else {
                    ctx.events.push(GameEvent::MeleeSwing { combo: 2 });
                }
            }
            self.glide(ctx, &mut leap, left);
            self.state = State::Leap(leap);
            if self.time < leap.contact() {
                return;
            }
            if !self.touch(ctx, &mut leap) {
                return self.resume();
            }
        }
        self.settle(ctx, &leap);
    }

    /// The place next to him goes where he goes, if there is still ground and room there.
    fn follow(&self, ctx: &Ctx, leap: &mut Leap, foe: &Foe, left: f32) {
        let world = (left - AIM_UNTIL * 0.5) * crate::STEP / ctx.dt;
        let ahead = (flat(foe.velocity) * world).clamp_length_max(AIM_SHIFT);
        let wanted = foe.feet + ahead + leap.beside - leap.first;
        let shift = flat(wanted).clamp_length_max(AIM_SHIFT);
        if let Some(to) = self.landing(ctx, leap.first + shift)
            && (to.y - leap.first.y).abs() < 0.5
            && self.blocker(ctx, foe, to, world).is_none()
        {
            leap.to = to;
        }
    }

    /// The last step on the ground already goes where she goes.
    fn push_off(&mut self, ctx: &mut Ctx, leap: &Leap) {
        let way = flat(leap.to - self.pos);
        let speed = (way.length() / leap.flight * PUSH_OFF).min(TOP_SPEED);
        let left = (leap.drive - self.time + ctx.dt).max(ctx.dt);
        let wanted = way.normalize_or(self.facing()) * speed;
        // Half of it at once: she has to be seen leaving with the press.
        let share = (2.0 * ctx.dt / left).clamp(0.16, 1.0);
        self.vel = flat(self.vel).lerp(wanted, share);
        let dir = self.vel.normalize_or_zero();
        self.vel = self.vel.clamp_length_max(self.safe_speed(ctx, dir));
        self.walk(ctx);
    }

    /// One step of the flight, `left` seconds before she lands.
    fn glide(&mut self, ctx: &mut Ctx, leap: &mut Leap, left: f32) {
        let dt = ctx.dt;
        let mut level = flat(leap.to - self.pos) / left.max(dt);
        if left > 0.06 {
            level += self.sidestep(ctx, leap, level);
        }
        level = level.clamp_length_max(TOP_SPEED);
        let s = ((self.time - leap.drive) / leap.flight).clamp(0.0, 1.0);
        let height = leap.from.y + (leap.to.y - leap.from.y) * s + arc(s, leap.flight);
        let delta = level * dt.min(left.max(dt)) + Vec3::Y * (height - self.pos.y);
        let before = self.pos;
        let out = motor::slide(
            ctx.physics,
            self.stance,
            self.pos,
            delta,
            false,
            group::WALKABLE,
        );
        self.pos = out.feet;
        self.vel = (self.pos - before) / dt;
        self.ground = None;
    }

    /// Somebody walked into her way: she bends around him.
    fn sidestep(&self, ctx: &Ctx, leap: &Leap, going: Vec3) -> Vec3 {
        let dir = going.normalize_or_zero();
        let push: Vec3 = ctx
            .foes
            .iter()
            .filter(|f| f.id != leap.target && !f.flying)
            .map(|f| {
                let away = flat(self.pos - f.center);
                let distance = away.length();
                let ahead = away.dot(dir) < 0.2;
                let need = if ahead {
                    (0.95 - distance).max(0.0)
                } else {
                    0.0
                };
                let side = away.reject_from_normalized(dir);
                side.normalize_or(dir.cross(Vec3::Y)) * need * 24.0
            })
            .filter(|p| p.is_finite())
            .sum();
        push.clamp_length_max(6.0)
    }

    /// Feet on the floor, softly. False if there is none.
    fn touch(&mut self, ctx: &mut Ctx, leap: &mut Leap) -> bool {
        self.pos = motor::unstick(ctx.physics, self.stance, self.pos, group::WALKABLE);
        self.ground = motor::probe(ctx.physics, self.stance, self.pos, 0.35, group::WALKABLE);
        let Some(ground) = self.ground else {
            return false;
        };
        self.pos.y = ground.height;
        self.last_wall = None;
        leap.landed = true;
        self.combo.serial += 1;
        // The next plain cut goes on from here.
        self.combo.next = 1;
        self.state = State::Leap(*leap);
        let surface = self.surface_below(ctx);
        ctx.events.push(GameEvent::Land {
            pos: self.pos,
            surface,
            impact: 0.06,
        });
        // She arrives with some of her speed and gives it to the blade.
        self.vel = (flat(self.vel) * 0.3).clamp_length_max(4.0);
        true
    }

    /// The cut, and the knees that take the landing.
    fn settle(&mut self, ctx: &mut Ctx, leap: &Leap) {
        let since = self.time - leap.contact();
        self.vel = damp_vec3(flat(self.vel), Vec3::ZERO, 16.0, ctx.dt);
        self.walk(ctx);
        if !matches!(self.state, State::Leap(_)) {
            return;
        }
        if since < t::CUT_WINDOW {
            self.strike = Some(Strike {
                kind: StrikeKind::Leap,
                cut: &t::LEAP,
                feet: self.pos,
                dir: self.facing(),
                serial: self.combo.serial,
                bonus: leap.bonus,
            });
        }
        let moving = ctx.controls.wish.length() > aim::STEERED && since >= t::LEAP_FREE;
        if since >= t::LEAP_SETTLE || moving {
            self.resume();
        }
    }
}

/// Height of a flight of `seconds` at the share `s` of it.
fn arc(s: f32, seconds: f32) -> f32 {
    0.5 * metrics::GRAVITY * seconds * seconds * s * (1.0 - s)
}
