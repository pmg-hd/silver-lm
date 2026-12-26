//! Copies the finished picture to the window surface.

use super::{FullscreenBuilder, Recorder, Slot, bind, layout, view};
use crate::gpu::Gpu;
use crate::shader;
use crate::targets::{Targets, is_srgb};

pub struct PresentPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
}

impl PresentPass {
    pub fn new(
        gpu: &Gpu,
        builder: &FullscreenBuilder<'_>,
        surface_format: wgpu::TextureFormat,
        targets: &Targets,
    ) -> Self {
        let layout = layout(&gpu.device, "present", &[(0, Slot::Texture)]);
        let defines: &[&str] = if is_srgb(surface_format) {
            &[]
        } else {
            &["ENCODE_SRGB"]
        };
        let module = shader::module(&gpu.device, "present.wgsl", defines);
        let pipeline = builder.build(
            &module,
            "fs_present",
            Some(&layout),
            surface_format,
            None,
            None,
        );
        let group = bind(
            &gpu.device,
            "present",
            &layout,
            0,
            &[view(&targets.output_view)],
        );
        Self {
            pipeline,
            layout,
            group,
        }
    }

    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets) {
        self.group = bind(
            &gpu.device,
            "present",
            &self.layout,
            0,
            &[view(&targets.output_view)],
        );
    }

    pub fn record(&self, rec: &mut Recorder<'_>, surface: &wgpu::TextureView) {
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        rec.fullscreen("present", &self.pipeline, Some(&self.group), surface, clear);
    }
}
