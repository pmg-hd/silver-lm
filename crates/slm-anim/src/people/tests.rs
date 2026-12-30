use std::f32::consts::TAU;
use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};
use serde_json::json;
use slm_core::material::{Material, Shading, Texture};
use slm_core::mesh::{MeshPart, SkinnedVertex};
use slm_core::people::{Folk, Look, Paint, Worn};
use slm_core::settings::PhysicsRate;
use slm_core::view::ActorKind;

use super::*;
use crate::asset::NamedMesh;
use crate::skeleton::Joint;
use crate::testing::{actor, library};
use crate::{AnimEnv, Animator, ClipId};

/// The library skeleton with the spring bones of the contract.
fn skeleton() -> Skeleton {
    let source = &library().skeleton;
    let mut joints: Vec<Joint> = source.joints[..source.body_len].to_vec();
    let mut chain = |name: &str, anchor: &str, root: Vec3, step: Vec3, count: usize| {
        let mut parent = source.find(anchor).unwrap();
        for n in 0..count {
            let head = joints[parent].inverse_bind.inverse();
            let at = root + step * n as f32;
            let translation = joints[parent].inverse_bind.transform_point3(at);
            joints.push(Joint {
                name: format!("spring_{name}_{}", n + 1),
                parent: Some(parent),
                translation,
                rotation: Quat::IDENTITY,
                inverse_bind: (head * Mat4::from_translation(translation)).inverse(),
            });
            parent = joints.len() - 1;
        }
    };
    let at = |bone: &str| place(source, bone);
    for (strand, x) in [("a", -0.05), ("b", 0.0), ("c", 0.05)] {
        let root = at("Head") + Vec3::new(x, 0.02, 0.11);
        chain(
            &format!("hair_back_{strand}"),
            "Head",
            root,
            Vec3::NEG_Y * 0.09,
            4,
        );
    }
    for strand in 0..8 {
        let angle = strand as f32 / 8.0 * TAU;
        let out = Vec3::new(angle.sin(), 0.0, -angle.cos());
        let step = out * 0.03 - Vec3::Y * 0.15;
        chain(
            &format!("coat_{strand}"),
            "pelvis",
            at("pelvis") + out * 0.16,
            step,
            4,
        );
    }
    Skeleton::new(joints).0
}

fn place(skeleton: &Skeleton, bone: &str) -> Vec3 {
    let joint = &skeleton.joints[skeleton.find(bone).unwrap()];
    joint.inverse_bind.inverse().w_axis.truncate()
}

fn texture() -> Arc<Texture> {
    Arc::new(Texture {
        width: 1,
        height: 1,
        rgba: vec![255; 4],
        srgb: true,
    })
}

struct Kit {
    skeleton: Skeleton,
    cloth: Arc<Texture>,
    face: Arc<Texture>,
}

impl Kit {
    fn material(&self, name: &str) -> Material {
        let (shading, map) = match name.split('_').next().unwrap() {
            "skin" => (Shading::Skin, None),
            "face" => (Shading::Face, Some(self.face.clone())),
            "hair" => (Shading::Hair, None),
            "cloth" => (Shading::Cloth, Some(self.cloth.clone())),
            _ => (Shading::Metal, None),
        };
        Material {
            name: name.to_owned(),
            shading,
            base_texture: map,
            outline: 0.0035,
            ..Default::default()
        }
    }

