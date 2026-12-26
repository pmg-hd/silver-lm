//! Small precious shapes shared by architecture and props: feathers, crystals, hoops.

use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::math::Rng;

use crate::kit::{Canvas, Mat, Mesh, Poly, RowUv, Skin, Tag, lathe};

/// Bevelled metal feather or blade between two points.
pub fn feather(mesh: &mut Mesh, root: Vec3, tip: Vec3, face: Vec3, width: f32, thickness: f32) {
    let d = (tip - root).normalize();
    let n = (face - d * face.dot(d)).normalize_or(d.any_orthonormal_vector());
    let s = d.cross(n);
    let length = root.distance(tip);
    let ridge = |t: f32| root + d * length * t + n * thickness * (1.0 - t * 0.7);
    let rim = |t: f32, side: f32| {
        let w = width
            * (0.45 + 0.55 * (t * 1.8).min(1.0))
            * (1.0 - ((t - 0.55).max(0.0) / 0.45).powi(2));
        root + d * length * t + s * w * side
    };
    let steps = 6;
    for side in [1.0f32, -1.0] {
        for back in [1.0f32, -1.0] {
            let base = mesh.vertices.len() as u32;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let crest = ridge(t) - n * thickness * (1.0 - back);
                let normal = (n * back + s * side * 0.55).normalize();
                mesh.vertex(crest, normal, Vec2::new(0.0, t), [1.0; 4]);
                mesh.vertex(
                    rim(t, side),
                    normal,
                    Vec2::new(1.0, t),
                    [0.88, 0.9, 0.93, 1.0],
                );
            }
            for i in 0..steps as u32 {
                let k = base + i * 2;
                if side * back > 0.0 {
                    mesh.quad(k, k + 1, k + 3, k + 2);
                } else {
                    mesh.quad(k + 1, k, k + 2, k + 3);
                }
            }
        }
    }
}

/// Six-sided aether crystal growing along `up`.
pub fn crystal(canvas: &mut Canvas, foot: Vec3, up: Vec3, height: f32, radius: f32, r: &mut Rng) {
    let sides = 6;
    let outline: Vec<Vec2> = (0..sides)
        .map(|i| Vec2::from_angle(i as f32 / sides as f32 * TAU) * radius * r.range(0.85, 1.1))
        .collect();
    let mut p = Poly::prism(&outline, -height * 0.15, height);
    for i in 0..sides {
        let a = (i as f32 + 0.5) / sides as f32 * TAU;
        let n = Vec3::new(a.cos(), r.range(0.45, 0.62), a.sin()).normalize();
        p.clip_tagged(n, n.y * height * r.range(0.92, 1.0), Tag::Skin);
    }
    let q =
        Quat::from_rotation_arc(Vec3::Y, up.normalize()) * Quat::from_rotation_y(r.range(0.0, TAU));
    let tint = Vec3::new(0.85, 0.95, 1.0) * r.range(0.85, 1.05);
    p.emit(
        canvas.on(Mat::Crystal),
        Mat4::from_rotation_translation(q, foot),
        &Skin {
            tint,
            bevel: radius * 0.10,
            ..Skin::default()
        },
    );
}

/// Thin gold ring lying around `center`, shared with the props.
pub fn hoop(mesh: &mut Mesh, xf: Mat4, radius: f32, tube: Vec2, segments: usize) {
    let profile = [
        Vec2::new(radius - tube.x, -tube.y * 0.7),
        Vec2::new(radius, -tube.y),
        Vec2::new(radius + tube.x, -tube.y * 0.7),
        Vec2::new(radius + tube.x, tube.y * 0.7),
        Vec2::new(radius, tube.y),
        Vec2::new(radius - tube.x, tube.y * 0.7),
        Vec2::new(radius - tube.x, -tube.y * 0.7),
    ];
    lathe(
        mesh,
        xf,
        &profile,
        segments,
        RowUv::World,
        |_, _| 1.0,
        |_| [1.0; 4],
    );
}
