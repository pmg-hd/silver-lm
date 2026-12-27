//! Vocabulary shared by the effect recipes.

use tono_core::dsl::{
    Adsr, BassKnobs, FmKnobs, KitStyle, Node, NoiseColor, PianoKnobs, PluckKnobs, SeqNote, SeqWave,
    Sf2Knobs, SoundDoc, Value,
};
use tono_core::render::render_product;

use crate::synth::*;

/// Recipes state how long a layer is clearly heard; its -60 dB time is this much longer.
const LINGER: f32 = 1.75;

/// Controlled chance: the same recipe with other numbers for every variant.
pub struct Vary {
    state: u64,
    seed: u64,
    pub variant: u32,
}

impl Vary {
    pub fn new(sound: u32, variant: u32) -> Self {
        let seed = 0x9E37_79B9_7F4A_7C15 ^ ((sound as u64) << 32 | (variant as u64 + 1) << 3);
        Self {
            state: seed,
            // Spread over all bits, or every variant would share its grains of noise.
            seed: seed.wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 24,
            variant,
        }
    }

    /// Uniform in `0.0..1.0`.
    pub fn unit(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }

    /// `x` moved by up to `spread` (0.1 is ten percent) in either direction.
    pub fn near(&mut self, x: f32, spread: f32) -> f32 {
        x * self.range(1.0 - spread, 1.0 + spread)
    }

    /// Resonances of one body, detuned together and a little apart: another strike elsewhere on
    /// the same thing.
    pub fn body(&mut self, partials: &[(f32, f32, f32)], size: f32) -> Vec<(f32, f32, f32)> {
        partials
            .iter()
            .map(|&(f, t, g)| {
                (
                    self.near(f / size, 0.025),
                    self.near(t * LINGER, 0.12),
                    self.near(g, 0.3),
                )
            })
            .collect()
    }

    pub fn seed(&mut self) -> u64 {
        self.seed = self.seed.wrapping_add(0x1_0001);
        self.seed & 0xFFFF_FFFF
    }
}

/// A sound built from layers, usually a transient, a body and a tail. Every layer is brought to
/// the same peak before its gain applies, so gains read as proportions.
pub struct Fx {
    pub secs: f32,
    layers: Vec<(f32, f32, Node)>,
    drive: f32,
    looped: bool,
    /// Loops only: made of steady tones rather than noise.
    pub tonal: bool,
}

impl Fx {
    pub fn new(secs: f32) -> Self {
        Self {
            secs,
            layers: Vec::new(),
            drive: 0.0,
            looped: false,
            tonal: false,
        }
    }

    pub fn layer(self, gain: f32, node: Node) -> Self {
        self.at(0.0, gain, node)
    }

    pub fn at(mut self, secs: f32, gain: f32, node: Node) -> Self {
        self.layers.push((secs, gain, node));
        self
    }

    /// Saturates the sum, which glues the layers and trades peak for body.
    pub fn glue(mut self, drive: f32) -> Self {
        self.drive = drive;
        self
    }

    /// Keeps the exact length, which the loop seam depends on.
    pub fn looped(mut self) -> Self {
        self.looped = true;
        self
    }

    pub fn tonal(mut self) -> Self {
        self.tonal = true;
        self
    }

    pub fn render(self, rate: u32, vary: &mut Vary) -> Vec<f32> {
        // One-shots get room to ring out; whatever stays silent is trimmed later.
        let secs = if self.looped {
            self.secs
        } else {
            self.secs * 1.4
        };
        let frames = (secs * rate as f32) as usize;
        let mut out = vec![0.0f32; frames];
        for (at, gain, node) in self.layers {
            let start = (at * rate as f32) as usize;
            let mut doc = SoundDoc::new("layer", node);
            doc.duration = secs - at;
            doc.sample_rate = rate;
            doc.seed = vary.seed();
            let samples = render_product(&doc).mono;
            let scale = gain / peak(&samples);
            for (o, x) in out[start.min(frames)..].iter_mut().zip(&samples) {
                *o += x * scale;
            }
        }
        // Nothing useful lives down there, and it would push the limiter around.
        let coefficient = crate::dsp::pole(30.0, rate as f32);
        let mut low = 0.0;
        for x in &mut out {
            low += (*x - low) * coefficient;
            *x -= low;
        }
        if self.drive > 0.0 {
            let scale = self.drive / peak(&out);
            for x in &mut out {
                *x = (*x * scale).tanh();
            }
        }
        out
    }
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(1e-6, |m, x| m.max(x.abs()))
}

