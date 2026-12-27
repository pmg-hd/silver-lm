//! Turns and places in a group: who attacks when, and who stands where.
//!
//! Everybody keeps his own head (see [`brawler`](super::brawler)); this is what they share. Two
//! rings go around her: a few close enough to strike, the rest farther out. A place is no fixed
//! spot but the direction somebody comes from anyway, pushed apart from his neighbours, so that
//! they surround her by themselves and nobody marches to a number.
//!
//! Turns are given by the moment a blow *lands*, never by when it starts: two that land together
//! cannot both be answered.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};
use slm_core::math::{flat, wrap_angle, yaw_forward, yaw_of};
use slm_core::view::ActorId;

use super::{Committed, Enemy, Prey};
use crate::combat::tuning as t;
use crate::player::ViewDir;
use crate::scenario::Drill;

/// Nobody changes rings for less than this many metres.
const SWAP: f32 = 1.3;
/// The fall of a comrade startles whoever is this close, for so long.
const STARTLED: f32 = 4.5;
const STARTLE_TIME: f32 = 0.55;
/// Angle that keeps somebody of the outer ring from standing right behind one of the inner.
const LANE: f32 = 0.42;
/// She is busy with somebody for this long after each cut.
const BUSY: f32 = 0.7;
/// Seconds before the one who lurks behind her hands over to another.
const LURK: f32 = 7.0;

/// Where somebody belongs around her.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub id: ActorId,
    /// Close enough to strike.
    pub inner: bool,
    /// Direction from her, as the yaw of somebody who looks that way.
    pub bearing: f32,
    pub radius: f32,
}

/// What everybody in a group agrees on. Brains read it through [`Scene`](super::Scene).
#[derive(Clone, Debug, Default)]
pub struct Crowd {
    /// Blows on their way: whose, when, and whether the player can see him.
    contacts: Vec<(ActorId, f32, bool)>,
    places: Vec<Place>,
    /// Out of the picture, or behind her back.
    unseen: Vec<ActorId>,
    /// Seconds left of the respect a long chain earns her.
    wary: f32,
    links: u32,
    /// Whom she is cutting right now.
    prey_of_hers: Option<ActorId>,
    /// Where somebody fell or flew a moment ago, and how long ago.
    shock: Option<(Vec3, f32)>,
    /// In the drill of the counter: who stays behind her, and for how long still.
    lurker: Option<(ActorId, f32)>,
    drill: Option<Drill>,
}

impl Crowd {
    pub(super) fn for_drill(drill: Drill) -> Self {
        Self {
            drill: Some(drill),
            ..Self::default()
        }
    }

    /// Before anybody moves.
    pub(super) fn step(&mut self, list: &[Enemy], prey: &Prey, view: Option<&ViewDir>, dt: f32) {
        self.unseen.clear();
        if let Some(view) = view {
            let hidden = list
                .iter()
                .filter(|e| !in_sight(view, e.center()) || behind(view, prey.feet, e.pos));
            self.unseen.extend(hidden.map(|e| e.id));
        }
        self.contacts.clear();
        for enemy in list {
            if let Some(left) = enemy.contact_in() {
                let seen = !self.unseen.contains(&enemy.id);
                self.contacts.push((enemy.id, left, seen));
            }
        }
        self.wary = (self.wary - dt).max(0.0);
        if prey.links != self.links {
            if prey.links > self.links && prey.links >= t::WARY_LINKS {
                self.wary = t::WARY_TIME;
            }
            self.links = prey.links;
        }
        self.prey_of_hers = list
            .iter()
            .filter(|e| e.is_brawler() && e.unhurt() < BUSY)
            .filter(|e| flat(e.pos - prey.feet).length() < 3.0)
            .min_by(|a, b| a.unhurt().total_cmp(&b.unhurt()))
            .map(|e| e.id);
        self.shock = self
            .shock
            .map(|(at, age)| (at, age + dt))
            .filter(|(_, age)| *age < STARTLE_TIME);
        if let Some(fallen) = list.iter().find(|e| e.is_brawler() && e.just_fell()) {
            self.shock = Some((fallen.pos, 0.0));
        }
        self.settle(list, prey, view, dt);
    }

