//! Swimming, diving, oxygen and wetness.

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{approach, damp, flat, look_dir, smoothstep, yaw_forward, yaw_of};
use slm_level::{metrics, terrain};

use super::traverse::Ledge;
use super::{Air, Ctx, OXYGEN_TIME, Player, State};
use crate::motor::{self, Stance};
use crate::physics::group;

/// Feet this deep start swimming; shallower than `STAND_DEPTH` stands up again.
const SWIM_DEPTH: f32 = 1.3;
const STAND_DEPTH: f32 = 1.12;
/// Feet below the surface while floating, head and shoulders out.
const FLOAT_DEPTH: f32 = 1.42;
const SWIM_SPEED: f32 = 3.3;
const SWIM_SPRINT: f32 = 4.7;
const DIVE_SPEED: f32 = 3.9;
const DIVE_SPRINT: f32 = 5.4;
/// In Swim_Fwd_Loop both hands sweep widest at frame 24 of 40.
const STROKE_PULL: f32 = 0.60;

/// Complete breaststroke cycles per second. Ease out while treading water,
/// cruise at 36 per minute and cap the cadence on fast entries and knockback.
fn stroke_rate(speed: f32, cruise: f32) -> f32 {
    smoothstep(0.3, 0.8, speed) * (0.30 * (1.0 + speed / cruise)).min(0.75)
}

/// Seconds from empty to full lungs at the surface.
const BREATHE_TIME: f32 = 1.4;
/// Damage per second without air.
const DROWN_RATE: f32 = 0.22;
/// Seconds until she is dry again, in calm air.
const DRY_TIME: f32 = 50.0;

/// The canal is perched above the river and separated from it by a lock.
/// Restrict swimming to places where a bed and banks exist in the simulation.
pub fn depth_at(point: Vec3) -> f32 {
    if let Some(level) = slm_level::river::surface(point) {
        return level - point.y;
    }
    let water = slm_level::layout().water;
    let inside = (point.x - water.center.x).abs() < water.half_extent.x
        && (point.z - water.center.y).abs() < water.half_extent.y
        && terrain::inside(point.x, point.z);
    if inside && point.y > water.level - terrain::LAKE_DEPTH - 2.0 {
        water.level - point.y
    } else {
        -1.0
    }
}

