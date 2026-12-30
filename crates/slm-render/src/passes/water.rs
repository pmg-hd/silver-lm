//! Lakes: surface, ripple simulation, waterfalls and the view from below.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};
use slm_core::math::Rng;
use slm_core::scene::{FxKind, SceneFrame, StaticScene, WaterBody, Waterfall};
use slm_core::settings::Quality;

use super::{Drawn, FullscreenBuilder, Recorder, Slot, bind, layout, target, uniform_buffer, view};
use crate::FrameStats;
use crate::culling::Frustum;
use crate::frame::{Camera, contains};
use crate::gpu::Gpu;
use crate::targets::{HDR, Targets, VELOCITY};

const MAX_DROPS: usize = 32;
const MAX_FALLS: usize = 4;
/// Ripples advance in steps of this length whatever the frame rate is.
const STEP: f32 = 1.0 / 60.0;
const RIPPLE_SPEED: f32 = 1.7;
/// Vertices of one sheet of a waterfall; mirrors COLUMNS and ROWS in `waterfall.wgsl`.
const FALL_VERTICES: u32 = 8 * 24 * 6;
const FALL_LAYERS: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BodyParams {
    area: Vec4,
    params: Vec4,
    window: Vec4,
    falls: [Vec4; MAX_FALLS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RippleParams {
    window: Vec4,
    params: Vec4,
    drops: [Vec4; MAX_DROPS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuFall {
    top: Vec4,
    bottom: Vec4,
}

struct Lake {
    body: WaterBody,
    falls: Vec<Vec4>,
    params: wgpu::Buffer,
    /// One group per ripple image that may be current.
    groups: [wgpu::BindGroup; 2],
}

impl Lake {
    /// Square that contains the lake: corner and side.
    fn window(&self) -> (Vec2, f32) {
        let half = self.body.half_extent.max_element();
        (self.body.center - half, half * 2.0)
    }

    fn sphere(&self) -> (Vec3, f32) {
        let c = self.body.center;
        (
            Vec3::new(c.x, self.body.level, c.y),
            self.body.half_extent.length(),
        )
    }
}

struct Ripples {
    maps: [wgpu::TextureView; 2],
    /// `[image read][with drops, without]`
    groups: [[wgpu::BindGroup; 2]; 2],
    texels: u32,
}

pub struct WaterPass {
    surface: wgpu::RenderPipeline,
    surface_layout: wgpu::BindGroupLayout,
    underwater: wgpu::RenderPipeline,
    lens: wgpu::Buffer,
    lens_groups: [wgpu::BindGroup; 2],
    fall: wgpu::RenderPipeline,
    fall_layout: wgpu::BindGroupLayout,
    falls: Option<(wgpu::BindGroup, u32)>,
    ripple: wgpu::RenderPipeline,
    ripple_layout: wgpu::BindGroupLayout,
    ripple_params: [wgpu::Buffer; 2],
    ripples: Ripples,
    /// Ripple image written last.
    current: usize,
    lakes: Vec<Lake>,
    /// Lake the ripple window covers.
    active: Option<usize>,
    pending: f32,
    rng: Rng,
}

fn ripple_texels(quality: Quality) -> u32 {
    match quality {
        Quality::Low => 1,
        Quality::Medium => 256,
        Quality::High | Quality::Ultra => 512,
    }
}

/// Cells of the surface mesh, halved in number for every doubling of the distance.
fn grid(quality: Quality, body: &WaterBody, eye: Vec3) -> (u32, u32) {
    let cell = match quality {
        Quality::Low => 0.42,
        Quality::Medium => 0.34,
        Quality::High => 0.24,
        Quality::Ultra => 0.17,
    };
    let away = (Vec2::new(eye.x, eye.z) - body.center).abs() - body.half_extent;
    let doublings = (away.max_element() / 14.0).max(1.0).log2().floor().min(3.0);
    let cell = if body.half_extent.max_element() > 100.0 {
        // The distant river never needs a swimming pool's ripple density.
        3.0
    } else {
        cell * doublings.exp2()
    };
    let count = |half: f32| ((half * 2.0 / cell).ceil() as u32).clamp(2, 512);
    (count(body.half_extent.x), count(body.half_extent.y))
}

impl WaterPass {
    pub fn new(
        gpu: &Gpu,
        builder: &FullscreenBuilder<'_>,
        lighting: &wgpu::BindGroupLayout,
        targets: &Targets,
        quality: Quality,
    ) -> Self {
        let device = &gpu.device;
        let surface_layout = layout(
            device,
            "water",
            &[(0, Slot::Uniform), (1, Slot::Texture), (2, Slot::Texture)],
        );
        let fall_layout = layout(device, "waterfalls", &[(0, Slot::Storage)]);
        let ripple_layout = layout(device, "ripples", &[(0, Slot::Uniform), (1, Slot::Texture)]);
        let surface = builder.build_drawn(&Drawn {
            file: "water.wgsl",
            vertex: "vs_water",
            fragment: "fs_water",
            groups: [&surface_layout, lighting],
            targets: &[(HDR, None), (VELOCITY, None)],
            write_depth: true,
        });
        let fall = builder.build_drawn(&Drawn {
            file: "waterfall.wgsl",
            vertex: "vs_waterfall",
            fragment: "fs_waterfall",
            groups: [&fall_layout, lighting],
            targets: &super::BLENDED,
            write_depth: false,
        });
        let underwater = builder.build_lit(
            &builder.module("underwater.wgsl"),
            "fs_underwater",
            &surface_layout,
            lighting,
            HDR,
        );
        let ripple = builder.build(
            &builder.module("ripples.wgsl"),
            "fs_ripples",
            Some(&ripple_layout),
            HDR,
            None,
            None,
        );
        let ripple_params = [0, 1].map(|_| uniform_buffer::<RippleParams>(device, "ripples"));
        let ripples = ripple_images(
            device,
            &ripple_layout,
            &ripple_params,
            ripple_texels(quality),
        );
        let lens = uniform_buffer::<Vec4>(device, "lens");
        let lens_groups = surface_groups(device, &surface_layout, &lens, targets, &ripples);
        Self {
            surface,
            surface_layout,
            underwater,
            lens,
            lens_groups,
            fall,
            fall_layout,
            falls: None,
            ripple,
            ripple_layout,
            ripple_params,
            ripples,
            current: 0,
            lakes: Vec::new(),
            active: None,
            pending: 0.0,
            rng: Rng::new(11),
        }
    }

    pub fn load(&mut self, gpu: &Gpu, targets: &Targets, scene: &StaticScene) {
        let device = &gpu.device;
        self.lakes = scene
            .water
            .iter()
            .map(|body| {
                let falls = scene
                    .waterfalls
                    .iter()
                    .filter(|f| contains(body, f.bottom) && (f.bottom.y - body.level).abs() < 1.5)
                    .take(MAX_FALLS)
                    .map(|f| f.bottom.extend(f.width))
                    .collect();
                let params = uniform_buffer::<BodyParams>(device, "water");
                let groups = surface_groups(
                    device,
                    &self.surface_layout,
                    &params,
                    targets,
                    &self.ripples,
                );
                Lake {
                    body: *body,
                    falls,
                    params,
                    groups,
                }
            })
            .collect();
        self.active = None;
        self.falls = (!scene.waterfalls.is_empty()).then(|| {
            let data: Vec<GpuFall> = scene.waterfalls.iter().enumerate().map(gpu_fall).collect();
            let buffer =
                super::filled_buffer(gpu, "waterfalls", wgpu::BufferUsages::STORAGE, &data);
            let group = bind(
                device,
                "waterfalls",
                &self.fall_layout,
                0,
                &[buffer.as_entire_binding()],
            );
            (group, data.len() as u32)
        });
    }

    /// Call after the targets or the water quality changed.
    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets, quality: Quality) {
        let device = &gpu.device;
        let texels = ripple_texels(quality);
        if texels != self.ripples.texels {
            self.ripples = ripple_images(device, &self.ripple_layout, &self.ripple_params, texels);
            self.active = None;
        }
        self.lens_groups = surface_groups(
            device,
            &self.surface_layout,
            &self.lens,
            targets,
            &self.ripples,
        );
        for lake in &mut self.lakes {
            lake.groups = surface_groups(
                device,
                &self.surface_layout,
                &lake.params,
                targets,
                &self.ripples,
            );
        }
    }

    /// The lake whose light, ripples and inside matter this frame.
    pub fn nearest(&self, camera: Vec3) -> Option<&WaterBody> {
        self.nearest_index(camera).map(|i| &self.lakes[i].body)
    }

    fn nearest_index(&self, camera: Vec3) -> Option<usize> {
        let distance = |lake: &Lake| {
            // Distance to the water itself. A river's bounding sphere can
            // contain the entire level, including a smaller lake above it.
            let b = &lake.body;
            let delta = (Vec2::new(camera.x, camera.z) - b.center).abs() - b.half_extent;
            delta.max(Vec2::ZERO).length_squared() + (camera.y - b.level).powi(2)
        };
        (0..self.lakes.len())
            .min_by(|&a, &b| distance(&self.lakes[a]).total_cmp(&distance(&self.lakes[b])))
    }

    /// Advances the ripples of the nearest lake.
    pub fn simulate(
        &mut self,
        gpu: &Gpu,
        rec: &mut Recorder<'_>,
        scene: &SceneFrame,
        camera: &Camera,
        quality: Quality,
    ) {
        let nearest = self.nearest_index(camera.position).filter(|&i| {
            let (center, radius) = self.lakes[i].sphere();
            quality > Quality::Low && center.distance(camera.position) < radius + 45.0
        });
        let restart = nearest != self.active;
        self.active = nearest;
        let Some(index) = nearest else {
            return;
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        if restart {
            for map in &self.ripples.maps {
                rec.clear("ripples", map);
            }
        }
        self.pending = (self.pending + scene.dt).min(STEP * 3.0);
        let steps = (self.pending / STEP) as u32;
        if steps == 0 {
            return;
        }
        self.pending -= steps as f32 * STEP;

        let lake = &self.lakes[index];
        let (corner, side) = lake.window();
        let texel = side / self.ripples.texels as f32;
        let mut drops = drops_of(lake, scene, steps as f32 * STEP);
        for fall in &lake.falls {
            let spread = Vec2::new(self.rng.range(-0.5, 0.5), self.rng.range(-0.25, 0.25)) * fall.w;
            drops.push(Vec4::new(
                fall.x + spread.x,
                fall.z + spread.y,
                self.rng.range(0.18, 0.4),
                self.rng.range(0.01, 0.05),
            ));
        }
        drops.truncate(MAX_DROPS);
        let courant = RIPPLE_SPEED * STEP / texel;
        for (buffer, count) in self.ripple_params.iter().zip([drops.len(), 0]) {
            let mut data = RippleParams {
                window: Vec4::new(corner.x, corner.y, side, count as f32),
                params: Vec4::new((courant * courant).min(0.35), 0.988, 0.0, 0.0),
                drops: [Vec4::ZERO; MAX_DROPS],
            };
            data.drops[..drops.len()].copy_from_slice(&drops);
            gpu.queue.write_buffer(buffer, 0, bytemuck::bytes_of(&data));
        }
        for step in 0..steps {
            let source = self.current;
            let kind = usize::from(step > 0);
            let inputs = Some(&self.ripples.groups[source][kind]);
            rec.fullscreen(
                "ripples",
                &self.ripple,
                inputs,
                &self.ripples.maps[1 - source],
                clear,
            );
            self.current = 1 - source;
        }
    }

    /// Whether any surface is in view, in which case the caller must copy the opaque scene.
    pub fn is_visible(&self, camera: &Camera) -> bool {
        let frustum = Frustum::from_view_proj(&camera.view_proj());
        self.lakes.iter().any(|lake| {
            let (center, radius) = lake.sphere();
            frustum.intersects_sphere(center, radius)
        })
    }

    /// Whether part of the picture may be under the surface.
    pub fn is_diving(&self, camera: &Camera) -> bool {
        self.nearest(camera.position)
            .is_some_and(|b| contains(b, camera.position) && camera.position.y < b.level + 0.35)
    }

    /// `lighting` must hold the copy of the depth buffer, because this pass writes the original.
    pub fn record_surface(
        &self,
        gpu: &Gpu,
        rec: &mut Recorder<'_>,
        targets: &Targets,
        lighting: &wgpu::BindGroup,
        camera: &Camera,
        quality: Quality,
    ) {
        let mut pass = rec.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water"),
            color_attachments: &[
                Some(super::color_attachment(&targets.color, wgpu::LoadOp::Load)),
                Some(super::color_attachment(
                    &targets.velocity,
                    wgpu::LoadOp::Load,
                )),
            ],
            depth_stencil_attachment: Some(super::depth_attachment(targets, true)),
            ..Default::default()
        });
        pass.set_pipeline(&self.surface);
        pass.set_bind_group(0, rec.frame, &[]);
        pass.set_bind_group(3, lighting, &[]);
        for (i, lake) in self.lakes.iter().enumerate() {
            let b = &lake.body;
            let (columns, rows) = grid(quality, b, camera.position);
            let (corner, side) = lake.window();
            let mut falls = [Vec4::ZERO; MAX_FALLS];
            falls[..lake.falls.len()].copy_from_slice(&lake.falls);
            let data = BodyParams {
                area: Vec4::new(b.center.x, b.center.y, b.half_extent.x, b.half_extent.y),
                params: Vec4::new(
                    b.level,
                    columns as f32,
                    rows as f32,
                    if self.active == Some(i) { 1.0 } else { 0.0 },
                ),
                window: Vec4::new(corner.x, corner.y, 1.0 / side, lake.falls.len() as f32),
                falls,
            };
            gpu.queue
                .write_buffer(&lake.params, 0, bytemuck::bytes_of(&data));
            pass.set_bind_group(1, &lake.groups[self.current], &[]);
            pass.draw(0..columns * rows * 6, 0..1);
            rec.stats.draw_calls += 1;
            rec.stats.triangles += u64::from(columns * rows * 2);
        }
    }

    pub fn draw_falls(&self, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        let Some((group, count)) = &self.falls else {
            return;
        };
        pass.set_pipeline(&self.fall);
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..FALL_VERTICES, 0..count * FALL_LAYERS);
        stats.draw_calls += 1;
        stats.triangles += u64::from(FALL_VERTICES / 3 * count * FALL_LAYERS);
    }

    /// Replaces the picture with its look through the water. `targets.scene_color` holds a copy.
    pub fn record_underwater(
        &self,
        gpu: &Gpu,
        rec: &mut Recorder<'_>,
        targets: &Targets,
        lighting: &wgpu::BindGroup,
    ) {
        let window = self.active.map_or(Vec4::ZERO, |i| {
            let (corner, side) = self.lakes[i].window();
            Vec4::new(corner.x, corner.y, 1.0 / side, 0.0)
        });
        gpu.queue
            .write_buffer(&self.lens, 0, bytemuck::bytes_of(&window));
        let mut pass = rec.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("underwater"),
            color_attachments: &[Some(super::color_attachment(
                &targets.color,
                wgpu::LoadOp::Load,
            ))],
            ..Default::default()
        });
        pass.set_pipeline(&self.underwater);
        pass.set_bind_group(0, rec.frame, &[]);
        pass.set_bind_group(1, &self.lens_groups[self.current], &[]);
        pass.set_bind_group(3, lighting, &[]);
        pass.draw(0..3, 0..1);
        rec.stats.draw_calls += 1;
        rec.stats.triangles += 1;
    }
}