    /// Hands out the places.
    fn settle(&mut self, list: &[Enemy], prey: &Prey, view: Option<&ViewDir>, dt: f32) {
        let present = |e: &&Enemy| e.is_brawler() && e.hostile() && !e.in_her_hands();
        let mut here: Vec<(Place, f32)> = list
            .iter()
            .filter(present)
            .map(|e| {
                let from = flat(e.pos - prey.feet);
                let inner = self.places.iter().any(|p| p.id == e.id && p.inner);
                let place = Place {
                    id: e.id,
                    inner,
                    bearing: yaw_of(from),
                    radius: 0.0,
                };
                (place, from.length())
            })
            .collect();
        // Whoever was already close keeps his place unless another is clearly closer.
        let rank = |(place, gap): &(Place, f32)| gap - if place.inner { SWAP } else { 0.0 };
        here.sort_by(|a, b| {
            rank(a)
                .total_cmp(&rank(b))
                .then_with(|| a.0.id.cmp(&b.0.id))
        });
        for (i, (place, _)) in here.iter_mut().enumerate() {
            place.inner = i < t::INNER_PLACES;
        }
        self.places = here.into_iter().map(|(place, _)| place).collect();
        self.choose_lurker(prey, view, dt);

        let wary = if self.wary > 0.0 { t::WARY_STEP } else { 0.0 };
        let before = self.places.clone();
        for place in &mut self.places {
            // No two rings are the same: some dare more than others.
            let habit = (place.id as f32 * 2.4).sin();
            place.radius = if place.inner {
                t::INNER_RING + 0.25 * habit + wary
            } else {
                let [near, far] = t::OUTER_RING;
                (near + far) * 0.5 + (far - near) * 0.5 * habit
            };
            let places = if place.inner {
                t::INNER_PLACES
            } else {
                t::OUTER_PLACES
            };
            // As far apart as the ring allows, but nobody runs half way around for it.
            let room = (TAU / places as f32).min(PI * 0.6);
            let push: f32 = before
                .iter()
                .filter(|p| p.id != place.id && p.inner == place.inner)
                .map(|p| {
                    let off = wrap_angle(place.bearing - p.bearing);
                    let side = if off == 0.0 {
                        (place.id as f32 - p.id as f32).signum()
                    } else {
                        off.signum()
                    };
                    side * (room - off.abs()).max(0.0)
                })
                .sum();
            // Those outside look between the ones in front: she sees them, and can leap to them.
            let lane: f32 = before
                .iter()
                .filter(|p| p.inner && !place.inner)
                .map(|p| {
                    let off = wrap_angle(place.bearing - p.bearing);
                    let side = if off < 0.0 { -1.0 } else { 1.0 };
                    side * (LANE - off.abs()).max(0.0)
                })
                .sum();
            place.bearing = wrap_angle(place.bearing + (push + lane).clamp(-0.7, 0.7));
        }
        if let (Some((id, _)), Some(view)) = (self.lurker, view)
            && let Some(place) = self.places.iter_mut().find(|p| p.id == id)
        {
            let behind = wrap_angle(view.yaw + PI);
            let off = wrap_angle(behind - place.bearing);
            place.bearing = wrap_angle(place.bearing + off.clamp(-0.7, 0.7));
        }
    }

    /// The drill of the counter is about the blow she does not see coming.
    fn choose_lurker(&mut self, prey: &Prey, view: Option<&ViewDir>, dt: f32) {
        let Some(view) = view.filter(|_| self.drill == Some(Drill::Counter)) else {
            return;
        };
        self.lurker = self
            .lurker
            .map(|(id, left)| (id, left - dt))
            .filter(|(id, left)| *left > 0.0 && self.places.iter().any(|p| p.id == *id));
        if self.lurker.is_some() || prey.out {
            return;
        }
        let behind = wrap_angle(view.yaw + PI);
        self.lurker = self
            .places
            .iter()
            .filter(|p| p.inner)
            .min_by(|a, b| {
                let off = |p: &Place| wrap_angle(p.bearing - behind).abs();
                off(a).total_cmp(&off(b))
            })
            .map(|p| (p.id, LURK));
    }

