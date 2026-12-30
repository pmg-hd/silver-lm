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
pub(super) fn apply(mut part: SkinnedPart, tint: Tint, ink_gain: f32) -> SkinnedPart {
    let base = part.mesh.material.base_color;
    part.mesh.material.base_color = [1.0, 1.0, 1.0, base[3]];
    for vertex in &mut part.mesh.vertices {
        let [r, g, b, width] = vertex.color;
        let color = match tint {
            Tint::None => [r, g, b],
            Tint::Flat(c) => [r * c[0], g * c[1], b * c[2]],
            Tint::Iris(top, lower) => {
                let t = smoothstep(0.46, 0.86, vertex.uv[1]);
                [0, 1, 2].map(|i| top[i] + (lower[i] - top[i]) * t)
            }
            Tint::Gradient(root, tip) => {
                let t = smoothstep(0.0, 1.0, r);
                [0, 1, 2].map(|i| {
                    // Mixed as the eye would, not as light would: dark roots stay dark longer.
                    let v = root[i].sqrt() + (tip[i].sqrt() - root[i].sqrt()) * t;
                    // Green is the remaining pigment in a silver lock. All
                    // unmarked hair, beards and brows keep the full gradient.
                    let silver = [0.94, 0.90, 0.99][i];
                    v * v * g + silver * (1.0 - g)
                })
            }
        };
        vertex.color = [
            color[0] * base[0],
            color[1] * base[1],
            color[2] * base[2],
            // Zero-width strokes (moving lips, eyelids) must stay invisible.
            width * (1.0 + ink_gain),
        ];
    }
    part
}

/// Move the iris and its catchlights together along the shallow eye bowl.
/// The small displacement follows the local tangent so neither slips behind
/// the whites on the far side of the face.
pub(super) fn gaze(part: &mut SkinnedPart, [u, v]: [f32; 2], height: f32) {
    if !matches!(
        part.mesh.material.name.as_str(),
        "face_iris" | "face_eye_shine"
    ) {
        return;
    }
    let dx = u * 0.003 * height;
    let dy = v * 0.002 * height;
    for vertex in &mut part.mesh.vertices {
        let [nx, ny, nz] = vertex.normal;
        vertex.position[0] += dx;
        vertex.position[1] += dy;
        if nz.abs() > 0.25 {
            vertex.position[2] -= (nx * dx + ny * dy) / nz;
        }
    }
}

/// Taper the wing past the outer canthus. Only the tips of the strips move,
/// so the rim of the eye still follows the original blink and smile targets.
pub(super) fn lashes(part: &mut SkinnedPart, source: &Part, look: &Look) {
    let lift = look.ink_gain * (1.0 - 0.72 * look.male.clamp(0.0, 1.0)) * look.height;
    for (v, rest) in part.mesh.vertices.iter_mut().zip(&source.mesh.vertices) {
        let x = rest.position[0];
        let wing = smoothstep(0.066, 0.078, x.abs()) * lift;
        v.position[0] += x.signum() * wing * 0.001;
        v.position[1] += wing * 0.005;
        // Lift the graphic tips clear of the curved temple.
        v.position[2] -= wing * 0.002;
    }
    // Ink two short points into the lid itself. Reuse the top edge and
    // its morphs so the strokes never drift away when the actor blinks.
    if look.lash_length == 0.0 {
        return;
    }
    for side in [-1.0, 1.0] {
        for (centre, reach, rise) in [(0.058, 0.0044, 0.0048), (0.064, 0.0051, 0.0044)] {
            let edge = |x: f32| {
                source
                    .mesh
                    .vertices
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| (v.position[0] * side - x).abs() < 0.0018)
                    .max_by(|(_, a), (_, b)| a.position[1].total_cmp(&b.position[1]))
                    .map(|(i, _)| i)
            };
            let (Some(a), Some(b)) = (edge(centre - 0.0018), edge(centre + 0.0018)) else {
                continue;
            };
            let mesh = &mut part.mesh;
            let mut tip = mesh.vertices[b];
            let scale = 1.25 * look.height * look.lash_length;
            tip.position[0] += side * reach * scale;
            tip.position[1] += rise * scale;
            tip.position[2] += reach * scale;
            let end = mesh.vertices.len() as u32;
            mesh.vertices.push(tip);
            if side > 0.0 {
                mesh.indices.extend([b as u32, a as u32, end]);
            } else {
                mesh.indices.extend([a as u32, b as u32, end]);
            }
            for (name, offsets) in &mut part.morphs {
                let mut delta = offsets[b];
                if name == "blink" {
                    delta.y -= 0.74 * rise * scale;
                }
                offsets.push(delta);
            }
        }
    }
}

/// Match the two lips in bind space, before height, age and facial morphs
/// move them apart. The cavity, teeth, whites and surrounding skin stay intact.
pub(super) fn lips(part: &mut SkinnedPart, source: &Part, tint: Paint, head_y: f32) {
    if source.mesh.material.name != "face_head" {
        return;
    }
    let dye = tint.linear();
    for (v, rest) in part.mesh.vertices.iter_mut().zip(&source.mesh.vertices) {
        let [x, y, z] = rest.position;
        // Invert skull.to_design. The source drawing sets Head at 1.489 m.
        let y = y - head_y + 1.489;
        if z >= 0.0 || x.abs() > 0.022 || (y - 1.496).abs() > 0.009 {
            continue;
        }
        // See mouth_line in tools/people/pieces/head.py.
        let line = 1.4952 + 0.003 * (x / 0.0168).powi(2) - 0.0003 * (-(x / 0.003).powi(2)).exp();
        let distance = (y - line).abs();
        let strength = (1.0 - smoothstep(0.0004, 0.0025, distance))
            * (1.0 - smoothstep(0.014, 0.021, x.abs()));
        for (channel, pigment) in v.color[..3].iter_mut().zip(dye) {
            *channel *= 1.0 + (pigment - 1.0) * strength;
        }
    }
}
