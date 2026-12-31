//! The fight between Silver and the enemies.
//!
//! Every simulation step runs in this order:
//! 1. `Player::step` moves Silver and leaves what she did: a [`Strike`] while the blade cuts and
//!    the bullets she fired;
//! 2. [`step`] lets those hit, runs [`Enemies::step`](crate::enemies::Enemies::step) and lets the
//!    blows and bullets of the enemies meet Silver, who parries, dodges or suffers them;
//! 3. music, camera, HUD and the speed of time follow from the result.
//!
//! # For the director and the story
//!
//! * [`Combat::acts`] says what the player performed **in this step**. Read it once per step, after
//!   [`step`]; lessons are learnt from it wherever it happens.
//! * `sim.enemies` answers questions and starts encounters, see [`crate::enemies`].
//! * [`Combat::fighting`] is true from the first alarm until a moment after the last enemy.
//! * `sim.soren` is `Some` while Soren is on stage; the story owns every field.
//! * The weapons work once `player.arms` has them: from the altar, or [`Arms::all`] in later
//!   checkpoints.
//!
//! Glints ([`GameEvent::EnemyTelegraph`]) use [`tuning::PARRY_LEAD`] unless a
//! specific attack needs an earlier warning, as in [`tuning::WARDEN_SLAM`].
//!
//! [`Arms::all`]: crate::player::Arms::all

pub mod aim;
mod bodies;
mod hud;
mod resolve;
mod shield;
pub mod shots;
pub mod tempo;
pub mod tuning;

use bitflags::bitflags;
use glam::Vec3;
use slm_core::events::{GameEvent, Rub};
use slm_core::input::Buttons;
use slm_core::math::{damp, damp_vec3, flat};
use slm_core::view::{ActorId, ActorKind, PropView};

pub use hud::fill as fill_hud;
pub(crate) use hud::incoming;
use shield::TornShield;
use shots::Bullet;
use tempo::Tempo;

use crate::camera::{CameraAsk, Group};
use crate::enemies::{Blow, Committed, Encounter, Fire, Noise, Prey, Status};
use crate::physics::Physics;
use crate::player::{Player, State};
use crate::sim::Sim;

bitflags! {
    /// What the player performed during the current step.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct PlayerActs: u64 {
        /// Took sword and pistols from the altar.
        const TAKE_WEAPONS  = 1 << 0;
        /// A light cut started; `COMBO` when it was the last of the four.
        const LIGHT         = 1 << 1;
        const COMBO         = 1 << 2;
        const LAUNCHER      = 1 << 3;
        /// The launcher threw somebody in the air.
        const LAUNCH_OK     = 1 << 4;
        const AIR_COMBO     = 1 << 5;
        const PLUNGE        = 1 << 6;
        /// Raised the guard, whatever came of it.
        const GUARD         = 1 << 7;
        /// Stopped an attack: late block or perfect parry.
        const PARRY_OK      = 1 << 8;
        const PARRY_PERFECT = 1 << 9;
        /// Dodged, whatever came of it.
        const DODGE         = 1 << 10;
        /// An attack went through her while dodging.
        const DODGE_OK      = 1 << 11;
        const DODGE_PERFECT = 1 << 12;
        const AIM           = 1 << 13;
        const SHOOT         = 1 << 14;
        const SHOOT_HIT     = 1 << 15;
        const TAKEDOWN      = 1 << 16;
        /// The takedown was on somebody who never knew.
        const STEALTH_KILL  = 1 << 17;
        const SHIELD_TEAR   = 1 << 18;
        /// Pulled a light enemy to her, or herself to a heavy one.
        const GRAPPLE_FOE   = 1 << 19;
        const HEAL          = 1 << 20;
        const LOCK_ON       = 1 << 21;
        const HIT           = 1 << 22;
        const KILL          = 1 << 23;
        const HURT          = 1 << 24;
        /// A blow that cannot be parried went through her guard.
        const GUARD_FAILED  = 1 << 25;
        /// A blow, a counter or a throw added a link to the chain.
        const CHAIN         = 1 << 27;
        /// Turned under a blow and answered it; `COUNTER_DOUBLE` when there were two.
        const COUNTER        = 1 << 28;
        const COUNTER_DOUBLE = 1 << 29;
        const GRAB          = 1 << 30;
        const THROW         = 1 << 31;
        /// Whoever she threw hit somebody.
        const THROW_HIT     = 1 << 32;
        const VAULT_OVER    = 1 << 33;
        const FINISHER      = 1 << 34;
    }
}

