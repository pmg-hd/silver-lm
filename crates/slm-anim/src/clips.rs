//! Motion clips shared by every humanoid and their retargeting.

use std::collections::HashMap;

use anyhow::{Context, Result, anyhow, bail};
use glam::{Mat4, Quat, Vec3};
use gltf::animation::util::ReadOutputs;

use crate::gait::Cycle;
use crate::skeleton::{Humanoid, Joint, LEFT, Pose, RIGHT, Skeleton, nlerp};

macro_rules! clip_ids {
    ($($id:ident = $name:literal,)*) => {
        /// Clips the animator plays, named after the source library.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum ClipId { $($id,)* }

        impl ClipId {
            pub const ALL: &'static [ClipId] = &[$(ClipId::$id,)*];

            pub fn name(self) -> &'static str {
                match self { $(ClipId::$id => $name,)* }
            }
        }
    };
}

clip_ids! {
    // Locomotion
    Idle = "Idle_Loop",
    Walk = "Walk_Loop",
    WalkFormal = "Walk_Formal_Loop",
    Jog = "Jog_Fwd_Loop",
    Sprint = "Sprint_Loop",
    CrouchIdle = "Crouch_Idle_Loop",
    CrouchWalk = "Crouch_Fwd_Loop",
    // Traversal
    JumpLoop = "Jump_Loop",
    NinjaStart = "NinjaJump_Start",
    NinjaLand = "NinjaJump_Land",
    Roll = "Roll",
    SlideStart = "Slide_Start",
    SlideLoop = "Slide_Loop",
    SlideExit = "Slide_Exit",
    ClimbUp = "ClimbUp_1m",
    SwimIdle = "Swim_Idle_Loop",
    SwimForward = "Swim_Fwd_Loop",
    // Combat
    SwordIdle = "Sword_Idle",
    SwordAttack = "Sword_Attack",
    SwordBlock = "Sword_Block",
    SwordDash = "Sword_Dash",
    SwordA = "Sword_Regular_A",
    SwordARecover = "Sword_Regular_A_Rec",
    SwordB = "Sword_Regular_B",
    SwordBRecover = "Sword_Regular_B_Rec",
    SwordC = "Sword_Regular_C",
    SwordHeavy = "Sword_Heavy_Combo",
    ShieldDash = "Shield_Dash",
    ShieldBreak = "Idle_Shield_Break",
    Hook = "Melee_Hook",
    HookRecover = "Melee_Hook_Rec",
    HitChest = "Hit_Chest",
    HitHead = "Hit_Head",
    Knockback = "Hit_Knockback",
    Death = "Death01",
    // Story
    LayToIdle = "LayToIdle",
    Interact = "Interact",
    FoldArms = "Idle_FoldArms_Loop",
    Talking = "Idle_Talking_Loop",
}

/// One clip resampled on a uniform grid: `frames * bones` rotations.
pub struct Clip {
    pub name: String,
    pub duration: f32,
    frames: usize,
    rotations: Vec<Quat>,
    pelvis: Vec<Vec3>,
}

/// All motion clips, shared by every humanoid.
pub struct ClipLibrary {
    pub(crate) skeleton: Skeleton,
    pub(crate) humanoid: Humanoid,
    clips: Vec<Clip>,
    by_name: HashMap<String, usize>,
    cycles: Vec<(ClipId, Cycle)>,
}

impl ClipLibrary {
    /// Reads `assets/anims/clips.glb`.
    pub fn load() -> Result<Self> {
        let bytes = slm_core::assets::read_bytes("anims/clips.glb")?;
        Self::from_glb(&bytes).context("loading anims/clips.glb")
    }

