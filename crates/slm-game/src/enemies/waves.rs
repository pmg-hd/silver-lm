//! Groups that come one after the other in the temple forecourt and the practice arena.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};
use slm_core::math::{flat, wrap_angle, yaw_of};

use super::body::Home;
use super::{Encounter, Prey};
use crate::combat::tuning as t;
use crate::player::ViewDir;
use crate::scenario::Drill;

/// Newcomers appear this far from the middle, right behind the columns.
const DOORSTEP: f32 = 14.6;
/// And never closer to her than this.
const FAR_ENOUGH: f32 = 7.0;

/// What is still to come in the arena.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Waves {
    pub drill: Drill,
    patrol: Option<Encounter>,
    /// Groups that have already come.
    pub sent: usize,
    /// Seconds since the last group was as good as beaten.
    waited: f32,
}

impl Waves {
    pub fn patrol(encounter: Encounter, drill: Drill) -> Self {
        if encounter == Encounter::Arena {
            Self::new(drill)
        } else {
            Self {
                patrol: Some(encounter),
                ..Self::default()
            }
        }
    }

    pub fn encounter(self) -> Encounter {
        self.patrol.unwrap_or(Encounter::Arena)
    }

    pub fn new(drill: Drill) -> Self {
        Self {
            drill,
            ..Self::default()
        }
    }

    /// How many come in each group.
    fn sizes(self) -> &'static [usize] {
        if self.encounter() == Encounter::Relief {
            return &[3, 4, 6];
        }
        match self.drill {
            Drill::Leap => &[5, 5, 6],
            Drill::Counter => &[3, 3, 4],
            Drill::Throw => &[4, 5, 5],
            Drill::Waves => &[3, 5, 7],
        }
    }

    /// The fight is not over while somebody has still to come.
    pub fn pending(self) -> bool {
        self.sent < self.sizes().len()
    }

    /// Index of the next soldier in the fixed forecourt roster.
    pub fn dispatched(&self) -> usize {
        self.sizes()[..self.sent].iter().sum()
    }

    /// Places of the next group, if it is time for it. The first one is already waiting for her.
    pub fn next(
        &mut self,
        left: usize,
        prey: Option<&Prey>,
        view: Option<&ViewDir>,
        dt: f32,
    ) -> Vec<Home> {
        if !self.pending() || left > 1 {
            self.waited = 0.0;
            return Vec::new();
        }
        self.waited += dt;
        if self.sent > 0 && self.waited < t::WAVE_REST {
            return Vec::new();
        }
        self.waited = 0.0;
        let size = self.sizes()[self.sent];
        self.sent += 1;
        if self.encounter() == Encounter::Relief {
            // The forecourt already has bodies. Only advance the roster.
            return Vec::new();
        }
        let center = slm_level::layout().arena_center;
        match prey.filter(|_| self.sent > 1) {
            Some(prey) => entrances(center, size, prey.feet, view),
            None => (0..size)
                .map(|i| {
                    // In front of her, on an arc around the middle of the hall.
                    let turn = (i as f32 - (size - 1) as f32 * 0.5) * 0.55;
                    let at = center + Quat::from_rotation_y(turn) * Vec3::NEG_Z * 6.0;
                    Home::still(at, PI + turn)
                })
                .collect(),
        }
    }
}

/// The advance party guards the gate. The rest run in from both tents and the drill.
pub(super) fn relief_posts() -> Vec<Home> {
    use slm_level::forecourt::{APPROACH, FLANKS, POSTS};
    use slm_level::terrain::point;
    APPROACH
        .into_iter()
        .zip(POSTS)
        .map(|([x, z], [gx, gz])| {
            let from = point(x, z);
            let goal = point(gx, gz);
            Home::still(from, yaw_of(flat(goal - from))).then(goal)
        })
        .chain(FLANKS.into_iter().map(|[x, z]| {
            let at = point(x, z);
            Home::still(at, yaw_of(flat(point(0., -171.) - at)))
        }))
        .collect()
}

/// Places behind the columns, away from her and, for the first ones, where she is looking: she
/// sees them come. Whoever is left over comes from the sides.
fn entrances(center: Vec3, size: usize, feet: Vec3, view: Option<&ViewDir>) -> Vec<Home> {
    let yaw = view.map_or(0.0, |v| v.yaw);
    // Two at each column, one on either side of its axis.
    let mut spots: Vec<Vec3> = (0..16)
        .map(|i| {
            let column = ((i / 2) as f32 + 0.5) * TAU / 8.0;
            let side = if i % 2 == 0 { -0.045 } else { 0.045 };
            let a = column + side;
            center + Vec3::new(a.sin(), 0.0, a.cos()) * DOORSTEP
        })
        .filter(|at| at.distance(feet) > FAR_ENOUGH)
        .collect();
    let off = |at: &Vec3| wrap_angle(yaw_of(flat(*at - feet)) - yaw).abs();
    spots.sort_by(|a, b| off(a).total_cmp(&off(b)));
    // One from each column before the second of any.
    let (first, second): (Vec<_>, Vec<_>) = spots.iter().enumerate().partition(|(i, _)| i % 2 == 0);
    first
        .into_iter()
        .chain(second)
        .map(|(_, at)| Home::still(*at, yaw_of(flat(feet - *at))))
        .take(size)
        .collect()
}
