//! Half-resolution ambient occlusion.

use super::{FullscreenBuilder, Recorder, Slot, bind, layout, target, view};
use crate::gpu::Gpu;
use crate::targets::Targets;

/// Visibility and linear depth.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

pub struct GtaoPass {
    occlusion: wgpu::RenderPipeline,
    blur_x: wgpu::RenderPipeline,
    blur_y: wgpu::RenderPipeline,
    geometry_layout: wgpu::BindGroupLayout,
    blur_layout: wgpu::BindGroupLayout,
    images: Images,
}

struct Images {
    /// Final result.
    result: wgpu::TextureView,
    scratch: wgpu::TextureView,
    geometry: wgpu::BindGroup,
    from_result: wgpu::BindGroup,
    from_scratch: wgpu::BindGroup,
}

impl GtaoPass {
    pub fn new(gpu: &Gpu, builder: &FullscreenBuilder<'_>, targets: &Targets) -> Self {
        let geometry_layout = layout(
            &gpu.device,
            "gtao",
            &[(0, Slot::Depth), (1, Slot::Unfiltered)],
        );
        let blur_layout = layout(&gpu.device, "gtao blur", &[(2, Slot::Unfiltered)]);
        let module = builder.module("gtao.wgsl");
        let build = |entry, inputs| builder.build(&module, entry, Some(inputs), FORMAT, None, None);
        Self {
            occlusion: build("fs_gtao", &geometry_layout),
            blur_x: build("fs_blur_x", &blur_layout),
            blur_y: build("fs_blur_y", &blur_layout),
            images: Images::new(gpu, &geometry_layout, &blur_layout, targets),
            geometry_layout,
            blur_layout,
        }
    }

    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets) {
        self.images = Images::new(gpu, &self.geometry_layout, &self.blur_layout, targets);
    }

    pub fn result(&self) -> &wgpu::TextureView {
        &self.images.result
    }

    pub fn record(&self, rec: &mut Recorder<'_>) {
        let clear = wgpu::LoadOp::Clear(wgpu::Color::WHITE);
        let images = &self.images;
        rec.fullscreen(
            "gtao",
            &self.occlusion,
            Some(&images.geometry),
            &images.result,
            clear,
        );
        rec.fullscreen(
            "gtao blur",
            &self.blur_x,
            Some(&images.from_result),
            &images.scratch,
            clear,
        );
        rec.fullscreen(
            "gtao blur",
            &self.blur_y,
            Some(&images.from_scratch),
            &images.result,
            clear,
        );
    }
}

impl Images {
    fn new(
        gpu: &Gpu,
        geometry_layout: &wgpu::BindGroupLayout,
        blur_layout: &wgpu::BindGroupLayout,
        targets: &Targets,
    ) -> Self {
        let device = &gpu.device;
        let size = (
            targets.render_size.0.div_ceil(2),
            targets.render_size.1.div_ceil(2),
        );
        let result = target(device, "occlusion", size, FORMAT);
        let scratch = target(device, "occlusion scratch", size, FORMAT);
        Self {
            geometry: bind(
                device,
                "gtao",
                geometry_layout,
                0,
                &[view(&targets.depth), view(&targets.normal)],
            ),
            from_result: bind(device, "gtao blur", blur_layout, 2, &[view(&result)]),
            from_scratch: bind(device, "gtao blur", blur_layout, 2, &[view(&scratch)]),
            result,
            scratch,
        }
    }
}
