//! The tileable surface library: three texture arrays with one layer per [`Surface`].
//!
//! Files that do not exist are replaced by a simple procedural stand-in, so the renderer always
//! works and missing art is obvious in the log rather than fatal.

use glam::{Vec2, Vec3};
use rayon::prelude::*;
use slm_core::material::Surface;

use crate::noise::{fbm, gradient, worley};
use crate::texture::{Content, Image, linear_to_srgb, upload_array};

const FALLBACK_SIZE: u32 = 512;

pub struct SurfaceArrays {
    pub albedo: wgpu::TextureView,
    pub normal: wgpu::TextureView,
    pub orm: wgpu::TextureView,
}

impl SurfaceArrays {
    /// `max_size` caps the resolution of a layer to bound video memory.
    pub fn load(device: &wgpu::Device, queue: &wgpu::Queue, max_size: u32) -> Self {
        let maps: Vec<[Image; 3]> = Surface::ALL
            .into_par_iter()
            .map(|surface| {
                read(surface).unwrap_or_else(|e| {
                    log::warn!(
                        "surface `{}` uses a procedural stand-in: {e:#}",
                        surface.file_stem()
                    );
                    synthesise(surface, FALLBACK_SIZE)
                })
            })
            .collect();
        let largest = maps
            .iter()
            .flatten()
            .map(|i| i.width.max(i.height))
            .max()
            .unwrap_or(1);
        let size = largest.next_power_of_two().min(max_size);
        let upload = |slot: usize, label: &str, content: Content| {
            let layers: Vec<Vec<Image>> = maps
                .par_iter()
                .map(|images| images[slot].clone().resized(size, size).mip_chain(content))
                .collect();
            upload_array(device, queue, label, content, &layers).create_view(
                &wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    ..Default::default()
                },
            )
        };
        Self {
            albedo: upload(0, "surface albedo", Content::Color),
            normal: upload(1, "surface normal", Content::Normal),
            orm: upload(2, "surface orm", Content::Data),
        }
    }
}

fn read(surface: Surface) -> anyhow::Result<[Image; 3]> {
    let open = |kind: &str| -> anyhow::Result<Image> {
        let bytes = slm_core::assets::read_bytes(&format!(
            "textures/surfaces/{}_{kind}.png",
            surface.file_stem()
        ))?;
        let decoded = image::load_from_memory(&bytes)?.into_rgba8();
        Ok(Image {
            width: decoded.width(),
            height: decoded.height(),
            rgba: decoded.into_raw(),
        })
    };
    Ok([open("albedo")?, open("normal")?, open("orm")?])
}

/// Running-bond masonry: `(distance to the joint 0..1, stone id)`.
fn masonry(uv: Vec2, columns: f32, rows: f32) -> (f32, f32) {
    let row = (uv.y * rows).floor();
    let x = uv.x * columns + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
    let cell = Vec2::new(x.fract(), (uv.y * rows).fract());
    let edge = (cell.min(1.0 - cell) / Vec2::new(rows / columns, 1.0).min(Vec2::ONE)).min_element();
    let id = ((x.floor().rem_euclid(columns) * 12.99 + row * 78.23).sin() * 43758.55)
        .fract()
        .abs();
    ((edge * 14.0).min(1.0), id)
}

