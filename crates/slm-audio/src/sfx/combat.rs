//! Sword, pistols, enemies and what they do to each other.

use tono_core::dsl::Node;

use super::recipe::*;
use crate::synth::*;

// --- Sword ---

pub fn sword_draw(v: &mut Vary) -> Fx {
    let size = v.near(1.0, 0.03);
    // Steel sliding out of the scabbard, then the freed blade ringing.
    Fx::new(1.5)
        .layer(
            0.32,
            noise(WHITE)
                .bp(slide(1_700.0, 5_200.0, 0.26), 1.6)
                .env(0.10, 0.20, 0.0, 0.0),
        )
        .layer(
            0.30,
            noise(PINK)
                .bp(slide(900.0, 2_300.0, 0.26), 0.9)
                .env(0.08, 0.22, 0.0, 0.0),
        )
        .layer(0.30, struck(0.4, &v.body(FLAGSTONE, 0.7)))
        .at(0.22, 0.75, struck(0.9, &v.body(BLADE, size)))
        .at(0.22, 0.30, whoosh(700.0, 2_600.0, 0.8, 0.05, 0.22))
}

struct Swing {
    secs: f32,
    /// Centre of the moving air at its fastest.
    peak: f32,
    edge: f32,
    sing: f32,
    weight: f32,
}

/// Air pushed aside, the thin edge cutting through it, and the blade singing afterwards.
fn swing(v: &mut Vary, s: Swing) -> Fx {
    let peak = v.near(s.peak, 0.10);
    let edge = v.near(s.edge, 0.10);
    let attack = v.near(s.secs * 0.36, 0.12);
    let fall = v.near(s.secs * 0.62, 0.10);
    let size = v.near(1.0, 0.05);
    let sing = [
        (1_946.0 * size, 0.30, 1.0),
        (2_731.0 * size, 0.26, 0.6),
        (4_142.0 * size, 0.20, 0.4),
    ];
    let mut fx = Fx::new(s.secs + 0.36)
        .layer(1.0, whoosh(peak * 0.28, peak, 0.75, attack, fall))
        .at(
            attack * 0.35,
            0.48,
            noise(WHITE)
                .bp(arch(edge * 0.4, edge, attack * 0.65, fall * 0.8), 1.9)
                .env(attack * 0.6, fall * 0.8, 0.0, 0.0),
        )
        .at(
            attack * 0.5,
            s.sing,
            noise(WHITE)
                .env(attack * 0.4, fall * 0.4, 0.0, 0.0)
                .ring(&sing),
        );
    if s.weight > 0.0 {
        fx = fx
            .layer(
                s.weight,
                rumble(arch(120.0, 420.0, attack, fall)).env(attack, fall * 1.2, 0.0, 0.0),
            )
            .at(attack * 0.6, s.weight * 0.7, thump(118.0, 54.0, 0.20));
    }
    fx
}

pub fn swing_first(v: &mut Vary) -> Fx {
    swing(
        v,
        Swing {
            secs: 0.24,
            peak: 1_150.0,
            edge: 3_300.0,
            sing: 0.12,
            weight: 0.0,
        },
    )
}

pub fn swing_second(v: &mut Vary) -> Fx {
    swing(
        v,
        Swing {
            secs: 0.22,
            peak: 1_420.0,
            edge: 3_900.0,
            sing: 0.15,
            weight: 0.0,
        },
    )
}

pub fn swing_third(v: &mut Vary) -> Fx {
    swing(
        v,
        Swing {
            secs: 0.20,
            peak: 1_760.0,
            edge: 4_600.0,
            sing: 0.18,
            weight: 0.12,
        },
    )
}

pub fn swing_last(v: &mut Vary) -> Fx {
    swing(
        v,
        Swing {
            secs: 0.34,
            peak: 1_950.0,
            edge: 5_000.0,
            sing: 0.26,
            weight: 0.45,
        },
    )
}

pub fn swing_heavy(v: &mut Vary) -> Fx {
    swing(
        v,
        Swing {
            secs: 0.44,
            peak: 980.0,
            edge: 2_900.0,
            sing: 0.18,
            weight: 0.75,
        },
    )
}

