//! Draws particles, ribbons and the motes drifting along the route.

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};
use slm_core::scene::{SceneFrame, StaticScene, WaterBody};
use slm_core::settings::{GraphicsSettings, Preset};

use super::{Drawn, FullscreenBuilder, Slot, bind, filled_buffer, layout, uniform_buffer};
use crate::FrameStats;
use crate::culling::Frustum;
use crate::effects::{Effects, GpuParticle};
use crate::frame::Camera;
use crate::gpu::Gpu;
use crate::ribbons::{self, RibbonVertex};

/// Instance numbers reserved for every volume; mirrors STRIDE in `motes.wgsl`.
const MOTE_STRIDE: u32 = 4096;
/// Two folded halves.
const MOTE_VERTICES: u32 = 12;
/// Motes are invisible beyond this distance.
const MOTE_RANGE: f32 = 40.0;
/// How far below the surface the lake is filled with specks.
const PLANKTON_DEPTH: f32 = 6.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Volume {
    low: Vec4,
    high: Vec4,
}

/// Storage buffer that is rewritten every frame and grows when needed.
struct Stream {
    label: &'static str,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Stream {
    fn new(
        device: &wgpu::Device,
        label: &'static str,
        layout: &wgpu::BindGroupLayout,
        bytes: u64,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = bind(device, label, layout, 0, &[buffer.as_entire_binding()]);
        Self {
            label,
            buffer,
            group,
        }
    }

    fn write<T: Pod>(&mut self, gpu: &Gpu, layout: &wgpu::BindGroupLayout, data: &[T]) {
        let bytes = std::mem::size_of_val(data) as u64;
        if bytes > self.buffer.size() {
            *self = Self::new(&gpu.device, self.label, layout, bytes.next_power_of_two());
        }
        gpu.queue
            .write_buffer(&self.buffer, 0, bytemuck::cast_slice(data));
    }
}

struct Motes {
    volumes: Vec<Volume>,
    group: wgpu::BindGroup,
}

pub struct ParticlePass {
    effects: Effects,
    particles: Vec<GpuParticle>,
    strips: Vec<RibbonVertex>,
    stream_layout: wgpu::BindGroupLayout,
    particle_stream: Stream,
    strip_stream: Stream,
    particle_pipeline: wgpu::RenderPipeline,
    ribbon_pipeline: wgpu::RenderPipeline,
    mote_pipeline: wgpu::RenderPipeline,
    mote_layout: wgpu::BindGroupLayout,
    motes: Option<Motes>,
    drift_buffer: wgpu::Buffer,
    /// How far the wind has carried things since the start.
    drift: Vec3,
}

impl ParticlePass {
    pub fn new(
        gpu: &Gpu,
        builder: &FullscreenBuilder<'_>,
        lighting: &wgpu::BindGroupLayout,
    ) -> Self {
        let device = &gpu.device;
        let stream_layout = layout(device, "stream", &[(0, Slot::Storage)]);
        let mote_layout = layout(device, "motes", &[(0, Slot::Uniform), (1, Slot::Storage)]);
        let pipeline = |file, vertex, fragment, inputs| {
            builder.build_drawn(&Drawn {
                file,
                vertex,
                fragment,
                groups: [inputs, lighting],
                targets: &super::BLENDED,
                write_depth: false,
            })
        };
        Self {
            effects: Effects::new(),
            particles: Vec::new(),
            strips: Vec::new(),
            particle_stream: Stream::new(device, "particles", &stream_layout, 64 << 10),
            strip_stream: Stream::new(device, "ribbons", &stream_layout, 64 << 10),
            particle_pipeline: pipeline(
                "particles.wgsl",
                "vs_particle",
                "fs_particle",
                &stream_layout,
            ),
            ribbon_pipeline: pipeline("ribbon.wgsl", "vs_ribbon", "fs_ribbon", &stream_layout),
            mote_pipeline: pipeline("motes.wgsl", "vs_mote", "fs_mote", &mote_layout),
            stream_layout,
            mote_layout,
            motes: None,
            drift_buffer: uniform_buffer::<Vec4>(device, "mote drift"),
            drift: Vec3::ZERO,
        }
    }

