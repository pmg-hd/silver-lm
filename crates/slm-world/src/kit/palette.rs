//! The complete list of materials of the prologue.

use std::sync::{Arc, OnceLock};

use glam::Vec3;
use slm_core::material::{Mapping, Material, Shading, Surface, Texture};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mat {
    /// Painted courses, for masonry seen from afar or behind real blocks.
    Ashlar,
    /// Individually modelled blocks and mouldings.
    Stone,
    /// Curved or sculpted limestone.
    Sculpted,
    /// Paving slabs: worn on top, mossy.
    Slab,
    Trim,
    Rock,
    Highland,
    Meadow,
    Dirt,
    LakeBed,
    Bark,
    Leaves,
    Blossom,
    Ivy,
    Plants,
    /// Flowing glyph bands. UV: x = metres along the flow, y = position across the band.
    Glyph,
    /// Steady aether light: runes, seams, drips.
    Aether,
    Crystal,
    Silver,
    Gold,
    /// Polished white marble of Aurelia.
    Marble,
    /// Lit windows and lanterns of Aurelia.
    Lantern,
    Plate,
    Steel,
    Copper,
    Tarp,
    /// Unstable red aether.
    RedAether,
}

/// Aether cyan `#4FC3F7` in linear space.
pub const AETHER: Vec3 = Vec3::new(0.078, 0.546, 0.930);
pub const RED_AETHER: Vec3 = Vec3::new(1.0, 0.085, 0.045);

/// Loads a foliage atlas once; the four cards sit in a 2x2 grid.
fn atlas(slot: &'static OnceLock<Arc<Texture>>, stem: &str) -> Arc<Texture> {
    slot.get_or_init(|| {
        let path = slm_core::assets::path(&format!("textures/foliage/{stem}.png"));
        match image::open(&path) {
            Ok(image) => {
                let image = image.to_rgba8();
                Arc::new(Texture {
                    width: image.width(),
                    height: image.height(),
                    rgba: image.into_raw(),
                    srgb: true,
                })
            }
            Err(error) => {
                // The level stays playable: cards degrade to plain leaves of a single colour.
                log::error!("foliage atlas {}: {error}", path.display());
                Arc::new(Texture {
                    width: 1,
                    height: 1,
                    rgba: vec![120, 150, 80, 255],
                    srgb: true,
                })
            }
        }
    })
    .clone()
}

