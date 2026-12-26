//! GPU driven meadow: blades are culled by a compute pass into one indirect draw per level of
//! detail, bent by the wind and by a small trample map around the player.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};
use slm_core::scene::{Displacer, GrassBlade, SceneFrame};
use slm_core::settings::GraphicsSettings;

use super::{FullscreenBuilder, Recorder, STAGES, bind, target, uniform_buffer, view};
use crate::culling::Frustum;
use crate::frame::Camera;
use crate::gpu::Gpu;
use crate::shader;
use crate::targets::{DEPTH, HDR, NORMAL, VELOCITY};

/// Side of the squares the meadow is sorted into, for culling on the CPU.
const TILE: f32 = 4.0;
/// Blades handled by one compute workgroup.
const CHUNK: u32 = 64;
/// `SEGMENTS`, `CLUMP` and `WIDTH` of every level of detail.
const LEVELS: [(u32, u32, f64); 3] = [(4, 4, 1.0), (2, 3, 1.55), (1, 2, 2.6)];
const FLOWERS: usize = LEVELS.len();
const PETALS: u32 = 5;
const MAX_FEET: usize = 16;
/// Width of the trample map in metres and texels.
const WINDOW: f32 = 26.0;
const WINDOW_TEXELS: u32 = 256;
/// Trodden grass stands up again in about a second and a half.
const RECOVERY: f32 = 2.6;

/// Mirrors `struct Blade` in `grass_common.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Blade {
    position: [f32; 3],
    height: f32,
    yaw: f32,
    seed: f32,
    rank: f32,
    kind: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    trample: Vec4,
    look: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Trample {
    window: Vec4,
    params: Vec4,
    feet: [Vec4; MAX_FEET],
    motion: [Vec4; MAX_FEET],
}

struct Tile {
    first: u32,
    count: u32,
    center: Vec3,
    radius: f32,
}

/// Buffers that depend on the level.
struct Meadow {
    tiles: Vec<Tile>,
    chunks: wgpu::Buffer,
    visible: wgpu::Buffer,
    args: wgpu::Buffer,
    /// Bytes of one list inside `visible`.
    stride: u64,
    /// One group per trample image that may be current.
    shapes: [wgpu::BindGroup; 2],
    work: wgpu::BindGroup,
}

pub struct GrassPass {
    shape_layout: wgpu::BindGroupLayout,
    work_layout: wgpu::BindGroupLayout,
    cull: wgpu::ComputePipeline,
    depth: Vec<wgpu::RenderPipeline>,
    color: Vec<wgpu::RenderPipeline>,
    params: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Range of `indices` for every level and for the flowers.
    ranges: Vec<std::ops::Range<u32>>,
    meadow: Option<Meadow>,
    trample: wgpu::RenderPipeline,
    trample_params: wgpu::Buffer,
    maps: [wgpu::TextureView; 2],
    trample_groups: [wgpu::BindGroup; 2],
    /// Image written last.
    current: usize,
    origin: Option<Vec2>,
    /// Number of compute workgroups of this frame.
    groups: u32,
}

fn entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

fn storage(read_only: bool) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only },
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

