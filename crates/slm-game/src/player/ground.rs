//! Moves with the feet on the ground.

use glam::{Quat, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{approach, flat, smoothstep, wrap_angle, yaw_of};
use slm_core::view::{CombatStyle, Motion};
use slm_level::metrics;

use super::{Air, Ctx, Player, State};
use crate::combat::{PlayerActs, tuning as t};
use crate::motor::{self, Stance};
use crate::physics::{ColliderKind, group};

/// Time after leaving an edge in which a jump still counts.
pub(super) const COYOTE: f32 = 0.12;
const DODGE_TIME: f32 = 0.36;
const DODGE_SPEED: f32 = 12.8;
/// Untouchable from the first instant; generous on purpose.
const DODGE_SAFE: f32 = 0.3;
const ROLL_TIME: f32 = 0.52;
/// Speed from which crouching turns into a slide: a full run is enough.
const SLIDE_FROM: f32 = 5.0;
/// Horizontal speed above the target bleeds off this fast (m/s²) so momentum survives a chain.
const MOMENTUM_BLEED: f32 = 8.0;

#[derive(Clone, Copy, Debug)]
pub struct Dodge {
    /// Ctrl always sidesteps. C commits to a roll or a shorter blade slide.
    pub motion: Option<Motion>,
    pub dir: Vec3,
    /// Direction relative to the body, x right, z backwards.
    pub local: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Slide {
    pub dir: Vec3,
    pub speed: f32,
    /// Set while the ground itself is too steep to stand on.
    pub steep: bool,
}

pub(super) enum Footing {
    Solid,
    Steep(Vec3),
    None,
}

impl Player {
    pub(super) fn ground_step(&mut self, ctx: &mut Ctx) {
        self.stance = Stance::STAND;
        if self.try_actions(ctx) || self.try_vault(ctx) {
            return;
        }
        if ctx.controls.crouch() {
            self.enter(State::Crouch);
            return self.crouch_step(ctx);
        }
        self.run(ctx, 1.0);
    }

    pub(super) fn crouch_step(&mut self, ctx: &mut Ctx) {
        self.stance = Stance::LOW;
        let can_stand = self.can_stand(ctx);
        if can_stand {
            if self.try_actions(ctx) {
                return;
            }
            if !ctx.controls.crouch() {
                self.enter(State::Ground);
                return self.run(ctx, 1.0);
            }
        }
        let target = ctx.controls.wish * metrics::CROUCH_SPEED;
        self.steer(target, ctx.dt);
        let forward = if self.guns.raised {
            self.guns.direction()
        } else {
            flat(self.vel)
        };
        self.face(forward, 12.0, ctx.dt);
        self.walk(ctx);
    }

    pub(super) fn land_step(&mut self, ctx: &mut Ctx, hard: bool) {
        if self.try_actions(ctx) {
            return;
        }
        let (length, lock) = if hard { (0.55, 0.2) } else { (0.22, 0.0) };
        let moving = ctx.controls.wish != Vec3::ZERO;
        if self.time >= length || (moving && self.time >= lock) || ctx.controls.crouch() {
            self.enter(State::Ground);
            return self.ground_step(ctx);
        }
        self.run(ctx, if hard { 0.25 } else { 1.0 });
    }

    pub(super) fn roll_step(&mut self, ctx: &mut Ctx, dir: Vec3, speed: f32) {
        self.stance = Stance::LOW;
        if self.can_stand(ctx) {
            if self.try_actions(ctx) {
                return;
            }
            if self.time >= ROLL_TIME {
                self.enter(State::Ground);
                return self.ground_step(ctx);
            }
        } else if self.time >= ROLL_TIME {
            self.enter(State::Crouch);
            return self.crouch_step(ctx);
        }
        // Pulling back brakes instead of bending the roll sideways.
        let wish = ctx.controls.wish;
        let against = wish.dot(dir) < -0.1 * wish.length();
        let dir = if against {
            dir
        } else {
            turn_towards(dir, wish, 4.0 * ctx.dt)
        };
        let speed = if against {
            approach(speed, 1.5, 30.0 * ctx.dt)
        } else {
            speed
        };
        let speed = speed.min(self.safe_speed(ctx, dir));
        self.state = State::Roll { dir, speed };
        self.vel = dir * speed;
        self.face(dir, 20.0, ctx.dt);
        self.walk(ctx);
    }

    /// Highest speed along `dir` that still stops before a deadly drop. A roll is an automatic
    /// move, so it must not be what throws her off a platform.
    pub(super) fn safe_speed(&self, ctx: &Ctx, dir: Vec3) -> f32 {
        const BRAKES: f32 = 42.0;
        const MARGIN: f32 = 0.35;
        let deadly = |ahead: f32| {
            let from = self.pos + dir * ahead + Vec3::Y * 0.8;
            ctx.physics
                .ray(from, Vec3::NEG_Y, 5.0, group::WALKABLE)
                .is_none()
        };
        let edge = (1..=6).map(|i| i as f32 * 0.25).find(|a| deadly(*a));
        edge.map_or(f32::MAX, |a| {
            (2.0 * BRAKES * (a - 0.25 - MARGIN).max(0.0)).sqrt()
        })
    }

    pub(super) fn dodge_step(&mut self, ctx: &mut Ctx, dodge: Dodge) {
        if self.try_actions(ctx)
            || (dodge.motion.is_none() && self.time > 0.08 && self.try_vault(ctx))
        {
            return;
        }
        let k = (self.time / DODGE_TIME).min(1.0);
        let exit = if self.sprinting(ctx.controls) {
            metrics::SPRINT_SPEED
        } else {
            metrics::RUN_SPEED * ctx.controls.wish.length().max(0.15)
        };
        let speed = if dodge.motion == Some(Motion::Slide) {
            9.6
        } else {
            DODGE_SPEED
        };
        let mut speed = speed + (exit - speed) * smoothstep(0.35, 1.0, k);
        if dodge.motion.is_some() {
            speed = speed.min(self.safe_speed(ctx, dodge.dir));
        }
        self.vel = dodge.dir * speed;
        if self.time >= DODGE_TIME {
            self.enter(State::Ground);
            return self.ground_step(ctx);
        }
        self.walk(ctx);
    }

    pub(super) fn slide_step(&mut self, ctx: &mut Ctx, mut slide: Slide) {
        self.stance = Stance::LOW;
        let headroom = self.can_stand(ctx);
        if headroom && self.try_actions(ctx) {
            return;
        }
        let normal = self.ground.map_or(Vec3::Y, |g| g.normal);
        let downhill = flat(normal);
        slide.dir = turn_towards(slide.dir, ctx.controls.wish, 2.2 * ctx.dt);
        if slide.steep {
            slide.dir = turn_towards(slide.dir, downhill, 5.0 * ctx.dt);
        }
        // Keeps its speed first, then friction bites; slopes push along.
        let friction = 13.0 * smoothstep(0.3, 0.9, self.time / metrics::SLIDE_TIME);
        let slope = downhill.dot(slide.dir) * metrics::GRAVITY * 0.8;
        slide.speed = (slide.speed + (slope - friction) * ctx.dt).min(14.0);
        if !headroom {
            // Never stops half way under something low.
            slide.speed = slide.speed.max(4.2);
        }
        self.vel = slide.dir * slide.speed;
        self.face(slide.dir, 18.0, ctx.dt);
        self.state = State::Slide(slide);

        let before = self.pos;
        self.walk(ctx);
        if !matches!(self.state, State::Slide(_)) {
            ctx.events.push(GameEvent::SlideEnd { pos: self.pos });
            return;
        }
        let travelled = flat(self.pos - before).length();
        let stopped = travelled < slide.speed * ctx.dt * 0.3;
        let spent = self.time > metrics::SLIDE_TIME && slope < 1.5 && !slide.steep;
        if stopped || slide.speed < 2.5 || (headroom && spent) {
            self.slide_rest = 0.35;
            ctx.events.push(GameEvent::SlideEnd { pos: self.pos });
            let low = !headroom || ctx.controls.crouch();
            self.enter(if low { State::Crouch } else { State::Ground });
        }
    }

    // --- Actions ------------------------------------------------------------------------------

    pub(super) fn try_dodge(&mut self, ctx: &mut Ctx) -> bool {
        let ready = self.dodge_rest == 0.0 || self.dodge_chain < 2;
        if !ready || !ctx.controls.take(Buttons::DODGE) {
            return false;
        }
        // A queued sidestep keeps its direction even if the stick has since returned to centre.
        let wish = ctx.controls.meant(Buttons::DODGE);
        self.dodge_from = self.pos;
        self.dodge_spent = false;
        *ctx.acts |= PlayerActs::DODGE;
        let steered = wish.length() > 0.2;
        if let Some(target) = ctx.foes.iter().find(|f| f.locked) {
            self.yaw = yaw_of(target.toward(self.pos));
        } else if steered {
            self.yaw = yaw_of(wish);
        }
        let contextual = ctx.controls.combat_dodge;
        let blade = contextual && self.style == CombatStyle::Sword;
        let dir = if steered {
            wish.normalize()
        } else if contextual {
            // Sideways clears a frontal slam even when backing away would not.
            let side = self.facing().cross(Vec3::Y);
            if self.safe_speed(ctx, side) < 4.0 {
                -side
            } else {
                side
            }
        } else {
            -self.facing()
        };
        let motion = contextual.then_some(if blade {
            Motion::Slide
        } else {
            Motion::LandRoll
        });
        if contextual {
            self.face_now(dir);
        }
        let local = Quat::from_rotation_y(-self.yaw) * dir;
        self.dodge_chain += 1;
        self.dodge_rest = DODGE_TIME + if blade { 0.58 } else { 0.45 };
        self.invulnerable = if blade { 0.25 } else { DODGE_SAFE };
        self.stance = Stance::STAND;
        let dodge = Dodge { dir, local, motion };
        self.enter(State::Dodge(dodge));
        ctx.events.push(GameEvent::Dodge {
            pos: self.center(),
            perfect: false,
        });
        self.dodge_step(ctx, dodge);
        true
    }

    pub(super) fn try_slide(&mut self, ctx: &mut Ctx) -> bool {
        if self.speed() < SLIDE_FROM || !ctx.controls.take(Buttons::CROUCH) {
            return false;
        }
        ctx.controls.stand_up();
        self.start_slide(ctx, false);
        true
    }

    pub(super) fn start_slide(&mut self, ctx: &mut Ctx, steep: bool) {
        let speed = self.speed();
        let dir = flat(self.vel).try_normalize().unwrap_or(self.facing());
        // Chained slides keep momentum but do not add any.
        let boost = if self.slide_rest > 0.0 || steep {
            speed
        } else {
            speed.max(metrics::SLIDE_SPEED)
        };
        self.stance = Stance::LOW;
        self.enter(State::Slide(Slide {
            dir,
            speed: boost.max(3.0),
            steep,
        }));
        ctx.events.push(GameEvent::SlideStart { pos: self.pos });
    }

    // --- Movement -----------------------------------------------------------------------------

    pub(super) fn can_stand(&self, ctx: &Ctx) -> bool {
        motor::fits(ctx.physics, Stance::STAND, self.pos, group::WALKABLE)
    }

    /// Normal running at `scale` of the usual speed.
    fn run(&mut self, ctx: &mut Ctx, scale: f32) {
        let wish = ctx.controls.wish;
        let amount = wish.length();
        let armed = self.guns.aiming;
        let top = if armed {
            t::AIM_WALK_SPEED * amount
        } else if self.sprinting(ctx.controls) {
            metrics::SPRINT_SPEED
        } else if amount < 0.4 {
            metrics::WALK_SPEED * amount / 0.4
        } else {
            metrics::WALK_SPEED
                + (metrics::RUN_SPEED - metrics::WALK_SPEED) * smoothstep(0.4, 0.92, amount)
        };
        let scale = if self.drinking.is_some() {
            scale * 0.65
        } else {
            scale
        };
        let wading = 1.0 - 0.45 * (self.depth / 1.2).clamp(0.0, 1.0);
        self.steer(wish.normalize_or_zero() * top * scale * wading, ctx.dt);

        if self.guns.raised {
            // Strafes: the feet go one way and the pistols point another.
            self.face(self.guns.direction(), 22.0, ctx.dt);
            return self.walk(ctx);
        }
        // Circle a locked opponent. Sprinting still lets her break away at full speed.
        if !self.sprinting(ctx.controls)
            && let Some(target) = ctx.foes.iter().find(|f| f.locked)
        {
            self.face(target.toward(self.pos), 16.0, ctx.dt);
            return self.walk(ctx);
        }
        // Below jogging speed the body leads with the intention, above it follows the motion.
        let speed = self.speed();
        let heading = if speed < 2.0 { wish } else { flat(self.vel) };
        let rate = 20.0 - 9.0 * smoothstep(3.0, metrics::SPRINT_SPEED, speed);
        self.face(heading, rate, ctx.dt);
        self.walk(ctx);
    }

    /// Accelerates the horizontal velocity towards `target`: snappy starts, stops and reversals,
    /// softer at the top end, and extra speed from other moves decays instead of vanishing.
    fn steer(&mut self, target: Vec3, dt: f32) {
        let current = flat(self.vel);
        let (speed, top) = (current.length(), target.length());
        if top > 0.5 && speed > top && current.dot(target) > 0.5 * speed * top {
            let dir = turn_towards(current / speed, target, 8.0 * dt);
            self.vel = dir * approach(speed, top, MOMENTUM_BLEED * dt);
            return;
        }
        let rate = if top < 0.1 {
            36.0
        } else if current.dot(target) < 0.0 {
            62.0
        } else {
            58.0 - 34.0 * smoothstep(0.3, 1.0, speed / top)
        };
        let delta = target - current;
        self.vel = current + delta.clamp_length_max(rate * dt);
    }

    /// Moves along the ground with the current velocity and changes state when it ends.
    pub(super) fn walk(&mut self, ctx: &mut Ctx) {
        let was_grounded = self.grounded();
        match self.follow_ground(ctx) {
            Footing::Solid => {
                if let State::Slide(slide) = &mut self.state {
                    slide.steep = false;
                }
                self.stuck_time = 0.0;
                self.stride_step(ctx);
            }
            Footing::Steep(normal) => {
                // Short steep bits are walked over; insisting turns into a slide.
                self.stuck_time += ctx.dt;
                let downhill = flat(normal).normalize_or_zero();
                if let State::Slide(slide) = &mut self.state {
                    slide.steep = true;
                } else if self.stuck_time > 0.06 {
                    self.vel = downhill * self.speed().max(3.0);
                    self.start_slide(ctx, true);
                }
            }
            Footing::None => {
                if was_grounded {
                    self.coyote = COYOTE;
                }
                self.vel.y = 0.0;
                let sliding = matches!(self.state, State::Slide(_));
                self.enter(State::Air(Air::default()));
                if sliding {
                    ctx.events.push(GameEvent::SlideEnd { pos: self.pos });
                }
            }
        }
    }

    /// Slides along walls and keeps the feet on the floor.
    fn follow_ground(&mut self, ctx: &Ctx) -> Footing {
        let mask = group::WALKABLE | group::BODY;
        let before = self.pos;
        let delta = flat(self.vel) * ctx.dt;
        let out = motor::slide(ctx.physics, self.stance, self.pos, delta, true, mask);
        self.blocked = out.wall().copied();
        self.vel = flat(out.clip(self.vel));
        self.pos = out.feet;

        let snap = metrics::STEP_HEIGHT;
        let Some(ground) = motor::probe(ctx.physics, self.stance, self.pos, snap, group::WALKABLE)
        else {
            self.ground = None;
            return Footing::None;
        };
        // A slab that already dropped is no floor any more.
        if let ColliderKind::Dynamic(id) = ctx.physics.info(ground.collider).kind
            && ctx.level.fall_speed(id) > 5.0
        {
            self.ground = None;
            return Footing::None;
        }
        let rise = ground.height - self.pos.y;
        if rise > 0.02 {
            let raised = Vec3::new(self.pos.x, ground.height, self.pos.z);
            if !motor::fits(ctx.physics, self.stance, raised, group::WALKABLE) {
                // A step under a low ceiling is a wall.
                self.pos = before;
                self.vel = Vec3::ZERO;
                return Footing::Solid;
            }
        }
        self.pos.y = ground.height;
        if rise.abs() > 0.045 {
            self.visual_offset.y = (self.visual_offset.y - rise).clamp(-0.45, 0.45);
        }
        self.ground = Some(ground);
        if ground.walkable() {
            Footing::Solid
        } else {
            Footing::Steep(ground.normal)
        }
    }

    /// Noise of her steps by distance walked. The ones the player hears come from the animation.
    fn stride_step(&mut self, ctx: &mut Ctx) {
        let speed = self.speed();
        if speed < 0.4
            || matches!(
                self.state,
                State::Slide(_) | State::Dodge(_) | State::Roll { .. }
            )
        {
            // The first step after resting comes early.
            self.stride = 0.6;
            return;
        }
        let length = if matches!(self.state, State::Crouch) {
            0.62
        } else {
            0.5 + 0.145 * speed
        };
        self.stride += speed * ctx.dt / length;
        if self.stride >= 1.0 {
            self.stride -= 1.0;
            let crouch = if matches!(self.state, State::Crouch) {
                0.35
            } else {
                1.0
            };
            let intensity = (0.2 + 0.095 * speed).min(1.0) * crouch;
            let surface = self.surface_below(ctx);
            ctx.events.push(GameEvent::Footstep {
                pos: self.pos,
                surface,
                intensity,
            });
        }
    }

    pub(super) fn surface_below(&self, ctx: &Ctx) -> slm_core::events::SurfaceKind {
        if self.depth > 0.05 {
            return slm_core::events::SurfaceKind::Water;
        }
        self.ground.map_or_else(Default::default, |g| {
            ctx.physics.surface(g.collider, self.pos)
        })
    }

    /// Touchdown after a flight; `fall` is the vertical speed on impact.
    pub(super) fn land(&mut self, ctx: &mut Ctx, fall: f32) {
        let speed = self.speed();
        let wish = ctx.controls.wish;
        let impact = (0.05 + (fall - 4.0) / 17.0).clamp(0.05, 1.0);
        let surface = self.surface_below(ctx);
        ctx.events.push(GameEvent::Land {
            pos: self.pos,
            surface,
            impact,
        });
        self.vel = flat(self.vel);
        self.last_wall = None;
        self.stride = 0.35;
        let along = wish.dot(self.vel) > 0.3 * speed * wish.length() && wish.length() > 0.3;
        let heavy = fall > 14.0;
        if speed > SLIDE_FROM && ctx.controls.crouch() && along {
            ctx.controls.take(Buttons::CROUCH);
            ctx.controls.stand_up();
            self.start_slide(ctx, false);
        } else if along && (heavy || (fall > 10.8 && speed > 6.2)) {
            let dir = self.vel.normalize();
            self.invulnerable = 0.3;
            self.enter(State::Roll {
                dir,
                speed: speed.clamp(6.0, 10.0),
            });
        } else if heavy {
            self.vel *= 0.25;
            self.enter(State::Land { hard: true });
        } else if along || speed > 3.0 {
            self.enter(State::Ground);
        } else {
            self.enter(State::Land { hard: false });
        }
    }
}

/// Rotates the horizontal unit vector `dir` towards `target` by at most `max` radians.
pub(super) fn turn_towards(dir: Vec3, target: Vec3, max: f32) -> Vec3 {
    if target.length_squared() < 1e-4 {
        return dir;
    }
    let delta = wrap_angle(yaw_of(target) - yaw_of(dir));
    Quat::from_rotation_y(delta.clamp(-max, max)) * dir
}

/// Fraction of the dodge already played.
pub(super) fn dodge_progress(time: f32) -> f32 {
    (time / DODGE_TIME).min(1.0)
}

pub(super) fn roll_progress(time: f32) -> f32 {
    (time / ROLL_TIME).min(1.0)
}