pub fn hit_stone(v: &mut Vary) -> Fx {
    Fx::new(0.7)
        .layer(0.50, noise(WHITE).bp(2_600.0, 0.4).decay(0.030))
        .layer(0.75, thump(v.near(165.0, 0.08), 52.0, 0.17))
        .at(0.02, 0.26, debris(520.0, PEBBLES, 0.42))
        .glue(1.5)
}

pub fn hit_metal(v: &mut Vary) -> Fx {
    Fx::new(0.6)
        .layer(0.50, noise(WHITE).bp(3_200.0, 0.4).decay(0.022))
        .layer(0.65, thump(v.near(180.0, 0.08), 58.0, 0.14))
        .at(0.01, 0.12, dust(240.0, 0.0008).hp(2_400.0, 0.7).decay(0.25))
        .glue(1.4)
}

pub fn hit_crystal(v: &mut Vary) -> Fx {
    Fx::new(0.9)
        .layer(0.45, noise(WHITE).bp(3_400.0, 0.5).decay(0.020))
        .layer(0.55, thump(v.near(170.0, 0.08), 60.0, 0.13))
        .at(0.03, 0.30, debris(170.0, GLASS, 0.50))
        .glue(1.3)
}

/// Armour cloth and leather: no ring, all weight.
pub fn hit_body(v: &mut Vary) -> Fx {
    let leather: &[(f32, f32, f32)] = &[
        (172.0, 0.07, 1.0),
        (318.0, 0.06, 0.8),
        (590.0, 0.04, 0.6),
        (1_050.0, 0.025, 0.4),
    ];
    let size = v.range(0.9, 1.15);
    Fx::new(0.55)
        .layer(1.0, thump(v.near(190.0, 0.08), 54.0, 0.16))
        .layer(0.65, struck(0.35, &v.body(leather, size)))
        .layer(0.55, puff(PINK, v.near(1_500.0, 0.12), 0.5, 0.060))
        .at(
            0.012,
            0.34,
            noise(WHITE)
                .bp(slide(4_200.0, 1_700.0, 0.10), 0.9)
                .env(0.008, 0.11, 0.0, 0.0),
        )
        .glue(1.5)
}

/// Added under any heavy hit.
pub fn hit_weight(v: &mut Vary) -> Fx {
    Fx::new(0.8)
        .layer(1.0, thump(v.near(128.0, 0.06), 34.0, 0.36))
        .layer(0.50, rumble(slide(1_800.0, 160.0, 0.18)).decay(0.32))
        .layer(0.40, noise(PINK).bp(1_300.0, 0.4).decay(0.08))
        .glue(2.0)
}

// --- Aether pistols: compact, punchy, with a crystalline tail ---

pub fn pistol_draw(v: &mut Vary) -> Fx {
    let latch: &[(f32, f32, f32)] = &[
        (820.0, 0.05, 0.8),
        (1_640.0, 0.06, 1.0),
        (2_710.0, 0.05, 0.7),
        (4_300.0, 0.03, 0.3),
    ];
    Fx::new(0.7)
        .layer(0.50, noise(PINK).bp(1_400.0, 0.7).env(0.03, 0.09, 0.0, 0.0))
        .at(0.08, 0.70, struck(0.8, &v.body(latch, 1.0)))
        .at(0.15, 0.85, struck(0.8, &v.body(latch, 0.86)))
        .at(
            0.17,
            0.34,
            fm(slide(220.0, 880.0, 0.22), 2.0, slide(1.2, 0.2, 0.3))
                .env(0.08, 0.32, 0.0, 0.0)
                .lp(3_500.0, 0.7),
        )
}

