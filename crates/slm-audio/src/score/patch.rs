//! The orchestra: how each instrument of the score is built from `tono` voices.
//!
//! No patch is a bare oscillator. Sustained instruments are small sections (detuned, panned and
//! slightly late against each other, each with its own vibrato), plucked ones pair a string model
//! with a tuned body, percussion drives resonator banks. Room sound is added live by the mixer.

use tono_core::dsl::{
    Adsr, AutoCurve, AutoLane, AutoPoint, AutoTarget, BassKnobs, FmKnobs, KitStyle, Node,
    NoiseColor, PianoKnobs, PluckKnobs, SeqNote, SeqWave, Sf2Knobs, Track, Value,
};

use super::notation::{BAR, Ev};
use crate::synth::{PINK, Shaping, WHITE, cents, lfo, midi_hz, mix, slide};

/// Frames per second of every stem. Nothing in the score lives above 14 kHz.
pub const MUSIC_RATE: u32 = 32_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Patch {
    /// Slow warm string pad.
    Pad,
    /// Glassy, airy pad for open sky.
    Air,
    /// Full legato section with vibrato.
    Strings,
    /// Violins in octaves carrying a tune.
    Violins,
    /// Solo cello colour.
    Cello,
    /// Short bowed low strings.
    Spiccato,
    /// Fast repeated high strings.
    Tremolo,
    /// Mellow French horns.
    Horns,
    /// Wide low brass that opens with velocity.
    Brass,
    /// Short brass accent.
    Stab,
    ChoirAh,
    ChoirOo,
    Harp,
    /// Dry plucked strings.
    Pizzicato,
    /// Clear bell with a long hum.
    Bell,
    /// Small glass chime.
    Glass,
    Flute,
    /// Rounder, breathier whistle used alone in the ruins.
    Ocarina,
    Bass,
    Sub,
    /// Muted, dark repeated pluck: the stealth pulse.
    Mute,
    Taiko,
    /// Smaller, higher taiko.
    TaikoHigh,
    Timpani,
    FrameDrum,
    Shaker,
    Snare,
    /// Struck iron.
    Anvil,
    Cymbal,
    /// Reversed cymbal: the hit is where the swell ends.
    Riser,
    Ticks,
}

impl Patch {
    /// Instruments without anything above 6 kHz are synthesised at half rate, for half the cost.
    fn dark(self) -> bool {
        use Patch::*;
        matches!(
            self,
            Pad | Air | Cello | Horns | ChoirOo | Ocarina | Bass | Sub | Mute | Timpani
        )
    }

    pub fn sample_rate(self) -> u32 {
        if self.dark() {
            MUSIC_RATE / 2
        } else {
            MUSIC_RATE
        }
    }
}

#[derive(Clone, Debug)]
pub struct Part {
    pub patch: Patch,
    pub notes: Vec<Ev>,
    pub gain: f32,
    pub pan: f32,
    /// Volume ride: `(bar, level)` breakpoints.
    pub ride: Vec<(f32, f32)>,
}

pub fn part(patch: Patch, gain: f32, notes: Vec<Ev>) -> Part {
    Part {
        patch,
        notes,
        gain,
        pan: 0.0,
        ride: Vec::new(),
    }
}

impl Part {
    pub fn pan(mut self, pan: f32) -> Self {
        self.pan = pan;
        self
    }

    pub fn ride(mut self, points: &[(f32, f32)]) -> Self {
        self.ride = points.to_vec();
        self
    }

    /// `step` is the length of a sixteenth in frames.
    pub fn tracks(&self, step: u32, tag: usize) -> Vec<Track> {
        let voice = Voice {
            notes: &self.notes,
            step_secs: step as f32 / MUSIC_RATE as f32,
        };
        let mut tracks: Vec<Track> = layers(self.patch, &voice)
            .into_iter()
            .enumerate()
            .map(
                |(
                    i,
                    Layer {
                        node,
                        gain,
                        pan,
                        late,
                    },
                )| Track {
                    id: Some(format!("{:?}_{tag}_{i}", self.patch).to_lowercase()),
                    node,
                    pan: (pan + self.pan).clamp(-1.0, 1.0),
                    gain: gain * self.gain,
                    at: late,
                    mute: false,
                    automation: Vec::new(),
                    sidechain: None,
                    bus: None,
                    sends: Vec::new(),
                },
            )
            .collect();
        if !self.ride.is_empty() {
            let bar_secs = (step * BAR) as f32 / MUSIC_RATE as f32;
            for track in &mut tracks {
                let points = self.ride.iter().map(|&(bar, v)| AutoPoint {
                    t: bar * bar_secs,
                    v: v * track.gain,
                });
                track.automation.push(AutoLane {
                    target: AutoTarget::Gain,
                    curve: AutoCurve::Linear,
                    points: points.collect(),
                });
            }
        }
        tracks
    }
}

