//! Texture uploads with CPU generated mip chains.

use rayon::prelude::*;

/// What the texels mean, which decides how they are averaged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    /// sRGB encoded colour with linear alpha.
    Color,
    /// Tangent space normal; renormalised after averaging.
    Normal,
    /// Independent linear channels.
    Data,
}

impl Content {
    pub fn format(self) -> wgpu::TextureFormat {
        match self {
            Content::Color => wgpu::TextureFormat::Rgba8UnormSrgb,
            Content::Normal | Content::Data => wgpu::TextureFormat::Rgba8Unorm,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

fn encode_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl Image {
    /// Halves both dimensions with a box filter.
    fn halved(&self, content: Content, to_linear: &[f32; 256]) -> Image {
        let (w, h) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        rgba.par_chunks_exact_mut((w * 4) as usize)
            .enumerate()
            .for_each(|(y, row)| {
                for x in 0..w {
                    let mut sum = [0.0f32; 4];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(self.width - 1);
                        let sy = (y as u32 * 2 + dy).min(self.height - 1);
                        let i = ((sy * self.width + sx) * 4) as usize;
                        for c in 0..4 {
                            let byte = self.rgba[i + c];
                            sum[c] += if content == Content::Color && c < 3 {
                                to_linear[byte as usize]
                            } else {
                                byte as f32 / 255.0
                            };
                        }
                    }
                    let mut v = sum.map(|s| s * 0.25);
                    match content {
                        Content::Color => (0..3).for_each(|c| v[c] = linear_to_srgb(v[c])),
                        Content::Normal => {
                            let n = glam::Vec3::new(v[0], v[1], v[2]) * 2.0 - 1.0;
                            let n = n.normalize_or(glam::Vec3::Z) * 0.5 + 0.5;
                            v[..3].copy_from_slice(&n.to_array());
                        }
                        Content::Data => {}
                    }
                    let out = (x * 4) as usize;
                    row[out..out + 4].copy_from_slice(&v.map(encode_byte));
                }
            });
        Image {
            width: w,
            height: h,
            rgba,
        }
    }

    /// The image followed by all its mips down to 1x1.
    pub fn mip_chain(self, content: Content) -> Vec<Image> {
        let table: [f32; 256] = std::array::from_fn(|i| srgb_to_linear(i as f32 / 255.0));
        let mut chain = vec![self];
        while chain.last().is_some_and(|i| i.width > 1 || i.height > 1) {
            let next = chain[chain.len() - 1].halved(content, &table);
            chain.push(next);
        }
        chain
    }

    /// Bilinear resize, used to bring every layer of an array to the same size.
    pub fn resized(self, width: u32, height: u32) -> Image {
        if (self.width, self.height) == (width, height) {
            return self;
        }
        let source = image::RgbaImage::from_raw(self.width, self.height, self.rgba)
            .expect("image buffer matches its dimensions");
        let out = image::imageops::resize(
            &source,
            width,
            height,
            image::imageops::FilterType::Triangle,
        );
        Image {
            width,
            height,
            rgba: out.into_raw(),
        }
    }
}

/// Uploads a 2D array; every layer is a full mip chain of identical size.
pub fn upload_array(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    content: Content,
    layers: &[Vec<Image>],
) -> wgpu::Texture {
    let base = &layers[0][0];
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: base.width,
            height: base.height,
            depth_or_array_layers: layers.len() as u32,
        },
        mip_level_count: layers[0].len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: content.format(),
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (layer, chain) in layers.iter().enumerate() {
        for (mip, image) in chain.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &image.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(image.width * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: image.width,
                    height: image.height,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    texture
}

pub fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    content: Content,
    image: Image,
) -> wgpu::TextureView {
    upload_array(device, queue, label, content, &[image.mip_chain(content)])
        .create_view(&wgpu::TextureViewDescriptor::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mips_average_colour_in_linear_light() {
        let rgba = [
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [0, 0, 0, 255],
            [255, 255, 255, 255],
        ]
        .concat();
        let chain = Image {
            width: 2,
            height: 2,
            rgba,
        }
        .mip_chain(Content::Color);
        assert_eq!(chain.len(), 2);
        assert_eq!(chain[1].rgba, [188, 188, 188, 255]);
    }

    #[test]
    fn non_square_chains_reach_one_pixel() {
        let chain = Image {
            width: 8,
            height: 2,
            rgba: vec![7; 64],
        }
        .mip_chain(Content::Data);
        let sizes: Vec<_> = chain.iter().map(|i| (i.width, i.height)).collect();
        assert_eq!(sizes, [(8, 2), (4, 1), (2, 1), (1, 1)]);
        assert!(chain.iter().all(|i| i.rgba.iter().all(|&b| b == 7)));
    }
}