/// A cut of Silver in one of the steps in which the blade is dangerous.
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub kind: StrikeKind,
    pub cut: &'static tuning::Cut,
    pub feet: Vec3,
    pub dir: Vec3,
    /// Same number for all steps of one swing: nobody is hit twice by it.
    pub serial: u32,
    /// Riposte after a perfect parry.
    pub bonus: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrikeKind {
    Light(u8),
    Launcher,
    Air(u8),
    Plunge,
    Takedown(ActorId),
    /// End of a leap between enemies.
    Leap,
    /// Answer to a blow; it is only meant for whoever struck.
    Counter(ActorId),
}

/// Links of her chain with which the blade glows in full.
const FLOW_FULL: f32 = 12.0;
/// A group is framed for this long after it is none, in seconds.
const GROUP_TAIL: f32 = 1.2;

#[derive(Default)]
pub struct Combat {
    /// What the player performed in this step.
    pub acts: PlayerActs,
    pub tempo: Tempo,
    pub bullets: Vec<Bullet>,
    /// Enemy chosen with the lock-on button.
    pub lock: Option<ActorId>,
    /// Weapons are being used against Silver, or were a moment ago.
    pub fighting: bool,
    /// 0..1 for the music.
    pub threat: f32,
    pub stealth: f32,
    blows: Vec<Blow>,
    /// Swing being resolved and who it has already hit.
    struck: (u32, Vec<ActorId>),
    /// Last swing that hit each crate.
    struck_crates: std::collections::BTreeMap<hecs::Entity, u32>,
    /// Where pain came from, with its remaining life 0..1.
    pains: Vec<(Vec3, f32)>,
    calm: f32,
    /// How much of her chain the blade shows, 0..1.
    pub glow: f32,
    /// The enemies around her, and how much longer they stay a group once they are not.
    group: Option<(Group, f32)>,
    /// Members of the current crowd, including the last one standing.
    crowd_foes: Vec<ActorId>,
    /// Vials emptied in the current fight. A defeat gives them back.
    drunk: u8,
    shield: Option<TornShield>,
}

impl Combat {
    /// Before `Player::step`.
    pub fn begin(&mut self) {
        self.acts = PlayerActs::empty();
    }

    pub fn clear(&mut self) {
        self.bullets.clear();
        self.blows.clear();
        self.pains.clear();
        self.tempo.clear();
        self.lock = None;
        self.fighting = false;
        self.calm = 0.0;
        self.threat = 0.0;
        self.glow = 0.0;
        self.group = None;
        self.crowd_foes.clear();
    }

    pub fn props(&self, out: &mut Vec<PropView>) {
        out.extend(self.shield.iter().map(TornShield::view));
    }

    /// The torn shield sliding to a halt.
    pub fn rub(&self, physics: &Physics) -> Option<Rub> {
        self.shield.as_ref()?.rub(physics)
    }

    /// The torn shield is only there while its owner lost it.
    fn forget_shield(&mut self) {
        self.shield = None;
    }
}

