//! Sun shadow cascades and the bind group with every lighting input.

use glam::{Mat4, Vec3};
use slm_core::settings::Quality;

use crate::World;
use crate::culling::LightVolume;
use crate::frame::Camera;
use crate::gpu::Gpu;
use crate::passes::mesh::MeshPass;
use crate::passes::{Recorder, Slot, bind, layout, view};
use crate::scene::Caster;
use crate::shadow_fit::{Cascades, MAX_CASCADES, ShadowQuality, fit};
use crate::surfaces::SurfaceArrays;
use crate::targets::{DEPTH, Targets};

/// Spacing of dynamic uniform offsets every backend accepts.
const VIEW_STRIDE: u64 = 256;
/// Cascades from this index on are redrawn every other frame.
const FAR_CASCADE: usize = 2;

pub struct Lighting {
    pub layout: wgpu::BindGroupLayout,
    pub shadow_view_layout: wgpu::BindGroupLayout,
    quality: ShadowQuality,
    map: ShadowMap,
    views: wgpu::Buffer,
    view_group: wgpu::BindGroup,
    compare: wgpu::Sampler,
    surfaces: SurfaceArrays,
    group: wgpu::BindGroup,
    /// Same inputs with the copied depth, for passes that write the real one.
    late_group: wgpu::BindGroup,
    cascades: Option<Cascades>,
    /// Which cascades are redrawn this frame.
    refreshed: [bool; MAX_CASCADES],
    /// Volume of the finer neighbour at the time each cascade was drawn.
    inner: [Option<LightVolume>; MAX_CASCADES],
}

struct ShadowMap {
    layers: Vec<wgpu::TextureView>,
    array: wgpu::TextureView,
}

