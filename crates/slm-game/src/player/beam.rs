//! What Silver does with the energy grapple once it holds: swing, zip and pull.

use glam::{Quat, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{damp_vec3, flat, smoothstep, yaw_of};
use slm_level::{GrappleKind, metrics};

use super::{Air, Cancel, Ctx, Player, State};
use crate::grapple::{Beam, Candidate, HookAction, HookKind, HookResult, Target};
use crate::motor::{self, Stance};
use crate::physics::{Physics, group};

/// Height of the bracer over the feet when it fires.
const BRACER: f32 = 1.38;
/// The rope ends at her centre of mass, this high over the feet of the capsule.
const BOB: f32 = 1.0;
/// Raised hand over the feet, along the body.
pub(super) const RAISED_HAND: f32 = 2.02;
/// A button press this short means "attach and stay"; holding longer means "until I let go".
const TAP: f32 = 0.28;

const ROPE_MIN: f32 = 5.0;
const ROPE_MAX: f32 = 14.0;
const REEL_SPEED: f32 = 5.5;
/// Pushing forward past this angle from the vertical releases by itself.
const LET_GO: f32 = 0.92;
const SWING_MAX_SPEED: f32 = 18.5;
/// Falling pulls harder than rising resists: every arc gains a bit of life.
const SWING_GRAVITY_DOWN: f32 = 24.0;
const SWING_GRAVITY_UP: f32 = 19.0;

const ZIP_SPEED: f32 = 21.0;
/// Part of the zip after which the beam lets go and she flies on.
pub(super) const ZIP_RELEASE: f32 = 0.84;

const GATE_PULL_TIME: f32 = 1.25;
const YANK_TIME: f32 = 0.45;
/// The same for somebody light.
const YANK_COOLDOWN: f32 = 3.0;
const YANK_LIGHT: f32 = 0.30;

#[derive(Clone, Copy, Debug)]
pub struct Swing {
    pub anchor: Vec3,
    /// Contact only while the supporting wall continues beside the runner.
    pub wall: Option<Vec3>,
    pub rope: f32,
    reel_to: f32,
    /// Horizontal direction of the crossing.
    pub heading: Vec3,
    /// Stays attached without holding the button.
    latched: bool,
}

impl Swing {
    /// Angle from the vertical, positive past the anchor along `heading`.
    pub fn angle(&self, feet: Vec3) -> f32 {
        let r = feet + Vec3::Y * BOB - self.anchor;
        flat(r).dot(self.heading).atan2(-r.y)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Zip {
    from: Vec3,
    /// Middle control point of the curve.
    over: Vec3,
    to: Vec3,
    pub duration: f32,
    /// Set when the destination is an enemy.
    result: Option<HookResult>,
}

#[derive(Clone, Copy, Debug)]
pub struct Pull {
    pub hook: Candidate,
    pub duration: f32,
}

impl Player {
    pub fn bracer(&self) -> Vec3 {
        self.pos + Vec3::Y * BRACER + self.facing() * 0.25
    }

    pub(crate) fn yank_ready(&self) -> f32 {
        1.0 - self.yank_rest / YANK_COOLDOWN
    }

    /// Aims, fires and attaches the beam.
    pub(super) fn step_grapple(&mut self, ctx: &mut Ctx) {
        let hand = self.bracer();
        self.grapple
            .aim(ctx.physics, ctx.view, hand, !self.grounded(), ctx.hooks);
        let ready = self.yank_ready();
        let cooling = self.yank_rest > 0.0
            && self.grapple.marker.as_mut().is_some_and(|marker| {
                if marker.hook.kind == HookKind::Foe(HookAction::Yank)
                    && ctx
                        .foes
                        .iter()
                        .any(|f| f.light && marker.hook.target == Target::Foe(f.id))
                {
                    marker.ready = marker.ready.min(ready);
                    return true;
                }
                false
            });
        if let Beam::Flying { hook, .. } | Beam::Attached { hook } = self.grapple.beam
            && !ctx.hooks.iter().any(|h| h.target == hook.target)
        {
            // Died, broke or stopped being hookable.
            self.grapple.release(ctx.events);
        }
        if let Some(hook) = self.grapple.advance(hand, ctx.hooks, ctx.dt) {
            // The beam waits for a move that can take it, but not for ever.
            if hand.distance(hook.position) > metrics::GRAPPLE_RANGE * 1.3 {
                self.grapple.release(ctx.events);
            } else if self.cancels().contains(Cancel::GRAPPLE) {
                self.attach(ctx, hook);
            }
            return;
        }
        if !self.grapple.is_idle() {
            return;
        }
        let pressed = ctx.controls.peek(Buttons::GRAPPLE, 0.25);
        self.points = if pressed {
            ctx.controls.meant(Buttons::GRAPPLE)
        } else {
            ctx.controls.wish
        };
        if (pressed || self.grapple.pending) && self.try_hold(ctx) {
            return;
        }
        if cooling {
            self.grapple.pending = false;
            ctx.controls.take_within(Buttons::GRAPPLE, 0.25);
            return;
        }
        self.grapple.pending =
            pressed || (self.grapple.pending && ctx.controls.held(Buttons::GRAPPLE));
        if self.grapple.pending
            && self.grapple.rest == 0.0
            && self.cancels().contains(Cancel::GRAPPLE)
            && let Some(hook) = self.grapple.usable()
        {
            ctx.controls.take_within(Buttons::GRAPPLE, 0.25);
            self.grapple.pending = false;
            self.grapple.fire(hand, hook, ctx.events);
        }
    }

    fn attach(&mut self, ctx: &mut Ctx, hook: Candidate) {
        match hook.kind {
            HookKind::Level(GrappleKind::Swing) => self.start_swing(ctx, hook),
            HookKind::Level(GrappleKind::Zip) => {
                let Target::Point(index) = hook.target else {
                    return;
                };
                let Some(landing) = slm_level::layout().grapples[index].landing else {
                    return;
                };
                let front = landing - hook.position;
                self.start_zip(ctx, landing, front, None);
            }
            HookKind::Foe(HookAction::ZipTo) => {
                let Target::Foe(foe) = hook.target else {
                    return;
                };
                let beside = self.beside(hook.position);
                let result = HookResult {
                    foe,
                    action: HookAction::ZipTo,
                };
                self.start_zip(ctx, beside, Vec3::ZERO, Some(result));
            }
            HookKind::Level(GrappleKind::Pull) | HookKind::Foe(HookAction::Yank) => {
                // Needs firm feet: an airborne beam holds on until she lands.
                if !self.grounded() {
                    return;
                }
                let light = ctx
                    .foes
                    .iter()
                    .any(|f| f.light && hook.target == Target::Foe(f.id));
                let duration = if light {
                    YANK_LIGHT
                } else if hook.kind == HookKind::Foe(HookAction::Yank) {
                    YANK_TIME
                } else {
                    GATE_PULL_TIME
                };
                self.enter(State::Pull(Pull { hook, duration }));
            }
        }
        self.grapple.beam = Beam::Attached { hook };
        ctx.events
            .push(GameEvent::GrappleAttach { pos: hook.position });
    }

    // --- Swing --------------------------------------------------------------------------------

    fn start_swing(&mut self, ctx: &mut Ctx, hook: Candidate) {
        let anchor = hook.position;
        let to_anchor = flat(anchor - self.pos);
        let heading = to_anchor.try_normalize().unwrap_or(self.facing());
        if self.grounded() {
            // Fired from the floor: a hop towards the ring takes the slack out of the rope.
            let run = flat(self.vel).dot(heading).max(7.0);
            self.vel = heading * run + Vec3::Y * 7.6;
            self.ground = None;
        } else {
            let along = flat(self.vel).dot(heading);
            self.vel += heading * (6.0 - along).max(0.0);
        }
        self.coyote = 0.0;
        self.last_wall = None;
        self.stance = Stance::STAND;
        let rope = (self.pos + Vec3::Y * BOB).distance(anchor).max(ROPE_MIN);
        // Keep the feet above whatever floor lies under the ring.
        let below = ctx.physics.ray(anchor, Vec3::NEG_Y, 30.0, group::OPAQUE);
        let clear = below.map_or(ROPE_MAX, |hit| hit.distance - BOB - 0.5);
        let reel_to = (rope * 0.85).min(ROPE_MAX).min(clear).max(ROPE_MIN);
        let latched = !ctx.controls.held(Buttons::GRAPPLE);
        self.enter(State::Swing(Swing {
            anchor,
            wall: None,
            rope,
            reel_to,
            heading,
            latched,
        }));
    }

    pub(super) fn swing_step(&mut self, ctx: &mut Ctx, mut swing: Swing) {
        let dt = ctx.dt;
        let wish = ctx.controls.wish;
        if self.grapple.is_idle() {
            // Somebody cut the beam.
            return self.enter(State::Air(Air {
                jumped: true,
                thrown: true,
                committed: 0.0,
            }));
        }
        if ctx.controls.released(Buttons::GRAPPLE) && self.time < TAP {
            swing.latched = true;
        }
        let let_go = if swing.latched {
            self.time > 0.12 && ctx.controls.take(Buttons::GRAPPLE)
        } else {
            !ctx.controls.held(Buttons::GRAPPLE)
        };
        if ctx.controls.take(Buttons::JUMP) || let_go {
            return self.release_swing(ctx, swing, true);
        }
        if ctx.controls.take(Buttons::CROUCH) {
            return self.release_swing(ctx, swing, false);
        }

        // Swinging back on purpose turns her around.
        if wish.dot(swing.heading) < -0.5 && self.vel.dot(swing.heading) < -3.0 {
            swing.heading = -swing.heading;
        }
        let angle = swing.angle(self.pos);
        let forward = self.vel.dot(swing.heading);
        let pushing = wish.dot(swing.heading) > 0.25;
        // Holding on for too long is not punished: on the way up she lets go at the best moment.
        let losing_steam = angle > 0.5 && self.vel.length() < 6.5;
        let bored = self.time > 9.0 && angle > 0.45;
        if forward > 0.0 && ((pushing && (losing_steam || angle > LET_GO)) || bored) {
            return self.release_swing(ctx, swing, true);
        }

        // Forces along the arc.
        let bob = self.pos + Vec3::Y * BOB;
        let gravity = if self.vel.y > 0.0 {
            SWING_GRAVITY_UP
        } else {
            SWING_GRAVITY_DOWN
        };
        let speed = self.vel.length();
        let travel = if speed > 0.5 {
            self.vel / speed
        } else {
            swing.heading
        };
        let push = wish.dot(flat(travel).normalize_or_zero());
        let pump = if push > 0.2 {
            4.0 * push
        } else if push < -0.3 {
            -5.0
        } else {
            -0.5
        };
        let mut accel = Vec3::NEG_Y * gravity;
        // Nobody wants to go over the top.
        if angle.abs() > 1.1 && self.vel.y > 0.0 {
            accel -= travel * 14.0;
        } else if pump < 0.0 || speed < SWING_MAX_SPEED {
            accel += travel * pump;
        }
        let side = swing.heading.cross(Vec3::Y);
        let support = self.swing_wall(ctx, swing);
        if let Some((normal, gap)) = support {
            if swing.wall.is_none() {
                ctx.events.push(GameEvent::WallRunStart {
                    pos: self.pos - normal * gap,
                });
            }
            // The line supplies vertical support. Constrain only lateral
            // motion at the stone, keeping the pendulum and its momentum.
            swing.heading = swing.heading.reject_from_normalized(normal).normalize();
            let tangent = self.vel.reject_from_normalized(normal);
            let inward = ((gap - metrics::PLAYER_RADIUS - 0.04) * 13.).clamp(-2., 5.);
            self.vel = tangent - normal * inward;
            accel += swing.heading * wish.dot(swing.heading) * 4.;
            self.stride += tangent.length() * dt / 1.55;
            if self.stride >= 1. {
                self.stride -= 1.;
                ctx.events.push(GameEvent::Footstep {
                    pos: self.pos - normal * gap,
                    surface: slm_core::events::SurfaceKind::Stone,
                    intensity: 0.85,
                });
            }
        } else {
            accel += side * (wish.dot(side) * 8.0 - self.vel.dot(side) * 0.9);
        }
        swing.wall = support.map(|(normal, _)| normal);
        self.vel += accel * dt;

        // Rope: reel in first, then hold the length. Shortening it speeds her up, as it should.
        let mut next = bob + self.vel * dt;
        let taut = next.distance(swing.anchor) >= swing.rope - 0.02;
        if taut && swing.rope > swing.reel_to {
            let shorter = (swing.rope - REEL_SPEED * dt).max(swing.reel_to);
            self.vel *= swing.rope / shorter;
            swing.rope = shorter;
        }
        let r = next - swing.anchor;
        if r.length() > swing.rope {
            let out = r.normalize();
            next = swing.anchor + out * swing.rope;
            let before = self.vel.length();
            self.vel -= out * self.vel.dot(out).max(0.0);
            // Projection loses a little speed every step; give it back unless it was a jerk.
            let after = self.vel.length();
            if after > 0.96 * before {
                self.vel *= before / after;
            }
        }
        let mask = group::WALKABLE | group::BODY;
        let out = motor::slide(ctx.physics, self.stance, self.pos, next - bob, false, mask);
        self.pos = out.feet;
        self.vel = out.clip(self.vel).clamp_length_max(SWING_MAX_SPEED);

        // Feet meeting ground: run along it before the ring, let go after it.
        if let Some(ground) =
            motor::probe(ctx.physics, self.stance, self.pos, 0.02, group::WALKABLE)
            && ground.walkable()
        {
            self.pos.y = ground.height;
            self.vel.y = self.vel.y.max(0.0);
            if (angle > 0.1 && self.time > 0.4) || speed < 1.5 {
                self.state = State::Swing(swing);
                self.grapple.release(ctx.events);
                self.ground = Some(ground);
                return self.land(ctx, 9.0);
            }
        }
        self.face(swing.heading, 9.0, dt);
        self.state = State::Swing(swing);
        if swing.wall.is_some() {
            self.visual_offset = damp_vec3(self.visual_offset, Vec3::ZERO, 20., dt);
            self.tilt = self.tilt.slerp(Quat::IDENTITY, 1. - (-18. * dt).exp());
        } else {
            self.pose_swing(swing, dt);
        }
    }

    /// Hangs the drawn body from the raised hand, leaning along the rope.
    fn pose_swing(&mut self, swing: Swing, dt: f32) {
        let bob = self.pos + Vec3::Y * BOB;
        let rope = (swing.anchor - bob).normalize_or(Vec3::Y);
        let up = (rope * 0.8 + Vec3::Y * 0.2).normalize();
        let hand = bob + rope * (RAISED_HAND - BOB);
        let feet = hand - up * RAISED_HAND;
        self.visual_offset = damp_vec3(self.visual_offset, feet - self.pos, 16.0, dt);
        self.tilt = self.tilt.slerp(
            Quat::from_rotation_arc(Vec3::Y, up),
            1.0 - (-10.0 * dt).exp(),
        );
    }

    fn release_swing(&mut self, ctx: &mut Ctx, swing: Swing, boost: bool) {
        self.grapple.release(ctx.events);
        if boost {
            self.vel += flat(self.vel).normalize_or(swing.heading) * 1.6;
            if let Some(normal) = swing.wall {
                self.vel = self.vel.reject_from_normalized(normal) + normal * 3.5;
                self.last_wall = Some(normal);
            }
            let travel = flat(self.vel).normalize_or(swing.heading);
            self.vel.y = (self.vel.y * 0.6 + 3.0).clamp(5.4, 9.4);
            if swing.angle(self.pos) > 0.15 && travel.dot(swing.heading) > 0.5 {
                self.vel = reach_landing(ctx.physics, self.pos, self.vel, travel);
            }
        }
        self.enter(State::Air(Air {
            jumped: true,
            thrown: true,
            committed: 0.0,
        }));
    }

    // --- Zip ----------------------------------------------------------------------------------

    /// Point next to a hooked enemy, on the near side.
    fn beside(&self, target: Vec3) -> Vec3 {
        let away = flat(self.pos - target).normalize_or(-self.facing());
        (target + away * 1.35).with_y(target.y - 1.0)
    }

    /// `front` is the direction in which the landing is known to be open, if there is one.
    fn start_zip(&mut self, ctx: &Ctx, to: Vec3, front: Vec3, result: Option<HookResult>) {
        let from = self.pos;
        let dir = flat(to - from).normalize_or(self.facing());
        // Rise first and come down over the edge; the steeper the start, the wider the bend.
        let bends = [(2.6, 0.8), (2.6, 2.9), (3.8, 4.4), (5.2, 6.0), (7.0, 7.8)];
        let gentlest = usize::from(to.y > from.y + 1.0);
        let collisions = |over: &Vec3| {
            let blocked = |i: &i32| {
                let feet = bezier(from, *over, to, *i as f32 / 24.0);
                !motor::fits(ctx.physics, Stance::LOW, feet, group::WALKABLE)
            };
            (2..23).filter(blocked).count()
        };
        let front = flat(front).normalize_or(dir);
        let over = [dir, front]
            .into_iter()
            .flat_map(|dir| {
                bends[gentlest..]
                    .iter()
                    .map(move |(back, lift)| to - dir * *back + Vec3::Y * *lift)
            })
            .min_by_key(collisions)
            .unwrap_or(to);
        let length = from.distance(over) + over.distance(to);
        self.yaw = yaw_of(dir);
        self.ground = None;
        self.coyote = 0.0;
        self.last_wall = None;
        self.stance = Stance::LOW;
        let duration = (length / ZIP_SPEED).clamp(0.3, 1.3);
        self.enter(State::Zip(Zip {
            from,
            over,
            to,
            duration,
            result,
        }));
    }

    pub(super) fn zip_step(&mut self, ctx: &mut Ctx, mut zip: Zip) {
        if zip.result.is_some()
            && let Beam::Attached { hook } = self.grapple.beam
        {
            zip.to = self.beside(hook.position);
            self.state = State::Zip(zip);
        }
        let k = (self.time / zip.duration).min(1.0);
        let s = k.powf(1.4);
        let next = bezier(zip.from, zip.over, zip.to, s);
        self.vel = (next - self.pos) / ctx.dt;
        self.pos = next;
        if k > ZIP_RELEASE {
            self.grapple.release(ctx.events);
        }
        if k < 1.0 {
            return;
        }
        self.grapple.release(ctx.events);
        let dir = flat(zip.to - zip.from).normalize_or(self.facing());
        self.pos = motor::unstick(ctx.physics, self.stance, self.pos, group::WALKABLE);
        self.ground = motor::probe(ctx.physics, self.stance, self.pos, 0.4, group::WALKABLE);
        if let Some(result) = zip.result {
            self.vel = dir * 3.0;
            if ctx
                .hooks
                .iter()
                .any(|h| h.target == Target::Foe(result.foe))
            {
                self.grapple.results.push(result);
            }
            self.enter(if self.grounded() {
                State::Ground
            } else {
                State::Air(Air::default())
            });
        } else if let Some(ground) = self.ground {
            self.pos.y = ground.height;
            let surface = self.surface_below(ctx);
            ctx.events.push(GameEvent::Land {
                pos: self.pos,
                surface,
                impact: 0.65,
            });
            self.invulnerable = 0.3;
            self.vel = dir * 7.0;
            self.enter(State::Roll { dir, speed: 7.0 });
        } else {
            self.vel = dir * 7.0;
            self.enter(State::Air(Air::default()));
        }
    }

    // --- Pull ---------------------------------------------------------------------------------

    pub(super) fn pull_step(&mut self, ctx: &mut Ctx, pull: Pull) {
        self.stance = Stance::STAND;
        let Beam::Attached { hook } = self.grapple.beam else {
            return self.enter(State::Ground);
        };
        if self.try_actions(ctx) {
            return self.grapple.release(ctx.events);
        }
        let k = (self.time / pull.duration).min(1.0);
        if let Target::Point(index) = hook.target {
            ctx.level.tug(index, smoothstep(0.1, 1.0, k));
        }
        self.face(flat(hook.position - self.pos), 14.0, ctx.dt);
        // She can still shuffle, leaning against the weight.
        let lean = ctx.controls.wish * 1.1 - self.facing() * 0.7 * smoothstep(0.15, 0.6, k);
        self.vel = flat(self.vel).lerp(lean, 1.0 - (-14.0 * ctx.dt).exp());
        self.state = State::Pull(Pull { hook, ..pull });
        self.walk(ctx);
        if !matches!(self.state, State::Pull(_)) {
            return self.grapple.release(ctx.events);
        }
        if k < 1.0 {
            return;
        }
        match hook.target {
            Target::Point(_) => ctx.level.release_counterweight(ctx.events),
            Target::Foe(foe) => {
                if ctx.foes.iter().any(|f| f.light && f.id == foe) {
                    self.yank_rest = YANK_COOLDOWN;
                }
                self.grapple.results.push(HookResult {
                    foe,
                    action: HookAction::Yank,
                });
            }
        }
        self.grapple.release(ctx.events);
        self.enter(State::Ground);
        if let Target::Foe(id) = hook.target
            && ctx.controls.held(Buttons::GRAPPLE)
            && self.grounded()
            && let Some(foe) = ctx.foes.iter().find(|f| f.id == id && f.light).copied()
        {
            self.await_hold(ctx, &foe);
        }
    }
}

fn bezier(from: Vec3, over: Vec3, to: Vec3, s: f32) -> Vec3 {
    from.lerp(over, s).lerp(over.lerp(to, s), s)
}

/// Quietly adjusts a release so that it ends on the ground ahead: a bit further if it would fall
/// short of the edge, a bit less if it would fly over a small platform. Landings that are clearly
/// out of reach are left alone: the player let go too early and can see why.
fn reach_landing(physics: &Physics, feet: Vec3, velocity: Vec3, dir: Vec3) -> Vec3 {
    const FARTHEST: f32 = 15.0;
    const MAX_SPEED: f32 = 14.5;
    const MAX_RISE: f32 = 10.5;
    const LOWEST_RISE: f32 = 6.5;
    /// Room to land before the near edge and to stop before the far one.
    const NEAR_MARGIN: f32 = 1.2;
    const FAR_MARGIN: f32 = 3.0;
    let ground_at = |ahead: f32| {
        let from = feet + dir * ahead + Vec3::Y * 3.0;
        let hit = physics.ray(from, Vec3::NEG_Y, 16.0, group::STATIC | group::MOVING)?;
        (hit.normal.y > 0.7).then_some(hit.point.y)
    };
    let samples =
        |from: f32, to: f32| (0..=((to - from) * 2.0) as u32).map(move |i| from + i as f32 * 0.5);
    let Some((near, ground)) = samples(0.0, FARTHEST).find_map(|a| Some((a, ground_at(a)?))) else {
        return velocity;
    };
    let far = samples(near, near + FARTHEST)
        .take_while(|a| ground_at(*a).is_some_and(|y| (y - ground).abs() < 1.5))
        .last()
        .unwrap_or(near);

    let air_time = |rise: f32| {
        let apex = rise * rise / (2.0 * metrics::GRAVITY);
        let drop = (apex - (ground - feet.y)).max(0.0);
        rise / metrics::GRAVITY
            + (2.0 * drop / (metrics::GRAVITY * metrics::FALL_GRAVITY_SCALE)).sqrt()
    };
    let climb = (ground - feet.y + 0.35).max(0.0);
    let needed_rise = (2.0 * metrics::GRAVITY * climb).sqrt();
    let mut rise = velocity.y.max(needed_rise);
    if rise > MAX_RISE {
        return velocity;
    }
    let speed = flat(velocity).length();
    let short = near + NEAR_MARGIN;
    let long = (far - FAR_MARGIN).max(short);
    let reach = speed * air_time(rise);
    let speed = if near > 0.0 && reach < short {
        short / air_time(rise)
    } else if reach > long {
        // Flatter first, which keeps the speed, and slower only for what is left.
        rise = rise.min(LOWEST_RISE.max(needed_rise));
        speed.min(long / air_time(rise))
    } else {
        speed
    };
    if speed > MAX_SPEED {
        velocity
    } else {
        dir * speed + Vec3::Y * rise
    }
}

/// Fraction of a zip or pull already played.
pub(super) fn beam_progress(time: f32, duration: f32) -> f32 {
    (time / duration).min(1.0)
}
