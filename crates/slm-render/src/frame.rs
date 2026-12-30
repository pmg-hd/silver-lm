//! Per-frame uniforms: camera, jitter, sky palette, shadow cascades and lights.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, UVec4, Vec2, Vec3, Vec4, Vec4Swizzles};
use slm_core::scene::{PointLight, SceneFrame, WaterBody};
use slm_core::settings::{AntiAliasing, GraphicsSettings, Preset, Quality};

use crate::shadow_fit::{Cascades, MAX_CASCADES};
use crate::targets::traces_scene;

pub const NEAR: f32 = 0.08;
pub const MAX_LIGHTS: usize = 16;

/// Bits of [`FrameUniforms::flags`]`.x`; mirrored in `frame.wgsl`.
pub mod flag {
    pub const FULL_WETNESS: u32 = 1;
    pub const MICRO_NORMALS: u32 = 2;
    /// Noise may change every frame because a temporal filter follows.
    pub const TEMPORAL: u32 = 4;
    pub const AMBIENT_OCCLUSION: u32 = 8;
    /// Full triplanar mapping and parallax in the cloud sea; off on the Low preset.
    pub const RICH: u32 = 16;
    /// Water traces reflections of the scene on screen.
    pub const WATER_SSR: u32 = 32;
    /// Metal and wet surfaces trace reflections of the scene on screen.
    pub const SURFACE_SSR: u32 = 64;
    /// More steps for everything that marches through the picture.
    pub const FINE: u32 = 128;
    /// Per-texel relief and self-shadowing on nearby scenery.
    pub const RELIEF: u32 = 256;
    pub const OUTLINES: u32 = 512;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GpuLight {
    /// xyz = position, w = radius.
    pub position: Vec4,
    pub color: Vec4,
}

/// Mirrors `struct Frame` in `frame.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FrameUniforms {
    pub view: Mat4,
    /// Jittered.
    pub view_proj: Mat4,
    pub inv_view_proj: Mat4,
    /// Without jitter, for motion vectors.
    pub clean_view_proj: Mat4,
    pub prev_view_proj: Mat4,
    pub shadow_matrix: [Mat4; MAX_CASCADES],
    /// World size of one shadow texel per cascade.
    pub shadow_texel: Vec4,
    /// World length of the light-space depth range per cascade.
    pub shadow_range: Vec4,
    /// x = cascade count, y = filter taps, z = light size (PCSS), w = fade-out distance.
    pub shadow_params: Vec4,
    /// xyz = camera position, w = time.
    pub camera: Vec4,
    /// xyz = camera forward, w = previous time.
    pub forward: Vec4,
    /// x = tan(fov_x/2), y = tan(fov_y/2), z = near plane, w = pixels per metre at 1 m.
    pub projection: Vec4,
    /// xy = render size, zw = reciprocal.
    pub screen: Vec4,
    /// xy = output size, zw = reciprocal.
    pub output: Vec4,
    /// xy = jitter in render pixels, zw = previous jitter.
    pub jitter: Vec4,
    /// xyz = direction towards the sun.
    pub sun_dir: Vec4,
    pub sun_color: Vec4,
    pub sky_zenith: Vec4,
    pub sky_mid: Vec4,
    pub sky_horizon: Vec4,
    pub cloud_light: Vec4,
    pub cloud_shade: Vec4,
    pub ambient_up: Vec4,
    pub ambient_side: Vec4,
    pub ambient_down: Vec4,
    /// x = density, y = height falloff, z = height of the cloud sea, w = maximum opacity.
    pub fog: Vec4,
    /// xyz = wind velocity.
    pub wind: Vec4,
    /// x = fracture, y = focus time, z = fade, w = 1 when fading to white.
    pub atmosphere: Vec4,
    /// Nearest water body: xy = centre, zw = half extent on the ground plane.
    pub water_area: Vec4,
    /// x = height of the calm surface, y = 1 when there is water, z = 1 with ripples,
    /// w = 1 while the camera is inside.
    pub water: Vec4,
    /// x = flag bits, y = frame index, z = light count, w = unused.
    pub flags: UVec4,
    pub lights: [GpuLight; MAX_LIGHTS],
}