    /// A closed ring of quads around the line between two bones, carried by both.
    fn tube(&self, material: &str, from: &str, to: &str, radius: f32) -> SkinnedPart {
        let (a, b) = (place(&self.skeleton, from), place(&self.skeleton, to));
        let joints = [from, to].map(|b| self.skeleton.find(b).unwrap() as u16);
        let axis = (b - a).normalize_or(Vec3::Y);
        let (u, v) = axis.any_orthonormal_pair();
        const N: u32 = 16;
        const ROWS: u32 = 5;
        let vertices = (0..N * ROWS)
            .map(|i| {
                let angle = (i % N) as f32 / N as f32 * TAU;
                let t = (i / N) as f32 / (ROWS - 1) as f32;
                let normal = u * angle.cos() + v * angle.sin();
                SkinnedVertex {
                    position: (a.lerp(b, t) + normal * radius).into(),
                    normal: normal.into(),
                    smooth_normal: normal.into(),
                    uv: [0.0; 2],
                    color: [if material == "hair_main" { t } else { 1.0 }, 1.0, 1.0, 1.0],
                    joints: [joints[0], joints[1], 0, 0],
                    weights: [1.0 - t, t, 0.0, 0.0],
                }
            })
            .collect();
        let quad = |i: u32| {
            let (next, row) = ((i % N + 1) % N + i / N * N, N);
            [i, next, i + row, next, next + row, i + row]
        };
        SkinnedPart {
            mesh: MeshPart {
                vertices,
                indices: (0..N * (ROWS - 1)).flat_map(quad).collect(),
                material: self.material(material),
            },
            morphs: Vec::new(),
        }
    }

    fn skirt(&self) -> SkinnedPart {
        let mut all = self.tube("cloth_main", "spring_coat_0_1", "spring_coat_0_4", 0.02);
        for strand in 1..8 {
            let (a, b) = (
                format!("spring_coat_{strand}_1"),
                format!("spring_coat_{strand}_4"),
            );
            all = merge::merge(vec![all, self.tube("cloth_main", &a, &b, 0.02)], 1).remove(0);
        }
        // One triangle of cloth between the last strand and the first.
        let last = all.mesh.vertices.len() as u32 - 1;
        all.mesh.indices.extend([0, last, 1]);
        all
    }
}

/// Adds a morph target that pushes everything away from the axis of the body.
fn swell(mut part: SkinnedPart, shape: &str, amount: f32) -> SkinnedPart {
    let out = |v: &SkinnedVertex| Vec3::from(v.normal) * amount;
    let offsets = part.mesh.vertices.iter().map(out).collect();
    part.morphs.push((shape.to_owned(), offsets));
    part
}

fn mesh(name: &str, extras: serde_json::Value, parts: Vec<SkinnedPart>) -> NamedMesh {
    NamedMesh {
        name: name.to_owned(),
        extras: [extras, serde_json::Value::Null],
        parts,
    }
}

/// Twelve pieces on the skeleton of the game.
fn wardrobe() -> Wardrobe {
    let kit = Kit {
        skeleton: skeleton(),
        cloth: texture(),
        face: texture(),
    };
    let head = swell(
        kit.tube("face_head", "neck_01", "Head", 0.09),
        "blink",
        0.004,
    );
    let head = swell(swell(head, "face_round", 0.01), "blink+eyes_big", 0.002);
    let thighs = ["l", "r"].map(|s| {
        let leg = kit.tube(
            "skin_body",
            &format!("thigh_{s}"),
            &format!("calf_{s}"),
            0.07,
        );
        swell(leg, "heavy_f", 0.03)
    });
    let hem = |name: &str| kit.tube(name, "spine_01", "spine_03", 0.14);
    let meshes = vec![
        mesh("skin:thighs", json!({}), thighs.into()),
        mesh(
            "skin:chest",
            json!({}),
            vec![kit.tube("skin_body", "spine_02", "neck_01", 0.12)],
        ),
        mesh(
            "head",
            json!({}),
            vec![
                head,
                kit.tube("face_iris", "neck_01", "Head", 0.02),
                kit.tube("face_mouth", "neck_01", "Head", 0.01),
            ],
        ),
        mesh(
            "brows:soft",
            json!({}),
            vec![kit.tube("hair_main", "neck_01", "Head", 0.10)],
        ),
        mesh(
            "hair:short",
            json!({}),
            vec![kit.tube("hair_main", "neck_01", "Head", 0.11)],
        ),
        mesh(
            "hair:long",
            json!({"forbids": ["hat"]}),
            vec![kit.tube(
                "hair_main",
                "spring_hair_back_a_1",
                "spring_hair_back_a_2",
                0.03,
            )],
        ),
        mesh(
            "top:shirt",
            json!({"hides": "chest", "tags": "plain, sleeveless"}),
            vec![
                hem("cloth_main"),
                hem("cloth_second"),
                hem("cloth_leather"),
                hem("metal_trim"),
            ],
        ),
        mesh(
            "bottom:trousers",
            json!({"hides": ["thighs"], "tags": ["m"]}),
            vec![hem("cloth_main")],
        ),
        mesh(
            "bottom:skirt",
            json!({"tags": "[\"f\",\"long\"]"}),
            vec![kit.skirt()],
        ),
        mesh(
            "shoes:boots",
            json!({}),
            vec![kit.tube("cloth_leather", "calf_l", "foot_l", 0.05)],
        ),
        mesh("over:vest", json!({}), vec![hem("cloth_accent")]),
        mesh(
            "hat:straw",
            json!({}),
            vec![kit.tube("cloth_main", "neck_01", "Head", 0.2)],
        ),
    ];
    let shapes = json!({
        "male": {"Head": [0.0, 0.10, 0.0], "neck_01": [0.0, 0.08, 0.01], "upperarm_l": [0.02, 0.0, 0.0]},
    });
    Wardrobe::new(kit.skeleton, &json!({"shapes": shapes.to_string()}), meshes).unwrap()
}

