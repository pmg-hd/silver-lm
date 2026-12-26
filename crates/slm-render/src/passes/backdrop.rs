//! Blurred copy of the finished picture for frosted glass in the interface.

use super::{FullscreenBuilder, Recorder, Slot, bind, layout, target, view};
use crate::gpu::Gpu;
use crate::targets::{OUTPUT, Targets};

const LEVELS: u32 = 4;

pub struct BackdropPass {
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    source: wgpu::BindGroup,
    levels: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
}

impl BackdropPass {
    pub fn new(gpu: &Gpu, builder: &FullscreenBuilder<'_>, targets: &Targets) -> Self {
        let layout = layout(&gpu.device, "backdrop", &[(0, Slot::Texture)]);
        let module = builder.module("backdrop.wgsl");
        let build = |entry| builder.build(&module, entry, Some(&layout), OUTPUT, None, None);
        let (source, levels) = images(gpu, &layout, targets);
        Self {
            down: build("fs_down"),
            up: build("fs_up"),
            layout,
            source,
            levels,
        }
    }

    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets) {
        (self.source, self.levels) = images(gpu, &self.layout, targets);
    }

    /// Half-resolution image with a blur radius of roughly 3 % of the screen height.
    pub fn result(&self) -> &wgpu::TextureView {
        &self.levels[0].0
    }

    pub fn record(&self, rec: &mut Recorder<'_>) {
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        rec.fullscreen(
            "backdrop",
            &self.down,
            Some(&self.source),
            &self.levels[0].0,
            clear,
        );
        for pair in self.levels.windows(2) {
            rec.fullscreen("backdrop", &self.down, Some(&pair[0].1), &pair[1].0, clear);
        }
        for pair in self.levels.windows(2).rev() {
            rec.fullscreen("backdrop", &self.up, Some(&pair[1].1), &pair[0].0, clear);
        }
    }
}

fn images(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    targets: &Targets,
) -> (wgpu::BindGroup, Vec<(wgpu::TextureView, wgpu::BindGroup)>) {
    let group =
        |image: &wgpu::TextureView| bind(&gpu.device, "backdrop", layout, 0, &[view(image)]);
    let (w, h) = targets.output_size;
    let levels = (1..=LEVELS)
        .map(|k| {
            let image = target(&gpu.device, "backdrop", (w >> k, h >> k), OUTPUT);
            let group = group(&image);
            (image, group)
        })
        .collect();
    (group(&targets.output_view), levels)
}
