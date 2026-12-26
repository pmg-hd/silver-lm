//! Joint hierarchy, named humanoid bones and forward kinematics.

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use glam::{Mat4, Quat, Vec3};

/// Index of the left limb in every `[T; 2]` of this crate.
pub const LEFT: usize = 0;
/// Index of the right limb.
pub const RIGHT: usize = 1;

#[derive(Clone, Debug)]
pub struct Joint {
    pub name: String,
    pub parent: Option<usize>,
    /// Rest transform relative to the parent.
    pub translation: Vec3,
    pub rotation: Quat,
    /// Model space (engine convention, -Z forward) to joint space.
    pub inverse_bind: Mat4,
}

/// Prefix of the bones driven by the spring solver.
pub const SPRING_PREFIX: &str = "spring_";

/// Joints sorted so that parents come before their children, animated bones first and in depth
/// first order (a limb is a contiguous range), spring bones last.
#[derive(Clone, Debug)]
pub struct Skeleton {
    pub joints: Vec<Joint>,
    /// Number of animated bones; the rest hang from them and are simulated.
    pub body_len: usize,
    /// One past the last animated descendant of every animated bone.
    subtree_end: Vec<usize>,
    by_name: HashMap<String, usize>,
}

impl Skeleton {
    /// Takes joints in depth first order. Also returns where every joint ended up.
    pub fn new(joints: Vec<Joint>) -> (Self, Vec<usize>) {
        let is_spring = |mut i: usize| loop {
            if joints[i].name.starts_with(SPRING_PREFIX) {
                break true;
            }
            match joints[i].parent {
                Some(p) => i = p,
                None => break false,
            }
        };
        let mut order: Vec<usize> = (0..joints.len()).filter(|&i| !is_spring(i)).collect();
        let body_len = order.len();
        order.extend((0..joints.len()).filter(|&i| is_spring(i)));
        let mut new_index = vec![0; joints.len()];
        order
            .iter()
            .enumerate()
            .for_each(|(new, &old)| new_index[old] = new);
        let joints: Vec<Joint> = order
            .iter()
            .map(|&old| {
                let mut joint = joints[old].clone();
                joint.parent = joint.parent.map(|p| new_index[p]);
                joint
            })
            .collect();
        debug_assert!(
            joints
                .iter()
                .enumerate()
                .all(|(i, j)| j.parent.is_none_or(|p| p < i))
        );

        let mut subtree_end: Vec<usize> = (1..=body_len).collect();
        for i in (0..body_len).rev() {
            if let Some(p) = joints[i].parent {
                subtree_end[p] = subtree_end[p].max(subtree_end[i]);
            }
        }
        let by_name = joints
            .iter()
            .enumerate()
            .map(|(i, j)| (j.name.clone(), i))
            .collect();
        (
            Self {
                joints,
                body_len,
                subtree_end,
                by_name,
            },
            new_index,
        )
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    fn require(&self, name: &str) -> Result<usize> {
        self.find(name)
            .ok_or_else(|| anyhow!("the skeleton has no bone named {name:?}"))
    }

    /// An animated joint and all its animated descendants.
    pub fn subtree(&self, joint: usize) -> std::ops::Range<usize> {
        joint..self.subtree_end[joint]
    }

    pub fn joint_count(&self) -> usize {
        self.joints.len()
    }

    pub fn rest_pose(&self, pelvis: usize) -> Pose {
        Pose {
            rotations: self.joints[..self.body_len]
                .iter()
                .map(|j| j.rotation)
                .collect(),
            pelvis: self.joints[pelvis].translation,
        }
    }
}

/// The bones every humanoid shares, resolved once. Pairs are `[left, right]`.
#[derive(Clone, Debug)]
pub struct Humanoid {
    pub root: usize,
    pub pelvis: usize,
    pub spine: [usize; 3],
    pub neck: usize,
    pub head: usize,
    pub clavicle: [usize; 2],
    pub upperarm: [usize; 2],
    pub lowerarm: [usize; 2],
    pub hand: [usize; 2],
    pub thigh: [usize; 2],
    pub calf: [usize; 2],
    pub foot: [usize; 2],
    pub ball: [usize; 2],
    /// `fingers[side][finger][phalanx]`, thumb first.
    pub fingers: [[[Option<usize>; 3]; 5]; 2],
}

impl Humanoid {
    pub fn new(skeleton: &Skeleton) -> Result<Self> {
        let pair = |stem: &str| -> Result<[usize; 2]> {
            Ok([
                skeleton.require(&format!("{stem}_l"))?,
                skeleton.require(&format!("{stem}_r"))?,
            ])
        };
        let fingers = ["l", "r"].map(|side| {
            ["thumb", "index", "middle", "ring", "pinky"]
                .map(|finger| [1, 2, 3].map(|n| skeleton.find(&format!("{finger}_0{n}_{side}"))))
        });
        Ok(Self {
            root: skeleton.require("root")?,
            pelvis: skeleton.require("pelvis")?,
            spine: [
                skeleton.require("spine_01")?,
                skeleton.require("spine_02")?,
                skeleton.require("spine_03")?,
            ],
            neck: skeleton.require("neck_01")?,
            head: skeleton.require("Head")?,
            clavicle: pair("clavicle")?,
            upperarm: pair("upperarm")?,
            lowerarm: pair("lowerarm")?,
            hand: pair("hand")?,
            thigh: pair("thigh")?,
            calf: pair("calf")?,
            foot: pair("foot")?,
            ball: pair("ball")?,
            fingers,
        })
    }
}

/// Local rotations of every animated joint plus the pelvis translation, the only bone that moves.
#[derive(Clone, Debug)]
pub struct Pose {
    pub rotations: Vec<Quat>,
    pub pelvis: Vec3,
}

impl Pose {
    /// Blends towards `other` along the shortest arc of every joint.
    pub fn blend(&mut self, other: &Pose, weight: f32) {
        if weight <= 0.0 {
            return;
        }
        for (a, b) in self.rotations.iter_mut().zip(&other.rotations) {
            *a = nlerp(*a, *b, weight);
        }
        self.pelvis = self.pelvis.lerp(other.pelvis, weight);
    }
}

/// Normalised linear interpolation along the shortest arc.
pub fn nlerp(a: Quat, b: Quat, t: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    (a * (1.0 - t) + b * t).normalize()
}

/// A pose with its model-space transforms, kept in sync by the editing methods.
///
/// Procedural layers work in model space (x right, y up, -z forward), which reads naturally and
/// does not depend on the bone axes of the library.
pub struct Rig<'a> {
    pub skeleton: &'a Skeleton,
    pub pose: Pose,
    pelvis: usize,
    rotations: Vec<Quat>,
    positions: Vec<Vec3>,
}