/// Camera matrices of one frame, reverse-Z with an infinite far plane.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: Vec3,
    pub forward: Vec3,
    pub view: Mat4,
    pub proj: Mat4,
    pub tan_half: Vec2,
}

impl Camera {
    pub fn new(view: &slm_core::view::CameraView, aspect: f32) -> Self {
        let tan_y = (view.fov_y * 0.5).clamp(0.01, 1.5).tan();
        let tan_half = Vec2::new(tan_y * aspect, tan_y);
        let proj = Mat4::from_cols(
            Vec4::new(1.0 / tan_half.x, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0 / tan_half.y, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, -1.0),
            Vec4::new(0.0, 0.0, NEAR, 0.0),
        );
        let rotation = view.rotation.normalize();
        Self {
            position: view.position,
            forward: rotation * Vec3::NEG_Z,
            view: Mat4::from_rotation_translation(rotation, view.position).inverse(),
            proj,
            tan_half,
        }
    }

    pub fn view_proj(&self) -> Mat4 {
        self.proj * self.view
    }

    /// Projection shifted by `jitter` render pixels (x right, y down).
    fn jittered(&self, jitter: Vec2, size: Vec2) -> Mat4 {
        let ndc = Vec2::new(jitter.x * 2.0, -jitter.y * 2.0) / size;
        let mut proj = self.proj;
        // w_clip = -z_view, so a constant NDC offset goes into the z column with opposite sign.
        proj.z_axis.x -= ndc.x;
        proj.z_axis.y -= ndc.y;
        proj * self.view
    }
}

/// Halton (2, 3) offset in `[-0.5, 0.5]` pixels.
pub fn halton_jitter(index: u32) -> Vec2 {
    let radical = |base: u32| {
        let (mut i, mut f, mut r) = (index + 1, 1.0f32, 0.0f32);
        while i > 0 {
            f /= base as f32;
            r += f * (i % base) as f32;
            i /= base;
        }
        r
    };
    Vec2::new(radical(2) - 0.5, radical(3) - 0.5)
}

/// Colours of the sky dome and of the light it casts (linear, tone mapped to ~1 = white).
#[derive(Clone, Copy, Debug)]
pub struct SkyPalette {
    pub zenith: Vec3,
    pub mid: Vec3,
    pub horizon: Vec3,
    pub sun: Vec3,
    pub cloud_light: Vec3,
    pub cloud_shade: Vec3,
    pub ambient_up: Vec3,
    pub ambient_side: Vec3,
    pub ambient_down: Vec3,
}

const MORNING: SkyPalette = SkyPalette {
    zenith: Vec3::new(0.055, 0.215, 0.64),
    mid: Vec3::new(0.17, 0.46, 0.90),
    horizon: Vec3::new(0.62, 0.82, 0.98),
    sun: Vec3::new(1.62, 1.38, 1.05),
    cloud_light: Vec3::new(1.28, 1.19, 1.06),
    cloud_shade: Vec3::new(0.44, 0.58, 0.84),
    ambient_up: Vec3::new(0.35, 0.47, 0.73),
    ambient_side: Vec3::new(0.30, 0.38, 0.54),
    ambient_down: Vec3::new(0.25, 0.24, 0.25),
};

/// The sky once the fracture has completely opened: wine red horizon, bruised violet zenith.
const FRACTURED: SkyPalette = SkyPalette {
    zenith: Vec3::new(0.060, 0.062, 0.24),
    mid: Vec3::new(0.34, 0.15, 0.36),
    horizon: Vec3::new(1.10, 0.34, 0.24),
    sun: Vec3::new(1.72, 1.02, 0.72),
    cloud_light: Vec3::new(1.34, 0.72, 0.56),
    cloud_shade: Vec3::new(0.30, 0.17, 0.36),
    ambient_up: Vec3::new(0.36, 0.33, 0.60),
    ambient_side: Vec3::new(0.40, 0.30, 0.42),
    ambient_down: Vec3::new(0.30, 0.20, 0.20),
};

