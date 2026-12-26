//! Mechanisms, collapses, story beats and small ambient life.

use tono_core::dsl::SeqWave;

use super::recipe::*;
use crate::synth::*;

// --- Mechanisms of the Order ---

/// The seal of the sleeping pod breaks, cold air rushes out, the lid swings.
pub fn pod_open(v: &mut Vary) -> Fx {
    let frost = sparkle(v, 12, 0.5, 1.6, 1.0);
    let drops = bubbles(v, 9, 1.0, 1.6, 900.0, 2_400.0);
    Fx::new(3.4)
        .layer(0.60, struck(0.8, &v.body(GLASS, 1.2)))
        .layer(0.80, thump(150.0, 52.0, 0.06, 0.26))
        .at(0.06, 0.24, debris(260.0, GLASS, 0.50))
        .at(
            0.10,
            0.62,
            noise(PINK)
                .bp(slide(3_000.0, 900.0, 1.60), 0.6)
                .env(0.08, 1.70, 0.0, 0.0),
        )
        .at(
            0.10,
            0.18,
            noise(WHITE).hp(4_200.0, 0.7).env(0.05, 1.00, 0.0, 0.0),
        )
        .at(
            0.55,
            0.45,
            fm(slide(66.0, 104.0, 1.10), 2.0, 1.1)
                .lp(700.0, 0.8)
                .env(0.30, 1.20, 0.0, 0.0),
        )
        .at(
            0.55,
            0.26,
            dust(120.0, 0.0010).ring(PLATE).env(0.30, 1.10, 0.0, 0.0),
        )
        .at(1.75, 0.75, struck(0.5, &v.body(STATUE, 1.1)))
        .at(1.75, 0.65, thump(120.0, 46.0, 0.07, 0.28))
        .layer(0.12, frost)
        .layer(0.10, drops)
        .glue(1.2)
}

/// The stone hands of the altar let go of the sword.
pub fn altar_release(v: &mut Vary) -> Fx {
    let light = sparkle(v, 16, 0.45, 1.30, 1.0);
    let note = |hz: f32| {
        struck(
            0.6,
            &[(hz, 2.2, 1.0), (hz * 2.0, 1.4, 0.4), (hz * 2.99, 0.8, 0.15)],
        )
    };
    Fx::new(3.2)
        .layer(0.80, struck(0.5, &v.body(STATUE, 1.1)))
        .layer(0.75, thump(130.0, 50.0, 0.06, 0.24))
        .at(0.08, 0.32, debris(420.0, PEBBLES, 0.60))
        .at(0.16, 0.50, struck(0.5, &v.body(STATUE, 0.9)))
        .at(
            0.20,
            0.45,
            noise(PINK)
                .bp(slide(400.0, 2_600.0, 0.90), 0.9)
                .env(0.70, 0.60, 0.0, 0.0),
        )
        .at(0.34, 0.42, note(587.3))
        .at(0.48, 0.42, note(659.3))
        .at(0.62, 0.48, note(880.0))
        .at(0.90, 0.46, note(987.8))
        .layer(0.16, light)
}

/// Four seconds of a stone slab rising on a chain.
pub fn gate_grind(v: &mut Vary) -> Fx {
    let mut fx = Fx::new(4.4)
        .layer(
            0.80,
            rumble(2_000.0)
                .bp(wander(120.0, 260.0, 7.0, 3), 0.9)
                .env(0.35, 3.8, 0.0, 0.0),
        )
        .layer(
            0.65,
            dust(1_300.0, 0.0008)
                .ring(STATUE)
                .tremolo(6.5, 0.55)
                .env(0.30, 3.8, 0.0, 0.0),
        )
        .layer(
            0.30,
            noise(PINK)
                .bp(wander(700.0, 1_500.0, 9.0, 8), 1.1)
                .tremolo(6.5, 0.4)
                .env(0.40, 3.6, 0.0, 0.0),
        )
        .layer(0.60, thump(120.0, 50.0, 0.06, 0.30));
    for i in 0..9 {
        let at = 0.30 + i as f32 * 0.42 + v.range(-0.03, 0.03);
        let size = v.range(1.1, 1.4);
        fx = fx.at(at, 0.36, struck(0.7, &v.body(PLATE, size)).decay(0.30));
    }
    fx.glue(1.4)
}

