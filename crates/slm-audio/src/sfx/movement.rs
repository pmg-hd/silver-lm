//! Feet, cloth, hands, water and the energy grapple.

use tono_core::dsl::SeqWave;

use super::recipe::*;
use crate::synth::*;

// --- Steps: heel, then the scuff of the sole rolling forward ---

pub fn step_stone(v: &mut Vary) -> Fx {
    let size = v.range(0.88, 1.14);
    let scuff = v.range(0.045, 0.07);
    Fx::new(0.28)
        .layer(1.0, struck(0.55, &v.body(FLAGSTONE, size)))
        .layer(0.34, thump(v.near(128.0, 0.1), 74.0, 0.03, 0.075))
        .layer(0.34, puff(WHITE, v.near(2_700.0, 0.2), 0.6, 0.038))
        .at(
            scuff,
            0.26,
            noise(PINK)
                .bp(v.near(1_500.0, 0.25), 0.6)
                .env(0.012, 0.06, 0.0, 0.0),
        )
        .at(scuff * 0.5, 0.10, debris(220.0, PEBBLES, 0.10))
}

pub fn step_grass(v: &mut Vary) -> Fx {
    let crush = v.range(0.09, 0.13);
    Fx::new(0.32)
        .layer(0.55, thump(v.near(104.0, 0.12), 62.0, 0.035, 0.085))
        .layer(
            0.70,
            noise(PINK)
                .bp(arch(1_100.0, v.near(2_700.0, 0.2), 0.02, crush), 0.55)
                .env(0.010, crush, 0.0, 0.0),
        )
        .layer(
            0.45,
            dust(v.near(620.0, 0.3), 0.0010)
                .bp(v.near(2_300.0, 0.2), 0.7)
                .env(0.006, crush, 0.0, 0.0),
        )
        .at(
            0.07,
            0.28,
            noise(WHITE)
                .bp(v.near(3_400.0, 0.2), 0.7)
                .env(0.03, 0.09, 0.0, 0.0),
        )
}

pub fn step_dirt(v: &mut Vary) -> Fx {
    Fx::new(0.30)
        .layer(0.65, thump(v.near(118.0, 0.12), 66.0, 0.03, 0.090))
        .layer(0.80, puff(PINK, v.near(760.0, 0.2), 0.5, 0.055))
        .layer(
            0.42,
            dust(v.near(900.0, 0.3), 0.0008)
                .lp(3_800.0, 0.6)
                .env(0.008, 0.10, 0.0, 0.0),
        )
        .at(
            0.055,
            0.20,
            noise(PINK)
                .bp(v.near(1_900.0, 0.2), 0.6)
                .env(0.015, 0.06, 0.0, 0.0),
        )
}

pub fn step_water(v: &mut Vary) -> Fx {
    let drops = bubbles(v, 9, 0.03, 0.22, 700.0, 2_300.0);
    Fx::new(0.42)
        .layer(0.55, thump(v.near(150.0, 0.12), 80.0, 0.04, 0.080))
        .layer(
            0.80,
            noise(WHITE)
                .bp(slide(v.near(3_600.0, 0.2), 900.0, 0.16), 0.5)
                .env(0.010, 0.17, 0.0, 0.0),
        )
        .layer(0.42, drops)
        .at(
            0.09,
            0.30,
            noise(PINK)
                .bp(v.near(2_300.0, 0.2), 0.7)
                .env(0.03, 0.14, 0.0, 0.0),
        )
}

pub fn step_metal(v: &mut Vary) -> Fx {
    let size = v.range(0.9, 1.15);
    Fx::new(0.40)
        .layer(1.0, struck(0.55, &v.body(PLATE, size)).decay(0.24))
        .layer(0.40, thump(v.near(140.0, 0.1), 84.0, 0.03, 0.070))
        .layer(0.18, puff(WHITE, v.near(3_600.0, 0.2), 0.7, 0.022))
}

pub fn step_crystal(v: &mut Vary) -> Fx {
    let size = v.range(0.92, 1.1);
    Fx::new(0.50)
        .layer(0.70, struck(0.5, &v.body(FLAGSTONE, 0.8)))
        .layer(0.60, struck(0.7, &v.body(GLASS, size)).decay(0.34))
        .layer(0.40, thump(v.near(140.0, 0.1), 84.0, 0.03, 0.070))
        .at(0.05, 0.10, debris(160.0, GLASS, 0.14))
}

// --- Clothes and equipment ---

pub fn cloth(v: &mut Vary) -> Fx {
    let len = v.range(0.09, 0.16);
    let again = v.range(0.06, 0.10);
    Fx::new(0.34)
        .layer(
            1.0,
            noise(PINK)
                .bp(arch(600.0, v.near(1_700.0, 0.25), len * 0.4, len), 0.6)
                .env(len * 0.4, len, 0.0, 0.0),
        )
        .at(
            again,
            0.55,
            noise(WHITE)
                .bp(v.near(2_600.0, 0.25), 0.8)
                .env(0.03, len * 0.7, 0.0, 0.0),
        )
}