fn pistol(v: &mut Vary, tune: f32, tail_note: f32) -> Fx {
    let k = tune * v.near(1.0, 0.035);
    let tail = midi_hz(tail_note);
    let ring = [
        (tail, 0.42, 1.0),
        (tail * 2.003, 0.30, 0.5),
        (tail * 3.01, 0.20, 0.25),
    ];
    Fx::new(0.75)
        // Snap, crack, charge leaving the barrel, chest.
        .layer(0.55, noise(WHITE).hp(1_400.0, 0.7).decay(0.012))
        .layer(
            0.80,
            noise(WHITE)
                .lp(slide(7_500.0, 700.0, 0.10), 0.6)
                .decay(0.13),
        )
        .layer(
            0.85,
            fm(
                slide(1_950.0 * k, 185.0 * k, 0.075),
                1.41,
                slide(5.5, 0.3, 0.09),
            )
            .decay(0.15),
        )
        .layer(1.0, thump(245.0 * k, 52.0 * k, 0.17))
        .at(0.012, 0.20, struck(0.8, &ring))
        .at(
            0.02,
            0.24,
            noise(PINK).bp(slide(2_400.0, 600.0, 0.30), 0.6).decay(0.36),
        )
        .glue(2.2)
}

pub fn pistol_right(v: &mut Vary) -> Fx {
    pistol(v, 1.0, 81.0)
}

pub fn pistol_left(v: &mut Vary) -> Fx {
    pistol(v, 0.90, 76.0)
}

/// Syndicate rifles run on unstable red aether: buzzing, torn, off balance.
pub fn rifle_shot(v: &mut Vary) -> Fx {
    let k = v.near(1.0, 0.06);
    let torn = Node::Mul {
        inputs: vec![
            saw(slide(880.0 * k, 96.0 * k, 0.13)),
            sine(slide(311.0 * k, 73.0 * k, 0.16)),
        ],
    };
    Fx::new(0.70)
        .layer(0.45, noise(WHITE).hp(1_200.0, 0.7).decay(0.014))
        .layer(
            1.0,
            torn.drive(3.0)
                .lp(slide(5_200.0, 900.0, 0.20), 0.8)
                .decay(0.22),
        )
        .layer(0.75, thump(200.0 * k, 46.0, 0.17))
        .layer(
            0.45,
            noise(PINK).bp(slide(2_600.0, 700.0, 0.12), 0.6).decay(0.16),
        )
        .at(
            0.03,
            0.26,
            dust(300.0, 0.0012)
                .bp(wander(1_600.0, 3_400.0, 22.0, 3), 1.2)
                .decay(0.42),
        )
        .glue(1.8)
}

// --- Bullet impacts ---

pub fn impact_stone(v: &mut Vary) -> Fx {
    Fx::new(0.45)
        .layer(0.55, puff(WHITE, v.near(2_500.0, 0.2), 0.5, 0.045))
        .at(0.015, 0.35, debris(420.0, PEBBLES, 0.30))
}

pub fn impact_metal(v: &mut Vary) -> Fx {
    Fx::new(0.35)
        .layer(0.55, puff(WHITE, v.near(3_200.0, 0.15), 0.5, 0.022))
        // Sparks flying off. What rings is computed live.
        .at(
            0.006,
            0.22,
            dust(420.0, 0.0007).hp(2_800.0, 0.7).decay(0.16),
        )
}

pub fn impact_crystal(v: &mut Vary) -> Fx {
    Fx::new(0.60)
        .layer(0.30, puff(WHITE, v.near(3_600.0, 0.1), 0.6, 0.018))
        .at(0.02, 0.28, debris(150.0, GLASS, 0.40))
}

pub fn impact_soft(v: &mut Vary) -> Fx {
    Fx::new(0.28)
        .layer(0.90, thump(v.near(170.0, 0.12), 72.0, 0.08))
        .layer(0.60, puff(PINK, v.near(1_100.0, 0.2), 0.5, 0.05))
        .at(0.01, 0.22, dust(700.0, 0.0010).bp(2_200.0, 0.7).decay(0.14))
}

pub fn impact_water(v: &mut Vary) -> Fx {
    let drops = bubbles(v, 9, 0.02, 0.28, 700.0, 2_300.0);
    Fx::new(0.50)
        .layer(0.70, thump(v.near(330.0, 0.15), 120.0, 0.08))
        .layer(
            0.75,
            noise(WHITE)
                .bp(slide(3_200.0, 1_000.0, 0.16), 0.5)
                .env(0.006, 0.18, 0.0, 0.0),
        )
        .layer(0.50, drops)
}

// --- Defence ---

