//! The character of the gallery: a model file posed by a library clip, or a built-in stand-in.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use slm_anim::{CharacterAsset, ClipLibrary};
use slm_core::glam::{Mat4, Vec3};
use slm_core::material::{Material, Shading};
use slm_core::mesh::{MeshPart, SkinnedModelData, SkinnedVertex};

use crate::shapes;

pub struct Figure {
    pub model: SkinnedModelData,
    /// Feet on the origin, facing -Z.
    pub palette: Vec<Mat4>,
    pub face_height: f32,
}

fn dress(shading: Shading, color: [f32; 3], roughness: f32) -> Material {
    let [r, g, b] = color.map(shapes::linear);
    Material {
        shading,
        base_color: [r, g, b, 1.0],
        roughness,
        metallic: if shading == Shading::Metal { 1.0 } else { 0.0 },
        outline: 0.0035,
        ..Default::default()
    }
}

/// Costume chosen by bone, so an unpainted mannequin shows every character material.
fn material_for(bone: &str) -> Material {
    let has = |names: &[&str]| names.iter().any(|n| bone.contains(n));
    if has(&["Head"]) {
        dress(Shading::Face, [0.99, 0.87, 0.80], 0.6)
    } else if has(&["neck", "lowerarm", "spine_01"]) {
        dress(Shading::Skin, [0.99, 0.85, 0.78], 0.6)
    } else if has(&["pelvis", "spine_02"]) {
        dress(Shading::Cloth, [0.20, 0.42, 0.82], 0.8)
    } else if has(&["thigh"]) {
        dress(Shading::Cloth, [0.16, 0.16, 0.20], 0.7)
    } else if has(&["foot", "ball"]) {
        dress(Shading::Metal, [0.98, 0.80, 0.46], 0.30)
    } else if has(&["upperarm"]) {
        dress(Shading::Hair, [0.80, 0.80, 0.90], 0.5)
    } else {
        dress(Shading::Metal, [0.90, 0.92, 0.95], 0.26)
    }
}

/// Splits an unpainted model into one part per costume material.
fn paint(model: &mut SkinnedModelData, bones: &[&str]) {
    let mut parts: Vec<MeshPart<SkinnedVertex>> = Vec::new();
    for part in &model.parts {
        for triangle in part.indices.as_chunks::<3>().0 {
            let v = &part.vertices[triangle[0] as usize];
            let strongest = (0..4)
                .max_by(|&a, &b| v.weights[a].total_cmp(&v.weights[b]))
                .unwrap_or(0);
            let material = material_for(bones.get(v.joints[strongest] as usize).unwrap_or(&""));
            let slot = parts
                .iter()
                .position(|p| p.material == material)
                .unwrap_or_else(|| {
                    parts.push(MeshPart {
                        vertices: Vec::new(),
                        indices: Vec::new(),
                        material,
                    });
                    parts.len() - 1
                });
            let target = &mut parts[slot];
            for &i in triangle {
                target.indices.push(target.vertices.len() as u32);
                target.vertices.push(part.vertices[i as usize]);
            }
        }
    }
    model.parts = parts;
}

pub fn load(file: &Path, clip: &str, time: f32) -> Result<Figure> {
    let asset = CharacterAsset::load_file(file)?;
    let library = ClipLibrary::load()?;
    let clip = library.find(clip).with_context(|| {
        let names: Vec<&str> = library.clips().iter().map(|c| c.name.as_str()).collect();
        format!("no clip `{clip}`; there are {}", names.join(", "))
    })?;
    let palette = asset.clip_palette(&library, clip, time);
    let bones: Vec<&str> = asset
        .skeleton
        .joints
        .iter()
        .map(|j| j.name.as_str())
        .collect();
    let head = asset.skeleton.find("Head").context("no head bone")?;
    let neck = palette[head] * asset.skeleton.joints[head].inverse_bind.inverse();
    let mut model = asset.model;
    if model
        .parts
        .iter()
        .all(|p| p.material.shading == Shading::Environment)
    {
        paint(&mut model, &bones);
    }
    let kinds = model
        .parts
        .iter()
        .fold(HashMap::<_, usize>::new(), |mut kinds, p| {
            *kinds
                .entry(format!("{:?}", p.material.shading))
                .or_default() += p.indices.len() / 3;
            kinds
        });
    println!(
        "{}: {} joints, triangles {kinds:?}",
        model.name, model.joint_count
    );
    Ok(Figure {
        model,
        palette,
        face_height: neck.w_axis.y + 0.09,
    })
}

/// Snowman of ellipsoids with one joint, for machines without a character file.
pub fn stand_in() -> Figure {
    let pieces = [
        (
            "Head",
            Vec3::new(0.0, 1.55, 0.0),
            Vec3::new(0.10, 0.13, 0.11),
        ),
        (
            "neck",
            Vec3::new(0.0, 1.38, 0.0),
            Vec3::new(0.045, 0.09, 0.045),
        ),
        (
            "chest",
            Vec3::new(0.0, 1.20, 0.0),
            Vec3::new(0.17, 0.17, 0.12),
        ),
        (
            "pelvis",
            Vec3::new(0.0, 0.92, 0.0),
            Vec3::new(0.17, 0.15, 0.13),
        ),
        (
            "thigh",
            Vec3::new(0.0, 0.62, 0.0),
            Vec3::new(0.15, 0.26, 0.12),
        ),
        (
            "foot",
            Vec3::new(0.0, 0.20, 0.0),
            Vec3::new(0.13, 0.20, 0.13),
        ),
        (
            "upperarm",
            Vec3::new(0.0, 1.66, 0.05),
            Vec3::new(0.115, 0.10, 0.10),
        ),
    ];
    let parts = pieces.map(|(bone, center, size)| {
        let mut ball = shapes::part(Material::default());
        shapes::sphere(&mut ball, Vec3::ZERO, 1.0);
        let vertices = ball
            .vertices
            .iter()
            .map(|v| {
                let n = (Vec3::from(v.normal) / size).normalize().to_array();
                SkinnedVertex {
                    position: (Vec3::from(v.position) * size + center).to_array(),
                    normal: n,
                    smooth_normal: n,
                    uv: v.uv,
                    color: [1.0; 4],
                    joints: [0; 4],
                    weights: [1.0, 0.0, 0.0, 0.0],
                }
            })
            .collect();
        MeshPart {
            vertices,
            indices: ball.indices,
            material: material_for(bone),
        }
    });
    let model = SkinnedModelData {
        name: "stand-in".into(),
        parts: parts.into(),
        joint_count: 1,
    };
    Figure {
        model,
        palette: vec![Mat4::IDENTITY],
        face_height: 1.55,
    }
}
