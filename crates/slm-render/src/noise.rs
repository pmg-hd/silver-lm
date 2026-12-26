//! Tileable noise used by the sky, by surface variation and by dissolve effects.

use glam::{IVec2, Vec2};
use rayon::prelude::*;
use slm_core::math::Rng;

use crate::texture::Image;

fn hash(cell: IVec2, seed: u64) -> u64 {
    let key = (cell.x as u64) << 32 | cell.y as u32 as u64;
    Rng::new(key ^ seed.wrapping_mul(0x9E37_79B9)).next_u64()
}

fn hash_unit(cell: IVec2, seed: u64) -> f32 {
    (hash(cell, seed) >> 40) as f32 / (1u64 << 24) as f32
}

/// Gradient noise in about `[-1, 1]`, periodic every `period` cells.
pub fn gradient(p: Vec2, period: i32, seed: u64) -> f32 {
    let base = p.floor();
    let f = p - base;
    let cell = base.as_ivec2();
    let corner = |dx: i32, dy: i32| {
        let wrapped = (cell + IVec2::new(dx, dy)).rem_euclid(IVec2::splat(period));
        let angle = hash_unit(wrapped, seed) * std::f32::consts::TAU;
        Vec2::from_angle(angle).dot(f - Vec2::new(dx as f32, dy as f32))
    };
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let bottom = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * u.x;
    let top = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * u.x;
    (bottom + (top - bottom) * u.y) * 1.41
}

/// Distance to the nearest feature point in cells, periodic every `period` cells.
pub fn worley(p: Vec2, period: i32, seed: u64) -> f32 {
    let cell = p.floor().as_ivec2();
    let mut best = f32::MAX;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let c = cell + IVec2::new(dx, dy);
            let wrapped = c.rem_euclid(IVec2::splat(period));
            let jitter = Vec2::new(hash_unit(wrapped, seed), hash_unit(wrapped, seed + 101));
            best = best.min((c.as_vec2() + jitter).distance_squared(p));
        }
    }
    best.sqrt()
}

/// Sum of octaves. `basis` receives the scaled point and its period.
pub fn fbm(uv: Vec2, period: i32, octaves: u32, basis: impl Fn(Vec2, i32, u64) -> f32) -> f32 {
    let (mut sum, mut amplitude, mut total) = (0.0, 1.0, 0.0);
    for octave in 0..octaves {
        let cells = period << octave;
        sum += basis(uv * cells as f32, cells, octave as u64 * 7 + 1) * amplitude;
        total += amplitude;
        amplitude *= 0.5;
    }
    sum / total
}

/// RGBA: gradient fbm, billowy (inverted Worley) fbm, fine Worley, ridged fbm. Each `[0, 1]`.
pub fn tileable(size: u32) -> Image {
    let texel = |x: u32, y: u32| {
        let uv = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / size as f32;
        let soft = fbm(uv, 4, 6, gradient) * 0.9 + 0.5;
        let billow = 1.0 - fbm(uv, 5, 4, worley) * 1.05;
        let fine = worley(uv * 24.0, 24, 77);
        let ridged = 1.0 - fbm(uv, 6, 4, |p, n, s| gradient(p, n, s + 40).abs()) * 2.2;
        [soft, billow, fine, ridged]
    };
    let mut values: Vec<[f32; 4]> = (0..size * size)
        .into_par_iter()
        .map(|i| texel(i % size, i / size))
        .collect();
    // Stretch every channel to the full range so shader thresholds mean the same everywhere.
    for c in 0..4 {
        let (min, max) = values.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| {
            (lo.min(v[c]), hi.max(v[c]))
        });
        values
            .iter_mut()
            .for_each(|v| v[c] = (v[c] - min) / (max - min));
    }
    let rgba = values
        .iter()
        .flat_map(|v| v.map(|x| (x * 255.0 + 0.5) as u8))
        .collect();
    Image {
        width: size,
        height: size,
        rgba,
    }
}