/// Light catching the edge: an upward flick A6 to E7 whose bloom closes when the blow lands on a
/// default parry lead.
pub fn telegraph(_: &mut Vary) -> Fx {
    let (low, high) = (midi_hz(93.0), midi_hz(100.0));
    let glint = |hz: f32, t60: f32| {
        struck(
            0.95,
            &[
                (hz, t60, 1.0),
                (hz * 1.003, t60, 0.6),
                (hz * 2.76, t60 * 0.3, 0.12),
                (hz * 0.5, t60 * 0.8, 0.35),
            ],
        )
    };
    Fx::new(0.62)
        .layer(0.55, glint(low, 0.16))
        .at(0.055, 1.0, glint(high, 0.52))
        .layer(
            0.16,
            noise(WHITE)
                .bp(slide(2_400.0, 6_200.0, 0.10), 2.2)
                .env(0.05, 0.09, 0.0, 0.0),
        )
        .at(
            0.05,
            0.16,
            noise(PINK)
                .bp(slide(1_300.0, 3_600.0, 0.34), 1.6)
                .swell(0.34)
                .env(0.30, 0.05, 0.0, 0.0),
        )
}

/// Get out of the way: low, red and beating, in another register than the parry cue.
pub fn telegraph_danger(_: &mut Vary) -> Fx {
    let low = midi_hz(51.0);
    let growl = |hz: f32| fm(slide(hz * 0.94, hz, 0.06), 1.0, slide(4.2, 1.1, 0.40));
    Fx::new(0.80)
        .layer(0.80, growl(low).lp(2_600.0, 0.7).env(0.012, 0.55, 0.0, 0.0))
        .layer(
            0.70,
            growl(low * 1.059)
                .lp(2_600.0, 0.7)
                .env(0.012, 0.55, 0.0, 0.0),
        )
        .layer(
            0.42,
            growl(low * 2.0).lp(3_400.0, 0.7).env(0.008, 0.30, 0.0, 0.0),
        )
        .at(
            0.11,
            0.42,
            growl(low * 2.0).lp(3_400.0, 0.7).env(0.008, 0.32, 0.0, 0.0),
        )
        .layer(0.60, thump(120.0, 58.0, 0.22))
        .layer(
            0.22,
            noise(PINK)
                .bp(slide(700.0, 2_600.0, 0.30), 1.0)
                .env(0.24, 0.10, 0.0, 0.0),
        )
        .glue(1.4)
}

pub fn parry(v: &mut Vary) -> Fx {
    let size = v.range(0.93, 1.08);
    Fx::new(1.1)
        .layer(0.55, noise(WHITE).bp(3_000.0, 0.4).decay(0.020))
        .layer(0.90, struck(0.92, &v.body(BLADE, size)))
        .layer(0.50, struck(0.7, &v.body(PLATE, 0.75)).decay(0.24))
        .layer(0.55, thump(190.0, 70.0, 0.12))
        .at(
            0.012,
            0.32,
            struck(0.92, &v.body(BLADE, size * 1.09)).decay(0.5),
        )
        .glue(1.3)
}

/// The clash of a perfect parry; the crystalline ring is a sound of its own, see [`parry_ring`].
pub fn parry_perfect(v: &mut Vary) -> Fx {
    let size = v.range(0.96, 1.04);
    Fx::new(1.4)
        .layer(0.70, noise(WHITE).bp(3_400.0, 0.35).decay(0.016))
        .layer(1.0, thump(210.0, 44.0, 0.30))
        .layer(0.80, struck(0.95, &v.body(BLADE, size * 0.92)))
        .layer(0.55, struck(0.85, &v.body(PLATE, 0.62)).decay(0.35))
        .layer(
            0.40,
            noise(PINK).lp(slide(7_000.0, 500.0, 0.22), 0.6).decay(0.26),
        )
        .at(0.02, 0.14, dust(420.0, 0.0008).hp(3_000.0, 0.7).decay(0.42))
        .glue(1.9)
}