/// Buckles, scabbard and holsters.
pub fn gear(v: &mut Vary) -> Fx {
    let buckle: &[(f32, f32, f32)] = &[
        (1_870.0, 0.08, 0.6),
        (3_150.0, 0.11, 1.0),
        (4_730.0, 0.09, 0.7),
        (6_240.0, 0.06, 0.4),
    ];
    let leather: &[(f32, f32, f32)] = &[
        (310.0, 0.03, 1.0),
        (720.0, 0.025, 0.6),
        (1_350.0, 0.015, 0.4),
    ];
    let mut fx = Fx::new(0.32).layer(0.8, struck(0.4, &v.body(leather, 1.0)));
    for _ in 0..3 {
        let (at, gain) = (v.range(0.0, 0.10), v.range(0.25, 0.8));
        let size = v.range(0.85, 1.2);
        fx = fx.at(at, gain, struck(0.85, &v.body(buckle, size)));
    }
    fx
}

// --- Jumps and landings ---

pub fn jump(v: &mut Vary) -> Fx {
    Fx::new(0.36)
        .layer(0.55, struck(0.4, &v.body(FLAGSTONE, 1.1)))
        .layer(0.50, puff(PINK, 1_300.0, 0.5, 0.05))
        .layer(0.90, whoosh(420.0, v.near(1_500.0, 0.15), 0.7, 0.07, 0.17))
        .at(
            0.03,
            0.30,
            noise(WHITE)
                .bp(v.near(2_800.0, 0.2), 0.8)
                .env(0.04, 0.10, 0.0, 0.0),
        )
}

pub fn land_soft(v: &mut Vary) -> Fx {
    Fx::new(0.40)
        .layer(1.0, thump(v.near(122.0, 0.08), 58.0, 0.05, 0.14))
        .layer(0.55, struck(0.4, &v.body(FLAGSTONE, 1.25)))
        .layer(0.30, puff(PINK, v.near(900.0, 0.2), 0.5, 0.09))
        .at(
            0.03,
            0.30,
            noise(PINK)
                .bp(v.near(1_900.0, 0.2), 0.7)
                .env(0.02, 0.12, 0.0, 0.0),
        )
}

/// A heavy landing that turns into a roll.
pub fn land_hard(v: &mut Vary) -> Fx {
    let turn = v.range(0.17, 0.21);
    Fx::new(0.85)
        .layer(1.0, thump(v.near(138.0, 0.08), 44.0, 0.07, 0.26))
        .layer(0.60, struck(0.35, &v.body(FLAGSTONE, 1.4)))
        .layer(0.35, puff(PINK, 700.0, 0.4, 0.14))
        .at(0.02, 0.16, debris(260.0, PEBBLES, 0.30))
        .at(
            turn,
            0.42,
            noise(PINK)
                .bp(arch(500.0, v.near(1_500.0, 0.15), 0.10, 0.22), 0.6)
                .env(0.10, 0.22, 0.0, 0.0),
        )
        .at(turn + 0.10, 0.40, thump(96.0, 58.0, 0.05, 0.12))
        .at(turn + 0.27, 0.34, struck(0.45, &v.body(FLAGSTONE, 1.1)))
        .glue(1.3)
}

pub fn slide_start(v: &mut Vary) -> Fx {
    Fx::new(0.45)
        .layer(0.75, thump(v.near(120.0, 0.1), 60.0, 0.04, 0.11))
        .layer(
            0.80,
            noise(PINK)
                .bp(slide(v.near(2_600.0, 0.15), 1_100.0, 0.28), 0.6)
                .env(0.015, 0.32, 0.0, 0.0),
        )
        .layer(0.35, debris(500.0, PEBBLES, 0.30))
}

pub fn slide_end(v: &mut Vary) -> Fx {
    Fx::new(0.34)
        .layer(
            0.60,
            noise(PINK)
                .bp(slide(1_500.0, 700.0, 0.16), 0.6)
                .env(0.02, 0.17, 0.0, 0.0),
        )
        .at(0.06, 0.70, struck(0.5, &v.body(FLAGSTONE, 1.1)))
        .at(0.06, 0.40, thump(110.0, 70.0, 0.03, 0.08))
}