/// Tile of a wavy water surface. RG: slope, B: height, A: caustics cast on the bottom, one quarter
/// of the average brightness being 0.25.
pub fn water(size: u32) -> Image {
    let mut rng = Rng::new(0x5EA);
    // Integer wave vectors keep the tile periodic.
    let waves: Vec<(Vec2, f32, f32)> = (0..56)
        .map(|_| {
            let k = Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU)) * rng.range(2.0, 13.0);
            let k = k.round();
            let amplitude = 1.0 / k.length().max(1.5).powf(1.35);
            (
                k * std::f32::consts::TAU,
                rng.range(0.0, std::f32::consts::TAU),
                amplitude,
            )
        })
        .collect();
    let surface = |uv: Vec2| {
        let (mut height, mut slope) = (0.0, Vec2::ZERO);
        for &(k, phase, amplitude) in &waves {
            let (s, c) = (k.dot(uv) + phase).sin_cos();
            // Squared crests: sharp ridges and wide troughs, like wind on a pond.
            let crest = (s * 0.5 + 0.5) * amplitude;
            height += (s * 0.5 + 0.5) * crest;
            slope += k * c * crest;
        }
        (height, slope)
    };
    let points: Vec<(f32, Vec2)> = (0..size * size)
        .into_par_iter()
        .map(|i| surface(Vec2::new((i % size) as f32, (i / size) as f32) / size as f32))
        .collect();
    let steep = points.iter().map(|p| p.1.length_squared()).sum::<f32>() / points.len() as f32;
    let steep = steep.sqrt();
    let (low, high) = points
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.0), h.max(p.0)));

    // Every light ray that crosses the surface lands on the bottom, shifted along the slope.
    const RAYS: u32 = 4;
    let mut light = vec![0.0f32; (size * size) as usize];
    let at = |x: i32, y: i32| {
        (y.rem_euclid(size as i32) * size as i32 + x.rem_euclid(size as i32)) as usize
    };
    let slope_at = |p: Vec2| {
        let base = p.floor();
        let f = p - base;
        let (x, y) = (base.x as i32, base.y as i32);
        let row = |y: i32| points[at(x, y)].1.lerp(points[at(x + 1, y)].1, f.x);
        row(y).lerp(row(y + 1), f.y)
    };
    let throw = size as f32 * 0.030 / steep;
    for i in 0..(size * RAYS) * (size * RAYS) {
        let p = Vec2::new((i % (size * RAYS)) as f32, (i / (size * RAYS)) as f32) / RAYS as f32;
        let hit = p - slope_at(p) * throw;
        let base = hit.floor();
        let f = hit - base;
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let w =
                (if dx == 0 { 1.0 - f.x } else { f.x }) * (if dy == 0 { 1.0 - f.y } else { f.y });
            light[at(base.x as i32 + dx, base.y as i32 + dy)] += w / (RAYS * RAYS) as f32;
        }
    }
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let rgba = points
        .iter()
        .zip(&light)
        .flat_map(|(&(height, slope), &light)| {
            let s = slope / steep * 0.16 + 0.5;
            [
                byte(s.x),
                byte(s.y),
                byte((height - low) / (high - low)),
                byte(light * 0.25),
            ]
        })
        .collect();
    Image {
        width: size,
        height: size,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_tiles() {
        for i in 0..32 {
            let y = i as f32 * 0.37;
            for basis in [gradient, worley] {
                let a = basis(Vec2::new(0.001, y), 12, 3);
                let b = basis(Vec2::new(12.001, y), 12, 3);
                assert!((a - b).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn channels_use_the_full_range() {
        let image = tileable(64);
        for c in 0..4 {
            let channel = image.rgba.iter().skip(c).step_by(4);
            assert_eq!(channel.clone().min(), Some(&0));
            assert_eq!(channel.max(), Some(&255));
        }
    }
}