pub fn parry_ring(_: &mut Vary) -> Fx {
    let d6 = midi_hz(86.0);
    // Pairs of partials a hertz apart beat slowly, which makes the ring shimmer.
    let bell = [
        (d6, 2.6, 1.0),
        (d6 + 1.3, 2.4, 0.8),
        (d6 * 0.5, 2.2, 0.55),
        (d6 * 1.5, 1.7, 0.40),
        (d6 * 2.0 + 1.9, 1.4, 0.42),
        (d6 * 2.76, 0.8, 0.22),
        (d6 * 4.07, 0.45, 0.10),
    ];
    Fx::new(2.4).layer(1.0, struck(0.9, &bell)).layer(
        0.16,
        noise(WHITE)
            .bp(slide(3_000.0, 7_500.0, 0.25), 2.0)
            .env(0.02, 0.35, 0.0, 0.0),
    )
}

pub fn dodge(v: &mut Vary) -> Fx {
    Fx::new(0.45)
        .layer(1.0, whoosh(380.0, v.near(1_350.0, 0.14), 0.7, 0.06, 0.20))
        .layer(
            0.50,
            noise(WHITE)
                .bp(arch(900.0, v.near(2_900.0, 0.15), 0.05, 0.12), 0.9)
                .env(0.04, 0.13, 0.0, 0.0),
        )
        .layer(0.38, struck(0.4, &v.body(FLAGSTONE, 1.1)))
        .at(
            0.17,
            0.30,
            noise(PINK).bp(1_500.0, 0.6).env(0.02, 0.09, 0.0, 0.0),
        )
}

/// Time stretches: air is sucked in, the bottom drops out, light hangs in the air.
pub fn dodge_perfect(v: &mut Vary) -> Fx {
    let glitter = sparkle(v, 14, 0.12, 1.10, 1.0);
    Fx::new(2.0)
        .layer(
            0.55,
            noise(PINK)
                .bp(slide(500.0, 3_800.0, 0.14), 1.0)
                .swell(0.14)
                .env(0.13, 0.05, 0.0, 0.0),
        )
        .at(
            0.12,
            1.0,
            sine(slide(260.0, 38.0, 0.55)).env(0.015, 1.10, 0.0, 0.0),
        )
        .at(
            0.12,
            0.40,
            noise(PINK)
                .bp(slide(4_200.0, 260.0, 0.80), 0.9)
                .env(0.02, 0.95, 0.0, 0.0),
        )
        .at(
            0.12,
            0.34,
            struck(
                0.8,
                &[
                    (1_174.7, 1.5, 1.0),
                    (1_760.0, 1.2, 0.7),
                    (2_637.0, 0.9, 0.5),
                    (1_178.0, 1.5, 0.8),
                ],
            ),
        )
        .layer(0.20, glitter)
        .glue(1.2)
}

// --- Among several enemies ---

/// Air around a body that turns in flight: one long breath that opens and closes, with skirts and
/// hair fluttering through it. No thump, she has no weight here.
pub fn leap_wind(v: &mut Vary) -> Fx {
    let top = v.near(1_050.0, 0.12);
    let mut fx = Fx::new(0.75)
        .layer(1.0, whoosh(300.0, top, 0.6, 0.20, 0.34))
        .at(
            0.06,
            0.34,
            noise(WHITE)
                .bp(arch(1_400.0, v.near(3_800.0, 0.12), 0.16, 0.26), 1.2)
                .env(0.14, 0.26, 0.0, 0.0),
        );
    let mut beat = v.range(0.07, 0.10);
    for gain in [0.40, 0.30, 0.20, 0.12] {
        fx = fx.at(
            beat,
            gain,
            noise(PINK)
                .bp(v.near(1_500.0, 0.25), 0.8)
                .env(0.018, 0.05, 0.0, 0.0),
        );
        beat += v.range(0.065, 0.095);
    }
    fx
}

