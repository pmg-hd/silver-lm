//! Puts the parts together: merges, bakes occlusion, splits into cullable chunks and adds lights.

use glam::{Mat4, Vec3};
use rayon::prelude::*;
use slm_core::mesh::ModelData;
use slm_core::scene::{PointLight, StaticScene};
use slm_level::{Look, layout};

use crate::kit::Canvas;
use crate::kit::ao::Voxels;
use crate::{SUN, camp, causeway, dress, garden, sanctum, skyline, temple};

/// The unique art is cut into boxes with at most this many triangles...
const CHUNK_TRIANGLES: usize = 40_000;
/// ...or this many metres.
const CHUNK_SIZE: f32 = 12.0;
/// Part of the light that survives in the darkest corner.
const DEEPEST: f32 = 0.16;

pub fn build() -> StaticScene {
    let ((unique, repeated), grass) =
        rayon::join(|| rayon::join(unique_art, repeated_art), garden::grass);
    let l = layout();
    let mut voxels = Voxels::new(
        Vec3::new(-46.0, -14.0, -356.0),
        Vec3::new(46.0, 27.0, 114.0),
        0.45,
    );
    for mesh in unique
        .meshes
        .iter()
        .filter(|(mat, _)| !mat.is_foliage() && !mat.is_unlit())
        .map(|(_, m)| m)
    {
        voxels.add(mesh, Mat4::IDENTITY);
    }
    voxels.soften();

    let mut models: Vec<(ModelData, Vec<Mat4>)> = unique
        .split(CHUNK_TRIANGLES, CHUNK_SIZE)
        .into_par_iter()
        .enumerate()
        .map(|(i, mut canvas)| {
            for (mat, mesh) in &mut canvas.meshes {
                if !mat.is_unlit() {
                    voxels.bake(mesh, Mat4::IDENTITY, DEEPEST, !mat.is_foliage());
                }
            }
            (
                canvas.into_model(format!("ruins_{i}")),
                vec![Mat4::IDENTITY],
            )
        })
        .collect();
    models.extend(
        repeated
            .into_iter()
            .filter(|g| !g.2.is_empty())
            .map(|(name, canvas, places)| (canvas.into_model(name), places)),
    );

    let mut waterfalls = vec![l.waterfall];
    waterfalls.extend(skyline::waterfalls());
    waterfalls.extend(crate::canopy::spouts().map(|(_, fall)| fall));
    StaticScene {
        models,
        grass,
        water: vec![
            l.water,
            slm_level::aurelia::CANAL,
            slm_level::river::RIVER,
            slm_core::scene::WaterBody {
                center: glam::Vec2::new(1915., -545.),
                half_extent: glam::Vec2::new(77., 90.),
                level: -13.5,
            },
        ],
        waterfalls,
        lights: lights(),
        ambient_motes: motes(),
        sun_direction: SUN,
    }
}

/// Art that exists once, in world space.
fn unique_art() -> Canvas {
    let l = layout();
    let solids: Vec<Canvas> = l
        .solids
        .par_iter()
        // Crates break, so the simulation spawns them as props.
        .filter(|s| s.look != Look::Crate && !s.name.starts_with("rain_") && module(s).is_none())
        // These colliders have custom geometry in the garden or at the sluice.
        .filter(|s| !matches!(s.name, "court_tree" | "altar_crystal" | "sluice_gate" | "notice_board" | "quarry_face" | "south_quarter"))
        .map(dress::dress)
        .collect();
    let builders: [fn() -> Canvas; 6] = [
        sanctum::build,
        causeway::build,
        garden::build,
        garden::build_rock,
        temple::build,
        camp::build,
    ];
    let parts: Vec<Canvas> = builders.into_par_iter().map(|f| f()).collect();
    let mut all = Canvas::default();
    for canvas in solids.iter().chain(&parts) {
        all.append(canvas);
    }
    all
}

