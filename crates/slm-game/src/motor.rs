//! Kinematic capsule: collide and slide, plus a ground probe.
//!
//! The capsule used against the world floats above the feet by [`Stance::lift`]. Whatever fits
//! under it is a step: the ground probe simply raises the feet, so stairs, kerbs and terrain
//! seams never stop a character and no separate "step up" sweep is needed.

use glam::Vec3;
use rapier3d::prelude::{Ball, Capsule, ColliderHandle, Group};
use slm_core::math::flat;
use slm_level::metrics;

use crate::physics::{Hit, Physics};

/// Gap kept between the capsule and the world.
pub const SKIN: f32 = 0.02;
/// Radius of the ball that looks for ground. Smaller than the body so edges let go cleanly.
const FOOT_RADIUS: f32 = 0.22;
/// Steepest surface that counts as ground (about 48 degrees).
pub const WALKABLE_NORMAL_Y: f32 = 0.67;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    pub height: f32,
    pub radius: f32,
    /// Gap between the feet and the bottom of the capsule.
    pub lift: f32,
}

impl Stance {
    pub const STAND: Stance = Stance {
        height: metrics::PLAYER_HEIGHT,
        radius: metrics::PLAYER_RADIUS,
        lift: metrics::STEP_HEIGHT,
    };
    pub const LOW: Stance = Stance {
        height: metrics::PLAYER_LOW_HEIGHT,
        radius: metrics::PLAYER_RADIUS,
        lift: 0.31,
    };
    /// Compact body centred on the hips, for swimming under water.
    pub const SWIM: Stance = Stance {
        height: 1.25,
        radius: metrics::PLAYER_RADIUS,
        lift: 0.45,
    };

    pub fn capsule(self) -> Capsule {
        let half = (self.height - self.lift) * 0.5 - self.radius;
        Capsule::new_y(half.max(0.0), self.radius)
    }