fn look(pieces: &[&str]) -> Look {
    let colours = [0x3060c0, 0xf0f0e0, 0xc04030].map(Paint::hex);
    let [main, second, accent] = colours;
    Look {
        brows: "soft".into(),
        hair: "short".into(),
        worn: pieces
            .iter()
            .map(|p| Worn::new(p, main, second, accent))
            .collect(),
        ..Look::default()
    }
}

fn healthy(asset: &CharacterAsset) {
    let joints = asset.model.joint_count;
    assert!((1..=MAX_DRAWS).contains(&asset.model.parts.len()));
    for part in &asset.model.parts {
        assert!(
            part.indices
                .iter()
                .all(|&i| (i as usize) < part.vertices.len())
        );
        for v in &part.vertices {
            let floats = v
                .position
                .iter()
                .chain(&v.normal)
                .chain(&v.smooth_normal)
                .chain(&v.color);
            assert!(floats.chain(&v.weights).all(|f| f.is_finite()));
            assert!(
                (v.weights.iter().sum::<f32>() - 1.0).abs() < 1e-3,
                "{:?}",
                v.weights
            );
            assert!((Vec3::from(v.normal).length() - 1.0).abs() < 1e-3);
            for (joint, weight) in v.joints.iter().zip(v.weights) {
                assert!((*joint as usize) < joints && weight >= 0.0);
            }
        }
    }
}

fn material(asset: &CharacterAsset, shading: Shading) -> Vec<&MeshPart<SkinnedVertex>> {
    asset
        .model
        .parts
        .iter()
        .filter(|p| p.material.shading == shading)
        .collect()
}

#[test]
fn dressing_merges_tints_and_hides() {
    let wardrobe = wardrobe();
    let asset = wardrobe
        .dress(&look(&["top:shirt", "bottom:trousers", "shoes:boots"]))
        .unwrap();
    healthy(&asset);
    // Face, hair, cloth with its leather, metal.
    assert_eq!(asset.model.parts.len(), 4);
    let cloth = material(&asset, Shading::Cloth)[0];
    assert!(
        cloth
            .vertices
            .iter()
            .any(|v| v.color[..3] == Paint::hex(0x3060c0).linear())
    );
    assert!(
        cloth
            .vertices
            .iter()
            .any(|v| v.color[..3] == Look::default().leather.linear())
    );
    // Both regions of skin are covered.
    assert!(material(&asset, Shading::Skin).is_empty());
    let asset = wardrobe
        .dress(&look(&["top:shirt", "bottom:skirt"]))
        .unwrap();
    assert_eq!(material(&asset, Shading::Skin)[0].vertices.len(), 2 * 80);
}

