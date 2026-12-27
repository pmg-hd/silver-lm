//! The chain of a fight: blows, counters and throws without being hurt.

use slm_core::view::ActorId;

use super::{Ctx, Player};
use crate::combat::{PlayerActs, StrikeKind, aim};

/// She remembers whom she hit for this long. After that he is as good a target as any other.
const LAST_TIME: f32 = 1.1;

/// Links of the current chain. The blade glows with it; nobody shows it as a number.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flow {
    links: u32,
    /// Whoever she hit last, and how long ago.
    last: Option<(ActorId, f32)>,
    /// The swing that has already made its link.
    serial: u32,
}

impl Flow {
    pub fn links(&self) -> u32 {
        self.links
    }

    pub fn link(&mut self) {
        self.links += 1;
    }

    /// She was hurt, put back, or the fight is over.
    pub fn end(&mut self) {
        self.links = 0;
        self.last = None;
    }

    /// Whoever she hit a moment ago.
    pub fn last(&self) -> Option<ActorId> {
        self.last.map(|(id, _)| id)
    }

    pub(super) fn remember(&mut self, id: ActorId) {
        self.last = Some((id, 0.0));
    }

    pub(super) fn step(&mut self, dt: f32) {
        self.last = self
            .last
            .map(|(id, time)| (id, time + dt))
            .filter(|(_, time)| *time < LAST_TIME);
    }
}

impl Player {
    /// A swing adds one link in the step in which it meets somebody, however many it meets.
    pub(super) fn flow_step(&mut self, ctx: &mut Ctx) {
        self.flow.step(ctx.dt);
        let Some(strike) = self.strike.filter(|s| s.serial != self.flow.serial) else {
            return;
        };
        let met = match strike.kind {
            // He is in her hands, and she cannot miss.
            StrikeKind::Takedown(id) | StrikeKind::Counter(id) => Some(id),
            _ => ctx
                .foes
                .iter()
                .filter(|f| aim::reaches(&strike, f))
                .min_by(|a, b| a.gap(self.pos).total_cmp(&b.gap(self.pos)))
                .map(|f| f.id),
        };
        if let Some(id) = met {
            self.flow.serial = strike.serial;
            self.flow.remember(id);
            self.flow.link();
            *ctx.acts |= PlayerActs::CHAIN;
        }
    }
}
