//! Fights and the scene they lead to: guardian, drones, camp, Warden and Soren Halberg.
//!
//! Who is awake and which way is open follows from the state of the enemies in every step.

use glam::Vec3;
use slm_core::events::{GameEvent, PropSound, SurfaceKind};
use slm_core::math::{approach, damp_angle, flat, yaw_of};
use slm_core::ui_model::Speaker;
use slm_core::view::{ActorKind, Motion};
use slm_level::DynamicId;

use super::script::Cue;
use super::{Moment, Story};
use crate::combat::PlayerActs;
use crate::enemies::{Encounter, Soren, Status};
use crate::player::{Arms, State};
use crate::sim::Sim;

/// The statue stirs when Silver, armed, comes this close.
const GUARDIAN_WAKES: f32 = 16.0;
/// Beyond this `z` the weapons no longer wait: they come to her.
const RECALL_Z: f32 = -132.0;
/// Rest between the guardian and the drones.
const DRONES_AFTER: f32 = 2.4;
/// Whoever crosses this line walks into the camp and may be seen from it.
const CAMP_LINE: f32 = -145.0;
/// Where the drones look for her.
const DRONES_Z: std::ops::Range<f32> = -160.0..-118.0;
/// Northern edge of the duel ring.
const RING_EDGE: f32 = -141.0;
/// The curtain at the entry of the arena hangs just before this `z`.
const ARENA_DOOR: f32 = -195.1;
/// Radius of the red aether around Soren.
const SHIELD: f32 = 1.35;
/// Shots or seconds at the exit after which Soren gets to the point.
const PATIENCE_SHOTS: u32 = 14;
const PATIENCE_EXIT: f32 = 2.0;
/// Where he comes from and goes back to, behind his place at the rail.
const WINGS: f32 = 2.9;
const STROLL: f32 = 1.35;

/// Things to remember between steps of a fight.
#[derive(Default)]
pub(super) struct Battles {
    /// Seconds since the guardian fell.
    since_guardian: f32,
    camp_alerted: bool,
    camp_suspects: bool,
    camp_searches: bool,
    scene: Scene,
}

/// Soren's scene.
#[derive(Default)]
enum Scene {
    #[default]
    Waiting,
    Entering,
    Talking {
        shots: u32,
        at_exit: f32,
    },
    Leaving,
    Over,
}

impl Story {
    pub(super) fn battles(&mut self, sim: &mut Sim, first: usize, dt: f32) {
        self.weapons(sim);
        self.guardian(sim, dt);
        self.drones(sim);
        self.secrecy(sim);
        self.camp(sim, first, dt);
        self.warden(sim);
        self.soren(sim, dt);
    }

    fn weapons(&mut self, sim: &mut Sim) {
        if sim.combat.acts.contains(PlayerActs::TAKE_WEAPONS) {
            self.voice.drop_rest(Cue::ShrineEcho);
            self.voice.cue(Cue::SwordTaken);
        }
        // Whoever walks past the altar is not left without a blade: it answers her.
        if !sim.player.arms.sword && sim.player.pos.z < RECALL_Z && sim.player.grounded() {
            sim.player.arms = Arms::all();
            sim.level.sword_in_altar = false;
            for pos in [slm_level::layout().altar, sim.player.center()] {
                sim.events.push(GameEvent::Prop {
                    pos,
                    sound: PropSound::AltarRelease,
                });
            }
            self.voice.cue(Cue::SwordTaken);
        }
    }

