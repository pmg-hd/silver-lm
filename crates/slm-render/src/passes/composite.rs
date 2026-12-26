//! Tone mapping and grading, followed by the spatial resolve when TAA is not active.

use bytemuck::{Pod, Zeroable};
use slm_core::settings::AntiAliasing;

use super::{FullscreenBuilder, Recorder, Slot, bind, layout, uniform_buffer, view};
use crate::gpu::Gpu;
use crate::targets::{OUTPUT, Targets};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct CompositeParams {
    pub bloom: f32,
    pub rays: f32,
    /// Focus distance in metres; negative switches depth of field off.
    pub focus: f32,
    pub sharpen: f32,
    pub blur: f32,
    pub _pad: [f32; 3],
}

/// Images blended by the composite.
pub struct CompositeInputs<'a> {
    pub sources: &'a [&'a wgpu::TextureView],
    pub bloom: &'a wgpu::TextureView,
    pub rays: &'a wgpu::TextureView,
    pub dof: &'a wgpu::TextureView,
}

pub struct CompositePass {
    pipeline: wgpu::RenderPipeline,
    resolve: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    resolve_layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    resolve_params: wgpu::Buffer,
    groups: Vec<wgpu::BindGroup>,
    resolve_group: Option<wgpu::BindGroup>,
}

impl CompositePass {
    pub fn new(
        gpu: &Gpu,
        builder: &FullscreenBuilder<'_>,
        targets: &Targets,
        inputs: &CompositeInputs<'_>,
    ) -> Self {
        let device = &gpu.device;
        let layout_main = layout(
            device,
            "composite",
            &[
                (0, Slot::Uniform),
                (1, Slot::Texture),
                (2, Slot::Texture),
                (3, Slot::Texture),
                (4, Slot::Texture),
                (5, Slot::Depth),
            ],
        );
        let resolve_layout = layout(device, "resolve", &[(0, Slot::Uniform), (1, Slot::Texture)]);
        let composite = builder.module("composite.wgsl");
        let fxaa = builder.module("fxaa.wgsl");
        let mut pass = Self {
            pipeline: builder.build(
                &composite,
                "fs_composite",
                Some(&layout_main),
                OUTPUT,
                None,
                None,
            ),
            resolve: builder.build(
                &fxaa,
                "fs_resolve",
                Some(&resolve_layout),
                OUTPUT,
                None,
                None,
            ),
            layout: layout_main,
            resolve_layout,
            params: uniform_buffer::<CompositeParams>(device, "composite"),
            resolve_params: uniform_buffer::<[f32; 4]>(device, "resolve"),
            groups: Vec::new(),
            resolve_group: None,
        };
        pass.resize(gpu, targets, inputs);
        pass
    }

    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets, inputs: &CompositeInputs<'_>) {
        let device = &gpu.device;
        self.groups = inputs
            .sources
            .iter()
            .map(|source| {
                let resources = [
                    self.params.as_entire_binding(),
                    view(source),
                    view(inputs.bloom),
                    view(inputs.rays),
                    view(inputs.dof),
                    view(&targets.depth),
                ];
                bind(device, "composite", &self.layout, 0, &resources)
            })
            .collect();
        self.resolve_group = targets.ldr.as_ref().map(|ldr| {
            let resources = [self.resolve_params.as_entire_binding(), view(ldr)];
            bind(device, "resolve", &self.resolve_layout, 0, &resources)
        });
    }

    pub fn record(
        &self,
        gpu: &Gpu,
        rec: &mut Recorder<'_>,
        targets: &Targets,
        source: usize,
        params: &CompositeParams,
        aa: AntiAliasing,
    ) {
        gpu.queue
            .write_buffer(&self.params, 0, bytemuck::bytes_of(params));
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let first = targets.ldr.as_ref().unwrap_or(&targets.output_view);
        rec.fullscreen(
            "composite",
            &self.pipeline,
            Some(&self.groups[source]),
            first,
            clear,
        );
        if let Some(group) = &self.resolve_group {
            let upscales = targets.render_size != targets.output_size;
            let fxaa = if aa == AntiAliasing::Fxaa { 1.0 } else { 0.0 };
            let sharpen = if upscales { 0.55f32 } else { 0.12 };
            gpu.queue.write_buffer(
                &self.resolve_params,
                0,
                bytemuck::bytes_of(&[fxaa, sharpen, 0.0, 0.0]),
            );
            rec.fullscreen(
                "resolve",
                &self.resolve,
                Some(group),
                &targets.output_view,
                clear,
            );
        }
    }
}
