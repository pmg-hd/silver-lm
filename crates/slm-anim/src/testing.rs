//! Shared fixtures of the unit tests: the shipped clips and a stand-in character.

use std::sync::OnceLock;

use glam::{Quat, Vec3};
use slm_core::duet::{DuetId, DuetRole};
use slm_core::material::{Material, Shading};
use slm_core::mesh::{MeshPart, SkinnedVertex};
use slm_core::view::{ActorKind, ActorView, BodyState, Fx, LeapStyle, Loadout, Motion, Side};

use crate::asset::{CharacterAsset, SkinnedPart};
use crate::clips::ClipLibrary;
use crate::skeleton::{Joint, Skeleton};

/// The shipped clip library, loaded once.
pub fn library() -> &'static ClipLibrary {
    static LIBRARY: OnceLock<ClipLibrary> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        ClipLibrary::load().expect("assets/anims/clips.glb is part of the repository")
    })
}

/// The library skeleton with a few spring chains and a ring of vertices around every bone.
pub fn character() -> CharacterAsset {
    let source = &library().skeleton;
    let mut joints: Vec<Joint> = source.joints.clone();
    let mut chain = |name: &str, anchor: &str, root: Vec3, step: Vec3, count: usize| {
        let anchor = source.find(anchor).unwrap();
        let mut parent = anchor;
        let mut head = root;
        for n in 0..count {
            let bind = joints[parent].inverse_bind.inverse();
            let (_, rotation, _) = bind.to_scale_rotation_translation();
            let translation = joints[parent].inverse_bind.transform_point3(head);
            let global = bind * glam::Mat4::from_translation(translation);
            joints.push(Joint {
                name: format!("spring_{name}_{n}"),
                parent: Some(parent),
                translation,
                rotation: Quat::IDENTITY,
                inverse_bind: global.inverse(),
            });
            debug_assert!(rotation.is_finite());
            parent = joints.len() - 1;
            head += step;
        }
    };
    let head = source.joints[source.find("Head").unwrap()]
        .inverse_bind
        .inverse()
        .w_axis
        .truncate();
    let hips = source.joints[source.find("pelvis").unwrap()]
        .inverse_bind
        .inverse()
        .w_axis
        .truncate();
    for (side, x) in [("l", -1.0), ("r", 1.0)] {
        for strand in 0..2 {
            let root = head + Vec3::new(x * (0.10 + 0.02 * strand as f32), 0.12, 0.13);
            chain(
                &format!("hair_tail_{side}_{strand}"),
                "Head",
                root,
                Vec3::new(x * 0.012, -0.10, 0.02),
                9,
            );
        }
        for strand in 0..4 {
            let angle = 0.5 + strand as f32 * 0.5;
            let out = Vec3::new(x * angle.sin(), 0.0, -angle.cos());
            let step = out * 0.03 + Vec3::NEG_Y * 0.08;
            chain(
                &format!("skirt_{side}_{strand}"),
                "pelvis",
                hips + out * 0.15,
                step,
                4,
            );
        }
    }
    chain(
        "hair_front_0",
        "Head",
        head + Vec3::new(0.0, 0.17, -0.09),
        Vec3::new(0.0, -0.05, -0.012),
        2,
    );
    let (skeleton, _) = Skeleton::new(joints);

    let mut vertices = Vec::new();
    for (i, joint) in skeleton.joints.iter().enumerate() {
        let head = joint.inverse_bind.inverse().w_axis.truncate();
        for k in 0..16 {
            let angle = k as f32 / 16.0 * std::f32::consts::TAU;
            let normal = Vec3::new(angle.cos(), 0.0, angle.sin());
            vertices.push(SkinnedVertex {
                position: (head + normal * 0.05).into(),
                normal: normal.into(),
                joints: [i as u16, 0, 0, 0],
                weights: [1.0, 0.0, 0.0, 0.0],
                smooth_normal: normal.into(),
                uv: [0.0; 2],
                color: [1.0; 4],
            });
        }
    }
    let indices = (0..vertices.len() as u32 / 3 * 3).collect();
    let material = Material {
        shading: Shading::Skin,
        ..Material::default()
    };
    let mut parts = vec![SkinnedPart {
        mesh: MeshPart {
            vertices,
            indices,
            material,
        },
        morphs: Vec::new(),
    }];
    CharacterAsset::assemble("stand-in", skeleton, &mut parts).unwrap()
}

pub fn actor(kind: ActorKind) -> ActorView {
    ActorView {
        id: 3,
        kind,
        position: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        body: BodyState::default(),
        loadout: Loadout {
            has_sword: true,
            has_pistols: true,
            ..Loadout::default()
        },
        fx: Fx::default(),
    }
}

/// Every motion, with the parameters that select different code.
pub fn motions() -> Vec<Motion> {
    use Motion::*;
    vec![
        Ground,
        Crouch,
        JumpStart,
        Air,
        Land { hard: false },
        Land { hard: true },
        LandRoll,
        Slide,
        WallRun { side: Side::Left },
        WallRun { side: Side::Right },
        LedgeHang,
        LedgeClimb,
        Vault,
        Swing,
        Zip,
        Pull,
        Swim,
        Dive,
        Melee { step: 0 },
        Melee { step: 1 },
        Melee { step: 2 },
        Light { step: 0 },
        Light { step: 1 },
        Light { step: 2 },
        Light { step: 3 },
        Launcher,
        AirLight { step: 0 },
        AirLight { step: 1 },
        AirLight { step: 2 },
        Plunge,
        ParryStance,
        ParryDeflect,
        Dodge { dir: Vec3::NEG_Z },
        Dodge { dir: Vec3::Z },
        Dodge { dir: Vec3::X },
        Takedown,
        Hurt,
        Knockdown,
        Death,
        Wake,
        Interact,
        TakeSword,
        Drink,
        Dormant,
        EnemyAttack { variant: 0 },
        EnemyAttack { variant: 1 },
        EnemyAttack { variant: 2 },
        EnemyAttack { variant: 3 },
        EnemyAttack { variant: 4 },
        EnemyAim,
        Stagger,
        Juggled,
        Search,
        Talk,
        Leap {
            style: LeapStyle::Spin,
        },
        Leap {
            style: LeapStyle::Flip,
        },
        Leap {
            style: LeapStyle::Over,
        },
        Duet {
            id: DuetId::CounterBack,
            role: DuetRole::Lead,
        },
        Duet {
            id: DuetId::CounterBack,
            role: DuetRole::Partner,
        },
        Duet {
            id: DuetId::ThrowWhirl,
            role: DuetRole::Lead,
        },
        Duet {
            id: DuetId::ThrowWhirl,
            role: DuetRole::Partner,
        },
        Thrown,
    ]
}
