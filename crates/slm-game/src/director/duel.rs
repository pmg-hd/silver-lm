//! Hints that belong to a fight or to the moment before it.

use glam::Vec3;
use slm_core::math::flat;
use slm_core::view::CombatStyle;
use slm_level::Lesson;

use super::{Director, Echo, Need, Topic, echo};
use crate::combat::{aim, incoming};
use crate::enemies::{Act, Encounter, Enemy, Status};
use crate::player::{FAct, State, f_act};
use crate::sim::Sim;

/// Keep unrelated lessons quiet during the wind-up, before any glyph appears.
pub(super) const WINDUP: f32 = 0.77;
/// Seconds of crouching close to an unaware enemy that count as knowing how to hide.
const SNEAK_LEARNT: f32 = 1.2;
const SNEAK_RANGE: f32 = 22.0;
/// Distance at which a soldier can be launched.
const LAUNCH_RANGE: f32 = 2.8;
/// Cosine of the angle from the centre of the picture beyond which nobody sees the opponent.
const OUT_OF_SIGHT: f32 = 0.5;

/// The statue or the Warden, whichever Silver is fighting.
pub fn opponent(sim: &Sim) -> Option<&Enemy> {
    [Encounter::Guardian, Encounter::Shield, Encounter::Warden]
        .into_iter()
        .filter(|e| sim.enemies.status(*e) == Status::Fighting)
        .find_map(|e| sim.enemies.of(e).find(|e| e.alive()))
}

/// Closest trooper who suspects nothing, and how far away.
fn unaware_near(sim: &Sim) -> Option<f32> {
    let feet = sim.player.pos;
    sim.enemies
        .of(Encounter::Camp)
        .filter(|e| e.unaware())
        .map(|e| flat(e.pos - feet).length())
        .min_by(f32::total_cmp)
}

impl Director {
    /// Crouching near a patrol for a moment: nobody has to explain grass to her.
    pub(super) fn sneaks(&mut self, sim: &Sim, dt: f32) -> bool {
        let low = matches!(sim.player.state, State::Crouch);
        if low && unaware_near(sim).is_some_and(|d| d < SNEAK_RANGE) {
            self.sneaked += dt;
        }
        self.sneaked > SNEAK_LEARNT
    }

    pub(super) fn fight(&self, sim: &Sim) -> Option<Need> {
        let open = |lesson: Lesson| !self.has_learnt(lesson);
        let feet = sim.player.pos;
        let altar = slm_level::layout().altar;
        if !sim.player.arms.sword && flat(altar - feet).length() < 4.2 {
            return open(Lesson::TakeWeapons)
                .then(|| Need::beside(Lesson::TakeWeapons).at(altar + Vec3::Y * 0.9));
        }
        if let Some(at) = sim.pistol_cache()
            && sim.player.arms.sword
            && flat(at - feet).length() < 2.1
            && !matches!(sim.player.state, crate::player::State::TakePistols)
        {
            return Some(Need::beside(Topic::TwinAltar).at(at + Vec3::Y * 0.65));
        }
        if let Some(foe) = opponent(sim) {
            return self.duel(sim, foe);
        }
        if sim.enemies.status(Encounter::Drones) == Status::Fighting {
            return open(Lesson::Pistols).then(|| Need::beside(Lesson::Pistols));
        }
        // The soldiers are the ones who do fly when launched.
        let camp = sim.enemies.status(Encounter::Camp);
        let mut soldiers = sim.enemies.of(Encounter::Camp);
        let close = |e: &Enemy| e.alive() && flat(e.pos - feet).length() < LAUNCH_RANGE;
        if camp == Status::Fighting && open(Lesson::Launcher) && soldiers.any(close) {
            return Some(Need::beside(Lesson::Launcher));
        }
        // Watching the camp from a distance is the moment to think of the grass.
        // Not while the drones are still to come, nor from the middle of the lake.
        let next = sim.enemies.status(Encounter::Drones) == Status::Defeated
            || sim.enemies.of(Encounter::Camp).any(|e| !e.distracted);
        let dry = sim.player.depth <= 0.0;
        // Listening to the last words of the drone fight in the ring isn't hesitation.
        let watching =
            feet.z < -141.0 && next && dry && unaware_near(sim).is_some_and(|d| d < SNEAK_RANGE);
        // Going somewhere is an answer as well, whatever the direction.
        let waits = sim.player.speed() < 1.0;
        (camp == Status::Unaware && watching && waits && open(Lesson::Stealth))
            .then(|| Need::beside(Lesson::Stealth))
    }

