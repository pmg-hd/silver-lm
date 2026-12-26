//! Shorthand for building `tono` synthesis graphs.
//!
//! Recipes read left to right: a source, then what happens to it. Everything here only assembles
//! data; `tono` does the synthesis when the document is rendered.

use tono_core::dsl::{
    Adsr, Curve, DriveShape, Mode, Modulator, Node, NoiseColor, Shape, SuperWave, Value,
};

pub const WHITE: NoiseColor = NoiseColor::White;
pub const PINK: NoiseColor = NoiseColor::Pink;
pub const BROWN: NoiseColor = NoiseColor::Brown;

/// Equal temperament, A4 = 440 Hz = MIDI 69.
pub fn midi_hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

pub fn cents(c: f32) -> f32 {
    2f32.powf(c / 1200.0)
}

// --- Modulators ---

/// Exponential glide that then holds.
pub fn slide(from: f32, to: f32, secs: f32) -> Value {
    Modulator::Slide {
        from,
        to,
        secs,
        curve: Curve::Exp,
    }
    .into()
}

pub fn lfo(center: f32, depth: f32, rate: f32) -> Value {
    Modulator::Lfo {
        shape: Shape::Sine,
        rate,
        depth,
        center,
    }
    .into()
}

/// Smooth random walk.
pub fn wander(from: f32, to: f32, rate: f32, seed: u64) -> Value {
    Modulator::Rand {
        from,
        to,
        rate,
        seed,
    }
    .into()
}

/// Rises from `rest` to `peak` in `attack` seconds and falls back in `fall`.
pub fn arch(rest: f32, peak: f32, attack: f32, fall: f32) -> Value {
    Modulator::EnvMod {
        adsr: Adsr::new(attack, fall, 0.0, 0.0),
        from: rest,
        to: peak,
    }
    .into()
}

// --- Sources ---

pub fn sine(freq: impl Into<Value>) -> Node {
    Node::Sine { freq: freq.into() }
}

pub fn triangle(freq: impl Into<Value>) -> Node {
    Node::Triangle { freq: freq.into() }
}

pub fn saw(freq: impl Into<Value>) -> Node {
    Node::Sawtooth { freq: freq.into() }
}

pub fn noise(color: NoiseColor) -> Node {
    Node::Noise { color }
}

pub fn fm(freq: impl Into<Value>, ratio: f32, index: impl Into<Value>) -> Node {
    Node::Fm {
        freq: freq.into(),
        ratio,
        index: index.into(),
    }
}

pub fn unison(freq: impl Into<Value>, voices: u32, detune_cents: f32) -> Node {
    Node::Super {
        wave: SuperWave::Sawtooth,
        freq: freq.into(),
        voices,
        detune_cents,
    }
}

pub fn dust(density: f32, decay: f32) -> Node {
    Node::Dust { density, decay }
}

/// Something touching something that rings: `(frequency, -60 dB time, level)` per partial. The
/// softer the contact, the less of the high partials is excited.
pub fn struck(hardness: f32, partials: &[(f32, f32, f32)]) -> Node {
    let click = Node::Env {
        adsr: Adsr::new(0.0, 0.000_02, 0.0, 0.0),
    };
    click.lp(700.0 * 25f32.powf(hardness), 0.55).ring(partials)
}

pub fn mix(inputs: Vec<Node>) -> Node {
    Node::Mix { inputs }
}

// --- Processing ---

/// Chainable processors for a source node.
pub trait Shaping: Sized {
    fn then(self, stage: Node) -> Node;

    fn lp(self, cutoff: impl Into<Value>, q: f32) -> Node {
        self.then(Node::Lowpass {
            cutoff: cutoff.into(),
            q,
        })
    }

    fn hp(self, cutoff: impl Into<Value>, q: f32) -> Node {
        self.then(Node::Highpass {
            cutoff: cutoff.into(),
            q,
        })
    }

    fn bp(self, cutoff: impl Into<Value>, q: f32) -> Node {
        self.then(Node::Bandpass {
            cutoff: cutoff.into(),
            q,
        })
    }

    fn peak(self, cutoff: f32, q: f32, gain_db: f32) -> Node {
        self.then(Node::Peak {
            cutoff: cutoff.into(),
            q,
            gain_db,
        })
    }

    fn high_shelf(self, cutoff: f32, gain_db: f32) -> Node {
        self.then(Node::Highshelf {
            cutoff: cutoff.into(),
            gain_db,
        })
    }

    fn amp(self, amount: impl Into<Value>) -> Node {
        self.then(Node::Gain {
            amount: amount.into(),
        })
    }

    /// Natural exponential decay reaching -60 dB after `t60` seconds. It goes on to -100 dB,
    /// where holding the last value is inaudible.
    fn decay(self, t60: f32) -> Node {
        self.amp(slide(1.0, 0.000_01, t60 * 5.0 / 3.0))
    }

    /// Exponential swell from -40 dB to full in `secs`.
    fn swell(self, secs: f32) -> Node {
        self.amp(slide(0.01, 1.0, secs))
    }

    /// Linear envelope over the length of the document.
    fn env(self, a: f32, d: f32, s: f32, r: f32) -> Node;

    fn drive(self, amount: f32) -> Node {
        self.then(Node::Drive {
            amount: amount.into(),
            shape: DriveShape::Tanh,
            aa: None,
        })
    }

    fn fold(self, amount: impl Into<Value>) -> Node {
        self.then(Node::Drive {
            amount: amount.into(),
            shape: DriveShape::Fold,
            aa: None,
        })
    }

    fn chorus(self, rate: f32, depth: f32, mix: f32) -> Node {
        self.then(Node::Chorus { rate, depth, mix })
    }

    fn tremolo(self, rate: f32, depth: f32) -> Node {
        self.then(Node::Tremolo { rate, depth })
    }

    /// Bank of parallel resonators driven by the incoming signal.
    fn ring(self, partials: &[(f32, f32, f32)]) -> Node {
        let modes = partials
            .iter()
            .map(|&(freq, decay, gain)| Mode { freq, decay, gain })
            .collect();
        self.then(Node::Modal { modes, mix: 1.0 })
    }
}

impl Shaping for Node {
    fn then(self, stage: Node) -> Node {
        match self {
            Node::Chain { mut stages } => {
                stages.push(stage);
                Node::Chain { stages }
            }
            source => Node::Chain {
                stages: vec![source, stage],
            },
        }
    }

    fn env(self, a: f32, d: f32, s: f32, r: f32) -> Node {
        Node::Mul {
            inputs: vec![
                self,
                Node::Env {
                    adsr: Adsr::new(a, d, s, r),
                },
            ],
        }
    }
}