/// Height in `[0, 1]`, linear albedo and roughness at one point of the tile.
fn sample(surface: Surface, uv: Vec2) -> (f32, Vec3, f32) {
    let soft = |cells: i32, octaves: u32| fbm(uv, cells, octaves, gradient) * 0.5 + 0.5;
    let grain = soft(24, 3);
    let broad = soft(3, 4);
    let limestone = Vec3::new(0.55, 0.50, 0.41);
    match surface {
        Surface::LimestoneBlocks | Surface::Paving => {
            let paving = surface == Surface::Paving;
            let (joint, id) = if paving {
                masonry(uv, 2.0, 2.0)
            } else {
                masonry(uv, 2.0, 4.0)
            };
            let worn = joint * (0.82 + 0.18 * grain) - 0.12 * id;
            let stone = limestone * (0.80 + 0.22 * id + 0.35 * (broad - 0.5));
            let filler = if paving {
                Vec3::new(0.16, 0.22, 0.08)
            } else {
                Vec3::new(0.24, 0.21, 0.17)
            };
            (worn, filler.lerp(stone, joint), 0.78 + 0.15 * (1.0 - joint))
        }
        Surface::LimestoneFine => (
            0.6 + 0.3 * grain * broad,
            limestone * (0.88 + 0.24 * broad),
            0.72,
        ),
        Surface::CarvedTrim => {
            let wave = ((uv.x * 8.0 * std::f32::consts::TAU).sin() * 0.18 + 0.5 - uv.y).abs();
            let band = (1.0 - (wave - 0.05).abs() * 22.0).clamp(0.0, 1.0);
            (0.75 - 0.5 * band, limestone * (1.02 - 0.45 * band), 0.7)
        }
        Surface::Cliff => {
            let strata = fbm(uv * Vec2::new(1.0, 1.0), 3, 5, |p, n, s| {
                1.0 - gradient(p, n, s).abs() * 2.0
            });
            let cracks = (worley(uv * 6.0, 6, 9) * 1.4).min(1.0);
            let h = (strata * 0.6 + cracks * 0.4).clamp(0.0, 1.0);
            (
                h,
                Vec3::new(0.36, 0.33, 0.29).lerp(Vec3::new(0.52, 0.48, 0.41), h),
                0.88,
            )
        }
        Surface::Meadow => {
            let tone = Vec3::new(0.10, 0.22, 0.035).lerp(Vec3::new(0.26, 0.40, 0.08), soft(8, 5));
            (soft(16, 4), tone, 0.95)
        }
        Surface::Dirt => {
            let pebble = 1.0 - (worley(uv * 18.0, 18, 5) * 1.6).min(1.0);
            let tone = Vec3::new(0.30, 0.22, 0.14)
                .lerp(Vec3::new(0.46, 0.38, 0.28), pebble * 0.6 + broad * 0.4);
            (0.4 * broad + 0.6 * pebble, tone, 0.92)
        }
        Surface::Bark => {
            let ridge = fbm(uv * Vec2::ONE, 6, 4, |p, n, s| {
                1.0 - gradient(Vec2::new(p.x, p.y * 0.5), n, s).abs() * 2.2
            });
            (
                ridge,
                Vec3::new(0.12, 0.085, 0.06).lerp(Vec3::new(0.30, 0.23, 0.17), ridge),
                0.9,
            )
        }
        Surface::SyndicatePlate => {
            let cell = (uv * 2.0).fract();
            let seam = (cell.min(1.0 - cell).min_element() * 60.0).min(1.0);
            let rivet = ((cell - 0.08).abs().min((cell - 0.92).abs())).length();
            let bump = (1.0 - rivet * 60.0).clamp(0.0, 1.0);
            let tone = Vec3::new(0.115, 0.12, 0.135) * (0.85 + 0.3 * broad) * (0.45 + 0.55 * seam);
            (seam * 0.6 + bump * 0.4, tone, 0.5 + 0.15 * grain)
        }
        Surface::LakeBed => {
            let pebble = 1.0 - (worley(uv * 10.0, 10, 21) * 1.5).min(1.0);
            let tone = Vec3::new(0.16, 0.17, 0.12).lerp(Vec3::new(0.36, 0.34, 0.27), pebble);
            (pebble * 0.7 + broad * 0.3, tone, 0.6)
        }
    }
}

fn synthesise(surface: Surface, size: u32) -> [Image; 3] {
    let at = |x: u32, y: u32| sample(surface, (Vec2::new(x as f32, y as f32) + 0.5) / size as f32);
    let texels: Vec<(f32, Vec3, f32)> = (0..size * size).map(|i| at(i % size, i / size)).collect();
    let height = |x: u32, y: u32| texels[((y % size) * size + x % size) as usize].0;
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut out = [0, 1, 2].map(|_| Vec::with_capacity(texels.len() * 4));
    for (i, (h, color, roughness)) in texels.iter().enumerate() {
        let (x, y) = (i as u32 % size, i as u32 / size);
        let slope = Vec2::new(
            height(x + size - 1, y) - height(x + 1, y),
            // OpenGL convention: +Y of the normal points up in the image.
            height(x, y + 1) - height(x, y + size - 1),
        ) * (size as f32 / 170.0);
        let n = Vec3::new(slope.x, slope.y, 1.0).normalize() * 0.5 + 0.5;
        out[0].extend(color.to_array().map(|c| byte(linear_to_srgb(c))));
        out[0].push(255);
        out[1].extend(n.to_array().map(byte));
        out[1].push(255);
        out[2].extend([
            byte(0.55 + 0.45 * h.clamp(0.0, 1.0)),
            byte(*roughness),
            byte(*h),
            255,
        ]);
    }
    out.map(|rgba| Image {
        width: size,
        height: size,
        rgba,
    })
}