#[test]
fn hair_runs_from_root_to_tip() {
    let look = Look {
        hair_root: Paint::hex(0x202020),
        hair_tip: Paint::hex(0x40c0f0),
        brows: String::new(),
        ..look(&[])
    };
    let asset = wardrobe().dress(&look).unwrap();
    let hair = &material(&asset, Shading::Hair)[0].vertices;
    let near = |a: [f32; 4], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
    assert!(near(hair[0].color, look.hair_root.linear()));
    assert!(near(hair[79].color, look.hair_tip.linear()));

    // The channel of the gradient is not a colour: brows are one darker shade of the hair.
    let gold = Look {
        hair_root: Paint::hex(0xf0d0a0),
        hair: String::new(),
        brows: "soft".into(),
        ..look
    };
    let asset = wardrobe().dress(&gold).unwrap();
    let brows = &material(&asset, Shading::Hair)[0].vertices;
    let [r, g, b, _] = brows[0].color;
    assert!(r > g && g > b && r < gold.hair_root.linear()[0]);
    assert_eq!(brows[0].color, brows[79].color);
}

#[test]
fn residents_share_their_textures() {
    let wardrobe = wardrobe();
    let map = |look: &Look| {
        let asset = wardrobe.dress(look).unwrap();
        material(&asset, Shading::Cloth)[0]
            .material
            .base_texture
            .clone()
            .unwrap()
    };
    let other = Look {
        male: 1.0,
        ..look(&["over:vest"])
    };
    assert!(Arc::ptr_eq(&map(&look(&["top:shirt"])), &map(&other)));
}

#[test]
fn shapes_move_vertices_and_joints() {
    let wardrobe = wardrobe();
    let base = wardrobe.dress(&look(&["bottom:skirt"])).unwrap();
    let skirted = |change: &dyn Fn(&mut Look)| {
        let mut look = look(&["bottom:skirt"]);
        change(&mut look);
        let asset = wardrobe.dress(&look).unwrap();
        healthy(&asset);
        asset
    };
    let heavy = skirted(&|l| l.heavy = 1.0);
    let skins = [&base, &heavy].map(|a| &material(a, Shading::Skin)[0].vertices);
    let thigh = skins[0].iter().zip(skins[1]).take(80);
    for (a, b) in thigh {
        let moved = Vec3::from(b.position) - Vec3::from(a.position);
        assert!((moved.length() - 0.03).abs() < 1e-4);
        assert!(moved.normalize().dot(b.normal.into()) > 0.99);
    }

    let tall = skirted(&|l| (l.male, l.height) = (1.0, 1.05));
    let head = |a: &CharacterAsset| place(&a.skeleton, "Head");
    let expected = (head(&base) + Vec3::Y * 0.10) * 1.05;
    assert!(head(&tall).distance(expected) < 1e-4);
    // The rest pose agrees with the bind pose, and no bone turned.
    let rig = crate::skeleton::Rig::new(
        &tall.skeleton,
        tall.humanoid.pelvis,
        tall.skeleton.rest_pose(tall.humanoid.pelvis),
    );
    for i in 0..tall.skeleton.body_len {
        let joint = &tall.skeleton.joints[i];
        let bind = joint.inverse_bind.inverse();
        assert!(
            rig.position(i).distance(bind.w_axis.truncate()) < 1e-3,
            "{}",
            joint.name
        );
        assert!(
            rig.rotation(i)
                .angle_between(base.skeleton.joints[i].rotation)
                .is_finite()
        );
        assert!(joint.rotation.dot(base.skeleton.joints[i].rotation).abs() > 0.99999);
    }
}

