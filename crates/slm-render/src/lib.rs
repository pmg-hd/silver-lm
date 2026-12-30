//! wgpu renderer: stylised anime characters, PBR metals, water, grass and post-processing.
//!
//! # Frame
//!
//! ```text
//! shadows ─▶ grass culling ─▶ depth + velocity + normals ─▶ GTAO ─▶ opaque ─▶ sky ─▶ water
//!        ─▶ holograms ─▶ waterfalls, motes, particles, ribbons ─▶ underwater ─▶ TAA
//!        ─▶ depth of field ─▶ bloom ─▶ light shafts ─▶ composite ─▶ backdrop ─▶ overlay ─▶ present
//! ```
//!
//! [`Renderer::render`] records the passes in that order; every pass lives in its own file under
//! `passes/` and every shader under `shaders/`. The image is linear HDR until the composite.
//!
//! # Conventions
//!
//! * Bind group 0 is the frame (`frame.wgsl`), 1 the material or the inputs of a full-screen
//!   pass, 2 the instances, 3 the lighting inputs (`lighting.wgsl`) or the shadow view.
//! * Depth is reversed with an infinite far plane: 1 at the near plane, 0 at infinity.
//! * Visible surfaces are decided once in the depth pass; shading runs with an *equal* depth
//!   test, so vertex shaders of both passes must compute positions identically (`place()`).

mod culling;
mod effects;
mod frame;
mod geometry;
mod gpu;
mod lighting;
mod lod;
mod material;
mod noise;
mod passes;
mod ribbons;
mod scene;
mod shader;
mod shadow_fit;
mod surfaces;
mod targets;
mod texture;

use std::time::Instant;

use anyhow::{Context, Result, ensure};
use glam::Vec3;
use slm_core::mesh::{ModelData, SkinnedModelData};
use slm_core::scene::{ModelId, PointLight, SceneFrame, StaticScene};
use slm_core::settings::{AntiAliasing, GraphicsSettings, Preset};

use crate::frame::{Camera, FrameInputs, FrameUniforms, History};
use crate::geometry::Geometry;
use crate::gpu::Gpu;
use crate::lighting::Lighting;
use crate::material::Materials;
use crate::passes::composite::{CompositeInputs, CompositeParams, CompositePass};
use crate::passes::mesh::{MeshLayouts, MeshPass, MeshPipelines};
use crate::passes::{FullscreenBuilder, Recorder, Slot, bind, layout, uniform_buffer, view};
use crate::passes::{
    backdrop, bloom, dof, environment, god_rays, grass, gtao, particles, present, sky, taa, water,
};
use crate::scene::Scene;
use crate::surfaces::SurfaceArrays;
use crate::targets::{OUTPUT, Targets};
use crate::texture::{Content, upload};

/// Everything an overlay (the UI) needs to draw on top of the finished picture.
pub struct OverlayPass<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    /// Final image, already tone mapped; load it, do not clear it.
    pub target: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    /// Strongly blurred copy of the final image for frosted glass panels.
    pub backdrop: &'a wgpu::TextureView,
    /// Output size in physical pixels.
    pub size: (u32, u32),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    /// A swap-chain image was submitted for presentation. False for headless or skipped frames.
    pub presented: bool,
    pub draw_calls: u32,
    pub triangles: u64,
    /// Part of `triangles` spent on sun shadows.
    pub shadow_triangles: u64,
    /// Time spent culling and recording the frame. Waiting for the display is not included, nor is
    /// the submission, which software drivers use to run the previous frame.
    pub cpu_ms: f32,
}

/// Used until a level provides its own sun.
const DEFAULT_SUN: Vec3 = Vec3::new(0.52, 0.62, -0.42);

struct Window {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    present: present::PresentPass,
}

/// Every pass that runs on the whole screen.
struct ScreenPasses {
    sky: sky::SkyPass,
    environment: environment::EnvironmentPass,
    gtao: gtao::GtaoPass,
    taa: taa::TaaPass,
    dof: dof::DofPass,
    bloom: bloom::BloomPass,
    god_rays: god_rays::GodRaysPass,
    composite: CompositePass,
    backdrop: backdrop::BackdropPass,
}

