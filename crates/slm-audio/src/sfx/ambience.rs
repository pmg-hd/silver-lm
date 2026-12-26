//! Endless sounds. They are rendered a little too long and the surplus is faded into the start.

use super::recipe::*;
use super::{Ambience, average_level, db};
use crate::clip::Clip;
use crate::synth::*;

/// Seconds shared by the end and the beginning of a loop.
const SEAM: f32 = 0.6;

/// Crossfades the last [`SEAM`] seconds into the first ones. Noise needs constant power; steady
/// tones that complete whole cycles in the loop need constant amplitude.
pub fn close_loop(samples: &mut Vec<f32>, rate: u32, tonal: bool) {
    let seam = (SEAM * rate as f32) as usize;
    let frames = samples.len() - seam;
    for i in 0..seam {
        let t = (i as f32 + 0.5) / seam as f32;
        let (fade_in, fade_out) = if tonal {
            (t, 1.0 - t)
        } else {
            (t.sqrt(), (1.0 - t).sqrt())
        };
        samples[i] = samples[i] * fade_in + samples[frames + i] * fade_out;
    }
    samples.truncate(frames);
}

pub fn render(bed: Ambience, rate: u32) -> Clip {
    let side = |seed: u32| {
        let mut vary = Vary::new(1_000 + bed as u32, seed);
        let fx = match bed {
            Ambience::Wind => wind(&mut vary),
            Ambience::Underwater => underwater(&mut vary),
            Ambience::Abyss => abyss(&mut vary),
            Ambience::Waterfall => waterfall(),
            Ambience::Core => core(),
        };
        let tonal = fx.tonal;
        let mut samples = fx.render(rate, &mut vary);
        close_loop(&mut samples, rate, tonal);
        samples
    };
    let level = match bed {
        Ambience::Wind => -28.0,
        Ambience::Underwater => -28.0,
        Ambience::Abyss => -27.0,
        Ambience::Waterfall => -21.0,
        Ambience::Core => -31.5,
    };
    let left = side(0);
    let gain = db(level) / average_level(&left, rate);
    match bed {
        Ambience::Waterfall | Ambience::Core => Clip::mono(&left, gain, true),
        _ => Clip::stereo(&left, &side(1), gain, true),
    }
}

/// Loops keep modulation rates that complete whole cycles.
fn loop_fx(secs: f32) -> Fx {
    Fx::new(secs + SEAM).looped()
}

fn wind(v: &mut Vary) -> Fx {
    let seed = v.seed();
    loop_fx(11.0)
        .layer(
            1.0,
            noise(PINK)
                .bp(wander(260.0, 620.0, 0.7, seed), 0.7)
                .amp(wander(0.45, 1.0, 0.8, seed + 1)),
        )
        .layer(0.50, rumble(240.0).amp(wander(0.4, 1.0, 0.6, seed + 2)))
        .layer(
            0.16,
            noise(PINK)
                .bp(wander(850.0, 1_500.0, 0.9, seed + 3), 5.0)
                .amp(wander(0.05, 1.0, 0.9, seed + 4)),
        )
        .layer(
            0.10,
            noise(WHITE)
                .bp(3_200.0, 0.6)
                .amp(wander(0.2, 1.0, 1.3, seed + 5)),
        )
}

fn waterfall() -> Fx {
    loop_fx(7.0)
        .layer(
            1.0,
            noise(PINK).bp(1_150.0, 0.35).amp(wander(0.8, 1.0, 5.0, 11)),
        )
        .layer(0.60, rumble(230.0).amp(wander(0.6, 1.0, 3.0, 12)))
        .layer(
            0.30,
            noise(WHITE).bp(wander(2_800.0, 4_300.0, 4.0, 13), 0.7),
        )
        .layer(0.24, dust(900.0, 0.0012).bp(1_900.0, 0.8))
}