impl SkyPalette {
    pub fn at(fracture: f32) -> Self {
        let t = fracture.clamp(0.0, 1.0);
        let mix = |a: Vec3, b: Vec3| a.lerp(b, t);
        let (a, b) = (MORNING, FRACTURED);
        Self {
            zenith: mix(a.zenith, b.zenith),
            mid: mix(a.mid, b.mid),
            horizon: mix(a.horizon, b.horizon),
            sun: mix(a.sun, b.sun),
            cloud_light: mix(a.cloud_light, b.cloud_light),
            cloud_shade: mix(a.cloud_shade, b.cloud_shade),
            ambient_up: mix(a.ambient_up, b.ambient_up),
            ambient_side: mix(a.ambient_side, b.ambient_side),
            ambient_down: mix(a.ambient_down, b.ambient_down),
        }
    }
}

/// What the previous frame leaves behind for motion vectors.
#[derive(Clone, Copy, Debug)]
pub struct History {
    pub view_proj: Mat4,
    pub position: Vec3,
    pub forward: Vec3,
    pub time: f32,
    pub jitter: Vec2,
}

impl History {
    /// A teleport or a hard cut makes reprojection meaningless.
    pub fn is_cut(&self, camera: &Camera) -> bool {
        self.position.distance(camera.position) > 4.0 || self.forward.dot(camera.forward) < 0.6
    }
}

pub struct FrameInputs<'a> {
    pub scene: &'a SceneFrame,
    pub camera: &'a Camera,
    pub history: Option<&'a History>,
    pub settings: &'a GraphicsSettings,
    pub cascades: &'a Cascades,
    pub static_lights: &'a [PointLight],
    pub sun_direction: Vec3,
    pub render_size: (u32, u32),
    pub output_size: (u32, u32),
    pub frame_index: u32,
    pub water: Option<&'a WaterBody>,
}