#[test]
fn expressions_follow_the_shape_of_the_face() {
    let wardrobe = wardrobe();
    let reach = |eyes_big: f32| {
        let mut look = look(&[]);
        look.face.eyes_big = eyes_big;
        let asset = wardrobe.dress(&look).unwrap();
        let mut palette = vec![Mat4::IDENTITY; asset.skeleton.joint_count()];
        let blink = slm_core::view::Expression {
            blink: 1.0,
            ..Default::default()
        };
        asset.face.append(&mut palette, &blink);
        // The first ring belongs to the neck and stays with it, the last one to the head.
        let face = &material(&asset, Shading::Face)[0].vertices;
        assert_eq!(face[0].joints[0] as usize, asset.humanoid.neck);
        let v = &face[64];
        let skin = |i: usize| {
            palette[v.joints[i] as usize].transform_point3(v.position.into()) * v.weights[i]
        };
        (0..4).map(skin).sum::<Vec3>().distance(v.position.into())
    };
    assert!((reach(0.0) - 0.004).abs() < 6e-4, "{}", reach(0.0));
    assert!((reach(1.0) - 0.006).abs() < 9e-4, "{}", reach(1.0));
}

#[test]
fn only_springs_in_use_stay() {
    let wardrobe = wardrobe();
    let springs = |look: &Look| {
        let asset = wardrobe.dress(look).unwrap();
        healthy(&asset);
        let joints = asset.skeleton.joints[asset.skeleton.body_len..].iter();
        joints.map(|j| j.name.clone()).collect::<Vec<_>>()
    };
    assert!(springs(&look(&["bottom:trousers"])).is_empty());
    let long = Look {
        hair: "long".into(),
        ..look(&["bottom:trousers"])
    };
    assert_eq!(
        springs(&long),
        ["spring_hair_back_a_1", "spring_hair_back_a_2"]
    );
    assert_eq!(springs(&look(&["bottom:skirt"])).len(), 32);
}

#[test]
fn missing_pieces_and_odd_numbers_are_named() {
    let wardrobe = wardrobe();
    let error = |look: &Look| wardrobe.dress(look).err().unwrap().to_string();
    let text = error(&look(&["top:shrit"]));
    assert!(
        text.contains("top:shrit") && text.contains("top:shirt"),
        "{text}"
    );
    assert!(
        error(&Look {
            heavy: f32::NAN,
            ..look(&[])
        })
        .contains("heavy")
    );
    assert!(
        error(&Look {
            height: 0.0,
            ..look(&[])
        })
        .contains("height")
    );
    // Leaving everything out is odd, not wrong.
    healthy(&wardrobe.dress(&Look::default()).unwrap());
}

#[test]
fn many_residents_grow_dress_and_walk() {
    let wardrobe = wardrobe();
    let mut people = std::collections::HashSet::new();
    for seed in 0..60 {
        let look = Look::grow(seed, &Folk::default(), wardrobe.catalogue());
        let asset = wardrobe.dress(&look).unwrap();
        healthy(&asset);
        let vertices = asset.model.parts.iter().flat_map(|p| &p.vertices);
        let person: Vec<_> = vertices.map(bits).collect();
        assert!(people.insert(person), "resident {seed} has a twin");
        let again = wardrobe.dress(&look).unwrap();
        for (a, b) in asset.model.parts.iter().zip(&again.model.parts) {
            assert!(a.vertices.iter().map(bits).eq(b.vertices.iter().map(bits)));
            assert_eq!(a.indices, b.indices);
        }

        let mut animator = Animator::new(&asset, library());
        let mut view = actor(ActorKind::Silver);
        for frame in 0..40 {
            view.position.z -= 1.4 / 60.0;
            view.body.velocity = Vec3::NEG_Z * 1.4;
            let env = AnimEnv {
                wind: Vec3::X,
                time: frame as f32 / 60.0,
                underwater: false,
                physics: PhysicsRate::Full,
                ground: &|_| Some((0.0, Vec3::Y)),
                partner: None,
            };
            animator.update(&asset, library(), &view, &env, 1.0 / 60.0);
        }
        assert_eq!(animator.palette().len(), asset.model.joint_count);
        assert!(animator.palette().iter().all(|m| m.is_finite()));
    }
}

