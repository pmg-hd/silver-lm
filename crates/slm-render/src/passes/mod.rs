//! One file per pass, plus the helpers they share to build layouts and full-screen pipelines.

pub mod backdrop;
pub mod bloom;
pub mod composite;
pub mod dof;
pub mod environment;
pub mod god_rays;
pub mod grass;
pub mod gtao;
pub mod mesh;
pub mod particles;
pub mod present;
pub mod sky;
pub mod taa;
pub mod water;

use bytemuck::Pod;

use crate::gpu::Gpu;
use crate::shader;
use crate::targets::{DEPTH, HDR, REACTIVE, Targets};

const STAGES: wgpu::ShaderStages =
    wgpu::ShaderStages::VERTEX_FRAGMENT.union(wgpu::ShaderStages::COMPUTE);

/// Shorthand for the binding types used by the renderer.
#[derive(Clone, Copy)]
pub enum Slot {
    Uniform,
    /// Read-only storage buffer.
    Storage,
    /// Uniform block selected with a dynamic offset.
    DynamicUniform,
    Texture,
    /// Float texture read with `textureLoad` only.
    Unfiltered,
    TextureArray,
    Cube,
    Depth,
    DepthArray,
    Sampler,
    PointSampler,
    CompareSampler,
}

impl Slot {
    fn ty(self) -> wgpu::BindingType {
        use wgpu::{SamplerBindingType as S, TextureSampleType as T, TextureViewDimension as D};
        let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        };
        let uniform = |has_dynamic_offset| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset,
            min_binding_size: None,
        };
        let float = T::Float { filterable: true };
        match self {
            Slot::Uniform => uniform(false),
            Slot::Storage => wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            Slot::DynamicUniform => uniform(true),
            Slot::Texture => texture(float, D::D2),
            Slot::Unfiltered => texture(T::Float { filterable: false }, D::D2),
            Slot::TextureArray => texture(float, D::D2Array),
            Slot::Cube => texture(float, D::Cube),
            Slot::Depth => texture(T::Depth, D::D2),
            Slot::DepthArray => texture(T::Depth, D::D2Array),
            Slot::Sampler => wgpu::BindingType::Sampler(S::Filtering),
            Slot::PointSampler => wgpu::BindingType::Sampler(S::NonFiltering),
            Slot::CompareSampler => wgpu::BindingType::Sampler(S::Comparison),
        }
    }
}

/// Bind group layout from `(binding, slot)` pairs.
pub fn layout(device: &wgpu::Device, label: &str, slots: &[(u32, Slot)]) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = slots
        .iter()
        .map(|&(binding, slot)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: STAGES,
            ty: slot.ty(),
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

/// Bind group whose resources go to bindings `first, first + 1, ...`.
pub fn bind(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    first: u32,
    resources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<_> = resources
        .iter()
        .enumerate()
        .map(|(i, r)| wgpu::BindGroupEntry {
            binding: first + i as u32,
            resource: r.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

pub fn view(view: &wgpu::TextureView) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::TextureView(view)
}

/// Uniform buffer holding one `T`.
pub fn uniform_buffer<T: Pod>(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (size_of::<T>() as u64).next_multiple_of(16),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Buffer initialised with `data`.
pub fn filled_buffer<T: Pod>(
    gpu: &Gpu,
    label: &str,
    usage: wgpu::BufferUsages,
    data: &[T],
) -> wgpu::Buffer {
    use wgpu::util::{BufferInitDescriptor, DeviceExt};
    gpu.device.create_buffer_init(&BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(data),
        usage,
    })
}

/// Attachments of everything that is blended over the finished scene. Shaders write premultiplied
/// colour and their share of the pixel for the temporal filter.
pub const BLENDED: [(wgpu::TextureFormat, Option<wgpu::BlendState>); 2] = {
    let strongest = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Max,
    };
    [
        (HDR, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
        (
            REACTIVE,
            Some(wgpu::BlendState {
                color: strongest,
                alpha: strongest,
            }),
        ),
    ]
};

pub fn begin_blended<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    targets: &Targets,
    frame: &wgpu::BindGroup,
    lighting: &wgpu::BindGroup,
) -> wgpu::RenderPass<'e> {
    let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("blended"),
        color_attachments: &[
            Some(color_attachment(&targets.color, wgpu::LoadOp::Load)),
            Some(color_attachment(&targets.reactive, clear)),
        ],
        depth_stencil_attachment: Some(depth_attachment(targets, false)),
        ..Default::default()
    });
    pass.set_bind_group(0, frame, &[]);
    pass.set_bind_group(3, lighting, &[]);
    pass
}