// Share masonry across the courts, temple and aqueduct. Keep each
// instance small so that the renderer can still cull the far side of a court.
fn module(s: &slm_level::Solid) -> Option<usize> {
    match s.name {
        "entry_gallery" | "watch_court" | "processional_walk" | "lower_court" | "vista_walk"
        | "west_walk" | "dawn_court" | "knight_walk" | "shield_court" | "sanctuary_walk"
        | "armoury" | "flight_bridge" | "flight_deck" | "garden_bridge" | "east_turn"
        | "return_walk" => Some(0),
        _ if s.look == Look::Railing => Some(1),
        "arcade_pillar" | "cloister_column" => {
            Some(if s.top() - s.position.y > 2. { 2 } else { 3 })
        }
        // Keep individually broken tops in the garden and arena. The intact
        // columns all have the same profile and can share the arcade mesh.
        "shrine_column" | "lake_column" | "hall_column" | "tower_column" | "arena_column" => {
            dress::intact_column(s.shape).then_some(2)
        }
        _ => None,
    }
}

fn colonnades() -> Vec<garden::Grove> {
    use slm_level::Shape;
    let mut parts: Vec<garden::Grove> =
        ["ruins_paving", "ruins_rail", "ruins_pillar", "ruins_stump"]
            .into_iter()
            .map(|name| (name, Canvas::default(), vec![]))
            .collect();
    for s in &layout().solids {
        let Some(index) = module(s) else { continue };
        let (_, canvas, places) = &mut parts[index];
        match s.shape {
            Shape::Cylinder(radius, h) => {
                let height = if index == 2 { 7.4 } else { 2.8 };
                if places.is_empty() {
                    let mut base = s.clone();
                    base.position = Vec3::ZERO;
                    base.shape = Shape::Cylinder(0.52, height * 0.5);
                    *canvas = dress::dress(&base);
                }
                let scale = Vec3::new(radius / 0.52, h * 2. / height, radius / 0.52);
                places.push(Mat4::from_translation(s.position) * Mat4::from_scale(scale));
            }
            Shape::Box(h) => {
                let rail = index == 1;
                let turn = rail && h.z > h.x;
                let rot = if turn {
                    Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2)
                } else {
                    Mat4::IDENTITY
                };
                let size = if turn { Vec3::new(h.z, h.y, h.x) } else { h };
                let unit = if rail {
                    Vec3::new(3.6, 0.65, 0.18)
                } else {
                    Vec3::new(5., 1., 5.)
                };
                if places.is_empty() {
                    if rail {
                        let mut base = s.clone();
                        base.position = Vec3::ZERO;
                        base.shape = Shape::Box(unit);
                        *canvas = dress::dress(&base);
                    } else {
                        let r = &mut slm_core::math::Rng::new(0xDA15);
                        dress::deck(
                            canvas,
                            glam::Vec2::splat(-5.),
                            glam::Vec2::splat(5.),
                            1.,
                            2.,
                            r,
                        );
                    }
                }
                let nx = (size.x / unit.x).round().max(1.) as usize;
                let nz = if rail {
                    1
                } else {
                    (size.z / unit.z).round().max(1.) as usize
                };
                let half = size / Vec3::new(nx as f32, 1., nz as f32);
                for x in 0..nx {
                    for z in 0..nz {
                        let offset =
                            half * Vec3::new(2. * x as f32 + 1., 1., 2. * z as f32 + 1.) - size;
                        places.push(
                            Mat4::from_translation(s.position)
                                * rot
                                * Mat4::from_translation(offset)
                                * Mat4::from_scale(half / unit),
                        );
                    }
                }
            }
        }
    }
    parts
}

/// Art that is drawn many times, or so far away that culling it in pieces would not pay off.
fn repeated_art() -> Vec<garden::Grove> {
    let builders: [fn() -> Vec<garden::Grove>; 9] = [
        colonnades,
        garden::plants,
        crate::valley::build,
        crate::quarry::build,
        crate::aurelia::build,
        crate::canopy::build,
        skyline::aqueducts,
        skyline::aurelia,
        || {
            let ship = |p: [f32; 3], yaw: f32| {
                Mat4::from_rotation_translation(glam::Quat::from_rotation_y(yaw), Vec3::from(p))
            };
            vec![
                (
                    "temple_valkyrie",
                    temple::valkyrie(),
                    temple::statue_places(),
                ),
                (
                    "syndicate_airship",
                    camp::airship(),
                    vec![
                        ship([-178.0, 78.0, -452.0], 2.0),
                        ship([372.0, 104.0, -610.0], -2.3),
                    ],
                ),
            ]
        },
    ];
    builders.into_par_iter().flat_map(|f| f()).collect()
}

