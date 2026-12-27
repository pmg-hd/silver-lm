//! One draw for everything that shares a material.

use std::sync::Arc;

use glam::Vec3;
use slm_core::material::{Material, Shading, Texture};

use crate::asset::SkinnedPart;

/// What cannot change within a draw.
#[derive(PartialEq)]
struct Kind {
    shading: Shading,
    textures: [Option<*const Texture>; 3],
    emissive: [f32; 3],
    alpha: f32,
    alpha_cutoff: f32,
    double_sided: bool,
}

impl Kind {
    fn of(m: &Material) -> Self {
        let address = |t: &Option<Arc<Texture>>| t.as_ref().map(Arc::as_ptr);
        Self {
            shading: m.shading,
            textures: [&m.base_texture, &m.normal_texture, &m.orm_texture].map(address),
            emissive: m.emissive,
            alpha: m.base_color[3],
            alpha_cutoff: m.alpha_cutoff,
            double_sided: m.double_sided,
        }
    }
}

/// Difference between two finishes that would become one. Cel shading does not look at them.
fn contrast(a: &Material, b: &Material) -> f32 {
    use Shading::{Cloth, Face, Hair, Skin};
    if matches!(a.shading, Skin | Face | Hair | Cloth) {
        return 0.0;
    }
    (a.roughness - b.roughness).abs() + (a.metallic - b.metallic).abs()
}

/// Joins parts with the same material, then those that differ only in finish until at most `limit`
/// are left.
pub(super) fn merge(parts: Vec<SkinnedPart>, limit: usize) -> Vec<SkinnedPart> {
    let mut merged: Vec<SkinnedPart> = Vec::new();
    for part in parts.into_iter().filter(|p| !p.mesh.indices.is_empty()) {
        let material = &part.mesh.material;
        let same = |other: &SkinnedPart| {
            let other = &other.mesh.material;
            Kind::of(other) == Kind::of(material) && contrast(other, material) < 1e-3
        };
        match merged.iter().position(same) {
            Some(i) => join(&mut merged[i], part),
            None => merged.push(part),
        }
    }
    while merged.len() > limit {
        let pairs = (0..merged.len()).flat_map(|b| (0..b).map(move |a| (a, b)));
        let material = |i: usize| &merged[i].mesh.material;
        let closest = pairs
            .filter(|&(a, b)| Kind::of(material(a)) == Kind::of(material(b)))
            .min_by(|&x, &y| {
                let gap = |(a, b)| contrast(material(a), material(b));
                gap(x).total_cmp(&gap(y))
            });
        let Some((a, b)) = closest else {
            log::warn!("a resident takes {} draws", merged.len());
            break;
        };
        let part = merged.remove(b);
        join(&mut merged[a], part);
    }
    merged
}

fn join(target: &mut SkinnedPart, mut part: SkinnedPart) {
    let (old, new) = (target.mesh.vertices.len(), part.mesh.vertices.len());
    // The width of the outline moves into the vertices.
    let widest = target.mesh.material.outline.max(part.mesh.material.outline);
    if widest > 0.0 {
        for mesh in [&mut target.mesh, &mut part.mesh] {
            let share = mesh.material.outline / widest;
            if share != 1.0 {
                mesh.vertices.iter_mut().for_each(|v| v.color[3] *= share);
            }
            mesh.material.outline = widest;
        }
    }
    let mesh = &mut target.mesh;
    mesh.vertices.append(&mut part.mesh.vertices);
    let indices = part.mesh.indices.iter().map(|i| i + old as u32);
    mesh.indices.extend(indices);
    for (_, offsets) in &mut target.morphs {
        offsets.resize(old + new, Vec3::ZERO);
    }
    for (name, offsets) in part.morphs {
        let known = target.morphs.iter().position(|(n, _)| *n == name);
        let i = known.unwrap_or_else(|| {
            target.morphs.push((name, vec![Vec3::ZERO; old + new]));
            target.morphs.len() - 1
        });
        target.morphs[i].1[old..].copy_from_slice(&offsets);
    }
}