pub fn gate_thud(v: &mut Vary) -> Fx {
    Fx::new(2.6)
        .layer(1.0, thump(v.near(112.0, 0.05), 27.0, 0.12, 0.85))
        .layer(0.95, struck(0.45, &v.body(STATUE, 1.4)))
        .layer(0.70, rumble(slide(2_600.0, 160.0, 0.45)).decay(0.80))
        .layer(0.50, noise(PINK).bp(1_100.0, 0.35).decay(0.12))
        .at(0.05, 0.40, debris(520.0, PEBBLES, 1.40))
        .glue(2.0)
}

/// A guardian wakes: cracks run through the stone, joints grind, the core lights up.
pub fn statue_awaken(v: &mut Vary) -> Fx {
    let mut fx = Fx::new(2.6)
        .layer(
            0.55,
            rumble(2_000.0)
                .bp(wander(110.0, 230.0, 8.0, 4), 0.9)
                .env(0.50, 1.80, 0.0, 0.0),
        )
        .layer(
            0.50,
            dust(1_000.0, 0.0008)
                .ring(STATUE)
                .tremolo(5.0, 0.6)
                .env(0.40, 1.80, 0.0, 0.0),
        )
        .at(
            0.85,
            0.42,
            fm(slide(49.0, 98.0, 0.90), 2.0, slide(0.4, 2.6, 0.9))
                .lp(900.0, 0.8)
                .env(0.60, 0.80, 0.0, 0.0),
        )
        .at(
            1.30,
            0.32,
            struck(
                0.7,
                &[(622.3, 1.1, 1.0), (932.3, 0.9, 0.7), (1_244.5, 0.7, 0.4)],
            ),
        );
    for (at, size) in [
        (0.0, 1.0),
        (0.16, 0.8),
        (0.27, 0.9),
        (0.62, 0.75),
        (1.30, 1.35),
    ] {
        let jitter = v.range(0.0, 0.05);
        fx = fx
            .at(at + jitter, 0.75, struck(0.6, &v.body(STATUE, size)))
            .at(at + jitter, 0.30, noise(WHITE).bp(2_000.0, 0.5).decay(0.03));
    }
    fx.at(1.30, 0.80, thump(120.0, 44.0, 0.08, 0.34)).glue(1.5)
}

fn barrier(v: &mut Vary, from: f32, to: f32, swell: f32, fall: f32) -> Fx {
    let wall = |k: f32| {
        unison(slide(from * k, to * k, swell), 4, 18.0).lp(slide(from * 5.0, to * 8.0, swell), 0.8)
    };
    let light = sparkle(v, 10, 0.1, 0.9, 0.0);
    Fx::new(1.9)
        .layer(0.70, wall(1.0).env(swell * 0.6, fall, 0.0, 0.0))
        .layer(0.45, wall(1.5).env(swell * 0.6, fall, 0.0, 0.0))
        .layer(
            0.35,
            noise(PINK)
                .bp(slide(from * 6.0, to * 10.0, swell), 1.0)
                .env(swell * 0.6, fall, 0.0, 0.0),
        )
        .layer(0.12, light)
}

pub fn barrier_up(v: &mut Vary) -> Fx {
    barrier(v, 73.4, 146.8, 0.45, 1.00)
        .layer(0.75, thump(170.0, 60.0, 0.06, 0.26))
        .at(
            0.42,
            0.40,
            struck(
                0.8,
                &[(587.3, 0.9, 1.0), (622.3, 0.8, 0.8), (1_174.7, 0.6, 0.4)],
            ),
        )
        .glue(1.2)
}

pub fn barrier_down(v: &mut Vary) -> Fx {
    barrier(v, 146.8, 55.0, 0.70, 1.00)
        .layer(0.45, struck(0.9, &v.body(GLASS, 1.0)))
        .at(0.03, 0.26, debris(260.0, GLASS, 0.90))
        .glue(1.1)
}

