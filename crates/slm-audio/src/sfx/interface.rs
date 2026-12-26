//! Menu sounds: small, soft and tuned to the theme.

use super::recipe::*;
use crate::synth::*;

/// A glass key: rounded attack, short tail.
fn key(hz: f32, t60: f32) -> tono_core::dsl::Node {
    struck(
        0.55,
        &[
            (hz, t60, 1.0),
            (hz * 2.0, t60 * 0.6, 0.30),
            (hz * 3.01, t60 * 0.35, 0.10),
        ],
    )
}

pub fn step(v: &mut Vary) -> Fx {
    let hz = midi_hz([86.0, 88.0, 83.0][v.variant as usize % 3]);
    Fx::new(0.22)
        .layer(1.0, key(hz, 0.16))
        .layer(0.12, puff(WHITE, 2_600.0, 0.8, 0.012))
}

pub fn accept(_: &mut Vary) -> Fx {
    Fx::new(0.90)
        .layer(0.75, key(midi_hz(81.0), 0.45))
        .at(0.065, 1.0, key(midi_hz(86.0), 0.80))
        .layer(0.30, thump(150.0, 90.0, 0.04, 0.08))
}

pub fn back(_: &mut Vary) -> Fx {
    Fx::new(0.60)
        .layer(0.75, key(midi_hz(83.0), 0.30))
        .at(0.065, 0.90, key(midi_hz(76.0), 0.50))
}

pub fn toggle(v: &mut Vary) -> Fx {
    let hz = midi_hz([81.0, 83.0][v.variant as usize % 2]);
    Fx::new(0.36)
        .layer(0.40, puff(WHITE, 2_300.0, 1.0, 0.014))
        .layer(0.35, key(hz * 0.5, 0.10))
        .at(0.045, 1.0, key(hz, 0.28))
}

pub fn slider(v: &mut Vary) -> Fx {
    let hz = midi_hz(88.0 + 0.4 * v.variant as f32);
    Fx::new(0.12).layer(1.0, key(hz, 0.07))
}

/// The game begins: the head of the theme in glass over an opening of air.
pub fn start(v: &mut Vary) -> Fx {
    let light = sparkle(v, 18, 0.45, 1.50, 1.0);
    Fx::new(3.4)
        .layer(0.80, thump(98.0, 36.7, 0.16, 0.90))
        .layer(
            0.50,
            noise(PINK)
                .bp(slide(300.0, 2_600.0, 0.80), 0.8)
                .env(0.65, 1.40, 0.0, 0.0),
        )
        .at(0.00, 0.55, key(midi_hz(74.0), 1.6))
        .at(0.14, 0.55, key(midi_hz(76.0), 1.6))
        .at(0.28, 0.65, key(midi_hz(81.0), 2.0))
        .at(0.62, 0.75, key(midi_hz(83.0), 2.4))
        .layer(
            0.40,
            sine(146.8).env(0.50, 2.40, 0.0, 0.0).chorus(0.6, 0.4, 0.4),
        )
        .layer(
            0.32,
            sine(220.0).env(0.60, 2.20, 0.0, 0.0).chorus(0.6, 0.4, 0.4),
        )
        .layer(0.14, light)
}
