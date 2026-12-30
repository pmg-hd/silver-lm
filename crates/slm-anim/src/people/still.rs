//! Somebody who stays in one pose: sitting on a bench, leaning, asleep.

use glam::{Mat4, Vec3};
use slm_core::settings::PhysicsRate;
use slm_core::view::Expression;

use crate::asset::CharacterAsset;
use crate::clips::{Clip, ClipId, ClipLibrary, Retarget};
use crate::skeleton::Rig;
use crate::springs::{Frame, SpringEnv, Springs};

const STEP: f32 = 1.0 / 60.0;
/// More distance between cloth and legs than when standing, metres.
const KNEE_ROOM: f32 = 0.008;

/// The palette of `clip` at `time`, like [`CharacterAsset::clip_palette`], with hair and cloth
/// lying where they come to rest: the resident goes down from a standing pose, so that a skirt ends
/// up over the knees. Costs a few milliseconds; keep the result.
pub fn settled_palette(
    asset: &CharacterAsset,
    library: &ClipLibrary,
    clip: &Clip,
    time: f32,
) -> Vec<Mat4> {
    let skeleton = &asset.skeleton;
    let pelvis = asset.humanoid.pelvis;
    let retarget = Retarget::new(library, skeleton, &asset.humanoid);
    let frames = |clip: &Clip, time: f32| -> Vec<Frame> {
        let mut pose = skeleton.rest_pose(pelvis);
        retarget.sample(clip, time, false, &mut pose);
        let rig = Rig::new(skeleton, pelvis, pose);
        let frame = |i| Frame {
            position: rig.position(i),
            rotation: rig.rotation(i),
        };
        (0..skeleton.body_len).map(frame).collect()
    };
    let (up, down) = (frames(library.get(ClipId::Idle), 0.0), frames(clip, time));
    let env = SpringEnv {
        sword: None,
        wind: Vec3::ZERO,
        time: 0.0,
        water: f32::MIN,
        wetness: 0.0,
        rate: PhysicsRate::Full,
        floor: Some(0.0),
        cradle: None,
        carry: 1.0,
        weight: 1.0,
        settling: 0.0,
    };
    let layout = asset.springs.over_bent_knees(KNEE_ROOM, pelvis);
    let mut springs = Springs::default();
    // Standing, sitting down, coming to rest: 0.2, 1 and 1.3 seconds.
    for i in 0..150 {
        let t = ((i as f32 * STEP - 0.2) / 1.0).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        let now: Vec<Frame> = up.iter().zip(&down).map(|(a, b)| a.mix(b, t)).collect();
        springs.step(&layout, &asset.body.capsules, &now, &env, STEP);
    }

    let mut all = down.clone();
    for joint in &skeleton.joints[skeleton.body_len..] {
        let parent = all[joint.parent.unwrap_or(0)];
        all.push(Frame {
            position: parent.position + parent.rotation * joint.translation,
            rotation: parent.rotation * joint.rotation,
        });
    }
    for (joint, frame) in springs.bones(&layout, &down) {
        all[joint] = frame;
    }
    let mut palette: Vec<Mat4> = all
        .iter()
        .zip(&skeleton.joints)
        .map(|(f, j)| Mat4::from_rotation_translation(f.rotation, f.position) * j.inverse_bind)
        .collect();
    asset.face.append(&mut palette, &Expression::default());
    palette
}
