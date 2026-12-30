//! The body of one resident: vertices, joints and normals after adding up the shapes.

use glam::{Mat4, Quat, Vec3};
use slm_core::mesh::SkinnedVertex;

use super::kit::{Offsets, Piece};
use crate::asset::SkinnedPart;
use crate::skeleton::Skeleton;

/// Shapes with an amount and the scale of the whole body.
pub(super) struct Figure<'a> {
    amounts: Vec<(&'a str, f32)>,
    height: f32,
    smile_bias: f32,
    rest_smile: f32,
}

impl<'a> Figure<'a> {
    pub fn new(amounts: &[(&'a str, f32)], height: f32, smile_bias: f32, rest_smile: f32) -> Self {
        let amounts = amounts.iter().copied().filter(|(_, a)| a.abs() > 1e-4);
        Self {
            amounts: amounts.collect(),
            height,
            smile_bias,
            rest_smile,
        }
    }

    fn amount(&self, shape: &str) -> f32 {
        let found = self.amounts.iter().find(|(name, _)| *name == shape);
        found.map_or(0.0, |(_, amount)| *amount)
    }

    /// Joints at the places the shapes give them. Rest orientations stay.
    pub fn skeleton(&self, base: &Skeleton, shapes: &[(String, Vec<(usize, Vec3)>)]) -> Skeleton {
        let mut offsets = vec![Vec3::ZERO; base.joint_count()];
        for (shape, moved) in shapes {
            let amount = self.amount(shape);
            moved.iter().for_each(|&(j, d)| offsets[j] += d * amount);
        }
        let mut shaped = base.clone();
        for (i, joint) in shaped.joints.iter_mut().enumerate() {
            let bind = joint.inverse_bind.inverse();
            let (_, rotation, position) = bind.to_scale_rotation_translation();
            let position = (position + offsets[i]) * self.height;
            joint.inverse_bind = Mat4::from_rotation_translation(rotation, position).inverse();
            let (parent, from) = match joint.parent {
                Some(p) => (
                    base.joints[p]
                        .inverse_bind
                        .to_scale_rotation_translation()
                        .1,
                    offsets[p],
                ),
                None => (Quat::IDENTITY, Vec3::ZERO),
            };
            let shift = parent * (offsets[i] - from);
            joint.translation = (joint.translation + shift) * self.height;
        }
        shaped
    }

    /// Shapes pieces that share their places. One list of parts per piece.
    pub fn shape(&self, pieces: &[Piece]) -> Vec<Vec<SkinnedPart>> {
        let before = pieces.first().map_or(&[][..], |p| &p.normals);
        let mut shaped: Vec<Vec<SkinnedPart>> = pieces
            .iter()
            .map(|piece| piece.parts.iter().map(|p| self.part(p)).collect())
            .collect();
        let meshes = pieces.iter().zip(&shaped).flat_map(|(piece, parts)| {
            let both = piece.parts.iter().zip(parts);
            both.map(|(p, s)| (&s.mesh.vertices[..], &p.mesh.indices[..], &p.places[..]))
        });
        let after = corner_normals(before.len(), meshes);
        // The modelled normals turn as much as the surface under them, which keeps hard edges and
        // smoothed faces as they were.
        let turns: Vec<Quat> = before
            .iter()
            .zip(&after)
            .map(|(a, b)| turn(*a, *b))
            .collect();
        for (piece, parts) in pieces.iter().zip(&mut shaped) {
            for (part, shaped) in piece.parts.iter().zip(parts) {
                for (vertex, &place) in shaped.mesh.vertices.iter_mut().zip(&part.places) {
                    let normal = turns[place as usize] * Vec3::from(vertex.normal);
                    vertex.normal = normal.normalize_or(Vec3::Y).into();
                    vertex.smooth_normal = vertex.normal;
                }
            }
        }
        shaped
    }

    fn part(&self, source: &super::kit::Part) -> SkinnedPart {
        let mut mesh = source.mesh.clone();
        let moved = source
            .shapes
            .iter()
            .map(|(name, offsets)| (self.amount(name), offsets));
        for (amount, offsets) in moved.filter(|(a, _)| *a != 0.0) {
            for &(i, d) in offsets {
                let p = &mut mesh.vertices[i as usize].position;
                *p = (Vec3::from(*p) + d * amount).into();
            }
        }
        for vertex in &mut mesh.vertices {
            vertex.position = vertex.position.map(|v| v * self.height);
        }
        let mut morphs: Vec<(String, Vec<Vec3>)> = Vec::new();
        for expression in &source.expressions {
            let amount = expression.shape.as_ref().map_or(1.0, |s| self.amount(s));
            if amount == 0.0 {
                continue;
            }
            let target = match morphs.iter().position(|(n, _)| *n == expression.name) {
                Some(i) => &mut morphs[i].1,
                None => {
                    let still = vec![Vec3::ZERO; mesh.vertices.len()];
                    morphs.push((expression.name.clone(), still));
                    &mut morphs.last_mut().unwrap().1
                }
            };
            spread(target, &expression.offsets, amount * self.height);
        }
        // Bias the lip corners smoothly across the centre line, keeping the
        // skin and lip ink together. A neutral mouth and the other shapes stay put.
        if self.smile_bias != 0.0 {
            for (_, deltas) in morphs.iter_mut().filter(|(name, _)| name == "smile") {
                for (v, d) in mesh.vertices.iter().zip(deltas) {
                    let x = v.position[0] / self.height;
                    let corner = (x / 0.016).clamp(-1.0, 1.0);
                    let lips = 1.0 - ((x.abs() - 0.020) / 0.015).clamp(0.0, 1.0);
                    d.y *= 1.0 + self.smile_bias * corner * lips;
                }
            }
        }
        // Rebase the expression rather than adding another full smile when
        // talking. Morph-bound cheek details use the very same displacement.
        if self.rest_smile != 0.0 {
            for (_, deltas) in morphs.iter_mut().filter(|(name, _)| name == "smile") {
                for (v, d) in mesh.vertices.iter_mut().zip(deltas) {
                    v.position = (Vec3::from(v.position) + *d * self.rest_smile).into();
                    *d *= 1.0 - self.rest_smile;
                }
            }
        }
        SkinnedPart { mesh, morphs }
    }
}

fn spread(target: &mut [Vec3], offsets: &Offsets, amount: f32) {
    for &(i, d) in offsets {
        target[i as usize] += d * amount;
    }
}

fn turn(before: Vec3, after: Vec3) -> Quat {
    // Two sided cards have no normal of their own.
    match (before.try_normalize(), after.try_normalize()) {
        (Some(a), Some(b)) if a.dot(b) > -0.5 => Quat::from_rotation_arc(a, b),
        _ => Quat::IDENTITY,
    }
}

/// Sum of the normals around every place, weighted by the angle of each corner.
pub(super) fn corner_normals<'a>(
    places: usize,
    meshes: impl Iterator<Item = (&'a [SkinnedVertex], &'a [u32], &'a [u32])>,
) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; places];
    for (vertices, indices, place) in meshes {
        for t in indices.as_chunks::<3>().0 {
            let corners = t.map(|i| Vec3::from(vertices[i as usize].position));
            let [a, b, c] = corners;
            let Some(normal) = (b - a).cross(c - a).try_normalize() else {
                continue;
            };
            for k in 0..3 {
                let (p, q, r) = (corners[k], corners[(k + 1) % 3], corners[(k + 2) % 3]);
                let (u, v) = (q - p, r - p);
                let cosine = u.dot(v) / (u.length() * v.length()).max(1e-12);
                let angle = cosine.clamp(-1.0, 1.0).acos();
                normals[place[t[k] as usize] as usize] += normal * angle;
            }
        }
    }
    for normal in &mut normals {
        if normal.length_squared() < 1e-4 {
            *normal = Vec3::ZERO;
        }
    }
    normals
}