/// Everything after `Player::step`. `first_event` is where the events of this step begin.
pub fn step(sim: &mut Sim, first_event: usize, dt: f32) {
    // Take attendance before the first hit. A sweep can finish a whole group at once.
    if in_crowd(sim) {
        let foes = &mut sim.combat.crowd_foes;
        for id in nearby_hostiles(&sim.enemies, sim.player.pos) {
            if !foes.contains(&id) {
                foes.push(id);
            }
        }
    }
    let noises: Vec<Noise> = sim.events[first_event..]
        .iter()
        .filter_map(Noise::of)
        .collect();
    resolve::beam(sim);
    resolve::strike(sim);
    sim.combat.bullets.append(&mut sim.player.shots);

    let prey = prey(&sim.player, &sim.rescue, sim.combat.tempo.haste());
    let mut blows = std::mem::take(&mut sim.combat.blows);
    sim.enemies.step(
        prey,
        &noises,
        &mut sim.physics,
        &mut Fire {
            blows: &mut blows,
            bullets: &mut sim.combat.bullets,
            events: &mut sim.events,
        },
        dt,
    );
    bodies::step(sim);
    for blow in blows.drain(..) {
        resolve::blow(sim, &blow);
    }
    sim.combat.blows = blows;
    resolve::bullets(sim, dt);
    // Spells and the echo can finish an enemy, break a shield or end a crowd.
    sim.step_magic(first_event, dt);
    recover_from_crowd(sim);

    // A pull, a cut or a bullet can all bring down the same shield.
    for event in &sim.events[first_event..] {
        if let GameEvent::ShieldTorn { pos } = *event {
            let hand = if sim.combat.acts.contains(PlayerActs::SHIELD_TEAR) {
                sim.player.pos
            } else {
                pos
            };
            sim.combat.shield = Some(TornShield::torn(pos, hand, sim.player.yaw));
            sim.combat.tempo.hit(0.12);
            sim.camera.shake(0.5);
        }
    }
    if let Some(shield) = &mut sim.combat.shield
        && let Some(hit) = shield.step(&sim.physics, dt)
    {
        sim.events.push(GameEvent::Impact { hit, noise: 0.0 });
    }
    mood(sim, dt);
    lock_on(sim);
    gather(sim, dt);
    sim.camera_ask = camera(sim);
    sim.combat.tempo.step(dt);
    sim.atmosphere.time_scale = sim.combat.tempo.scale();
    sim.atmosphere.focus_time = sim.combat.tempo.focus();
}

/// `haste` is how much faster than her enemies she lives: what she does in her time takes less of
/// theirs.
fn prey(player: &Player, rescue: &crate::rescue::Rescue, haste: f32) -> Prey {
    let committed = match &player.state {
        State::Leap(leap) if leap.airborne(player.time) => Some(Committed::Leap {
            lands_in: (leap.contact() - player.time) / haste,
        }),
        State::Hold(hold) if hold.holding() => Some(Committed::Holding),
        _ => None,
    };
    let out = matches!(player.state, State::Fallen | State::Wake { .. }) || rescue.active();
    Prey {
        feet: player.pos,
        center: player.center(),
        head: player.pos + Vec3::Y * (player.stance.height * 0.93),
        velocity: player.vel,
        // The lake hides her as well as the tall grass does.
        cover: if player.submerged { 1.0 } else { player.cover },
        low: matches!(player.state, State::Crouch | State::Slide(_)),
        out,
        committed,
        links: player.flow.links(),
    }
}

fn nearby_hostiles(
    enemies: &crate::enemies::Enemies,
    feet: Vec3,
) -> impl Iterator<Item = ActorId> + '_ {
    enemies
        .iter()
        .filter(move |e| e.hostile() && e.pos.distance(feet) < tuning::CROWD_RANGE)
        .map(|e| e.id)
}

fn in_crowd(sim: &Sim) -> bool {
    nearby_hostiles(&sim.enemies, sim.player.pos)
        .nth(tuning::CROWD - 1)
        .is_some()
}

/// A knockout pays once, whatever delivered the last hit. A stagger, a
/// temporary knockdown or despawning an encounter pays nothing.
fn recover_from_crowd(sim: &mut Sim) {
    let mut defeated = 0;
    sim.combat.crowd_foes.retain(|&id| {
        let Some(foe) = sim.enemies.get(id) else {
            return false;
        };
        if !foe.alive() {
            defeated += 1;
        }
        foe.hostile()
    });
    let hp = sim.player.health;
    if defeated > 0 && hp > 0.0 && hp < 1.0 {
        sim.player.health = (hp + tuning::CROWD_RECOVERY * defeated as f32).min(1.0);
        sim.events.push(GameEvent::Heal {
            pos: sim.player.center(),
        });
    }
}