/// Somebody draws breath and raises his arm behind her.
pub fn behind(v: &mut Vary) -> Fx {
    let chest = [
        (v.near(210.0, 0.06), 0.05, 1.0),
        (v.near(430.0, 0.06), 0.035, 0.6),
        (v.near(980.0, 0.08), 0.02, 0.25),
    ];
    Fx::new(0.60)
        .layer(
            1.0,
            noise(PINK)
                .ring(&chest)
                .swell(0.22)
                .env(0.20, 0.18, 0.0, 0.0),
        )
        .layer(
            0.55,
            rumble(slide(70.0, 130.0, 0.30)).env(0.22, 0.20, 0.0, 0.0),
        )
        .at(
            0.10,
            0.22,
            noise(PINK)
                .bp(v.near(700.0, 0.15), 0.8)
                .env(0.12, 0.12, 0.0, 0.0),
        )
}

/// A gauntlet closing on a sleeve and the straps under it.
pub fn grip(v: &mut Vary) -> Fx {
    let size = v.range(0.9, 1.1);
    Fx::new(0.34)
        .layer(0.75, thump(v.near(150.0, 0.08), 80.0, 0.07))
        .layer(0.60, noise(PINK).bp(v.near(900.0, 0.15), 0.7).decay(0.045))
        .at(0.012, 0.18, struck(0.3, &v.body(BLADE, 0.55 * size)))
        .at(
            0.05,
            0.40,
            noise(PINK)
                .bp(v.near(1_700.0, 0.2), 0.9)
                .env(0.03, 0.10, 0.0, 0.0),
        )
}

/// A whole man leaving her hands: slower and lower air than any blade.
pub fn hurl(v: &mut Vary) -> Fx {
    Fx::new(0.70)
        .layer(1.0, whoosh(170.0, v.near(640.0, 0.10), 0.7, 0.10, 0.36))
        .layer(
            0.45,
            rumble(arch(80.0, 240.0, 0.10, 0.30)).env(0.09, 0.32, 0.0, 0.0),
        )
        .at(
            0.05,
            0.35,
            noise(PINK)
                .bp(v.near(1_900.0, 0.15), 0.8)
                .env(0.04, 0.16, 0.0, 0.0),
        )
}

// --- Silver in trouble, and out of it ---

pub fn hurt(v: &mut Vary) -> Fx {
    let size = v.range(0.9, 1.15);
    Fx::new(0.65)
        .layer(1.0, thump(v.near(160.0, 0.08), 42.0, 0.24))
        .layer(0.55, puff(PINK, v.near(900.0, 0.12), 0.4, 0.085))
        .layer(0.42, struck(0.6, &v.body(PLATE, size)).decay(0.16))
        .at(
            0.02,
            0.25,
            noise(WHITE)
                .bp(slide(2_600.0, 900.0, 0.18), 0.7)
                .decay(0.22),
        )
        .glue(1.9)
}

pub fn down(_: &mut Vary) -> Fx {
    let fading = |hz: f32| fm(slide(hz, hz * 0.70, 2.4), 1.0, slide(1.6, 0.1, 2.0));
    Fx::new(3.4)
        .layer(1.0, boom(120.0, 28.0, 0.20, 1.10))
        .layer(0.45, rumble(slide(1_600.0, 90.0, 1.20)).decay(1.60))
        .layer(
            0.34,
            fading(146.8).lp(1_100.0, 0.7).env(0.05, 2.8, 0.0, 0.0),
        )
        .layer(
            0.26,
            fading(220.0).lp(1_400.0, 0.7).env(0.05, 2.4, 0.0, 0.0),
        )
        .at(
            0.05,
            0.16,
            struck(0.8, &[(1_174.7, 1.8, 1.0), (1_108.7, 1.6, 0.7)]),
        )
        .glue(1.3)
}

pub fn respawn(v: &mut Vary) -> Fx {
    let glitter = sparkle(v, 18, 0.30, 1.10, 1.0);
    let voice = |hz: f32, late: f32| {
        sine(hz)
            .env(0.7 + late, 1.1, 0.0, 0.0)
            .chorus(0.7, 0.4, 0.4)
    };
    Fx::new(2.4)
        .layer(0.60, voice(293.7, 0.0))
        .layer(0.50, voice(440.0, 0.1))
        .layer(0.40, voice(659.3, 0.2))
        .layer(
            0.40,
            noise(PINK)
                .bp(slide(400.0, 3_200.0, 0.90), 1.0)
                .env(0.80, 0.50, 0.0, 0.0),
        )
        .layer(0.34, glitter)
        .at(0.85, 0.60, thump(90.0, 48.0, 0.40))
}

