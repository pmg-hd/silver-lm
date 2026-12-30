//! Jumps and falls.

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{approach, flat};
use slm_core::view::SwitchAttack;
use slm_level::metrics;

use super::{Cancel, Ctx, Player, State};
use crate::motor::{self, Ground, Stance};
use crate::physics::group;

pub(super) const FLIP_TIME: f32 = 0.56;
const FLIP_DISTANCE: f32 = 2.1;
const TERMINAL_SPEED: f32 = 42.0;
/// Extra gravity while rising after the button was let go: short presses make short hops.
const CUT_GRAVITY: f32 = 2.4;
const AIR_CONTROL: f32 = 21.0;
/// Length of the take-off pose.
pub(super) const TAKE_OFF: f32 = 0.14;

#[derive(Clone, Copy, Debug, Default)]
pub struct Air {
    /// Left the ground by jumping; the height still depends on the button.
    pub jumped: bool,
    /// Height is out of the player's hands (boosts, beam releases).
    pub thrown: bool,
    /// Seconds during which the stick has little say, so a push off a wall is not cancelled by
    /// the direction that was being held.
    pub committed: f32,
}

impl Player {
    pub(super) fn backflipping(&self) -> bool {
        self.switch_attack == Some(SwitchAttack::Backflip)
    }

    /// Only commit to the backward shot on a clear arc with stable ground behind
    /// her. Otherwise the same input stays a normal shot from the hip.
    pub(super) fn try_backflip(&mut self, ctx: &mut Ctx) {
        if !self.can_stand(ctx) || self.depth > 0.0 || ctx.controls.pressed(Buttons::JUMP) {
            return;
        }
        let Some((target, _)) =
            crate::combat::aim::for_pistols(ctx.foes, ctx.view, None, true, |p| {
                ctx.physics.clear(self.center(), p, group::OPAQUE)
            })
        else {
            return;
        };
        let facing = target.toward(self.pos);
        let back = -facing * FLIP_DISTANCE;
        let lift = metrics::GRAVITY * FLIP_TIME * 0.5;
        for sample in 1..=8 {
            let k = sample as f32 / 8.0;
            let at = self.pos + back * k;
            let feet = at + Vec3::Y * (lift * FLIP_TIME * k * (1.0 - k));
            let safe = motor::probe(ctx.physics, Stance::STAND, at, 0.3, group::WALKABLE)
                .is_some_and(|g| g.walkable() && (g.height - at.y).abs() < 0.18);
            if !safe
                || !motor::fits(
                    ctx.physics,
                    Stance::STAND,
                    feet,
                    group::WALKABLE | group::BODY,
                )
            {
                return;
            }
        }
        let surface = self.surface_below(ctx);
        self.face_now(facing);
        self.vel = back / FLIP_TIME + Vec3::Y * lift;
        self.take_off(
            ctx,
            Air {
                thrown: true,
                ..Air::default()
            },
        );
        self.switch_attack = Some(SwitchAttack::Backflip);
        ctx.events.push(GameEvent::Jump {
            pos: self.pos,
            surface,
        });
    }

    /// Jumps if the button is buffered and there is ground, or was a moment ago.
    pub(super) fn try_jump(&mut self, ctx: &mut Ctx) -> bool {
        let supported = self.grounded() || self.coyote > 0.0;
        if !supported
            || !ctx.controls.peek(Buttons::JUMP, crate::input::BUFFER)
            || !self.can_stand(ctx)
        {
            return false;
        }
        ctx.controls.take(Buttons::JUMP);
        let wish = ctx.controls.wish;
        let mut run = flat(self.vel);
        // A standing jump still goes where the stick points.
        if wish.length() > 0.3 && run.length() < 3.2 {
            run = wish.normalize() * 3.2;
        }
        self.vel = run + Vec3::Y * metrics::JUMP_SPEED;
        let surface = self.surface_below(ctx);
        self.take_off(
            ctx,
            Air {
                jumped: true,
                ..Air::default()
            },
        );
        ctx.events.push(GameEvent::Jump {
            pos: self.pos,
            surface,
        });
        self.air_step(
            ctx,
            Air {
                jumped: true,
                ..Air::default()
            },
        );
        true
    }

    /// Leaves the ground with the velocity already set.
    pub(super) fn take_off(&mut self, ctx: &Ctx, air: Air) {
        if matches!(self.state, State::Slide(_)) {
            self.slide_rest = 0.35;
        }
        self.ground = None;
        self.coyote = 0.0;
        if motor::fits(ctx.physics, Stance::STAND, self.pos, group::WALKABLE) {
            self.stance = Stance::STAND;
        }
        self.enter(State::Air(air));
    }