impl Mat {
    pub fn material(self) -> Material {
        use Mapping::{Triplanar, Uv};
        let environment =
            |name: &str, surface, mapping, metres, tint: [f32; 3], weathering| Material {
                name: name.into(),
                base_color: [tint[0], tint[1], tint[2], 1.0],
                surface: Some((surface, mapping, metres)),
                roughness: 0.8,
                weathering,
                ..Material::default()
            };
        let emissive = |name: &str, color: Vec3| Material {
            name: name.into(),
            shading: Shading::Emissive,
            base_color: [0.0, 0.0, 0.0, 1.0],
            emissive: color.into(),
            ..Material::default()
        };
        let metal = |name: &str, color: [f32; 3], roughness| Material {
            name: name.into(),
            shading: Shading::Metal,
            base_color: [color[0], color[1], color[2], 1.0],
            metallic: 1.0,
            roughness,
            ..Material::default()
        };
        let foliage = |name: &str, texture| Material {
            name: name.into(),
            shading: Shading::Foliage,
            base_texture: Some(texture),
            alpha_cutoff: 0.45,
            double_sided: true,
            roughness: 0.75,
            ..Material::default()
        };
        static LEAVES: OnceLock<Arc<Texture>> = OnceLock::new();
        static BLOSSOM: OnceLock<Arc<Texture>> = OnceLock::new();
        static IVY: OnceLock<Arc<Texture>> = OnceLock::new();
        static PLANTS: OnceLock<Arc<Texture>> = OnceLock::new();
        match self {
            Mat::Ashlar => environment(
                "stone_ashlar",
                Surface::LimestoneBlocks,
                Uv,
                4.0,
                [1.0; 3],
                0.30,
            ),
            Mat::Stone => environment(
                "stone_block",
                Surface::LimestoneFine,
                Uv,
                2.5,
                [1.0; 3],
                0.30,
            ),
            Mat::Sculpted => environment(
                "stone_sculpted",
                Surface::LimestoneFine,
                Triplanar,
                2.5,
                [1.0; 3],
                0.20,
            ),
            Mat::Slab => environment(
                "stone_slab",
                Surface::LimestoneFine,
                Uv,
                2.5,
                [0.94, 0.92, 0.88],
                0.20,
            ),
            Mat::Trim => environment("stone_trim", Surface::CarvedTrim, Uv, 2.0, [1.0; 3], 0.15),
            Mat::Highland => environment("valley_cliff", Surface::Cliff, Triplanar, 26.0, [1.0; 3], 0.08),
            Mat::Rock => environment("rock_cliff", Surface::Cliff, Triplanar, 6.0, [1.0; 3], 0.55),
            Mat::Meadow => environment("ground_meadow", Surface::Meadow, Uv, 5.0, [1.0; 3], 0.0),
            Mat::Dirt => environment("ground_dirt", Surface::Dirt, Uv, 4.0, [1.0; 3], 0.0),
            Mat::LakeBed => {
                environment("ground_lake_bed", Surface::LakeBed, Uv, 4.0, [1.0; 3], 0.0)
            }
            Mat::Bark => environment("bark", Surface::Bark, Uv, 1.5, [1.0; 3], 0.25),
            Mat::Leaves => foliage("foliage_leaves", atlas(&LEAVES, "leaves")),
            Mat::Blossom => foliage("foliage_blossom", atlas(&BLOSSOM, "blossom")),
            Mat::Ivy => foliage("foliage_ivy", atlas(&IVY, "ivy")),
            Mat::Plants => foliage("foliage_plants", atlas(&PLANTS, "plants")),
            Mat::Glyph => emissive("aether_flow", AETHER * 3.4),
            Mat::Aether => emissive("aether_glow", AETHER * 2.4),
            Mat::Crystal => Material {
                name: "aether_crystal".into(),
                shading: Shading::Crystal,
                base_color: [0.32, 0.74, 1.0, 1.0],
                roughness: 0.12,
                emissive: (AETHER * 0.9).into(),
                ..Material::default()
            },
            Mat::Silver => metal("metal_silver", [0.80, 0.82, 0.86], 0.30),
            Mat::Gold => metal("metal_gold", [0.86, 0.60, 0.27], 0.32),
            Mat::Marble => Material {
                roughness: 0.55,
                ..environment(
                    "marble_white",
                    Surface::LimestoneFine,
                    Triplanar,
                    3.4,
                    [1.12, 1.18, 1.33],
                    0.17,
                )
            },
            Mat::Lantern => emissive("lantern", Vec3::new(2.6, 1.75, 0.80)),
            Mat::Plate => Material {
                metallic: 0.55,
                ..environment(
                    "syndicate_plate",
                    Surface::SyndicatePlate,
                    Uv,
                    2.0,
                    [1.0; 3],
                    0.0,
                )
            },
            Mat::Steel => Material {
                name: "syndicate_steel".into(),
                base_color: [0.052, 0.055, 0.064, 1.0],
                metallic: 0.6,
                roughness: 0.55,
                ..Material::default()
            },
            Mat::Copper => metal("syndicate_copper", [0.62, 0.30, 0.16], 0.45),
            Mat::Tarp => Material {
                name: "syndicate_tarp".into(),
                base_color: [0.105, 0.095, 0.100, 1.0],
                roughness: 0.95,
                double_sided: true,
                ..Material::default()
            },
            Mat::RedAether => emissive("aether_red", RED_AETHER * 4.0),
        }
    }

    /// Foliage keeps wind looseness in the vertex alpha, so occlusion goes into its colour.
    pub fn is_foliage(self) -> bool {
        matches!(self, Mat::Leaves | Mat::Blossom | Mat::Ivy | Mat::Plants)
    }

    pub fn is_unlit(self) -> bool {
        matches!(
            self,
            Mat::Glyph | Mat::Aether | Mat::Lantern | Mat::RedAether
        )
    }
}