pub fn heal(v: &mut Vary) -> Fx {
    let glitter = sparkle(v, 10, 0.24, 0.70, 0.0);
    let pour = bubbles(v, 14, 0.06, 0.40, 520.0, 1_500.0);
    let warm = |hz: f32| sine(hz).env(0.25, 1.05, 0.0, 0.0).chorus(0.8, 0.4, 0.4);
    Fx::new(1.7)
        .layer(0.50, struck(0.8, &v.body(GLASS, 0.9)).decay(0.18))
        .layer(0.38, pour)
        .at(0.15, 0.80, warm(293.7))
        .at(0.22, 0.62, warm(440.0))
        .at(0.29, 0.50, warm(587.3))
        .layer(0.36, glitter)
}

// --- Enemies ---

/// Noticed: two dry strikes and a tense minor second.
pub fn alert(v: &mut Vary) -> Fx {
    let k = v.near(1.0, 0.02);
    let tense = |hz: f32| {
        unison(hz * k, 3, 12.0)
            .lp(slide(900.0, 2_600.0, 0.10), 0.8)
            .env(0.02, 0.38, 0.0, 0.0)
    };
    Fx::new(0.62)
        .layer(0.70, struck(0.7, &v.body(FLAGSTONE, 0.55)))
        .at(0.075, 0.90, struck(0.7, &v.body(FLAGSTONE, 0.45)))
        .at(0.07, 0.55, tense(293.7))
        .at(0.07, 0.42, tense(311.1))
        .at(0.07, 0.30, tense(587.3))
}

pub fn stagger(v: &mut Vary) -> Fx {
    let size = v.range(0.9, 1.2);
    Fx::new(0.85)
        .layer(0.80, struck(0.5, &v.body(STATUE, size)))
        .layer(1.0, thump(150.0, 48.0, 0.24))
        .layer(0.40, noise(WHITE).bp(1_800.0, 0.4).decay(0.05))
        .at(
            0.05,
            0.28,
            fm(slide(233.0, 98.0, 0.45), 1.0, slide(2.2, 0.4, 0.4))
                .lp(1_400.0, 0.7)
                .tremolo(13.0, 0.7)
                .env(0.01, 0.50, 0.0, 0.0),
        )
        .at(0.03, 0.22, debris(360.0, PEBBLES, 0.40))
        .glue(1.5)
}

/// Stone coming apart: a crack, blocks tumbling, gravel, and the inner light going out.
fn crumble(v: &mut Vary, secs: f32, size: f32, blocks: u32) -> Fx {
    let mut fx = Fx::new(secs)
        .layer(0.80, noise(WHITE).bp(1_700.0, 0.35).decay(0.06))
        .layer(1.0, thump(135.0 / size, 36.0, 0.45 * size))
        .layer(0.70, struck(0.5, &v.body(STATUE, size)))
        .at(0.05, 0.40, debris(700.0, PEBBLES, secs * 0.75))
        .at(
            0.05,
            0.36,
            rumble(slide(1_100.0, 160.0, secs * 0.6)).decay(secs * 0.7),
        );
    for i in 0..blocks {
        let along = (i as f32 + v.unit()) / blocks as f32;
        let at = 0.10 + along * secs * 0.55;
        let weight = v.range(0.75, 1.35) * size;
        let gain = v.range(0.45, 0.9) * (1.0 - along * 0.6);
        fx = fx.at(at, gain, struck(0.45, &v.body(STATUE, weight))).at(
            at,
            gain * 0.6,
            thump(110.0 / weight, 48.0 / weight.sqrt(), 0.16),
        );
    }
    fx
}

pub fn death_stone(v: &mut Vary) -> Fx {
    crumble(v, 2.0, 1.05, 6)
        .at(
            0.02,
            0.22,
            fm(slide(233.0, 49.0, 0.90), 1.0, slide(2.4, 0.2, 0.9))
                .lp(1_300.0, 0.7)
                .env(0.01, 0.95, 0.0, 0.0),
        )
        .glue(1.6)
}

