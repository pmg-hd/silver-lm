//! Hints that belong to a fight or to the moment before it.

use glam::Vec3;
use slm_core::math::flat;
use slm_level::Lesson;

use super::{Director, Echo, Need, Topic, echo};
use crate::combat::tuning;
use crate::enemies::{Act, Encounter, Enemy, Status};
use crate::player::State;
use crate::sim::Sim;

/// The ring around a parry glyph starts to close this long before the blow.
pub(super) const RING: f32 = tuning::PARRY_LEAD + 0.35;
/// Seconds of crouching close to an unaware enemy that count as knowing how to hide.
const SNEAK_LEARNT: f32 = 1.2;
const SNEAK_RANGE: f32 = 22.0;
/// Distance at which a soldier can be launched.
const LAUNCH_RANGE: f32 = 2.8;
/// Cosine of the angle from the centre of the picture beyond which nobody sees the opponent.
const OUT_OF_SIGHT: f32 = 0.5;

/// The statue or the Warden, whichever Silver is fighting.
pub fn opponent(sim: &Sim) -> Option<&Enemy> {
    [Encounter::Guardian, Encounter::Warden]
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
        let watching = next && dry && unaware_near(sim).is_some_and(|d| d < SNEAK_RANGE);
        // Going somewhere is an answer as well, whatever the direction.
        let waits = sim.player.speed() < 1.0;
        (camp == Status::Unaware && watching && waits && open(Lesson::Stealth))
            .then(|| Need::beside(Lesson::Stealth))
    }

    /// While a blow is coming, what answers it; between blows, what gets her further.
    fn duel(&self, sim: &Sim, foe: &Enemy) -> Option<Need> {
        let open = |lesson: Lesson| !self.has_learnt(lesson);
        if let Some(left) = foe.contact_in().filter(|t| *t < RING) {
            let unblockable = matches!(foe.act, Act::Swing(s) if s.unblockable);
            let answer = if unblockable {
                Need::beside(Lesson::Dodge)
            } else {
                Need::beside(Lesson::Parry).at(foe.center() + Vec3::Y * 0.4)
            };
            return (!self.knows(answer.topic)).then_some(Need {
                ring: Some((1.0 - left / RING).clamp(0.0, 1.0)),
                ..answer
            });
        }
        if foe.shield && !self.knows(Topic::TearShield) {
            return Some(Need::beside(Topic::TearShield).at(foe.center()));
        }
        if open(Lesson::LightCombo) {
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
        echo.strike_in(foe.contact_in());
    }
}