fn lights() -> Vec<PointLight> {
    let l = layout();
    let aether = Vec3::new(0.42, 1.55, 2.5);
    let light = |position: Vec3, radius: f32, power: f32| PointLight {
        position,
        radius,
        color: aether * power,
    };
    let mut lights = vec![
        // Sanctum: pod, crystal clusters, corridor.
        light(l.pod + Vec3::new(0.0, 0.9, 0.3), 6.0, 1.1),
        light(Vec3::new(0.0, 1.0, 107.6), 5.5, 1.6),
        light(Vec3::new(-4.6, 0.9, 106.4), 4.5, 1.0),
        light(Vec3::new(5.4, 0.9, 94.4), 4.5, 0.9),
        light(Vec3::new(0.0, 2.2, 87.6), 6.0, 0.6),
        // Beyond the leaning slabs: the light under the beam shows the way through.
        light(Vec3::new(0.0, 0.35, -44.0), 4.2, 1.7),
        light(Vec3::new(0.0, 4.7, -262.9), 4.2, 1.7),
        light(slm_level::PISTOL_ALTAR + Vec3::Y * 0.6, 4.0, 0.36),
        light(l.altar + Vec3::new(0.0, 0.7, 0.0), 6.0, 1.3),
        light(l.relic + Vec3::Y * 0.8, 7.0, 1.8),
        light(Vec3::new(0.0, 7.4, -181.6), 6.0, 0.9),
        light(l.gate_ring + Vec3::Z * 0.7, 4.5, 1.2),
        light(l.core, 19.0, 3.0),
        light(l.core - Vec3::Y * 6.5, 14.0, 0.8),
        light(Vec3::new(0.0, 6.0, -229.6), 6.0, 0.9),
        light(Vec3::new(0.0, 14.6, -346.0), 7.0, 0.5),
    ];
    // Glyph walls glow along the run.
    for (x, y, from, to) in [
        (
            1.5f32,
            1.4f32,
            slm_level::causeway::TAKEOFF,
            slm_level::causeway::LANDING,
        ),
        (-1.5, 5.6, -265.0, -274.5),
    ] {
        for i in 0..4 {
            light_strip(
                &mut lights,
                Vec3::new(x, y, from + (to - from) * i as f32 / 3.0),
                aether,
            );
        }
    }
    lights.extend(camp::lights());
    lights.extend(crate::canopy::lamps());
    for room in [slm_level::aurelia::heights::INN, slm_level::aurelia::heights::LOOM] {
        lights.push(PointLight{position:room+Vec3::Y*2.48,radius:5.6,color:Vec3::new(2.9,1.5,0.73)});
    }
    lights
}

fn light_strip(lights: &mut Vec<PointLight>, position: Vec3, color: Vec3) {
    lights.push(PointLight {
        position,
        radius: 4.6,
        color: color * 0.95,
    });
}