pub fn mechanism(v: &mut Vary) -> Fx {
    let size = v.range(0.9, 1.1);
    Fx::new(0.75)
        .layer(0.55, struck(0.85, &v.body(PLATE, size * 0.6)).decay(0.10))
        .at(
            0.07,
            0.80,
            struck(0.8, &v.body(PLATE, size * 0.8)).decay(0.22),
        )
        .at(0.07, 0.60, thump(140.0, 66.0, 0.04, 0.10))
        .at(0.15, 0.40, struck(0.6, &v.body(FLAGSTONE, 1.0)))
}

/// The regulator core takes a breath.
pub fn core_surge(v: &mut Vary) -> Fx {
    let light = sparkle(v, 14, 0.6, 1.8, 1.0);
    let tone = |hz: f32| sine(hz).tremolo(3.1, 0.35).env(1.3, 1.9, 0.0, 0.0);
    Fx::new(3.4)
        .layer(1.0, tone(73.4))
        .layer(0.70, tone(110.0))
        .layer(0.50, tone(146.8))
        .layer(
            0.34,
            fm(220.0, 1.0, arch(0.2, 2.4, 1.3, 1.6))
                .lp(1_600.0, 0.7)
                .env(1.3, 1.8, 0.0, 0.0),
        )
        .layer(
            0.26,
            noise(PINK)
                .bp(arch(300.0, 2_200.0, 1.3, 1.6), 1.2)
                .env(1.3, 1.6, 0.0, 0.0),
        )
        .layer(0.10, light)
}

// --- Soren's charges ---

pub fn charge_beep(_: &mut Vary) -> Fx {
    // The shell of the device colours the beep, so it reads as an object and not as interface.
    let shell = &[
        (1_480.0, 0.05, 1.0),
        (2_960.0, 0.04, 0.4),
        (820.0, 0.03, 0.3),
    ];
    Fx::new(0.26)
        .layer(
            1.0,
            triangle(1_480.0)
                .hp(400.0, 0.7)
                .env(0.002, 0.10, 0.0, 0.0)
                .lp(4_200.0, 0.7),
        )
        .layer(
            0.40,
            triangle(2_217.0)
                .hp(400.0, 0.7)
                .env(0.002, 0.07, 0.0, 0.0)
                .lp(4_200.0, 0.7),
        )
        .layer(0.30, struck(0.8, shell))
}

pub fn charge_blast(v: &mut Vary) -> Fx {
    let mut fx = Fx::new(4.2)
        .layer(0.90, noise(WHITE).bp(2_300.0, 0.3).decay(0.03))
        .layer(
            1.0,
            noise(WHITE)
                .lp(slide(6_500.0, 240.0, 0.45), 0.5)
                .decay(0.75),
        )
        .layer(1.0, thump(v.near(125.0, 0.06), 25.0, 0.16, 1.05))
        .at(0.06, 0.65, rumble(slide(900.0, 110.0, 1.60)).decay(2.60))
        .at(0.18, 0.30, debris(800.0, PEBBLES, 2.40));
    for _ in 0..7 {
        let at = v.range(0.35, 2.0);
        let size = v.range(0.9, 1.6);
        fx = fx.at(
            at,
            0.30 * (1.0 - at / 2.6),
            struck(0.45, &v.body(STATUE, size)),
        );
    }
    fx.glue(2.8)
}

// --- Things that fall ---

fn rockfall(v: &mut Vary, secs: f32, size: f32, blocks: u32) -> Fx {
    let mut fx = Fx::new(secs)
        .layer(0.55, struck(0.6, &v.body(STATUE, size * 0.8)))
        .layer(0.45, noise(WHITE).bp(1_500.0, 0.35).decay(0.05))
        .layer(
            0.45,
            rumble(slide(260.0, 520.0, secs * 0.4)).env(secs * 0.25, secs * 0.6, 0.0, 0.0),
        )
        .layer(0.34, debris(640.0, PEBBLES, secs * 0.9));
    for i in 0..blocks {
        let along = (i as f32 + v.unit()) / blocks as f32;
        let at = 0.06 + along * secs * 0.62;
        let weight = size * v.range(0.7, 1.3);
        let gain = v.range(0.5, 1.0) * (1.0 - 0.45 * along);
        fx = fx.at(at, gain, struck(0.45, &v.body(STATUE, weight))).at(
            at,
            gain * 0.9,
            thump(118.0 / weight, 40.0 / weight.sqrt(), 0.07, 0.20 * weight),
        );
    }
    fx
}