/// Read-only unless `write` is set, so shaders can sample the same depth.
pub fn depth_attachment(
    targets: &Targets,
    write: bool,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view: &targets.depth,
        depth_ops: write.then_some(wgpu::Operations {
            load: wgpu::LoadOp::Load,
            store: wgpu::StoreOp::Store,
        }),
        stencil_ops: None,
    }
}

/// Geometry generated in the vertex shader, lit through group 3.
pub struct Drawn<'a> {
    pub file: &'a str,
    pub vertex: &'a str,
    pub fragment: &'a str,
    /// Groups 1 and 3.
    pub groups: [&'a wgpu::BindGroupLayout; 2],
    pub targets: &'a [(wgpu::TextureFormat, Option<wgpu::BlendState>)],
    pub write_depth: bool,
}

/// Colour render target that can also be sampled.
pub fn target(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// Builds pipelines that draw one full-screen triangle.
pub struct FullscreenBuilder<'a> {
    pub gpu: &'a Gpu,
    pub frame_layout: &'a wgpu::BindGroupLayout,
}

impl FullscreenBuilder<'_> {
    /// `pass_layout` becomes group 1. `depth` draws only where nothing was rendered.
    pub fn build(
        &self,
        module: &wgpu::ShaderModule,
        entry: &str,
        pass_layout: Option<&wgpu::BindGroupLayout>,
        format: wgpu::TextureFormat,
        blend: Option<wgpu::BlendState>,
        depth: Option<wgpu::TextureFormat>,
    ) -> wgpu::RenderPipeline {
        let groups = [Some(self.frame_layout), pass_layout];
        let used = if pass_layout.is_some() { 2 } else { 1 };
        self.assemble(module, entry, &groups[..used], format, blend, depth)
    }

    /// Same with the lighting inputs in group 3.
    pub fn build_lit(
        &self,
        module: &wgpu::ShaderModule,
        entry: &str,
        pass_layout: &wgpu::BindGroupLayout,
        lighting: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        let groups = [
            Some(self.frame_layout),
            Some(pass_layout),
            None,
            Some(lighting),
        ];
        self.assemble(module, entry, &groups, format, None, None)
    }

    /// Pipeline for geometry that a vertex shader makes up, tested against the depth buffer.
    pub fn build_drawn(&self, drawn: &Drawn<'_>) -> wgpu::RenderPipeline {
        let device = &self.gpu.device;
        let module = self.module(drawn.file);
        let [inputs, lighting] = drawn.groups;
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(drawn.file),
            bind_group_layouts: &[Some(self.frame_layout), Some(inputs), None, Some(lighting)],
            immediate_size: 0,
        });
        let targets: Vec<_> = drawn
            .targets
            .iter()
            .map(|&(format, blend)| {
                Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })
            })
            .collect();
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(drawn.file),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(drawn.vertex),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(drawn.write_depth),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(drawn.fragment),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: self.gpu.pipeline_cache.as_ref(),
        })
    }

    fn assemble(
        &self,
        module: &wgpu::ShaderModule,
        entry: &str,
        groups: &[Option<&wgpu::BindGroupLayout>],
        format: wgpu::TextureFormat,
        blend: Option<wgpu::BlendState>,
        depth: Option<wgpu::TextureFormat>,
    ) -> wgpu::RenderPipeline {
        let device = &self.gpu.device;
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry),
            bind_group_layouts: groups,
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: depth.map(|format| wgpu::DepthStencilState {
                format,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: self.gpu.pipeline_cache.as_ref(),
        })
    }

    pub fn module(&self, name: &str) -> wgpu::ShaderModule {
        shader::module(&self.gpu.device, name, &[])
    }
}

/// Everything a pass needs to record itself.
pub struct Recorder<'a> {
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub frame: &'a wgpu::BindGroup,
    pub stats: &'a mut crate::FrameStats,
}

impl Recorder<'_> {
    /// Runs one full-screen triangle into `target`.
    pub fn fullscreen(
        &mut self,
        label: &str,
        pipeline: &wgpu::RenderPipeline,
        inputs: Option<&wgpu::BindGroup>,
        target: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
    ) {
        let mut pass = self.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(color_attachment(target, load))],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, self.frame, &[]);
        if let Some(inputs) = inputs {
            pass.set_bind_group(1, inputs, &[]);
        }
        pass.draw(0..3, 0..1);
        self.stats.draw_calls += 1;
        self.stats.triangles += 1;
    }

    pub fn clear(&mut self, label: &str, target: &wgpu::TextureView) {
        let load = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        self.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(color_attachment(target, load))],
            ..Default::default()
        });
    }

    /// Copies one screen-sized image into another of the same format.
    pub fn copy(&mut self, from: &wgpu::TextureView, to: &wgpu::TextureView) {
        let (from, to) = (from.texture(), to.texture());
        self.encoder
            .copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), from.size());
    }
}

pub fn color_attachment(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
    }
}