pub struct Renderer {
    gpu: Gpu,
    window: Option<Window>,
    settings: GraphicsSettings,
    /// Requested output size; zero while the window is minimised.
    size: (u32, u32),
    targets: Targets,
    frame_layout: wgpu::BindGroupLayout,
    frame_buffer: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    geometry: Geometry,
    materials: Materials,
    scene: Scene,
    meshes: MeshPipelines,
    lighting: Lighting,
    screen: ScreenPasses,
    grass: grass::GrassPass,
    water: water::WaterPass,
    particles: particles::ParticlePass,
    static_lights: Vec<PointLight>,
    sun_direction: Vec3,
    history: Option<History>,
    frame_index: u32,
    stats: FrameStats,
}

impl Renderer {
    /// Renders to a window surface created by the caller from `instance`.
    pub fn windowed(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        size: (u32, u32),
        settings: &GraphicsSettings,
    ) -> Result<Self> {
        let gpu = Gpu::new(instance, Some(&surface))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| targets::is_srgb(*f))
            .or_else(|| caps.formats.first().copied())
            .context("the window surface offers no pixel format")?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.0.max(1),
            height: size.1.max(1),
            present_mode: present_mode(settings.vsync),
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        let mut renderer = Self::build(gpu, size, settings)?;
        surface.configure(&renderer.gpu.device, &config);
        let builder = FullscreenBuilder {
            gpu: &renderer.gpu,
            frame_layout: &renderer.frame_layout,
        };
        let present = present::PresentPass::new(&renderer.gpu, &builder, format, &renderer.targets);
        renderer.window = Some(Window {
            surface,
            config,
            present,
        });
        Ok(renderer)
    }

    /// Renders to an offscreen target; read it back with [`Renderer::capture`].
    pub fn headless(size: (u32, u32), settings: &GraphicsSettings) -> Result<Self> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        Self::build(Gpu::new(&instance, None)?, size, settings)
    }

    fn build(gpu: Gpu, size: (u32, u32), settings: &GraphicsSettings) -> Result<Self> {
        let device = &gpu.device;
        let frame_layout = layout(
            device,
            "frame",
            &[
                (0, Slot::Uniform),
                (1, Slot::Sampler),
                (2, Slot::Sampler),
                (3, Slot::Sampler),
                (4, Slot::PointSampler),
                (5, Slot::Texture),
                (6, Slot::Texture),
            ],
        );
        let frame_buffer = uniform_buffer::<FrameUniforms>(device, "frame");
        let noise = upload(
            device,
            &gpu.queue,
            "noise",
            Content::Data,
            noise::tileable(512),
        );
        let waves = upload(
            device,
            &gpu.queue,
            "waves",
            Content::Data,
            noise::water(256),
        );
        let sampler = |mode, filter, anisotropy_clamp| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                address_mode_w: mode,
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: match filter {
                    wgpu::FilterMode::Linear => wgpu::MipmapFilterMode::Linear,
                    wgpu::FilterMode::Nearest => wgpu::MipmapFilterMode::Nearest,
                },
                anisotropy_clamp,
                ..Default::default()
            })
        };
        use wgpu::AddressMode::{ClampToEdge, Repeat};
        use wgpu::FilterMode::{Linear, Nearest};
        let anisotropy = if settings.preset == Preset::Low { 4 } else { 8 };
        let samplers = [
            sampler(Repeat, Linear, anisotropy),
            sampler(ClampToEdge, Linear, 1),
            sampler(Repeat, Linear, 1),
            sampler(ClampToEdge, Nearest, 1),
        ];
        let mut resources = vec![frame_buffer.as_entire_binding()];
        resources.extend(samplers.iter().map(wgpu::BindingResource::Sampler));
        resources.push(view(&noise));
        resources.push(view(&waves));
        let frame_group = bind(device, "frame", &frame_layout, 0, &resources);

        let output_size = (size.0.max(1), size.1.max(1));
        let targets = Targets::new(device, output_size, settings);
        let builder = FullscreenBuilder {
            gpu: &gpu,
            frame_layout: &frame_layout,
        };
        let screen = ScreenPasses::new(&gpu, &builder, &targets);
        let texture_limit = if settings.preset == Preset::Low {
            512
        } else {
            1024
        };
        let surfaces = SurfaceArrays::load(device, &gpu.queue, texture_limit);
        let lighting = Lighting::new(
            &gpu,
            surfaces,
            settings.shadows,
            &screen.environment.cube,
            screen.gtao.result(),
            &targets,
        );
        let materials = Materials::new(&gpu);
        let scene = Scene::new(&gpu);
        let meshes = MeshPipelines::new(
            &gpu,
            &MeshLayouts {
                frame: &frame_layout,
                material: &materials.layout,
                instances: &scene.layout,
                shadow_view: &lighting.shadow_view_layout,
                lighting: &lighting.layout,
            },
        );
        let grass = grass::GrassPass::new(&gpu, &builder, &lighting.layout);
        let water =
            water::WaterPass::new(&gpu, &builder, &lighting.layout, &targets, settings.water);
        let particles = particles::ParticlePass::new(&gpu, &builder, &lighting.layout);
        Ok(Self {
            grass,
            water,
            particles,
            geometry: Geometry::new(&gpu.device),
            window: None,
            settings: *settings,
            size,
            targets,
            frame_layout,
            frame_buffer,
            frame_group,
            materials,
            scene,
            meshes,
            lighting,
            screen,
            static_lights: Vec::new(),
            sun_direction: DEFAULT_SUN.normalize(),
            history: None,
            frame_index: 0,
            stats: FrameStats::default(),
            gpu,
        })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.gpu.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.gpu.queue
    }

    /// Format of [`OverlayPass::target`]. The same with and without a window.
    pub fn output_format(&self) -> wgpu::TextureFormat {
        OUTPUT
    }

    pub fn adapter_name(&self) -> String {
        format!("{} ({:?})", self.gpu.info.name, self.gpu.info.backend)
    }

    /// Uploads a level: geometry, placements, lights and the direction of the sun.
    pub fn load_static(&mut self, scene: &StaticScene) -> Result<()> {
        ensure!(
            scene.sun_direction.is_finite(),
            "the sun direction of the level is not finite"
        );
        let first_part = self.scene.parts.len();
        self.scene
            .load_static(&self.gpu, &mut self.geometry, &mut self.materials, scene);
        self.scene.upload_static(&self.gpu);
        self.meshes.prepare(&self.gpu, &self.scene, first_part);
        self.grass.load(&self.gpu, &scene.grass);
        self.water.load(&self.gpu, &self.targets, scene);
        self.particles.load(&self.gpu, scene);
        self.static_lights.clone_from(&scene.lights);
        self.sun_direction = scene.sun_direction.normalize_or(DEFAULT_SUN.normalize());
        self.history = None;
        self.gpu.save_pipeline_cache();
        Ok(())
    }

    pub fn add_model(&mut self, model: &ModelData) -> ModelId {
        let first_part = self.scene.parts.len();
        let id = self
            .scene
            .add_model(&self.gpu, &mut self.geometry, &mut self.materials, model);
        self.meshes.prepare(&self.gpu, &self.scene, first_part);
        id
    }

    pub fn add_skinned_model(&mut self, model: &SkinnedModelData) -> ModelId {
        let first_part = self.scene.parts.len();
        let id =
            self.scene
                .add_skinned_model(&self.gpu, &mut self.geometry, &mut self.materials, model);
        self.meshes.prepare(&self.gpu, &self.scene, first_part);
        id
    }

    /// Changes the output size in physical pixels. `(0, 0)` pauses rendering (minimised window).
    pub fn resize(&mut self, size: (u32, u32)) {
        if size == self.size {
            return;
        }
        self.size = size;
        if size.0 == 0 || size.1 == 0 {
            return;
        }
        if let Some(window) = &mut self.window {
            (window.config.width, window.config.height) = size;
            window.surface.configure(&self.gpu.device, &window.config);
        }
        self.rebuild_targets();
    }

    pub fn apply_settings(&mut self, settings: &GraphicsSettings) {
        let old = std::mem::replace(&mut self.settings, *settings);
        if old.vsync != settings.vsync
            && let Some(window) = &mut self.window
        {
            window.config.present_mode = present_mode(settings.vsync);
            window.surface.configure(&self.gpu.device, &window.config);
        }
        if old.shadows != settings.shadows {
            self.lighting
                .set_shadow_quality(&self.gpu, settings.shadows);
            self.bind_lighting();
        }
        let traced = targets::traces_scene(&old) != targets::traces_scene(settings);
        if old.render_scale != settings.render_scale
            || old.anti_aliasing != settings.anti_aliasing
            || traced
        {
            self.rebuild_targets();
        } else if old.water != settings.water {
            self.water.resize(&self.gpu, &self.targets, settings.water);
        }
    }

    fn rebuild_targets(&mut self) {
        let size = (self.size.0.max(1), self.size.1.max(1));
        self.targets = Targets::new(&self.gpu.device, size, &self.settings);
        self.screen.resize(&self.gpu, &self.targets);
        self.water
            .resize(&self.gpu, &self.targets, self.settings.water);
        self.bind_lighting();
        if let Some(window) = &mut self.window {
            window.present.resize(&self.gpu, &self.targets);
        }
        self.history = None;
    }

    fn bind_lighting(&mut self) {
        self.lighting.bind(
            &self.gpu,
            &self.screen.environment.cube,
            self.screen.gtao.result(),
            &self.targets,
        );
    }

    /// Draws one frame, calls `overlay` for the UI and presents.
    pub fn render(
        &mut self,
        frame: &SceneFrame,
        overlay: &mut dyn FnMut(&mut OverlayPass<'_>),
    ) -> Result<()> {
        if self.size.0 == 0 || self.size.1 == 0 {
            self.stats = FrameStats::default();
            return Ok(());
        }
        let started = Instant::now();
        let mut stats = FrameStats::default();
        let gpu = &self.gpu;
        let settings = self.settings;
        let targets = &self.targets;
        let aspect = targets.output_size.0 as f32 / targets.output_size.1 as f32;
        let camera = Camera::new(&frame.camera, aspect);
        let cut = self.history.as_ref().is_none_or(|h| h.is_cut(&camera));
        let history = self.history.as_ref().filter(|_| !cut);

        self.lighting
            .fit(&camera, self.sun_direction, self.frame_index, cut);
        let (uniforms, now) = frame::build(&FrameInputs {
            scene: frame,
            camera: &camera,
            history,
            settings: &settings,
            cascades: self.lighting.cascades(),
            static_lights: &self.static_lights,
            sun_direction: self.sun_direction,
            render_size: targets.render_size,
            output_size: targets.output_size,
            frame_index: self.frame_index,
            water: self.water.nearest(camera.position),
        });
        gpu.queue
            .write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&uniforms));
        self.scene.update(gpu, frame);
        let pixels = uniforms.projection.w;
        self.scene.cull(
            gpu,
            &camera,
            pixels,
            detail_error(settings.preset),
            &self.lighting.casters(),
            settings.outlines,
        );
        self.meshes.prepare_frame(gpu, &self.scene);

        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut rec = Recorder {
            encoder: &mut encoder,
            frame: &self.frame_group,
            stats: &mut stats,
        };
        let world = World {
            scene: &self.scene,
            geometry: &self.geometry,
            materials: &self.materials,
            meshes: &self.meshes,
        };
        let screen = &mut self.screen;

        // --- Geometry ---
        screen.environment.record(
            &mut rec,
            settings.reflections,
            self.frame_index,
            frame.atmosphere.fracture,
        );
        self.lighting.record_shadows(gpu, &mut rec, &world);
        rec.stats.shadow_triangles = rec.stats.triangles;
        self.grass.prepare(gpu, &mut rec, frame, &camera, &settings);
        let grass = Some(&self.grass);
        world.record_depth(&mut rec, targets, &self.scene.lists.depth, grass);
        if settings.ambient_occlusion {
            screen.gtao.record(&mut rec);
        }
        world.record_color(
            &mut rec,
            targets,
            self.lighting.group(),
            &self.scene.lists.opaque,
            grass,
        );
        screen.sky.record(&mut rec, targets);

        // --- Water ---
        if self.water.is_visible(&camera) {
            self.water
                .simulate(gpu, &mut rec, frame, &camera, settings.water);
            rec.copy(&targets.color, &targets.scene_color);
            rec.copy(&targets.depth, &targets.scene_depth);
            let lighting = self.lighting.late_group();
            self.water
                .record_surface(gpu, &mut rec, targets, lighting, &camera, settings.water);
        }

        // --- Translucency ---
        if !self.scene.lists.ghosts.is_empty() {
            // Depth first, so a hologram shows its nearest surface instead of its insides.
            world.record_depth(&mut rec, targets, &self.scene.lists.ghosts, None);
            world.record_color(
                &mut rec,
                targets,
                self.lighting.group(),
                &self.scene.lists.ghosts,
                None,
            );
        }
        self.particles
            .prepare(gpu, frame, self.water.nearest(camera.position), &settings);
        {
            let lighting = self.lighting.group();
            let mut pass = passes::begin_blended(rec.encoder, targets, rec.frame, lighting);
            self.water.draw_falls(&mut pass, rec.stats);
            self.particles
                .draw(&mut pass, rec.stats, &camera, &settings);
        }
        if self.water.is_diving(&camera) {
            // The surface is part of the picture now, so its depth is needed.
            rec.copy(&targets.color, &targets.scene_color);
            self.water
                .record_underwater(gpu, &mut rec, targets, self.lighting.group());
        }
        if targets::traces_scene(&settings) {
            rec.copy(&targets.color, &targets.previous);
        }

        // --- Post-processing ---
        let temporal = settings.anti_aliasing == AntiAliasing::Taa;
        let source = if temporal {
            screen.taa.record(gpu, &mut rec, cut)
        } else {
            0
        };
        let mut params = CompositeParams {
            bloom: 0.0,
            rays: 0.0,
            focus: -1.0,
            blur: 0.0,
            _pad: [0.0; 3],
            sharpen: if temporal { 0.34 } else { 0.0 },
        };
        if let Some(focus) = frame.camera.focus {
            screen.dof.record(gpu, &mut rec, source, focus);
            params.focus = focus.distance;
            params.blur = focus.blur;
        }
        if settings.bloom {
            screen.bloom.record(&mut rec, source);
            params.bloom = 0.55;
        }
        if settings.god_rays {
            let strength =
                screen
                    .god_rays
                    .record(gpu, &mut rec, source, &camera, self.sun_direction);
            params.rays = strength * 0.55;
        }
        screen.composite.record(
            gpu,
            &mut rec,
            targets,
            source,
            &params,
            settings.anti_aliasing,
        );
        screen.backdrop.record(&mut rec);

        overlay(&mut OverlayPass {
            device: &gpu.device,
            queue: &gpu.queue,
            encoder: rec.encoder,
            target: &targets.output_view,
            format: OUTPUT,
            backdrop: screen.backdrop.result(),
            size: targets.output_size,
        });

        // The surface is acquired as late as possible: waiting for the display is not CPU work.
        let recorded = started.elapsed();
        let surface = self.window.as_mut().and_then(|w| w.acquire(gpu));
        let finishing = Instant::now();
        if let (Some(window), Some(texture)) = (&self.window, &surface) {
            let surface_view = texture.texture.create_view(&Default::default());
            window.present.record(&mut rec, &surface_view);
        }
        let commands = encoder.finish();
        stats.cpu_ms = (recorded + finishing.elapsed()).as_secs_f32() * 1000.0;
        gpu.queue.submit([commands]);
        if let Some(texture) = surface {
            gpu.queue.present(texture);
            stats.presented = true;
        }
        self.stats = stats;
        self.history = Some(now);
        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(())
    }

    /// Reads back the last finished picture, interface included. Works with a window too.
    pub fn capture(&mut self) -> Result<image::RgbaImage> {
        let (width, height) = self.targets.output_size;
        let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture"),
            size: stride as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.targets.output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            self.targets.output.size(),
        );
        self.gpu.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // The receiver only disappears when `capture` already failed.
            let _ = sender.send(result);
        });
        self.gpu.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        })?;
        receiver.recv()??;
        let data = buffer.get_mapped_range(..)?;
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for row in data.chunks_exact(stride as usize) {
            pixels.extend_from_slice(&row[..(width * 4) as usize]);
        }
        image::RgbaImage::from_raw(width, height, pixels)
            .context("captured image has the wrong size")
    }

    pub fn stats(&self) -> FrameStats {
        self.stats
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.gpu.save_pipeline_cache();
    }
}