    pub fn load(&mut self, gpu: &Gpu, scene: &StaticScene) {
        self.effects.load(&scene.waterfalls, &scene.water);
        let air = scene.ambient_motes.iter().map(|&(low, high)| Volume {
            low: low.extend(0.0),
            high: high.extend(0.0),
        });
        let lakes = scene.water.iter().map(|w| {
            let (low, high) = (w.center - w.half_extent, w.center + w.half_extent);
            Volume {
                low: Vec4::new(low.x, w.level - PLANKTON_DEPTH, low.y, 1.0),
                high: Vec4::new(high.x, w.level - 0.1, high.y, 0.0),
            }
        });
        let volumes: Vec<Volume> = air.chain(lakes).collect();
        self.motes = (!volumes.is_empty()).then(|| {
            let buffer = filled_buffer(gpu, "motes", wgpu::BufferUsages::STORAGE, &volumes);
            let resources = [
                self.drift_buffer.as_entire_binding(),
                buffer.as_entire_binding(),
            ];
            let group = bind(&gpu.device, "motes", &self.mote_layout, 0, &resources);
            Motes { volumes, group }
        });
    }

    /// Simulates and uploads.
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        frame: &SceneFrame,
        water: Option<&WaterBody>,
        settings: &GraphicsSettings,
    ) {
        self.effects
            .update(frame, water, settings, &mut self.particles);
        ribbons::build(
            &frame.ribbons,
            frame.camera.position,
            frame.time,
            &mut self.strips,
        );
        self.particle_stream
            .write(gpu, &self.stream_layout, &self.particles);
        self.strip_stream
            .write(gpu, &self.stream_layout, &self.strips);
        self.drift += frame.atmosphere.wind * frame.dt * frame.atmosphere.time_scale;
        gpu.queue.write_buffer(
            &self.drift_buffer,
            0,
            bytemuck::bytes_of(&self.drift.extend(0.0)),
        );
    }

    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        stats: &mut FrameStats,
        camera: &Camera,
        settings: &GraphicsSettings,
    ) {
        let mut draw =
            |pass: &mut wgpu::RenderPass<'_>, vertices: u32, instances: std::ops::Range<u32>| {
                stats.draw_calls += 1;
                stats.triangles += u64::from(vertices / 3 * instances.len() as u32);
                pass.draw(0..vertices, instances);
            };
        if let Some(motes) = &self.motes {
            let frustum = Frustum::from_view_proj(&camera.view_proj());
            pass.set_pipeline(&self.mote_pipeline);
            pass.set_bind_group(1, &motes.group, &[]);
            for (i, volume) in motes.volumes.iter().enumerate() {
                let (low, high) = (volume.low.truncate(), volume.high.truncate());
                let nearest = camera.position.clamp(low, high);
                let radius = (high - low).length() * 0.5;
                if nearest.distance(camera.position) < MOTE_RANGE
                    && frustum.intersects_sphere((low + high) * 0.5, radius)
                {
                    let first = i as u32 * MOTE_STRIDE;
                    let count = mote_count(high - low, volume.low.w > 0.5, settings.preset);
                    draw(pass, MOTE_VERTICES, first..first + count);
                }
            }
        }
        if !self.particles.is_empty() {
            pass.set_pipeline(&self.particle_pipeline);
            pass.set_bind_group(1, &self.particle_stream.group, &[]);
            draw(pass, 6, 0..self.particles.len() as u32);
        }
        if !self.strips.is_empty() {
            pass.set_pipeline(&self.ribbon_pipeline);
            pass.set_bind_group(1, &self.strip_stream.group, &[]);
            draw(pass, self.strips.len() as u32, 0..1);
        }
    }
}

fn mote_count(size: Vec3, wet: bool, preset: Preset) -> u32 {
    let share = match preset {
        Preset::Low => 0.35,
        Preset::Medium => 0.7,
        Preset::High | Preset::Custom => 1.0,
        Preset::Ultra => 1.4,
    };
    let per_cubic_metre = if wet { 0.7 } else { 0.22 };
    let count = (size.element_product() * per_cubic_metre).clamp(40.0, 2900.0) * share;
    (count as u32).min(MOTE_STRIDE)
}
