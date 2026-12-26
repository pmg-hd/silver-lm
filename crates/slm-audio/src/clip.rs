//! Prepared audio: 16 bit buffers with guard frames for cubic interpolation.

use std::sync::OnceLock;

use rayon::prelude::*;
use tono_core::dsl::SoundDoc;
use tono_core::dsp::loudness_lufs_gated;
use tono_core::render::render_product;

use crate::dsp::pole;
use crate::score::areas::{STEM_ORDER, TITLE};
use crate::score::stingers::{Cue, RING_OUT, stinger};
use crate::score::{MUSIC_RATE, Stem};

/// Release tails longer than this are folded onto the start of a loop.
const FOLD_SECS: f32 = 2.4;

/// Frame `i` of the sound is stored at `i + 1`; one guard frame before and two after let the
/// interpolator read its four neighbours without bounds logic. Loops repeat, one-shots are silent
/// in the guards.
pub struct Clip {
    data: Box<[i16]>,
    channels: usize,
    frames: usize,
    /// Turns stored integers into calibrated amplitude.
    pub scale: f32,
}

impl Clip {
    pub fn stereo(left: &[f32], right: &[f32], gain: f32, looped: bool) -> Self {
        Self::build(&[left, right], gain, looped)
    }

    pub fn mono(samples: &[f32], gain: f32, looped: bool) -> Self {
        Self::build(&[samples], gain, looped)
    }

    fn build(planes: &[&[f32]], gain: f32, looped: bool) -> Self {
        let frames = planes[0].len();
        let peak = planes
            .iter()
            .flat_map(|p| p.iter())
            .fold(1e-6f32, |m, x| m.max(x.abs()));
        let to_int = 32_700.0 / peak;
        let mut data = Vec::with_capacity((frames + 3) * planes.len());
        let source = |i: isize| -> Option<usize> {
            if (0..frames as isize).contains(&i) {
                Some(i as usize)
            } else if looped {
                Some(i.rem_euclid(frames as isize) as usize)
            } else {
                None
            }
        };
        for i in -1..frames as isize + 2 {
            let at = source(i);
            for plane in planes {
                data.push(at.map_or(0, |i| (plane[i] * to_int).round() as i16));
            }
        }
        Self {
            data: data.into(),
            channels: planes.len(),
            frames,
            scale: gain / to_int,
        }
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    pub fn is_stereo(&self) -> bool {
        self.channels == 2
    }

    /// Stored samples, guards included.
    pub fn data(&self) -> &[i16] {
        &self.data
    }

    pub fn bytes(&self) -> usize {
        self.data.len() * 2
    }
}

/// Every stem and cue of the score. Slots are filled by a background thread and read by the audio
/// thread; reading an empty slot is a single atomic load.
pub struct ScoreBank {
    stems: Vec<OnceLock<Clip>>,
    halls: Vec<f32>,
    cues: Vec<OnceLock<Clip>>,
    cue_halls: Vec<f32>,
}

impl Default for ScoreBank {
    fn default() -> Self {
        Self {
            stems: STEM_ORDER.iter().map(|_| OnceLock::new()).collect(),
            halls: STEM_ORDER
                .iter()
                .map(|n| crate::score::areas::stem(n).hall)
                .collect(),
            cues: Cue::ALL.iter().map(|_| OnceLock::new()).collect(),
            cue_halls: Cue::ALL.iter().map(|c| stinger(*c).hall).collect(),
        }
    }
}

impl ScoreBank {
    pub fn index(name: &str) -> usize {
        STEM_ORDER
            .iter()
            .position(|n| *n == name)
            .expect("stem listed in STEM_ORDER")
    }

    pub fn stem(&self, index: usize) -> Option<&Clip> {
        self.stems[index].get()
    }

    pub fn hall(&self, index: usize) -> f32 {
        self.halls[index]
    }

    pub fn cue(&self, cue: Cue) -> Option<&Clip> {
        self.cues[cue as usize].get()
    }