/// What disturbs the surface during `dt` seconds: `(x, z, radius, depth of the dent)`.
fn drops_of(lake: &Lake, scene: &SceneFrame, dt: f32) -> Vec<Vec4> {
    let level = lake.body.level;
    let mut drops = Vec::new();
    for d in &scene.displacers {
        let height = d.radius / 0.3;
        let crosses = d.position.y < level + 0.05 && d.position.y + height > level - 0.1;
        if !crosses || !contains(&lake.body, d.position) {
            continue;
        }
        // When swimming, only the shoulders break the surface. Keep entry
        // splashes strong and leave the distinct pulses to the hand strokes.
        let exposed = (1.0 - (level - d.position.y) / height).clamp(0.0, 1.0);
        let speed = d.velocity.with_y(0.0).length() * (0.22 + 0.78 * exposed)
            + d.velocity.y.abs() * 1.6;
        let front = d.position + d.velocity.with_y(0.0).normalize_or_zero() * d.radius * 0.6;
        let idle = 0.10 * (scene.time * 2.7).sin();
        let strength = (speed * 0.55 + idle).clamp(-0.1, 3.0) * dt;
        drops.push(Vec4::new(front.x, front.z, d.radius * 0.75, strength));
    }
    for b in &scene.bursts {
        let dent = match b.kind {
            FxKind::WaterSplash => 0.16,
            FxKind::WaterRing => 0.07,
            FxKind::Bubbles => 0.012,
            _ => continue,
        };
        if contains(&lake.body, b.position) && (b.position.y - level).abs() < 1.2 {
            let radius = 0.28 + 0.22 * b.scale;
            drops.push(Vec4::new(
                b.position.x,
                b.position.z,
                radius,
                dent * b.scale.min(1.8),
            ));
        }
    }
    drops
}

