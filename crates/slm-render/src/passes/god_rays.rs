//! Light shafts radiating from the sun at quarter resolution.

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use super::{FullscreenBuilder, Recorder, Slot, bind, layout, target, uniform_buffer, view};
use crate::frame::{Camera, project_uv};
use crate::gpu::Gpu;
use crate::targets::HDR;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    sun: Vec2,
    strength: f32,
    reach: f32,
}

pub struct GodRaysPass {
    mask: wgpu::RenderPipeline,
    smear: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// Mask, short smear and long smear need different parameters within one submission.
    params: [wgpu::Buffer; 3],
    images: [wgpu::TextureView; 2],
    sources: Vec<wgpu::BindGroup>,
    smears: [wgpu::BindGroup; 2],
}

impl GodRaysPass {
    pub fn new(
        gpu: &Gpu,
        builder: &FullscreenBuilder<'_>,
        size: (u32, u32),
        depth: &wgpu::TextureView,
        sources: &[&wgpu::TextureView],
    ) -> Self {
        let slots = [(0, Slot::Uniform), (1, Slot::Texture), (2, Slot::Depth)];
        let layout = layout(&gpu.device, "god rays", &slots);
        let module = builder.module("god_rays.wgsl");
        let build = |entry| builder.build(&module, entry, Some(&layout), HDR, None, None);
        let params = [0, 1, 2].map(|_| uniform_buffer::<Params>(&gpu.device, "god rays"));
        let (images, source_groups, smears) = inputs(gpu, &layout, &params, size, depth, sources);
        Self {
            mask: build("fs_mask"),
            smear: build("fs_smear"),
            layout,
            params,
            images,
            sources: source_groups,
            smears,
        }
    }

    pub fn resize(
        &mut self,
        gpu: &Gpu,
        size: (u32, u32),
        depth: &wgpu::TextureView,
        sources: &[&wgpu::TextureView],
    ) {
        (self.images, self.sources, self.smears) =
            inputs(gpu, &self.layout, &self.params, size, depth, sources);
    }

    pub fn result(&self) -> &wgpu::TextureView {
        &self.images[0]
    }

    /// Returns the strength for the composite; 0 means nothing was drawn.
    pub fn record(
        &self,
        gpu: &Gpu,
        rec: &mut Recorder<'_>,
        source: usize,
        camera: &Camera,
        to_sun: glam::Vec3,
    ) -> f32 {
        let facing = camera.forward.dot(to_sun);
        let Some(sun) = project_uv(&camera.view_proj(), to_sun.extend(0.0)) else {
            return 0.0;
        };
        // Fade out while the sun leaves the picture instead of popping.
        let outside = (sun - 0.5).abs() - 0.5;
        let strength = (1.0 - outside.max_element().max(0.0) / 0.6).clamp(0.0, 1.0)
            * ((facing - 0.15) / 0.25).clamp(0.0, 1.0);
        if strength <= 0.0 {
            return 0.0;
        }
        for (buffer, reach) in self.params.iter().zip([0.0, 0.12, 0.85]) {
            let params = Params {
                sun,
                strength: 1.0,
                reach,
            };
            gpu.queue
                .write_buffer(buffer, 0, bytemuck::bytes_of(&params));
        }
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let [a, b] = &self.images;
        rec.fullscreen(
            "god rays",
            &self.mask,
            Some(&self.sources[source]),
            a,
            clear,
        );
        rec.fullscreen("god rays", &self.smear, Some(&self.smears[0]), b, clear);
        rec.fullscreen("god rays", &self.smear, Some(&self.smears[1]), a, clear);
        strength
    }
}

type Inputs = (
    [wgpu::TextureView; 2],
    Vec<wgpu::BindGroup>,
    [wgpu::BindGroup; 2],
);

fn inputs(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    params: &[wgpu::Buffer; 3],
    size: (u32, u32),
    depth: &wgpu::TextureView,
    sources: &[&wgpu::TextureView],
) -> Inputs {
    let device = &gpu.device;
    let quarter = (size.0.div_ceil(4), size.1.div_ceil(4));
    let images = [0, 1].map(|_| target(device, "god rays", quarter, HDR));
    let group = |params: &wgpu::Buffer, image: &wgpu::TextureView| {
        bind(
            device,
            "god rays",
            layout,
            0,
            &[params.as_entire_binding(), view(image), view(depth)],
        )
    };
    let source_groups = sources.iter().map(|s| group(&params[0], s)).collect();
    let smears = [group(&params[1], &images[0]), group(&params[2], &images[1])];
    (images, source_groups, smears)
}
