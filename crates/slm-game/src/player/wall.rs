//! Running along walls.

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{approach, flat};
use slm_core::view::Side;
use slm_level::metrics;

use super::{Air, Ctx, Player, State};
use crate::motor::{self, SKIN, Stance};
use crate::physics::{ColliderKind, Physics, group};

/// Reach towards an ordinary wall, from the side of the body.
const REACH: f32 = 0.5;
/// Glyph walls call her: the level says "run on me", so they catch from further away.
const GLYPH_REACH: f32 = 1.35;
/// Vertical speed at the start of the run and its decay: a shallow arc that ends about level.
const RISE: f32 = 2.9;
const SINK: f32 = 5.2;
/// A jump off the wall still works this long after it ended.
const LATE_JUMP: f32 = 0.16;

#[derive(Clone, Copy, Debug)]
pub struct WallRun {
    /// Side of the body the wall is on.
    pub side: Side,
    /// Horizontal, pointing away from the wall.
    pub normal: Vec3,
    /// Direction of travel.
    pub along: Vec3,
    pub speed: f32,
}

struct Wall {
    normal: Vec3,
    distance: f32,
    glyphs: bool,
}

impl Player {
    /// A side wall can carry her while the grapple is attached only if
    /// the anchor sits on the same plane. A distant swing stays free.
    pub(super) fn swing_wall(&self, ctx: &Ctx, swing: super::beam::Swing) -> Option<(Vec3, f32)> {
        let side = swing.heading.cross(Vec3::Y);
        for dir in [side, -side] {
            let Some(wall) = find_wall(ctx.physics, self.pos, dir, swing.heading) else {
                continue;
            };
            let anchor_gap = (swing.anchor - self.pos).dot(wall.normal) + wall.distance;
            if wall.glyphs
                && swing.heading.dot(wall.normal).abs() < 0.6
                && (0. ..1.).contains(&anchor_gap)
                && wall.distance < 1.15
                && ctx.controls.wish.dot(wall.normal) < 0.75
                && self.vel.length() > 2.5
            {
                return Some((wall.normal, wall.distance));
            }
        }
        None
    }

    pub(super) fn try_wall_run(&mut self, ctx: &mut Ctx) -> bool {
        let run = flat(self.vel);
        let speed = run.length();
        let wish = ctx.controls.wish;
        // Too early in the jump looks like a snap; too late in the fall like a miracle.
        if speed < 4.3 || !(-13.0..7.6).contains(&self.vel.y) || wish.length() < 0.3 {
            return false;
        }
        let forward = run / speed;
        let right = forward.cross(Vec3::Y);
        let found = [(Side::Right, right), (Side::Left, -right)]
            .into_iter()
            .find_map(|(side, dir)| {
                let wall = find_wall(ctx.physics, self.pos, dir, forward)?;
                let away = wish.dot(wall.normal);
                let fresh = self
                    .last_wall
                    .is_none_or(|last| last.dot(wall.normal) < 0.5);
                // Plain walls need intent (sprinting speed); glyph walls only need not steering away.
                let willing = if wall.glyphs {
                    away < 0.75
                } else {
                    speed > 6.6 && away < 0.3
                };
                (fresh && willing && run.dot(wall.normal) > -0.8 * speed).then_some((side, wall))
            });
        let Some((side, wall)) = found else {
            return false;
        };
        let along = forward.reject_from_normalized(wall.normal).normalize();
        if wish.dot(along) < 0.1 {
            return false;
        }
        // Next to the floor a hop is just a hop.
        if !wall.glyphs
            && motor::probe(ctx.physics, self.stance, self.pos, 0.8, group::WALKABLE).is_some()
        {
            return false;
        }
        self.vel = along * speed.max(6.5) + Vec3::Y * self.vel.y.clamp(RISE * 0.5, RISE * 1.25);
        self.last_wall = Some(wall.normal);
        self.stance = Stance::STAND;
        self.enter(State::WallRun(WallRun {
            side,
            normal: wall.normal,
            along,
            speed: speed.max(6.5),
        }));
        ctx.events.push(GameEvent::WallRunStart {
            pos: self.pos - wall.normal * wall.distance,
        });
        true
    }