/// Three quick steps along a wall, with a hand dragging over it.
pub fn wall_run(v: &mut Vary) -> Fx {
    let mut fx = Fx::new(1.0)
        .layer(
            0.34,
            noise(PINK)
                .bp(wander(1_100.0, 2_100.0, 14.0, 5), 0.8)
                .env(0.05, 0.80, 0.0, 0.0),
        )
        .layer(0.16, debris(240.0, PEBBLES, 0.85))
        .layer(0.40, whoosh(300.0, 900.0, 0.6, 0.20, 0.60));
    for i in 0..4 {
        let at = 0.02 + i as f32 * v.near(0.215, 0.04);
        let size = v.range(0.9, 1.15);
        fx = fx
            .at(
                at,
                0.90 - 0.12 * i as f32,
                struck(0.55, &v.body(FLAGSTONE, size)),
            )
            .at(at, 0.45, thump(130.0, 82.0, 0.025, 0.06));
    }
    fx
}

pub fn ledge_grab(v: &mut Vary) -> Fx {
    Fx::new(0.45)
        .layer(0.90, puff(PINK, v.near(1_050.0, 0.12), 0.7, 0.045))
        .layer(0.80, thump(v.near(150.0, 0.1), 80.0, 0.03, 0.09))
        .at(0.035, 0.70, puff(PINK, v.near(1_250.0, 0.12), 0.7, 0.040))
        .at(0.09, 0.38, struck(0.45, &v.body(FLAGSTONE, 1.0)))
        .at(
            0.10,
            0.25,
            noise(PINK).bp(1_500.0, 0.7).env(0.03, 0.15, 0.0, 0.0),
        )
        .at(0.12, 0.10, debris(180.0, PEBBLES, 0.25))
}

pub fn climb(v: &mut Vary) -> Fx {
    Fx::new(0.55)
        .layer(
            0.60,
            noise(PINK)
                .bp(arch(600.0, v.near(1_600.0, 0.15), 0.10, 0.20), 0.7)
                .env(0.09, 0.20, 0.0, 0.0),
        )
        .at(0.12, 0.70, struck(0.45, &v.body(FLAGSTONE, 1.05)))
        .at(0.12, 0.40, thump(112.0, 70.0, 0.03, 0.07))
        .at(
            0.20,
            0.35,
            noise(WHITE)
                .bp(v.near(2_300.0, 0.15), 0.8)
                .env(0.06, 0.16, 0.0, 0.0),
        )
}

pub fn grass(v: &mut Vary) -> Fx {
    let len = v.range(0.16, 0.26);
    Fx::new(0.45)
        .layer(
            1.0,
            noise(PINK)
                .bp(arch(1_300.0, v.near(3_200.0, 0.2), len * 0.5, len), 0.5)
                .env(len * 0.4, len, 0.0, 0.0),
        )
        .layer(
            0.45,
            dust(v.near(480.0, 0.3), 0.0010)
                .bp(v.near(2_700.0, 0.2), 0.8)
                .env(len * 0.3, len, 0.0, 0.0),
        )
}

// --- Energy grapple: electric, tuned to D so it sits inside the score ---

pub fn grapple_fire(v: &mut Vary) -> Fx {
    let k = v.near(1.0, 0.04);
    Fx::new(0.55)
        .layer(0.35, noise(WHITE).hp(1_800.0, 0.7).decay(0.018))
        .layer(
            0.85,
            fm(
                slide(260.0 * k, 1_760.0 * k, 0.11),
                1.5,
                slide(4.5, 0.4, 0.16),
            )
            .env(0.003, 0.20, 0.0, 0.0)
            .lp(6_500.0, 0.7),
        )
        .layer(0.55, thump(210.0 * k, 72.0, 0.05, 0.12))
        .layer(
            0.50,
            noise(PINK)
                .bp(slide(900.0, 4_200.0, 0.16), 1.1)
                .env(0.02, 0.20, 0.0, 0.0),
        )
        .at(0.05, 0.22, dust(130.0, 0.0012).bp(3_400.0, 0.8).decay(0.30))
        .glue(1.1)
}

pub fn grapple_attach(v: &mut Vary) -> Fx {
    let k = v.near(1.0, 0.02);
    let d5 = midi_hz(74.0) * k;
    let ring = [
        (d5, 0.90, 1.0),
        (d5 * 1.5, 0.75, 0.6),
        (d5 * 2.01, 0.60, 0.5),
        (d5 * 3.98, 0.35, 0.2),
    ];
    Fx::new(1.0)
        .layer(0.70, struck(0.7, &v.body(PLATE, 0.8)).decay(0.18))
        .layer(0.60, thump(170.0, 66.0, 0.05, 0.16))
        .layer(0.25, puff(WHITE, 3_000.0, 0.6, 0.03))
        .layer(0.62, struck(0.75, &ring))
        .at(
            0.01,
            0.28,
            fm(
                slide(1_760.0 * k, 587.0 * k, 0.09),
                2.0,
                slide(3.0, 0.2, 0.12),
            )
            .decay(0.20),
        )
        .glue(1.1)
}