/// Whether there is a fight and how it feels.
fn mood(sim: &mut Sim, dt: f32) {
    let feet = sim.player.pos;
    let near = |pos: Vec3| pos.distance(feet) < 55.0;
    let engaged = sim
        .enemies
        .iter()
        .filter(|e| e.hostile() && near(e.pos))
        .count();
    let combat = &mut sim.combat;
    if engaged > 0 {
        combat.calm = 0.0;
        if !combat.fighting {
            combat.fighting = true;
            sim.events.push(GameEvent::CombatStart);
        }
    } else {
        combat.calm += dt;
        if combat.fighting && combat.calm > tuning::COMBAT_TAIL {
            combat.fighting = false;
            combat.crowd_foes.clear();
            combat.drunk = 0;
            sim.player.flow.end();
            sim.events.push(GameEvent::CombatEnd);
        }
    }
    let boss = sim.enemies.status(Encounter::Warden) == Status::Fighting;
    let threat = match engaged {
        _ if boss => 1.0,
        0 => 0.0,
        n => (0.55 + 0.15 * n as f32).min(1.0),
    };
    combat.threat = damp(
        combat.threat,
        threat,
        if threat > combat.threat { 4.0 } else { 0.8 },
        dt,
    );
    let sneaking = matches!(sim.player.state, State::Crouch) || sim.player.cover > 0.3;
    let hunted = sim
        .enemies
        .iter()
        .any(|e| e.unaware() && e.pos.distance(feet) < 26.0);
    let stealth = if hunted && engaged == 0 {
        if sneaking { 1.0 } else { 0.5 }
    } else {
        0.0
    };
    combat.stealth = damp(combat.stealth, stealth, 1.6, dt);
    combat.pains.retain_mut(|(_, life)| {
        *life -= dt / 1.4;
        *life > 0.0
    });
    if combat.fighting && combat.acts.contains(PlayerActs::HEAL) && sim.player.mana_drink.is_none()
    {
        combat.drunk = combat.drunk.saturating_add(1);
    }
    let links = sim.player.flow.links() as f32;
    let glow = (links / FLOW_FULL).min(1.0);
    combat.glow = damp(combat.glow, glow, 3.5, dt);
    let safe = !combat.fighting;
    sim.player.mend(safe, dt);
}

fn lock_on(sim: &mut Sim) {
    let foes = aim::lockable(&sim.enemies, sim.combat.lock);
    let flick = sim.camera.take_flick();
    let mut view = sim.camera.direction();
    if flick != 0.0 {
        view.eye = sim.camera.eye();
    }
    let combat = &mut sim.combat;
    if sim.controls.take(Buttons::LOCK_ON) {
        combat.lock = match combat.lock {
            Some(_) => None,
            None => aim::for_lock(&foes, view, None, 0.0),
        };
        if combat.lock.is_some() {
            combat.acts |= PlayerActs::LOCK_ON;
        }
        return;
    }
    let Some(id) = combat.lock else {
        return;
    };
    let gone = !foes
        .iter()
        .any(|f| f.id == id && f.center.distance(view.eye) < 42.0);
    if gone {
        // Goes on to the next one that is already fighting; never picks a fight by itself.
        let hostile: Vec<_> = foes.iter().copied().filter(|f| f.alert).collect();
        combat.lock = aim::for_lock(&hostile, view, Some(id), 0.0);
    } else if flick != 0.0
        && let Some(next) = aim::for_lock(&foes, view, Some(id), flick)
    {
        combat.lock = Some(next);
    }
}

