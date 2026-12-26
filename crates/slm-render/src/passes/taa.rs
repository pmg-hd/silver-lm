//! Temporal anti-aliasing and upscaling.

use super::{FullscreenBuilder, Recorder, Slot, bind, layout, target, uniform_buffer, view};
use crate::gpu::Gpu;
use crate::targets::{HDR, Targets};

pub struct TaaPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    history: [wgpu::TextureView; 2],
    /// `groups[i]` reads `history[i]` and is used while writing the other one.
    groups: [wgpu::BindGroup; 2],
    /// Which history image holds the latest result.
    latest: usize,
}

impl TaaPass {
    pub fn new(gpu: &Gpu, builder: &FullscreenBuilder<'_>, targets: &Targets) -> Self {
        let layout = layout(
            &gpu.device,
            "taa",
            &[
                (0, Slot::Uniform),
                (1, Slot::Unfiltered),
                (2, Slot::Texture),
                (3, Slot::Unfiltered),
                (4, Slot::Depth),
                (5, Slot::Texture),
            ],
        );
        let module = builder.module("taa.wgsl");
        let pipeline = builder.build(&module, "fs_taa", Some(&layout), HDR, None, None);
        let params = uniform_buffer::<[f32; 4]>(&gpu.device, "taa");
        let (history, groups) = images(gpu, &layout, &params, targets);
        Self {
            pipeline,
            layout,
            params,
            history,
            groups,
            latest: 0,
        }
    }

    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets) {
        (self.history, self.groups) = images(gpu, &self.layout, &self.params, targets);
    }

    /// Both history images; post-processing keeps one bind group per image.
    pub fn images(&self) -> &[wgpu::TextureView; 2] {
        &self.history
    }

    /// Resolves the current frame and returns the index of the image that holds the result.
    pub fn record(&mut self, gpu: &Gpu, rec: &mut Recorder<'_>, reset: bool) -> usize {
        let params = [if reset { 1.0f32 } else { 0.0 }, 0.0, 0.0, 0.0];
        gpu.queue
            .write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let next = 1 - self.latest;
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let inputs = Some(&self.groups[self.latest]);
        rec.fullscreen("taa", &self.pipeline, inputs, &self.history[next], clear);
        self.latest = next;
        next
    }
}

fn images(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    params: &wgpu::Buffer,
    targets: &Targets,
) -> ([wgpu::TextureView; 2], [wgpu::BindGroup; 2]) {
    // Without a temporal filter the images still exist, but shrink to nothing.
    let size = if targets.ldr.is_some() {
        (1, 1)
    } else {
        targets.output_size
    };
    let history = [0, 1].map(|_| target(&gpu.device, "history", size, HDR));
    let groups = [0, 1].map(|i| {
        bind(
            &gpu.device,
            "taa",
            layout,
            0,
            &[
                params.as_entire_binding(),
                view(&targets.color),
                view(&history[i]),
                view(&targets.velocity),
                view(&targets.depth),
                view(&targets.reactive),
            ],
        )
    });
    (history, groups)
}
