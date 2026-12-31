//! Hovering scout: strafes out of reach of the sword and fires one heavy, well announced bolt.

use glam::Vec3;
use slm_core::math::{damp_vec3, flat};

use super::Scene;
use super::body::{Act, Enemy, ground_under};
use super::trooper::Gun;
use crate::combat::tuning as t;
use crate::motor;
use crate::physics::group;

/// Speed of the entrance.
const ARRIVAL_SPEED: f32 = 13.0;
/// Beyond this it stays where it is instead of following her around the garden.
const LEASH: f32 = 45.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Drone {
    patience: f32,
    gun: Gun,
    side: f32,
    clock: f32,
    arrived: bool,
}

impl Default for Drone {
    fn default() -> Self {
        Self {
            patience: 1.6,
            gun: Gun::BOLT,
            side: 1.0,
            clock: 0.0,
            arrived: false,
        }
    }
}

impl Drone {
    pub fn contact_in(&self, time: f32) -> Option<f32> {
        self.gun.contact_in(time)
    }

    pub fn step(&mut self, me: &mut Enemy, scene: &mut Scene) {
        self.clock += scene.dt;
        let to = scene.prey.center - me.pos;
        if !self.arrived {
            let hover = me.home.route[me.home.route.len() - 1];
            let left = hover - me.pos;
            let speed = ARRIVAL_SPEED.min(1.5 + left.length() * 1.6);
            self.fly(me, scene, left.normalize_or_zero() * speed, 3.0);
            me.face(flat(to), 3.0, scene.dt);
            self.arrived = left.length() < 1.2 || self.clock > 6.0;
            return;
        }
        let aiming = matches!(me.act, Act::Aim { .. });
        self.hover(me, scene, if aiming { 0.35 } else { 1.0 });
        if let Act::Aim { fired } = me.act {
            let muzzle = me.pos + me.aim.unwrap_or(me.facing()) * 0.45;
            if self.gun.step(me, scene, muzzle, fired) {
                let [min, max] = t::DRONE_PATIENCE;
                self.patience = me.rng.range(min, max);
                self.side = if me.rng.unit() < 0.5 { -1.0 } else { 1.0 };
                me.aim = None;
                me.enter(Act::Free);
            }
            return;
        }
        me.face(flat(to), 5.0, scene.dt);
        self.patience -= scene.dt;
        let clear = to.length() < 22.0
            && scene
                .physics
                .clear(me.pos, scene.prey.center, group::OPAQUE);
        if self.patience <= 0.0 && clear && !scene.prey.out && scene.tokens.take(me.id) {
            self.gun.ready();
            me.aim = Some(to.normalize_or(me.facing()));
            me.enter(Act::Aim { fired: 0 });
        }
    }

    /// Slides sideways around her at its favourite distance, bobbing.
    fn hover(&mut self, me: &mut Enemy, scene: &Scene, pace: f32) {
        let away = flat(me.pos - scene.prey.feet);
        let distance = away.length();
        let out = away.normalize_or(-me.facing());
        let goal = if distance > LEASH {
            me.pos
        } else {
            let slide = out.cross(Vec3::Y) * self.side * 2.6;
            scene.prey.feet + out * t::DRONE_DISTANCE + slide
        };
        // Keep the patrol orbit in front of the high gallery. Otherwise a
        // drone can slide around the corner and hold the ring locked forever.
        let goal = if me.encounter == super::Encounter::Canopy {
            goal.with_x(goal.x.max(slm_level::canopy::GALLERY.x + 1.4))
        } else {
            goal
        };
        let ground = ground_under(scene.physics, me.pos).unwrap_or(scene.prey.feet.y);
        let bob = 0.25 * (self.clock * 1.9 + me.id as f32).sin();
        let height = ground.max(scene.prey.feet.y) + t::DRONE_HEIGHT + bob;
        let wish = (flat(goal - me.pos) + Vec3::Y * (height - me.pos.y)) * 1.5;
        let apart: Vec3 = scene
            .peers
            .iter()
            .filter(|(id, ..)| *id != me.id)
            .map(|(_, pos, _)| {
                let gap = me.pos - *pos;
                gap.normalize_or(Vec3::X) * (3.5 - gap.length()).max(0.0)
            })
            .sum();
        let velocity = (wish + apart).clamp_length_max(t::DRONE_SPEED * pace);
        self.fly(me, scene, velocity, 2.6);
    }

    fn fly(&self, me: &mut Enemy, scene: &Scene, velocity: Vec3, rate: f32) {
        me.vel = damp_vec3(me.vel, velocity, rate, scene.dt);
        let delta = me.vel * scene.dt;
        let out = motor::slide(
            scene.physics,
            me.stance(),
            me.pos,
            delta,
            false,
            group::OPAQUE,
        );
        me.pos = out.feet;
        me.vel = out.clip(me.vel);
    }
}
