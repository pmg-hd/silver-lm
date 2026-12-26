//! Reflection cube map: captures a graphic version of the sky and prefilters rougher mips.
//!
//! The whole cube is rendered once; afterwards one face at a time is refreshed at a rate given by
//! the reflection quality, so moving clouds and the fracture reach the armour.

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};
use slm_core::settings::Quality;

use super::{FullscreenBuilder, Recorder, Slot, bind, layout, view};
use crate::gpu::Gpu;
use crate::targets::HDR;

const SIZE: u32 = 128;
/// Mip `k` holds roughness `(k / 5)^2`, matching `reflection()` in `lighting.wgsl`.
const MIPS: u32 = 6;
const FACES: u32 = 6;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Capture {
    right: Vec4,
    up: Vec4,
    forward: Vec4,
    roughness: Vec4,
}

pub struct EnvironmentPass {
    pub cube: wgpu::TextureView,
    capture: wgpu::RenderPipeline,
    prefilter: wgpu::RenderPipeline,
    /// Per face and mip: inputs and attachment.
    steps: Vec<(wgpu::BindGroup, wgpu::TextureView)>,
    next_face: u32,
    complete: bool,
    /// Fracture level the current contents were rendered with.
    captured_fracture: f32,
}

/// `(right, up, forward)` of every cube face as seen when sampling it.
fn face_axes(face: u32) -> [Vec3; 3] {
    match face {
        0 => [Vec3::NEG_Z, Vec3::Y, Vec3::X],
        1 => [Vec3::Z, Vec3::Y, Vec3::NEG_X],
        2 => [Vec3::X, Vec3::NEG_Z, Vec3::Y],
        3 => [Vec3::X, Vec3::Z, Vec3::NEG_Y],
        4 => [Vec3::X, Vec3::Y, Vec3::Z],
        _ => [Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z],
    }
}

impl EnvironmentPass {
    pub fn new(gpu: &Gpu, builder: &FullscreenBuilder<'_>) -> Self {
        let device = &gpu.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("environment"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: FACES,
            },
            mip_level_count: MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let cube_view = |base_mip_level, count| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::Cube),
                base_mip_level,
                mip_level_count: count,
                ..Default::default()
            })
        };
        let inputs = layout(
            device,
            "environment",
            &[(0, Slot::Uniform), (1, Slot::Cube)],
        );
        // The capture itself reads no cube, so its shader ignores this binding.
        let black = black_cube(gpu);
        let mut steps = Vec::new();
        for face in 0..FACES {
            for mip in 0..MIPS {
                let [right, up, forward] = face_axes(face).map(|v| v.extend(0.0));
                let roughness = (mip as f32 / (MIPS - 1) as f32).powi(2);
                // Each mip starts from an already blurred one: only add the missing roughness.
                let source_roughness = (mip.saturating_sub(1) as f32 / (MIPS - 1) as f32).powi(2);
                let missing = (roughness.powi(2) - source_roughness.powi(2))
                    .max(0.0)
                    .sqrt();
                let data = Capture {
                    right,
                    up,
                    forward,
                    roughness: Vec4::new(missing, 0.0, 0.0, 0.0),
                };
                let uniform = wgpu::util::DeviceExt::create_buffer_init(
                    device,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("environment capture"),
                        contents: bytemuck::bytes_of(&data),
                        usage: wgpu::BufferUsages::UNIFORM,
                    },
                );
                let source = if mip == 0 {
                    black.clone()
                } else {
                    cube_view(mip - 1, Some(1))
                };
                let group = bind(
                    device,
                    "environment",
                    &inputs,
                    0,
                    &[uniform.as_entire_binding(), view(&source)],
                );
                let attachment = texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_mip_level: mip,
                    mip_level_count: Some(1),
                    base_array_layer: face,
                    array_layer_count: Some(1),
                    ..Default::default()
                });
                steps.push((group, attachment));
            }
        }
        let module = builder.module("environment.wgsl");
        let pipeline = |entry| builder.build(&module, entry, Some(&inputs), HDR, None, None);
        Self {
            cube: cube_view(0, None),
            capture: pipeline("fs_capture"),
            prefilter: pipeline("fs_prefilter"),
            steps,
            next_face: 0,
            complete: false,
            captured_fracture: 0.0,
        }
    }

    pub fn record(
        &mut self,
        rec: &mut Recorder<'_>,
        quality: Quality,
        frame_index: u32,
        fracture: f32,
    ) {
        // Low keeps a static cube, but the sky changing colour for the story must still show.
        if !self.complete || (self.captured_fracture - fracture).abs() > 0.12 {
            // Mip by mip, because every level reads all faces of the one above.
            for mip in 0..MIPS {
                (0..FACES).for_each(|face| self.step(rec, face, mip));
            }
            self.complete = true;
            self.captured_fracture = fracture;
            return;
        }
        let interval = match quality {
            Quality::Low => return,
            Quality::Medium => 8,
            Quality::High => 4,
            Quality::Ultra => 2,
        };
        if frame_index.is_multiple_of(interval) {
            (0..MIPS).for_each(|mip| self.step(rec, self.next_face, mip));
            self.next_face = (self.next_face + 1) % FACES;
            self.captured_fracture = fracture;
        }
    }

    fn step(&self, rec: &mut Recorder<'_>, face: u32, mip: u32) {
        let (group, attachment) = &self.steps[(face * MIPS + mip) as usize];
        let pipeline = if mip == 0 {
            &self.capture
        } else {
            &self.prefilter
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        rec.fullscreen("environment", pipeline, Some(group), attachment, clear);
    }
}

fn black_cube(gpu: &Gpu) -> wgpu::TextureView {
    gpu.device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("black cube"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        })
}
