//! Terrain beyond the playable masonry. The gorge opens into a floodplain
//! around Aurelia, with a gravel bar on the inside of the bend.

use glam::{Mat4, Vec2, Vec3};
use slm_core::math::{Rng, smoothstep};
use slm_level::river;

use crate::garden::Grove;
use crate::kit::noise::{fbm2, noise2};
use crate::kit::{Canvas, Mat, at, at_yaw, basis, sweep};
use crate::organic::{Rocks, boulder, bush, ivy_curtain, understory};

pub use river::RIVER;

fn elevation(p: Vec2) -> f32 {
    let (x, z) = (p.x, p.y);
    let bend = (z + 365.) * 0.036;
    let wall = fbm2(p * 0.023, 80, 3);
    let detail = noise2(p * 0.084, 32);
    let ridge = fbm2(p * 0.009, 31, 4);
    let city = smoothstep(165., 56., (z + 617.).abs());
    let axis = (13. * bend.sin() + 6. * (bend * 2.1).sin()) * (1. - city) + 20. * city;
    let side = (x - axis).abs();
    let channel = side - (13. + 7. * bend.cos() + 124. * city + wall * 8.);
    let banks = smoothstep(-8., 20., channel);
    let cliffs = smoothstep(18., 59., channel + 12. * wall);
    let foothills = 24. + 22. * ridge + 10. * wall + 2. * detail;
    let mut y = RIVER.level - 4. + banks * (11. + 5. * wall + 2. * detail) + cliffs * foothills;
    // The broad island is a single connected mass beneath the seven districts.
    let town = (Vec2::new(x - 20., z + 617.) / Vec2::new(120., 74.)).length();
    y = y.max(-34. + smoothstep(1.07, 0.83, town + 0.04 * wall) * (20. + 2. * detail));
    // Long scalloped ridges and high, broken summits beyond the wooded slopes.
    let outer = side.max((z + 270.).abs() - 296.);
    let peaks = smoothstep(105., 455., outer + 64. * ridge);
    y += peaks * (100. + 93. * ridge + 31. * wall.abs());
    // Keep the ruins clear, including both flanks of the garden and training courts.
    let near = smoothstep(-384., -342., z) * smoothstep(150., 113., z);
    let clear = smoothstep(90., 31., x.abs()) * near;
    y = y.min(70. - clear * 84. + peaks * 280.);
    // The western loop reaches into the mountain range. Leave room for the
    // widest terrain triangles, camera and canopy, then blend into the slopes.
    let distance = slm_level::WESTERN_CLOISTER
        .iter()
        .map(|&(_, [x0, x1], [z0, z1])| {
            p.distance_squared(p.clamp(Vec2::new(x0, z0), Vec2::new(x1, z1)))
        })
        .fold(f32::INFINITY, f32::min)
        .sqrt();
    let lowland = -17. + 4. * wall + 2. * detail;
    y -= smoothstep(58., 14., distance) * (y - lowland).max(0.);
    // A narrow shoulder meeting the far end of the aqueduct, then softer hills.
    let shelf = smoothstep(-403., -439., z)
        * smoothstep(-510., -455., z)
        * smoothstep(28., 5., (x - 5. * bend.sin()).abs());
    let approach = -34. + shelf * (27. + 2.0 * detail);
    // Leave the collision deck clear and join the hillside at the sluice.
    let deck =
        smoothstep(13., 4., x.abs()) * smoothstep(-450., -431., z) * smoothstep(-354., -376., z);
    let gorge = y.max(approach).min(145. - 154. * deck);
    // Cut a basin under the playable quarry, leaving its independent shoreline exposed.
    let width = 34. + 29. * smoothstep(-618.,-672.,z) + 17. * smoothstep(-759.,-800.,z);
    let basin = smoothstep(width+24.,width,x.abs()) * smoothstep(-416.,-432.,z) * smoothstep(-885.,-854.,z);
    // Let the northern terraces rise from a lower shelf, keeping the spires
    // visible between the river bluffs all the way from the south bridge.
    let terrace = smoothstep(-754.,-810.,z)*smoothstep(-1040.,-941.,z)
        * smoothstep(220.,112.,(x-44.).abs());
    // Keep the coarse scenery beneath the collidable channel, with an
    // extra row around it so distant triangles never cross a swimming lane.
    let channel = smoothstep(67., 54., x.abs())
        * smoothstep(-355., -370., z) * smoothstep(-718., -703., z);
    gorge.min(170. - basin.max(channel)*206.).min(148.-terrace*165.)
}

