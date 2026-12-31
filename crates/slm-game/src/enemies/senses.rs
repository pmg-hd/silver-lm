//! Sight, hearing and the awareness meter of enemies that do not know Silver is there.

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::math::{approach, flat, smoothstep};
use slm_core::view::ActorKind;

use super::Scene;
use super::body::Enemy;
use crate::combat::tuning as t;
use crate::physics::{Physics, group};

/// Something that can be heard.
#[derive(Clone, Copy, Debug)]
pub struct Noise {
    pub position: Vec3,
    /// Metres at which it is just noticed.
    pub reach: f32,
}

impl Noise {
    /// What enemies hear of the things that happen in the game.
    pub fn of(event: &GameEvent) -> Option<Noise> {
        let (position, reach) = match *event {
            // Running is heard, walking hardly, crouching not at all.
            GameEvent::Footstep { pos, intensity, .. } => (pos, 13.0 * (intensity - 0.35).max(0.0)),
            GameEvent::Land { pos, impact, .. } => (pos, 16.0 * (impact - 0.08).max(0.0)),
            GameEvent::GrassRustle { pos, intensity } => (pos, 9.0 * (intensity - 0.3).max(0.0)),
            GameEvent::Impact { hit, noise } => (hit.pos, noise),
            GameEvent::SlideStart { pos } => (pos, 6.0),
            GameEvent::SwordHit { pos, .. } => (pos, 12.0),
            GameEvent::MeleeHit { pos, .. } => (pos, 9.0),
            GameEvent::CrateBreak { pos } => (pos, 16.0),
            GameEvent::PistolShot { muzzle, .. } => (muzzle, 34.0),
            GameEvent::GrappleAttach { pos } => (pos, 7.0),
            _ => return None,
        };
        (reach > 0.5).then_some(Noise { position, reach })
    }
}

impl Enemy {
    /// How well it sees `Silver`, 0..1 of a plain view at arm's length. Uses real sight lines, so
    /// anything solid hides her.
    pub fn sight(&self, scene: &Scene) -> f32 {
        let prey = &scene.prey;
        let eyes = self.eyes();
        let to = prey.center - eyes;
        let distance = to.length();
        let range = if self.distracted {
            t::DISTRACTED_SIGHT
        } else {
            t::SIGHT_RANGE
        };
        if prey.out || distance > range {
            return 0.0;
        }
        let angle = flat(to).angle_between(self.facing());
        let corner = distance < t::PERIPHERAL_RANGE && angle < t::PERIPHERAL_HALF_ANGLE;
        if angle > t::SIGHT_HALF_ANGLE && !corner {
            return 0.0;
        }
        if prey.cover > 0.4 && distance > t::GRASS_SIGHT {
            return 0.0;
        }
        let exposed = [prey.head, prey.center]
            .iter()
            .filter(|p| scene.physics.clear(eyes, **p, group::OPAQUE))
            .count() as f32
            * 0.5;
        let posture = if prey.low { t::CROUCH_VISIBILITY } else { 1.0 };
        let focus = if angle > t::SIGHT_HALF_ANGLE {
            0.35
        } else {
            1.0
        };
        let near = 1.0 - smoothstep(4.0, t::SIGHT_RANGE, distance);
        let seconds = t::SEEN_FAR + (t::SEEN_NEAR - t::SEEN_FAR) * near;
        exposed * posture * focus * t::SEEN_NEAR / seconds
    }

    /// Clear line from its eyes to any part of her.
    pub(super) fn sees(&self, scene: &Scene) -> bool {
        self.sees_body(
            scene.physics,
            scene.prey.head,
            scene.prey.center,
            scene.prey.cover,
        )
    }

    pub(crate) fn sees_body(
        &self,
        physics: &Physics,
        head: Vec3,
        center: Vec3,
        cover: f32,
    ) -> bool {
        let eyes = self.eyes();
        (cover < 0.4 || eyes.distance(center) < t::GRASS_SIGHT)
            && [head, center]
                .into_iter()
                .any(|p| physics.clear(eyes, p, group::OPAQUE))
    }