struct Layer {
    node: Node,
    gain: f32,
    pan: f32,
    /// Seconds behind the beat; spreads the attacks of a section.
    late: f32,
}

fn layer(gain: f32, pan: f32, late: f32, node: Node) -> Layer {
    Layer {
        node,
        gain,
        pan,
        late,
    }
}

struct Voice<'a> {
    notes: &'a [Ev],
    /// Seconds per sixteenth.
    step_secs: f32,
}

#[derive(Clone, Copy)]
struct Tone {
    env: Adsr,
    detune: f32,
    /// Vibrato depth in cents and rate in Hz.
    vibrato: (f32, f32),
    octave: i32,
    humanize: f32,
    fm: (f32, f32, f32),
    bass: Option<BassKnobs>,
    pluck: Option<PluckKnobs>,
    kit: KitStyle,
}

fn tone(a: f32, d: f32, s: f32, r: f32) -> Tone {
    Tone {
        env: Adsr::new(a, d, s, r),
        detune: 0.0,
        vibrato: (0.0, 0.0),
        octave: 0,
        humanize: 0.25,
        fm: (1.0, 0.0, 0.2),
        bass: None,
        pluck: None,
        kit: KitStyle::Classic,
    }
}

impl Tone {
    fn detune(mut self, c: f32) -> Self {
        self.detune = c;
        self
    }
    fn vibrato(mut self, depth: f32, rate: f32) -> Self {
        self.vibrato = (depth, rate);
        self
    }
    fn octave(mut self, o: i32) -> Self {
        self.octave = o;
        self
    }
    fn tight(mut self) -> Self {
        self.humanize = 0.12;
        self
    }
    fn fm(mut self, ratio: f32, index: f32, strike: f32) -> Self {
        self.fm = (ratio, index, strike);
        self
    }
    fn bass(mut self, knobs: BassKnobs) -> Self {
        self.bass = Some(knobs);
        self
    }
    fn pluck(mut self, decay: f32, body: f32, pick: f32, tone: f32) -> Self {
        self.pluck = Some(PluckKnobs {
            pluck_decay: decay,
            pluck_body: body,
            pluck_pick: pick,
            pluck_tone: tone,
        });
        self
    }
}

