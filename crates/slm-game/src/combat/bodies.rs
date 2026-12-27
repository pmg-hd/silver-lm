//! Thrown bodies meeting others, crates and walls.
//!
//! [`Enemy`](crate::enemies::Enemy) flies by itself and says what it touched. What comes of it is
//! decided here, after everybody has moved and before the blows of the step are resolved.
//!
//! They are not bodies of the solver: they move like everybody else, so a throw always ends the
//! same way for the same input. Whoever is hit flies on as the next piece of the domino, at most
//! [`tuning::DOMINO`](super::tuning::DOMINO) deep and never twice in the same throw.

use glam::Vec3;
use rapier3d::prelude::ColliderHandle;
use slm_core::events::{GameEvent, Impact, SurfaceKind, Thing};
use slm_core::math::flat;
use slm_core::view::{ActorId, ActorKind};

use super::PlayerActs;
use super::resolve::{dent, surface};
use super::tuning as t;
use crate::enemies::{Act, Effect, Lift, Source, Touch, Wound};
use crate::level::Crate;
use crate::motor;
use crate::physics::group;
use crate::sim::Sim;

/// Bodies touch a little before their capsules do: arms and legs stick out.
const SPREAD: f32 = 0.12;
/// A flying body is about this high.
const DEPTH: f32 = 1.35;

/// A body in the air at the end of a step.
struct Flight {
    id: ActorId,
    kind: ActorKind,
    serial: u32,
    depth: u8,
    bounced: bool,
}

/// Lets everybody who flies out of her hands hit what is in the way.
pub fn step(sim: &mut Sim) {
    // Where the player looks decides who attacks from out of sight in the next step.
    sim.enemies.watch(sim.camera.direction());
    let mut flights: Vec<Flight> = sim
        .enemies
        .iter()
        .filter_map(|e| match e.act {
            Act::Thrown {
                serial,
                depth,
                bounced,
                ..
            } => Some(Flight {
                id: e.id,
                kind: e.kind,
                serial,
                depth,
                bounced,
            }),
            _ => None,
        })
        .collect();
    // The order of the list depends on who came when; the one of their numbers does not.
    flights.sort_by_key(|f| f.id);
    let mut broken: Vec<ColliderHandle> = Vec::new();
    for flight in flights {
        meet_others(sim, &flight);
        let touch = sim.enemies.get_mut(flight.id).and_then(|e| e.take_touch());
        if let Some(mut touch) = touch {
            // What somebody else broke a moment ago is no longer there to be met.
            touch.wall = touch.wall.filter(|w| !broken.contains(&w.collider));
            touch.floor = touch.floor.filter(|f| !broken.contains(f));
            broken.extend(meet_world(sim, &flight, &touch));
        }
    }
    let crowd = around(sim) >= t::CROWD;
    sim.combat.tempo.watch(crowd);
    if sim.enemies.take_victory() {
        sim.combat.tempo.finale();
    }
}

/// Hostile foes that make a crowd of the fight.
fn around(sim: &Sim) -> usize {
    let feet = sim.player.pos;
    sim.enemies
        .iter()
        .filter(|e| e.hostile() && e.pos.distance(feet) < t::CROWD_RANGE)
        .count()
}

fn meet_others(sim: &mut Sim, flight: &Flight) {
    let Some(me) = sim.enemies.get(flight.id) else {
        return;
    };
    let (pos, velocity, radius) = (me.pos, me.vel, me.stance().radius);
    let mut met: Vec<_> = sim
        .enemies
        .iter()
        .filter(|e| e.id != flight.id && e.alive() && e.struck_by() != Some(flight.serial))
        .filter(|e| !e.in_her_hands() && !e.is_floored() && !matches!(e.act, Act::Seized))
        .filter(|e| {
            let to = flat(e.pos - pos);
            let near = to.length() < radius + e.stance().radius + SPREAD;
            let above = pos.y - e.pos.y;
            let level = above < e.stance().height - 0.3 && above > -DEPTH;
            near && level && (velocity.dot(to) > 0.0 || to.length() < radius)
        })
        .map(|e| (e.id, e.kind, e.pos, e.is_light()))
        .collect();
    met.sort_by_key(|m| m.0);
    for (id, kind, at, light) in met {
        let Some(velocity) = sim.enemies.get(flight.id).map(|e| e.vel) else {
            return;
        };
        let along = flat(velocity).normalize_or(Vec3::NEG_Z);
        let away = flat(at - pos).normalize_or(along);
        let point = pos + flat(at - pos) * 0.5 + Vec3::Y;
        let speed = velocity.length();
        impact(sim, flight.kind, point, surface(kind), speed);
        sim.combat.tempo.hit(t::BODY_HITSTOP);
        sim.camera.shake(0.22);
        sim.combat.acts |= PlayerActs::THROW_HIT;
        if light {
            // Partly where the blow comes from, partly where it goes: a row falls like a fan.
            let on = (along * 0.6 + away * 0.6).normalize_or(along);
            let push = on * (speed * 0.62).clamp(4.0, 8.0) + Vec3::Y * 2.6;
            if let Some(foe) = sim.enemies.get_mut(id) {
                foe.meet_throw(flight.serial);
                if flight.depth < t::DOMINO {
                    foe.bowl_over(push, flight.serial, flight.depth + 1);
                }
            }
            hurt(sim, id, t::BODY_ON_BODY, on, point);
            slow(sim, flight.id, velocity * t::BODY_SLOWED);
            hurt(sim, flight.id, t::BODY_ON_BODY, along, point);
        } else {
            if let Some(foe) = sim.enemies.get_mut(id) {
                foe.meet_throw(flight.serial);
                foe.rammed(along, &mut sim.events);
            }
            slow(sim, flight.id, -along * 1.2 + Vec3::Y * velocity.y.min(0.0));
            spent(sim, flight.id);
            hurt(sim, flight.id, t::BODY_ON_HEAVY, along, point);
        }
    }
}

