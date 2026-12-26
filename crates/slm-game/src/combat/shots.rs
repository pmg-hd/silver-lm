//! Bullets: aether blue from Silver, unstable red from the Syndicate.

use glam::Vec3;
use rapier3d::prelude::ColliderHandle;
use slm_core::events::GameEvent;
use slm_core::view::{ActorId, ProjectileView};

use super::tuning as t;
use crate::physics::{Physics, group};

#[derive(Clone, Copy, Debug)]
pub struct Bullet {
    pub position: Vec3,
    pub velocity: Vec3,
    /// Fired at Silver.
    pub hostile: bool,
    /// Sent back by a parry.
    pub reflected: bool,
    pub damage: f32,
    /// Whoever fired it: a reflected bullet flies back there.
    pub owner: ActorId,
    /// Metres left to fly.
    pub range: f32,
    /// The enemy it is meant for, if any.
    pub target: Option<ActorId>,
}

impl Bullet {
    pub fn from_silver(muzzle: Vec3, dir: Vec3, target: Option<ActorId>) -> Self {
        Self {
            position: muzzle,
            velocity: dir * t::SHOT_SPEED,
            hostile: false,
            reflected: false,
            damage: t::SHOT_DAMAGE,
            owner: 0,
            range: t::SHOT_RANGE,
            target,
        }
    }

    pub fn from_enemy(owner: ActorId, muzzle: Vec3, dir: Vec3, damage: f32) -> Self {
        Self {
            position: muzzle,
            velocity: dir * t::BULLET_SPEED,
            hostile: true,
            reflected: false,
            damage,
            owner,
            range: t::SHOT_RANGE,
            target: None,
        }
    }

    /// Turns the bullet around towards `target`.
    pub fn reflect(&mut self, from: Vec3, target: Vec3) {
        self.position = from;
        self.velocity =
            (target - from).normalize_or(-self.velocity.normalize_or(Vec3::Z)) * t::REFLECTED_SPEED;
        self.hostile = false;
        self.reflected = true;
        self.damage = t::REFLECTED_DAMAGE;
        self.range = t::SHOT_RANGE;
        self.target = Some(self.owner);
    }

    /// A shot meant for one enemy passes those who do not know about the fight: a miss far behind
    /// the target must not give Silver away.
    pub fn spares(&self, id: ActorId, unaware: bool) -> bool {
        unaware && self.target.is_some_and(|target| target != id)
    }

    pub fn direction(&self) -> Vec3 {
        self.velocity.normalize_or(Vec3::NEG_Z)
    }

    /// Where it is after `dt` seconds if no body is in the way, and what stopped it.
    pub fn sweep(&self, physics: &Physics, dt: f32) -> (Vec3, End) {
        let length = (self.velocity.length() * dt).min(self.range);
        let dir = self.direction();
        if let Some(hit) = physics.ray(self.position, dir, length, group::OPAQUE) {
            let impact = GameEvent::BulletImpact {
                pos: hit.point,
                normal: hit.normal,
                surface: physics.surface(hit.collider, hit.point),
            };
            return (hit.point, End::Wall(impact, hit.collider));
        }
        let end = if length >= self.range {
            End::Spent
        } else {
            End::Open
        };
        (self.position + dir * length, end)
    }

    pub fn view(&self) -> ProjectileView {
        ProjectileView {
            position: self.position,
            direction: self.direction(),
            hostile: self.hostile,
        }
    }
}

/// How a step of a bullet ends.
#[derive(Clone, Copy, Debug)]
pub enum End {
    /// It flies on.
    Open,
    Spent,
    Wall(GameEvent, ColliderHandle),
}

/// Upright capsule used for hits, from `feet` up to `height`.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub feet: Vec3,
    pub height: f32,
    pub radius: f32,
}

impl Body {
    /// First point along the segment that touches the body, as a fraction of the segment.
    pub fn crossed(&self, from: Vec3, to: Vec3, margin: f32) -> Option<f32> {
        // Dense enough for the longest step of the fastest bullet.
        const SAMPLES: u32 = 8;
        let radius = self.radius + margin;
        (0..=SAMPLES).map(|i| i as f32 / SAMPLES as f32).find(|&k| {
            let p = from.lerp(to, k);
            let y = (p.y - self.feet.y)
                .clamp(self.radius, (self.height - self.radius).max(self.radius));
            p.distance_squared(self.feet + Vec3::Y * y) < radius * radius
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_bullets_do_not_skip_bodies() {
        let body = Body {
            feet: Vec3::new(0.0, 0.0, -10.0),
            height: 1.8,
            radius: 0.35,
        };
        let step = t::SHOT_SPEED * crate::STEP;
        for start in 0..40 {
            let mut p = Vec3::new(0.2, 1.2, -5.0 - start as f32 * 0.02);
            let mut hit = false;
            while p.z > -15.0 {
                let next = p + Vec3::NEG_Z * step;
                hit |= body.crossed(p, next, 0.0).is_some();
                p = next;
            }
            assert!(hit);
        }
        assert!(
            body.crossed(Vec3::new(1.0, 1.0, 0.0), Vec3::new(1.0, 1.0, -20.0), 0.1)
                .is_none()
        );
    }
}