impl Voice<'_> {
    fn play(&self, wave: SeqWave, t: Tone) -> Node {
        self.play_with(wave, t, |midi| {
            let hz = midi_hz(midi as f32 + 12.0 * t.octave as f32) * cents(t.detune);
            let (depth, rate) = t.vibrato;
            if depth > 0.0 {
                lfo(hz, hz * (cents(depth) - 1.0), rate)
            } else {
                hz.into()
            }
        })
    }

    /// A drum voice: every hit glides from `from` down to `to`.
    fn drop(&self, from: f32, to: f32, secs: f32, t: Tone) -> Node {
        self.play_with(SeqWave::Sine, t, |_| slide(from, to, secs))
    }

    /// Filtered noise bursts, usually to excite a resonator bank.
    fn burst(&self, t: Tone) -> Node {
        self.play_with(SeqWave::Noise, t, |_| 440.0.into())
    }

    fn kit(&self, gm: i32, kit: KitStyle) -> Node {
        let t = Tone {
            kit,
            ..tone(0.001, 0.0, 1.0, 0.05).tight()
        };
        self.play_with(SeqWave::Kit, t, |_| midi_hz(gm as f32).into())
    }

    /// In `tono` a note is silent at the end of its length, so notes are written longer by their
    /// release: they reach their full value and overlap the next one, like a player would. Notes
    /// too short for the attack get a quicker one, in a sequence of their own.
    fn play_with(&self, wave: SeqWave, t: Tone, pitch: impl Fn(i32) -> Value) -> Node {
        let release_steps = (t.env.r / self.step_secs).ceil() as u32;
        let mut groups: Vec<(f32, Vec<SeqNote>)> = Vec::new();
        for e in self.notes {
            let secs = e.len as f32 * self.step_secs;
            let shrink = (0.6 * secs / (t.env.a + t.env.d).max(1e-4)).min(1.0);
            let note = SeqNote {
                step: e.step,
                len: e.len + release_steps,
                pitch: pitch(e.midi),
                gain: e.vel,
            };
            match groups.iter_mut().find(|(k, _)| *k == shrink) {
                Some((_, notes)) => notes.push(note),
                None => groups.push((shrink, vec![note])),
            }
        }
        let mut sequences: Vec<Node> = groups
            .into_iter()
            .map(|(shrink, notes)| {
                let env = Adsr {
                    a: t.env.a * shrink,
                    d: t.env.d * shrink,
                    ..t.env
                };
                self.sequence(wave, t, env, notes)
            })
            .collect();
        if sequences.len() == 1 {
            sequences.remove(0)
        } else {
            mix(sequences)
        }
    }

    fn sequence(&self, wave: SeqWave, t: Tone, env: Adsr, notes: Vec<SeqNote>) -> Node {
        Node::Seq {
            bpm: 15.0 / self.step_secs,
            tempo_map: Vec::new(),
            steps_per_beat: 4,
            wave,
            duty: 0.5.into(),
            fm: FmKnobs {
                fm_ratio: t.fm.0,
                fm_index: t.fm.1,
                fm_strike: t.fm.2,
            },
            pluck: t.pluck.unwrap_or_default(),
            piano: PianoKnobs::default(),
            kit: t.kit,
            bass: t.bass.unwrap_or_default(),
            sf2: Sf2Knobs::default(),
            swing: 0.0,
            humanize: t.humanize,
            env,
            notes,
        }
    }

    /// The same notes held for at least `steps`, so struck and plucked sounds ring out.
    fn ringing(&self, steps: u32) -> Vec<Ev> {
        self.notes
            .iter()
            .map(|e| Ev {
                len: e.len.max(steps),
                ..*e
            })
            .collect()
    }
}

/// Percussion body: a burst of noise into tuned resonators. Dark noise models a padded beater.
fn skin(v: &Voice, color: NoiseColor, hit: f32, partials: &[(f32, f32, f32)]) -> Node {
    let burst = v.burst(tone(0.001, hit, 0.0, 0.005).tight());
    let burst = if color == WHITE {
        burst
    } else {
        burst.lp(1_800.0, 0.6)
    };
    burst.ring(partials)
}

/// Resonances of an open vowel.
const AH: &[(f32, f32, f32)] = &[
    (640.0, 0.030, 1.0),
    (1_080.0, 0.026, 0.62),
    (2_550.0, 0.020, 0.20),
    (3_350.0, 0.016, 0.10),
];
const OO: &[(f32, f32, f32)] = &[
    (330.0, 0.034, 1.0),
    (760.0, 0.028, 0.35),
    (2_300.0, 0.020, 0.05),
];

