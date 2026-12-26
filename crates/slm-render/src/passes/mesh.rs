//! Pipelines and draw loops for every pass that rasterises models: shadows, depth, shading.

use std::collections::HashMap;

use crate::geometry::{GpuSkinnedVertex, GpuVertex, INSTANCE_ATTRIBUTE};
use crate::gpu::Gpu;
use crate::scene::{Draw, DrawFlags, FOLIAGE, Scene};
use crate::shader;
use crate::targets::{DEPTH, HDR, NORMAL, VELOCITY};
use crate::{FrameStats, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeshPass {
    Shadow,
    /// Depth, velocity and normals.
    Depth,
    /// Shading of what the depth pass left visible.
    Color,
}

impl MeshPass {
    /// Drops the flags this pass does not care about so pipelines are shared.
    pub fn normalise(self, flags: DrawFlags) -> DrawFlags {
        use DrawFlags as F;
        let foliage = flags.shading() == FOLIAGE;
        let unshaded = if foliage { flags } else { flags.unshaded() };
        match self {
            // Ghosts and outlines never reach the shadow pass.
            MeshPass::Shadow => unshaded.without(F::OUTLINE | F::GHOST),
            MeshPass::Depth if flags.has(F::OUTLINE) => {
                unshaded.without(F::GHOST | F::DOUBLE_SIDED)
            }
            MeshPass::Depth => unshaded.without(F::GHOST),
            MeshPass::Color if flags.has(F::OUTLINE) => {
                unshaded.without(F::GHOST | F::DOUBLE_SIDED | F::DISCARD)
            }
            // Holograms replace the shading model altogether.
            MeshPass::Color if flags.has(F::GHOST) => unshaded.without(F::DISCARD),
            // The depth pass already discarded; equal depth does the rest.
            MeshPass::Color => flags.without(F::DISCARD),
        }
    }
}

pub struct MeshPipelines {
    layouts: [wgpu::PipelineLayout; 3],
    pipelines: HashMap<(MeshPass, DrawFlags), wgpu::RenderPipeline>,
}

pub struct MeshLayouts<'a> {
    pub frame: &'a wgpu::BindGroupLayout,
    pub material: &'a wgpu::BindGroupLayout,
    pub instances: &'a wgpu::BindGroupLayout,
    pub shadow_view: &'a wgpu::BindGroupLayout,
    pub lighting: &'a wgpu::BindGroupLayout,
}

impl MeshPipelines {
    pub fn new(gpu: &Gpu, layouts: &MeshLayouts<'_>) -> Self {
        let layout = |label, last: Option<&wgpu::BindGroupLayout>| {
            let mut groups = vec![
                Some(layouts.frame),
                Some(layouts.material),
                Some(layouts.instances),
            ];
            groups.extend(last.map(Some));
            gpu.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(label),
                    bind_group_layouts: &groups,
                    immediate_size: 0,
                })
        };
        Self {
            layouts: [
                layout("shadow", Some(layouts.shadow_view)),
                layout("depth", None),
                layout("color", Some(layouts.lighting)),
            ],
            pipelines: HashMap::new(),
        }
    }

    /// Compiles everything the uploaded parts can ever need, so nothing stutters in game.
    pub fn prepare(&mut self, gpu: &Gpu, scene: &Scene, first_part: usize) {
        use DrawFlags as F;
        for part in &scene.parts[first_part..] {
            let solid = part.flags;
            let faded = solid.with(F::DISCARD);
            for flags in [solid, faded] {
                self.ensure(gpu, MeshPass::Shadow, flags);
                self.ensure(gpu, MeshPass::Depth, flags);
                self.ensure(gpu, MeshPass::Color, flags);
            }
            if solid.has(F::SKINNED) {
                self.ensure(gpu, MeshPass::Color, solid.with(F::GHOST));
            }
            if part.outlined {
                for flags in [solid, faded] {
                    self.ensure(gpu, MeshPass::Depth, flags.with(F::OUTLINE));
                    self.ensure(gpu, MeshPass::Color, flags.with(F::OUTLINE));
                }
            }
        }
    }

    /// Compiles whatever an unusual combination in this frame still misses.
    pub fn prepare_frame(&mut self, gpu: &Gpu, scene: &Scene) {
        let lists = &scene.lists;
        for draw in lists.shadows.iter().flatten() {
            self.ensure(gpu, MeshPass::Shadow, draw.flags);
        }
        for draw in lists.depth.iter().chain(&lists.ghosts) {
            self.ensure(gpu, MeshPass::Depth, draw.flags);
            self.ensure(gpu, MeshPass::Color, draw.flags);
        }
    }

    fn ensure(&mut self, gpu: &Gpu, pass: MeshPass, flags: DrawFlags) {
        let flags = pass.normalise(flags);
        let layouts = &self.layouts;
        self.pipelines
            .entry((pass, flags))
            .or_insert_with(|| build(gpu, layouts, pass, flags));
    }

    /// Records `draws`; the caller has set the frame group and the pass-specific group 3.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        kind: MeshPass,
        draws: &[Draw],
        world: &World<'_>,
        stats: &mut FrameStats,
    ) {
        let World {
            scene,
            geometry,
            materials,
            ..
        } = *world;
        pass.set_bind_group(2, scene.bind_group(), &[]);
        pass.set_index_buffer(geometry.indices(), wgpu::IndexFormat::Uint32);
        pass.set_vertex_buffer(1, scene.ids());
        let (mut flags, mut material, mut skinned) = (None, None, None);
        for draw in draws {
            let key = kind.normalise(draw.flags);
            if flags != Some(key) {
                flags = Some(key);
                pass.set_pipeline(&self.pipelines[&(kind, key)]);
            }
            // Passes without shading only read the material to alpha test.
            let reads_material = kind == MeshPass::Color
                || key.has(DrawFlags::DISCARD)
                || key.has(DrawFlags::OUTLINE);
            if material.is_none() || (reads_material && material != Some(draw.material)) {
                material = Some(draw.material);
                pass.set_bind_group(1, materials.bind_group(draw.material), &[]);
            }
            let is_skinned = draw.flags.has(DrawFlags::SKINNED);
            if skinned != Some(is_skinned) {
                skinned = Some(is_skinned);
                pass.set_vertex_buffer(0, geometry.vertices(is_skinned));
            }
            pass.draw_indexed(
                draw.first_index..draw.first_index + draw.index_count,
                draw.base_vertex,
                draw.first..draw.first + draw.count,
            );
            stats.draw_calls += 1;
            stats.triangles += draw.index_count as u64 / 3 * draw.count as u64;
        }
    }
}