impl GrassPass {
    pub fn new(
        gpu: &Gpu,
        builder: &FullscreenBuilder<'_>,
        lighting: &wgpu::BindGroupLayout,
    ) -> Self {
        let device = &gpu.device;
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let shape_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass"),
            entries: &[
                entry(0, STAGES, storage(true)),
                entry(1, STAGES, super::Slot::Texture.ty()),
                entry(2, STAGES, uniform),
            ],
        });
        let compute = wgpu::ShaderStages::COMPUTE;
        let work_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass culling"),
            entries: &[
                entry(0, compute, storage(true)),
                entry(1, compute, storage(false)),
                entry(2, compute, storage(false)),
            ],
        });
        let layout = |label, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let frame = Some(builder.frame_layout);
        let cull = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("grass culling"),
            layout: Some(&layout(
                "grass culling",
                &[frame, Some(&shape_layout), Some(&work_layout)],
            )),
            module: &shader::module(device, "grass_cull.wgsl", &[]),
            entry_point: Some("cs_cull"),
            compilation_options: Default::default(),
            cache: gpu.pipeline_cache.as_ref(),
        });

        let depth_layout = layout("grass depth", &[frame, Some(&shape_layout)]);
        let color_layout = layout("grass", &[frame, Some(&shape_layout), None, Some(lighting)]);
        let depth_module = shader::module(device, "grass_depth.wgsl", &[]);
        let color_module = shader::module(device, "grass.wgsl", &[]);
        let pipelines = |depth: bool| -> Vec<wgpu::RenderPipeline> {
            (0..=FLOWERS)
                .map(|level| {
                    let (module, layout) = if depth {
                        (&depth_module, &depth_layout)
                    } else {
                        (&color_module, &color_layout)
                    };
                    let vertex = match (depth, level == FLOWERS) {
                        (true, false) => "vs_grass_depth",
                        (true, true) => "vs_flower_depth",
                        (false, false) => "vs_grass",
                        (false, true) => "vs_flower",
                    };
                    let (segments, clump, width) = LEVELS[level.min(FLOWERS - 1)];
                    let constants = [
                        ("SEGMENTS", f64::from(segments)),
                        ("CLUMP", f64::from(clump)),
                        ("WIDTH", width),
                    ];
                    let options = wgpu::PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    };
                    let solid = |format| Some(wgpu::ColorTargetState::from(format));
                    let targets = if depth {
                        vec![solid(VELOCITY), solid(NORMAL)]
                    } else {
                        vec![solid(HDR)]
                    };
                    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some(vertex),
                        layout: Some(layout),
                        vertex: wgpu::VertexState {
                            module,
                            entry_point: Some(vertex),
                            compilation_options: options.clone(),
                            buffers: &[Some(wgpu::VertexBufferLayout {
                                array_stride: 4,
                                step_mode: wgpu::VertexStepMode::Instance,
                                attributes: &wgpu::vertex_attr_array![0 => Uint32],
                            })],
                        },
                        primitive: Default::default(),
                        depth_stencil: Some(wgpu::DepthStencilState {
                            format: DEPTH,
                            depth_write_enabled: Some(depth),
                            depth_compare: Some(if depth {
                                wgpu::CompareFunction::Greater
                            } else {
                                wgpu::CompareFunction::Equal
                            }),
                            stencil: Default::default(),
                            bias: Default::default(),
                        }),
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module,
                            entry_point: Some(if depth { "fs_grass_depth" } else { "fs_grass" }),
                            compilation_options: options,
                            targets: &targets,
                        }),
                        multiview_mask: None,
                        cache: gpu.pipeline_cache.as_ref(),
                    })
                })
                .collect()
        };

        let (indices, ranges) = index_lists();
        let index_buffer =
            super::filled_buffer(gpu, "grass indices", wgpu::BufferUsages::INDEX, &indices);

        let trample_layout = super::layout(
            device,
            "trample",
            &[(0, super::Slot::Uniform), (1, super::Slot::Texture)],
        );
        let trample_params = uniform_buffer::<Trample>(device, "trample");
        let maps = [0, 1].map(|_| target(device, "trample", (WINDOW_TEXELS, WINDOW_TEXELS), HDR));
        let trample_groups = [1, 0].map(|source: usize| {
            bind(
                device,
                "trample",
                &trample_layout,
                0,
                &[trample_params.as_entire_binding(), view(&maps[source])],
            )
        });
        let trample_module = builder.module("trample.wgsl");
        Self {
            depth: pipelines(true),
            color: pipelines(false),
            shape_layout,
            work_layout,
            cull,
            params: uniform_buffer::<Params>(device, "grass"),
            indices: index_buffer,
            ranges,
            meadow: None,
            trample: builder.build(
                &trample_module,
                "fs_trample",
                Some(&trample_layout),
                HDR,
                None,
                None,
            ),
            trample_params,
            maps,
            trample_groups,
            current: 0,
            origin: None,
            groups: 0,
        }
    }

    pub fn load(&mut self, gpu: &Gpu, grass: &[GrassBlade]) {
        self.meadow = None;
        if grass.is_empty() {
            return;
        }
        let device = &gpu.device;
        let (blades, tiles) = sort(grass);
        let count = blades.len() as u64;
        let buffer = |label, size: u64, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let blade_buffer =
            super::filled_buffer(gpu, "blades", wgpu::BufferUsages::STORAGE, &blades);
        let most_chunks = tiles
            .iter()
            .map(|t| u64::from(t.count.div_ceil(CHUNK)))
            .sum::<u64>();
        let chunks = buffer("grass chunks", most_chunks * 8, wgpu::BufferUsages::empty());
        let stride = count * 4;
        let visible = buffer(
            "visible grass",
            stride * (FLOWERS as u64 + 1),
            wgpu::BufferUsages::VERTEX,
        );
        let args = buffer(
            "grass draws",
            (FLOWERS as u64 + 1) * 20,
            wgpu::BufferUsages::INDIRECT,
        );
        let shapes = [0, 1].map(|map: usize| {
            bind(
                device,
                "grass",
                &self.shape_layout,
                0,
                &[
                    blade_buffer.as_entire_binding(),
                    view(&self.maps[map]),
                    self.params.as_entire_binding(),
                ],
            )
        });
        let work = bind(
            device,
            "grass culling",
            &self.work_layout,
            0,
            &[
                chunks.as_entire_binding(),
                visible.as_entire_binding(),
                args.as_entire_binding(),
            ],
        );
        self.meadow = Some(Meadow {
            tiles,
            chunks,
            visible,
            args,
            stride,
            shapes,
            work,
        });
    }

    /// Updates the trample map and culls. Runs before the depth pass.
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        rec: &mut Recorder<'_>,
        scene: &SceneFrame,
        camera: &Camera,
        settings: &GraphicsSettings,
    ) {
        self.groups = 0;
        let Some(meadow) = &self.meadow else { return };
        let reach = settings.grass_distance.max(1.0);
        let density = settings.grass_density.clamp(0.0, 1.0);
        let frustum = Frustum::from_view_proj(&camera.view_proj());
        let mut chunks: Vec<[u32; 2]> = Vec::new();
        for tile in &meadow.tiles {
            let distance = tile.center.distance(camera.position) - tile.radius;
            // Tall grass is drawn a little further than the meadow.
            if distance > reach * 1.25 || !frustum.intersects_sphere(tile.center, tile.radius) {
                continue;
            }
            // Blades are sorted by rank, so the tail that the density removes is never visited.
            let kept = (tile.count as f32 * density).ceil() as u32;
            let mut start = 0;
            while start < kept {
                let count = (kept - start).min(CHUNK);
                chunks.push([tile.first + start, count]);
                start += count;
            }
        }
        if chunks.is_empty() {
            return;
        }
        let limit = gpu.device.limits().max_compute_workgroups_per_dimension;
        self.groups = (chunks.len() as u32).min(limit);
        gpu.queue
            .write_buffer(&meadow.chunks, 0, bytemuck::cast_slice(&chunks));
        let args: Vec<[u32; 5]> = self
            .ranges
            .iter()
            .map(|r| [r.end - r.start, 0, r.start, 0, 0])
            .collect();
        gpu.queue
            .write_buffer(&meadow.args, 0, bytemuck::cast_slice(&args));

        let origin = if settings.grass_interaction {
            Some(self.record_trample(gpu, rec, scene, camera))
        } else {
            None
        };
        self.origin = origin;
        let params = Params {
            trample: origin.map_or(Vec4::ZERO, |o| Vec4::new(o.x, o.y, 1.0 / WINDOW, 1.0)),
            look: Vec4::new(
                reach,
                density,
                self.groups as f32,
                scene.atmosphere.grass_hidden.clamp(0.0, 1.0),
            ),
        };
        gpu.queue
            .write_buffer(&self.params, 0, bytemuck::bytes_of(&params));

        let meadow = self.meadow.as_ref().expect("checked above");
        let mut pass = rec
            .encoder
            .begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("grass culling"),
                timestamp_writes: None,
            });
        pass.set_pipeline(&self.cull);
        pass.set_bind_group(0, rec.frame, &[]);
        pass.set_bind_group(1, &meadow.shapes[self.current], &[]);
        pass.set_bind_group(2, &meadow.work, &[]);
        pass.dispatch_workgroups(self.groups, 1, 1);
    }

    /// Returns the world position of the corner of the map.
    fn record_trample(
        &mut self,
        gpu: &Gpu,
        rec: &mut Recorder<'_>,
        scene: &SceneFrame,
        camera: &Camera,
    ) -> Vec2 {
        let texel = WINDOW / WINDOW_TEXELS as f32;
        let ahead = camera.position + camera.forward.with_y(0.0).normalize_or_zero() * WINDOW * 0.3;
        let corner = ((Vec2::new(ahead.x, ahead.z) - WINDOW * 0.5) / texel).round() * texel;
        let close: Vec<&Displacer> = scene
            .displacers
            .iter()
            .filter(|d| d.position.distance(ahead) < WINDOW)
            .take(MAX_FEET)
            .collect();
        let mut feet = [Vec4::ZERO; MAX_FEET];
        let mut motion = [Vec4::ZERO; MAX_FEET];
        for (i, d) in close.iter().enumerate() {
            feet[i] = d.position.extend(d.radius);
            motion[i] = d.velocity.clamp_length_max(8.0).extend(0.0);
        }
        // Without history everything stands upright: point the lookup outside of the old window.
        let before = self.origin.unwrap_or(corner + WINDOW * 4.0);
        let data = Trample {
            window: Vec4::new(corner.x, corner.y, before.x, before.y),
            params: Vec4::new(
                WINDOW,
                (-RECOVERY * scene.dt).exp(),
                1.0 - (-22.0 * scene.dt).exp(),
                close.len() as f32,
            ),
            feet,
            motion,
        };
        gpu.queue
            .write_buffer(&self.trample_params, 0, bytemuck::bytes_of(&data));
        self.current = 1 - self.current;
        rec.fullscreen(
            "trample",
            &self.trample,
            Some(&self.trample_groups[self.current]),
            &self.maps[self.current],
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
        );
        corner
    }

    /// Draws into an open depth or colour pass; group 0 and, for colour, group 3 are already set.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        depth: bool,
        stats: &mut crate::FrameStats,
    ) {
        let Some(meadow) = self.meadow.as_ref().filter(|_| self.groups > 0) else {
            return;
        };
        pass.set_bind_group(1, &meadow.shapes[self.current], &[]);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let pipelines = if depth { &self.depth } else { &self.color };
        for (list, pipeline) in pipelines.iter().enumerate() {
            let offset = list as u64 * meadow.stride;
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, meadow.visible.slice(offset..offset + meadow.stride));
            pass.draw_indexed_indirect(&meadow.args, list as u64 * 20);
            stats.draw_calls += 1;
        }
    }
}