fn layers(patch: Patch, v: &Voice) -> Vec<Layer> {
    use SeqWave::*;
    match patch {
        Patch::Pad => {
            let t = tone(0.9, 0.0, 1.0, 1.4).vibrato(3.0, 4.3);
            vec![
                layer(
                    0.42,
                    -0.75,
                    0.00,
                    v.play(Sawtooth, t.detune(-8.0)).lp(1_250.0, 0.5),
                ),
                layer(
                    0.42,
                    0.75,
                    0.03,
                    v.play(Sawtooth, t.detune(7.0))
                        .lp(lfo(1_400.0, 260.0, 0.07), 0.5),
                ),
                layer(
                    0.50,
                    0.0,
                    0.01,
                    v.play(Strings, t.vibrato(4.0, 4.9)).lp(1_000.0, 0.5),
                ),
            ]
        }
        Patch::Air => {
            let t = tone(1.2, 0.0, 1.0, 1.8).vibrato(5.0, 4.6);
            let glass = tone(0.8, 0.0, 1.0, 1.6).fm(2.0, 0.55, 9.0);
            vec![
                layer(
                    0.30,
                    -0.8,
                    0.0,
                    v.play(Sawtooth, t.detune(-10.0))
                        .hp(260.0, 0.6)
                        .lp(2_600.0, 0.5),
                ),
                layer(
                    0.30,
                    0.8,
                    0.05,
                    v.play(Sawtooth, t.detune(9.0))
                        .hp(260.0, 0.6)
                        .lp(3_000.0, 0.5),
                ),
                layer(
                    0.36,
                    0.1,
                    0.02,
                    v.play(Strings, t.vibrato(6.0, 5.2))
                        .hp(260.0, 0.6)
                        .lp(2_200.0, 0.5),
                ),
                layer(0.40, -0.1, 0.0, v.play(Fm, glass).tremolo(0.31, 0.35)),
            ]
        }
        Patch::Strings => {
            let t = tone(0.16, 0.0, 1.0, 0.45).vibrato(7.0, 5.3);
            vec![
                layer(
                    0.5,
                    -0.7,
                    0.000,
                    v.play(Strings, t.detune(-5.0))
                        .hp(110.0, 0.6)
                        .peak(480.0, 0.9, 2.0),
                ),
                layer(
                    0.5,
                    0.1,
                    0.014,
                    v.play(Strings, t.vibrato(8.0, 4.8))
                        .hp(110.0, 0.6)
                        .lp(3_800.0, 0.6),
                ),
                layer(
                    0.5,
                    0.7,
                    0.022,
                    v.play(Strings, t.detune(6.0).vibrato(6.0, 5.8))
                        .hp(110.0, 0.6),
                ),
            ]
        }
        Patch::Violins => {
            let t = tone(0.11, 0.0, 1.0, 0.35).vibrato(11.0, 5.6);
            vec![
                layer(
                    0.52,
                    -0.5,
                    0.0,
                    v.play(Strings, t.detune(-4.0))
                        .hp(220.0, 0.6)
                        .peak(2_700.0, 0.8, 2.5),
                ),
                layer(
                    0.46,
                    0.45,
                    0.012,
                    v.play(Strings, t.detune(5.0).vibrato(9.0, 5.1))
                        .hp(220.0, 0.6),
                ),
                layer(
                    0.30,
                    0.0,
                    0.02,
                    v.play(Strings, t.octave(1).vibrato(9.0, 5.9))
                        .lp(4_200.0, 0.5),
                ),
            ]
        }
        Patch::Cello => {
            let t = tone(0.13, 0.0, 1.0, 0.4).vibrato(9.0, 4.9);
            vec![
                layer(
                    0.62,
                    -0.08,
                    0.0,
                    v.play(Strings, t)
                        .peak(260.0, 1.0, 3.0)
                        .peak(900.0, 1.2, 2.0)
                        .lp(2_600.0, 0.6),
                ),
                layer(
                    0.30,
                    0.12,
                    0.015,
                    v.play(Sawtooth, t.detune(4.0).vibrato(8.0, 5.3))
                        .lp(900.0, 0.7),
                ),
                // Bow noise at the start of each stroke.
                layer(
                    0.05,
                    0.0,
                    0.0,
                    v.burst(tone(0.02, 0.16, 0.12, 0.1)).bp(2_100.0, 0.8),
                ),
            ]
        }
        Patch::Spiccato => {
            let knobs = BassKnobs {
                bass_cutoff: 260.0,
                bass_env: 900.0,
                bass_env_vel: 2_100.0,
                bass_decay: 0.055,
                bass_body: 0.85,
                bass_sub: 0.22,
                bass_body_decay: 0.34,
                ..BassKnobs::default()
            };
            let t = tone(0.006, 0.0, 1.0, 0.05).bass(knobs).tight();
            vec![
                layer(
                    0.6,
                    -0.45,
                    0.000,
                    v.play(Bass, t.detune(-6.0)).peak(330.0, 1.0, 2.5),
                ),
                layer(
                    0.6,
                    0.45,
                    0.008,
                    v.play(Bass, t.detune(7.0)).peak(520.0, 1.0, 2.5),
                ),
                layer(
                    0.10,
                    0.0,
                    0.0,
                    v.burst(tone(0.002, 0.035, 0.0, 0.01).tight())
                        .bp(1_900.0, 0.7),
                ),
            ]
        }
        Patch::Tremolo => {
            let t = tone(0.012, 0.05, 0.75, 0.05).tight();
            vec![
                layer(
                    0.5,
                    -0.6,
                    0.000,
                    v.play(Sawtooth, t.detune(-7.0))
                        .hp(280.0, 0.6)
                        .lp(3_600.0, 0.6),
                ),
                layer(
                    0.5,
                    0.6,
                    0.007,
                    v.play(Sawtooth, t.detune(8.0))
                        .hp(280.0, 0.6)
                        .lp(3_200.0, 0.6),
                ),
            ]
        }
        Patch::Horns => {
            let t = tone(0.07, 0.0, 1.0, 0.32).vibrato(3.0, 4.6);
            vec![
                layer(
                    0.55,
                    -0.35,
                    0.000,
                    v.play(Brass, t.detune(-4.0))
                        .lp(1_350.0, 0.6)
                        .peak(420.0, 0.8, 3.0),
                ),
                layer(
                    0.55,
                    0.25,
                    0.016,
                    v.play(Brass, t.detune(4.0)).lp(1_600.0, 0.6),
                ),
                layer(0.26, 0.0, 0.01, v.play(Triangle, t).lp(900.0, 0.6)),
            ]
        }
        Patch::Brass => {
            let t = tone(0.035, 0.0, 1.0, 0.2);
            vec![
                layer(
                    0.5,
                    -0.45,
                    0.000,
                    v.play(Brass, t.detune(-5.0)).drive(1.5).lp(3_000.0, 0.6),
                ),
                layer(
                    0.5,
                    0.45,
                    0.009,
                    v.play(Brass, t.detune(5.0)).drive(1.5).lp(2_700.0, 0.6),
                ),
                layer(
                    0.38,
                    0.0,
                    0.004,
                    v.play(Brass, t.octave(-1)).lp(1_100.0, 0.6),
                ),
            ]
        }
        Patch::Stab => {
            let t = tone(0.008, 0.34, 0.12, 0.12).tight();
            vec![
                layer(
                    0.55,
                    -0.4,
                    0.000,
                    v.play(Brass, t.detune(-6.0)).drive(1.9).lp(3_400.0, 0.7),
                ),
                layer(
                    0.55,
                    0.4,
                    0.006,
                    v.play(Brass, t.detune(6.0)).drive(1.9).lp(3_000.0, 0.7),
                ),
                layer(0.45, 0.0, 0.0, v.play(Brass, t.octave(-1)).lp(1_000.0, 0.7)),
            ]
        }
        Patch::ChoirAh => choir(v, AH, 0.28),
        Patch::ChoirOo => choir(v, OO, 0.5),
        Patch::Harp => {
            let ringing = Voice {
                notes: &v.ringing(10),
                step_secs: v.step_secs,
            };
            let knobs = BassKnobs {
                bass_cutoff: 420.0,
                bass_env: 1_500.0,
                bass_env_vel: 2_600.0,
                bass_decay: 0.10,
                bass_body: 0.55,
                bass_sub: 0.42,
                bass_body_decay: 0.75,
                ..BassKnobs::default()
            };
            let body = tone(0.002, 0.0, 1.0, 0.5).bass(knobs);
            let string = tone(0.001, 0.0, 1.0, 0.5).pluck(0.997, 0.25, 0.15, -0.12);
            vec![
                layer(0.72, -0.12, 0.0, ringing.play(Bass, body)),
                layer(
                    0.26,
                    0.22,
                    0.0,
                    ringing.play(Pluck, string).hp(180.0, 0.6).lp(6_500.0, 0.6),
                ),
            ]
        }
        Patch::Pizzicato => {
            let knobs = BassKnobs {
                bass_cutoff: 300.0,
                bass_env: 1_100.0,
                bass_env_vel: 1_900.0,
                bass_decay: 0.045,
                bass_body: 0.6,
                bass_sub: 0.5,
                bass_body_decay: 0.19,
                ..BassKnobs::default()
            };
            let t = tone(0.003, 0.0, 1.0, 0.08).bass(knobs);
            let ringing = Voice {
                notes: &v.ringing(4),
                step_secs: v.step_secs,
            };
            vec![
                layer(0.62, -0.3, 0.0, ringing.play(Bass, t.detune(-4.0))),
                layer(
                    0.62,
                    0.3,
                    0.011,
                    ringing.play(Bass, t.detune(5.0)).peak(700.0, 1.0, 2.0),
                ),
            ]
        }
        Patch::Bell => {
            let ringing = Voice {
                notes: &v.ringing(8),
                step_secs: v.step_secs,
            };
            vec![
                layer(
                    0.7,
                    0.1,
                    0.0,
                    ringing
                        .play(Bell, tone(0.002, 0.0, 1.0, 1.6))
                        .lp(5_200.0, 0.6),
                ),
                layer(
                    0.22,
                    -0.2,
                    0.0,
                    ringing.play(Sine, tone(0.004, 2.2, 0.0, 0.5).detune(3.0)),
                ),
            ]
        }
        Patch::Glass => {
            let ringing = Voice {
                notes: &v.ringing(14),
                step_secs: v.step_secs,
            };
            let t = tone(0.002, 1.5, 0.0, 0.3).fm(3.52, 1.6, 0.30);
            vec![
                layer(0.5, -0.35, 0.0, ringing.play(Fm, t).lp(7_000.0, 0.6)),
                layer(
                    0.28,
                    0.4,
                    0.004,
                    ringing
                        .play(Fm, t.detune(5.0).fm(2.0, 0.8, 0.2))
                        .lp(6_000.0, 0.6),
                ),
            ]
        }
        Patch::Flute => {
            let t = tone(0.07, 0.0, 1.0, 0.24);
            vec![
                layer(0.58, 0.05, 0.0, v.play(Flute, t)),
                // The bare flute voice is almost a sine; a soft FM reed gives it an edge.
                layer(
                    0.34,
                    -0.1,
                    0.0,
                    v.play(Fm, t.fm(1.0, 1.5, 6.0).vibrato(8.0, 5.4))
                        .hp(700.0, 0.6)
                        .lp(5_500.0, 0.6),
                ),
                layer(
                    0.055,
                    0.1,
                    0.0,
                    v.burst(tone(0.03, 0.12, 0.30, 0.2)).bp(3_200.0, 0.6),
                ),
            ]
        }
        Patch::Ocarina => {
            let t = tone(0.09, 0.0, 1.0, 0.35);
            vec![
                layer(0.66, 0.0, 0.0, v.play(Flute, t).lp(2_600.0, 0.6)),
                layer(
                    0.16,
                    0.12,
                    0.0,
                    v.play(Triangle, t.vibrato(9.0, 5.2)).lp(1_800.0, 0.6),
                ),
                layer(
                    0.05,
                    -0.1,
                    0.0,
                    v.burst(tone(0.05, 0.2, 0.35, 0.3)).bp(1_700.0, 0.7),
                ),
            ]
        }
        Patch::Bass => {
            let knobs = BassKnobs {
                bass_body_decay: 3.0,
                bass_sub: 0.6,
                ..BassKnobs::default()
            };
            vec![
                layer(
                    0.8,
                    0.0,
                    0.0,
                    v.play(Bass, tone(0.01, 0.0, 1.0, 0.12).bass(knobs).tight()),
                ),
                layer(
                    0.25,
                    0.0,
                    0.01,
                    v.play(Strings, tone(0.05, 0.0, 1.0, 0.2).detune(5.0))
                        .lp(700.0, 0.6),
                ),
            ]
        }
        Patch::Sub => vec![
            layer(0.85, 0.0, 0.0, v.play(Sine, tone(0.35, 0.0, 1.0, 0.9))),
            layer(
                0.22,
                0.0,
                0.0,
                v.play(Triangle, tone(0.5, 0.0, 1.0, 0.9).octave(1))
                    .lp(420.0, 0.6),
            ),
        ],
        Patch::Mute => {
            let knobs = BassKnobs {
                bass_cutoff: 170.0,
                bass_env: 380.0,
                bass_env_vel: 620.0,
                bass_decay: 0.05,
                bass_body: 0.8,
                bass_sub: 0.55,
                bass_body_decay: 0.16,
                ..BassKnobs::default()
            };
            let t = tone(0.004, 0.0, 1.0, 0.05).bass(knobs).tight();
            vec![
                layer(0.7, -0.25, 0.0, v.play(Bass, t.detune(-5.0))),
                layer(0.7, 0.25, 0.009, v.play(Bass, t.detune(5.0))),
            ]
        }
        Patch::Taiko => {
            let long = Voice {
                notes: &v.ringing(7),
                step_secs: v.step_secs,
            };
            vec![
                layer(
                    0.80,
                    0.0,
                    0.0,
                    long.drop(126.0, 64.0, 0.06, tone(0.001, 0.40, 0.0, 0.02).tight())
                        .drive(1.6),
                ),
                layer(
                    0.70,
                    -0.2,
                    0.0,
                    skin(
                        &long,
                        PINK,
                        0.030,
                        &[
                            (98.0, 0.42, 0.8),
                            (156.0, 0.34, 0.9),
                            (231.0, 0.24, 0.8),
                            (352.0, 0.16, 0.6),
                            (540.0, 0.10, 0.4),
                        ],
                    ),
                ),
                layer(
                    0.42,
                    0.2,
                    0.0,
                    long.burst(tone(0.001, 0.050, 0.0, 0.01).tight())
                        .lp(3_400.0, 0.6)
                        .hp(420.0, 0.6),
                ),
            ]
        }
        Patch::TaikoHigh => {
            let long = Voice {
                notes: &v.ringing(4),
                step_secs: v.step_secs,
            };
            vec![
                layer(
                    0.60,
                    0.1,
                    0.0,
                    long.drop(210.0, 116.0, 0.05, tone(0.001, 0.26, 0.0, 0.02).tight())
                        .drive(1.3),
                ),
                layer(
                    0.45,
                    -0.1,
                    0.0,
                    skin(
                        &long,
                        PINK,
                        0.018,
                        &[(182.0, 0.24, 1.0), (301.0, 0.17, 0.7), (455.0, 0.11, 0.45)],
                    ),
                ),
                layer(
                    0.42,
                    0.0,
                    0.0,
                    long.burst(tone(0.001, 0.030, 0.0, 0.01).tight())
                        .bp(2_100.0, 0.5),
                ),
            ]
        }
        Patch::Timpani => {
            // Two tuned kettles would be more flexible; the score only ever needs D and A.
            let kettle = |hz: f32, notes: Vec<Ev>| {
                let v = Voice {
                    notes: &notes,
                    step_secs: v.step_secs,
                };
                skin(
                    &v,
                    PINK,
                    0.05,
                    &[
                        (hz, 1.5, 1.0),
                        (hz * 1.504, 1.0, 0.65),
                        (hz * 1.98, 0.8, 0.45),
                        (hz * 2.44, 0.5, 0.25),
                    ],
                )
            };
            let (tonic, fifth): (Vec<Ev>, Vec<Ev>) = v
                .notes
                .iter()
                .map(|e| Ev {
                    len: e.len.max(4),
                    ..*e
                })
                .partition(|e| e.midi % 12 == 2);
            let mut out = Vec::new();
            if !tonic.is_empty() {
                out.push(layer(0.9, -0.2, 0.0, kettle(73.42, tonic)));
            }
            if !fifth.is_empty() {
                out.push(layer(0.9, 0.2, 0.0, kettle(110.0, fifth)));
            }
            out
        }
        Patch::FrameDrum => {
            let long = Voice {
                notes: &v.ringing(4),
                step_secs: v.step_secs,
            };
            vec![
                layer(
                    0.7,
                    -0.1,
                    0.0,
                    long.drop(150.0, 88.0, 0.05, tone(0.002, 0.30, 0.0, 0.02)),
                ),
                layer(
                    0.4,
                    0.15,
                    0.0,
                    skin(
                        &long,
                        PINK,
                        0.02,
                        &[(131.0, 0.3, 1.0), (248.0, 0.16, 0.5), (402.0, 0.1, 0.3)],
                    ),
                ),
                layer(
                    0.08,
                    0.2,
                    0.0,
                    long.burst(tone(0.002, 0.05, 0.0, 0.01)).bp(3_400.0, 0.8),
                ),
            ]
        }
        Patch::Shaker => vec![
            layer(
                0.5,
                0.35,
                0.0,
                v.burst(tone(0.018, 0.06, 0.0, 0.01)).bp(5_600.0, 0.9),
            ),
            layer(
                0.3,
                -0.3,
                0.006,
                v.burst(tone(0.022, 0.05, 0.0, 0.01)).bp(4_100.0, 1.0),
            ),
        ],
        Patch::Snare => {
            let long = Voice {
                notes: &v.ringing(3),
                step_secs: v.step_secs,
            };
            vec![
                layer(
                    0.5,
                    0.05,
                    0.0,
                    long.kit(38, KitStyle::Acoustic).lp(7_500.0, 0.6),
                ),
                layer(
                    0.4,
                    -0.1,
                    0.0,
                    skin(
                        &long,
                        PINK,
                        0.012,
                        &[(196.0, 0.18, 1.0), (341.0, 0.12, 0.6)],
                    ),
                ),
            ]
        }
        Patch::Anvil => {
            let long = Voice {
                notes: &v.ringing(6),
                step_secs: v.step_secs,
            };
            let iron = &[
                (587.0, 0.7, 0.5),
                (1_418.0, 0.55, 0.8),
                (2_236.0, 0.42, 0.7),
                (3_611.0, 0.3, 0.5),
                (5_170.0, 0.18, 0.3),
            ];
            vec![layer(0.8, 0.3, 0.0, skin(&long, WHITE, 0.003, iron))]
        }
        Patch::Cymbal => {
            let long = Voice {
                notes: &v.ringing(30),
                step_secs: v.step_secs,
            };
            vec![
                layer(
                    0.42,
                    -0.4,
                    0.0,
                    long.kit(49, KitStyle::Acoustic)
                        .hp(500.0, 0.6)
                        .high_shelf(7_500.0, -6.0),
                ),
                layer(
                    0.34,
                    0.4,
                    0.004,
                    long.kit(57, KitStyle::Acoustic)
                        .hp(900.0, 0.6)
                        .lp(7_000.0, 0.5),
                ),
            ]
        }
        Patch::Riser => vec![
            layer(
                0.5,
                -0.4,
                0.0,
                swell(v, 0.92, 0.04).hp(900.0, 0.6).lp(6_500.0, 0.5),
            ),
            layer(0.5, 0.4, 0.0, swell(v, 0.95, 0.03).bp(2_400.0, 0.5)),
        ],
        Patch::Ticks => {
            let t = tone(0.001, 0.02, 0.0, 0.004).tight();
            vec![
                layer(
                    0.5,
                    0.4,
                    0.0,
                    v.burst(t)
                        .ring(&[(2_350.0, 0.05, 1.0), (3_900.0, 0.03, 0.5)]),
                ),
                layer(
                    0.3,
                    -0.4,
                    0.003,
                    v.burst(t)
                        .ring(&[(1_720.0, 0.06, 1.0), (4_700.0, 0.03, 0.3)]),
                ),
            ]
        }
    }
}

