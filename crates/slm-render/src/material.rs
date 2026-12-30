//! Material uniforms and their textures. Identical materials share one bind group.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use bytemuck::{Pod, Zeroable};
use glam::Vec4;
use slm_core::material::{Mapping, Material, Shading, Surface, Texture};
use wgpu::util::DeviceExt;

use crate::gpu::Gpu;
use crate::texture::{self, Content, Image};

/// Mirrors `struct Material` in `mesh.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Uniform {
    base_color: Vec4,
    /// rgb = radiance, w = weathering.
    emissive: Vec4,
    /// metallic, roughness, alpha cutoff, outline width.
    params: Vec4,
    /// Surface layer (negative = none), triplanar, repeats per metre, relief in UV units.
    surface: Vec4,
    /// Base texture (0 absent, 1 standard, 2 painted eye), has normal / orm, shading model.
    flags: [u32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MaterialId(pub u32);

type TextureKey = [Option<usize>; 3];

struct Entry {
    uniform: Uniform,
    textures: TextureKey,
    bind_group: wgpu::BindGroup,
}

pub struct Materials {
    pub layout: wgpu::BindGroupLayout,
    entries: Vec<Entry>,
    /// Keyed by allocation address; the `Weak` keeps that address from being reused.
    textures: HashMap<(usize, bool), (Weak<Texture>, wgpu::TextureView)>,
    white: wgpu::TextureView,
    flat_normal: wgpu::TextureView,
}

impl Materials {
    pub fn new(gpu: &Gpu) -> Self {
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("material"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    texture_entry(1),
                    texture_entry(2),
                    texture_entry(3),
                ],
            });
        let pixel = |label, rgba: [u8; 4]| {
            let image = Image {
                width: 1,
                height: 1,
                rgba: rgba.to_vec(),
            };
            texture::upload(&gpu.device, &gpu.queue, label, Content::Data, image)
        };
        Self {
            layout,
            entries: Vec::new(),
            textures: HashMap::new(),
            white: pixel("white", [255; 4]),
            flat_normal: pixel("flat normal", [128, 128, 255, 255]),
        }
    }

    pub fn bind_group(&self, id: MaterialId) -> &wgpu::BindGroup {
        &self.entries[id.0 as usize].bind_group
    }

    pub fn add(&mut self, gpu: &Gpu, material: &Material) -> MaterialId {
        let address = |t: &Option<Arc<Texture>>| t.as_ref().map(|t| Arc::as_ptr(t) as usize);
        let textures = [
            &material.base_texture,
            &material.normal_texture,
            &material.orm_texture,
        ]
        .map(address);
        let uniform = uniform_of(material);
        let known = self
            .entries
            .iter()
            .position(|e| e.uniform == uniform && e.textures == textures);
        if let Some(i) = known {
            return MaterialId(i as u32);
        }
        let base = self.view(gpu, &material.base_texture, false);
        let normal = self.view(gpu, &material.normal_texture, true);
        let orm = self.view(gpu, &material.orm_texture, false);
        let buffer = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&material.name),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&material.name),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&base),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&normal),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&orm),
                },
            ],
        });
        self.entries.push(Entry {
            uniform,
            textures,
            bind_group,
        });
        MaterialId(self.entries.len() as u32 - 1)
    }

    fn view(
        &mut self,
        gpu: &Gpu,
        source: &Option<Arc<Texture>>,
        is_normal: bool,
    ) -> wgpu::TextureView {
        let Some(source) = source else {
            return if is_normal {
                self.flat_normal.clone()
            } else {
                self.white.clone()
            };
        };
        let key = (Arc::as_ptr(source) as usize, is_normal);
        let (_, view) = self.textures.entry(key).or_insert_with(|| {
            let content = match (is_normal, source.srgb) {
                (true, _) => Content::Normal,
                (false, true) => Content::Color,
                (false, false) => Content::Data,
            };
            let image = Image {
                width: source.width,
                height: source.height,
                rgba: source.rgba.clone(),
            };
            let view = texture::upload(&gpu.device, &gpu.queue, "material texture", content, image);
            (Arc::downgrade(source), view)
        });
        view.clone()
    }
}

/// Numbers used by the shaders for `Shading`.
pub fn shading_index(shading: Shading) -> u32 {
    match shading {
        Shading::Environment => 0,
        Shading::Skin => 1,
        Shading::Face => 2,
        Shading::Hair => 3,
        Shading::Cloth => 4,
        Shading::Metal => 5,
        Shading::Crystal => 6,
        Shading::Emissive => 7,
        Shading::Foliage => 8,
    }
}

/// Reconstruct the height span normalised by Sheet::save in tools/textures.
/// Large-scale cliff slopes belong to the mesh. Trace only their local relief.
fn relief_metres(surface: Surface) -> f32 {
    match surface {
        Surface::LimestoneBlocks => 0.040,
        Surface::Paving => 0.040,
        Surface::LimestoneFine => 0.025,
        Surface::CarvedTrim => 0.035,
        Surface::Cliff => 0.082,
        Surface::Meadow => 0.034,
        Surface::Dirt => 0.045,
        Surface::Bark => 0.032,
        Surface::SyndicatePlate => 0.016,
        Surface::LakeBed => 0.069,
    }
}

fn uniform_of(m: &Material) -> Uniform {
    let base = match (m.base_texture.is_some(), m.shading, m.name.as_str()) {
        (false, _, _) => 0,
        (true, Shading::Face, "face_head") => 4, // residents’ frontal face chart
        (true, Shading::Face, "face_eye") => 2,  // complete eye painting
        (true, Shading::Face, "face_iris") => 3, // tinted disc with a radial UV chart
        _ => 1,
    };
    let surface = match m.surface {
        Some((surface, mapping, repeat)) => Vec4::new(
            surface as u32 as f32,
            if mapping == Mapping::Triplanar {
                1.0
            } else {
                0.0
            },
            1.0 / repeat.max(0.01),
            (relief_metres(surface) / repeat.max(0.01)).min(0.025),
        ),
        None => Vec4::new(-1.0, 0.0, 1.0, 0.0),
    };
    Uniform {
        base_color: Vec4::from(m.base_color),
        emissive: Vec4::new(m.emissive[0], m.emissive[1], m.emissive[2], m.weathering),
        params: Vec4::new(m.metallic, m.roughness, m.alpha_cutoff, m.outline),
        surface,
        flags: [
            base,
            m.normal_texture.is_some() as u32,
            m.orm_texture.is_some() as u32,
            shading_index(m.shading),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relief_tracks_tile_size_and_limits_uv_travel() {
        let mut m = Material::default();
        assert_eq!(uniform_of(&m).surface.w, 0.0);
        for layer in Surface::ALL {
            m.surface = Some((layer, Mapping::Triplanar, 4.0));
            let large = uniform_of(&m).surface.w;
            assert!(large > 0.0 && large <= 0.025);
            m.surface = Some((layer, Mapping::Triplanar, 8.0));
            assert_eq!(uniform_of(&m).surface.w, large * 0.5);
            m.surface = Some((layer, Mapping::Triplanar, 0.0));
            assert_eq!(uniform_of(&m).surface.w, 0.025);
        }
    }
}