fn bits(v: &SkinnedVertex) -> [u32; 13] {
    let floats = v.position.iter().chain(&v.normal);
    let mut floats = floats.chain(&v.color[..3]).chain(&v.weights);
    std::array::from_fn(|_| floats.next().unwrap().to_bits())
}

#[test]
fn hair_and_skirt_swing_and_come_to_rest() {
    let long = Look {
        hair: "long".into(),
        ..look(&["bottom:skirt"])
    };
    let asset = wardrobe().dress(&long).unwrap();
    let bones = asset.skeleton.body_len..asset.skeleton.joint_count();
    let mut animator = Animator::new(&asset, library());
    let mut view = actor(ActorKind::Silver);
    // How far every loose bone is from where it hangs at rest, seen from the body.
    let mut live = |speed: f32, seconds: f32| {
        for _ in 0..(seconds * 60.0) as u32 {
            view.body.velocity = Vec3::NEG_Z * speed;
            view.position += view.body.velocity / 60.0;
            let env = AnimEnv {
                wind: Vec3::ZERO,
                time: 0.0,
                underwater: false,
                physics: PhysicsRate::Full,
                ground: &|_| Some((0.0, Vec3::Y)),
                partner: None,
            };
            animator.update(&asset, library(), &view, &env, 1.0 / 60.0);
        }
        let palette = animator.palette();
        let sway = |i: usize| {
            let bind = asset.skeleton.joints[i].inverse_bind.inverse();
            let (_, turned, _) = palette[i].to_scale_rotation_translation();
            (turned * bind.y_axis.truncate()).angle_between(bind.y_axis.truncate())
        };
        bones.clone().map(sway).collect::<Vec<f32>>()
    };
    let still = live(0.0, 2.0);
    // Hair first; the skirt also moves with the legs of whoever shifts their weight.
    let change = |now: &[f32], bones: std::ops::Range<usize>| {
        let apart = now[bones.clone()].iter().zip(&still[bones]);
        apart.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    };
    let running = live(4.0, 1.0);
    assert!(change(&running, 0..2) > 0.1 && change(&running, 2..34) > 0.1);
    let settled = live(0.0, 3.0);
    assert!(change(&settled, 0..2) < 0.05, "{still:.2?} {settled:.2?}");
    assert!(change(&settled, 2..34) < 0.4, "{still:.2?} {settled:.2?}");
}

#[test]
fn cloth_settles_around_a_held_pose() {
    let asset = wardrobe().dress(&look(&["bottom:skirt"])).unwrap();
    let clip = library().get(ClipId::CrouchIdle);
    let held = settled_palette(&asset, library(), clip, 0.0);
    let stiff = asset.clip_palette(library(), clip, 0.0);
    assert_eq!(held.len(), stiff.len());
    assert!(held.iter().all(|m| m.is_finite()));
    let body = asset.skeleton.body_len;
    let apart = |range: std::ops::Range<usize>| {
        let pairs = held[range.clone()].iter().zip(&stiff[range]);
        pairs.filter(|(a, b)| !a.abs_diff_eq(**b, 1e-3)).count()
    };
    assert_eq!(apart(0..body), 0, "the body keeps the pose of the clip");
    assert!(apart(body..asset.skeleton.joint_count()) > 0);
}

#[test]
fn named_residents_ink_preserves_unlined_edges_and_rejects_invalid_widths() {
    let wardrobe = Wardrobe::load().unwrap();
    let mut look = Look::default();
    let bare = wardrobe.dress(&look).unwrap();
    look.ink_gain = 1.25;
    let inked = wardrobe.dress(&look).unwrap();
    let mut outlined = 0;
    for (a, b) in bare.model.parts.iter().zip(&inked.model.parts) {
        for (v, w) in a.vertices.iter().zip(&b.vertices) {
            assert_eq!(&v.color[..3], &w.color[..3]);
            assert!((w.color[3] - v.color[3] * 2.25).abs() < 1e-5);
            outlined += usize::from(w.color[3] > v.color[3]);
        }
    }
    assert!(outlined > 0);
    for value in [-1., 2.1, f32::NAN] {
        look.ink_gain = value;
        assert!(wardrobe.dress(&look).is_err());
    }
}

