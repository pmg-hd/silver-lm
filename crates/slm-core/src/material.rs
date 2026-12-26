//! Surface description shared by asset loaders, level art and the renderer.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// Selects the shading model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Shading {
    /// Stylised PBR for the environment (soft diffuse wrap, GGX specular).
    #[default]
    Environment,
    /// Two-tone cel ramp with warm subsurface terminator and controlled rim light.
    Skin,
    /// Skin without the shadow terminator crossing it (faces stay clean).
    Face,
    /// Cel ramp plus an anisotropic highlight band.
    Hair,
    /// Cel ramp cloth.
    Cloth,
    /// Physically based metal reflecting the environment (silver plates, gold filigree).
    Metal,
    /// Faceted, slightly translucent emissive crystal.
    Crystal,
    /// Unlit, only `emissive`.
    Emissive,
    /// Leaves and grass-like cards: two sided, translucent, wind animated by `Vertex::color.a`
    /// (0 = rigid, 1 = fully loose).
    Foliage,
}

/// Tileable surface textures. Every variant maps to one layer of the renderer's texture arrays,
/// in this order, loaded from `assets/textures/surfaces/<file_stem>_{albedo,normal,orm}.png`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum Surface {
    /// Pale carved limestone ashlar (walls).
    LimestoneBlocks = 0,
    /// Large worn paving slabs with thin moss in the joints.
    Paving = 1,
    /// Fine limestone without joints: columns, trims, statues.
    LimestoneFine = 2,
    /// Carved meander / knot-work frieze band.
    CarvedTrim = 3,
    /// Rough cliff rock of the floating islands.
    Cliff = 4,
    /// Meadow ground under the grass blades.
    Meadow = 5,
    /// Packed dirt / gravel path.
    Dirt = 6,
    /// Tree bark.
    Bark = 7,
    /// Matte riveted Syndicate steel plating.
    SyndicatePlate = 8,
    /// Wet lake bed: silt and pebbles.
    LakeBed = 9,
}

impl Surface {
    pub const ALL: [Surface; 10] = [
        Surface::LimestoneBlocks,
        Surface::Paving,
        Surface::LimestoneFine,
        Surface::CarvedTrim,
        Surface::Cliff,
        Surface::Meadow,
        Surface::Dirt,
        Surface::Bark,
        Surface::SyndicatePlate,
        Surface::LakeBed,
    ];

    pub fn file_stem(self) -> &'static str {
        match self {
            Surface::LimestoneBlocks => "limestone_blocks",
            Surface::Paving => "paving",
            Surface::LimestoneFine => "limestone_fine",
            Surface::CarvedTrim => "carved_trim",
            Surface::Cliff => "cliff",
            Surface::Meadow => "meadow",
            Surface::Dirt => "dirt",
            Surface::Bark => "bark",
            Surface::SyndicatePlate => "syndicate_plate",
            Surface::LakeBed => "lake_bed",
        }
    }
}

/// Decoded RGBA8 image.
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
    pub srgb: bool,
}

/// How a [`Surface`] is mapped onto the mesh.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Mapping {
    /// Use vertex UVs (metres: the generator writes world-scale coordinates).
    Uv,
    /// World-space triplanar projection.
    Triplanar,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    pub shading: Shading,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    /// Linear RGB radiance added on top of lighting (HDR, blooms above ~1).
    pub emissive: [f32; 3],
    /// Tileable surface: layer, mapping and repeat size in metres.
    pub surface: Option<(Surface, Mapping, f32)>,
    /// Unique textures for hero assets. `orm` = occlusion, roughness, metallic.
    pub base_texture: Option<Arc<Texture>>,
    pub normal_texture: Option<Arc<Texture>>,
    pub orm_texture: Option<Arc<Texture>>,
    /// Alpha test threshold; 0 disables it.
    pub alpha_cutoff: f32,
    pub double_sided: bool,
    /// Outline hull width in metres at 5 m distance (skinned models only). 0 disables it.
    pub outline: f32,
    /// How much moss/dirt the environment shader may grow on upward faces, 0..1.
    pub weathering: f32,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: String::new(),
            shading: Shading::Environment,
            base_color: [1.0; 4],
            metallic: 0.0,
            roughness: 0.8,
            emissive: [0.0; 3],
            surface: None,
            base_texture: None,
            normal_texture: None,
            orm_texture: None,
            alpha_cutoff: 0.0,
            double_sided: false,
            outline: 0.0,
            weathering: 0.0,
        }
    }
}