pub fn collapse_small(v: &mut Vary) -> Fx {
    rockfall(v, 1.3, 0.9, 4).glue(1.4)
}

pub fn collapse_big(v: &mut Vary) -> Fx {
    rockfall(v, 2.8, 1.6, 8)
        .layer(0.75, thump(95.0, 27.0, 0.18, 0.70))
        .layer(
            0.50,
            noise(PINK).lp(slide(4_500.0, 300.0, 0.50), 0.5).decay(0.90),
        )
        .glue(2.0)
}

// --- Finds and the echoes of the Order ---

pub fn vial(v: &mut Vary) -> Fx {
    let size = v.near(1.0, 0.04);
    Fx::new(1.2)
        .layer(0.80, struck(0.9, &v.body(GLASS, size)))
        .at(0.06, 0.40, struck(0.9, &v.body(GLASS, size * 0.89)))
        .at(
            0.08,
            0.45,
            struck(0.7, &[(880.0, 1.0, 1.0), (1_760.0, 0.6, 0.3)]),
        )
        .at(
            0.17,
            0.45,
            struck(0.7, &[(1_318.5, 1.0, 1.0), (2_637.0, 0.6, 0.3)]),
        )
}

pub fn relic_glow(v: &mut Vary) -> Fx {
    let light = sparkle(v, 20, 0.2, 2.0, 0.0);
    let breath = |hz: f32| sine(hz).env(0.8, 1.9, 0.0, 0.0).chorus(0.5, 0.4, 0.4);
    Fx::new(3.0)
        .layer(0.60, breath(293.7))
        .layer(0.45, breath(440.0))
        .layer(
            0.35,
            noise(PINK)
                .bp(arch(500.0, 2_000.0, 0.8, 1.6), 1.2)
                .env(0.8, 1.6, 0.0, 0.0),
        )
        .layer(0.50, light)
}

/// The echo nods and dissolves: a soft fifth and a breath.
pub fn echo_fulfilled(v: &mut Vary) -> Fx {
    let light = sparkle(v, 11, 0.12, 0.80, 1.0);
    let glass = |hz: f32| {
        struck(
            0.5,
            &[(hz, 1.5, 1.0), (hz + 1.1, 1.5, 0.7), (hz * 2.0, 0.8, 0.25)],
        )
    };
    Fx::new(2.0)
        .layer(0.70, glass(880.0))
        .at(0.09, 0.80, glass(1_318.5))
        .layer(
            0.42,
            noise(PINK)
                .bp(slide(900.0, 2_800.0, 0.9), 1.0)
                .env(0.25, 0.80, 0.0, 0.0),
        )
        .layer(0.26, light)
}

// --- Voices ---

/// Vowel resonances of a breath.
const BREATH: &[(f32, f32, f32)] = &[
    (620.0, 0.020, 1.0),
    (1_150.0, 0.018, 0.7),
    (2_550.0, 0.012, 0.35),
];

pub fn voice_silver(v: &mut Vary) -> Fx {
    Fx::new(0.50)
        .layer(
            1.0,
            noise(PINK)
                .hp(350.0, 0.7)
                .ring(BREATH)
                .env(v.near(0.16, 0.15), 0.14, 0.0, 0.0),
        )
        .layer(
            0.25,
            noise(WHITE).bp(3_600.0, 0.8).env(0.18, 0.10, 0.0, 0.0),
        )
}

pub fn voice_echo(v: &mut Vary) -> Fx {
    let whisper = |k: f32| {
        noise(PINK).ring(&[
            (560.0 * k, 0.03, 1.0),
            (980.0 * k, 0.03, 0.8),
            (2_700.0 * k, 0.02, 0.4),
        ])
    };
    let k = v.near(1.0, 0.08);
    Fx::new(1.6)
        .layer(0.70, whisper(k).env(0.25, 0.80, 0.0, 0.0))
        .at(0.22, 0.45, whisper(k * 1.2).env(0.20, 0.70, 0.0, 0.0))
        .layer(0.55, sine(lfo(587.3, 4.0, 5.2)).env(0.45, 0.95, 0.0, 0.0))
        .layer(0.40, sine(lfo(880.0, 6.0, 4.7)).env(0.55, 0.90, 0.0, 0.0))
}