    pub(super) fn air_step(&mut self, ctx: &mut Ctx, air: Air) {
        let dt = ctx.dt;
        if self.coyote > 0.0 && self.try_jump(ctx) {
            return;
        }
        let open = self.cancels();
        if (open.contains(Cancel::GUARD) && self.try_guard(ctx))
            || (open.contains(Cancel::ATTACK) && self.try_air_attack(ctx))
        {
            return;
        }
        if self.stance != Stance::STAND && self.can_stand(ctx) {
            self.stance = Stance::STAND;
        }

        let rising = self.vel.y > 0.0;
        let cut = air.jumped
            && !air.thrown
            && rising
            && self.time > 0.04
            && !ctx.controls.held(Buttons::JUMP);
        let gravity = metrics::GRAVITY
            * match (rising, cut) {
                (true, true) => CUT_GRAVITY,
                (true, false) => 1.0,
                (false, _) => metrics::FALL_GRAVITY_SCALE,
            };
        let flipping = self.backflipping();
        let gravity = if flipping {
            metrics::GRAVITY
        } else {
            gravity * self.float_factor(dt)
        };
        // Trapezoidal step so the jump height matches the metrics exactly.
        let start = self.vel.y;
        self.vel.y = (start - gravity * dt).max(-TERMINAL_SPEED);
        let lift = (start + self.vel.y) * 0.5;

        let grip = if self.time < air.committed { 0.25 } else { 1.0 };
        if !flipping {
            self.air_control(ctx, AIR_CONTROL * grip);
        }
        let wish = ctx.controls.wish;
        let facing = if wish.length() > 0.2 && self.speed() < 4.0 {
            wish
        } else {
            flat(self.vel)
        };
        if self.guns.raised {
            self.face(self.guns.direction(), 22.0, dt);
        } else if !flipping && (wish.length() > 0.2 || self.speed() > 3.0) {
            self.face(facing, 9.0, dt);
        }

        let before = self.pos;
        let delta = flat(self.vel) * dt + Vec3::Y * lift * dt;
        let fall = -self.vel.y;
        let mask = group::WALKABLE | group::BODY;
        let out = motor::slide(ctx.physics, self.stance, self.pos, delta, false, mask);
        self.pos = out.feet;
        self.vel = out.clip(self.vel);
        self.blocked = out.wall().copied();

        if self.vel.y <= 0.5 && self.touch_down(ctx, fall) {
            return;
        }
        if flipping && self.time < FLIP_TIME {
            return;
        }
        self.switch_attack = None;
        if self.ledge_rest == 0.0 && self.try_ledge(ctx) {
            return;
        }
        if self.time > 0.07 && self.try_wall_run(ctx) {
            return;
        }

        // Wedged somewhere the probe cannot see: call it ground rather than hang forever.
        if self.pos.distance(before) < 0.15 * dt {
            self.stuck_time += dt;
            if self.stuck_time > 0.3 {
                self.vel = Vec3::ZERO;
                self.stuck_time = 0.0;
                self.pos = motor::unstick(ctx.physics, self.stance, self.pos, mask);
                self.coyote = 0.5;
            }
        } else {
            self.stuck_time = 0.0;
        }
    }

    /// Steers without ever taking away speed gained by other moves, unless asked to.
    fn air_control(&mut self, ctx: &Ctx, rate: f32) {
        let current = flat(self.vel);
        let wish = ctx.controls.wish;
        let speed = current.length();
        let target = if wish.length() > 0.15 {
            let along = if speed > 0.1 {
                wish.normalize().dot(current / speed)
            } else {
                1.0
            };
            let top = if along > 0.2 {
                speed.max(metrics::RUN_SPEED * wish.length())
            } else {
                metrics::RUN_SPEED
            };
            wish.normalize() * top
        } else {
            current.normalize_or_zero() * approach(speed, 0.0, 2.5 * ctx.dt)
        };
        let next = current + (target - current).clamp_length_max(rate * ctx.dt);
        self.vel = next + Vec3::Y * self.vel.y;
    }

    /// Free flight of moves that keep their own state. Ground at the feet is noticed, and what it
    /// means is up to the move: the speed of the fall is returned in that step.
    pub(super) fn tumble(&mut self, ctx: &Ctx, gravity: f32) -> Option<f32> {
        let start = self.vel.y;
        self.vel.y = (start - gravity * ctx.dt).max(-TERMINAL_SPEED);
        let lift = (start + self.vel.y) * 0.5;
        let delta = (flat(self.vel) + Vec3::Y * lift) * ctx.dt;
        let mask = group::WALKABLE | group::BODY;
        let out = motor::slide(ctx.physics, self.stance, self.pos, delta, false, mask);
        let fall = -self.vel.y;
        self.pos = out.feet;
        self.vel = out.clip(self.vel);
        (self.vel.y <= 0.5 && self.touch_ground(ctx).is_some()).then_some(fall.max(0.0))
    }

    /// Like [`Self::tumble`] for moves that simply end on the ground.
    pub(super) fn fly(&mut self, ctx: &mut Ctx, gravity: f32) {
        if let Some(fall) = self.tumble(ctx, gravity) {
            self.land(ctx, fall);
        }
    }

    /// Lands if there is walkable ground at the feet.
    pub(super) fn touch_down(&mut self, ctx: &mut Ctx, fall: f32) -> bool {
        let Some(ground) = self.touch_ground(ctx) else {
            return false;
        };
        if ground.walkable() {
            self.land(ctx, fall.max(0.0));
        } else {
            // Touching a steep face turns the fall into a slide.
            let along = self.vel.reject_from_normalized(ground.normal);
            self.vel = flat(along);
            self.start_slide(ctx, true);
        }
        true
    }

    /// Puts the feet on the ground if it is right there. Feet slightly under a lip are pulled up
    /// onto it, which quietly forgives jumps that fall a few centimetres short.
    fn touch_ground(&mut self, ctx: &Ctx) -> Option<Ground> {
        let ground = motor::probe(ctx.physics, self.stance, self.pos, 0.03, group::WALKABLE)?;
        let raised = Vec3::new(self.pos.x, ground.height, self.pos.z);
        if ground.normal.y < 0.35 || !motor::fits(ctx.physics, self.stance, raised, group::WALKABLE)
        {
            return None;
        }
        self.visual_offset.y = (self.visual_offset.y - (raised.y - self.pos.y)).clamp(-0.4, 0.4);
        self.pos = raised;
        self.ground = Some(ground);
        Some(ground)
    }
}