// --- Common layers ---

/// Something heavy and soft giving way: the chest part of an impact. A handful of low resonances
/// that have nothing to do with each other, so no note can be made out.
pub fn thump(high: f32, low: f32, t60: f32) -> Node {
    let hz = (high * low).sqrt();
    struck(
        0.12,
        &[
            (hz * 0.78, t60 * 1.15, 0.9),
            (hz * 1.27, t60, 1.0),
            (hz * 2.06, t60 * 0.65, 0.75),
            (hz * 3.31, t60 * 0.40, 0.45),
            (hz * 5.18, t60 * 0.25, 0.22),
        ],
    )
}

/// Pitch drop of an explosion. Heard under a plain blow it sounds like a toy.
pub fn boom(from: f32, to: f32, drop: f32, t60: f32) -> Node {
    sine(slide(from, to, drop)).decay(t60 * LINGER)
}

/// Short burst of noise around `center`.
pub fn puff(color: NoiseColor, center: f32, q: f32, t60: f32) -> Node {
    noise(color).bp(center, q).decay(t60 * LINGER)
}

/// Low noise without the subsonic part, which only eats headroom.
pub fn rumble(top: impl Into<Value>) -> Node {
    noise(BROWN).hp(58.0, 0.7).lp(top, 0.6)
}

/// Air moved by something fast: a band of noise that sweeps up and back.
pub fn whoosh(rest: f32, peak: f32, q: f32, attack: f32, fall: f32) -> Node {
    noise(PINK)
        .bp(arch(rest, peak, attack, fall), q)
        .env(attack, fall, 0.0, 0.0)
}

/// Crumbs of hard material: `per_sec` tiny impacts through a set of resonances, thinning out.
pub fn debris(per_sec: f32, partials: &[(f32, f32, f32)], t60: f32) -> Node {
    dust(per_sec, 0.0004).ring(partials).decay(t60 * LINGER)
}

/// One grain of a [`grains`] cloud.
pub struct Grain {
    pub at: f32,
    pub secs: f32,
    pub from: f32,
    pub to: f32,
    pub gain: f32,
}

/// A cloud of short gliding tones, such as bubbles, sparkles or chirps.
pub fn grains(wave: SeqWave, attack: f32, grains: impl IntoIterator<Item = Grain>) -> Node {
    const STEP: f32 = 0.004;
    let mut longest = 0.0f32;
    let notes: Vec<SeqNote> = grains
        .into_iter()
        .map(|g| {
            longest = longest.max(g.secs);
            SeqNote {
                step: (g.at / STEP) as u32,
                len: (g.secs / STEP).ceil() as u32,
                pitch: slide(g.from, g.to, g.secs),
                gain: g.gain,
            }
        })
        .collect();
    Node::Seq {
        bpm: 15.0 / STEP,
        tempo_map: Vec::new(),
        steps_per_beat: 4,
        wave,
        duty: 0.5.into(),
        fm: FmKnobs {
            fm_ratio: 1.0,
            fm_index: 0.0,
            fm_strike: 0.2,
        },
        pluck: PluckKnobs::default(),
        piano: PianoKnobs::default(),
        kit: KitStyle::Classic,
        bass: BassKnobs::default(),
        sf2: Sf2Knobs::default(),
        swing: 0.0,
        humanize: 0.0,
        env: Adsr::new(attack, (longest - attack).max(0.01), 0.0, 0.0),
        notes,
    }
}

