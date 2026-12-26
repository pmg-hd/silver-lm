//! Sky dome behind everything that was drawn.

use super::{FullscreenBuilder, Recorder, color_attachment};
use crate::targets::{DEPTH, HDR, Targets};

pub struct SkyPass {
    pipeline: wgpu::RenderPipeline,
}

impl SkyPass {
    pub fn new(builder: &FullscreenBuilder<'_>) -> Self {
        let module = builder.module("sky.wgsl");
        Self {
            pipeline: builder.build(&module, "fs_sky", None, HDR, None, Some(DEPTH)),
        }
    }

    pub fn record(&self, rec: &mut Recorder<'_>, targets: &Targets) {
        let mut pass = rec.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sky"),
            color_attachments: &[Some(color_attachment(&targets.color, wgpu::LoadOp::Load))],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, rec.frame, &[]);
        pass.draw(0..3, 0..1);
        rec.stats.draw_calls += 1;
        rec.stats.triangles += 1;
    }
}