    pub fn from_glb(bytes: &[u8]) -> Result<Self> {
        let file = gltf::Gltf::from_slice(bytes)?;
        let blob = file
            .blob
            .as_deref()
            .context("the file has no binary chunk")?;
        let scene = file
            .default_scene()
            .or_else(|| file.scenes().next())
            .context("the file has no scene")?;
        let mut joints = Vec::new();
        let mut joint_of_node = HashMap::new();
        for root in scene.nodes() {
            collect_joints(&root, None, &mut joints, &mut joint_of_node)?;
        }
        let (skeleton, new_index) = Skeleton::new(joints);
        joint_of_node.values_mut().for_each(|j| *j = new_index[*j]);
        let humanoid = Humanoid::new(&skeleton)?;
        let clips: Vec<Clip> = file
            .animations()
            .map(|a| {
                let name = a.name().unwrap_or_default().to_owned();
                read_clip(&a, blob, &skeleton, humanoid.pelvis, &joint_of_node)
                    .with_context(|| format!("clip {name:?}"))
            })
            .collect::<Result<_>>()?;
        let by_name = clips
            .iter()
            .enumerate()
            .map(|(i, c)| (c.name.clone(), i))
            .collect();
        let mut library = Self {
            skeleton,
            humanoid,
            clips,
            by_name,
            cycles: Vec::new(),
        };
        for id in ClipId::ALL {
            library
                .find(id.name())
                .ok_or_else(|| anyhow!("there is no clip named {:?}", id.name()))?;
        }
        let cyclic = [
            ClipId::Walk,
            ClipId::WalkFormal,
            ClipId::Jog,
            ClipId::Sprint,
            ClipId::CrouchWalk,
        ];
        library.cycles = cyclic.map(|id| (id, Cycle::measure(&library, id))).to_vec();
        Ok(library)
    }

    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    pub fn find(&self, name: &str) -> Option<&Clip> {
        self.by_name.get(name).map(|&i| &self.clips[i])
    }

    /// Clip by identifier. The constructor guarantees that all of them exist.
    pub fn get(&self, id: ClipId) -> &Clip {
        &self.clips[self.by_name[id.name()]]
    }

    /// Footfall data of a locomotion clip.
    pub(crate) fn cycle(&self, id: ClipId) -> &Cycle {
        let found = self.cycles.iter().find(|(c, _)| *c == id);
        &found.expect("only locomotion clips have a cycle").1
    }
}

fn collect_joints(
    node: &gltf::Node<'_>,
    parent: Option<usize>,
    joints: &mut Vec<Joint>,
    joint_of_node: &mut HashMap<usize, usize>,
) -> Result<()> {
    let (translation, rotation, _) = node.transform().decomposed();
    let mut rotation = Quat::from_array(rotation).normalize();
    let mut translation = Vec3::from(translation);
    if parent.is_none() {
        rotation = crate::asset::FILE_TO_ENGINE * rotation;
        translation = crate::asset::FILE_TO_ENGINE * translation;
    }
    let local = Mat4::from_rotation_translation(rotation, translation);
    let global = parent.map_or(local, |p| joints[p].inverse_bind.inverse() * local);
    let index = joints.len();
    let name = node.name().context("a bone has no name")?.to_owned();
    joints.push(Joint {
        name,
        parent,
        translation,
        rotation,
        inverse_bind: global.inverse(),
    });
    joint_of_node.insert(node.index(), index);
    for child in node.children() {
        collect_joints(&child, Some(index), joints, joint_of_node)?;
    }
    Ok(())
}

/// Sampling density in memory; the file may use fewer keys.
const RATE: f32 = 30.0;

fn read_clip(
    animation: &gltf::Animation<'_>,
    blob: &[u8],
    skeleton: &Skeleton,
    pelvis_joint: usize,
    joint_of_node: &HashMap<usize, usize>,
) -> Result<Clip> {
    struct Track<T> {
        joint: usize,
        times: Vec<f32>,
        values: Vec<T>,
    }
    let mut rotation_tracks: Vec<Track<Quat>> = Vec::new();
    let mut pelvis_track: Option<Track<Vec3>> = None;
    let mut duration = 0.0f32;
    for channel in animation.channels() {
        let joint = joint_of_node[&channel.target().node().index()];
        let reader = channel.reader(|_| Some(blob));
        let times: Vec<f32> = reader
            .read_inputs()
            .context("a sampler has no input")?
            .collect();
        duration = times.last().copied().unwrap_or(0.0).max(duration);
        match reader.read_outputs().context("a sampler has no output")? {
            ReadOutputs::Rotations(values) => {
                let values = values
                    .into_f32()
                    .map(|q| Quat::from_array(q).normalize())
                    .collect();
                rotation_tracks.push(Track {
                    joint,
                    times,
                    values,
                });
            }
            ReadOutputs::Translations(values) if joint == pelvis_joint => {
                pelvis_track = Some(Track {
                    joint,
                    times,
                    values: values.map(Vec3::from).collect(),
                });
            }
            _ => bail!("only rotations and the pelvis translation are supported"),
        }
    }
    let frames = (duration * RATE).round().max(1.0) as usize + 1;
    let bones = skeleton.body_len;
    let mut rotations = Vec::with_capacity(frames * bones);
    for _ in 0..frames {
        rotations.extend(skeleton.joints.iter().map(|j| j.rotation));
    }
    let time_of = |frame: usize| duration * frame as f32 / (frames - 1) as f32;
    for track in &rotation_tracks {
        for frame in 0..frames {
            let (i, t) = locate(&track.times, time_of(frame));
            let next = (i + 1).min(track.values.len() - 1);
            rotations[frame * bones + track.joint] = track.values[i].slerp(track.values[next], t);
        }
    }
    let pelvis = (0..frames)
        .map(|frame| match &pelvis_track {
            Some(track) => {
                let (i, t) = locate(&track.times, time_of(frame));
                track.values[i].lerp(track.values[(i + 1).min(track.values.len() - 1)], t)
            }
            None => skeleton.joints[pelvis_joint].translation,
        })
        .collect();
    Ok(Clip {
        name: animation.name().unwrap_or_default().to_owned(),
        duration,
        frames,
        rotations,
        pelvis,
    })
}

