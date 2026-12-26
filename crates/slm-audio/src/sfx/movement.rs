//! Feet, cloth, hands, water and the energy grapple.

use tono_core::dsl::{Node, NoiseColor, SeqWave};

use super::recipe::*;
use crate::synth::*;

// --- Steps ---
//
// A step is a collision: the heel strikes, the ground answers with the resonances of its material,
// and then the sole rolls over it and rubs. The pieces are apart because the animation decides when
// each one happens and the force of the step how loud each one is.

/// The heel meets something hard: `body` answers and the weight of the leg follows.
fn heel(v: &mut Vary, body: &[(f32, f32, f32)], size: f32, hardness: f32) -> Fx {
    let size = size * v.range(0.90, 1.12);
    let hardness = hardness + v.range(-0.05, 0.05);
    Fx::new(0.26)
        .layer(1.0, struck(hardness, &v.body(body, size)))
        .layer(0.28, thump(v.near(126.0, 0.1), 74.0, 0.03, 0.070))
}

/// The heel sinks into something soft, which takes the sting out of it.
fn press(v: &mut Vary, weight: f32, center: f32, secs: f32) -> Fx {
    Fx::new(0.28)
        .layer(weight, thump(v.near(108.0, 0.12), 62.0, 0.035, 0.085))
        .layer(
            1.0 - 0.4 * weight,
            puff(PINK, v.near(center, 0.2), 0.5, secs),
        )
}

/// The sole rolling and rubbing: a swell of noise around `center` that lasts `secs`.
fn rub(v: &mut Vary, color: NoiseColor, center: f32, secs: f32) -> Node {
    let center = v.near(center, 0.2);
    noise(color)
        .bp(arch(center * 0.65, center, secs * 0.35, secs), 0.6)
        .env(secs * 0.22, secs, 0.0, 0.0)
}

/// Loose bits under the sole.
fn grit(v: &mut Vary, density: f32, center: f32, secs: f32) -> Node {
    dust(v.near(density, 0.3), 0.0009)
        .bp(v.near(center, 0.2), 0.7)
        .env(0.006, secs, 0.0, 0.0)
}

pub fn heel_stone(v: &mut Vary) -> Fx {
    let click = v.near(2_700.0, 0.2);
    heel(v, FLAGSTONE, 0.92, 0.70).layer(0.45, puff(WHITE, click, 0.6, 0.016))
}

pub fn sole_stone(v: &mut Vary) -> Fx {
    let secs = v.range(0.05, 0.075);
    Fx::new(0.24)
        .layer(0.70, struck(0.38, &v.body(FLAGSTONE, 0.82)))
        .layer(0.60, rub(v, PINK, 1_600.0, secs))
        .at(0.012, 0.22, debris(220.0, PEBBLES, 0.09))
}

pub fn heel_grass(v: &mut Vary) -> Fx {
    let secs = v.range(0.08, 0.11);
    press(v, 0.75, 700.0, 0.05).layer(0.50, rub(v, PINK, 2_300.0, secs))
}

pub fn sole_grass(v: &mut Vary) -> Fx {
    let secs = v.range(0.10, 0.15);
    Fx::new(0.32)
        .layer(0.80, rub(v, PINK, 2_700.0, secs))
        .layer(0.50, grit(v, 620.0, 2_400.0, secs))
        .at(0.05, 0.28, rub(v, WHITE, 3_500.0, 0.09))
}

pub fn heel_dirt(v: &mut Vary) -> Fx {
    press(v, 0.70, 780.0, 0.050).layer(0.35, grit(v, 700.0, 1_700.0, 0.05))
}

pub fn sole_dirt(v: &mut Vary) -> Fx {
    let secs = v.range(0.07, 0.10);
    Fx::new(0.28)
        .layer(0.65, rub(v, PINK, 1_250.0, secs))
        .layer(0.60, grit(v, 950.0, 2_100.0, secs * 1.1))
        .at(0.02, 0.20, debris(170.0, PEBBLES, 0.08))
}