pub fn grapple_release(v: &mut Vary) -> Fx {
    let k = v.near(1.0, 0.04);
    Fx::new(0.45)
        .layer(
            0.80,
            fm(
                slide(1_480.0 * k, 300.0 * k, 0.13),
                1.5,
                slide(3.0, 0.3, 0.14),
            )
            .env(0.003, 0.17, 0.0, 0.0)
            .lp(5_500.0, 0.7),
        )
        .layer(0.60, whoosh(500.0, 1_900.0, 0.7, 0.06, 0.24))
        .at(0.02, 0.18, dust(110.0, 0.0012).bp(3_000.0, 0.8).decay(0.22))
}

// --- Water ---

pub fn splash_small(v: &mut Vary) -> Fx {
    let drops = bubbles(v, 22, 0.05, 0.60, 480.0, 2_100.0);
    Fx::new(1.0)
        .layer(0.80, thump(v.near(190.0, 0.1), 74.0, 0.07, 0.15))
        .layer(
            0.80,
            noise(WHITE)
                .bp(slide(v.near(3_300.0, 0.15), 700.0, 0.35), 0.4)
                .env(0.012, 0.36, 0.0, 0.0),
        )
        .layer(0.45, drops)
        .at(
            0.12,
            0.30,
            noise(PINK)
                .bp(v.near(1_700.0, 0.15), 0.6)
                .env(0.08, 0.50, 0.0, 0.0),
        )
}

pub fn splash_big(v: &mut Vary) -> Fx {
    let drops = bubbles(v, 46, 0.10, 1.40, 300.0, 1_900.0);
    Fx::new(2.0)
        .layer(1.0, thump(v.near(150.0, 0.08), 40.0, 0.12, 0.34))
        .layer(
            0.90,
            noise(WHITE)
                .bp(slide(v.near(3_000.0, 0.12), 480.0, 0.60), 0.35)
                .env(0.018, 0.70, 0.0, 0.0),
        )
        .layer(0.45, rumble(420.0).env(0.02, 0.50, 0.0, 0.0))
        .layer(0.50, drops)
        .at(
            0.25,
            0.32,
            noise(PINK)
                .bp(v.near(1_900.0, 0.12), 0.5)
                .env(0.15, 1.10, 0.0, 0.0),
        )
        .glue(1.2)
}

pub fn water_exit(v: &mut Vary) -> Fx {
    let drops = bubbles(v, 26, 0.15, 1.00, 800.0, 2_900.0);
    Fx::new(1.4)
        .layer(
            0.80,
            noise(WHITE)
                .bp(slide(900.0, v.near(2_400.0, 0.15), 0.30), 0.5)
                .env(0.10, 0.50, 0.0, 0.0),
        )
        .layer(0.40, noise(PINK).lp(600.0, 0.6).env(0.06, 0.30, 0.0, 0.0))
        .layer(0.55, drops)
}

/// The surface closes overhead: a gulp, then everything is far away.
pub fn submerge(v: &mut Vary) -> Fx {
    let rush = bubbles(v, 44, 0.05, 1.10, 170.0, 900.0);
    Fx::new(1.6)
        .layer(1.0, thump(210.0, 46.0, 0.22, 0.45))
        .layer(
            0.75,
            noise(WHITE)
                .lp(slide(4_200.0, 260.0, 0.32), 0.7)
                .env(0.015, 0.60, 0.0, 0.0),
        )
        .layer(0.75, rush)
        .layer(0.35, rumble(300.0).env(0.10, 1.20, 0.0, 0.0))
}

pub fn emerge(v: &mut Vary) -> Fx {
    let drops = bubbles(v, 24, 0.12, 0.70, 700.0, 2_600.0);
    Fx::new(1.1)
        .layer(
            0.80,
            noise(WHITE)
                .lp(slide(350.0, 6_000.0, 0.20), 0.7)
                .env(0.10, 0.50, 0.0, 0.0),
        )
        .layer(0.50, thump(90.0, 160.0, 0.10, 0.20))
        .layer(0.45, drops)
}

pub fn swim_stroke(v: &mut Vary) -> Fx {
    let drops = bubbles(v, 12, 0.10, 0.45, 420.0, 1_500.0);
    Fx::new(0.85)
        .layer(
            1.0,
            noise(PINK)
                .bp(arch(380.0, v.near(1_250.0, 0.2), 0.16, 0.40), 0.6)
                .env(0.15, 0.42, 0.0, 0.0),
        )
        .layer(0.40, rumble(380.0).env(0.12, 0.40, 0.0, 0.0))
        .layer(0.40, drops)
        .at(
            0.08,
            0.14,
            grains(
                SeqWave::Sine,
                0.004,
                [Grain {
                    at: 0.0,
                    secs: 0.08,
                    from: 330.0,
                    to: 620.0,
                    gain: 1.0,
                }],
            ),
        )
}