/// Groups blades into tiles and orders every tile by a stable random rank.
fn sort(grass: &[GrassBlade]) -> (Vec<Blade>, Vec<Tile>) {
    let key = |b: &GrassBlade| {
        let cell = |v: f32| (v / TILE).floor() as i32;
        (cell(b.position[2]), cell(b.position[0]))
    };
    // Well distributed and independent of the seed the artist sees as hue.
    let rank = |i: usize| {
        (i as u32)
            .wrapping_mul(0x9E37_79B9)
            .wrapping_add(0x7F4A_7C15)
            .rotate_left(13)
            .wrapping_mul(0x85EB_CA6B)
    };
    let mut order: Vec<usize> = (0..grass.len()).collect();
    order.sort_by_key(|&i| (key(&grass[i]), rank(i)));

    let mut blades = Vec::with_capacity(grass.len());
    let mut tiles = Vec::new();
    for run in order.chunk_by(|&a, &b| key(&grass[a]) == key(&grass[b])) {
        let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
        let first = blades.len() as u32;
        for (place, &i) in run.iter().enumerate() {
            let b = &grass[i];
            let root = Vec3::from(b.position);
            min = min.min(root - Vec3::splat(0.2));
            max = max.max(root + Vec3::new(0.2, b.height + 0.1, 0.2));
            let tall = if b.tall > 0.5 { 1.0 } else { 0.0 };
            let flower = if b.flower > b.seed.fract() * 0.999 && b.flower > 0.0 {
                2.0
            } else {
                0.0
            };
            blades.push(Blade {
                position: b.position,
                height: b.height,
                yaw: b.yaw,
                seed: b.seed,
                rank: place as f32 / run.len() as f32,
                kind: tall + flower,
            });
        }
        tiles.push(Tile {
            first,
            count: run.len() as u32,
            center: (min + max) * 0.5,
            radius: min.distance(max) * 0.5,
        });
    }
    (blades, tiles)
}

