//! How fast time runs: the stop on impact and the slow world of a perfect dodge.
//!
//! The simulation always advances in equal steps; only the rate at which real time buys steps
//! changes. The hitstop is spent in real time by [`Tempo::spend`]. The focus of a perfect dodge
//! counts down in steps, because Silver acts faster during it.
//!
//! In a crowd the stops have a budget, or they would add up to a stutter. In a duel they do not:
//! there every blow may weigh what it weighs.

use slm_core::math::smoothstep;

use super::tuning as t;

/// Length of the pieces in which the budget remembers, in seconds.
const SLICE: f32 = 0.1;
/// One more than the window has, because the oldest is only partly inside it.
const SLICES: usize = (t::STOP_WINDOW / SLICE) as usize + 2;

#[derive(Clone, Copy, Debug, Default)]
pub struct Tempo {
    hitstop: f32,
    focus: f32,
    /// Several enemies around her: the stops are rationed.
    crowd: bool,
    /// Seconds stopped in each slice of the last moments, a ring that `slice` walks around.
    stopped: [f32; SLICES],
    slice: f32,
    /// Seconds left of the last fall of a fight, and since the one before.
    finale: f32,
    since_finale: Option<f32>,
}

impl Tempo {
    /// Freezes the picture for `seconds`. Overlapping impacts do not add up.
    pub fn hit(&mut self, seconds: f32) {
        let allowed = if self.crowd {
            (t::STOP_BUDGET - self.stopped.iter().sum::<f32>()).max(0.0)
        } else {
            f32::MAX
        };
        self.hitstop = self.hitstop.max(seconds.min(allowed));
    }

    /// Runs with every simulation step: whether the fight is one with several.
    pub fn watch(&mut self, crowd: bool) {
        self.crowd = crowd;
    }

    /// The last of a crowd falls: the world holds its breath.
    pub fn finale(&mut self) {
        if self.since_finale.is_none_or(|s| s > t::FINALE_REST) {
            self.finale = t::FINALE_TIME;
            self.since_finale = Some(0.0);
        }
    }

    pub fn start_focus(&mut self) {
        self.focus = t::FOCUS_TIME;
    }

    /// Everything back to normal, e.g. after a respawn.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// 0..1, how much of the slow world is left; eases out instead of switching off.
    pub fn focus(&self) -> f32 {
        smoothstep(0.0, 0.3, self.focus)
    }

    fn world_scale(&self) -> f32 {
        let focus = 1.0 + (t::FOCUS_SCALE - 1.0) * self.focus();
        // In at once, out softly.
        let finale = smoothstep(0.0, 0.3, self.finale);
        focus.min(1.0 + (t::FINALE_SCALE - 1.0) * finale)
    }

    /// Current simulation speed.
    pub fn scale(&self) -> f32 {
        if self.hitstop > 0.0 {
            t::HITSTOP_SCALE
        } else {
            self.world_scale()
        }
    }

    /// How much longer Silver's steps are than those of the world.
    pub fn haste(&self) -> f32 {
        1.0 + (t::FOCUS_HASTE - 1.0) * self.focus()
    }

    /// Runs with every simulation step.
    pub fn step(&mut self, dt: f32) {
        self.focus = (self.focus - dt / self.world_scale()).max(0.0);
    }

    fn remember(&mut self, real: f32, frozen: f32) {
        let before = self.slice as usize;
        self.slice += real / SLICE;
        let now = self.slice as usize;
        for i in before + 1..=now.min(before + SLICES) {
            self.stopped[i % SLICES] = 0.0;
        }
        self.stopped[now % SLICES] += frozen;
        self.slice %= (SLICES * 64) as f32;
    }

    /// Simulated seconds that `real` seconds are worth.
    pub fn spend(&mut self, real: f32) -> f32 {
        let frozen = self.hitstop.min(real);
        self.hitstop -= frozen;
        self.remember(real, frozen);
        self.finale = (self.finale - (real - frozen)).max(0.0);
        if let Some(since) = &mut self.since_finale {
            *since += real;
        }
        frozen * t::HITSTOP_SCALE + (real - frozen) * self.world_scale()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hitstop_lasts_the_same_at_any_frame_rate() {
        let simulated = |fps: u32| {
            let mut tempo = Tempo::default();
            tempo.hit(0.1);
            (0..fps).map(|_| tempo.spend(1.0 / fps as f32)).sum::<f32>()
        };
        let expected = 0.9 + 0.1 * t::HITSTOP_SCALE;
        for fps in [24, 60, 144, 240] {
            assert!((simulated(fps) - expected).abs() < 1e-3);
        }
    }

    #[test]
    fn stops_have_a_budget_in_a_crowd_only() {
        for crowd in [false, true] {
            let mut tempo = Tempo::default();
            tempo.watch(crowd);
            let real = 1.0 / 60.0;
            let mut frozen = Vec::new();
            for i in 0..1200 {
                if i % 9 == 0 {
                    tempo.hit(0.05);
                }
                let before = tempo.hitstop;
                tempo.spend(real);
                frozen.push(before - tempo.hitstop);
            }
            let window = (t::STOP_WINDOW / real) as usize;
            let most = frozen
                .windows(window)
                .map(|w| w.iter().sum::<f32>())
                .fold(0.0, f32::max);
            assert_eq!(most <= t::STOP_BUDGET + 1e-3, crowd, "{most}");
            assert!(most > 0.1);
        }
    }

    #[test]
    fn focus_lasts_about_a_second_for_the_player() {
        let mut tempo = Tempo::default();
        tempo.start_focus();
        let (mut real, mut world, mut silver) = (0.0, 0.0, 0.0);
        while tempo.focus() > 0.0 {
            real += crate::STEP / tempo.scale();
            world += crate::STEP;
            silver += crate::STEP * tempo.haste();
            tempo.step(crate::STEP);
        }
        assert!((real - t::FOCUS_TIME).abs() < 0.05, "{real}");
        assert!(
            world < 0.55 * real && silver > 1.4 * world,
            "{world} {silver}"
        );
    }
}