    pub fn cue_hall(&self, cue: Cue) -> f32 {
        self.cue_halls[cue as usize]
    }

    pub fn bytes(&self) -> usize {
        self.stems
            .iter()
            .chain(&self.cues)
            .filter_map(|c| c.get())
            .map(Clip::bytes)
            .sum()
    }

    /// Renders what the title screen plays.
    pub fn prepare_title(&self, stop: &impl Fn() -> bool) {
        self.prepare_stems(TITLE.stems.iter().map(|(name, _)| Self::index(name)), stop);
    }

    /// Renders whatever is missing in the order the prologue needs it, until `stop` says otherwise.
    pub fn prepare_all(&self, stop: &impl Fn() -> bool) {
        // Cues that can sound early in the game go right after the ruins.
        let garden = Self::index("garden_air");
        self.prepare_stems(0..garden, stop);
        for cue in Cue::ALL {
            if stop() {
                return;
            }
            self.prepare_cue(cue);
        }
        self.prepare_stems(garden..STEM_ORDER.len(), stop);
    }

    fn prepare_stems(&self, indices: impl Iterator<Item = usize>, stop: &impl Fn() -> bool) {
        for index in indices {
            if stop() {
                return;
            }
            self.prepare_stem(index);
        }
    }

    pub fn prepare_stem(&self, index: usize) {
        let stem = crate::score::areas::stem(STEM_ORDER[index]);
        self.stems[index].get_or_init(|| render_loop(&stem));
    }

