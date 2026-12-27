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
//! All numbers are in [`tuning`]. Glints ([`GameEvent::EnemyTelegraph`]) always come
//! [`tuning::PARRY_LEAD`] seconds before contact.
//!
//! [`Arms::all`]: crate::player::Arms::all

pub mod aim;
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
use slm_core::math::damp;
use slm_core::view::{ActorId, PropView};

pub use hud::fill as fill_hud;
use shield::TornShield;
use shots::Bullet;
use tempo::Tempo;

use crate::camera::CameraAsk;
use crate::enemies::{Blow, Encounter, Fire, Noise, Prey, Status};
use crate::physics::Physics;
use crate::player::{Player, State};
use crate::sim::Sim;

bitflags! {
    /// What the player performed during the current step.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct PlayerActs: u32 {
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
        /// Her blade bounced off a shield.
        const BOUNCED       = 1 << 26;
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
}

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
    let noises: Vec<Noise> = sim.events[first_event..]
        .iter()
        .filter_map(Noise::of)
        .collect();
    resolve::beam(sim);
    resolve::strike(sim);
    sim.combat.bullets.append(&mut sim.player.shots);

    let prey = prey(&sim.player, &sim.rescue);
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
    for blow in blows.drain(..) {
        resolve::blow(sim, &blow);
    }
    sim.combat.blows = blows;
    resolve::bullets(sim, dt);

    if let Some(shield) = &mut sim.combat.shield
        && let Some(hit) = shield.step(&sim.physics, dt)
    {
        sim.events.push(GameEvent::Impact { hit, noise: 0.0 });
    }
    mood(sim, dt);
    lock_on(sim);
    sim.camera_ask = camera(sim);
    sim.combat.tempo.step(dt);
    sim.atmosphere.time_scale = sim.combat.tempo.scale();
    sim.atmosphere.focus_time = sim.combat.tempo.focus();
}

fn prey(player: &Player, rescue: &crate::rescue::Rescue) -> Prey {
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
            combat.drunk = 0;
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
    if combat.fighting && combat.acts.contains(PlayerActs::HEAL) {
        combat.drunk += 1;
    }
    let safe = !combat.fighting;
    sim.player.mend(safe, dt);
}

fn lock_on(sim: &mut Sim) {
    let foes = aim::lockable(&sim.enemies, sim.combat.lock);
    let view = sim.camera.direction();
    let flick = sim.camera.take_flick();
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

fn camera(sim: &Sim) -> CameraAsk {
    let locked = sim.combat.lock.and_then(|id| sim.enemies.get(id));
    CameraAsk {
        lock_on: locked.map(|e| e.center()),
        aiming: sim.player.guns.aiming,
        assist: sim.player.guns.target.map(|(_, point)| point),
        fighting: sim.combat.fighting,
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
    let vials = sim.player.vials + std::mem::take(&mut sim.combat.drunk);
    sim.player.vials = vials.max(u8::from(boss));
    sim.enemies.retry(&mut sim.physics);
}

/// From the pause menu: everything not yet won starts from the beginning.
pub fn restart(sim: &mut Sim) {
    sim.combat.clear();
    sim.player.vials += std::mem::take(&mut sim.combat.drunk);
    sim.combat.forget_shield();
    for encounter in Encounter::ALL {
        match sim.enemies.status(encounter) {
            Status::Defeated | Status::Absent => {}
            // The story lets them fly in again.
            _ if encounter == Encounter::Drones => sim.enemies.remove(encounter, &mut sim.physics),
            _ => sim.enemies.spawn(encounter, &mut sim.physics),
        }
    }
}