impl<'a> Rig<'a> {
    pub fn new(skeleton: &'a Skeleton, pelvis: usize, pose: Pose) -> Self {
        let n = skeleton.body_len;
        let mut rig = Self {
            skeleton,
            pose,
            pelvis,
            rotations: vec![Quat::IDENTITY; n],
            positions: vec![Vec3::ZERO; n],
        };
        rig.refresh();
        rig
    }

    /// Recomputes every model-space transform from the local pose.
    pub fn refresh(&mut self) {
        self.refresh_limb(0);
    }

    /// Recomputes the transforms of a joint and everything below it.
    pub fn refresh_limb(&mut self, first: usize) {
        for i in first..self.skeleton.subtree_end[first] {
            let joint = &self.skeleton.joints[i];
            let translation = if i == self.pelvis {
                self.pose.pelvis
            } else {
                joint.translation
            };
            let (rotation, position) = match joint.parent {
                Some(p) => (
                    self.rotations[p] * self.pose.rotations[i],
                    self.positions[p] + self.rotations[p] * translation,
                ),
                None => (self.pose.rotations[i], translation),
            };
            self.rotations[i] = rotation;
            self.positions[i] = position;
        }
    }

    pub fn rotation(&self, joint: usize) -> Quat {
        self.rotations[joint]
    }

    pub fn position(&self, joint: usize) -> Vec3 {
        self.positions[joint]
    }

    pub fn transform(&self, joint: usize) -> Mat4 {
        Mat4::from_rotation_translation(self.rotations[joint], self.positions[joint])
    }

    fn parent_rotation(&self, joint: usize) -> Quat {
        self.skeleton.joints[joint]
            .parent
            .map_or(Quat::IDENTITY, |p| self.rotations[p])
    }

    /// Turns a joint (and everything below it) by a model-space rotation.
    pub fn turn(&mut self, joint: usize, rotation: Quat) {
        self.set_rotation(joint, rotation * self.rotations[joint]);
    }

    /// Sets the model-space orientation of a joint.
    pub fn set_rotation(&mut self, joint: usize, rotation: Quat) {
        self.pose.rotations[joint] = (self.parent_rotation(joint).inverse() * rotation).normalize();
        self.refresh_limb(joint);
    }

    /// Applies a rotation in the joint's own axes.
    pub fn turn_local(&mut self, joint: usize, rotation: Quat) {
        self.pose.rotations[joint] = (self.pose.rotations[joint] * rotation).normalize();
        self.refresh_limb(joint);
    }

    /// Moves the whole body by a model-space offset.
    pub fn shift(&mut self, offset: Vec3) {
        self.pose.pelvis += self.parent_rotation(self.pelvis).inverse() * offset;
        self.refresh_limb(self.pelvis);
    }

    /// Rotates the whole body around a model-space pivot.
    pub fn turn_body(&mut self, pivot: Vec3, rotation: Quat) {
        let target = pivot + rotation * (self.positions[self.pelvis] - pivot);
        self.shift(target - self.positions[self.pelvis]);
        self.turn(self.pelvis, rotation);
    }
}
