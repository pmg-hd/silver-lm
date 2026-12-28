//! Crossing the camp unseen: waits in the grass until a back is turned, then follows it.

use glam::Vec3;
use slm_core::input::Buttons;
use slm_core::math::{flat, yaw_forward};
use slm_core::view::ActorId;
use slm_level::terrain;

use super::fight::behind;
use super::{Look, Order, Taps};
use crate::Game;
use crate::enemies::{Encounter, Enemy};
use crate::physics::group;
use crate::sim::Sim;

/// Whom she takes in which order, as indices of the patrols of the layout, and where she waits for
/// a chance. The grass hides her a step away from where the first one pauses; the second place is
/// out of sight of the whole route of the walker, just behind where he turns.
const PLAN: [(u32, Option<(f32, f32)>); 3] = [
    (0, Some((-11.4, -152.2))),
    (2, Some((5.0, -150.5))),
    (1, None),
];
/// How far away she still goes for a back.
const CHANCE: f32 = 9.0;
/// Close enough for a takedown.
const STRIKE: f32 = 2.5;

#[derive(Default)]
pub(super) struct Shadow {
    taps: Taps,
    /// Has left her hide for the back in front of her.
    hunting: bool,
    target: Option<ActorId>,
    /// On her way across the open to the next hide.
    crossing: bool,
}

impl Shadow {
    pub fn think(&mut self, game: &Game, dt: f32) -> Order {
        let sim = game.sim();
        let feet = sim.player.pos;
        let mut order = Order {
            held: Buttons::CROUCH | self.taps.step(dt),
            ..Order::default()
        };
        let first = Encounter::Camp.first_id();
        let next = PLAN.iter().find_map(|(i, hide)| {
            let prey = sim.enemies.get(first + i).filter(|e| e.alive())?;
            Some((prey, *hide))
        });
        let Some((prey, hide)) = next else {
            return order;
        };
        // A safe pursuit ends with its target, even if the next patrol also faces away.
        if self.target != Some(prey.id) {
            self.target = Some(prey.id);
            self.hunting = false;
            self.crossing = false;
        }
        let gap = flat(prey.pos - feet).length();
        // Nobody else may be looking at the one who is about to vanish.
        let alone = sim
            .enemies
            .of(Encounter::Camp)
            .filter(|e| e.alive() && e.id != prey.id)
            .all(|e| !watches(sim, e, prey.pos, 22.0, prey.id));
        if gap < STRIKE && alone {
            order.look = Look::At(prey.center());
            order.go = flat(prey.pos - feet).normalize_or_zero() * 0.4;
            self.taps.tap(Buttons::LIGHT);
            return order;
        }
        let unseen = |range: f32| {
            sim.enemies
                .of(Encounter::Camp)
                .filter(|e| e.alive())
                .all(|e| !watches(sim, e, feet, range, prey.id))
        };
        // Goes while nobody looks this way, and back into hiding as soon as somebody does.
        // Worth it only if she catches up before he reaches the end of his way and turns around.
        let post = (prey.id - first) as usize;
        let left = slm_level::layout().troopers[post]
            .points
            .iter()
            .map(|end| flat(*end - prey.pos))
            .filter(|way| way.dot(flat(prey.vel)) > 0.0)
            .map(|way| way.length())
            .fold(0.0, f32::max);
        let leaving = flat(prey.vel).dot(prey.pos - feet) > 0.0 && left > gap * 1.3;
        self.hunting = match self.hunting {
            true => alone && unseen(12.0),
            false => gap < CHANCE && leaving && alone && unseen(26.0),
        };
        let hide = hide
            .filter(|_| !self.hunting)
            .map(|(x, z)| terrain::point(x, z));
        let Some(mut hide) = hide else {
            order.look = Look::At(prey.center());
            order.go = around(prey, feet);
            return order;
        };
        // Across the open only behind the back of the one she is after; until then in the grass.
        let turned = flat(prey.vel).dot(prey.pos - hide) > 0.5;
        self.crossing =
            flat(hide - feet).length() > 0.5 && (self.crossing || turned && unseen(26.0));
        if !self.crossing
            && flat(hide - feet).length() > 0.5
            && let Some((x, z)) = PLAN[0].1
        {
            hide = terrain::point(x, z);
        }
        let way = flat(hide - feet);
        if way.length() > 0.3 {
            order.go = way.normalize() * (way.length() * 1.5).clamp(0.3, 1.0);
            order.look = if way.length() > 2.0 {
                Look::Ahead
            } else {
                Look::At(prey.center())
            };
        } else {
            order.look = Look::At(prey.center());
        }
        order
    }
}

/// Way to the back of `prey` that keeps out of its sight.
fn around(prey: &Enemy, feet: Vec3) -> Vec3 {
    let from = flat(feet - prey.pos);
    let ahead = yaw_forward(prey.yaw);
    let front = from.normalize_or_zero().dot(ahead);
    if front < -0.2 {
        return flat(behind(prey, 1.2) - feet).normalize_or_zero();
    }
    // Still level with it or in front: circles at a distance, on the side she is on.
    let mut tangent = Vec3::new(-from.z, 0.0, from.x).normalize_or_zero();
    if tangent.dot(ahead) > 0.0 {
        tangent = -tangent;
    }
    let outwards = from.normalize_or_zero() * if from.length() < 7.0 { 0.6 } else { 0.0 };
    (tangent + outwards).normalize_or_zero()
}

/// Whether `enemy` sees or may see in a moment somebody at `point` within `range`. A walker who
/// stands still is about to turn, and nobody knows which way.
fn watches(sim: &Sim, enemy: &Enemy, point: Vec3, range: f32, prey: ActorId) -> bool {
    let to = flat(point - enemy.pos);
    let post = (enemy.id - Encounter::Camp.first_id()) as usize;
    let walker = slm_level::layout().troopers[post].points.len() > 1;
    let turning = walker && enemy.id != prey && flat(enemy.vel).length() < 0.3;
    to.length() < range
        && (turning || yaw_forward(enemy.yaw).angle_between(to) < 1.1)
        && sim
            .physics
            .clear(enemy.eyes(), point + Vec3::Y * 0.9, group::OPAQUE)
}