/// Boxes with drifting petals, dust and aether specks along the route.
fn motes() -> Vec<(Vec3, Vec3)> {
    [
        ([-9.0, 0.2, 92.0], [9.0, 9.0, 109.0]),
        ([-12., 0., 32.], [12., 9., 60.]),
        ([-73., 3., -152.], [-55., 10., -116.]),
        ([-155., 3., -174.], [-137., 10., -141.]),
        ([-9.0, 0.2, -8.0], [9.0, 9.0, 9.0]),
        ([-9.0, -1.0, -46.0], [9.0, 7.0, -9.0]),
        ([-10.0, -2.0, -82.0], [10.0, 9.0, -46.0]),
        ([-14.0, 0.0, -106.0], [14.0, 16.0, -80.0]),
        ([-20.0, 1.5, -134.0], [20.0, 10.0, -106.0]),
        ([-26.0, 2.0, -160.0], [30.0, 10.0, -134.0]),
        ([-18.0, 3.0, -183.0], [18.0, 12.0, -160.0]),
        ([-7.0, 4.0, -197.0], [7.0, 13.0, -183.0]),
        ([-17.0, 4.0, -229.0], [17.0, 18.0, -197.0]),
        ([-9.0, 1.0, -290.0], [9.0, 11.0, -229.0]),
        ([-10.0, 2.0, -336.0], [10.0, 18.0, -290.0]),
        ([-9.0, 11.0, -352.0], [9.0, 19.0, -333.0]),
        ([1891., 3., -541.], [1909., 12., -522.]),
        ([1890., 7., -596.], [1910., 16., -576.]),
        ([1919., 16., -572.], [1939., 28., -552.]),
    ]
    .map(|(a, b)| (Vec3::from(a), Vec3::from(b)))
    .to_vec()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::OnceLock;

    use glam::Vec2;
    use slm_core::material::Shading;
    use slm_core::math::Rng;
    use slm_level::{Shape, Solid, terrain};

    use super::*;

    fn scene() -> &'static StaticScene {
        static SCENE: OnceLock<StaticScene> = OnceLock::new();
        SCENE.get_or_init(build)
    }

    fn triangles(model: &ModelData) -> usize {
        model.parts.iter().map(|p| p.indices.len() / 3).sum()
    }

    #[test]
    fn geometry_is_sound_and_inside_the_budget() {
        let (mut stored, mut drawn) = (0, 0);
        for (model, places) in &scene().models {
            assert!(!places.is_empty(), "{} is never placed", model.name);
            assert!(
                places
                    .iter()
                    .all(|m| m.is_finite() && m.determinant() > 0.0),
                "{}",
                model.name
            );
            for part in &model.parts {
                let name = format!("{} / {}", model.name, part.material.name);
                assert_eq!(part.indices.len() % 3, 0, "{name}");
                assert!(
                    part.indices
                        .iter()
                        .all(|i| (*i as usize) < part.vertices.len()),
                    "{name}"
                );
                for v in &part.vertices {
                    let n = Vec3::from(v.normal);
                    assert!(
                        Vec3::from(v.position).is_finite()
                            && v.uv.iter().chain(&v.color).all(|c| c.is_finite()),
                        "{name}"
                    );
                    assert!(
                        (n.length() - 1.0).abs() < 2e-3,
                        "{name}: normal {n} at {:?}",
                        v.position
                    );
                    assert!(
                        v.color.iter().all(|c| (0.0..=8.0).contains(c)),
                        "{name}: {:?}",
                        v.color
                    );
                }
            }
            stored += triangles(model);
            drawn += triangles(model) * places.len();
        }
        println!(
            "{} models, {stored} stored and {drawn} placed triangles",
            scene().models.len()
        );
        assert!(stored < 1_600_000, "{stored}");
    }

    #[test]
    fn faces_agree_with_their_normals() {
        for (model, _) in &scene().models {
            for part in model
                .parts
                .iter()
                .filter(|p| p.material.shading != Shading::Foliage)
            {
                let mut against = 0usize;
                for t in part.indices.chunks_exact(3) {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| part.vertices[i as usize]);
                    let n = (Vec3::from(b.position) - Vec3::from(a.position))
                        .cross(Vec3::from(c.position) - Vec3::from(a.position));
                    let shading =
                        Vec3::from(a.normal) + Vec3::from(b.normal) + Vec3::from(c.normal);
                    against += (n.normalize_or_zero().dot(shading) < -0.6) as usize;
                }
                let share = against as f32 / (part.indices.len() / 3) as f32;
                assert!(
                    share < 0.02,
                    "{} / {}: {:.1} % inside out",
                    model.name,
                    part.material.name,
                    share * 100.0
                );
            }
        }
    }

    // The valley has its own mesh outside the ruins checked by Relief. A camera
    // below that mesh sees through its back faces but still sees the forest.
    #[test]
    fn valley_stays_below_the_prologue_floors() {
        let model = |name: &str| scene().models.iter().find(|(m, _)| m.name == name).unwrap();
        let (land, _) = model("valley");
        let (forest, trees) = model("woodland");
        let (center, radius) = forest.bounds();
        for floor in layout()
            .solids
            .iter()
            .filter(|s| s.look == Look::Floor && s.name != "aqueduct")
        {
            let Shape::Box(h) = floor.shape else { continue };
            let lo = floor.position - h;
            let hi = floor.position + h;
            let clear = |min: Vec3, max: Vec3| {
                max.x < lo.x || min.x > hi.x || max.z < lo.z || min.z > hi.z || max.y < lo.y
            };
            for part in &land.parts {
                for t in part.indices.as_chunks::<3>().0 {
                    let [a, b, c] = t.map(|i| Vec3::from(part.vertices[i as usize].position));
                    assert!(
                        clear(a.min(b).min(c), a.max(b).max(c)),
                        "terrain at {}: {a:?}",
                        floor.name
                    );
                }
            }
            for tree in trees {
                let p = tree.transform_point3(center);
                let r = Vec3::splat(radius * tree.y_axis.truncate().length());
                assert!(clear(p - r, p + r), "tree at {}: {p:?}", floor.name);
            }
        }
    }

    /// Triangles of the solid art above the play space, sorted into ground cells.
    struct Relief(HashMap<(i32, i32), Vec<[Vec3; 3]>>);

    impl Relief {
        fn new() -> Self {
            let mut cells: HashMap<(i32, i32), Vec<[Vec3; 3]>> = HashMap::new();
            for (model, places) in scene().models.iter().filter(|(m, _)| {
                m.name.starts_with("ruins_")
                    || m.name == "rain_floor"
                    || matches!(
                        m.name.as_str(),
                        "south_quarter"
                            | "quay_paving"
                            | "canal_parapet"
                            | "lantern_inn"
                            | "sea_houses"
                            | "clay_houses"
                            | "fruit_stall"
                            | "cloth_stall"
                            | "soup_kitchen"
                            | "loom"
                            | "vine_walk"
                            | "terrace_steps"
                            | "sundial"
                            | "south_lantern"
                            | "lemon_trees"
                    )
            }) {
                for transform in places {
                    for part in model.parts.iter().filter(|p| {
                        !matches!(p.material.shading, Shading::Foliage | Shading::Emissive)
                    }) {
                        for t in part.indices.chunks_exact(3) {
                            let t = [t[0], t[1], t[2]].map(|i| {
                                transform.transform_point3(Vec3::from(
                                    part.vertices[i as usize].position,
                                ))
                            });
                            let (min, max) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
                            for x in min.x.floor() as i32..=max.x.floor() as i32 {
                                for z in min.z.floor() as i32..=max.z.floor() as i32 {
                                    cells.entry((x, z)).or_default().push(t);
                                }
                            }
                        }
                    }
                }
            }
            Self(cells)
        }

        /// Heights at which the vertical line through `p` crosses the art, highest first.
        fn crossings(&self, p: Vec2) -> Vec<f32> {
            let mut out = Vec::new();
            for [a, b, c] in self
                .0
                .get(&(p.x.floor() as i32, p.y.floor() as i32))
                .into_iter()
                .flatten()
            {
                let flat = |v: &Vec3| Vec2::new(v.x, v.z);
                let (u, v, w) = (flat(b) - flat(a), flat(c) - flat(a), p - flat(a));
                let area = u.perp_dot(v);
                if area.abs() < 1e-9 {
                    continue;
                }
                let (s, t) = (w.perp_dot(v) / area, u.perp_dot(w) / area);
                if s >= 0.0 && t >= 0.0 && s + t <= 1.0 {
                    out.push(a.y + (b.y - a.y) * s + (c.y - a.y) * t);
                }
            }
            out.sort_by(|a, b| b.total_cmp(a));
            out
        }
    }

    fn covers(solid: &Solid, p: Vec2, margin: f32) -> bool {
        let q = solid.rotation.inverse() * (Vec3::new(p.x, solid.position.y, p.y) - solid.position);
        match solid.shape {
            Shape::Box(h) => q.x.abs() < h.x + margin && q.z.abs() < h.z + margin,
            Shape::Cylinder(radius, _) => Vec2::new(q.x, q.z).length() < radius + margin,
        }
    }

    /// The top seen at every sample of every floor must be the collider's, and nothing solid may
    /// hang where Silver's body passes unless a collider is there too.
    #[test]
    fn art_agrees_with_the_colliders() {
        let relief = Relief::new();
        let l = layout();
        let mut r = Rng::new(0x7E57);
        let (mut samples, mut wrong, mut intruding) = (0, Vec::new(), Vec::new());
        let mut check = |name: &str, p: Vec2, top: f32| {
            samples += 1;
            let heights = relief.crossings(p);
            // First surface below knee height.
            match heights.iter().find(|h| **h < top + 0.30) {
                Some(h) if (h - top).abs() <= 0.055 => {}
                other => wrong.push((name.to_owned(), p, other.map(|h| h - top))),
            }
            if let Some(h) = heights
                .iter()
                .find(|h| (top + 0.30..top + 2.1).contains(*h))
            {
                intruding.push((name.to_owned(), p, h - top));
            }
        };
        // The cradle of the pod has no collider: Silver lies in it.
        let cradle = |p: Vec2| {
            ((p - Vec2::new(l.pod.x, l.pod.z)) / Vec2::new(1.9, 1.6))
                .abs()
                .max_element()
                < 1.0
        };
        for solid in l
            .solids
            .iter()
            .filter(|s| matches!(s.look, Look::Floor | Look::RoundFloor | Look::Dais))
        {
            for _ in 0..500 {
                let (half, top) = match solid.shape {
                    Shape::Box(h) => (Vec2::new(h.x, h.z), solid.top()),
                    Shape::Cylinder(radius, _) => (Vec2::splat(radius), solid.top()),
                };
                let o = Vec2::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0)) * (half - 0.06);
                let p = Vec2::new(solid.position.x, solid.position.z) + o;
                let blocked = l.solids.iter().any(|s| {
                    let low = s.position.y - (s.top() - s.position.y);
                    !std::ptr::eq(s, solid)
                        && s.top() > top + 0.02
                        && low < top + 2.2
                        && covers(s, p, 0.14)
                });
                if covers(solid, p, -0.05) && !blocked && !cradle(p) {
                    check(solid.name, p, top);
                }
            }
        }
        for _ in 0..9000 {
            let p =
                terrain::CENTER + Vec2::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0)) * terrain::HALF;
            let blocked = l
                .solids
                .iter()
                .any(|s| covers(s, p, 0.25) && s.top() > garden::surface(p.x, p.y) + 0.02);
            // Rocks may sit on the rim, on the beach and under water.
            if terrain::rim(p.x, p.y) < 0.95 && terrain::lake(p.x, p.y) < -0.25 && !blocked {
                check("garden", p, garden::surface(p.x, p.y));
            }
        }
        println!(
            "{samples} samples, {} wrong, {} intruding",
            wrong.len(),
            intruding.len()
        );
        let limit = samples / 200;
        assert!(wrong.len() < limit, "{:?}", &wrong[..wrong.len().min(40)]);
        assert!(
            intruding.len() < limit,
            "{:?}",
            &intruding[..intruding.len().min(40)]
        );
    }

    #[test]
    fn same_scene_every_time() {
        let again = build();
        assert_eq!(again.grass.len(), scene().grass.len());
        assert_eq!(again.models.len(), scene().models.len());
        for ((a, p), (b, q)) in again.models.iter().zip(&scene().models) {
            assert!(a.name == b.name && p == q);
            for (a, b) in a.parts.iter().zip(&b.parts) {
                assert!(a.indices == b.indices, "{}", b.material.name);
                assert!(
                    a.vertices
                        .iter()
                        .zip(&b.vertices)
                        .all(|(a, b)| a.position == b.position && a.color == b.color)
                );
            }
        }
    }
}
