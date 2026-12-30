use super::*;
use crate::{
    kit::noise::noise2,
    organic::{Species, TreeSpec, bush, tree, tuft},
};
use slm_core::math::{Rng, smoothstep};

pub(super) fn orchard() -> Canvas {
    let mut tree = tree(
        TreeSpec {
            species: Species::Broadleaf,
            height: 5.6,
            crown: 2.55,
            trunk: 0.27,
            lean: Vec3::X * 0.34,
            clear: 2.45,
        },
        471,
    );
    for i in 0..17 {
        let p = Vec3::new(
            1.65 * (2.4 * i as f32).cos(),
            2.93 + (0.79 * i as f32).sin() * 0.41,
            1.66 * (2.4 * i as f32).sin(),
        );
        turn(
            &mut tree,
            Mat::Marble,
            at(p),
            &[(0.02, -0.11), (0.10, 0.), (0.02, 0.10)],
            5,
            Vec3::new(1.3, 0.68, 0.06),
        );
    }
    tree
}

pub(super) fn build() -> Vec<Grove> {
    let mut land = Canvas::default();
    let mesh = land.on(Mat::Dirt);
    let (vs, faces) = town::mesh();
    for p in vs {
        let uv = Vec2::new(p.x, p.z);
        let d = (p.x - town::trail(p.z)).abs();
        let n = noise2(uv * 0.29, 129);
        let mill = smoothstep(18., 6., (p.z + 600.).abs());
        let grass = smoothstep(2., 4.9, d + 1.6 * n - 7.6 * mill);
        let green = Vec3::new(0.43, 1.45, 0.44)
            .lerp(Vec3::new(0.9, 1.7, 0.46), smoothstep(-600., -643., p.z));
        let tint = Vec3::new(1.24, 1.17, 1.08).lerp(green, grass) * (1. + 0.31 * n);
        mesh.vertex(p, Vec3::Y, uv, tint.extend(1.).to_array());
    }
    mesh.indices.extend(faces.into_iter().flatten());
    mesh.smooth_normals();
    let mut r = Rng::new(474);
    let (mut alder, mut fruit, mut hedge, mut grass) = (vec![], vec![], vec![], vec![]);
    let place = |x, z| Vec3::new(x, town::height(x, z) - 0.09, z);
    for side in [-1., 1.] {
        for p in town::orchard_row(side) {
            fruit.push(at_yaw(p, r.range(0., PI)));
        }
        for i in 0..460 {
            let z = r.range(-654., -549.);
            let safe = if (-616.0..-585.).contains(&z) {
                17.
            } else {
                3.8
            };
            let x = town::trail(z) + side * r.range(safe, 22.);
            let xf = at_yaw(place(x, z), r.range(0., PI * 2.));
            if i % 13 == 0 && (z > -586. || x.abs() > 14.) {
                alder.push(xf * Mat4::from_scale(Vec3::splat(r.range(0.68, 1.45))));
            } else if i % 6 == 0 {
                hedge.push(xf);
            } else {
                grass.push(xf);
            }
        }
    }
    for j in 0..4 {
        let z = -593. - j as f32 * 4.;
        for k in 0..3 {
            let p = Vec3::new(11.5 + 0.48 * k as f32, town::Y + 0.29, z);
            turn(
                &mut land,
                Mat::Bark,
                at(p) * Mat4::from_rotation_x(FRAC_PI_2),
                &[(0.25, -1.9), (0.25, 1.9), (0.01, 1.9)],
                8,
                WHITE,
            );
        }
    }
    let poplar = tree(
        TreeSpec {
            species: Species::Poplar,
            height: 9.6,
            crown: 2.,
            trunk: 0.35,
            lean: Vec3::Z * 0.45,
            clear: 2.3,
        },
        511,
    );
    vec![
        ("mill_track", land, vec![Mat4::IDENTITY]),
        ("river_poplar", poplar, alder),
        ("orchard", orchard(), fruit),
        ("orchard_blossom", bush(0.68, true, 104), hedge),
        ("mill_grass", tuft(1, 0.86, 0.73, 4, 9), grass),
    ]
}
