//! Screen-sized textures shared by several passes. Private intermediates live in their pass.

use slm_core::settings::{AntiAliasing, GraphicsSettings, Quality};

use crate::passes::target;

pub const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const VELOCITY: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
/// How much of a pixel belongs to things without a motion vector.
pub const REACTIVE: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
pub const NORMAL: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
/// Finished picture, also what the overlay draws on.
pub const OUTPUT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub struct Targets {
    /// Size of the 3D image.
    pub render_size: (u32, u32),
    /// Size of the finished picture.
    pub output_size: (u32, u32),
    /// Reverse-Z, 0 where nothing was drawn.
    pub depth: wgpu::TextureView,
    /// UV distance travelled since the last frame.
    pub velocity: wgpu::TextureView,
    /// World normal * 0.5 + 0.5; alpha 1 marks characters.
    pub normal: wgpu::TextureView,
    /// Scene radiance.
    pub color: wgpu::TextureView,
    /// Tells the temporal filter where blended effects make its history useless.
    pub reactive: wgpu::TextureView,
    /// Copies of `color` and `depth` for surfaces that refract or reflect what is behind them.
    pub scene_color: wgpu::TextureView,
    pub scene_depth: wgpu::TextureView,
    /// Radiance of the last frame for reflections; a single texel when they do not trace the scene.
    pub previous: wgpu::TextureView,
    /// Tone mapped image at render size; only without temporal anti-aliasing.
    pub ldr: Option<wgpu::TextureView>,
    pub output: wgpu::Texture,
    pub output_view: wgpu::TextureView,
}

/// Whether the hardware encodes linear values written to `format`.
pub fn is_srgb(format: wgpu::TextureFormat) -> bool {
    format.remove_srgb_suffix() != format
}

/// Whether metal and wet surfaces mirror what is on screen.
pub fn traces_scene(settings: &GraphicsSettings) -> bool {
    settings.reflections >= Quality::High
}

pub fn scaled(size: (u32, u32), scale: f32) -> (u32, u32) {
    let scale = scale.clamp(0.25, 1.0);
    let side = |v: u32| ((v as f32 * scale).round() as u32).clamp(1, v.max(1));
    (side(size.0), side(size.1))
}

impl Targets {
    pub fn new(
        device: &wgpu::Device,
        output_size: (u32, u32),
        settings: &GraphicsSettings,
    ) -> Self {
        let render_size = scaled(output_size, settings.render_scale);
        let output = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("output"),
            size: wgpu::Extent3d {
                width: output_size.0,
                height: output_size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTPUT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let output_view = output.create_view(&Default::default());
        let previous_size = if traces_scene(settings) {
            render_size
        } else {
            (1, 1)
        };
        let temporal = settings.anti_aliasing == AntiAliasing::Taa;
        Self {
            render_size,
            output_size,
            depth: target(device, "depth", render_size, DEPTH),
            velocity: target(device, "velocity", render_size, VELOCITY),
            normal: target(device, "normal", render_size, NORMAL),
            color: target(device, "color", render_size, HDR),
            reactive: target(device, "reactive", render_size, REACTIVE),
            scene_color: target(device, "scene color", render_size, HDR),
            scene_depth: target(device, "scene depth", render_size, DEPTH),
            previous: target(device, "previous color", previous_size, HDR),
            ldr: (!temporal).then(|| target(device, "ldr", render_size, OUTPUT)),
            output,
            output_view,
        }
    }

    /// Size of the image that reaches post-processing.
    pub fn post_size(&self) -> (u32, u32) {
        if self.ldr.is_some() {
            self.render_size
        } else {
            self.output_size
        }
    }
}

#[cfg(test)]
mod tests {
    use super::scaled;

    #[test]
    fn scaling_never_reaches_zero() {
        assert_eq!(scaled((1920, 1080), 0.5), (960, 540));
        assert_eq!(scaled((1, 1), 0.5), (1, 1));
        assert_eq!(scaled((1280, 720), 1.0), (1280, 720));
    }
}