    fn guardian(&mut self, sim: &mut Sim, dt: f32) {
        let feet = sim.player.pos;
        match sim.enemies.status(Encounter::Guardian) {
            Status::Unaware => {
                let ready = sim.player.arms.sword && !matches!(sim.player.state, State::TakeSword);
                let near = flat(feet - slm_level::layout().guardian).length() < GUARDIAN_WAKES;
                if ready && near {
                    sim.enemies.wake(Encounter::Guardian, &mut sim.events);
                    // Whatever she was hearing or thinking, now there is only the statue.
                    self.voice.cut(Cue::ShrineEcho);
                    self.voice.cut(Cue::SwordTaken);
                    self.voice.cue(Cue::GuardianWakes);
                }
            }
            Status::Defeated => {
                self.battles.since_guardian += dt;
                if self.once(Moment::GuardianFalls) {
                    self.battles.since_guardian = 0.0;
                    self.voice.cue(Cue::GuardianFalls);
                }
            }
            _ => {}
        }
    }

    fn drones(&mut self, sim: &mut Sim) {
        let z = sim.player.pos.z;
        match sim.enemies.status(Encounter::Drones) {
            // In the very step in which the last one dies nobody has counted it yet: bodies still
            // lying around mean that they have already been here.
            Status::Absent if sim.enemies.of(Encounter::Drones).next().is_none() => {
                let guardian = sim.enemies.status(Encounter::Guardian) == Status::Defeated;
                let camp = sim.enemies.status(Encounter::Camp) == Status::Fighting;
                let rested = self.battles.since_guardian > DRONES_AFTER || z < CAMP_LINE;
                if guardian && !camp && rested && DRONES_Z.contains(&z) {
                    sim.enemies.spawn(Encounter::Drones, &mut sim.physics);
                    self.voice.cue(Cue::DronesArrive);
                }
            }
            Status::Defeated if self.once(Moment::DronesFall) => {
                self.voice.cue(Cue::DronesFall);
            }
            _ => {}
        }
    }

    fn camp(&mut self, sim: &mut Sim, first: usize, dt: f32) {
        let feet = sim.player.pos;
        let layout = slm_level::layout();
        let status = sim.enemies.status(Encounter::Camp);
        let near = flat(feet - layout.drill).length();
        match status {
            Status::Unaware => {
                let quiet = sim.enemies.status(Encounter::Drones) != Status::Fighting;
                if quiet && near < 25.0 && feet.z < -141.0 {
                    self.voice.cue(Cue::CampSeen);
                }
            }
            Status::Fighting => self.battles.camp_alerted = true,
            Status::Defeated if self.once(Moment::CampFalls) => {
                self.voice.cue(match self.battles.camp_alerted {
                    true => Cue::CampClear,
                    false => Cue::CampSilent,
                });
            }
            _ => {}
        }
        let spin = if status == Status::Defeated { 0.0 } else { 1.0 };
        sim.level.drill = approach(sim.level.drill, spin, dt / 3.5);

        // What the soldiers say. Edges, not states: nobody repeats himself while it lasts.
        let camp = || sim.enemies.of(Encounter::Camp).filter(|e| e.alive());
        let suspects = camp().any(|e| !e.alert && e.awareness > 0.35);
        let searches = camp().any(|e| e.searching);
        if suspects && !self.battles.camp_suspects && status == Status::Unaware {
            self.voice.cue(Cue::TrooperSuspicious);
        }
        if searches && !self.battles.camp_searches && self.battles.camp_alerted {
            self.voice.cue(Cue::TrooperLost);
        }
        self.battles.camp_suspects = suspects;
        self.battles.camp_searches = searches;
        for event in &sim.events[first..] {
            match *event {
                GameEvent::EnemyAlert { pos } if camp().any(|e| e.pos.distance(pos) < 3.0) => {
                    self.voice.cue(Cue::TrooperAlert);
                }
                GameEvent::EnemyDeath {
                    kind: ActorKind::Trooper,
                    ..
                } if status == Status::Fighting => {
                    self.voice.cue(Cue::TrooperDown);
                }
                _ => {}
            }
        }
    }

