//! Both guard details are visible from the ridge. The second group waits for
//! orders unless Silver attacks it directly.
use super::{Crowd, Encounter, Enemies, Physics, body::Home, t};
use glam::Vec3;
use slm_level::road::{CONTACT, POSTS};

const GROUP: Encounter = Encounter::Quarry;
const FIRST: usize = 3;

#[derive(Default)]
pub(super) enum Patrol {
    #[default]
    Watching,
    First(f32),
    Reinforced,
}

impl Patrol {
    pub(super) fn waiting(&self) -> bool {
        matches!(self, Self::First(_))
    }
}

impl Enemies {
    pub(super) fn post_quarry(&mut self, physics: &mut Physics) {
        let posts =
            POSTS.map(|(x, z)| Home::still(slm_level::road::point(x, z), std::f32::consts::PI));
        self.post_guards(physics, GROUP, posts);
    }

    pub(crate) fn quarry_patrol(&mut self, physics: &mut Physics, feet: Vec3) {
        if !self.list.iter().any(|e| e.encounter == GROUP) {
            self.post_quarry(physics);
        }
        if matches!(self.quarry, Patrol::Watching) {
            if feet.z <= CONTACT || self.of(GROUP).next().is_some() {
                self.start_quarry(feet);
            }
        } else if feet.z > -443. {
            self.post_quarry(physics);
        }
    }

    pub(super) fn start_quarry(&mut self, feet: Vec3) {
        self.crowd = Crowd::default();
        self.quarry = Patrol::First(0.);
        self.dispatch_quarry(0..FIRST, feet + Vec3::Y);
    }

    pub(super) fn reinforce_quarry(&mut self, center: Vec3, dt: f32) {
        let left = self.alive(GROUP);
        if let Patrol::First(wait) = &mut self.quarry {
            *wait = if left <= 1 { *wait + dt } else { 0. };
            if *wait >= t::WAVE_REST {
                self.quarry = Patrol::Reinforced;
                self.dispatch_quarry(FIRST..POSTS.len(), center);
            }
        }
    }

    fn dispatch_quarry(&mut self, range: std::ops::Range<usize>, clue: Vec3) {
        for index in range {
            if let Some(enemy) = self.get_mut(GROUP.first_id() + index as u32)
                && enemy.reserve
                && enemy.alive()
            {
                enemy.reserve = false;
                enemy.alert = true;
                enemy.distracted = false;
                enemy.alert_flash = 0.9;
                enemy.clue = clue;
                enemy.clue_age = 0.;
            }
        }
    }

    pub fn quarry_losses(&self) -> usize {
        if matches!(self.quarry, Patrol::Watching) {
            return 0;
        }
        let remaining = self
            .list
            .iter()
            .filter(|e| e.encounter == GROUP && e.alive())
            .count();
        POSTS.len().saturating_sub(remaining)
    }
}