pub fn heel_water(v: &mut Vary) -> Fx {
    let slap = slide(v.near(3_600.0, 0.2), 900.0, 0.12);
    Fx::new(0.32)
        .layer(0.65, thump(v.near(150.0, 0.12), 80.0, 0.04, 0.080))
        .layer(0.80, noise(WHITE).bp(slap, 0.5).env(0.006, 0.13, 0.0, 0.0))
        .layer(0.25, bubbles(v, 4, 0.03, 0.12, 700.0, 1_900.0))
}

pub fn sole_water(v: &mut Vary) -> Fx {
    let drops = bubbles(v, 8, 0.02, 0.22, 800.0, 2_400.0);
    Fx::new(0.42)
        .layer(0.80, rub(v, PINK, 2_200.0, 0.17))
        .layer(0.45, drops)
}

pub fn heel_metal(v: &mut Vary) -> Fx {
    heel(v, PLATE, 0.9, 0.72)
}

pub fn sole_metal(v: &mut Vary) -> Fx {
    Fx::new(0.34)
        .layer(0.80, struck(0.40, &v.body(PLATE, 0.85)).decay(0.20))
        .layer(0.35, rub(v, PINK, 2_000.0, 0.06))
}

pub fn heel_crystal(v: &mut Vary) -> Fx {
    let size = v.range(0.92, 1.1);
    heel(v, FLAGSTONE, 0.8, 0.60).layer(0.60, struck(0.7, &v.body(GLASS, size)).decay(0.30))
}

pub fn sole_crystal(v: &mut Vary) -> Fx {
    Fx::new(0.36)
        .layer(0.55, rub(v, PINK, 1_900.0, 0.06))
        .layer(0.45, struck(0.5, &v.body(GLASS, 0.85)).decay(0.24))
        .at(0.02, 0.12, debris(160.0, GLASS, 0.10))
}

/// Silver's armoured boot answers the blow as well: thin plate held by leather, so it is short.
pub fn sabaton(v: &mut Vary) -> Fx {
    let size = v.range(0.92, 1.1);
    let rattle = v.range(0.016, 0.028);
    Fx::new(0.22)
        .layer(1.0, struck(0.70, &v.body(GREAVE, size)))
        .at(rattle, 0.30, struck(0.80, &v.body(GREAVE, size * 0.86)))
}

/// Tonnes of statue on one foot.
pub fn colossus_step(v: &mut Vary) -> Fx {
    Fx::new(0.60)
        .layer(1.0, thump(v.near(92.0, 0.08), 41.0, 0.05, 0.19))
        .layer(0.50, struck(0.32, &v.body(STATUE, 1.35)))
        .layer(0.24, puff(PINK, v.near(620.0, 0.2), 0.5, 0.09))
        .at(0.03, 0.16, debris(240.0, PEBBLES, 0.22))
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

/// Legs and air. The ground they leave or meet sounds apart, through the pieces of a step.
pub fn jump(v: &mut Vary) -> Fx {
    Fx::new(0.36)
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
        .layer(0.35, puff(PINK, 700.0, 0.4, 0.14))
        .at(
            turn,
            0.42,
            noise(PINK)
                .bp(arch(500.0, v.near(1_500.0, 0.15), 0.10, 0.22), 0.6)
                .env(0.10, 0.22, 0.0, 0.0),
        )
        .at(turn + 0.10, 0.40, thump(96.0, 58.0, 0.05, 0.12))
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

/// A hand dragging over the wall and the air rushing by. The steps come from the animation.
pub fn wall_run(v: &mut Vary) -> Fx {
    Fx::new(1.0)
        .layer(
            0.60,
            noise(PINK)
                .bp(
                    wander(v.near(1_100.0, 0.15), v.near(2_100.0, 0.15), 14.0, v.seed()),
                    0.8,
                )
                .env(0.05, 0.80, 0.0, 0.0),
        )
        .layer(0.24, debris(240.0, PEBBLES, 0.85))
        .layer(0.70, whoosh(300.0, 900.0, 0.6, 0.20, 0.60))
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
