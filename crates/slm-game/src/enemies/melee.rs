//! Swings with an honest glint, and the guardian that lives by them.

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::math::{flat, yaw_forward};

use super::body::{Act, Enemy};
use super::{Blow, Scene};
use crate::combat::tuning::{self as t, Swing};

/// It stops following her this long before contact: that is when a side step pays.
const COMMIT: f32 = 0.16;
/// The lunge happens at the end of the wind-up.
const LUNGE_TIME: f32 = 0.38;

impl Enemy {
    pub(super) fn begin(&mut self, swing: Swing) {
        self.aim = None;
        self.low = false;
        self.enter(Act::Swing(swing));
    }

    /// Runs a melee attack. True in the step in which the recovery ends.
    pub(super) fn swing(&mut self, scene: &mut Scene, swing: &Swing) -> bool {
        self.swing_with(scene, swing, 5.5)
    }

    /// The same, turning after her at most `turn` radians per second.
    pub(super) fn swing_with(&mut self, scene: &mut Scene, swing: &Swing, turn: f32) -> bool {
        let dt = scene.dt;
        let now = self.time;
        let passed = |moment: f32| now >= moment && now - dt < moment;
        if passed(swing.contact - swing.warning) {
            let blade = self.pos
                + Vec3::Y * self.stance().height * 0.82
                + yaw_forward(self.yaw - 0.7) * (self.stance().radius + 0.35);
            scene.events.push(GameEvent::EnemyTelegraph {
                pos: blade,
                unblockable: swing.unblockable,
            });
        }
        let to = flat(scene.prey.feet - self.pos);
        let left = swing.contact - self.time;
        if left > COMMIT {
            self.turn(to, 7.0, turn, dt);
        }
        let lunging = left > 0.02 && left < LUNGE_TIME;
        let target = if lunging {
            // Ends with her well inside its reach.
            let gap = (to.length() - swing.reach * 0.6).max(0.0);
            let speed = (gap / left).min(swing.lunge / LUNGE_TIME);
            self.facing() * speed
        } else {
            Vec3::ZERO
        };
        if lunging {
            self.vel = target;
        }
        self.steer(scene, target);
        if passed(swing.contact) {
            scene.blows.push(Blow {
                owner: self.id,
                from: self.pos,
                dir: self.facing(),
                height: self.stance().height,
                swing: *swing,
            });
        }
        self.time >= swing.contact + swing.recovery
    }

    /// How far from where it stands now its blow will still land, with the rest of the lunge.
    pub fn blow_range(&self) -> Option<f32> {
        let Act::Swing(swing) = self.act else {
            return None;
        };
        let run = (swing.contact - self.time).clamp(0.0, LUNGE_TIME);
        Some(swing.reach + 0.85 * swing.lunge * run / LUNGE_TIME)
    }

    /// Keeps its distance and circles while it waits for its turn.
    pub(super) fn circle(&mut self, scene: &mut Scene, near: f32, far: f32, speed: f32, side: f32) {
        let to = flat(scene.prey.feet - self.pos);
        let distance = to.length();
        let dir = to.normalize_or(self.facing());
        self.face(to, 5.0, scene.dt);
        if distance > far + 4.0 {
            return self.go(scene, scene.prey.feet, speed * 1.8);
        }
        let around = Vec3::Y.cross(dir) * side;
        let radial = if distance > far {
            1.0
        } else if distance < near {
            -0.7
        } else {
            0.0
        };
        let wish = (dir * radial + around * 0.45).normalize_or_zero() * speed;
        self.steer(scene, wish);
    }
}

/// Slow, honest swordsman of stone.
#[derive(Clone, Copy, Debug)]
pub(super) struct Guardian {
    /// Seconds until it attacks again.
    patience: f32,
    swings: u32,
    /// Has shown the leaping slam.
    leapt: bool,
    side: f32,
}

impl Default for Guardian {
    fn default() -> Self {
        Self {
            patience: 0.8,
            swings: 0,
            leapt: false,
            side: 1.0,
        }
    }
}

impl Guardian {
    pub fn step(&mut self, me: &mut Enemy, scene: &mut Scene) {
        if let Act::Swing(swing) = me.act {
            if me.swing(scene, &swing) {
                let [min, max] = t::GUARDIAN_PATIENCE;
                self.patience = me.rng.range(min, max);
                if me.encounter == super::Encounter::Canopy && me.health < me.max_health() * 0.5 {
                    self.patience *= 0.78;
                }
                self.side = if me.rng.unit() < 0.5 { -1.0 } else { 1.0 };
                me.enter(Act::Free);
            }
            return;
        }
        me.circle(scene, 2.7, 3.7, t::GUARDIAN_WALK, self.side);
        self.patience -= scene.dt;
        let distance = flat(scene.prey.feet - me.pos).length();
        let swing = self.choose(me, distance);
        let in_reach = distance < swing.reach * 0.6 + swing.lunge * 0.9 + 0.3;
        if self.patience <= 0.0 && in_reach && !scene.prey.out && scene.tokens.take(me.id) {
            self.swings += 1;
            self.leapt |= swing.unblockable;
            me.begin(swing);
        }
    }

    /// The first blows are always the slow one, so that it can be read; then it varies.
    fn choose(&self, me: &Enemy, distance: f32) -> Swing {
        let [chop, slash, slam] = t::GUARDIAN_SWINGS;
        if distance > 4.4 && self.swings >= 2 {
            return slam;
        }
        // Half beaten it changes its tune at once: everybody meets the blow that has to be dodged.
        let hurt = me.health < me.max_health() * 0.5;
        match self.swings {
            0 | 1 => chop,
            _ if hurt && !self.leapt => slam,
            2 => slash,
            n if hurt && n % 4 == 3 => slam,
            n if n % 2 == 0 => slash,
            _ => chop,
        }
    }
}
