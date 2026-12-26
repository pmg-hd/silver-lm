//! Deterministic value noise and hashing.

use glam::{Vec2, Vec3};

fn hash(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

/// Uniform `0..1` value of an integer lattice point.
pub fn lattice(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let h = hash(
        (x as u32).wrapping_mul(0x9E37_79B1)
            ^ hash(
                (y as u32).wrapping_mul(0x85EB_CA77)
                    ^ hash((z as u32).wrapping_add(seed.wrapping_mul(0xC2B2_AE3D))),
            ),
    );
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth noise in `-1..1` with unit feature size.
pub fn noise3(p: Vec3, seed: u32) -> f32 {
    let base = p.floor();
    let f = p - base;
    let w = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (x, y, z) = (base.x as i32, base.y as i32, base.z as i32);
    let c = |dx: i32, dy: i32, dz: i32| lattice(x + dx, y + dy, z + dz, seed);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let plane = |dz: i32| {
        mix(
            mix(c(0, 0, dz), c(1, 0, dz), w.x),
            mix(c(0, 1, dz), c(1, 1, dz), w.x),
            w.y,
        )
    };
    mix(plane(0), plane(1), w.z) * 2.0 - 1.0
}

pub fn noise2(p: Vec2, seed: u32) -> f32 {
    noise3(Vec3::new(p.x, 0.37, p.y), seed)
}

pub fn fbm2(p: Vec2, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut amplitude, mut frequency, mut total) = (0.0, 1.0, 1.0, 0.0);
    for i in 0..octaves {
        sum += noise2(p * frequency, seed.wrapping_add(i * 101)) * amplitude;
        total += amplitude;
        amplitude *= 0.5;
        frequency *= 2.03;
    }
    sum / total
}

/// Stable seed derived from a position, so neighbouring pieces never share randomness.
pub fn seed_at(p: Vec3, salt: u64) -> u64 {
    let q = |v: f32| (v * 50.0).round() as i64 as u64;
    q(p.x).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ q(p.y).wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(21)
        ^ q(p.z).wrapping_mul(0x1656_67B1_9E37_79F9).rotate_left(43)
        ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93)
}