/// Broken strata, with a pocket of soil on the upper face. Local +Z faces
/// the river. The sides taper back into the cliff below the overhang.
fn outcrop(trailing: bool) -> Canvas {
    let seed = if trailing { 721 } else { 785 };
    let mut r = Rng::new(seed);
    let mut ledge = Canvas::default();
    let mut rocks = Rocks::default();
    rocks.crag(
        Vec3::Y * 0.34,
        Vec3::new(1.43, 0.62, 0.94),
        Vec3::new(-0.18, 0., -0.42),
        &mut r,
    );
    let flank = if trailing { -1. } else { 1. };
    rocks.crag(
        Vec3::new(1.06 * flank, -0.04, -0.08),
        Vec3::new(0.92, 0.75, 0.69),
        Vec3::new(0.15 * flank, 0., -0.4),
        &mut r,
    );
    rocks.emit(&mut ledge);
    ledge.place(
        &understory(seed, 5, 4, 0),
        at(Vec3::new(0.43 * flank, 0.26, 0.51)),
    );
    if trailing {
        ivy_curtain(
            &mut ledge,
            Vec3::new(0.05, 0.32, 0.89),
            Vec3::Z,
            1.52,
            2.9,
            &mut r,
        );
    }
    ledge
}

fn river_bed(shrubs: &mut Vec<Mat4>, stones: &mut Vec<Mat4>) -> Vec<Grove> {
    let mut bed = Canvas::default();
    let mesh = bed.on(Mat::Rock);
    let (points, faces) = river::mesh();
    for &p in &points {
        let silt = smoothstep(RIVER.level + 1., RIVER.level - 1., p.y);
        let uv = Vec2::new(p.x, p.z);
        let color = Vec3::new(0.71, 0.76, 0.83).lerp(Vec3::new(1.3, 1.14, 0.78), silt)
            * (1.0 + 0.21 * noise2(uv * 0.23, 93));
        mesh.vertex(p, Vec3::Y, uv, color.extend(1.).to_array());
    }
    let mut r = Rng::new(0xC11FF);
    let mut shelves = Vec::new();
    let mut drapes = Vec::new();
    for face in faces {
        mesh.indices.extend(face);
        // Anchor to the exact triangles used for swimming. Restrict the
        // clusters to steep outer faces, clear of the crossings and slipways.
        let [a, b, c] = face.map(|i| points[i as usize]);
        if a.x.abs() < 39. || a.z < river::NORTH + 6. || a.z > river::SOUTH - 10. {
            continue;
        }
        let normal = (b - a).cross(c - a).normalize_or_zero();
        if normal.x * a.x.signum() > -0.65 {
            continue;
        }
        let p = a.lerp(b, r.range(0.15, 0.85)).lerp(c, r.range(0.14, 0.63));
        let height = p.y - RIVER.level;
        let patch = noise2(Vec2::new(p.z * 0.066, p.x * 0.16 + p.y * 0.19), 238);
        if height < 0.65 || r.unit() > 0.72 + 0.45 * patch {
            continue;
        }
        let out = Vec3::new(-p.x.signum(), 0., normal.z + r.range(-0.18, 0.18));
        let frame = basis(p, out, Vec3::Y);
        if height < 1.3 || r.unit() < 0.17 {
            stones.push(
                frame
                    * Mat4::from_scale(Vec3::new(
                        r.range(0.8, 1.65),
                        r.range(0.38, 1.14),
                        r.range(0.56, 0.97),
                    )),
            );
            continue;
        }
        let xf = frame
            * Mat4::from_scale(Vec3::new(
                r.range(1.04, 2.1),
                r.range(0.85, 1.85),
                r.range(1.23, 2.15),
            ));
        if height > 2.8 && r.unit() < 0.72 {
            drapes.push(xf);
        } else {
            shelves.push(xf);
        }
        if r.unit() < 0.78 {
            let root = xf.transform_point3(Vec3::new(r.range(-0.42, 0.42), 0.31, 0.35));
            let scale = r.range(0.92, 2.06);
            shrubs.push(
                at_yaw(root, r.range(0., std::f32::consts::TAU))
                    * Mat4::from_scale(Vec3::splat(scale)),
            );
        }
    }
    mesh.smooth_normals();
    vec![
        ("river_bed", bed, vec![Mat4::IDENTITY]),
        ("river_shelf", outcrop(false), shelves),
        ("river_ivy", outcrop(true), drapes),
    ]
}