impl ShadowMap {
    fn new(device: &wgpu::Device, quality: &ShadowQuality) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d {
                width: quality.resolution,
                height: quality.resolution,
                depth_or_array_layers: quality.cascades as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let layers = (0..quality.cascades as u32)
            .map(|layer| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let array = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        Self { layers, array }
    }
}

impl Lighting {
    pub fn new(
        gpu: &Gpu,
        surfaces: SurfaceArrays,
        shadows: Quality,
        environment: &wgpu::TextureView,
        occlusion: &wgpu::TextureView,
        targets: &Targets,
    ) -> Self {
        let device = &gpu.device;
        let layout_all = layout(
            device,
            "lighting",
            &[
                (0, Slot::DepthArray),
                (1, Slot::CompareSampler),
                (2, Slot::Cube),
                (3, Slot::Unfiltered),
                (4, Slot::Depth),
                (5, Slot::TextureArray),
                (6, Slot::TextureArray),
                (7, Slot::TextureArray),
                (8, Slot::Texture),
                (9, Slot::Unfiltered),
            ],
        );
        let shadow_view_layout = layout(device, "shadow view", &[(0, Slot::DynamicUniform)]);
        let views = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow views"),
            size: VIEW_STRIDE * MAX_CASCADES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let one_view = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &views,
            offset: 0,
            size: wgpu::BufferSize::new(size_of::<Mat4>() as u64),
        });
        let view_group = bind(device, "shadow view", &shadow_view_layout, 0, &[one_view]);
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let quality = ShadowQuality::of(shadows);
        let map = ShadowMap::new(device, &quality);
        let [group, late_group] = [&targets.depth, &targets.scene_depth].map(|depth| {
            group(
                device,
                &layout_all,
                &map,
                &compare,
                environment,
                occlusion,
                depth,
                &surfaces,
                &targets.previous,
                &targets.normal,
            )
        });
        Self {
            layout: layout_all,
            shadow_view_layout,
            quality,
            map,
            views,
            view_group,
            compare,
            surfaces,
            group,
            late_group,
            cascades: None,
            refreshed: [false; MAX_CASCADES],
            inner: [None; MAX_CASCADES],
        }
    }

    /// The caller must [`Lighting::bind`] afterwards.
    pub fn set_shadow_quality(&mut self, gpu: &Gpu, shadows: Quality) {
        self.quality = ShadowQuality::of(shadows);
        self.map = ShadowMap::new(&gpu.device, &self.quality);
        self.cascades = None;
    }

    pub fn bind(
        &mut self,
        gpu: &Gpu,
        environment: &wgpu::TextureView,
        occlusion: &wgpu::TextureView,
        targets: &Targets,
    ) {
        [self.group, self.late_group] = [&targets.depth, &targets.scene_depth].map(|depth| {
            group(
                &gpu.device,
                &self.layout,
                &self.map,
                &self.compare,
                environment,
                occlusion,
                depth,
                &self.surfaces,
                &targets.previous,
                &targets.normal,
            )
        });
    }

    pub fn group(&self) -> &wgpu::BindGroup {
        &self.group
    }

    pub fn late_group(&self) -> &wgpu::BindGroup {
        &self.late_group
    }

    /// Places the cascades. Far ones keep last frame's matrix (and contents) every other frame.
    pub fn fit(&mut self, camera: &Camera, to_sun: Vec3, frame_index: u32, cut: bool) {
        let mut next = fit(camera, to_sun, &self.quality);
        self.refreshed = [false; MAX_CASCADES];
        for i in 0..next.count {
            // A coarse cascade lacks the casters its finer neighbour owned when it was drawn.
            let uncovered = i > 0
                && self.inner[i]
                    .is_some_and(|v| v.drift(&next.volumes[i - 1]) > LightVolume::SLACK);
            let due = i < FAR_CASCADE || (frame_index as usize + i).is_multiple_of(2) || uncovered;
            match &self.cascades {
                Some(old) if !due && !cut => {
                    next.matrices[i] = old.matrices[i];
                    next.volumes[i] = old.volumes[i];
                    next.texel[i] = old.texel[i];
                    next.range[i] = old.range[i];
                }
                _ => {
                    self.refreshed[i] = true;
                    self.inner[i] = (i > 0).then(|| next.volumes[i - 1]);
                }
            }
        }
        self.cascades = Some(next);
    }

    /// Only valid after [`Lighting::fit`].
    pub fn cascades(&self) -> &Cascades {
        self.cascades
            .as_ref()
            .expect("fit() runs first in every frame")
    }

    /// The cascades that need their casters this frame.
    pub fn casters(&self) -> Vec<Option<Caster>> {
        let cascades = self.cascades();
        (0..cascades.count)
            .map(|i| {
                self.refreshed[i].then(|| Caster {
                    volume: cascades.volumes[i],
                    texel: cascades.texel[i],
                    inner: self.inner[i],
                })
            })
            .collect()
    }

    pub(crate) fn record_shadows(&self, gpu: &Gpu, rec: &mut Recorder<'_>, world: &World<'_>) {
        let cascades = self.cascades();
        for (i, layer) in self.map.layers.iter().enumerate() {
            if !self.refreshed[i] {
                continue;
            }
            let offset = i as u64 * VIEW_STRIDE;
            gpu.queue.write_buffer(
                &self.views,
                offset,
                bytemuck::bytes_of(&cascades.matrices[i]),
            );
            let mut pass = rec.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow cascade"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: layer,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, rec.frame, &[]);
            pass.set_bind_group(3, &self.view_group, &[offset as u32]);
            world.draw(
                &mut pass,
                MeshPass::Shadow,
                &world.scene.lists.shadows[i],
                rec.stats,
            );
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "one argument per binding")]
fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    map: &ShadowMap,
    compare: &wgpu::Sampler,
    environment: &wgpu::TextureView,
    occlusion: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    surfaces: &SurfaceArrays,
    previous: &wgpu::TextureView,
    normals: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let resources = [
        view(&map.array),
        wgpu::BindingResource::Sampler(compare),
        view(environment),
        view(occlusion),
        view(depth),
        view(&surfaces.albedo),
        view(&surfaces.normal),
        view(&surfaces.orm),
        view(previous),
        view(normals),
    ];
    bind(device, "lighting", layout, 0, &resources)
}