    // --- Questions ----------------------------------------------------------------------------

    pub fn place(&self, id: ActorId) -> Option<Place> {
        self.places.iter().copied().find(|p| p.id == id)
    }

    /// Whether he is where the player does not look: a blow of his needs a warning.
    pub fn unseen(&self, id: ActorId) -> bool {
        self.unseen.contains(&id)
    }

    /// A long chain made them careful.
    pub fn wary(&self) -> bool {
        self.wary > 0.0
    }

    /// Somebody close to `pos` has just fallen.
    pub fn startled(&self, pos: Vec3) -> bool {
        self.shock
            .is_some_and(|(at, _)| at.distance(pos) < STARTLED)
    }

    /// How much longer than usual they wait between blows.
    pub(super) fn calm(&self, id: ActorId) -> f32 {
        match self.drill {
            Some(Drill::Leap) => 4.5,
            Some(Drill::Throw) => 3.0,
            Some(Drill::Counter) if self.lurker.is_none_or(|(l, _)| l != id) => 2.6,
            _ => 1.0,
        }
    }

    /// How fast his patience runs out. While she is busy with one of them, the others see their
    /// chance: whoever only cuts and never looks around pays for it.
    pub(super) fn eagerness(&self, id: ActorId) -> f32 {
        let gentle = matches!(self.drill, Some(Drill::Leap | Drill::Throw));
        match self.prey_of_hers {
            Some(other) if other != id && !gentle => t::EAGER,
            _ => 1.0,
        }
    }

    /// Whether `id` may start a blow now that lands in `contact` seconds.
    pub fn grants(&self, id: ActorId, contact: f32, prey: &Prey) -> bool {
        let apart = self
            .contacts
            .iter()
            .filter(|(owner, ..)| *owner != id)
            .all(|(_, left, _)| (contact - left).abs() >= t::CONTACT_SPACING);
        let welcome = match prey.committed {
            Some(Committed::Leap { lands_in }) => contact > lands_in + 0.12,
            Some(Committed::Holding) => false,
            None => true,
        };
        // One she cannot see is a surprise, two are unfair.
        let fair = !self.unseen(id) || self.contacts.iter().all(|(.., seen)| *seen);
        apart && welcome && fair && !prey.out
    }

    /// Nobody of the group stands between `from` and her.
    pub(super) fn way_is_free(&self, id: ActorId, from: Vec3, prey: &Prey, list: &Peers) -> bool {
        let to = flat(prey.feet - from);
        let length = to.length();
        let dir = to.normalize_or_zero();
        list.iter().filter(|(other, ..)| *other != id).all(|p| {
            let off = flat(p.1 - from);
            let along = off.dot(dir);
            along < 0.0 || along > length || (off - dir * along).length() > 0.75
        })
    }
}

type Peers = [(ActorId, Vec3, f32)];

impl Place {
    /// The spot on the ring for somebody who circles `ahead` radians.
    pub fn spot(&self, feet: Vec3, ahead: f32) -> Vec3 {
        feet + yaw_forward(self.bearing + ahead) * self.radius
    }
}

/// Between her and the camera. He is in the picture, but the player looks past him.
fn behind(view: &ViewDir, feet: Vec3, pos: Vec3) -> bool {
    let to = flat(pos - feet);
    to.angle_between(flat(view.forward)) > 2.1
}

/// Well inside a 16:9 picture, the same as the arcs of the HUD use.
fn in_sight(view: &ViewDir, point: Vec3) -> bool {
    const HALF_WIDTH: f32 = 0.78;
    let right = Quat::from_rotation_y(view.yaw) * Vec3::X;
    let to = point - view.eye;
    let deep = to.dot(view.forward);
    deep > 0.6 && to.dot(right).abs() < deep * HALF_WIDTH
}