    pub fn prepare_cue(&self, cue: Cue) {
        self.cues[cue as usize].get_or_init(|| render_cue(&stinger(cue)));
    }
}

/// Instruments are independent, so they are synthesised in parallel and summed.
fn render_parts(stem: &Stem, tail: usize) -> (Vec<f32>, Vec<f32>) {
    let total = stem.frames() + tail;
    let sum = |mut a: (Vec<f32>, Vec<f32>), b: (Vec<f32>, Vec<f32>)| {
        a.0.iter_mut().zip(&b.0).for_each(|(x, y)| *x += y);
        a.1.iter_mut().zip(&b.1).for_each(|(x, y)| *x += y);
        a
    };
    let (mut left, mut right) = (0..stem.parts.len())
        .into_par_iter()
        .map(|i| render_stereo(&stem.part_doc(i, tail)))
        .reduce(|| (vec![0.0; total + 1], vec![0.0; total + 1]), sum);
    left.truncate(total);
    right.truncate(total);
    (left, right)
}

fn render_stereo(doc: &SoundDoc) -> (Vec<f32>, Vec<f32>) {
    let (left, right) = render_product(doc).into_stereo();
    if doc.sample_rate == MUSIC_RATE {
        (left, right)
    } else {
        (double(&left), double(&right))
    }
}

/// Doubles the sample rate: original samples stay, a windowed sinc fills in between them.
fn double(input: &[f32]) -> Vec<f32> {
    const REACH: usize = 10;
    let weights: [f32; REACH] = std::array::from_fn(|k| {
        let x = k as f32 + 0.5;
        let window = (std::f32::consts::FRAC_PI_2 * x / REACH as f32)
            .cos()
            .powi(2);
        (std::f32::consts::PI * x).sin() / (std::f32::consts::PI * x) * window
    });
    let gain = 0.5 / weights.iter().sum::<f32>();
    let padded: Vec<f32> = std::iter::repeat_n(0.0, REACH - 1)
        .chain(input.iter().copied())
        .chain(std::iter::repeat_n(0.0, REACH))
        .collect();
    let mut out = Vec::with_capacity(input.len() * 2);
    for around in padded.windows(REACH * 2) {
        out.push(around[REACH - 1]);
        let between: f32 = (0..REACH)
            .map(|k| weights[k] * (around[REACH - 1 - k] + around[REACH + k]))
            .sum();
        out.push(between * gain);
    }
    out
}

fn render_loop(stem: &Stem) -> Clip {
    let tail = (FOLD_SECS * MUSIC_RATE as f32) as usize;
    let (mut left, mut right) = render_parts(stem, tail);
    let frames = stem.frames();
    for plane in [&mut left, &mut right] {
        for i in 0..tail {
            plane[i] += plane[frames + i] * fold_fade(i, tail);
        }
        plane.truncate(frames);
        voice_orchestra(plane, true);
    }
    let gain = gain_for(&left, &right, stem.lufs);
    Clip::stereo(&left, &right, gain, true)
}

/// The orchestra's place in the mix: less of the crowded low mids, more air on top. Leaves room
/// for impacts below and keeps plucked strings sparkling.
fn voice_orchestra(samples: &mut [f32], looped: bool) {
    let rate = MUSIC_RATE as f32;
    let (mud_low, mud_high) = (pole(130.0, rate), pole(420.0, rate));
    let air = pole(3_000.0, rate);
    let (mut low, mut lower_mid, mut dark) = (0.0, 0.0, 0.0);
    let mut shape = |x: f32| {
        low += (x - low) * mud_low;
        lower_mid += (x - lower_mid) * mud_high;
        let y = x - 0.30 * (lower_mid - low);
        dark += (y - dark) * air;
        y + 0.55 * (y - dark)
    };
    if looped {
        // The start of a loop continues its end, for the filters too.
        let settle = samples.len().saturating_sub(4_000);
        for x in &samples[settle..] {
            shape(*x);
        }
    }
    for x in samples {
        *x = shape(*x);
    }
}

/// Lets anything still ringing at the end of the fold window fade instead of stopping.
fn fold_fade(i: usize, tail: usize) -> f32 {
    let left = 1.0 - i as f32 / tail as f32;
    (left * 4.0).min(1.0)
}

fn render_cue(stem: &Stem) -> Clip {
    let tail = (RING_OUT * MUSIC_RATE as f32) as usize;
    let (mut left, mut right) = render_parts(stem, tail);
    let total = left.len();
    let fade = MUSIC_RATE as usize;
    for plane in [&mut left, &mut right] {
        for (i, x) in plane[total - fade..].iter_mut().enumerate() {
            *x *= 1.0 - i as f32 / fade as f32;
        }
        voice_orchestra(plane, false);
    }
    let gain = gain_for(&left, &right, stem.lufs);
    Clip::stereo(&left, &right, gain, false)
}

fn gain_for(left: &[f32], right: &[f32], lufs: f32) -> f32 {
    let measured = loudness_lufs_gated(&[left, right], MUSIC_RATE);
    10f32.powf((lufs - measured) / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubling_keeps_a_tone_clean() {
        let tone = |rate: f32, n: usize| -> Vec<f32> {
            (0..n)
                .map(|i| (std::f32::consts::TAU * 3_000.0 * i as f32 / rate).sin())
                .collect()
        };
        let doubled = double(&tone(16_000.0, 800));
        let ideal = tone(32_000.0, 1_600);
        let worst = (100..1_500)
            .map(|i| (doubled[i] - ideal[i]).abs())
            .fold(0.0, f32::max);
        assert_eq!(doubled.len(), 1_600);
        assert!(worst < 0.01, "error {worst}");
    }

    #[test]
    fn loop_guards_wrap_and_shot_guards_are_silent() {
        let ramp: Vec<f32> = (1..=8).map(|i| i as f32 / 8.0).collect();
        let looped = Clip::mono(&ramp, 1.0, true);
        let at = |c: &Clip, i: usize| c.data()[i] as f32 * c.scale;
        assert!((at(&looped, 0) - 1.0).abs() < 1e-3);
        assert!((at(&looped, 9) - 0.125).abs() < 1e-3);
        let shot = Clip::mono(&ramp, 1.0, false);
        assert_eq!((shot.data()[0], shot.data()[9], shot.data()[10]), (0, 0, 0));
    }
}