    /// Only advise a throw when the shared grapple button would actually grab somebody.
    pub(super) fn relief(&self, sim: &Sim) -> Option<Need> {
        if let Some((id, _)) = sim.enemies.next_contact().filter(|(_, t)| *t < WINDUP) {
            let foe = sim.enemies.get(id)?;
            return self.parry_hint(sim, foe, Topic::Counter);
        }
        if sim.player.style != CombatStyle::Pistols
            && !self.knows(Topic::Chain)
            && sim.enemies.alive(Encounter::Relief) >= 2
        {
            let target = sim
                .enemies
                .of(Encounter::Relief)
                .filter(|e| e.hostile() && !e.is_floored() && Some(e.id) != sim.player.flow.last())
                .find(|e| (2.6..6.6).contains(&flat(e.pos - sim.player.pos).length()));
            if let Some(target) = target {
                return Some(Need::beside(Topic::Chain).at(target.center()));
            }
        }
        if !self.knows(Topic::Throw) {
            let foes = aim::foes(&sim.enemies, sim.combat.lock);
            let marker = sim.player.grapple.marker.as_ref();
            if let FAct::Grab(_) = f_act(&sim.player, &foes, marker, sim.camera.direction()) {
                return Some(Need::beside(Topic::Throw));
            }
        }
        None
    }

    /// One introduction across the entire prologue. A miss still consumes it.
    fn parry_hint(&self, sim: &Sim, foe: &Enemy, topic: Topic) -> Option<Need> {
        let attack = incoming(sim, foe)?;
        let continuing = self.shown.iter().any(|s| s.topic == topic);
        if attack.unblockable
            || self.has_learnt(Lesson::Parry)
            || (!continuing && (self.parry_shown || attack.left < 0.18))
        {
            return None;
        }
        let hint = Need {
            at_once: true,
            ..Need::beside(topic)
        };
        Some(if topic == Topic::Counter || sim.enemies.unseen(foe.id) {
            hint
        } else {
            hint.at(foe.center() + Vec3::Y * 0.4)
        })
    }

    /// While a blow is coming, what answers it; between blows, what gets her further.
    fn duel(&self, sim: &Sim, foe: &Enemy) -> Option<Need> {
        let open = |lesson: Lesson| !self.has_learnt(lesson);
        if foe.contact_in().is_some_and(|t| t < WINDUP) {
            let unblockable = matches!(foe.act, Act::Swing(s) if s.unblockable);
            if unblockable {
                return (open(Lesson::Dodge) && !self.has_learnt(Lesson::Parry)).then(|| Need {
                    now: incoming(sim, foe).is_some(),
                    ..Need::beside(Lesson::Dodge)
                });
            }
            return self.parry_hint(sim, foe, Lesson::Parry.into());
        }
        if foe.kind == slm_core::view::ActorKind::Warden
            && foe.shield
            && !self.knows(Topic::TearShield)
        {
            return Some(Need::beside(Topic::TearShield).at(foe.center()));
        }
        if sim.player.style != CombatStyle::Pistols && open(Lesson::LightCombo) {
            return Some(Need::beside(Lesson::LightCombo));
        }
        if open(Lesson::Launcher) && foe.is_loose() {
            return Some(Need::beside(Lesson::Launcher));
        }
        // Only for whoever keeps losing sight of it.
        let toward = (foe.center() - sim.camera.direction().eye).normalize_or_zero();
        let lost = toward.dot(sim.camera.direction().forward) < OUT_OF_SIGHT;
        (lost && !self.knows(Topic::LockOn)).then(|| Need::beside(Topic::LockOn))
    }

    /// The parry is on her mind during the whole duel, not only while the blade falls: its clock
    /// runs next to that of whatever else would help, and its echo stays.
    pub(super) fn parry_in_mind(&self, sim: &Sim) -> Option<Need> {
        let foe = opponent(sim).filter(|_| !self.has_learnt(Lesson::Parry))?;
        Some(Need {
            now: false,
            ..Need::beside(Lesson::Parry).at(foe.center())
        })
    }

    /// The echo keeps to Silver's side and answers every blow in the instant it lands.
    pub(super) fn accompany(&self, sim: &Sim, echo: &mut Echo, wanted: bool, dt: f32) {
        let Some(foe) = opponent(sim).filter(|_| wanted) else {
            return echo.fade();
        };
        let spot = echo::beside(sim.player.pos, foe.pos);
        let yaw = slm_core::math::yaw_of(flat(foe.pos - spot));
        echo.stand_at(spot, yaw, dt);
        echo.strike_in(foe.blow_in().and_then(|(left, red)| (!red).then_some(left)));
    }
}
