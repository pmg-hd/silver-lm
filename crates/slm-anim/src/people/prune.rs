//! Spring bones that nothing hangs from are not simulated.

use crate::asset::SkinnedPart;
use crate::skeleton::Skeleton;

/// Influence that counts as hanging from a bone.
const HOLD: f32 = 0.01;

/// Drops unused spring bones. The first group of parts decides, all of them are renumbered.
pub(super) fn prune(skeleton: &mut Skeleton, groups: &mut [&mut Vec<SkinnedPart>]) {
    let n = skeleton.joint_count();
    let mut used = vec![false; n];
    used[..skeleton.body_len].fill(true);
    for vertex in groups[0].iter().flat_map(|p| &p.mesh.vertices) {
        for (&joint, &weight) in vertex.joints.iter().zip(&vertex.weights) {
            used[joint as usize] |= weight > HOLD;
        }
    }
    // A chain is needed from its anchor to its last used bone.
    for i in (0..n).rev().filter(|&i| used[i]).collect::<Vec<_>>() {
        let mut above = skeleton.joints[i].parent;
        while let Some(p) = above.filter(|&p| !used[p]) {
            used[p] = true;
            above = skeleton.joints[p].parent;
        }
    }
    for i in skeleton.body_len..n {
        let joint = &skeleton.joints[i];
        used[i] |= joint.name.ends_with("_end") && joint.parent.is_some_and(|p| used[p]);
    }
    if used.iter().all(|u| *u) {
        return;
    }

    // Parents come first, so theirs is already known.
    let mut slot = vec![0usize; n];
    let mut kept = Vec::new();
    for (i, joint) in skeleton.joints.iter().enumerate() {
        let parent = joint.parent.map(|p| slot[p]);
        if used[i] {
            slot[i] = kept.len();
            let mut joint = joint.clone();
            joint.parent = parent;
            kept.push(joint);
        } else {
            // What little it carried follows the bone above.
            slot[i] = parent.unwrap_or(0);
        }
    }
    let (pruned, order) = Skeleton::new(kept);
    *skeleton = pruned;
    let vertices = groups.iter_mut().flat_map(|g| g.iter_mut());
    for vertex in vertices.flat_map(|p| &mut p.mesh.vertices) {
        vertex.joints = vertex.joints.map(|j| order[slot[j as usize]] as u16);
    }
}
