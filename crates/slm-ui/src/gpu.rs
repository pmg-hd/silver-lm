//! The single pipeline behind the whole interface.

use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::text::Atlas;
use crate::text::atlas::PAGE;

/// Mirrors `Instance` in ui.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Instance {
    pub rect: [f32; 4],
    pub shape: [f32; 4],
    pub args: [f32; 4],
    pub clip: [f32; 4],
    pub uv: [f32; 4],
    pub fill_a: [u8; 4],
    pub fill_b: [u8; 4],
    pub border: [u8; 4],
    pub mix: [u8; 4],
    pub kind: [u32; 2],
}

/// Mirrors `Globals` in ui.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    viewport: [f32; 2],
    logo_size: [f32; 2],
    target_linear: f32,
    backdrop_linear: f32,
    atlas_size: f32,
    padding: f32,
}

pub struct Gpu {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    globals: wgpu::Buffer,
    instances: wgpu::Buffer,
    capacity: u64,
    atlas: wgpu::Texture,
    logo: wgpu::Texture,
}

pub struct Frame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub target: &'a wgpu::TextureView,
    pub backdrop: &'a wgpu::TextureView,
    pub size: (u32, u32),
}

const STRIDE: u64 = size_of::<Instance>() as u64;

impl Gpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Self> {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ui.wgsl").into()),
        });
        let stages = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let texture = |binding, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: stages,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: stages,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: stages,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(2, wgpu::TextureViewDimension::D2Array),
                texture(3, wgpu::TextureViewDimension::D2),
                texture(4, wgpu::TextureViewDimension::D2),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4,
            5 => Unorm8x4, 6 => Unorm8x4, 7 => Unorm8x4, 8 => Unorm8x4, 9 => Uint32x2
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: STRIDE,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let capacity = 1024;
        Ok(Self {
            format,
            pipeline,
            layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("ui"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            globals,
            instances: instance_buffer(device, capacity),
            capacity,
            atlas: atlas_texture(device, 1),
            logo: load_logo(device, queue)?,
        })
    }

    /// Width over height of the logo image.
    pub fn logo_aspect(&self) -> f32 {
        self.logo.width() as f32 / self.logo.height() as f32
    }

    pub fn paint(&mut self, frame: Frame<'_>, instances: &[Instance], atlas: &mut Atlas) {
        self.upload_glyphs(&frame, atlas);
        if instances.is_empty() {
            return;
        }
        if instances.len() as u64 > self.capacity {
            self.capacity = (instances.len() as u64).next_power_of_two();
            self.instances = instance_buffer(frame.device, self.capacity);
        }
        frame
            .queue
            .write_buffer(&self.instances, 0, bytemuck::cast_slice(instances));
        // Eight bit colour is stored encoded unless the format says otherwise; float is linear.
        let backdrop = frame.backdrop.texture().format();
        let encoded = matches!(
            backdrop,
            wgpu::TextureFormat::Rgba8Unorm
                | wgpu::TextureFormat::Bgra8Unorm
                | wgpu::TextureFormat::Rgb10a2Unorm
        );
        let globals = Globals {
            viewport: [frame.size.0 as f32, frame.size.1 as f32],
            logo_size: [self.logo.width() as f32, self.logo.height() as f32],
            target_linear: f32::from(u8::from(self.format.has_srgb_suffix())),
            backdrop_linear: f32::from(u8::from(!encoded)),
            atlas_size: PAGE as f32,
            padding: 0.0,
        };
        frame
            .queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));

        let atlas_view = self.atlas.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let logo_view = self.logo.create_view(&Default::default());
        let bind = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let group = frame.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui"),
            layout: &self.layout,
            entries: &[
                bind(0, self.globals.as_entire_binding()),
                bind(1, wgpu::BindingResource::Sampler(&self.sampler)),
                bind(2, wgpu::BindingResource::TextureView(&atlas_view)),
                bind(3, wgpu::BindingResource::TextureView(&logo_view)),
                bind(4, wgpu::BindingResource::TextureView(frame.backdrop)),
            ],
        });
        let mut pass = frame
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..4, 0..instances.len() as u32);
    }

    fn upload_glyphs(&mut self, frame: &Frame<'_>, atlas: &mut Atlas) {
        let layers = self.atlas.depth_or_array_layers();
        if atlas.pages() > layers {
            let grown = atlas_texture(frame.device, atlas.pages());
            // Separate submission: the glyph writes below are ordered before `frame.encoder`.
            let mut encoder = frame.device.create_command_encoder(&Default::default());
            encoder.copy_texture_to_texture(
                self.atlas.as_image_copy(),
                grown.as_image_copy(),
                self.atlas.size(),
            );
            frame.queue.submit([encoder.finish()]);
            self.atlas = grown;
        }
        for glyph in atlas.take_uploads() {
            frame.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.atlas,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: glyph.x,
                        y: glyph.y,
                        z: glyph.page,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &glyph.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(glyph.width * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: glyph.width,
                    height: glyph.height,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
}

fn instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ui instances"),
        size: capacity * STRIDE,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn atlas_texture(device: &wgpu::Device, pages: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ui glyphs"),
        size: wgpu::Extent3d {
            width: PAGE,
            height: PAGE,
            depth_or_array_layers: pages,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
    })
}

/// Loads the logo premultiplied and with mipmaps, so it neither fringes nor shimmers when small.
fn load_logo(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<wgpu::Texture> {
    let bytes = slm_core::assets::read_bytes("ui/title.png")?;
    let mut image = image::load_from_memory(&bytes)
        .context("ui/title.png")?
        .into_rgba8();
    for px in image.pixels_mut() {
        let a = u32::from(px.0[3]);
        for c in &mut px.0[..3] {
            *c = ((u32::from(*c) * a + 127) / 255) as u8;
        }
    }
    let (width, height) = image.dimensions();
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let mip_level_count = size.max_mips(wgpu::TextureDimension::D2);
    let mut data = Vec::new();
    for level in 0..mip_level_count {
        if level > 0 {
            let (w, h) = image.dimensions();
            image = image::imageops::resize(
                &image,
                (w / 2).max(1),
                (h / 2).max(1),
                image::imageops::FilterType::Triangle,
            );
        }
        data.extend_from_slice(image.as_raw());
    }
    Ok(device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("ui logo"),
            size,
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &data,
    ))
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    /// Catches shader mistakes on machines without a GPU.
    #[test]
    fn shader_is_valid() {
        let source = include_str!("ui.wgsl");
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        );
        validator
            .validate(&module)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    }
}
