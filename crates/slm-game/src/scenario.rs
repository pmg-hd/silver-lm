//! What a game is opened for: the prologue, or an arena to practise and film the moves in.

use glam::Vec3;

use crate::rescue::Spot;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scenario {
    #[default]
    Prologue,
    /// The hall of the Warden without the Warden, the story or the tutorial.
    Arena(Drill),
}

/// Who waits in the arena.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drill {
    /// Several who rarely attack.
    Leap,
    /// Few, and always one behind her.
    Counter,
    /// Things and people to throw them at.
    Throw,
    /// The real thing.
    #[default]
    Waves,
}

impl Scenario {
    pub fn is_arena(self) -> bool {
        matches!(self, Self::Arena(_))
    }
}

impl Drill {
    pub const ALL: [Drill; 4] = [Drill::Leap, Drill::Counter, Drill::Throw, Drill::Waves];

    pub fn name(self) -> &'static str {
        match self {
            Self::Leap => "leap",
            Self::Counter => "counter",
            Self::Throw => "throw",
            Self::Waves => "waves",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|drill| drill.name() == name)
    }
}

/// Where she starts, and starts again, in the arena.
pub fn arena_spot() -> Spot {
    let layout = slm_level::layout();
    Spot {
        feet: layout.arena_center + Vec3::Z * 11.0,
        yaw: 0.0,
    }
}