#[test]
fn named_residents_lashes_follow_the_lids_without_changing_the_draw_count() {
    let wardrobe = Wardrobe::load().unwrap();
    let mut look = Look::default();
    let bare = wardrobe.dress(&look).unwrap();
    look.lash_length = 1.0;
    let inked = wardrobe.dress(&look).unwrap();
    healthy(&inked);
    assert_eq!(inked.model.parts.len(), bare.model.parts.len());
    let count = |asset: &CharacterAsset| {
        asset
            .model
            .parts
            .iter()
            .map(|p| p.indices.len())
            .sum::<usize>()
    };
    assert_eq!(count(&inked), count(&bare) + 4 * 3);
    for length in [-0.1, 1.1, f32::NAN] {
        look.lash_length = length;
        assert!(wardrobe.dress(&look).is_err());
    }
}

#[test]
fn named_residents_gaze_and_expression_stay_in_range() {
    let wardrobe = Wardrobe::load().unwrap();
    for (rest_smile, gaze) in [(0.85, [0., 0.]), (0., [-1.2, 0.]), (0., [0., f32::NAN])] {
        let look = Look { rest_smile, gaze: Some(gaze), ..Default::default() };
        assert!(wardrobe.dress(&look).is_err());
    }
    let look = Look { rest_smile: 0.65, gaze: Some([1., 1.]), ..Default::default() };
    healthy(&wardrobe.dress(&look).unwrap());
}

#[test]
fn named_residents_lip_colour_stays_at_the_mouth() {
    let wardrobe = Wardrobe::load().unwrap();
    let look = Look::default();
    let bare = wardrobe.dress(&look).unwrap();
    let coloured = wardrobe.dress(&Look {
        lip_tint: Some(slm_core::people::Paint::hex(0xcf4937)),
        ..look
    }).unwrap();
    let head = place(&bare.skeleton, "Head");
    let mut count = 0;
    for (a, b) in bare.model.parts.iter().zip(&coloured.model.parts) {
        for (v, w) in a.vertices.iter().zip(&b.vertices) {
            if v.color != w.color {
                let offset = Vec3::from(v.position) - head;
                assert!(offset.x.abs() < 0.022 && offset.y.abs() < 0.017, "{offset:?}");
                count += 1;
            }
        }
    }
    assert!(count > 10, "the lip tint must be visible on both lips");
}

#[test]
fn named_residents_have_their_own_outfits_and_stay_in_budget() {
    let wardrobe = Wardrobe::load().unwrap();
    let catalogue = wardrobe.catalogue();
    for (key, recipe) in [
        ("iria", include_str!("../../../../assets/models/people/iria.ron")),
        ("mara", include_str!("../../../../assets/models/people/mara.ron")),
        ("teo", include_str!("../../../../assets/models/people/teo.ron")),
        ("alba", include_str!("../../../../assets/models/people/alba.ron")),
        ("ines", include_str!("../../../../assets/models/people/ines.ron")),
    ] {
        let [look]: [Look; 1] = slm_core::people::read_looks(recipe).unwrap().try_into().unwrap();
        let problems = catalogue.problems(&look);
        assert!(problems.is_empty(), "{key}: {problems:?}");
        let mut kinds = Vec::new();
        for name in look.pieces() {
            let piece = catalogue.find(&name).unwrap();
            if piece.has("signature") {
                let (kind, owner) = name.split_once(':').unwrap();
                assert_eq!(owner.split('_').next(), Some(key), "{name} on {key}");
                kinds.push(kind.to_owned());
            }
        }
        let has = |kind| kinds.iter().any(|s| s == kind);
        assert!(has("hair") && has("extra") && (has("top") || has("dress")), "{key}: {kinds:?}");
        assert!(look.iris_lower.is_some_and(|lower| lower != look.iris), "{key}");
        let asset = wardrobe.dress(&look).unwrap();
        healthy(&asset);
        assert!(asset.model.parts.len() <= 10, "{key}");
        assert!(asset.model.parts.iter().map(|p| p.indices.len()/3).sum::<usize>() <= 80_000, "{key}");
    }
}

