//! The Dawn Warden: three phases, each asks for one thing learnt.

use slm_core::math::flat;

use super::Scene;
use super::body::{Act, Enemy};
use crate::combat::tuning::{self as t, Swing};

#[derive(Clone, Copy, Debug)]
pub(super) struct Warden {
    patience: f32,
    swings: u32,
    /// Position in the string of the last phase.
    string: usize,
    side: f32,
}

impl Default for Warden {
    fn default() -> Self {
        Self {
            patience: 1.2,
            swings: 0,
            string: 0,
            side: 1.0,
        }
    }
}

impl Warden {
    pub fn step(&mut self, me: &mut Enemy, scene: &mut Scene) {
        let phase = usize::from(me.phase.clamp(1, 3)) - 1;
        if let Act::Swing(swing) = me.act {
            if !me.swing(scene, &swing) {
                return;
            }
            if swing.chain && !scene.prey.out {
                self.string += 1;
                return me.begin(t::WARDEN_STRING[self.string]);
            }
            self.rest(me, phase);
            return me.enter(Act::Free);
        }
        // An interrupted string starts from the beginning.
        self.string = 0;
        let speed = t::WARDEN_WALK[phase];
        me.circle(scene, 3.3, 4.6, speed, self.side);
        self.patience -= scene.dt;
        let distance = flat(scene.prey.feet - me.pos).length();
        let swing = self.choose(phase, distance);
        let in_reach = distance < swing.reach * 0.6 + swing.lunge * 0.9 + 0.3;
        if self.patience <= 0.0 && in_reach && !scene.prey.out && scene.tokens.take(me.id) {
            self.swings += 1;
            me.begin(swing);
        }
    }

    fn rest(&mut self, me: &mut Enemy, phase: usize) {
        let [min, max] = t::WARDEN_PATIENCE[phase];
        self.patience = me.rng.range(min, max);
        self.side = if me.rng.unit() < 0.5 { -1.0 } else { 1.0 };
    }

    fn choose(&self, phase: usize, distance: f32) -> Swing {
        let far = distance > 5.2;
        match phase {
            0 => t::WARDEN_SHIELD_SWINGS[usize::from(!far && self.swings % 2 == 1)],
            1 if far => t::WARDEN_CORE_SWINGS[1],
            1 => t::WARDEN_CORE_SWINGS[self.swings as usize % t::WARDEN_CORE_SWINGS.len()],
            // Two strings, then the slam that cannot be parried.
            _ if self.swings % 3 == 2 => t::WARDEN_SLAM,
            _ => t::WARDEN_STRING[0],
        }
    }
}