impl Player {
    pub(super) fn swim_step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt;
        self.stance = Stance::STAND;
        if ctx.controls.take(Buttons::CROUCH) {
            ctx.controls.go_low();
            self.vel.y = -3.4;
            self.enter(State::Dive { deliberate: true });
            return self.dive_step(ctx, true);
        }
        if self.climb_ashore(ctx) {
            return;
        }
        if ctx.controls.take(Buttons::JUMP) {
            // Out of the water like a dolphin, high enough to catch a ledge.
            self.vel.y = 7.2;
            ctx.events.push(GameEvent::Jump {
                pos: self.pos,
                surface: slm_core::events::SurfaceKind::Water,
            });
            self.enter(State::Air(Air {
                jumped: true,
                thrown: true,
                committed: 0.0,
            }));
            return;
        }
        let wish = ctx.controls.wish;
        let top = if self.sprinting(ctx.controls) {
            SWIM_SPRINT
        } else {
            SWIM_SPEED
        };
        let rate = if wish == Vec3::ZERO { 2.2 } else { 4.5 };
        let level = flat(self.vel).lerp(wish * top, 1.0 - (-rate * dt).exp());
        // Buoyancy: a soft spring towards the floating line.
        let offset = self.depth - FLOAT_DEPTH;
        let vertical = self.vel.y + (offset * 38.0 - self.vel.y * 7.5) * dt;
        self.vel = level + Vec3::Y * vertical;
        self.face(
            if wish.length() > 0.2 {
                wish
            } else {
                Vec3::ZERO
            },
            5.5,
            dt,
        );
        self.drift(ctx);
        self.stroke_step(ctx);
        self.leave_water(ctx);
    }

    pub(super) fn dive_step(&mut self, ctx: &mut Ctx, mut deliberate: bool) {
        let dt = ctx.dt;
        self.stance = Stance::SWIM;
        // Three-dimensional steering: forward goes where the camera looks, but the usual slight
        // downward tilt of the picture still means "straight ahead".
        let stick = ctx.controls.stick;
        let tilt = ctx.view.pitch + 0.1;
        let pitch = tilt.signum() * (tilt.abs() - 0.2).max(0.0) * 1.2;
        let forward = look_dir(ctx.view.yaw, pitch);
        deliberate |= ctx.controls.crouch() || (stick.y > 0.5 && pitch < -0.35);
        self.state = State::Dive { deliberate };
        let right = yaw_forward(ctx.view.yaw - std::f32::consts::FRAC_PI_2);
        let mut wish = if stick.length() > 0.12 {
            forward * stick.y + right * stick.x
        } else {
            Vec3::ZERO
        };
        if ctx.controls.pressed(Buttons::JUMP) {
            ctx.controls.stand_up();
        }
        if ctx.controls.crouch() {
            wish.y -= 0.9;
        }
        if ctx.controls.held(Buttons::JUMP) {
            wish.y += 1.0;
        }
        let wish = wish.clamp_length_max(1.0);
        let top = if self.sprinting(ctx.controls) {
            DIVE_SPRINT
        } else {
            DIVE_SPEED
        };
        let rate = if wish.length() > 0.1 || !deliberate {
            3.6
        } else {
            1.7
        };
        // Lungs lift her gently when she stops fighting, and quickly after a splash.
        let mut target = wish * top;
        if !deliberate {
            target.y = target.y.max(3.0);
        } else if wish.y > -0.1 {
            target.y += 0.35;
        }
        self.vel = self.vel.lerp(target, 1.0 - (-rate * dt).exp());
        self.face(flat(wish), 4.5, dt);
        self.drift(ctx);
        self.stroke_step(ctx);

        let hips = self.depth - 0.9;
        let rising = self.vel.y > -0.4 && !ctx.controls.crouch();
        if hips < 0.55 && rising && self.time > 0.35 {
            self.enter(State::Swim);
        } else {
            self.leave_water(ctx);
        }
    }

    /// Gets out where the bank is too steep to wade: by swimming against it, or at once with jump.
    fn climb_ashore(&mut self, ctx: &mut Ctx) -> bool {
        let Some(dir) = ctx
            .controls
            .wish
            .try_normalize()
            .filter(|_| ctx.controls.wish.length() > 0.4)
        else {
            self.push_time = 0.0;
            return false;
        };
        let halted = self.time > 0.3 && self.vel.dot(dir) < 1.2;
        self.push_time = if halted { self.push_time + ctx.dt } else { 0.0 };
        let asked = ctx.controls.peek(Buttons::JUMP, crate::input::BUFFER);
        if !asked && self.push_time < 0.12 {
            return false;
        }
        let level = self.pos.y + self.depth;
        let over = (self.pos + dir * 0.4).with_y(level + 2.2);
        if !ctx
            .physics
            .clear(self.pos.with_y(level + 2.2), over, group::WALKABLE)
        {
            return false;
        }
        let shore = (0..=8).find_map(|i| {
            let hit = ctx.physics.ray(
                over + dir * (i as f32 * 0.25),
                Vec3::NEG_Y,
                2.7,
                group::WALKABLE,
            )?;
            let firm = hit.normal.y > motor::WALKABLE_NORMAL_Y + 0.05;
            (firm && motor::fits(ctx.physics, Stance::LOW, hit.point, group::WALKABLE))
                .then_some(hit.point)
        });
        let Some(to) = shore else { return false };
        ctx.controls.take(Buttons::JUMP);
        self.push_time = 0.0;
        self.yaw = yaw_of(dir);
        self.vel = Vec3::ZERO;
        let ledge = Ledge {
            edge: to - dir * 0.35,
            normal: -dir,
        };
        self.climb(ctx, ledge, to, 0.35 + 0.16 * (to.y - self.pos.y));
        true
    }

    fn drift(&mut self, ctx: &mut Ctx) {
        let mask = group::WALKABLE | group::BODY;
        let out = motor::slide(
            ctx.physics,
            self.stance,
            self.pos,
            self.vel * ctx.dt,
            false,
            mask,
        );
        self.pos = out.feet;
        self.vel = out.clip(self.vel);
        self.ground = None;
        self.depth = depth_at(self.pos).max(0.0);
    }

    fn stroke_step(&mut self, ctx: &mut Ctx) {
        // Surface buoyancy must not drive a stroke. A dive, on the other hand,
        // can be entirely vertical. Carry the same phase across the waterline.
        let surface = matches!(self.state, State::Swim);
        let (speed, cruise) = if surface {
            (flat(self.vel).length(), SWIM_SPEED)
        } else {
            (self.vel.length(), DIVE_SPEED)
        };
        let before = self.stroke;
        self.stroke = (before + ctx.dt * stroke_rate(speed, cruise)).fract();
        if speed >= 0.8 && before < STROKE_PULL && self.stroke >= STROKE_PULL {
            let pos = if surface {
                self.pos + Vec3::Y * self.depth + self.facing() * 0.4
            } else {
                self.center()
            };
            ctx.events.push(GameEvent::SwimStroke { pos });
        }
    }

    /// Stands up where the bottom is close enough, or falls out over an edge.
    fn leave_water(&mut self, ctx: &mut Ctx) {
        let Some(ground) = motor::probe(ctx.physics, Stance::STAND, self.pos, 0.6, group::WALKABLE)
        else {
            return;
        };
        let level = self.pos.y + self.depth;
        let wants_down =
            ctx.controls.held(Buttons::CROUCH) && matches!(self.state, State::Dive { .. });
        if ground.walkable() && level - ground.height < STAND_DEPTH && !wants_down {
            let raised = self.pos.with_y(ground.height);
            if motor::fits(ctx.physics, Stance::STAND, raised, group::WALKABLE) {
                self.visual_offset.y += self.pos.y - raised.y;
                self.pos = raised;
                self.vel = flat(self.vel);
                self.stance = Stance::STAND;
                self.ground = Some(ground);
                self.enter(State::Ground);
            }
        }
    }

    /// Runs after every move: enters the water, breathes, soaks and dries.
    pub(super) fn water_step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt;
        self.depth = depth_at(self.pos).max(0.0);
        let swimming = matches!(self.state, State::Swim | State::Dive { .. });
        let busy = matches!(
            self.state,
            State::Swing(_) | State::Zip(_) | State::Climb(_) | State::Hang(_) | State::Fallen
        );

        if self.depth > 0.3 && !self.in_water {
            self.in_water = true;
            ctx.events.push(GameEvent::WaterEnter {
                pos: self.pos,
                speed: self.vel.length(),
            });
        } else if self.depth < 0.12 && self.in_water {
            self.in_water = false;
            ctx.events.push(GameEvent::WaterExit { pos: self.pos });
        }
        if self.depth > SWIM_DEPTH && !swimming && !busy {
            // Enter with arms reaching forward, before the first pull.
            self.stroke = 0.25;
            let fast = self.vel.y < -7.0;
            self.vel = Vec3::new(self.vel.x * 0.55, self.vel.y * 0.45, self.vel.z * 0.55);
            self.ground = None;
            self.coyote = 0.0;
            self.last_wall = None;
            self.enter(if fast {
                State::Dive { deliberate: false }
            } else {
                State::Swim
            });
        }

        let diving = matches!(self.state, State::Dive { .. });
        if diving != self.submerged {
            self.submerged = diving;
            ctx.events.push(if diving {
                GameEvent::Submerge
            } else {
                GameEvent::Surface
            });
        }
        if diving {
            self.oxygen = (self.oxygen - dt / OXYGEN_TIME).max(0.0);
            if self.oxygen == 0.0 {
                // Damage comes in gulps so it reads as a series of warnings.
                self.drown_tick += dt;
                if self.drown_tick >= 0.7 {
                    self.drown_tick = 0.0;
                    self.suffer(DROWN_RATE * 0.7, ctx.events);
                }
            }
        } else {
            self.drown_tick = 0.5;
            self.oxygen = (self.oxygen + dt / BREATHE_TIME).min(1.0);
        }

        let soaked = (self.depth / metrics::PLAYER_HEIGHT).clamp(0.0, 1.0);
        let shower = if in_waterfall(self.pos) { 1.0 } else { 0.0 };
        let target = soaked.max(shower);
        if target > self.wetness {
            self.wetness = damp(self.wetness, target, 3.2, dt);
        } else {
            let wind = 1.0 + self.speed() * 0.12;
            self.wetness = approach(self.wetness, target, wind * dt / DRY_TIME);
        }
    }
}

fn in_waterfall(p: Vec3) -> bool {
    let fall = slm_level::layout().waterfall;
    (p.z - fall.top.z).abs() < fall.width * 0.5 + 0.3
        && p.x > fall.bottom.x - 1.1
        && p.x < fall.top.x + 0.5
        && p.y < fall.top.y
        && p.y > fall.bottom.y - 1.0
}