    pub(super) fn wall_step(&mut self, ctx: &mut Ctx, mut run: WallRun) {
        let dt = ctx.dt;
        let wish = ctx.controls.wish;
        if ctx.controls.take(Buttons::JUMP) {
            return self.wall_jump(ctx, run);
        }
        let toward = -run.normal;
        let Some(wall) = find_wall(ctx.physics, self.pos, toward, run.along) else {
            return self.leave_wall(run, 0.6);
        };
        let let_go = wish.dot(run.normal) > 0.8 || wish.length() < 0.2 && self.time > 0.12;
        if self.time > metrics::WALL_RUN_TIME || let_go || ctx.controls.pressed(Buttons::CROUCH) {
            return self.leave_wall(run, if let_go { 2.2 } else { 1.2 });
        }

        run.normal = wall.normal;
        run.along = run.along.reject_from_normalized(wall.normal).normalize();
        run.speed = approach(run.speed, metrics::WALL_RUN_SPEED, 14.0 * dt);
        let gap = wall.distance - metrics::PLAYER_RADIUS - SKIN * 1.5;
        let climb = self.vel.y - SINK * dt;
        self.vel = run.along * run.speed + toward * (gap * 14.0).clamp(-3.0, 6.0) + Vec3::Y * climb;
        self.state = State::WallRun(run);
        self.face(run.along, 18.0, dt);

        let before = self.pos;
        let mask = group::WALKABLE | group::BODY;
        let out = motor::slide(
            ctx.physics,
            self.stance,
            self.pos,
            self.vel * dt,
            false,
            mask,
        );
        self.pos = out.feet;
        let advanced = (self.pos - before).dot(run.along);
        self.vel = run.along * run.speed + Vec3::Y * climb;
        if climb <= 0.0 && self.touch_down(ctx, -climb) {
            return;
        }
        if advanced < run.speed * dt * 0.35 {
            return self.leave_wall(run, 1.0);
        }
        // Noise of the steps on the stone, quicker than on the ground.
        self.stride += run.speed * dt / 1.45;
        if self.stride >= 1.0 {
            self.stride -= 1.0;
            let surface = slm_core::events::SurfaceKind::Stone;
            ctx.events.push(GameEvent::Footstep {
                pos: self.pos + toward * gap,
                surface,
                intensity: 0.8,
            });
        }
    }

    /// Forward and away; the stick bends it a little.
    fn wall_jump(&mut self, ctx: &mut Ctx, run: WallRun) {
        let steer = ctx.controls.wish.dot(run.normal).clamp(0.0, 1.0);
        self.vel = run.along * run.speed.max(metrics::SPRINT_SPEED) * (1.0 - 0.25 * steer)
            + run.normal * (3.2 + 3.4 * steer)
            + Vec3::Y * metrics::JUMP_SPEED * 0.94;
        ctx.events.push(GameEvent::Jump {
            pos: self.pos,
            surface: slm_core::events::SurfaceKind::Stone,
        });
        self.enter(State::Air(Air {
            jumped: true,
            thrown: false,
            committed: 0.24,
        }));
    }

    fn leave_wall(&mut self, run: WallRun, push: f32) {
        self.vel = run.along * run.speed.min(metrics::WALL_RUN_SPEED)
            + run.normal * push
            + Vec3::Y * self.vel.y.max(-1.0);
        self.coyote = LATE_JUMP;
        self.enter(State::Air(Air::default()));
    }
}

/// Flat, tall wall beside the body that continues ahead.
fn find_wall(physics: &Physics, feet: Vec3, dir: Vec3, forward: Vec3) -> Option<Wall> {
    let mask = group::STATIC;
    let reach = metrics::PLAYER_RADIUS + GLYPH_REACH;
    let hit = physics.ray(feet + Vec3::Y * 1.2, dir, reach, mask)?;
    let info = physics.info(hit.collider);
    if !info.runnable || hit.normal.y.abs() > 0.15 {
        return None;
    }
    let glyphs = matches!(info.kind, ColliderKind::Solid(slm_level::Look::GlyphWall));
    let normal = flat(hit.normal).normalize();
    let distance = hit.distance * -dir.dot(normal);
    if !glyphs && distance > metrics::PLAYER_RADIUS + REACH {
        return None;
    }
    let ahead = forward.reject_from_normalized(normal).normalize_or_zero();
    let same = |from: Vec3, max: f32| {
        physics
            .ray(from, -normal, max, mask)
            .is_some_and(|h| h.normal.dot(normal) > 0.95)
    };
    let knee = feet + Vec3::Y * 0.35;
    let next = feet + Vec3::Y * 1.2 + ahead * 0.35;
    (same(knee, distance + 0.1) && same(next, distance + 0.3)).then_some(Wall {
        normal,
        distance,
        glyphs,
    })
}