pub fn death_warden(v: &mut Vary) -> Fx {
    let light = sparkle(v, 30, 0.9, 2.2, 1.0);
    crumble(v, 5.2, 1.5, 13)
        .at(
            0.0,
            0.55,
            noise(WHITE)
                .lp(slide(6_500.0, 200.0, 0.70), 0.6)
                .decay(0.90),
        )
        .at(
            0.05,
            0.36,
            fm(slide(196.0, 36.7, 2.4), 1.0, slide(3.0, 0.2, 2.4))
                .lp(1_200.0, 0.7)
                .env(0.02, 2.6, 0.0, 0.0),
        )
        .layer(0.14, light)
        .glue(1.9)
}

/// Breath and cloth giving way. The body is heard when it reaches the floor.
pub fn death_trooper(v: &mut Vary) -> Fx {
    Fx::new(1.15)
        .layer(
            0.70,
            noise(PINK)
                .bp(v.near(1_100.0, 0.1), 0.6)
                .env(0.04, 0.20, 0.0, 0.0),
        )
        .layer(0.50, puff(PINK, 700.0, 0.5, 0.10))
        // The radio on the shoulder dies last.
        .at(
            0.90,
            0.30,
            noise(WHITE).bp(1_900.0, 1.8).env(0.004, 0.20, 0.0, 0.0),
        )
        .glue(1.3)
}

pub fn death_drone(v: &mut Vary) -> Fx {
    let k = v.near(1.0, 0.07);
    Fx::new(1.6)
        .layer(
            0.70,
            noise(WHITE)
                .lp(slide(6_500.0, 400.0, 0.24), 0.6)
                .decay(0.40),
        )
        .layer(1.0, thump(170.0, 40.0, 0.32))
        .layer(0.55, struck(0.8, &v.body(PLATE, 0.8)))
        .at(
            0.04,
            0.50,
            saw(slide(920.0 * k, 88.0 * k, 0.75))
                .drive(2.0)
                .lp(slide(3_600.0, 600.0, 0.75), 0.9)
                .tremolo(27.0, 0.6)
                .env(0.01, 0.80, 0.0, 0.0),
        )
        .at(
            0.02,
            0.40,
            dust(240.0, 0.0010)
                .bp(wander(1_700.0, 4_200.0, 18.0, 9), 1.1)
                .decay(0.80),
        )
        .glue(1.7)
}

/// The Warden's shield bends, screams and comes off. It lands later, wherever it is thrown.
pub fn shield_torn(v: &mut Vary) -> Fx {
    let groan = unison(slide(92.0, 210.0, 0.70), 3, 26.0)
        .fold(slide(1.2, 3.2, 0.60))
        .ring(&[
            (232.0, 0.20, 1.0),
            (418.0, 0.24, 0.9),
            (871.0, 0.18, 0.8),
            (1_430.0, 0.14, 0.7),
            (2_250.0, 0.10, 0.45),
        ]);
    Fx::new(1.5)
        .layer(0.70, struck(0.8, &v.body(PLATE, 1.3)))
        .layer(0.80, groan.env(0.10, 0.75, 0.0, 0.0))
        .layer(
            0.34,
            dust(900.0, 0.0010).ring(PLATE).env(0.15, 0.65, 0.0, 0.0),
        )
        .layer(0.60, thump(150.0, 44.0, 0.30))
        .glue(1.7)
}

/// Quiet and final: a grab and an effort. The body is heard when it reaches the floor.
pub fn takedown(v: &mut Vary) -> Fx {
    Fx::new(1.0)
        .layer(
            0.65,
            noise(PINK)
                .bp(arch(700.0, 2_000.0, 0.05, 0.12), 0.7)
                .env(0.04, 0.13, 0.0, 0.0),
        )
        .at(0.10, 1.0, thump(v.near(160.0, 0.08), 56.0, 0.14))
        .at(0.10, 0.45, puff(PINK, 1_000.0, 0.5, 0.05))
        .at(
            0.26,
            0.34,
            noise(PINK).bp(1_300.0, 0.6).env(0.08, 0.16, 0.0, 0.0),
        )
        .glue(1.2)
}