/// Finds out whether several enemies are around her, for the camera. Drones are watched by looking
/// up, not by stepping back.
fn gather(sim: &mut Sim, dt: f32) {
    let feet = sim.player.pos;
    let known = &mut sim.combat.group;
    // Whoever is at the limit does not come and go.
    let range = if known.is_some() { 10.5 } else { 9.0 };
    let around: Vec<_> = sim
        .enemies
        .iter()
        .filter(|e| e.hostile() && e.kind != ActorKind::Drone)
        .filter(|e| flat(e.pos - feet).length() < range && (e.pos.y - feet.y).abs() < 4.0)
        .collect();
    if around.len() < 2 {
        *known = known
            .map(|(group, left)| (group, left - dt))
            .filter(|(_, left)| *left > 0.0);
        if let Some((group, _)) = known {
            (group.threat, group.veil) = (None, None);
        }
        return;
    }
    let count = around.len();
    let center = around.iter().map(|e| e.pos).sum::<Vec3>() / count as f32;
    let radius = around
        .iter()
        .map(|e| flat(e.pos - feet).length())
        .fold(0.0, f32::max);
    let threat = around
        .iter()
        .filter_map(|e| Some((e.center(), e.contact_in().filter(|left| *left < 1.0)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(at, _)| at);
    let eye = sim.camera.eye();
    let sight = flat(feet - eye);
    let veil = around.iter().map(|e| e.center()).find(|at| {
        let to = flat(*at - eye);
        let part = to.dot(sight) / sight.length_squared().max(0.1);
        (0.15..0.85).contains(&part) && (to - sight * part).length() < 0.5
    });
    // Deaths and arrivals move the middle at once; the picture follows slowly.
    let before = known.map_or(
        Group {
            center,
            radius,
            count: 0,
            threat,
            veil,
        },
        |(group, _)| group,
    );
    let group = Group {
        center: damp_vec3(before.center, center, 3.0, dt),
        radius: damp(before.radius, radius, 2.0, dt),
        count: count as u8,
        threat,
        veil,
    };
    *known = Some((group, GROUP_TAIL));
}

fn camera(sim: &Sim) -> CameraAsk {
    let locked = sim.combat.lock.and_then(|id| sim.enemies.get(id));
    CameraAsk {
        lock_on: locked.map(|e| e.center()),
        aiming: sim.player.guns.aiming,
        assist: sim.player.guns.target.map(|(_, point)| point),
        fighting: sim.combat.fighting,
        group: sim.combat.group.map(|(group, _)| group),
        landing: match &sim.player.state {
            State::Leap(leap) => Some(leap.to),
            _ => None,
        },
    }
}

/// Back to a checkpoint after a defeat: the fight starts again where it stood, and never with less
/// to win it than the time before. The Warden's hall always leaves her a vial.
pub fn retry(sim: &mut Sim) {
    let lock = sim.combat.lock;
    let boss = sim.enemies.status(Encounter::Warden) == Status::Fighting;
    sim.combat.clear();
    // The view stays on whoever she was fighting.
    sim.combat.lock = lock;
    let vials = sim
        .player
        .vials
        .saturating_add(std::mem::take(&mut sim.combat.drunk));
    sim.player.vials = vials.max(u8::from(boss));
    sim.enemies.retry(&mut sim.physics);
}

/// From the pause menu: everything not yet won starts from the beginning.
pub fn restart(sim: &mut Sim) {
    sim.combat.clear();
    sim.player.vials = sim
        .player
        .vials
        .saturating_add(std::mem::take(&mut sim.combat.drunk));
    sim.combat.forget_shield();
    for encounter in Encounter::ALL {
        match sim.enemies.status(encounter) {
            Status::Defeated | Status::Absent => {}
            // The story calls them in again when she reaches the right place.
            _ if matches!(encounter, Encounter::Relief) => {
                sim.enemies.post_relief(&mut sim.physics);
            }
            _ if encounter == Encounter::Quarry => sim.enemies.remove(encounter, &mut sim.physics),
            _ if encounter == Encounter::Drones => sim.enemies.airfield(&mut sim.physics),
            _ => sim.enemies.spawn(encounter, &mut sim.physics),
        }
    }
}