/// Sixty residents of the shipped kit, as the game would meet them.
#[test]
fn the_shipped_kit_dresses_everybody() {
    const MOST_TRIANGLES: usize = 80_000;
    let wardrobe = Wardrobe::load().unwrap();
    let kinds = |kind: &str| wardrobe.catalogue().of_kind(kind).count();
    for (kind, least) in [
        ("hair", 14),
        ("top", 8),
        ("dress", 4),
        ("bottom", 8),
        ("shoes", 5),
    ] {
        assert!(kinds(kind) >= least, "{} of {kind}", kinds(kind));
    }
    let mut spent = Vec::new();
    for seed in 0..60u64 {
        let folk = Folk::named(Folk::NAMES[seed as usize % Folk::NAMES.len()]).unwrap();
        let look = Look::grow(seed, &folk, wardrobe.catalogue());
        let who = format!("{} {seed}: {:?}", folk.name, look.pieces());
        for name in look.pieces() {
            assert!(!wardrobe.catalogue().find(&name).unwrap().has("signature"), "{who}");
        }
        let problems = wardrobe.catalogue().problems(&look);
        assert!(problems.is_empty(), "{who}: {problems:?}");
        let has = |kind: &str| look.pieces().iter().any(|p| p.starts_with(kind));
        assert!(has("dress:") || has("top:") && has("bottom:"), "{who}");
        assert!(has("hair:") && has("brows:") && has("shoes:"), "{who}");

        let started = std::time::Instant::now();
        let asset = wardrobe.dress(&look).unwrap();
        spent.push(started.elapsed().as_secs_f32());
        healthy(&asset);
        let triangles: usize = asset.model.parts.iter().map(|p| p.indices.len() / 3).sum();
        assert!(triangles <= MOST_TRIANGLES, "{triangles} triangles, {who}");

        let mut animator = Animator::new(&asset, library());
        let view = actor(ActorKind::Silver);
        for frame in 0..30 {
            let env = AnimEnv {
                wind: Vec3::X,
                time: frame as f32 / 60.0,
                underwater: false,
                physics: PhysicsRate::Full,
                ground: &|_| Some((0.0, Vec3::Y)),
                partner: None,
            };
            animator.update(&asset, library(), &view, &env, 1.0 / 60.0);
        }
        let (low, high) = bounds(&asset, animator.palette(), view.position);
        assert!(low.is_finite() && high.is_finite(), "{who}");
        // Shoes touch the ground and nothing hangs below it.
        assert!((-0.03..0.03).contains(&low.y), "soles at {}, {who}", low.y);
        assert!((1.4..2.25).contains(&high.y), "{} m tall, {who}", high.y);
        let wide = low.x.abs().max(high.x).max(low.z.abs()).max(high.z);
        assert!(wide < 0.9, "{wide} m to a side, {who}");
    }
    // The median, because other tests run at the same time. Generous for a debug build.
    spent.sort_by(f32::total_cmp);
    assert!(spent[30] < 0.5, "dressing takes {} s", spent[30]);
}

/// Corners of the box around a posed resident who stands on `place`.
fn bounds(asset: &CharacterAsset, palette: &[Mat4], place: Vec3) -> (Vec3, Vec3) {
    let vertices = asset.model.parts.iter().flat_map(|p| &p.vertices);
    let posed = vertices.map(|v| {
        let of = |k: usize| palette[v.joints[k] as usize].transform_point3(v.position.into());
        (0..4).map(|k| of(k) * v.weights[k]).sum::<Vec3>() - place
    });
    posed.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| {
        // `min` and `max` would swallow a NaN.
        assert!(p.is_finite());
        (low.min(p), high.max(p))
    })
}
