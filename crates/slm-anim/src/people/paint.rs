//! The colours of a look, multiplied into the vertices so that residents share materials.

use slm_core::math::smoothstep;
use slm_core::people::{Look, Paint, Worn};

use super::kit::{Part, Piece};
use crate::asset::SkinnedPart;

/// What multiplies the colour of a vertex.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tint {
    None,
    Flat([f32; 3]),
    /// From root to tip, along the red channel of the vertices.
    Gradient([f32; 3], [f32; 3]),
    Iris([f32; 3], [f32; 3]),
}

pub(super) struct Palette<'a> {
    look: &'a Look,
}

impl<'a> Palette<'a> {
    pub fn new(look: &'a Look) -> Self {
        Self { look }
    }

    pub fn of(&self, piece: &Piece, part: &Part) -> Tint {
        let look = self.look;
        let material = part.mesh.material.name.as_str();
        let (family, role) = material.split_once('_').unwrap_or((material, ""));
        let dark = Paint::hex(0x1d1a22);
        match (family, role) {
            ("skin", _) | ("face", "head") => flat(look.skin),
            ("face", "iris") => match look.iris_lower {
                Some(lower) => Tint::Iris(look.iris.linear(), lower.linear()),
                None => flat(look.iris),
            },
            // Lashes are ink with a hint of the hair, also on blondes.
            ("face", "lash") => flat(dark.mix(look.hair_root, 0.16)),
            // Brows read on the face when they are darker than the hair.
            ("hair", _) if piece.kind() == "brows" => {
                let depth = 0.22 + 0.30 * look.hair_root.luma();
                let color = look.hair_root.mix(dark, depth).linear();
                Tint::Gradient(color, color)
            }
            ("hair", _) if piece.kind() == "beard" => Tint::Gradient(
                look.hair_root.mix(dark, 0.10).linear(),
                look.hair_root.linear(),
            ),
            ("hair", _) => Tint::Gradient(look.hair_root.linear(), look.hair_tip.linear()),
            ("cloth", "leather") => flat(look.leather),
            // Underwear that comes with the skin: whatever shows at an armhole matches the garment.
            ("cloth", _) if piece.kind() == "skin" => flat(self.lining()),
            ("cloth", role) => flat(self.cloth(piece, role)),
            ("metal", _) => flat(look.metal),
            _ => Tint::None,
        }
    }

    fn lining(&self) -> Paint {
        let mut worn = self.look.worn.iter();
        let upper = worn.find(|w| w.piece.starts_with("top:") || w.piece.starts_with("dress:"));
        upper.map_or(Paint::hex(0xefe6d8), |w| w.main)
    }

    fn cloth(&self, piece: &Piece, role: &str) -> Paint {
        let of = |worn: &Worn| match role {
            "second" => worn.second,
            "accent" => worn.accent,
            _ => worn.main,
        };
        let worn = &self.look.worn;
        let own = worn.iter().find(|w| w.piece == piece.name).map(of);
        // Ribbons that come with a hairstyle match the clothes.
        let borrowed = || worn.first().map(|w| w.accent);
        own.or_else(borrowed).unwrap_or(Paint::WHITE)
    }
}

fn flat(paint: Paint) -> Tint {
    Tint::Flat(paint.linear())
}

/// Bakes the tint and the colour of the material into the vertices.
pub(super) fn apply(mut part: SkinnedPart, tint: Tint) -> SkinnedPart {
    let base = part.mesh.material.base_color;
    part.mesh.material.base_color = [1.0, 1.0, 1.0, base[3]];
    for vertex in &mut part.mesh.vertices {
        let [r, g, b, width] = vertex.color;
        let color = match tint {
            Tint::None => [r, g, b],
            Tint::Flat(c) => [r * c[0], g * c[1], b * c[2]],
            Tint::Iris(top, lower) => {
                let t = smoothstep(0.35, 0.85, vertex.uv[1]);
                [0, 1, 2].map(|i| top[i] + (lower[i] - top[i]) * t)
            }
            Tint::Gradient(root, tip) => {
                let t = smoothstep(0.0, 1.0, r);
                [0, 1, 2].map(|i| {
                    // Mixed as the eye would, not as light would: dark roots stay dark longer.
                    let v = root[i].sqrt() + (tip[i].sqrt() - root[i].sqrt()) * t;
                    v * v
                })
            }
        };
        vertex.color = [
            color[0] * base[0],
            color[1] * base[1],
            color[2] * base[2],
            width,
        ];
    }
    part
}
