//! Fighting: reads the same glints a player sees and answers after a human reaction time.

use glam::Vec3;
use slm_core::input::Buttons;
use slm_core::math::{Rng, flat, yaw_forward};
use slm_core::view::ActorKind;

use super::{Look, Order, Style, Taps};
use crate::Game;
use crate::enemies::{Act, Encounter, Enemy};
use crate::sim::Sim;

/// Presses the parry this long before contact.
const PARRY_AT: f32 = 0.10;
const DODGE_AT: f32 = 0.13;
/// Stops attacking when a blow is this close.
const WATCH: f32 = 0.5;
const SWORD_REACH: f32 = 3.0;
/// Nobody innocent may be this close to the line of fire, in radians.
const SPARE: f32 = crate::combat::tuning::SOFT_AIM + 0.06;
/// Closer than this the beam does not catch what the enemy carries.
const BEAM_ROOM: f32 = 4.2;

pub(super) struct Fighter {
    style: Style,
    rng: Rng,
    taps: Taps,
    /// Seconds until the next cut.
    rest: f32,
    cuts: u32,
    /// Seconds left of shooting before closing in again.
    shooting: f32,
    /// Seconds until pistols come up again.
    holster: f32,
    /// Blow already judged: `(enemy, answers it)`.
    judged: Option<(u32, bool)>,
    /// Side on which she circles.
    side: f32,
    turn_side: f32,
    /// Error of this answer in seconds.
    late: f32,
    /// Seconds until the beam may be thrown again.
    beam: f32,
}

impl Fighter {
    pub fn new(style: Style, seed: u64) -> Self {
        Self {
            style,
            rng: Rng::new(seed),
            taps: Taps::default(),
            rest: 0.0,
            cuts: 0,
            shooting: 0.0,
            holster: 2.0,
            judged: None,
            side: 1.0,
            turn_side: 0.0,
            late: 0.0,
            beam: 1.0,
        }
    }