fn squelch(v: &mut Vary, center: f32) -> Fx {
    Fx::new(0.34)
        .layer(
            0.70,
            noise(WHITE)
                .bp(center, 1.4)
                .env(0.003, v.near(0.12, 0.2), 0.0, 0.0),
        )
        .layer(
            0.60,
            struck(0.8, &[(center * 0.7, 0.03, 1.0), (center * 1.4, 0.02, 0.6)]),
        )
}

/// Soren speaks over a clean, expensive channel.
pub fn voice_soren(v: &mut Vary) -> Fx {
    squelch(v, 1_500.0)
        .at(
            0.05,
            0.50,
            triangle(880.0)
                .hp(400.0, 0.7)
                .env(0.004, 0.09, 0.0, 0.0)
                .lp(2_400.0, 0.7),
        )
        .at(
            0.14,
            0.45,
            triangle(659.3)
                .hp(400.0, 0.7)
                .env(0.004, 0.12, 0.0, 0.0)
                .lp(2_400.0, 0.7),
        )
}

pub fn voice_trooper(v: &mut Vary) -> Fx {
    squelch(v, 2_100.0).at(
        0.10,
        0.45,
        noise(WHITE)
            .bp(1_700.0, 2.2)
            .tremolo(31.0, 0.8)
            .env(0.01, 0.16, 0.0, 0.0),
    )
}

pub fn heartbeat(v: &mut Vary) -> Fx {
    let beat = |k: f32| sine(slide(96.0 * k, 52.0 * k, 0.06)).env(0.008, 0.16, 0.0, 0.0);
    let k = v.near(1.0, 0.03);
    Fx::new(0.50)
        .layer(1.0, beat(k))
        .layer(0.18, rumble(240.0).env(0.006, 0.08, 0.0, 0.0))
        .at(0.19, 0.72, beat(k * 0.90))
        .glue(3.2)
}

// --- Ambient life ---

pub fn drip(v: &mut Vary) -> Fx {
    let pitch = v.range(900.0, 1_900.0);
    let drop = |at: f32, k: f32, gain: f32| Grain {
        at,
        secs: 0.09,
        from: pitch * k,
        to: pitch * k * 1.5,
        gain,
    };
    Fx::new(0.45)
        .layer(
            1.0,
            grains(
                SeqWave::Sine,
                0.002,
                [drop(0.0, 1.0, 1.0), drop(0.11, 1.22, 0.4)],
            ),
        )
        .layer(0.20, puff(WHITE, 3_000.0, 0.8, 0.010))
}

/// Old stone settling somewhere above.
pub fn creak(v: &mut Vary) -> Fx {
    Fx::new(1.7)
        .layer(
            0.70,
            dust(v.near(260.0, 0.2), 0.0010)
                .ring(STATUE)
                .env(0.30, 1.00, 0.0, 0.0),
        )
        .at(0.40, 0.60, struck(0.5, &v.body(STATUE, 1.2)))
        .at(0.50, 0.40, debris(140.0, PEBBLES, 1.00))
}

/// A few liquid notes, each variant another phrase.
pub fn bird(v: &mut Vary) -> Fx {
    let base = v.range(2_300.0, 3_300.0);
    let count = 3 + (v.unit() * 5.0) as u32;
    let mut at = 0.0;
    let song: Vec<Grain> = (0..count)
        .map(|_| {
            let from = base * v.range(0.85, 1.25);
            let grain = Grain {
                at,
                secs: v.range(0.05, 0.13),
                from,
                to: from * v.range(0.78, 1.28),
                gain: v.range(0.5, 1.0),
            };
            at += grain.secs + v.range(0.01, 0.11);
            grain
        })
        .collect();
    Fx::new(1.6).layer(1.0, grains(SeqWave::Sine, 0.012, song))
}