/// Fills the uniform block and returns the state the next frame needs.
pub fn build(inputs: &FrameInputs<'_>) -> (FrameUniforms, History) {
    let FrameInputs {
        scene,
        camera,
        settings,
        cascades,
        ..
    } = *inputs;
    let render = Vec2::new(inputs.render_size.0 as f32, inputs.render_size.1 as f32);
    let output = Vec2::new(inputs.output_size.0 as f32, inputs.output_size.1 as f32);
    let temporal = settings.anti_aliasing == AntiAliasing::Taa;
    let jitter = if temporal {
        // Upscaling needs more distinct sample positions per output pixel.
        let ratio = output.y / render.y;
        let phases = ((8.0 * ratio * ratio).round() as u32).clamp(8, 32);
        halton_jitter(inputs.frame_index % phases)
    } else {
        Vec2::ZERO
    };
    let clean = camera.view_proj();
    let jittered = camera.jittered(jitter, render);
    let now = History {
        view_proj: clean,
        position: camera.position,
        forward: camera.forward,
        time: scene.time,
        jitter,
    };
    let prev = inputs.history.copied().unwrap_or(now);

    let atmosphere = &scene.atmosphere;
    let palette = SkyPalette::at(atmosphere.fracture);
    let high = settings.shadows >= Quality::High;

    let mut flags = 0;
    let mut set = |on: bool, bit: u32| flags |= if on { bit } else { 0 };
    set(settings.full_wetness, flag::FULL_WETNESS);
    set(settings.reflections == Quality::Ultra, flag::MICRO_NORMALS);
    set(temporal, flag::TEMPORAL);
    set(settings.ambient_occlusion, flag::AMBIENT_OCCLUSION);
    set(settings.preset != Preset::Low, flag::RICH);
    set(settings.water >= Quality::High, flag::WATER_SSR);
    // They read the last picture, which must exist.
    let continuous = inputs.history.is_some();
    set(traces_scene(settings) && continuous, flag::SURFACE_SSR);
    set(settings.reflections == Quality::Ultra, flag::FINE);
    set(
        matches!(settings.preset, Preset::High | Preset::Ultra)
            || (settings.preset == Preset::Custom && high),
        flag::RELIEF,
    );
    set(settings.outlines, flag::OUTLINES);

    let mut lights = [GpuLight::zeroed(); MAX_LIGHTS];
    let light_count = pick_lights(
        inputs.static_lights.iter().chain(&scene.lights),
        camera,
        &clean,
        &mut lights,
    );

    let taps = match settings.shadows {
        Quality::Low => 4.0,
        Quality::Medium => 8.0,
        Quality::High => 12.0,
        Quality::Ultra => 16.0,
    };
    let v = |c: Vec3| c.extend(1.0);
    let uniforms = FrameUniforms {
        view: camera.view,
        view_proj: jittered,
        inv_view_proj: jittered.inverse(),
        clean_view_proj: clean,
        prev_view_proj: prev.view_proj,
        shadow_matrix: cascades.matrices,
        shadow_texel: cascades.texel,
        shadow_range: cascades.range,
        shadow_params: Vec4::new(
            cascades.count as f32,
            taps,
            if high { 0.022 } else { 0.0 },
            cascades.distance,
        ),
        camera: camera.position.extend(scene.time),
        forward: camera.forward.extend(prev.time),
        projection: Vec4::new(
            camera.tan_half.x,
            camera.tan_half.y,
            NEAR,
            render.y * 0.5 / camera.tan_half.y,
        ),
        screen: Vec4::new(render.x, render.y, 1.0 / render.x, 1.0 / render.y),
        output: Vec4::new(output.x, output.y, 1.0 / output.x, 1.0 / output.y),
        jitter: Vec4::new(jitter.x, jitter.y, prev.jitter.x, prev.jitter.y),
        sun_dir: inputs.sun_direction.extend(settings.hero_light.clamp(0.0, 1.0)),
        sun_color: v(palette.sun),
        sky_zenith: v(palette.zenith),
        sky_mid: v(palette.mid),
        sky_horizon: v(palette.horizon),
        cloud_light: v(palette.cloud_light),
        cloud_shade: v(palette.cloud_shade),
        ambient_up: v(palette.ambient_up),
        ambient_side: v(palette.ambient_side),
        ambient_down: v(palette.ambient_down),
        fog: Vec4::new(0.0017, 0.036, -55.0, 0.90),
        wind: atmosphere.wind.extend(atmosphere.wind.length()),
        atmosphere: Vec4::new(
            atmosphere.fracture.clamp(0.0, 1.0),
            atmosphere.focus_time.clamp(0.0, 1.0),
            atmosphere.fade.clamp(0.0, 1.0),
            if atmosphere.fade_white { 1.0 } else { 0.0 },
        ),
        water_area: inputs.water.map_or(Vec4::ZERO, |w| {
            Vec4::new(w.center.x, w.center.y, w.half_extent.x, w.half_extent.y)
        }),
        water: inputs
            .water
            .map_or(Vec4::new(f32::MIN, 0.0, 0.0, 0.0), |w| {
                let ripples = settings.water > Quality::Low;
                let inside = contains(w, camera.position) && camera.position.y < w.level;
                let bit = |on: bool| if on { 1.0 } else { 0.0 };
                Vec4::new(w.level, 1.0, bit(ripples), bit(inside))
            }),
        flags: UVec4::new(flags, inputs.frame_index, light_count, 0),
        lights,
    };
    (uniforms, now)
}