    pub fn think(&mut self, game: &Game, encounter: Encounter, dt: f32) -> Order {
        let sim = game.sim();
        let feet = sim.player.pos;
        for clock in [
            &mut self.rest,
            &mut self.shooting,
            &mut self.holster,
            &mut self.beam,
            &mut self.turn_side,
        ] {
            *clock = (*clock - dt).max(0.0);
        }
        let Some(foe) = target(sim, encounter) else {
            // Nobody yet: walks to where they are expected.
            return Order {
                go: flat(meeting(encounter) - feet).clamp_length_max(3.0) / 3.0 * 0.5,
                look: Look::Ahead,
                held: self.taps.step(dt),
            };
        };
        let to = flat(foe.pos - feet);
        let gap = to.length();
        let dir = to.normalize_or(Vec3::NEG_Z);
        let across = Vec3::new(-dir.z, 0.0, dir.x);
        if self.turn_side <= 0.0 {
            self.side = -self.side;
            self.turn_side = self.rng.range(1.6, 3.4);
        }
        // Duels are framed by the lock; it would only get in the way against a group.
        let duel = matches!(encounter, Encounter::Guardian | Encounter::Shield | Encounter::Warden);
        if duel && sim.combat.lock.is_none() && foe.hostile() && gap < 14.0 && self.beam <= 0.0 {
            self.taps.tap(Buttons::LOCK_ON);
            self.beam = 0.5;
        }
        let mut order = Order {
            look: match sim.combat.lock {
                Some(_) => Look::Keep,
                None => Look::At(foe.center() + Vec3::Y * 0.2),
            },
            ..Order::default()
        };
        if encounter == Encounter::Drones && !foe.alert && gap > 14.0 {
            // After a retry the first drone can go down before the far pair
            // notices her. Cross the deck to bring them into the fight.
            order.go = dir;
            order.held = self.taps.step(dt);
            return order;
        }
        if !foe.hostile() && !foe.unaware() {
            // Rising statues and the Warden between phases: room and respect.
            order.go = if gap < 5.0 { -dir * 0.5 } else { Vec3::ZERO };
            order.held = self.taps.step(dt);
            return order;
        }

        let blow = self.danger(sim);
        if let Some((id, left, unblockable)) = blow {
            self.judge(id);
            let answers = self.judged.is_some_and(|(_, yes)| yes);
            let lead = if unblockable { DODGE_AT } else { PARRY_AT };
            if answers && left < lead + self.late {
                self.taps.tap(match unblockable {
                    true => Buttons::DODGE,
                    false => Buttons::PARRY,
                });
                if unblockable {
                    order.go = across * self.side;
                }
            }
            if left < WATCH {
                order.go += if gap > 2.2 { dir * 0.35 } else { Vec3::ZERO };
                order.held = self.taps.step(dt);
                return order;
            }
        } else {
            self.judged = None;
        }

        let hurt = sim.player.health
            < if self.style == Style::Clumsy {
                0.35
            } else {
                0.45
            };
        if hurt && sim.player.vials > 0 && blow.is_none_or(|(_, left, _)| left > 1.0) {
            order.go = -dir * 0.6 + across * self.side * 0.4;
            self.taps.tap(Buttons::HEAL);
            order.held = self.taps.step(dt);
            return order;
        }

        if foe.kind == ActorKind::Warden
            && foe.shield
            && self.beam <= 0.0
            && gap < 12.0
            && !matches!(foe.act, Act::Reel { .. })
        {
            // The shield comes off with the beam, and the beam needs some room.
            order.look = Look::Aim(foe.center());
            if gap > BEAM_ROOM {
                order.go = across * self.side * 0.3;
                self.taps.press(Buttons::GRAPPLE, 0.35);
                self.beam = self.rng.range(2.6, 4.4);
            } else {
                order.go = across * self.side * 0.4 - dir;
            }
            order.held = self.taps.step(dt);
            return order;
        }
        let flying = foe.kind == ActorKind::Drone && !matches!(foe.act, Act::Reel { .. });
        let shoots = self.shooting > 0.0 || flying && foe.center().y - feet.y > 2.0;
        if shoots && sim.player.arms.pistols && !foe.is_open() && gap > 2.5 {
            order.look = Look::Aim(foe.weak_point().unwrap_or(foe.center()));
            order.go = across * self.side * 0.7;
            // A lingering light tap would fire as soon as the pistols came up.
            order.held = Buttons::AIM | (self.taps.step(dt) - Buttons::LIGHT);
            if !endangers(sim, foe) {
                order.held |= Buttons::FIRE;
            }
            return order;
        }
        let far = gap > 6.5 && !foe.is_open();
        if far && sim.player.arms.pistols && self.holster <= 0.0 && !foe.is_juggled() {
            self.shooting = self.rng.range(0.7, 1.5);
            self.holster = self.shooting + self.rng.range(3.5, 7.0);
        }
        if far && foe.kind == ActorKind::Trooper && gap < 13.0 && self.beam <= 0.0 {
            order.look = Look::Aim(foe.center());
            self.taps.press(Buttons::GRAPPLE, 0.12);
            self.beam = self.rng.range(3.0, 5.0);
        }
        if gap > SWORD_REACH {
            order.go = dir + across * self.side * if gap > 6.0 { 0.25 } else { 0.0 };
            order.go = order.go.clamp_length_max(1.0);
        } else {
            order.go = dir * 0.3;
            self.cut(sim, foe);
        }
        order.held = self.taps.step(dt);
        order
    }

    /// Combos of three or four, now and then a launcher and what follows in the air.
    fn cut(&mut self, sim: &Sim, foe: &Enemy) {
        if self.rest > 0.0 {
            return;
        }
        let airborne = !sim.player.grounded();
        self.cuts += 1;
        let button = match self.cuts % 9 {
            _ if !sim.player.arms.sword || foe.is_open() => Buttons::LIGHT,
            0 if airborne => Buttons::HEAVY,
            5 if !airborne => Buttons::HEAVY,
            _ => Buttons::LIGHT,
        };
        let long = button == Buttons::HEAVY && !airborne;
        self.taps.press(button, if long { 0.32 } else { 0.06 });
        let pause = if self.cuts.is_multiple_of(4) {
            0.45
        } else {
            0.0
        };
        self.rest = match self.style {
            Style::Clumsy => self.rng.range(0.3, 0.8),
            _ => self.rng.range(0.22, 0.3) + pause,
        };
    }