    /// The duel and the drones happen within earshot of the camp. The wind keeps its patrol out of
    /// them: joining in would spoil both fights and the choice of going in unseen.
    fn secrecy(&mut self, sim: &mut Sim) {
        let z = sim.player.pos.z;
        let guardian = sim.enemies.status(Encounter::Guardian);
        let busy = match sim.enemies.status(Encounter::Drones) {
            Status::Fighting => true,
            // Afterwards she may catch her breath in the ring before choosing how to go in.
            Status::Defeated => z >= RING_EDGE,
            // The drones are still to come, wherever in the garden she waits for them.
            _ => {
                let due = matches!(guardian, Status::Fighting | Status::Defeated);
                z >= CAMP_LINE || due && z > DRONES_Z.start
            }
        };
        for i in 0..slm_level::layout().troopers.len() as u32 {
            let Some(trooper) = sim.enemies.get_mut(Encounter::Camp.first_id() + i) else {
                continue;
            };
            trooper.distracted = busy && !trooper.alert;
            if trooper.distracted {
                trooper.searching = false;
                if z >= CAMP_LINE {
                    trooper.awareness = 0.0;
                }
            }
        }
    }

    /// The arena closes only around a fight, and only with her inside.
    fn warden(&mut self, sim: &mut Sim) {
        let layout = slm_level::layout();
        let feet = sim.player.pos;
        let inside = feet.z < -197.6
            && flat(feet - layout.arena_center).length() < layout.arena_radius - 0.5;
        let mut status = sim.enemies.status(Encounter::Warden);
        if status == Status::Unaware && inside && feet.z < -199.0 {
            sim.enemies.wake(Encounter::Warden, &mut sim.events);
            self.voice.cue(Cue::WardenWakes);
            status = Status::Fighting;
        }
        // Closed, it stays closed while both are on this side of it, however close to it she backs.
        // It never separates them: a Warden left in the hall would lock her in.
        let up = sim.level.barrier_is_up(DynamicId::ArenaEntry);
        let both = |line: f32| {
            let warden = sim.enemies.of(Encounter::Warden).all(|e| e.pos.z < line);
            feet.z < line && warden
        };
        let closed = status == Status::Fighting
            && match up {
                // While she is being put back on her feet nobody is anywhere.
                true => both(ARENA_DOOR) || sim.rescue.active(),
                false => inside && both(ARENA_DOOR - 1.5),
            };
        sim.level
            .set_barrier(DynamicId::ArenaEntry, closed, &mut sim.events);
        let phase = sim.enemies.of(Encounter::Warden).map(|e| e.phase).max();
        if status == Status::Fighting {
            if phase == Some(2) {
                self.voice.cue(Cue::WardenShieldTorn);
            }
            if phase == Some(3) {
                self.voice.cue(Cue::WardenDesperate);
            }
        }
        if status == Status::Defeated && self.once(Moment::WardenFalls) {
            self.voice.cue(Cue::WardenFalls);
        }
    }

    // --- Soren --------------------------------------------------------------------------------

