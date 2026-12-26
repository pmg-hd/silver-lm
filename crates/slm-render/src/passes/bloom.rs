//! Bloom through a chain of progressively smaller images.

use super::{FullscreenBuilder, Recorder, Slot, bind, layout, target, view};
use crate::gpu::Gpu;
use crate::targets::HDR;

const LEVELS: usize = 6;

pub struct BloomPass {
    prefilter: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    levels: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    /// One per possible scene colour image.
    sources: Vec<wgpu::BindGroup>,
}

impl BloomPass {
    pub fn new(
        gpu: &Gpu,
        builder: &FullscreenBuilder<'_>,
        size: (u32, u32),
        sources: &[&wgpu::TextureView],
    ) -> Self {
        let layout = layout(&gpu.device, "bloom", &[(0, Slot::Texture)]);
        let module = builder.module("bloom.wgsl");
        // Wider levels weigh less so the glow stays close to its source.
        let gather = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        };
        let build = |entry, blend| builder.build(&module, entry, Some(&layout), HDR, blend, None);
        let mut pass = Self {
            prefilter: build("fs_prefilter", None),
            down: build("fs_down", None),
            up: build("fs_up", Some(gather)),
            layout,
            levels: Vec::new(),
            sources: Vec::new(),
        };
        pass.resize(gpu, size, sources);
        pass
    }

    pub fn resize(&mut self, gpu: &Gpu, size: (u32, u32), sources: &[&wgpu::TextureView]) {
        self.levels = (1..=LEVELS)
            .map(|k| {
                let image = target(&gpu.device, "bloom", (size.0 >> k, size.1 >> k), HDR);
                let group = bind(&gpu.device, "bloom", &self.layout, 0, &[view(&image)]);
                (image, group)
            })
            .collect();
        self.sources = sources
            .iter()
            .map(|s| bind(&gpu.device, "bloom source", &self.layout, 0, &[view(s)]))
            .collect();
    }

    pub fn result(&self) -> &wgpu::TextureView {
        &self.levels[0].0
    }

    pub fn record(&self, rec: &mut Recorder<'_>, source: usize) {
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        rec.fullscreen(
            "bloom",
            &self.prefilter,
            Some(&self.sources[source]),
            &self.levels[0].0,
            clear,
        );
        for pair in self.levels.windows(2) {
            rec.fullscreen("bloom", &self.down, Some(&pair[0].1), &pair[1].0, clear);
        }
        for pair in self.levels.windows(2).rev() {
            let mut pass = rec.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom"),
                color_attachments: &[Some(super::color_attachment(
                    &pair[0].0,
                    wgpu::LoadOp::Load,
                ))],
                ..Default::default()
            });
            pass.set_pipeline(&self.up);
            pass.set_blend_constant(wgpu::Color {
                r: 0.82,
                g: 0.82,
                b: 0.82,
                a: 1.0,
            });
            pass.set_bind_group(0, rec.frame, &[]);
            pass.set_bind_group(1, &pair[1].1, &[]);
            pass.draw(0..3, 0..1);
            rec.stats.draw_calls += 1;
            rec.stats.triangles += 1;
        }
    }
}
