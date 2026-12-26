//! How fast time runs: the stop on impact and the slow world of a perfect dodge.
//!
//! The simulation always advances in equal steps; only the rate at which real time buys steps
//! changes. The hitstop is spent in real time by [`Tempo::spend`]. The focus of a perfect dodge
//! counts down in steps, because Silver acts faster during it.

use slm_core::math::smoothstep;

use super::tuning as t;

#[derive(Clone, Copy, Debug, Default)]
pub struct Tempo {
    hitstop: f32,
    focus: f32,
}

impl Tempo {
    /// Freezes the picture for `seconds`. Overlapping impacts do not add up.
    pub fn hit(&mut self, seconds: f32) {
        self.hitstop = self.hitstop.max(seconds);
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
        1.0 + (t::FOCUS_SCALE - 1.0) * self.focus()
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

    /// Simulated seconds that `real` seconds are worth.
    pub fn spend(&mut self, real: f32) -> f32 {
        let frozen = self.hitstop.min(real);
        self.hitstop -= frozen;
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
