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
const RING: f32 = tuning::PARRY_LEAD + 0.35;
/// Seconds of crouching close to an unaware enemy that count as knowing how to hide.
const SNEAK_LEARNT: f32 = 1.2;
const SNEAK_RANGE: f32 = 22.0;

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
            return self.duel(foe);
        }
        if sim.enemies.status(Encounter::Drones) == Status::Fighting {
            return open(Lesson::Pistols).then(|| Need::beside(Lesson::Pistols));
        }
        // Watching the camp from a distance is the moment to think of the grass.
        let camp = sim.enemies.status(Encounter::Camp) == Status::Unaware;
        let watching = unaware_near(sim).is_some_and(|d| d < SNEAK_RANGE);
        (camp && watching && open(Lesson::Stealth)).then(|| Need {
            // Walking up to them is an answer as well.
            stalled: sim.player.speed() < 1.0,
            ..Need::beside(Lesson::Stealth)
        })
    }

    fn duel(&self, foe: &Enemy) -> Option<Need> {
        let open = |lesson: Lesson| !self.has_learnt(lesson);
        let coming = foe.contact_in().filter(|t| *t < RING);
        let ring = coming.map(|t| (1.0 - t / RING).clamp(0.0, 1.0));
        let unblockable = matches!(foe.act, Act::Swing(s) if s.unblockable);
        if unblockable && open(Lesson::Dodge) {
            return Some(Need {
                ring,
                now: coming.is_some(),
                ..Need::beside(Lesson::Dodge)
            });
        }
        if open(Lesson::Parry) {
            return Some(Need {
                ring,
                now: coming.is_some() && !unblockable,
                ..Need::beside(Lesson::Parry).at(foe.center() + Vec3::Y * 0.4)
            });
        }
        if foe.shield && !self.knows(Topic::TearShield) {
            return Some(Need::beside(Topic::TearShield).at(foe.center()));
        }
        [Lesson::LightCombo, Lesson::Launcher]
            .into_iter()
            .find(|l| open(*l))
            .map(Need::beside)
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
