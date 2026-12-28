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
use crate::player::State;
use crate::sim::Sim;

/// The statue stirs when Silver, armed, comes this close.
const GUARDIAN_WAKES: f32 = 16.0;
/// Beyond this `z` the weapons no longer wait: they come to her.
const RECALL_Z: f32 = -132.0;

/// Whoever crosses this line walks into the camp and may be seen from it.
const CAMP_LINE: f32 = -145.0;

/// The curtain at the entry of the arena hangs just before this `z`.
const ARENA_DOOR: f32 = slm_level::ARENA_ENTRY_Z - 0.3;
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
    taking_pistols: bool,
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
        self.vanguard(sim);
        self.weapons(sim);
        self.guardian(sim, dt);
        let taking = matches!(sim.player.state, State::TakePistols);
        if taking && !self.battles.taking_pistols {
            let altar = slm_level::PISTOL_ALTAR;
            let back = flat(sim.player.pos - altar).normalize_or(Vec3::Z);
            let side = Vec3::Y.cross(back);
            sim.camera.play_shot(crate::camera::Shot {
                eye: altar + side * 2.34 + back * 0.32 + Vec3::Y * 1.13,
                target: altar + back * 0.43 + Vec3::Y * 0.38,
                fov_y: 0.75,
                blend_in: 0.66,
                hold: 0.88,
                blend_out: 0.66,
            });
        }
        if self.battles.taking_pistols && !taking && sim.player.arms.pistols {
            self.show("card.pistols", "card.pistols.subtitle", 2.4);
        }
        self.battles.taking_pistols = taking;
        self.drones(sim);
        self.seals(sim);
        self.secrecy(sim);
        self.camp(sim, first, dt);
        self.forecourt(sim);
        self.warden(sim);
        self.soren(sim, dt);
    }

    fn seals(&self, sim: &mut Sim) {
        use slm_level::Seal;
        let won = |e| sim.enemies.status(e) == Status::Defeated;
        for (gate, open) in [
            (Seal::Vanguard, won(Encounter::Vanguard)),
            (Seal::Patrol, won(Encounter::Patrol)),
            (Seal::Sword, sim.player.arms.sword),
            (Seal::Guardian, won(Encounter::Guardian)),
            (Seal::Shield, won(Encounter::Shield)),
            (Seal::Pistols, sim.player.arms.pistols),
            (Seal::Airfield, won(Encounter::Drones)),
        ] {
            sim.level
                .set_seal(gate, !open, sim.player.pos, &mut sim.events);
        }
    }

    fn vanguard(&mut self, sim: &mut Sim) {
        let z = sim.player.pos.z;
        if z < 73. {
            sim.player.arms.fists = true;
        }
        for (patrol, start, end) in [
            (Encounter::Vanguard, 60., 27.),
            (Encounter::Patrol, 18., -13.),
        ] {
            if z <= start && z >= end && sim.enemies.of(patrol).any(|e| e.alive() && !e.alert) {
                sim.enemies.wake(patrol, &mut sim.events);
            }
        }
    }

    fn weapons(&mut self, sim: &mut Sim) {
        if sim.combat.acts.contains(PlayerActs::TAKE_WEAPONS) {
            self.voice.drop_rest(Cue::ShrineEcho);
            self.voice.cue(Cue::SwordTaken);
        }
        // Whoever walks past the altar is not left without a blade: it answers her.
        if !sim.player.arms.sword && sim.player.pos.z < RECALL_Z && sim.player.grounded() {
            sim.player.equip_sword();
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
                let near = sim
                    .enemies
                    .of(Encounter::Guardian)
                    .any(|e| flat(feet - e.pos).length() < GUARDIAN_WAKES);
                if ready && near {
                    sim.enemies.wake(Encounter::Guardian, &mut sim.events);
                    // Whatever she was hearing or thinking, now there is only the statue.
                    self.voice.cut(Cue::ShrineEcho);
                    self.voice.cut(Cue::SwordTaken);
                    self.voice.cue(Cue::GuardianWakes);
                }
            }
            Status::Defeated => {
                if sim.enemies.status(Encounter::Shield) == Status::Unaware
                    && flat(feet - slm_level::KNIGHT).length() < GUARDIAN_WAKES
                {
                    sim.enemies.wake(Encounter::Shield, &mut sim.events);
                    self.show("card.knight", "card.knight.subtitle", 2.5);
                }
                if sim.enemies.status(Encounter::Shield) != Status::Defeated {
                    return;
                }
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
        match sim.enemies.status(Encounter::Drones) {
            Status::Unaware | Status::Fighting
                if sim.player.arms.pistols
                    && (flat(sim.player.pos - slm_level::AIRFIELD).length() < 26.
                        || sim.enemies.status(Encounter::Drones) == Status::Fighting)
                    && sim
                        .enemies
                        .of(Encounter::Drones)
                        .any(|e| e.alive() && !e.alert) =>
            {
                sim.enemies.wake(Encounter::Drones, &mut sim.events);
                self.voice.cue(Cue::DronesArrive);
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

    /// The camp and the relief are separate encounters. A silent approach earns an ambush.
    /// The gate remains usable throughout, even if she runs straight past the riflemen.
    fn forecourt(&mut self, sim: &mut Sim) {
        use slm_level::forecourt::{ENTRY, EXIT};
        let feet = sim.player.pos;
        let status = sim.enemies.status(Encounter::Relief);
        // A player can shoot a sentry before reaching the drill.
        if status == Status::Fighting && sim.enemies.relief_waiting() {
            sim.enemies.open_relief(&mut sim.physics);
            sim.enemies.wake(Encounter::Relief, &mut sim.events);
        }
        if feet.z < EXIT {
            if matches!(status, Status::Fighting | Status::Unaware) {
                sim.enemies.skip(Encounter::Relief, &mut sim.physics);
                self.once(Moment::ReliefFalls);
            }
            return;
        }
        match status {
            Status::Absent
                if sim.enemies.status(Encounter::Guardian) == Status::Defeated
                    && sim.level.gate_opening() == 0.0 =>
            {
                // Stage the patrol off to either side, before Silver is through the tents.
                // Somebody who slipped past the riflemen can still meet the relief.
                let clear = sim.enemies.status(Encounter::Camp) == Status::Defeated;
                if feet.x.abs() < 15.0 && (feet.z < -164.0 || clear && feet.z < -155.0) {
                    sim.enemies.open_relief(&mut sim.physics);
                }
                return;
            }
            Status::Unaware | Status::Fighting => {
                if feet.z < ENTRY && status == Status::Unaware && self.battles.camp_alerted {
                    sim.enemies.wake(Encounter::Relief, &mut sim.events);
                }
                if (feet.z < ENTRY || status == Status::Fighting)
                    && self.once(Moment::ReliefArrives)
                {
                    self.voice.cue(Cue::ReliefArrives);
                }
                return;
            }
            Status::Defeated
                if self.voice.has_told(Cue::ReliefArrives) && self.once(Moment::ReliefFalls) =>
            {
                self.voice.cue(Cue::ReliefFalls);
            }
            _ => {}
        }
        if feet.x.abs() < 20.
            && feet.z < -166.0
            && sim.level.gate_opening() == 0.0
            && self.once(Moment::Gate)
        {
            self.voice.cue(Cue::GateSeen);
        }
    }

    /// The duel and the drones happen within earshot of the camp. The wind keeps its patrol out of
    /// them: joining in would spoil both fights and the choice of going in unseen.
    fn secrecy(&mut self, sim: &mut Sim) {
        let z = sim.player.pos.z;
        let busy = z >= CAMP_LINE || sim.player.pos.x < -34.;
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