/// Says which crate he broke, if any.
fn meet_world(sim: &mut Sim, flight: &Flight, touch: &Touch) -> Option<ColliderHandle> {
    let before = touch.velocity;
    let along = flat(before).normalize_or(Vec3::NEG_Z);
    let wall = touch.wall.map(|w| w.collider);
    let crate_ = [wall, touch.floor]
        .into_iter()
        .flatten()
        .find_map(|collider| Some((crate_with(sim, collider)?, collider)));
    if let Some((entity, collider)) = crate_ {
        let foe = sim.enemies.get(flight.id)?;
        let point = foe.pos + Vec3::Y * 0.8;
        // One is enough: it is a whole soldier.
        dent(sim, entity, f32::MAX, along);
        impact(sim, flight.kind, point, SurfaceKind::Metal, before.length());
        sim.combat.tempo.hit(t::BODY_HITSTOP);
        sim.camera.shake(0.24);
        slow(sim, flight.id, before * t::CRATE_SLOWED);
        hurt(sim, flight.id, t::BODY_ON_CRATE, along, point);
        return Some(collider);
    }
    if let Some(wall) = touch.wall
        && !flight.bounced
        && -before.dot(wall.normal) > t::WALL_SPEED
    {
        let speed = -before.dot(wall.normal);
        let surface = sim.physics.surface(wall.collider, wall.point);
        impact(sim, flight.kind, wall.point, surface, speed);
        sim.combat.tempo.hit(t::WALL_HITSTOP);
        sim.camera.shake(0.36);
        // All of it stays in the wall: he slides down with his back to it.
        slow(
            sim,
            flight.id,
            wall.normal * 0.4 + Vec3::Y * before.y.min(0.6),
        );
        spent(sim, flight.id);
        hurt(sim, flight.id, t::BODY_ON_WALL, -wall.normal, wall.point);
    }
    touch.floor?;
    // The floor only hurts whoever had not already paid for his flight.
    let paid = sim
        .enemies
        .get(flight.id)
        .is_none_or(|e| matches!(e.act, Act::Thrown { bounced: true, .. }));
    if !paid {
        let at = sim.enemies.get(flight.id).map_or(Vec3::ZERO, |e| e.pos);
        hurt(sim, flight.id, t::BODY_ON_FLOOR, along, at);
    }
    let speed = (-before.y).max(before.length() * 0.45);
    if let Some(foe) = sim.enemies.get_mut(flight.id) {
        foe.sprawl(&sim.physics, &mut sim.events, speed);
    }
    None
}

fn crate_with(sim: &mut Sim, collider: ColliderHandle) -> Option<hecs::Entity> {
    sim.world
        .query_mut::<(hecs::Entity, &Crate)>()
        .into_iter()
        .find(|(_, c)| c.collider == collider)
        .map(|(entity, _)| entity)
}

fn slow(sim: &mut Sim, id: ActorId, velocity: Vec3) {
    if let Some(foe) = sim.enemies.get_mut(id) {
        foe.vel = velocity;
    }
}

/// Neither walls nor the floor hurt him any more in this flight.
fn spent(sim: &mut Sim, id: ActorId) {
    if let Some(foe) = sim.enemies.get_mut(id)
        && let Act::Thrown { bounced, .. } = &mut foe.act
    {
        *bounced = true;
    }
}

fn hurt(sim: &mut Sim, id: ActorId, damage: f32, dir: Vec3, point: Vec3) {
    let Some(foe) = sim.enemies.get_mut(id) else {
        return;
    };
    let wound = Wound {
        source: Source::Body,
        damage,
        stagger: 0.0,
        dir,
        push: 0.0,
        lift: Lift::None,
        point,
    };
    if foe.take(&wound, &mut sim.events) == Effect::Killed {
        sim.combat.acts |= PlayerActs::KILL;
    }
}

fn impact(sim: &mut Sim, kind: ActorKind, pos: Vec3, surface: SurfaceKind, speed: f32) {
    if let Some(thing) = Thing::body(kind) {
        let hit = Impact {
            pos,
            thing,
            surface,
            speed,
        };
        sim.events.push(GameEvent::Impact {
            hit,
            noise: t::JUGGLED_NOISE,
        });
    }
}

// --- Letting go ---------------------------------------------------------------------------------

/// She lets go of him with this velocity: where he goes was decided by her hand.
pub(super) fn release(sim: &mut Sim, id: ActorId, velocity: Vec3, serial: u32) {
    let Some(foe) = sim.enemies.get(id) else {
        return;
    };
    let stance = foe.stance();
    // In the whirl nothing stops him: he may be half inside a wall by now.
    let chest = sim.player.pos + stance.center();
    let way = flat(foe.pos - sim.player.pos);
    let shape = stance.capsule();
    let blocked = way.try_normalize().and_then(|dir| {
        let length = way.length();
        sim.physics
            .sweep(&shape, chest, dir, length, motor::SKIN, group::WALKABLE)
            .map(|hit| sim.player.pos + dir * hit.distance)
    });
    let from = match blocked {
        Some(at) => at.with_y(foe.pos.y),
        None => foe.pos,
    };
    let from = motor::unstick(&sim.physics, stance, from, group::WALKABLE);
    if let Some(foe) = sim.enemies.get_mut(id) {
        foe.pos = from;
        foe.hurl(velocity, serial);
    }
    sim.combat.tempo.hit(t::RELEASE_HITSTOP);
    sim.camera.shake(0.18);
}