/// Key interval holding `time` and the position inside it.
fn locate(times: &[f32], time: f32) -> (usize, f32) {
    let i = times.partition_point(|&t| t <= time).saturating_sub(1);
    match times.get(i + 1) {
        Some(&next) if next > times[i] => {
            (i, ((time - times[i]) / (next - times[i])).clamp(0.0, 1.0))
        }
        _ => (i, 0.0),
    }
}

/// Maps library poses onto one character.
#[derive(Clone, Debug)]
pub struct Retarget {
    joint_of_bone: Vec<Option<usize>>,
    /// Leg length ratio, character over library.
    pub scale: f32,
    /// How much higher the ankles of this character sit (heels), in metres.
    pub heel: f32,
    library_ankle: f32,
    ankle: f32,
}

impl Retarget {
    pub fn new(library: &ClipLibrary, skeleton: &Skeleton, humanoid: &Humanoid) -> Self {
        let leg = |s: &Skeleton, h: &Humanoid| {
            s.joints[h.calf[LEFT]].translation.length()
                + s.joints[h.foot[LEFT]].translation.length()
        };
        let ankle =
            |s: &Skeleton, h: &Humanoid| s.joints[h.foot[RIGHT]].inverse_bind.inverse().w_axis.y;
        let scale = leg(skeleton, humanoid) / leg(&library.skeleton, &library.humanoid);
        let library_ankle = ankle(&library.skeleton, &library.humanoid);
        Self {
            joint_of_bone: library
                .skeleton
                .joints
                .iter()
                .enumerate()
                // The root carries the axis conversion of each file and never moves.
                .map(|(i, j)| {
                    if i == library.humanoid.root {
                        None
                    } else {
                        skeleton.find(&j.name)
                    }
                })
                .collect(),
            scale,
            heel: ankle(skeleton, humanoid) - library_ankle * scale,
            library_ankle,
            ankle: ankle(skeleton, humanoid),
        }
    }

    /// Height of the ankles over the ground when standing.
    pub fn ankle(&self) -> f32 {
        self.ankle
    }

    /// Writes `clip` at `time` seconds into `pose`. Joints unknown to the library are untouched.
    pub fn sample(&self, clip: &Clip, time: f32, looped: bool, pose: &mut Pose) {
        let last = clip.frames - 1;
        let position = if looped {
            (time / clip.duration).rem_euclid(1.0) * last as f32
        } else {
            (time / clip.duration).clamp(0.0, 1.0) * last as f32
        };
        let i = (position as usize).min(last - 1);
        let t = position - i as f32;
        let bones = self.joint_of_bone.len();
        let (a, b) = clip.rotations[i * bones..].split_at(bones);
        for ((joint, &a), &b) in self.joint_of_bone.iter().zip(a).zip(b) {
            if let Some(joint) = *joint {
                pose.rotations[joint] = nlerp(a, b, t);
            }
        }
        pose.pelvis = self.pelvis(clip.pelvis[i].lerp(clip.pelvis[i + 1], t));
    }

    /// The pelvis lives in the space of the root bone, which is Z up.
    fn pelvis(&self, p: Vec3) -> Vec3 {
        let scaled = p * self.scale;
        // Heels only matter while standing: a body lying on the floor is not lifted by them.
        let upright = ((p.z - self.library_ankle) / (0.75 - self.library_ankle)).clamp(0.0, 1.0);
        scaled + Vec3::Z * self.heel * upright
    }
}