/// Error in pixels that switching to a coarser mesh may cause.
fn detail_error(preset: Preset) -> f32 {
    match preset {
        Preset::Low => 2.4,
        Preset::Medium => 1.8,
        Preset::High | Preset::Custom => 1.3,
        Preset::Ultra => 0.9,
    }
}

fn present_mode(vsync: bool) -> wgpu::PresentMode {
    if vsync {
        wgpu::PresentMode::AutoVsync
    } else {
        wgpu::PresentMode::AutoNoVsync
    }
}

impl Window {
    /// Next image of the swap chain; `None` skips presenting this frame.
    fn acquire(&mut self, gpu: &Gpu) -> Option<wgpu::SurfaceTexture> {
        use wgpu::CurrentSurfaceTexture as Current;
        for _ in 0..2 {
            match self.surface.get_current_texture() {
                Current::Success(texture) | Current::Suboptimal(texture) => return Some(texture),
                Current::Outdated | Current::Lost => {
                    self.surface.configure(&gpu.device, &self.config);
                }
                Current::Timeout | Current::Occluded => return None,
                Current::Validation => {
                    log::error!("the window surface rejected the frame");
                    return None;
                }
            }
        }
        None
    }
}

impl ScreenPasses {
    fn new(gpu: &Gpu, builder: &FullscreenBuilder<'_>, targets: &Targets) -> Self {
        let taa = taa::TaaPass::new(gpu, builder, targets);
        let sources = post_sources(targets, &taa);
        let size = targets.post_size();
        let dof = dof::DofPass::new(gpu, builder, size, &targets.depth, &sources);
        let bloom = bloom::BloomPass::new(gpu, builder, size, &sources);
        let god_rays = god_rays::GodRaysPass::new(gpu, builder, size, &targets.depth, &sources);
        let inputs = CompositeInputs {
            sources: &sources,
            bloom: bloom.result(),
            rays: god_rays.result(),
            dof: dof.result(),
        };
        let composite = CompositePass::new(gpu, builder, targets, &inputs);
        Self {
            sky: sky::SkyPass::new(builder),
            environment: environment::EnvironmentPass::new(gpu, builder),
            gtao: gtao::GtaoPass::new(gpu, builder, targets),
            backdrop: backdrop::BackdropPass::new(gpu, builder, targets),
            composite,
            dof,
            bloom,
            god_rays,
            taa,
        }
    }