/// Whether a point is over or under the surface of a water body.
pub fn contains(water: &WaterBody, p: Vec3) -> bool {
    (Vec2::new(p.x, p.z) - water.center)
        .abs()
        .cmple(water.half_extent)
        .all()
}

/// Keeps the lights that matter most on screen. Returns how many were written.
fn pick_lights<'a>(
    lights: impl Iterator<Item = &'a PointLight>,
    camera: &Camera,
    view_proj: &Mat4,
    out: &mut [GpuLight; MAX_LIGHTS],
) -> u32 {
    let planes = crate::culling::Frustum::from_view_proj(view_proj);
    let mut ranked: Vec<(f32, &PointLight)> = lights
        .filter(|l| l.radius > 0.0 && l.color.max_element() > 0.0)
        .filter(|l| planes.intersects_sphere(l.position, l.radius))
        .map(|l| {
            let distance = (l.position.distance(camera.position) - l.radius).max(1.0);
            (l.color.max_element() * l.radius / distance, l)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (slot, (_, light)) in out.iter_mut().zip(&ranked) {
        slot.position = light.position.extend(light.radius);
        slot.color = light.color.extend(0.0);
    }
    ranked.len().min(MAX_LIGHTS) as u32
}

/// Position of a world point on screen in UV space; `None` behind the camera.
pub fn project_uv(view_proj: &Mat4, point: Vec4) -> Option<Vec2> {
    let clip = *view_proj * point;
    if clip.w <= 1e-4 {
        return None;
    }
    let ndc = clip.xy() / clip.w;
    Some(Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;
    use slm_core::view::CameraView;

    #[test]
    fn reverse_depth_and_axes() {
        let cam = Camera::new(&CameraView::default(), 16.0 / 9.0);
        let near = cam.view_proj() * (cam.position + cam.forward * NEAR).extend(1.0);
        let far = cam.view_proj() * (cam.position + cam.forward * 1000.0).extend(1.0);
        assert!((near.z / near.w - 1.0).abs() < 1e-3);
        assert!(far.z / far.w < 1e-3 && far.z > 0.0);
        let right = project_uv(
            &cam.view_proj(),
            (cam.position + Vec3::new(0.2, 0.2, -1.0)).extend(1.0),
        );
        let right = right.unwrap();
        assert!(right.x > 0.5 && right.y < 0.5);
    }

    #[test]
    fn jitter_moves_the_image_by_pixels() {
        let cam = Camera::new(&CameraView::default(), 2.0);
        let size = Vec2::new(800.0, 400.0);
        let p = (cam.position + Vec3::new(0.3, -0.1, -4.0)).extend(1.0);
        let a = project_uv(&cam.view_proj(), p).unwrap() * size;
        let b = project_uv(&cam.jittered(Vec2::new(0.25, -0.5), size), p).unwrap() * size;
        assert!(
            (b - a - Vec2::new(0.25, -0.5)).length() < 1e-2,
            "{:?}",
            b - a
        );
    }

    #[test]
    fn halton_is_centred_and_distinct() {
        let points: Vec<Vec2> = (0..16).map(halton_jitter).collect();
        assert!(points.iter().all(|p| p.abs().max_element() <= 0.5));
        let mean = points.iter().sum::<Vec2>() / 16.0;
        assert!(mean.length() < 0.1, "{mean}");
    }

    #[test]
    fn strongest_lights_win() {
        let cam = Camera::new(&CameraView::default(), 1.0);
        let lights: Vec<PointLight> = (0..40)
            .map(|i| PointLight {
                position: Vec3::new(0.0, 1.6, -2.0 - i as f32),
                radius: 3.0,
                color: Vec3::ONE,
            })
            .collect();
        let mut out = [GpuLight::zeroed(); MAX_LIGHTS];
        let n = pick_lights(lights.iter(), &cam, &cam.view_proj(), &mut out);
        assert_eq!(n as usize, MAX_LIGHTS);
        assert!(out[0].position.z > -6.0);
    }
}