fn canopy() -> Canvas {
    let mut c = Canvas::default();
    sweep(
        c.on(Mat::Bark),
        &[Vec3::NEG_Y * 0.45, Vec3::Y * 0.64],
        5,
        |t| 0.068 - 0.04 * t,
        |_, _| [0.76, 0.72, 0.63, 1.],
    );
    c.place(&bush(1., false, 486), at(Vec3::Y * 0.47));
    c
}

pub fn build() -> Vec<Grove> {
    let mut land = Canvas::default();
    let mut trees = Vec::new();
    let mut shrubs = Vec::new();
    let mut stones = Vec::new();
    let mut r = Rng::new(0xADE1);
    // Sample most densely directly under the route. Shared borders prevent cracks.
    let xs: Vec<_> = (-84..=84)
        .map(|i: i32| {
            let d = i as f32;
            d * (2.25 + (d / 38.).powi(2))
        })
        .collect();
    let zs: Vec<_> = (-146..=124)
        .map(|i: i32| {
            let d = i as f32;
            -290. + d * (3.0 + (d / 84.).powi(2))
        })
        .collect();
    let mesh = land.on(Mat::Highland);
    let stride = xs.len() as u32;
    for (j, &z) in zs.iter().enumerate() {
        for (i, &x) in xs.iter().enumerate() {
            // Break up regular diagonals without crossing a neighbouring row.
            let p = Vec2::new(x, z) + r.in_circle(0.64);
            let (x, z) = (p.x, p.y);
            let y = elevation(p);
            let id = mesh.vertex(Vec3::new(x, y, z), Vec3::Y, p, [1.; 4]);
            if i > 0 && j > 0 {
                mesh.quad(id - stride - 1, id - 1, id, id - stride);
            }
        }
    }
    mesh.smooth_normals();
    for v in &mut mesh.vertices {
        let [x, y, z] = v.position;
        let p = Vec2::new(x, z);
        let normal = v.normal[1];
        let patch = fbm2(p * 0.046, 88, 2);
        let green = smoothstep(0.57, 0.89, normal + 0.18 * patch)
            * smoothstep(-26., -20., y)
            * smoothstep(112., 38., y);
        let meadow = Vec3::new(0.34, 0.72, 0.29)
            .lerp(Vec3::new(0.96, 1.24, 0.41), smoothstep(-0.38, 0.59, patch));
        let rock = Vec3::new(0.66, 0.72, 0.78) * (1. + 0.22 * (0.6 * y + patch).sin());
        let tint = rock
            .lerp(meadow, green)
            .lerp(Vec3::new(1.32, 1.08, 0.67), smoothstep(-22., -26., y))
            .lerp(
                Vec3::new(1.7, 1.86, 2.),
                smoothstep(87., 140., y + patch * 21.),
            );
        v.color = tint.extend(1.).to_array();
        if x.abs()<82. && (-860.0..=-428.0).contains(&z) {continue;}
        // Talus at the foot of the crags. Mix shrubs into the sheltered,
        // gentler banks without putting any on the masonry or in the river.
        if z < -350. && z > -535. && x.abs() < 78. && x.abs() > 7. && y > -28. {
            let xf = at_yaw(Vec3::new(x, y, z), r.range(0., std::f32::consts::TAU));
            if normal < 0.76 || y < -24. {
                let s = r.range(0.75, 2.55);
                stones.push(xf * Mat4::from_scale(Vec3::splat(s)));
            } else if r.unit() < 0.58 && y > -25.0 {
                let s = r.range(1.2, 3.7);
                shrubs.push(xf * Mat4::from_scale(Vec3::splat(s)));
            }
        }
        if green < 0.62
            || (x.abs() < 36. && z > -435.)
            || (x.abs() < 9. && z > -500.)
            || x.abs() > 207.
            || (z + 620.).abs() < 75.
            || y < -23.
        {
            continue;
        }
        let density = smoothstep(-0.22, 0.46, noise2(p * 0.031, 99));
        if r.unit() < density * 0.31 {
            let h = r.range(3.1, 7.8);
            let xf = at_yaw(Vec3::new(x, y, z), r.range(0., std::f32::consts::TAU));
            trees.push(xf * Mat4::from_scale(Vec3::new(h * 0.83, h, h * 0.83)));
        }
    }
    let mut scree = Canvas::default();
    boulder(&mut scree, Vec3::ZERO, Vec3::new(1.35, 0.86, 1.14), &mut r);
    let mut groves = river_bed(&mut shrubs, &mut stones);
    groves.extend([
        ("valley", land, vec![Mat4::IDENTITY]),
        ("woodland", canopy(), trees),
        ("river_shrubs", bush(1., false, 848), shrubs),
        ("scree", scree, stones),
    ]);
    groves
}