    /// Offset from the feet to the centre of the capsule.
    pub fn center(self) -> Vec3 {
        Vec3::Y * (self.height + self.lift) * 0.5
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ground {
    /// Height of the surface under the centre of the body.
    pub height: f32,
    pub normal: Vec3,
    pub collider: ColliderHandle,
}

impl Ground {
    pub fn walkable(&self) -> bool {
        self.normal.y >= WALKABLE_NORMAL_Y
    }
}

#[derive(Clone, Debug, Default)]
pub struct Slide {
    pub feet: Vec3,
    /// Planes touched during the move, in order.
    pub hits: Vec<Hit>,
}

impl Slide {
    /// Removes from `velocity` whatever pushes into the surfaces that were hit.
    pub fn clip(&self, mut velocity: Vec3) -> Vec3 {
        for hit in &self.hits {
            let into = velocity.dot(hit.normal);
            if into < 0.0 {
                velocity -= hit.normal * into;
            }
        }
        velocity
    }

    pub fn wall(&self) -> Option<&Hit> {
        self.hits.iter().find(|h| h.normal.y.abs() < 0.35)
    }
}

/// Moves the feet by `delta`, sliding along obstacles. With `level` set, slanted obstacles act as
/// vertical walls so a walking character is neither lifted nor pushed into the floor.
pub fn slide(
    physics: &Physics,
    stance: Stance,
    feet: Vec3,
    delta: Vec3,
    level: bool,
    mask: Group,
) -> Slide {
    let shape = stance.capsule();
    let mut out = Slide {
        feet,
        hits: Vec::new(),
    };
    let mut remaining = delta;
    for _ in 0..5 {
        let length = remaining.length();
        if length < 1e-6 {
            break;
        }
        let dir = remaining / length;
        let center = out.feet + stance.center();
        let Some(mut hit) = physics.sweep(&shape, center, dir, length, SKIN, mask) else {
            out.feet += remaining;
            break;
        };
        out.feet += dir * hit.distance;
        remaining -= dir * hit.distance;
        if level && let Some(n) = flat(hit.normal).try_normalize() {
            hit.normal = n;
        }
        // Leaving the plane by a hair keeps the next sweep from starting inside the skin.
        remaining += hit.normal * (1e-4 - remaining.dot(hit.normal)).max(0.0);
        for earlier in &out.hits {
            if remaining.dot(earlier.normal) < -1e-6 {
                // Wedged between two planes: only the crease between them is free.
                let crease = earlier.normal.cross(hit.normal).normalize_or_zero();
                remaining = crease * remaining.dot(crease);
            }
        }
        out.hits.push(hit);
    }
    out
}

/// Pushes the body out of anything that moved into it.
pub fn unstick(physics: &Physics, stance: Stance, feet: Vec3, mask: Group) -> Vec3 {
    feet + physics.depenetrate(&stance.capsule(), feet + stance.center(), mask)
}

pub fn fits(physics: &Physics, stance: Stance, feet: Vec3, mask: Group) -> bool {
    !physics.overlaps(&stance.capsule(), feet + stance.center(), mask)
}

/// Looks for ground from `stance.lift` above the feet down to `down` below them.
pub fn probe(
    physics: &Physics,
    stance: Stance,
    feet: Vec3,
    down: f32,
    mask: Group,
) -> Option<Ground> {
    let ball = Ball::new(FOOT_RADIUS);
    let start = feet + Vec3::Y * (stance.lift + FOOT_RADIUS);
    let hit = physics.sweep(&ball, start, Vec3::NEG_Y, stance.lift + down, 0.0, mask)?;
    let mut normal = hit.normal;
    // On an edge the ball reports a slanted normal; the face next to the contact tells the truth.
    let outward = flat(hit.point - feet).normalize_or_zero();
    let above = hit.point + outward * 0.03 + Vec3::Y * 0.12;
    if let Some(face) = physics.ray(above, Vec3::NEG_Y, 0.3, mask)
        && face.normal.y > normal.y
    {
        normal = face.normal;
    }
    let offset = feet - hit.point;
    let slope = if normal.y > 0.3 {
        (normal.x * offset.x + normal.z * offset.z) / normal.y
    } else {
        0.0
    };
    let height = hit.point.y - slope.clamp(-0.3, 0.3);
    Some(Ground {
        height,
        normal,
        collider: hit.collider,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::group;

    #[test]
    fn walls_stop_and_let_slide() {
        let physics = Physics::new();
        let feet = Vec3::new(1.5, 0.0, 89.0);
        let out = slide(
            &physics,
            Stance::STAND,
            feet,
            Vec3::new(2.0, 0.0, -2.0),
            true,
            group::WALKABLE,
        );
        // Corridor wall at x = 2.6.
        assert!(
            (out.feet.x - (2.6 - metrics::PLAYER_RADIUS - SKIN)).abs() < 0.01,
            "{}",
            out.feet
        );
        assert!((out.feet.z - 87.0).abs() < 0.02, "{}", out.feet);
        assert!(
            out.clip(Vec3::new(5.0, 0.0, -5.0))
                .distance(Vec3::new(0.0, 0.0, -5.0))
                < 0.01
        );
    }

    #[test]
    fn long_moves_never_tunnel() {
        let physics = Physics::new();
        for i in 0..64 {
            let angle = i as f32 * 0.0982;
            let delta = Vec3::new(angle.sin(), 0.02, angle.cos()) * 60.0;
            let out = slide(
                &physics,
                Stance::STAND,
                Vec3::Z * slm_level::SANCTUM_Z,
                delta,
                false,
                group::WALKABLE,
            );
            let radius = flat(out.feet - Vec3::Z * slm_level::SANCTUM_Z).length();
            let through_door = out.feet.z < 92.0;
            assert!(
                radius < 9.1 || through_door,
                "left the sanctum at {}",
                out.feet
            );
        }
    }

    #[test]
    fn probe_keeps_level_on_edges_and_climbs_steps() {
        let physics = Physics::new();
        let probe = |feet| probe(&physics, Stance::STAND, feet, 0.4, group::WALKABLE);
        // Vista terrace ends at z = -34.
        let edge = probe(Vec3::new(0.0, 0.0, -34.15)).unwrap();
        assert!(edge.height.abs() < 0.01 && edge.normal.y > 0.99, "{edge:?}");
        assert!(probe(Vec3::new(0.0, 0.0, -34.3)).is_none());
        // Dais of the pod, 35 cm high.
        let step = probe(Vec3::new(0.0, 0.0, 101.1)).unwrap();
        assert!((step.height - 0.35).abs() < 0.01, "{step:?}");
    }
}