fn build(
    gpu: &Gpu,
    layouts: &[wgpu::PipelineLayout; 3],
    pass: MeshPass,
    flags: DrawFlags,
) -> wgpu::RenderPipeline {
    use DrawFlags as F;
    let mut defines = vec![match flags.shading() {
        0 => "SHADE_ENVIRONMENT",
        1 => "SHADE_SKIN",
        2 => "SHADE_FACE",
        3 => "SHADE_HAIR",
        4 => "SHADE_CLOTH",
        5 => "SHADE_METAL",
        6 => "SHADE_CRYSTAL",
        7 => "SHADE_EMISSIVE",
        _ => "SHADE_FOLIAGE",
    }];
    if (1..=4).contains(&flags.shading()) {
        defines.push("SHADE_CEL");
    }
    if flags.shading() == FOLIAGE {
        defines.push("FOLIAGE");
    }
    for (bit, name) in [
        (F::SKINNED, "SKINNED"),
        (F::DISCARD, "DISCARD"),
        (F::GHOST, "GHOST"),
        (F::OUTLINE, "OUTLINE"),
    ] {
        if flags.has(bit) {
            defines.push(name);
        }
    }
    let (file, vertex_entry, fragment_entry, layout) = match pass {
        MeshPass::Shadow => ("shadow.wgsl", "vs_shadow", "fs_shadow", &layouts[0]),
        MeshPass::Depth => ("prepass.wgsl", "vs_prepass", "fs_prepass", &layouts[1]),
        MeshPass::Color => ("forward.wgsl", "vs_forward", "fs_forward", &layouts[2]),
    };
    let module = shader::module(&gpu.device, file, &defines);
    let solid = |format| Some(wgpu::ColorTargetState::from(format));
    let targets = match pass {
        MeshPass::Shadow => vec![],
        MeshPass::Depth => vec![solid(VELOCITY), solid(NORMAL)],
        MeshPass::Color if flags.has(F::GHOST) => vec![Some(wgpu::ColorTargetState {
            format: HDR,
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        })],
        MeshPass::Color => vec![solid(HDR)],
    };
    let has_fragment = pass != MeshPass::Shadow || flags.has(F::DISCARD);
    let skinned = flags.has(F::SKINNED);
    let vertex_layout = if skinned {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<GpuSkinnedVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &GpuSkinnedVertex::ATTRIBUTES,
        }
    } else {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &GpuVertex::ATTRIBUTES,
        }
    };
    let ids = wgpu::VertexBufferLayout {
        array_stride: 4,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &INSTANCE_ATTRIBUTE,
    };
    let cull_mode = if flags.has(F::OUTLINE) {
        Some(wgpu::Face::Front)
    } else if flags.has(F::DOUBLE_SIDED) {
        None
    } else {
        Some(wgpu::Face::Back)
    };
    let depth_stencil = wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(pass != MeshPass::Color),
        depth_compare: Some(match pass {
            MeshPass::Shadow => wgpu::CompareFunction::Less,
            MeshPass::Depth => wgpu::CompareFunction::Greater,
            MeshPass::Color => wgpu::CompareFunction::Equal,
        }),
        stencil: Default::default(),
        bias: match pass {
            MeshPass::Shadow => wgpu::DepthBiasState {
                constant: 0,
                slope_scale: 1.6,
                clamp: 0.004,
            },
            _ => Default::default(),
        },
    };
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(&format!("{file} {defines:?}")),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vertex_entry),
                compilation_options: Default::default(),
                buffers: &[Some(vertex_layout), Some(ids)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode,
                ..Default::default()
            },
            depth_stencil: Some(depth_stencil),
            multisample: Default::default(),
            fragment: has_fragment.then_some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fragment_entry),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: gpu.pipeline_cache.as_ref(),
        })
}