/// Noise that rises over `portion` of the note and is cut at its end.
fn swell(v: &Voice, portion: f32, cut: f32) -> Node {
    let secs = v.notes.first().map_or(1.0, |e| e.len as f32 * v.step_secs);
    v.burst(tone(secs * portion, 0.0, 1.0, cut).tight())
}

fn choir(v: &Voice, vowel: &'static [(f32, f32, f32)], breath: f32) -> Vec<Layer> {
    let t = tone(0.32, 0.0, 1.0, 0.8);
    let singer = |wave: SeqWave, detune: f32, depth: f32, rate: f32| {
        v.play(wave, t.detune(detune).vibrato(depth, rate))
            .ring(vowel)
    };
    vec![
        layer(0.55, -0.65, 0.00, singer(SeqWave::Strings, -9.0, 12.0, 5.1)),
        layer(0.55, 0.65, 0.05, singer(SeqWave::Strings, 8.0, 11.0, 5.6)),
        layer(0.40, 0.0, 0.03, singer(SeqWave::Sawtooth, 0.0, 14.0, 4.7)),
        layer(
            0.05 * breath,
            0.0,
            0.0,
            v.burst(tone(0.3, 0.0, 1.0, 0.6)).bp(2_400.0, 0.5),
        ),
        layer(
            0.16,
            0.0,
            0.0,
            v.play(SeqWave::Sine, tone(0.4, 0.0, 1.0, 0.8).vibrato(8.0, 5.0)),
        ),
    ]
}