/// Triangles of a clump for every level, then of a flower head.
fn index_lists() -> (Vec<u32>, Vec<std::ops::Range<u32>>) {
    let mut indices = Vec::new();
    let mut ranges = Vec::new();
    for (segments, clump, _) in LEVELS {
        let first = indices.len() as u32;
        for member in 0..clump {
            let base = member * (2 * segments + 1);
            for k in 0..segments {
                let a = base + 2 * k;
                indices.extend([a, a + 1, a + 2]);
                if k + 1 < segments {
                    indices.extend([a + 1, a + 3, a + 2]);
                }
            }
        }
        ranges.push(first..indices.len() as u32);
    }
    let first = indices.len() as u32;
    for petal in 0..PETALS {
        let a = petal * 4;
        indices.extend([a, a + 1, a + 2, a, a + 2, a + 3]);
    }
    ranges.push(first..indices.len() as u32);
    (indices, ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_cover_every_blade_once_in_rank_order() {
        let grass: Vec<GrassBlade> = (0..5000)
            .map(|i| GrassBlade {
                position: [(i % 71) as f32 * 0.3 - 9.0, 0.0, (i / 71) as f32 * 0.4],
                height: 0.3,
                yaw: 0.0,
                seed: (i as f32 * 0.618).fract(),
                tall: 0.0,
                flower: 0.0,
            })
            .collect();
        let (blades, tiles) = sort(&grass);
        assert_eq!(blades.len(), grass.len());
        let mut next = 0;
        for tile in &tiles {
            assert_eq!(tile.first, next);
            next += tile.count;
            let run = &blades[tile.first as usize..next as usize];
            assert!(run.is_sorted_by(|a, b| a.rank <= b.rank));
            assert!(
                run.iter()
                    .all(|b| Vec3::from(b.position).distance(tile.center) <= tile.radius)
            );
            // A density cut must not remove one side of the tile first.
            let half = &run[..run.len() / 2];
            let mean = half.iter().map(|b| b.position[0]).sum::<f32>() / half.len().max(1) as f32;
            assert!(
                tile.count < 60 || (mean - tile.center.x).abs() < TILE * 0.25,
                "{mean} {}",
                tile.center.x
            );
        }
        assert_eq!(next as usize, grass.len());
    }

    #[test]
    fn index_lists_stay_inside_their_clump() {
        let (indices, ranges) = index_lists();
        for (range, (segments, clump, _)) in ranges.iter().zip(LEVELS) {
            let list = &indices[range.start as usize..range.end as usize];
            assert_eq!(list.len() as u32, clump * (2 * segments - 1) * 3);
            assert_eq!(*list.iter().max().unwrap(), clump * (2 * segments + 1) - 1);
        }
    }
}