    /// Decides once per blow whether she answers it, and how late.
    fn judge(&mut self, id: u32) {
        if self.judged.is_some_and(|(judged, _)| judged == id) {
            return;
        }
        let (skill, spread) = match self.style {
            Style::Clumsy => (0.55, 0.12),
            _ => (0.95, 0.03),
        };
        self.late = self.rng.range(-spread, spread * 0.5);
        self.judged = Some((id, self.rng.unit() < skill));
    }

    /// Next thing about to hit: `(who, seconds, unblockable)`.
    fn danger(&self, sim: &Sim) -> Option<(u32, f32, bool)> {
        let center = sim.player.center();
        let blows = sim.enemies.iter().filter_map(|e| match e.act {
            Act::Swing(swing) => {
                let near = flat(e.pos - center).length() < swing.reach + swing.lunge + 0.5;
                e.contact_in()
                    .filter(|_| near)
                    .map(|left| (e.id, left, swing.unblockable))
            }
            _ => None,
        });
        let bullets = sim
            .combat
            .bullets
            .iter()
            .filter(|b| b.hostile && b.damage > 0.0);
        let shots = bullets.filter_map(|b| {
            let to = center - b.position;
            let speed = b.velocity.length().max(1.0);
            let along = to.dot(b.velocity) / speed;
            let miss = (to - b.velocity / speed * along).length();
            // Bullets have no name of their own; a burst counts as one blow.
            (along > 0.0 && miss < 0.8).then_some((0, along / speed, false))
        });
        blows.chain(shots).min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// Whom she goes for: whoever is open first, then the closest. Anybody else who is after her
/// counts when the enemies she came for are not there.
fn target(sim: &Sim, encounter: Encounter) -> Option<&Enemy> {
    let feet = sim.player.pos;
    let worth = |e: &Enemy| {
        let bonus = if encounter == Encounter::Drones && e.kind == ActorKind::Drone {
            12.0
        } else if e.is_open() {
            6.0
        } else {
            0.0
        };
        flat(e.pos - feet).length() - bonus
    };
    let expected = sim.enemies.of(encounter).filter(|e| e.alive());
    let uninvited = sim.enemies.iter().filter(|e| e.alive() && e.alert);
    let first = |a: &&Enemy, b: &&Enemy| worth(a).total_cmp(&worth(b));
    expected.min_by(first).or_else(|| uninvited.min_by(first))
}

/// Whether a miss would wake somebody who suspects nothing. Bullets go where the camera looks,
/// which is not yet the target while it is still turning, and bend towards whoever is close to it.
/// Behind a near target they follow the line from her hands, not the one from the camera.
fn endangers(sim: &Sim, foe: &Enemy) -> bool {
    let view = sim.camera.direction();
    let hands = sim.player.center();
    let lines = [
        (view.eye, view.forward),
        (view.eye, foe.center() - view.eye),
        (hands, foe.center() - hands),
    ];
    sim.enemies
        .iter()
        .filter(|e| e.id != foe.id && e.unaware())
        .any(|e| {
            lines
                .iter()
                .any(|(from, aim)| (e.center() - *from).angle_between(*aim) < SPARE)
        })
}

/// Where to wait for the enemies of an encounter.
pub(super) fn meeting(encounter: Encounter) -> Vec3 {
    let layout = slm_level::layout();
    match encounter {
        Encounter::Vanguard => Vec3::new(0., 0., 46.),
        Encounter::Patrol => Vec3::new(0.,0.,4.),
        Encounter::Shield => slm_level::KNIGHT,
        Encounter::Guardian => layout.guardian,
        Encounter::Drones => slm_level::AIRFIELD,
        Encounter::Camp => layout.drill,
        Encounter::Mill => slm_level::aurelia::MILL,
        Encounter::Canopy => slm_level::canopy::CROWN,
        Encounter::Quarry => slm_level::road::YARD,
        Encounter::Relief => slm_level::forecourt::center(),
        Encounter::Warden | Encounter::Arena => layout.arena_center,
    }
}

/// Where `enemy` has its back.
pub(super) fn behind(enemy: &Enemy, distance: f32) -> Vec3 {
    enemy.pos - yaw_forward(enemy.yaw) * distance
}