/// Bubbles rise in pitch as they shrink.
pub fn bubbles(v: &mut Vary, count: u32, from: f32, span: f32, low: f32, high: f32) -> Node {
    let cloud: Vec<Grain> = (0..count)
        .map(|_| {
            let pitch = low * (high / low).powf(v.unit());
            let late = v.unit();
            Grain {
                at: from + span * late * late.sqrt(),
                secs: v.range(0.03, 0.09),
                from: pitch,
                to: pitch * v.range(1.25, 1.9),
                gain: v.range(0.3, 1.0) * (1.0 - 0.6 * late),
            }
        })
        .collect();
    grains(SeqWave::Sine, 0.004, cloud)
}

/// High glints scattered over `span` seconds, tuned to the notes of the theme.
pub fn sparkle(v: &mut Vary, count: u32, from: f32, span: f32, octave: f32) -> Node {
    const HEAD: [f32; 5] = [74.0, 76.0, 81.0, 83.0, 86.0];
    let cloud: Vec<Grain> = (0..count)
        .map(|i| {
            let along = (i as f32 + v.unit() * 0.7) / count as f32;
            let note = HEAD[(v.unit() * HEAD.len() as f32) as usize % HEAD.len()];
            let hz = midi_hz(note + 12.0 * octave) * cents(v.range(-6.0, 6.0));
            Grain {
                at: from + span * along,
                secs: v.range(0.18, 0.4),
                from: hz,
                to: hz,
                gain: v.range(0.35, 1.0),
            }
        })
        .collect();
    grains(SeqWave::Sine, 0.003, cloud)
}

// --- Materials: (frequency, -60 dB time, level) ---

pub const FLAGSTONE: &[(f32, f32, f32)] = &[
    (196.0, 0.060, 1.0),
    (372.0, 0.050, 0.8),
    (815.0, 0.036, 0.5),
    (1_540.0, 0.026, 0.35),
    (2_620.0, 0.018, 0.2),
];

/// Hollow, grinding body of a stone guardian.
pub const STATUE: &[(f32, f32, f32)] = &[
    (148.0, 0.22, 1.0),
    (263.0, 0.18, 0.8),
    (431.0, 0.14, 0.7),
    (742.0, 0.10, 0.5),
    (1_265.0, 0.07, 0.35),
    (2_110.0, 0.045, 0.25),
];

pub const PEBBLES: &[(f32, f32, f32)] = &[
    (690.0, 0.030, 0.9),
    (1_120.0, 0.026, 1.0),
    (1_830.0, 0.020, 0.8),
    (2_950.0, 0.014, 0.5),
    (4_400.0, 0.010, 0.25),
];

/// Silver's sword. Inharmonic, long and bright, with nothing piercing around 3 kHz.
pub const BLADE: &[(f32, f32, f32)] = &[
    (1_178.0, 0.60, 0.7),
    (1_946.0, 0.75, 1.0),
    (2_731.0, 0.55, 0.55),
    (4_142.0, 0.50, 0.6),
    (5_688.0, 0.38, 0.4),
    (7_415.0, 0.25, 0.22),
];

pub const PLATE: &[(f32, f32, f32)] = &[
    (232.0, 0.34, 1.0),
    (418.0, 0.40, 0.9),
    (663.0, 0.34, 0.8),
    (1_087.0, 0.28, 0.6),
    (1_723.0, 0.22, 0.45),
    (2_870.0, 0.15, 0.3),
];

/// Thin shaped plate strapped to a leg.
pub const GREAVE: &[(f32, f32, f32)] = &[
    (912.0, 0.050, 0.6),
    (1_640.0, 0.060, 1.0),
    (2_470.0, 0.048, 0.7),
    (3_890.0, 0.036, 0.45),
    (5_620.0, 0.024, 0.25),
];

pub const GLASS: &[(f32, f32, f32)] = &[
    (1_244.0, 0.50, 0.8),
    (2_093.0, 0.55, 1.0),
    (3_322.0, 0.42, 0.7),
    (4_870.0, 0.30, 0.45),
    (6_710.0, 0.20, 0.25),
];