/// The regulator: a D with its fifth, breathing.
fn core() -> Fx {
    let hum = |hz: f32, rate: f32, depth: f32| sine(hz).tremolo(rate, depth);
    loop_fx(8.0)
        .layer(1.0, hum(73.375, 0.5, 0.30))
        .layer(0.55, hum(110.0, 0.375, 0.40))
        .layer(
            0.36,
            fm(146.75, 1.0, lfo(1.1, 0.7, 0.25)).tremolo(3.0, 0.25),
        )
        .layer(0.10, hum(587.375, 0.625, 0.8))
        .layer(0.08, hum(881.0, 0.875, 0.9))
        .layer(0.16, noise(PINK).bp(wander(500.0, 1_100.0, 1.5, 21), 2.0))
        .tonal()
}

fn underwater(v: &mut Vary) -> Fx {
    let seed = v.seed();
    let far = bubbles(v, 34, 0.2, 9.0, 150.0, 620.0);
    loop_fx(10.0)
        .layer(
            1.0,
            rumble(wander(160.0, 380.0, 0.7, seed)).amp(wander(0.6, 1.0, 0.9, seed + 1)),
        )
        .layer(
            0.30,
            noise(PINK)
                .bp(wander(260.0, 520.0, 0.8, seed + 2), 3.0)
                .amp(wander(0.2, 1.0, 0.8, seed + 3)),
        )
        .layer(0.20, far)
}

/// Open fifths on D with a ninth, far below the surface.
fn abyss(v: &mut Vary) -> Fx {
    let slow = [0.0625, 0.125, 0.1875];
    let side = v.variant as usize;
    let voice = |hz: f32, k: usize| {
        let sway = slow[(k + side) % 3];
        triangle(hz)
            .hp(30.0, 0.7)
            .tremolo(sway * 2.0, 0.55)
            .lp(520.0, 0.6)
    };
    let detune = 0.0625 * (side as f32 * 2.0 + 1.0);
    loop_fx(16.0)
        .layer(1.0, voice(73.4375, 0))
        .layer(0.70, voice(110.0 + detune, 1))
        .layer(0.50, voice(146.875 - detune, 2))
        .layer(0.34, voice(164.8125 + detune, 0))
        .layer(0.18, voice(293.75, 1))
        .layer(0.10, noise(PINK).bp(wander(300.0, 700.0, 0.5, 31), 3.0))
        .tonal()
}

// --- Held effects ---

pub fn slide_scrape(_: &mut Vary) -> Fx {
    loop_fx(1.6)
        .layer(1.0, noise(PINK).bp(wander(900.0, 1_700.0, 13.0, 41), 0.6))
        .layer(0.40, debris(700.0, PEBBLES, 100.0))
        .layer(0.35, rumble(340.0))
}

pub fn grapple_hum(_: &mut Vary) -> Fx {
    loop_fx(2.0)
        .layer(1.0, fm(293.5, 1.0, lfo(1.5, 0.6, 7.0)).lp(2_600.0, 0.7))
        .layer(0.55, fm(440.0, 2.0, lfo(0.9, 0.5, 5.0)).lp(3_200.0, 0.7))
        .layer(0.16, dust(90.0, 0.0012).bp(3_000.0, 0.8))
        .tonal()
}

/// The ground itself moving.
pub fn quake(_: &mut Vary) -> Fx {
    loop_fx(4.0)
        .layer(1.0, rumble(130.0).amp(wander(0.35, 1.0, 6.0, 51)))
        .layer(0.80, rumble(300.0).amp(wander(0.35, 1.0, 7.0, 52)))
        .layer(
            0.30,
            noise(PINK).bp(420.0, 0.6).amp(wander(0.2, 1.0, 5.0, 53)),
        )
        .layer(
            0.55,
            dust(70.0, 0.0010)
                .ring(STATUE)
                .amp(wander(0.1, 1.0, 4.0, 54)),
        )
}
