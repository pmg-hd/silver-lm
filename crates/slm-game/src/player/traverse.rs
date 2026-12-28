//! Vaults, ledge grabs and climbs. All automatic: the player only has to go there.

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{flat, smoothstep, yaw_of};
use slm_level::metrics;

use super::{Air, Ctx, Player, State};
use crate::motor::{self, SKIN, Stance};
use crate::physics::{Physics, group};

/// How far above the feet the fingers reach while airborne.
const HAND_REACH: f32 = metrics::LEDGE_REACH - metrics::JUMP_HEIGHT;
/// Feet below the edge while hanging with straight arms.
const HANG_DROP: f32 = 1.88;
/// Pushing against an obstacle for this long vaults it even without a run-up.
const PUSH_TO_VAULT: f32 = 0.09;
const CLIMB_TIME: f32 = 0.62;
/// Low mantles skip the hang.
const MANTLE_TIME: f32 = 0.4;

/// A path that was checked when it started.
#[derive(Clone, Copy, Debug)]
pub struct Vault {
    pub from: Vec3,
    pub to: Vec3,
    pub top: f32,
    pub dir: Vec3,
    pub duration: f32,
    pub exit_speed: f32,
    /// Ground at the far side; otherwise the vault ends in the air.
    pub lands: bool,
    pub hands: [Vec3; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Ledge {
    /// Point on the edge in front of the chest.
    pub edge: Vec3,
    /// Horizontal, pointing away from the wall.
    pub normal: Vec3,
}

impl Ledge {
    pub fn hands(&self) -> [Vec3; 2] {
        // Left and right as seen by the climber, who faces the wall.
        let right = (-self.normal).cross(Vec3::Y);
        let grip = self.edge - self.normal * 0.05;
        [grip - right * 0.21, grip + right * 0.21]
    }

    fn hang_feet(&self) -> Vec3 {
        self.edge + self.normal * (metrics::PLAYER_RADIUS + SKIN + 0.01) - Vec3::Y * HANG_DROP
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hang {
    pub ledge: Ledge,
}

#[derive(Clone, Copy, Debug)]
pub struct Climb {
    pub ledge: Ledge,
    pub from: Vec3,
    pub to: Vec3,
    pub duration: f32,
}

impl Player {
    // --- Vault --------------------------------------------------------------------------------

    pub(super) fn try_vault(&mut self, ctx: &mut Ctx) -> bool {
        let wish = ctx.controls.wish;
        let speed = self.speed();
        let dir = if matches!(self.state, State::Dodge(_)) {
            flat(self.vel)
        } else {
            wish
        };
        let Some(dir) = dir
            .try_normalize()
            .filter(|_| wish.length() > 0.5 && !ctx.controls.crouch())
        else {
            self.push_time = 0.0;
            return false;
        };
        let running = speed > 2.2 && flat(self.vel).dot(dir) > 0.7 * speed;
        let pushing = self.blocked.is_some_and(|hit| hit.normal.dot(dir) < -0.6);
        self.push_time = if pushing {
            self.push_time + ctx.dt
        } else {
            0.0
        };
        if !running && self.push_time < PUSH_TO_VAULT {
            return false;
        }
        let reach = if running { 0.12 + speed * 0.075 } else { 0.1 };
        let Some(obstacle) = find_obstacle(ctx.physics, self.pos, dir, reach) else {
            return false;
        };
        let exit_speed = speed.clamp(4.6, metrics::SPRINT_SPEED);
        let from = self.pos;
        let begin = match obstacle.far {
            Some((to, lands)) => {
                let length = flat(to - from).length();
                State::Vault(Vault {
                    from,
                    to,
                    top: obstacle.top,
                    dir,
                    duration: (length / exit_speed).clamp(0.3, 0.62),
                    exit_speed,
                    lands,
                    hands: obstacle.ledge.hands(),
                })
            }
            None => {
                let to = obstacle.ledge.edge + dir * (metrics::PLAYER_RADIUS + 0.12);
                if !motor::fits(ctx.physics, Stance::LOW, to, group::WALKABLE) {
                    return false;
                }
                State::Climb(Climb {
                    ledge: obstacle.ledge,
                    from,
                    to,
                    duration: MANTLE_TIME,
                })
            }
        };
        self.yaw = yaw_of(dir);
        self.ground = None;
        self.stance = Stance::LOW;
        self.enter(begin);
        ctx.events.push(GameEvent::Climb {
            pos: obstacle.ledge.edge,
        });
        true
    }

    pub(super) fn vault_step(&mut self, ctx: &mut Ctx, vault: Vault) {
        let k = (self.time / vault.duration).min(1.0);
        let base = vault.from.lerp(vault.to, k);
        // Parabola through both ends whose crest clears the obstacle.
        let crest = vault.top + 0.12 - (vault.from.y + vault.to.y) * 0.5;
        let next = base + Vec3::Y * crest * 4.0 * k * (1.0 - k);
        self.vel = flat(next - self.pos) / ctx.dt;
        self.pos = next;
        let jump = self.cancels().contains(super::Cancel::JUMP)
            && ctx.controls.peek(Buttons::JUMP, crate::input::BUFFER);
        if k < 1.0 && !jump {
            return;
        }
        let keep = if ctx.controls.wish.dot(vault.dir) > 0.1 {
            vault.exit_speed
        } else {
            2.0
        };
        self.vel = vault.dir * keep;
        self.pos = vault.to;
        if k < 1.0 {
            // The jump cuts the last quarter: continue from where the body is.
            self.visual_offset = next - self.pos;
        }
        self.stance = if motor::fits(ctx.physics, Stance::STAND, self.pos, group::WALKABLE) {
            Stance::STAND
        } else {
            Stance::LOW
        };
        if vault.lands {
            self.ground = motor::probe(ctx.physics, self.stance, self.pos, 0.2, group::WALKABLE);
        }
        if self.grounded() {
            let surface = self.surface_below(ctx);
            ctx.events.push(GameEvent::Land {
                pos: self.pos,
                surface,
                impact: 0.12,
            });
            self.enter(State::Ground);
            self.ground_step(ctx);
        } else {
            self.enter(State::Air(Air::default()));
        }
    }

    // --- Ledges -------------------------------------------------------------------------------

    pub(super) fn try_ledge(&mut self, ctx: &mut Ctx) -> bool {
        let wish = ctx.controls.wish;
        // Rising fast means she may still clear it on her own.
        if self.vel.y > 3.4 {
            return false;
        }
        let dir = if wish.length() > 0.3 {
            wish
        } else {
            flat(self.vel)
        };
        let Some(dir) = dir.try_normalize() else {
            return false;
        };
        // Letting go or steering away is respected.
        if wish.length() < 0.3 && self.speed() < 1.5 {
            return false;
        }
        let Some(ledge) = find_ledge(ctx.physics, self.pos, dir, 0.45, HAND_REACH, 0.34) else {
            return false;
        };
        if ledge.normal.dot(dir) > -0.35 {
            return false;
        }
        let rise = ledge.edge.y - self.pos.y;
        let Some(to) = climb_target(ctx.physics, &ledge) else {
            return false;
        };
        self.yaw = yaw_of(-ledge.normal);
        self.ground = None;
        self.coyote = 0.0;
        self.vel = Vec3::ZERO;
        ctx.events.push(GameEvent::LedgeGrab { pos: ledge.edge });

        let hang = ledge.hang_feet();
        let room = motor::fits(
            ctx.physics,
            Stance {
                lift: 0.5,
                ..Stance::STAND
            },
            hang,
            group::WALKABLE,
        );
        if rise > 1.2 && room {
            let drawn = self.pos;
            self.pos = hang;
            self.visual_offset += drawn - hang;
            self.stance = Stance::STAND;
            self.enter(State::Hang(Hang { ledge }));
        } else {
            self.climb(ctx, ledge, to, MANTLE_TIME);
        }
        true
    }

    pub(super) fn hang_step(&mut self, ctx: &mut Ctx, hang: Hang) {
        self.vel = Vec3::ZERO;
        let wish = ctx.controls.wish;
        let push = -wish.dot(hang.ledge.normal);
        if ctx.controls.take(Buttons::CROUCH) {
            self.pos += hang.ledge.normal * 0.05;
            self.ledge_rest = 0.45;
            self.enter(State::Air(Air::default()));
            return;
        }
        if push < -0.5 && ctx.controls.take(Buttons::JUMP) {
            self.vel = hang.ledge.normal * 5.6 + Vec3::Y * 7.4;
            self.yaw = yaw_of(hang.ledge.normal);
            self.ledge_rest = 0.3;
            ctx.events.push(GameEvent::Jump {
                pos: self.pos,
                surface: slm_core::events::SurfaceKind::Stone,
            });
            self.enter(State::Air(Air {
                jumped: true,
                thrown: true,
                committed: 0.28,
            }));
            return;
        }
        // A short beat sells the weight of the catch before momentum takes her up.
        let eager = push > 0.45 && self.time > 0.13;
        if (eager || (self.time > 0.05 && ctx.controls.take(Buttons::JUMP)))
            && let Some(to) = climb_target(ctx.physics, &hang.ledge)
        {
            self.climb(ctx, hang.ledge, to, CLIMB_TIME);
        }
    }

    pub(super) fn climb(&mut self, ctx: &mut Ctx, ledge: Ledge, to: Vec3, duration: f32) {
        self.stance = Stance::LOW;
        self.enter(State::Climb(Climb {
            ledge,
            from: self.pos,
            to,
            duration,
        }));
        ctx.events.push(GameEvent::Climb { pos: ledge.edge });
    }

    pub(super) fn climb_step(&mut self, ctx: &mut Ctx, climb: Climb) {
        let k = (self.time / climb.duration).min(1.0);
        // Up first, then over: the two phases overlap so there is no corner in the path.
        let rise = smoothstep(0.0, 0.72, k);
        let over = smoothstep(0.45, 1.0, k);
        let y = climb.from.y + (climb.to.y - climb.from.y) * rise;
        self.pos = climb.from.lerp(climb.to, over).with_y(y);
        self.vel = Vec3::ZERO;
        let hurry = k > 0.8 && ctx.controls.peek(Buttons::JUMP, crate::input::BUFFER);
        if k < 1.0 && !hurry {
            return;
        }
        let drawn = self.pos;
        self.pos = climb.to;
        self.visual_offset += drawn - self.pos;
        let wish = ctx.controls.wish;
        self.vel = if wish.length() > 0.3 {
            wish.normalize() * 4.4
        } else {
            Vec3::ZERO
        };
        self.stance = if motor::fits(ctx.physics, Stance::STAND, self.pos, group::WALKABLE) {
            Stance::STAND
        } else {
            Stance::LOW
        };
        self.ground = motor::probe(ctx.physics, self.stance, self.pos, 0.25, group::WALKABLE);
        self.last_wall = None;
        self.enter(State::Ground);
        self.ground_step(ctx);
    }
}

/// Where the feet end after climbing `ledge`, if there is room at all.
fn climb_target(physics: &Physics, ledge: &Ledge) -> Option<Vec3> {
    [0.5, 0.36, 0.22].into_iter().find_map(|inside| {
        let feet = ledge.edge - ledge.normal * inside;
        let ground = motor::probe(physics, Stance::LOW, feet, 0.25, group::WALKABLE)?;
        let feet = feet.with_y(ground.height);
        (ground.walkable() && motor::fits(physics, Stance::LOW, feet, group::WALKABLE))
            .then_some(feet)
    })
}

/// Edge of a wall within `max` metres ahead of the body whose top is between `min_rise` and
/// `max_rise` above the feet.
pub(crate) fn find_ledge(
    physics: &Physics,
    feet: Vec3,
    dir: Vec3,
    min_rise: f32,
    max_rise: f32,
    max: f32,
) -> Option<Ledge> {
    let mask = group::STATIC | group::MOVING;
    let head = Vec3::new(feet.x, feet.y + max_rise + 0.06, feet.z);
    let far = metrics::PLAYER_RADIUS + max;
    // The space over the edge must be open.
    if physics.ray(head, dir, far, mask).is_some() {
        return None;
    }
    [far - 0.05, far * 0.8, far * 0.62]
        .into_iter()
        .find_map(|ahead| {
            let top = physics.ray(
                head + dir * ahead,
                Vec3::NEG_Y,
                max_rise - min_rise + 0.06,
                mask,
            )?;
            if top.normal.y < 0.7 {
                return None;
            }
            // The face just below the top gives the edge line and which way it looks.
            let under = Vec3::new(feet.x, top.point.y - 0.07, feet.z);
            let face = physics.ray(under, dir, far + 0.05, mask)?;
            let normal = flat(face.normal).try_normalize()?;
            if face.normal.y.abs() > 0.4 {
                return None;
            }
            let square = physics
                .ray(under, -normal, far + 0.05, mask)
                .unwrap_or(face);
            Some(Ledge {
                edge: square.point.with_y(top.point.y),
                normal,
            })
        })
}

struct Obstacle {
    ledge: Ledge,
    top: f32,
    /// Landing point behind it and whether there is ground; `None` if it is too deep to clear.
    far: Option<(Vec3, bool)>,
}

/// Low obstacle ahead of a grounded character.
fn find_obstacle(physics: &Physics, feet: Vec3, dir: Vec3, reach: f32) -> Option<Obstacle> {
    const DEEPEST: f32 = 1.9;
    let ledge = find_ledge(
        physics,
        feet,
        dir,
        metrics::STEP_HEIGHT + 0.02,
        metrics::VAULT_HEIGHT + 0.03,
        reach,
    )?;
    if ledge.normal.dot(dir) > -0.6 {
        return None;
    }
    let top = ledge.edge.y;
    let mask = group::WALKABLE;
    let mut far = None;
    let mut ahead = 0.3;
    while ahead < DEEPEST {
        let above = ledge.edge + dir * ahead + Vec3::Y * 0.3;
        // Anything standing on top rules the move out.
        if !physics.clear(ledge.edge + Vec3::Y * 0.3 - dir * 0.2, above, mask) {
            return None;
        }
        match physics.ray(above, Vec3::NEG_Y, 0.55, mask) {
            Some(hit) if hit.point.y > top + 0.12 => return None,
            Some(_) => ahead += 0.1,
            None => {
                far = Some(ledge.edge + dir * (ahead + metrics::PLAYER_RADIUS + 0.12));
                break;
            }
        }
    }
    let far = match far {
        None => None,
        Some(point) => {
            let ground = physics.ray(
                point.with_y(top + 0.2),
                Vec3::NEG_Y,
                1.6 + top - feet.y,
                mask,
            );
            let to = point.with_y(ground.map_or(feet.y, |g| g.point.y));
            if !motor::fits(physics, Stance::LOW, to, mask) {
                return None;
            }
            Some((to, ground.is_some()))
        }
    };
    Some(Obstacle { ledge, top, far })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrace_ledge_is_found_from_a_jump() {
        let physics = Physics::new();
        // Upper terrace: top 2.9; feet at the apex of a jump.
        let feet = Vec3::new(1.0, 1.2, slm_level::causeway::LEDGE + 0.5);
        let ledge = find_ledge(&physics, feet, Vec3::NEG_Z, 0.45, HAND_REACH, 0.34).unwrap();
        assert!(
            ledge
                .edge
                .distance(Vec3::new(1.0, 2.9, slm_level::causeway::LEDGE))
                < 0.02,
            "{ledge:?}"
        );
        assert!(ledge.normal.distance(Vec3::Z) < 0.01);
        assert!(climb_target(&physics, &ledge).is_some());
    }

    #[test]
    fn corridor_rubble_is_a_vault() {
        let physics = Physics::new();
        let feet = Vec3::new(-1.8, 0.0, -13.7);
        let o = find_obstacle(&physics, feet, Vec3::NEG_Z, 0.5).unwrap();
        let (to, lands) = o.far.unwrap();
        assert!(
            (o.top - 1.0).abs() < 0.01 && lands && to.z < -15.6 && to.y.abs() < 0.02,
            "{to}"
        );
        assert!(find_obstacle(&physics, Vec3::new(0.0, 0.0, -11.0), Vec3::NEG_Z, 0.5).is_none());
    }
}