    pub(super) fn sense(&mut self, scene: &mut Scene) {
        let dt = scene.dt;
        self.clue_age += dt;
        if self.alert {
            let scripted = self.encounter == super::Encounter::Arena
                || matches!(self.kind, ActorKind::Guardian | ActorKind::Warden)
                || (self.kind == ActorKind::Drone && !self.sentry);
            if scripted
                || (!scene.prey.out
                    && self.pos.distance(scene.prey.center) < t::SIGHT_RANGE * 1.25
                    && self.sees(scene))
            {
                self.clue = scene.prey.center;
                self.clue_age = 0.0;
            } else if self.clue_age > t::LOSE_TIME {
                // Lost her: back to looking around.
                self.alert = false;
                self.awareness = 0.7;
                self.clue_age = 0.0;
            }
            return;
        }
        let seen = self.sight(scene);
        if seen > 0.0 {
            self.awareness += seen * dt / t::SEEN_NEAR;
            self.clue = scene.prey.center;
            self.clue_age = 0.0;
        }
        for noise in scene.noises {
            let distance = self.pos.distance(noise.position);
            if self.distracted || distance > noise.reach || scene.prey.out {
                continue;
            }
            // A noise alone makes it look, it takes a gunshot to be sure.
            let loud = 1.0 - distance / noise.reach;
            let certain = noise.reach > 30.0;
            let limit = if certain { 1.0 } else { t::SUSPICION + 0.25 };
            let gain = if certain { 0.8 } else { 0.10 + 0.3 * loud };
            if self.awareness < limit {
                self.awareness = (self.awareness + gain).min(limit);
            }
            self.clue = noise.position + Vec3::Y;
            self.clue_age = 0.0;
        }
        if self.awareness >= 1.0 {
            self.alarm(scene.events);
        } else if self.clue_age > t::FORGET_DELAY {
            self.awareness = approach(self.awareness, 0.0, t::FORGET * dt);
        }
    }

    /// Somebody shouted where she is. Statues have no ears.
    pub(super) fn hear_call(&mut self, clue: Vec3, events: &mut Vec<GameEvent>) {
        if matches!(self.kind, ActorKind::Trooper | ActorKind::Drone) && self.alive() && !self.alert
        {
            self.alarm(events);
            self.clue = clue;
            self.clue_age = 0.0;
        }
    }

    /// Due shout, if it survived long enough to give it.
    pub(super) fn take_call(&mut self) -> Option<Vec3> {
        let left = self.call.as_mut()?;
        *left -= crate::STEP;
        if *left > 0.0 || !self.alive() {
            return None;
        }
        self.call = None;
        Some(self.clue)
    }

    /// A comrade fell at `body`.
    pub(super) fn witness(&mut self, body: Vec3, physics: &Physics) -> bool {
        let eyes = self.eyes();
        let to = body - eyes;
        let looking = flat(to).angle_between(self.facing()) < t::SIGHT_HALF_ANGLE;
        if matches!(self.kind, ActorKind::Trooper | ActorKind::Drone)
            && !self.distracted
            && self.alive()
            && !self.alert
            && looking
            && to.length() < t::SIGHT_RANGE * 0.7
            && physics.clear(eyes, body, group::OPAQUE)
        {
            self.awareness = self.awareness.max(0.8);
            self.clue = body;
            self.clue_age = 0.0;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slm_core::events::SurfaceKind;

    #[test]
    fn crouched_steps_are_silent() {
        let step = |intensity| {
            Noise::of(&GameEvent::Footstep {
                pos: Vec3::ZERO,
                surface: SurfaceKind::Grass,
                intensity,
            })
        };
        // See `Player::stride_step`: running, then sneaking.
        assert!(step(0.2 + 0.095 * 5.4).is_some_and(|n| n.reach > 4.0));
        assert!(step((0.2 + 0.095 * 2.6) * 0.35).is_none());
    }
}
