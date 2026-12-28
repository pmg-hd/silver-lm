//! The tower shield of the Warden once torn free by the beam or knocked loose by damage.

use glam::{Mat4, Quat, Vec3};
use slm_core::events::{Impact, Rub, Slider, Thing};
use slm_core::math::{flat, yaw_forward};
use slm_core::view::{Fx, PropKind, PropView};

use crate::physics::{Physics, group};

const GRAVITY: f32 = 18.0;
/// Half the thickness: how high it lies over the floor.
const REST: f32 = 0.12;
/// How quickly the floor stops it.
const GRIND: f32 = 3.2;
/// Its key among everything that rubs.
const KEY: u64 = 3;

/// Flies past Silver, turning over, and stays where it lands.
#[derive(Clone, Copy, Debug)]
pub struct TornShield {
    position: Vec3,
    velocity: Vec3,
    yaw: f32,
    /// Turned forwards; a quarter turn lies flat.
    tilt: f32,
    spin: f32,
    lying: bool,
}

impl TornShield {
    /// A beam pulls towards the hand. Other hits knock the shield aside where it was.
    pub fn torn(at: Vec3, hand: Vec3, yaw: f32) -> Self {
        let beside = yaw_forward(yaw - std::f32::consts::FRAC_PI_2) * 2.4;
        let to = flat(hand + beside - at);
        Self {
            position: at,
            velocity: to * 0.85 + Vec3::Y * 5.5,
            yaw,
            tilt: 0.0,
            spin: 7.0,
            lying: false,
        }
    }

    /// Returns how it hit the floor if it did.
    pub fn step(&mut self, physics: &Physics, dt: f32) -> Option<Impact> {
        if self.lying {
            self.grind(physics, dt);
            return None;
        }
        self.velocity.y -= GRAVITY * dt;
        self.tilt += self.spin * dt;
        let step = self.velocity * dt;
        let floor = physics.ray(
            self.position + Vec3::Y * 0.5,
            Vec3::NEG_Y,
            0.5 + REST - step.y.min(0.0),
            group::WALKABLE,
        );
        self.position += step;
        let floor = floor.filter(|_| self.velocity.y < 0.0);
        let hit = floor.map(|floor| Impact {
            pos: floor.point,
            thing: Thing::Shield,
            surface: physics.surface(floor.collider, floor.point),
            speed: -self.velocity.y,
        });
        if let Some(floor) = floor {
            self.position.y = floor.point.y + REST;
            if self.velocity.y < -5.0 {
                // One heavy bounce.
                self.velocity = Vec3::new(self.velocity.x * 0.35, 2.2, self.velocity.z * 0.35);
                self.spin *= 0.4;
            } else {
                self.tilt = std::f32::consts::FRAC_PI_2;
                self.velocity = flat(self.velocity);
                self.lying = true;
            }
        }
        hit
    }

    /// Slides on over the floor until friction stops it, or something in the way does.
    fn grind(&mut self, physics: &Physics, dt: f32) {
        let speed = self.velocity.length();
        if speed <= 0.0 {
            return;
        }
        let dir = self.velocity / speed;
        let step = speed * dt;
        let next = self.position + dir * step;
        let ahead = physics.ray(self.position + Vec3::Y * 0.2, dir, 1.0, group::WALKABLE);
        let floor = physics.ray(next + Vec3::Y * 0.5, Vec3::NEG_Y, 1.0, group::WALKABLE);
        let (None, Some(floor)) = (ahead, floor) else {
            self.velocity = Vec3::ZERO;
            return;
        };
        self.position = next.with_y(floor.point.y + REST);
        self.velocity = dir * (speed - GRIND * dt).max(0.0);
    }

    /// What it scrapes over while it slides.
    pub fn rub(&self, physics: &Physics) -> Option<Rub> {
        if !self.lying || self.velocity.length() < 0.15 {
            return None;
        }
        let floor = physics.ray(self.position, Vec3::NEG_Y, 0.5, group::WALKABLE)?;
        Some(Rub {
            key: KEY,
            what: Slider::Shield,
            surface: physics.surface(floor.collider, floor.point),
            pos: floor.point,
            velocity: self.velocity,
            slip: 1.0,
        })
    }

    pub fn view(&self) -> PropView {
        let turn = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.tilt);
        PropView {
            kind: PropKind::WardenShield,
            transform: Mat4::from_rotation_translation(turn, self.position),
            state: 1.0,
            fx: Fx::default(),
        }
    }
}
