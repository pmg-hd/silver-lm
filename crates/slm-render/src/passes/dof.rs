//! Depth of field for staged shots; skipped entirely while `CameraView::focus` is `None`.

use super::{FullscreenBuilder, Recorder, Slot, bind, layout, target, uniform_buffer, view};
use slm_core::view::Focus;

use crate::gpu::Gpu;
use crate::targets::HDR;

pub struct DofPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    image: wgpu::TextureView,
    sources: Vec<wgpu::BindGroup>,
}

impl DofPass {
    pub fn new(
        gpu: &Gpu,
        builder: &FullscreenBuilder<'_>,
        size: (u32, u32),
        depth: &wgpu::TextureView,
        sources: &[&wgpu::TextureView],
    ) -> Self {
        let slots = [(0, Slot::Uniform), (1, Slot::Texture), (2, Slot::Depth)];
        let layout = layout(&gpu.device, "depth of field", &slots);
        let module = builder.module("dof.wgsl");
        let params = uniform_buffer::<[f32; 4]>(&gpu.device, "depth of field");
        let (image, sources) = inputs(gpu, &layout, &params, size, depth, sources);
        Self {
            pipeline: builder.build(&module, "fs_dof", Some(&layout), HDR, None, None),
            layout,
            params,
            image,
            sources,
        }
    }

    pub fn resize(
        &mut self,
        gpu: &Gpu,
        size: (u32, u32),
        depth: &wgpu::TextureView,
        sources: &[&wgpu::TextureView],
    ) {
        (self.image, self.sources) = inputs(gpu, &self.layout, &self.params, size, depth, sources);
    }

    pub fn result(&self) -> &wgpu::TextureView {
        &self.image
    }

    pub fn record(&self, gpu: &Gpu, rec: &mut Recorder<'_>, source: usize, focus: Focus) {
        gpu.queue.write_buffer(
            &self.params,
            0,
            bytemuck::bytes_of(&[focus.distance, focus.blur, 0.0, 0.0]),
        );
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        rec.fullscreen(
            "depth of field",
            &self.pipeline,
            Some(&self.sources[source]),
            &self.image,
            clear,
        );
    }
}

fn inputs(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    params: &wgpu::Buffer,
    size: (u32, u32),
    depth: &wgpu::TextureView,
    sources: &[&wgpu::TextureView],
) -> (wgpu::TextureView, Vec<wgpu::BindGroup>) {
    let half = (size.0.div_ceil(2), size.1.div_ceil(2));
    let groups = sources
        .iter()
        .map(|s| {
            let resources = [params.as_entire_binding(), view(s), view(depth)];
            bind(&gpu.device, "depth of field", layout, 0, &resources)
        })
        .collect();
    (target(&gpu.device, "depth of field", half, HDR), groups)
}
