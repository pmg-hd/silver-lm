//! Cheap failure: a fall or a drowning costs less than a second and no progress.

use glam::Vec3;
use slm_level::DynamicId;

use crate::level::LevelState;
use crate::motor::{self, Stance};
use crate::physics::{ColliderKind, Physics, group};
use crate::player::{Player, State};

/// Seconds until the aether veil is opaque, when she is moved, and when it is gone again.
const VEIL_IN: f32 = 0.15;
const MOVE_AT: f32 = 0.19;
const VEIL_OUT: f32 = 0.55;
/// Spots are remembered at least this far apart.
const SPACING: f32 = 1.5;
const REMEMBERED: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub feet: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Rescue {
    spots: Vec<Spot>,
    /// Time since the current rescue started.
    veil: Option<f32>,
    /// Time since the last rescue put her down.
    since: f32,
}

impl Rescue {
    /// Starts the veil unless one is already running.
    pub fn trigger(&mut self) -> bool {
        if self.active() {
            return false;
        }
        self.veil = Some(0.0);
        true
    }

    /// True until she has been put back.
    pub fn active(&self) -> bool {
        self.veil.is_some_and(|t| t < MOVE_AT)
    }

    pub fn fade(&self) -> f32 {
        match self.veil {
            Some(t) if t < MOVE_AT => (t / VEIL_IN).min(1.0),
            Some(t) => (1.0 - (t - MOVE_AT) / (VEIL_OUT - MOVE_AT)).clamp(0.0, 1.0),
            None => 0.0,
        }
    }

    /// Advances the veil; true in the step in which she has to be moved.
    pub fn step(&mut self, dt: f32) -> bool {
        self.since += dt;
        let Some(t) = &mut self.veil else {
            return false;
        };
        let before = *t;
        *t += dt;
        let move_now = before < MOVE_AT && *t >= MOVE_AT;
        if *t >= VEIL_OUT {
            self.veil = None;
        }
        if move_now && self.since < 3.0 && self.spots.len() > 1 {
            // Put down a moment ago and already falling again: go further back.
            self.spots.pop();
        }
        move_now
    }

    pub fn placed(&mut self) {
        self.since = 0.0;
    }

    pub fn last_spot(&self) -> Option<Spot> {
        self.spots.last().copied()
    }

    /// Forgets everything before a checkpoint restart or a teleport.
    pub fn reset(&mut self, spot: Spot) {
        self.spots = vec![spot];
    }

    /// Remembers where she stands if it is solid, dry, not on the brink and tall enough.
    pub fn observe(&mut self, player: &Player, level: &LevelState, physics: &Physics) {
        let calm = matches!(
            player.state,
            State::Ground | State::Crouch | State::Land { .. }
        );
        let Some(ground) = player.ground.filter(|g| calm && g.normal.y > 0.8) else {
            return;
        };
        if player.depth > 0.4 {
            return;
        }
        let firm = match physics.info(ground.collider).kind {
            ColliderKind::Dynamic(DynamicId::Bridge(_)) => level.escape_time().is_none(),
            _ => true,
        };
        let spot = Spot {
            feet: player.pos,
            yaw: player.yaw,
        };
        if let Some(last) = self.spots.last_mut()
            && last.feet.distance(spot.feet) < SPACING
        {
            last.yaw = spot.yaw;
            return;
        }
        let around = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];
        let safe = firm
            && motor::fits(physics, Stance::STAND, player.pos, group::WALKABLE)
            && around.iter().all(|&dir| {
                let probe = player.pos + dir * 0.6;
                motor::probe(physics, Stance::STAND, probe, 0.4, group::WALKABLE).is_some()
            });
        if safe {
            if self.spots.len() == REMEMBERED {
                self.spots.remove(0);
            }
            self.spots.push(spot);
        }
    }
}