fn gpu_fall((i, f): (usize, &Waterfall)) -> GpuFall {
    GpuFall {
        top: f.top.extend(f.width),
        bottom: f.bottom.extend((i as f32 * 0.618).fract()),
    }
}

fn ripple_images(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    params: &[wgpu::Buffer; 2],
    texels: u32,
) -> Ripples {
    let maps = [0, 1].map(|_| target(device, "ripples", (texels, texels), HDR));
    let groups = [0, 1].map(|source: usize| {
        [0, 1].map(|kind: usize| {
            let resources = [params[kind].as_entire_binding(), view(&maps[source])];
            bind(device, "ripples", layout, 0, &resources)
        })
    });
    Ripples {
        maps,
        groups,
        texels,
    }
}

fn surface_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    params: &wgpu::Buffer,
    targets: &Targets,
    ripples: &Ripples,
) -> [wgpu::BindGroup; 2] {
    [0, 1].map(|map: usize| {
        let resources = [
            params.as_entire_binding(),
            view(&targets.scene_color),
            view(&ripples.maps[map]),
        ];
        bind(device, "water", layout, 0, &resources)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use slm_core::scene::{Displacer, FxBurst};

    #[test]
    fn only_what_touches_the_surface_makes_ripples() {
        let body = WaterBody {
            center: Vec2::ZERO,
            half_extent: Vec2::splat(10.0),
            level: 2.0,
        };
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(gpu) = Gpu::new(&instance, None) else {
            return;
        };
        let layout = layout(&gpu.device, "test", &[(0, Slot::Uniform)]);
        let params = uniform_buffer::<BodyParams>(&gpu.device, "test");
        let groups = [0, 1].map(|_| {
            bind(
                &gpu.device,
                "test",
                &layout,
                0,
                &[params.as_entire_binding()],
            )
        });
        let lake = Lake {
            body,
            falls: vec![],
            params,
            groups,
        };
        let walker = |x: f32, y: f32| Displacer {
            position: Vec3::new(x, y, 0.0),
            radius: 0.54,
            velocity: Vec3::X * 4.0,
        };
        let mut scene = SceneFrame {
            displacers: vec![
                walker(0.0, 1.0),
                walker(1.0, 2.5),
                walker(2.0, -3.0),
                walker(30.0, 1.0),
            ],
            ..Default::default()
        };
        let drops = drops_of(&lake, &scene, STEP);
        assert_eq!(drops.len(), 1);
        assert!(drops[0].w > 0.0 && drops[0].w < 0.1);
        scene.displacers = vec![walker(0.0, 2.0 - 1.42)];
        let swimming = drops_of(&lake, &scene, STEP);
        assert!(swimming[0].w > 0.0 && swimming[0].w < drops[0].w);
        scene.displacers.clear();
        let splash = |kind| FxBurst {
            kind,
            position: Vec3::Y * 2.0,
            direction: Vec3::Y,
            scale: 1.0,
        };
        scene.bursts = vec![splash(FxKind::WaterSplash), splash(FxKind::StoneChips)];
        assert_eq!(drops_of(&lake, &scene, STEP).len(), 1);
    }
}