    fn soren(&mut self, sim: &mut Sim, dt: f32) {
        let feet = sim.player.pos;
        let head = feet + Vec3::Y * 1.5;
        let place = slm_level::layout().soren;
        match &mut self.battles.scene {
            Scene::Waiting => {
                let won = sim.enemies.status(Encounter::Warden) == Status::Defeated;
                let rested = self.voice.has_told(Cue::WardenFalls);
                if won && rested && feet.z < -196.0 && sim.level.escape_time().is_none() {
                    let mut soren = Soren::new(place + Vec3::NEG_Z * WINGS, std::f32::consts::PI);
                    soren.dissolve = 1.0;
                    sim.soren = Some(soren);
                    self.battles.scene = Scene::Entering;
                }
            }
            Scene::Entering => {
                let soren = sim.soren.as_mut().expect("he is on stage");
                soren.dissolve = approach(soren.dissolve, 0.0, dt / 0.6);
                soren.look_at = Some(head);
                soren.velocity = Vec3::Z * STROLL;
                soren.play(Motion::Ground);
                if soren.position.z >= place.z {
                    soren.position = place;
                    soren.velocity = Vec3::ZERO;
                    self.voice.cue(Cue::Soren);
                    self.battles.scene = Scene::Talking {
                        shots: 0,
                        at_exit: 0.0,
                    };
                }
            }
            Scene::Talking { shots, at_exit } => {
                let struck = deflect(sim);
                *shots += struck;
                *at_exit = if feet.z < -225.5 { *at_exit + dt } else { 0.0 };
                if struck > 0 {
                    self.voice.interject(Cue::SorenStruck);
                }
                // Somebody who wants to leave is not made to listen.
                if *shots > PATIENCE_SHOTS || *at_exit > PATIENCE_EXIT {
                    self.voice.hurry(Cue::Soren);
                }
                let soren = sim.soren.as_mut().expect("he is on stage");
                let speaking = self.voice.speaker() == Some(Speaker::Soren);
                soren.play(Motion::Talk);
                soren.look_at = Some(head);
                soren.yaw = damp_angle(soren.yaw, yaw_of(flat(feet - place)), 3.0, dt);
                let t = self.clock;
                let speech = (0.45 + 0.35 * (t * 17.0).sin() * (t * 7.3).sin()).max(0.0);
                soren.mouth_open = if speaking { speech } else { 0.0 };
                if self.voice.has_told(Cue::Soren) {
                    self.voice.cue(Cue::Charges);
                    self.battles.scene = Scene::Leaving;
                    self.arm_charges(sim);
                }
            }
            Scene::Leaving => {
                deflect(sim);
                let soren = sim.soren.as_mut().expect("he is on stage");
                let talking = self.voice.pending(Cue::Charges);
                soren.mouth_open = 0.0;
                if talking {
                    return;
                }
                soren.look_at = None;
                soren.yaw = damp_angle(soren.yaw, 0.0, 6.0, dt);
                soren.play(Motion::Ground);
                soren.velocity = Vec3::NEG_Z * STROLL;
                let left = place.z - soren.position.z;
                soren.dissolve = approach(soren.dissolve, if left > 1.4 { 1.0 } else { 0.0 }, dt);
                if left > WINGS {
                    sim.soren = None;
                    self.battles.scene = Scene::Over;
                }
            }
            Scene::Over => {}
        }
    }

    /// 0..1 cinematic bars: only while somebody has the floor and nobody is fighting.
    pub(super) fn staging(&self) -> f32 {
        match self.battles.scene {
            Scene::Talking { .. } => 0.6,
            _ => 0.0,
        }
    }

    pub(super) fn skip_soren(&mut self) {
        self.battles.scene = Scene::Over;
    }
}

/// Shots at Soren glance off his shield, red and harmless. Returns how many did.
fn deflect(sim: &mut Sim) -> u32 {
    let Some(soren) = &sim.soren else {
        return 0;
    };
    let center = soren.position + Vec3::Y * 1.15;
    let mut struck = 0;
    for bullet in sim.combat.bullets.iter_mut().filter(|b| !b.hostile) {
        let away = bullet.position - center;
        let closing = bullet.velocity.dot(away) < 0.0;
        // Fast shots cover almost a metre per step: look where this one is about to be.
        let next = away + bullet.velocity * crate::STEP;
        if !closing || away.length().min(next.length()) > SHIELD {
            continue;
        }
        let normal = away.normalize_or(Vec3::Z);
        let speed = bullet.velocity.length();
        let bounce = bullet.velocity - 2.0 * bullet.velocity.dot(normal) * normal;
        let up = Vec3::new(bounce.x, bounce.y.abs() + speed * 0.7, bounce.z);
        bullet.position = center + normal * SHIELD;
        bullet.velocity = up.normalize_or(Vec3::Y) * speed * 0.5;
        bullet.hostile = true;
        bullet.damage = 0.0;
        sim.events.push(GameEvent::BulletImpact {
            pos: bullet.position,
            normal,
            surface: SurfaceKind::Crystal,
        });
        struck += 1;
    }
    struck
}
