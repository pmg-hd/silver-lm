//! The adaptive score as data: stems grouped in sets that share one tempo grid.

pub mod areas;
pub mod notation;
pub mod patch;
pub mod stingers;
pub mod theme;

use tono_core::dsl::{Node, SoundDoc};

pub use patch::MUSIC_RATE;
use patch::Part;

use notation::BAR;

const SEED: u64 = 0x51_1BE4;

/// When a stem is heard. Evaluated on every beat by the music director.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// Harmonic foundation; steps back when the fight takes over.
    Bed,
    /// Texture and accompaniment of calm moments.
    Calm,
    /// Melody of calm moments. Plays during one loop out of `of`, so it stays welcome.
    Tune {
        turn: u32,
        of: u32,
    },
    Stealth,
    /// Fades in while threat goes from `from` to `full`.
    Threat {
        from: f32,
        full: f32,
    },
    /// Joins from this boss phase on.
    Boss {
        phase: u8,
    },
    /// Joins this many bars after the area began.
    Build {
        bar: u32,
    },
}

pub struct Stem {
    pub name: &'static str,
    /// Frames per sixteenth note at [`MUSIC_RATE`].
    pub step: u32,
    pub bars: u32,
    /// Loudness the rendered loop is matched to.
    pub lufs: f32,
    /// Send level to the concert hall reverb.
    pub hall: f32,
    pub parts: Vec<Part>,
}

impl Stem {
    pub fn frames(&self) -> usize {
        (self.bars * BAR * self.step) as usize
    }

    /// One instrument as a `tono` document, `tail_frames` longer than the loop so that releases
    /// can be folded back onto its beginning. Rendered at the rate of its patch, and only as far as
    /// its last note rings.
    pub fn part_doc(&self, index: usize, tail_frames: usize) -> SoundDoc {
        let part = &self.parts[index];
        let tracks = part.tracks(self.step, index);
        let root = Node::Tracks {
            tracks,
            master: Vec::new(),
            buses: Vec::new(),
        };
        let mut doc = SoundDoc::new(self.name, root);
        // No instrument rings longer than this, and rendering silence costs as much as music.
        const RING: f32 = 7.0;
        let last = part
            .notes
            .iter()
            .map(|e| (e.step + e.len) * self.step)
            .max()
            .unwrap_or(0);
        let whole = (self.frames() + tail_frames) as f32 / MUSIC_RATE as f32;
        doc.duration = whole.min(last as f32 / MUSIC_RATE as f32 + RING);
        doc.sample_rate = part.patch.sample_rate();
        doc.seed = SEED;
        doc.engine = tono_core::dsl::HIGH_QUALITY_ENGINE;
        doc
    }
}

/// One musical place: stems by name and the role they play there.
pub struct ScoreSet {
    /// Frames per sixteenth note.
    pub step: u32,
    /// Length of the longest loop. Every stem length divides it.
    pub bars: u32,
    pub stems: &'static [(&'static str, Role)],
}

impl ScoreSet {
    pub fn bar_frames(&self) -> u32 {
        self.step * BAR
    }

    pub fn beat_frames(&self) -> u32 {
        self.step * 4
    }

    pub fn frames(&self) -> u32 {
        self.bars * self.bar_frames()
    }
}