    fn resize(&mut self, gpu: &Gpu, targets: &Targets) {
        self.gtao.resize(gpu, targets);
        self.backdrop.resize(gpu, targets);
        self.taa.resize(gpu, targets);
        let sources = post_sources(targets, &self.taa);
        let size = targets.post_size();
        self.dof.resize(gpu, size, &targets.depth, &sources);
        self.bloom.resize(gpu, size, &sources);
        self.god_rays.resize(gpu, size, &targets.depth, &sources);
        let inputs = CompositeInputs {
            sources: &sources,
            bloom: self.bloom.result(),
            rays: self.god_rays.result(),
            dof: self.dof.result(),
        };
        self.composite.resize(gpu, targets, &inputs);
    }
}

/// Images post-processing may read: the two TAA histories, or the raw scene without TAA.
fn post_sources<'a>(targets: &'a Targets, taa: &'a taa::TaaPass) -> Vec<&'a wgpu::TextureView> {
    if targets.ldr.is_some() {
        vec![&targets.color]
    } else {
        taa.images().iter().collect()
    }
}

/// Read-only bundle handed to the passes that draw models.
pub(crate) struct World<'a> {
    pub scene: &'a Scene,
    pub geometry: &'a Geometry,
    pub materials: &'a Materials,
    pub meshes: &'a MeshPipelines,
}

