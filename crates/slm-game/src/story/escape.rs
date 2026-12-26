//! Pacing of the collapsing bridge.
//!
//! A front of falling stone follows Silver. It hurries when she is far ahead and hesitates when it
//! is about to reach her, so it always feels close, yet only somebody who stops is caught. Slabs
//! also give way on their own shortly after being stepped on; the front takes down the ones she
//! never touched.

use glam::Vec3;
use slm_core::events::{GameEvent, PropSound};
use slm_core::math::Rng;
use slm_level::DynamicId;

use crate::level::LevelState;

/// Where the front starts: the charges at the temple exit.
const START: f32 = -231.0;
/// The tower stands on its own rock.
const END: f32 = -326.0;
/// Distance the front likes to keep, metres.
const COMFORT: f32 = 7.5;
const SLOWEST: f32 = 2.2;
const FASTEST: f32 = 12.5;
/// After a fall the front waits this far behind her, for this long.
const HEADSTART: f32 = 11.0;
const MERCY: f32 = 1.6;
/// Every further fall in the same stretch makes it wait this much longer, up to a limit.
const MORE_MERCY: f32 = 0.6;
const MOST_FALLS: u32 = 6;
/// Metres of front between two pieces of debris.
const STRIDE: f32 = 3.2;

pub struct Escape {
    /// `z` of the front; everything with a larger `z` is gone.
    front: f32,
    speed: f32,
    mercy: f32,
    next_debris: f32,
    /// Falls in a row that put her back in the same place.
    falls: u32,
    /// Where the last fall put her back.
    back: f32,
    rng: Rng,
}

impl Escape {
    pub fn new() -> Self {
        Self {
            front: START,
            speed: SLOWEST,
            mercy: MERCY,
            next_debris: START,
            falls: 0,
            back: f32::INFINITY,
            rng: Rng::new(0xF4A_C70),
        }
    }

    /// She fell and stands on the bridge again. Returns how often in a row that happened here.
    pub fn restart(&mut self, feet: Vec3) -> u32 {
        let again = (feet.z - self.back).abs() < 3.0;
        self.falls = if again { self.falls + 1 } else { 1 };
        self.back = feet.z;
        self.front = (feet.z + HEADSTART).min(START);
        self.next_debris = self.front;
        self.speed = SLOWEST;
        self.mercy = MERCY + MORE_MERCY * (self.falls.min(MOST_FALLS) - 1) as f32;
        self.falls
    }

    /// Metres between Silver and the front; negative while the front is still ahead of her.
    fn lead(&self, feet: Vec3) -> f32 {
        self.front - feet.z
    }

    pub fn step(
        &mut self,
        feet: Vec3,
        pace: f32,
        level: &mut LevelState,
        events: &mut Vec<GameEvent>,
        dt: f32,
    ) {
        if self.front <= END {
            return;
        }
        self.mercy = (self.mercy - dt).max(0.0);
        let lead = self.lead(feet);
        if lead <= 0.0 {
            // She has not come out yet: the bridge waits for her.
            return;
        }
        // Matches her pace at the comfortable distance, corrected by how far off it is.
        let wanted = (pace + (lead - COMFORT) * 1.1).clamp(SLOWEST, FASTEST);
        let wanted = if self.mercy > 0.0 { 0.0 } else { wanted };
        self.speed = slm_core::math::damp(self.speed, wanted, 3.0, dt);
        self.front -= self.speed * dt;

        for solid in &slm_level::layout().dynamics {
            if let DynamicId::Bridge(index) = solid.id
                && self.front < solid.position.z + solid.half.z * 0.4
                && level.slab_is_firm(index)
            {
                level.loosen_slab(index, 0.45);
            }
        }
        while self.next_debris > self.front {
            self.next_debris -= STRIDE;
            let side = if self.rng.unit() < 0.5 { -1.0 } else { 1.0 };
            let pos = Vec3::new(
                side * self.rng.range(2.6, 4.6),
                self.rng.range(3.0, 4.6),
                self.next_debris,
            );
            let size = self.rng.range(0.7, 1.5);
            events.push(GameEvent::Collapse { pos, size });
            events.push(GameEvent::Quake {
                strength: 0.24,
                seconds: 0.5,
            });
        }
    }
}

/// Everything the Syndicate left at the exit goes off, one charge after the other.
#[derive(Clone, Copy, Debug)]
pub struct Blast {
    time: f32,
    fired: usize,
}

const BLAST_GAP: f32 = 0.16;

impl Blast {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            fired: 0,
        }
    }

    pub fn step(&mut self, events: &mut Vec<GameEvent>, dt: f32) {
        self.time += dt;
        let charges = &slm_level::layout().charges;
        while self.fired < charges.len() && self.time >= self.fired as f32 * BLAST_GAP {
            events.push(GameEvent::Prop {
                pos: charges[self.fired],
                sound: PropSound::ChargeExplosion,
            });
            self.fired += 1;
        }
    }
}