impl World<'_> {
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        kind: MeshPass,
        draws: &[scene::Draw],
        stats: &mut FrameStats,
    ) {
        self.meshes.draw(pass, kind, draws, self, stats);
    }

    /// The first pass of the frame clears its targets and brings the `grass`.
    fn record_depth(
        &self,
        rec: &mut Recorder<'_>,
        targets: &Targets,
        draws: &[scene::Draw],
        grass: Option<&grass::GrassPass>,
    ) {
        let clear = grass.is_some();
        let load = if clear {
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
        } else {
            wgpu::LoadOp::Load
        };
        let mut pass = rec.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("depth"),
            color_attachments: &[
                Some(passes::color_attachment(&targets.velocity, load)),
                Some(passes::color_attachment(&targets.normal, load)),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(0.0)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, rec.frame, &[]);
        self.draw(&mut pass, MeshPass::Depth, draws, rec.stats);
        if let Some(grass) = grass {
            grass.draw(&mut pass, true, rec.stats);
        }
    }

    fn record_color(
        &self,
        rec: &mut Recorder<'_>,
        targets: &Targets,
        lighting: &wgpu::BindGroup,
        draws: &[scene::Draw],
        grass: Option<&grass::GrassPass>,
    ) {
        let load = if grass.is_some() {
            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
        } else {
            wgpu::LoadOp::Load
        };
        let mut pass = rec.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("color"),
            color_attachments: &[Some(passes::color_attachment(&targets.color, load))],
            // Read-only: the shaders also sample this depth.
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, rec.frame, &[]);
        pass.set_bind_group(3, lighting, &[]);
        self.draw(&mut pass, MeshPass::Color, draws, rec.stats);
        if let Some(grass) = grass {
            grass.draw(&mut pass, false, rec.stats);
        }
    }
}
