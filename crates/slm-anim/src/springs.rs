//! Secondary motion of hair, ribbons, skirts and straps.
//!
//! Every `spring_*` chain is a string of particles, one at the tail of each bone, solved in world
//! space with position based dynamics: inertia from the motion of the body comes for free, bone
//! lengths are solved exactly for the whole chain, bending stiffness is an implicit spring towards
//! the modelled shape, and capsules measured from the mesh keep everything outside the body. Each
//! frame is cut into substeps no longer than a fixed limit, with the anchors interpolated along
//! the way, so the result does not depend on the frame rate and survives sudden turns.

use std::collections::BTreeSet;

use glam::{Quat, Vec3};
use slm_core::mesh::SkinnedVertex;
use slm_core::settings::PhysicsRate;

use crate::asset::SkinnedPart;
use crate::body::{BodyShape, Capsule, RestSpace, closest_on_segment, dominant_joint, thickness};
use crate::skeleton::{SPRING_PREFIX, Skeleton};

const GRAVITY: f32 = 9.8;
/// Longest simulated time per frame; a longer hitch is not worth catching up with.
const MAX_FRAME: f32 = 0.1;
/// Extra decay per m/s of relative speed: strands fall freely but do not crack like a whip.
const WHIP_DAMPING: f32 = 1.5;
/// The capsules near a particle are kept in the bits of one number.
const MAX_CAPSULES: usize = 32;
/// How fast the strands of one lock or cloth agree on a common motion, 1/s.
const COHESION: f32 = 7.0;
/// Particles faster than this relative to their anchor are considered a glitch.
const MAX_SPEED: f32 = 40.0;

/// Physical character of a family of chains.
#[derive(Clone, Copy, Debug)]
struct Traits {
    /// Bending response at the root and at the tip, rad/s.
    stiffness: (f32, f32),
    /// Decay of slow motion relative to the body, 1/s. Fast motion decays faster, see
    /// [`WHIP_DAMPING`].
    damping: f32,
    /// Coupling with the air, 1/s. Light things have more.
    drag: f32,
    /// Part of the acceleration of the body that the strand shares instead of lagging behind. Run
    /// cycles bounce more than hair can take.
    carry: f32,
    /// Thickness limits, metres.
    radius: (f32, f32),
    /// Largest angle between a bone and its modelled direction, at the root and further down.
    /// Hair may flip over the shoulders; a panel of cloth must not fold up into a ball.
    bend: (f32, f32),
    hair: bool,
}

/// Bend limits of the strands of a closed skirt, like [`Traits::bend`].
const RING_BEND: (f32, f32) = (1.6, 0.55);

/// The same for a skirt on a lap, and how much of its stiffness is left below the hips. Any softer
/// and the rising knees throw it over.
const LAP_BEND: (f32, f32) = (1.6, 0.75);
const LAP_STIFFNESS: f32 = 0.7;

/// Height over its root from which a strand stands up like an ear, and the way to its full effect.
const OVERHEAD: (f32, f32) = (0.05, 0.12);

/// How far a strand on the wrong side of a leg comes back at once.
const CATCH_UP: f32 = 0.018;
/// The cloth between two strands is flat and the leg under it round: extra distance for that.
const RING_ROOM: f32 = 0.025;

const FAMILIES: [(&str, Traits); 9] = [
    (
        "hair_tail",
        Traits {
            stiffness: (11.0, 3.0),
            damping: 2.6,
            drag: 1.3,
            carry: 0.55,
            radius: (0.012, 0.045),
            bend: (1.85, 0.75),
            hair: true,
        },
    ),
    (
        "hair_front",
        Traits {
            stiffness: (30.0, 13.0),
            damping: 7.0,
            drag: 0.9,
            carry: 0.6,
            radius: (0.006, 0.02),
            bend: (1.0, 0.7),
            hair: true,
        },
    ),
    (
        // Loose hair behind the head: heavier than a fringe, and it rests on the back.
        "hair_back",
        Traits {
            stiffness: (17.0, 6.0),
            damping: 4.5,
            drag: 1.1,
            carry: 0.6,
            radius: (0.010, 0.035),
            bend: (1.2, 0.65),
            hair: true,
        },
    ),
    (
        "cape",
        Traits {
            stiffness: (12.0, 4.5),
            damping: 5.0,
            drag: 1.6,
            carry: 0.5,
            radius: (0.012, 0.035),
            bend: (1.1, 0.45),
            hair: false,
        },
    ),
    (
        "scarf",
        Traits {
            stiffness: (13.0, 5.0),
            damping: 4.5,
            drag: 1.4,
            carry: 0.5,
            radius: (0.010, 0.025),
            bend: (1.5, 0.7),
            hair: false,
        },
    ),
    (
        "ribbon",
        Traits {
            stiffness: (12.0, 3.5),
            damping: 3.5,
            drag: 2.2,
            carry: 0.5,
            radius: (0.006, 0.02),
            bend: (2.0, 0.8),
            hair: false,
        },
    ),
    (
        "skirt",
        Traits {
            stiffness: (10.0, 4.0),
            damping: 4.0,
            drag: 1.5,
            carry: 0.5,
            radius: (0.012, 0.03),
            bend: (1.7, 0.42),
            hair: false,
        },
    ),
    (
        "coat",
        Traits {
            stiffness: (13.0, 5.5),
            damping: 6.0,
            drag: 1.3,
            carry: 0.5,
            radius: (0.012, 0.035),
            bend: (1.05, 0.42),
            hair: false,
        },
    ),
    (
        "strap",
        Traits {
            stiffness: (12.0, 6.0),
            damping: 4.0,
            drag: 0.7,
            carry: 0.5,
            radius: (0.008, 0.02),
            bend: (1.9, 0.8),
            hair: false,
        },
    ),
];

#[derive(Clone, Debug)]
struct Bone {
    joint: usize,
    /// Rest rotation relative to the previous bone (or to the anchor).
    rotation: Quat,
    /// Tail in the space of the bone.
    tail: Vec3,
    length: f32,
    radius: f32,
    stiffness: f32,
    /// Part of gravity that the modelled shape already accounts for, in the space of the anchor.
    preload: Vec3,
}

#[derive(Clone, Debug)]
struct Chain {
    traits: Traits,
    /// Side of the stowed blade, along its local X. Zero ignores the blade.
    sword_side: f32,
    anchor: usize,
    /// Head of the first bone in the space of the anchor.
    root: Vec3,
    bones: Vec<Bone>,
    /// Marker joint at the tip, when the model has one. It follows the last bone.
    end: Option<usize>,
    /// Index of its first tail in the particle array.
    first: usize,
    /// Lock of hair or piece of cloth it belongs to.
    group: usize,
    phase: f32,
    /// For closed skirts: away from the legs, in the space of the anchor. The strand always stays
    /// on that side of them.
    outward: Option<Vec3>,
}

/// Keeps neighbouring strands of a cloth together.
#[derive(Clone, Copy, Debug)]
struct Link {
    a: usize,
    b: usize,
    rest: f32,
}

/// Particles of one lock or cloth at the same distance from the root: they share friction, and
/// stick together when wet.
#[derive(Clone, Debug)]
struct Cohort {
    particles: Vec<usize>,
    depth: usize,
    hair: bool,
}

/// Static description of the secondary bones of a model.
#[derive(Clone, Debug, Default)]
pub(crate) struct SpringLayout {
    chains: Vec<Chain>,
    links: Vec<Link>,
    cohorts: Vec<Cohort>,
    particles: usize,
    /// Closest distance every particle may keep to every capsule axis; zero disables the pair.
    clearance: Vec<f32>,
    capsules: usize,
    /// Bit sets of the capsules of the legs and of the arms.
    legs: u32,
    arms: u32,
}

impl SpringLayout {
    pub fn new(skeleton: &Skeleton, body: &BodyShape, parts: &[SkinnedPart]) -> Self {
        assert!(body.capsules.len() <= MAX_CAPSULES);
        let rest = RestSpace::new(skeleton);
        let mut layout = Self {
            capsules: body.capsules.len(),
            ..Self::default()
        };
        let mut group_names: Vec<String> = Vec::new();
        let mut strands: Vec<(usize, String)> = Vec::new();
        let is_spring = |j: usize| skeleton.joints[j].name.starts_with(SPRING_PREFIX);

        for (start, joint) in skeleton.joints.iter().enumerate().skip(skeleton.body_len) {
            let Some(anchor) = joint.parent.filter(|&p| is_spring(start) && !is_spring(p)) else {
                continue;
            };
            let family = &joint.name[SPRING_PREFIX.len()..];
            let Some(&(prefix, traits)) = FAMILIES
                .iter()
                .find(|(prefix, _)| family.starts_with(prefix))
            else {
                log::warn!("no spring family for bone {:?}", joint.name);
                continue;
            };
            let mut joints = vec![start];
            while let Some(next) = (start..skeleton.joint_count())
                .find(|&j| skeleton.joints[j].parent == joints.last().copied())
            {
                joints.push(next);
            }
            let end = joints.pop_if(|j| skeleton.joints[*j].name.ends_with("_end"));
            if joints.is_empty() {
                continue;
            }
            // "hair_back_b_1" belongs to strand "hair_back_b" of group "hair_back", and
            // "hair_tail_l_2_0" belongs to strand "hair_tail_l_2" of group "hair_tail_l".
            let strand = family
                .rsplit_once('_')
                .map_or(family, |(s, _)| s)
                .to_owned();
            let numbered = strand
                .rsplit_once('_')
                .filter(|(_, n)| n.bytes().all(|b| b.is_ascii_digit()));
            let group_name = if family.starts_with("hair_back") {
                "hair_back"
            } else {
                numbered.map_or(strand.as_str(), |(g, _)| g)
            };
            let group_name = group_name.to_owned();
            let group = group_names
                .iter()
                .position(|g| *g == group_name)
                .unwrap_or_else(|| {
                    group_names.push(group_name);
                    group_names.len() - 1
                });
            let first = layout.particles;
            let bones = build_bones(skeleton, &rest, parts, &joints, end, &traits);
            layout.particles += bones.len();
            strands.push((layout.chains.len(), strand));
            layout.chains.push(Chain {
                traits,
                sword_side: match prefix {
                    "hair_tail" | "hair_back" => -1.0,
                    "skirt" | "cape" | "ribbon" => 1.0,
                    _ => 0.0,
                },
                anchor,
                root: joint.translation,
                bones,
                end,
                first,
                group,
                phase: layout.chains.len() as f32 * 2.399,
                outward: None,
            });
        }
        for group in 0..group_names.len() {
            let members = || layout.chains.iter().filter(move |c| c.group == group);
            for depth in 0..members().map(|c| c.bones.len()).max().unwrap_or(0) {
                let particles: Vec<_> = members()
                    .filter(|c| depth < c.bones.len())
                    .map(|c| c.first + depth)
                    .collect();
                if particles.len() > 1 {
                    let hair = members().all(|c| c.traits.hair);
                    layout.cohorts.push(Cohort {
                        particles,
                        depth,
                        hair,
                    });
                }
            }
        }
        layout.link_cloth(skeleton, &rest, &strands);
        layout.measure_clearance(&rest, skeleton, body);
        layout
    }

    /// Clearance of a particle to every capsule.
    fn limits(&self, particle: usize) -> &[f32] {
        &self.clearance[particle * self.capsules..][..self.capsules]
    }

    fn link_cloth(&mut self, skeleton: &Skeleton, rest: &RestSpace, strands: &[(usize, String)]) {
        let tails = |chain: &Chain| rest_tails(chain, skeleton, rest);
        let mut cloth: Vec<&(usize, String)> = strands
            .iter()
            .filter(|(c, _)| {
                ["skirt", "coat", "cape"]
                    .iter()
                    .any(|f| self.family(*c, skeleton, f))
            })
            .collect();
        cloth.sort_by(|a, b| a.1.cmp(&b.1));
        for pair in cloth.windows(2) {
            let (a, b) = (&self.chains[pair[0].0], &self.chains[pair[1].0]);
            if a.group != b.group {
                continue;
            }
            for (i, (pa, pb)) in tails(a).into_iter().zip(tails(b)).enumerate() {
                self.links.push(Link {
                    a: a.first + i,
                    b: b.first + i,
                    rest: pa.distance(pb),
                });
            }
        }
    }

    /// The same, with cloth kept `extra` metres further from the legs: over a bent knee the flat
    /// cloth between two strands cuts deeper than along a straight leg. What hangs from the `pelvis`
    /// ignores the arms, because hands lie on a lap, not under it.
    pub fn over_bent_knees(&self, extra: f32, pelvis: usize) -> Self {
        let mut layout = self.clone();
        for (i, chain) in self.chains.iter().enumerate() {
            if chain.traits.hair {
                continue;
            }
            if chain.outward.is_some() {
                // It falls over the knees instead of standing out like a board.
                let below = layout.chains[i].bones.iter_mut().skip(1);
                below.for_each(|b| b.stiffness *= LAP_STIFFNESS);
                layout.chains[i].traits.bend = LAP_BEND;
            }
            for particle in chain.first..chain.first + chain.bones.len() {
                for capsule in 0..self.capsules {
                    let gap = &mut layout.clearance[particle * self.capsules + capsule];
                    if self.arms & (1 << capsule) != 0 && chain.anchor == pelvis {
                        *gap = 0.0;
                    } else if self.legs & (1 << capsule) != 0 && *gap > 0.0 {
                        *gap += extra;
                    }
                }
            }
        }
        layout
    }

    /// Ties the last strand of a cloth to the first one where the mesh goes all the way around.
    pub fn close_rings(&mut self, skeleton: &Skeleton, body: &BodyShape, parts: &[SkinnedPart]) {
        let rest = RestSpace::new(skeleton);
        for group in self.chains.iter().map(|c| c.group).collect::<BTreeSet<_>>() {
            let ring: Vec<usize> = (0..self.chains.len())
                .filter(|&c| self.chains[c].group == group && !self.chains[c].traits.hair)
                .collect();
            let (Some(&first), Some(&last)) = (ring.first(), ring.last()) else {
                continue;
            };
            let owns = |c: usize, joint: u16| {
                let mut bones = self.chains[c].bones.iter();
                bones.any(|b| b.joint == joint as usize)
            };
            let moves = |v: &SkinnedVertex, c: usize| {
                (0..4).any(|k| v.weights[k] > 0.05 && owns(c, v.joints[k]))
            };
            let mut triangles = parts.iter().flat_map(|p| {
                let corners = p.mesh.indices.as_chunks::<3>().0.iter();
                corners.map(|t| t.map(|i| &p.mesh.vertices[i as usize]))
            });
            let around = ring.len() > 2
                && triangles
                    .any(|t| t.iter().any(|v| moves(v, first)) && t.iter().any(|v| moves(v, last)));
            if !around {
                continue;
            }
            // A closed skirt has nowhere to open: a raised knee lifts it.
            let roots = ring.iter().map(|&c| self.chains[c].root);
            let middle = roots.sum::<Vec3>() / ring.len() as f32;
            for &c in &ring {
                let chain = &mut self.chains[c];
                chain.traits.bend = RING_BEND;
                chain.outward = (chain.root - middle).try_normalize();
                chain.bones.iter_mut().for_each(|b| b.radius += RING_ROOM);
            }
            let (a, b) = (&self.chains[first], &self.chains[last]);
            let tails = rest_tails(a, skeleton, &rest).into_iter();
            for (i, (pa, pb)) in tails.zip(rest_tails(b, skeleton, &rest)).enumerate() {
                self.links.push(Link {
                    a: a.first + i,
                    b: b.first + i,
                    rest: pa.distance(pb),
                });
            }
        }
        let limbs = |names: &[&str]| {
            let named = |c: &Capsule| {
                let name = &skeleton.joints[c.joint].name;
                names.iter().any(|n| name.starts_with(n))
            };
            let capsules = body.capsules.iter().enumerate();
            let found = capsules.filter(|(_, c)| named(c));
            found.fold(0, |limbs, (i, _)| limbs | 1 << i)
        };
        self.legs = limbs(&["thigh", "calf"]);
        self.arms = limbs(&["upperarm", "lowerarm", "hand"]);
        self.clearance.clear();
        self.measure_clearance(&rest, skeleton, body);
    }

    fn family(&self, chain: usize, skeleton: &Skeleton, family: &str) -> bool {
        let name = &skeleton.joints[self.chains[chain].bones[0].joint].name;
        name[SPRING_PREFIX.len()..].starts_with(family)
    }

    /// The model may be sculpted closer to the body than the capsules suggest. Never push a
    /// strand further out than where the artist put it.
    fn measure_clearance(&mut self, rest: &RestSpace, skeleton: &Skeleton, body: &BodyShape) {
        for chain in &self.chains {
            for (tail, bone) in rest_tails(chain, skeleton, rest)
                .into_iter()
                .zip(&chain.bones)
            {
                for capsule in &body.capsules {
                    let bind = skeleton.joints[capsule.joint].inverse_bind.inverse();
                    let (a, b) = (
                        bind.transform_point3(capsule.a),
                        bind.transform_point3(capsule.b),
                    );
                    let modelled = tail.distance(closest_on_segment(tail, a, b));
                    let wanted = capsule.radius + bone.radius;
                    self.clearance.push(if modelled < capsule.radius * 0.3 {
                        0.0
                    } else {
                        wanted.min(modelled)
                    });
                }
            }
        }
    }
}

fn rest_tails(chain: &Chain, skeleton: &Skeleton, rest: &RestSpace) -> Vec<Vec3> {
    let tail = |b: &Bone| {
        let bind = skeleton.joints[b.joint].inverse_bind.inverse();
        rest.position(b.joint) + bind.transform_vector3(b.tail)
    };
    chain.bones.iter().map(tail).collect()
}

fn build_bones(
    skeleton: &Skeleton,
    rest: &RestSpace,
    parts: &[SkinnedPart],
    joints: &[usize],
    end: Option<usize>,
    traits: &Traits,
) -> Vec<Bone> {
    let head = |i: usize| rest.position(joints[i]);
    let owned = |joint: usize| {
        parts
            .iter()
            .flat_map(|p| &p.mesh.vertices)
            .filter(move |v| dominant_joint(v) == joint)
            .map(|v| Vec3::from(v.position))
    };
    let to_anchor = skeleton.joints[joints[0]]
        .parent
        .map_or(glam::Mat4::IDENTITY, |p| skeleton.joints[p].inverse_bind);
    let mut bones: Vec<Bone> = Vec::with_capacity(joints.len());
    for (i, &joint) in joints.iter().enumerate() {
        let tail = if i + 1 < joints.len() {
            head(i + 1)
        } else if let Some(end) = end {
            rest.position(end)
        } else {
            // The last bone has no child: extend it as far as the vertices it moves.
            let previous = if i > 0 {
                head(i) - head(i - 1)
            } else {
                Vec3::NEG_Y * 0.1
            };
            let (sum, count) = owned(joint).fold((Vec3::ZERO, 0), |(s, n), p| (s + p, n + 1));
            let direction = match (i, count) {
                (0, 1..) => (sum / count as f32 - head(0)).normalize_or(Vec3::NEG_Y),
                _ => previous.normalize_or(Vec3::NEG_Y),
            };
            let extent = owned(joint)
                .map(|p| (p - head(i)).dot(direction))
                .fold(0.0, f32::max);
            head(i)
                + direction
                    * if extent > 0.02 {
                        extent
                    } else {
                        previous.length().max(0.03)
                    }
        };
        let segment = tail - head(i);
        let to_local = skeleton.joints[joint].inverse_bind;
        let along = segment.normalize_or(Vec3::NEG_Y);
        let gravity = Vec3::NEG_Y * GRAVITY;
        let t = i as f32 / (joints.len() - 1).max(1) as f32;
        let (root, tip) = traits.stiffness;
        let radius = thickness(parts, &[joint], head(i), tail).unwrap_or(traits.radius.0);
        bones.push(Bone {
            joint,
            rotation: skeleton.joints[joint].rotation,
            tail: to_local.transform_vector3(segment),
            length: segment.length().max(0.005),
            radius: radius.clamp(traits.radius.0, traits.radius.1),
            // Strands lose most of their stiffness early and stay loose from there on.
            stiffness: tip + (root - tip) * (1.0 - t).powi(2),
            preload: to_anchor.transform_vector3(gravity - along * gravity.dot(along)),
        });
    }
    bones
}

/// Surroundings of the simulation for one frame.
pub(crate) struct SpringEnv {
    /// Stowed blade and its remaining contact as the hand lifts it away.
    pub sword: Option<(Frame, f32)>,
    pub wind: Vec3,
    pub time: f32,
    /// Height of the water surface; everything below it floats.
    pub water: f32,
    /// 0 dry .. 1 soaked.
    pub wetness: f32,
    pub rate: PhysicsRate,
    /// Height of the ground under the actor.
    pub floor: Option<f32>,
    /// The bed around a sleeper, whose walls hold the hair in.
    pub cradle: Option<Cradle>,
    /// How much of [`Traits::carry`] applies. A body that turns over in the air leaves its hair
    /// behind.
    pub carry: f32,
    /// Times the usual gravity.
    pub weight: f32,
    /// 0..1, she stands on the floor: hair that a turn threw over her head comes down at once.
    pub settling: f32,
}

/// Upright elliptical wall, longest along the body lying in it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cradle {
    pub center: Vec3,
    /// Unit vector from the feet to the head.
    pub along: Vec3,
    pub half_width: f32,
    pub half_length: f32,
}

impl Cradle {
    /// Brings a point back inside the wall; height is left alone.
    fn hold(&self, p: Vec3) -> Vec3 {
        let across = Vec3::new(self.along.z, 0.0, -self.along.x);
        let from = p - self.center;
        let (x, z) = (from.dot(across), from.dot(self.along));
        let reach = (x / self.half_width).hypot(z / self.half_length);
        if reach <= 1.0 {
            return p;
        }
        let back = 1.0 / reach - 1.0;
        p + across * (x * back) + self.along * (z * back)
    }
}

/// What surrounds a particle.
struct Medium {
    drag: f32,
    /// Velocity of the air or water.
    flow: Vec3,
    gravity: Vec3,
    /// Share of the modelled sag that gravity still explains here.
    preload: f32,
    stiffness: f32,
}

/// World transform of a joint.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Frame {
    fn point(&self, p: Vec3) -> Vec3 {
        self.position + self.rotation * p
    }

    pub fn mix(&self, other: &Frame, t: f32) -> Frame {
        Frame {
            position: self.position.lerp(other.position, t),
            rotation: self.rotation.slerp(other.rotation, t),
        }
    }
}

/// Three rounded slabs measured in the grip frame of weapons.glb. Hair rides
/// over the flat, coat tails under it. A fixed side avoids trapping a lock on
/// the wrong side when she stows the blade or changes direction abruptly.
fn blade_contact(sword: Frame, point: Vec3, side: f32, radius: f32) -> Vec3 {
    let p = sword.rotation.conjugate() * (point - sword.position);
    if p.x.abs() > 0.22 || p.y.abs() > 0.36 {
        return Vec3::ZERO;
    }
    // Silver's broad locks fan out farther than the body-contact capsules.
    let margin = radius + if side < 0.0 { 0.10 } else { 0.025 };
    let depth = |start: f32, end: f32, width: f32, thickness: f32| {
        let dy = (p.y.abs() - width).max(0.0);
        let dz = -p.z - (-p.z).clamp(start, end);
        (margin + thickness).powi(2) - dy * dy - dz * dz
    };
    let gap = depth(-0.19, 0.06, 0.025, 0.018)
        .max(depth(0.06, 0.235, 0.165, 0.030))
        .max(depth(
            0.235,
            1.08,
            0.05,
            if side < 0.0 { 0.055 } else { 0.015 },
        ));
    if gap <= 0.0 {
        return Vec3::ZERO;
    }
    let contact = (gap.sqrt() - p.x * side).clamp(0.0, 0.04);
    sword.rotation * Vec3::X * (side * contact)
}

#[derive(Clone, Copy, Debug)]
struct WorldCapsule {
    a: Vec3,
    along: Vec3,
    /// One over the squared length.
    scale: f32,
}

impl WorldCapsule {
    fn new(a: Vec3, b: Vec3) -> Self {
        let along = b - a;
        Self {
            a,
            along,
            scale: 1.0 / along.length_squared().max(1e-9),
        }
    }

    /// From the axis to `p`, the shortest way.
    fn offset(&self, p: Vec3) -> Vec3 {
        let from = p - self.a;
        from - self.along * (from.dot(self.along) * self.scale).clamp(0.0, 1.0)
    }
}

/// Dynamic state of the chains of one actor.
#[derive(Clone, Debug, Default)]
pub(crate) struct Springs {
    positions: Vec<Vec3>,
    velocities: Vec<Vec3>,
    rotations: Vec<Quat>,
    /// Animated joints at the end of the previous frame.
    previous: Vec<Frame>,
    /// Positions at the start of the substep, and before the final clean-up.
    /// Once the simulation ends, solved holds the visible pose.
    before: Vec<Vec3>,
    solved: Vec<Vec3>,
    /// Position and velocity of the root of every chain; no velocity right after a restart.
    roots: Vec<(Vec3, Option<Vec3>)>,
    solids: Vec<WorldCapsule>,
    /// Bit set of the capsules every particle may touch during the current substep.
    near: Vec<u32>,
    /// Direction, coupling and tension of every link while a chain is being solved.
    links: Vec<(Vec3, f32, f32)>,
}

impl Springs {
    /// Forgets the motion so far; the next step starts from the modelled shape.
    pub fn reset(&mut self) {
        self.previous.clear();
    }

    /// Moves everything along with a displacement of the actor that is not motion: steps, snapping
    /// to ledges, corrections of the simulation.
    pub fn shift(&mut self, offset: Vec3) {
        self.positions.iter_mut().for_each(|p| *p += offset);
        self.roots.iter_mut().for_each(|(root, _)| *root += offset);
        self.previous
            .iter_mut()
            .for_each(|frame| frame.position += offset);
    }

    /// Advances by `dt`. `frames` are the world transforms of the animated joints.
    pub fn step(
        &mut self,
        layout: &SpringLayout,
        capsules: &[Capsule],
        frames: &[Frame],
        env: &SpringEnv,
        dt: f32,
    ) {
        if layout.chains.is_empty() {
            return;
        }
        if self.previous.len() != frames.len() {
            self.settle(layout, frames);
        }
        let (step, iterations) = match env.rate {
            PhysicsRate::Full => (1.0 / 120.0, 3),
            PhysicsRate::Half => (1.0 / 60.0, 2),
            PhysicsRate::Simplified => (1.0 / 30.0, 1),
        };
        let simulated = dt.clamp(0.0, MAX_FRAME);
        let substeps = (simulated / step).ceil().max(1.0) as usize;
        let h = simulated / substeps as f32;
        for i in 1..=substeps {
            let t = i as f32 / substeps as f32;
            self.substep(layout, capsules, frames, env, h, iterations, t);
        }
        if self
            .positions
            .iter()
            .chain(&self.velocities)
            .any(|v| !v.is_finite())
        {
            log::warn!("secondary motion diverged, restarting it");
            self.settle(layout, frames);
        }
        self.previous.clear();
        self.previous.extend_from_slice(frames);
        // Project the visible envelope onto the rigid blade after the dynamic
        // solve. Do not feed the correction back as velocity when the weapon
        // appears, the actor teleports, or she turns on the spot.
        self.solved.clone_from(&self.positions);
        if let Some((sword, weight)) = env.sword {
            for chain in &layout.chains {
                if chain.sword_side != 0.0 {
                    let anchor = frames[chain.anchor];
                    if !self.avoid_blade(chain, anchor.point(chain.root), sword) {
                        continue;
                    }
                    if weight < 1.0 {
                        for k in chain.first..chain.first + chain.bones.len() {
                            self.positions[k] = self.solved[k].lerp(self.positions[k], weight);
                        }
                    }
                    self.orient(chain, &anchor, env.floor);
                }
            }
            std::mem::swap(&mut self.positions, &mut self.solved);
        }
    }

    /// World transform of every simulated bone.
    pub fn bones<'a>(
        &'a self,
        layout: &'a SpringLayout,
        frames: &'a [Frame],
    ) -> impl Iterator<Item = (usize, Frame)> + 'a {
        layout.chains.iter().flat_map(move |chain| {
            let last = chain.first + chain.bones.len() - 1;
            let tip = Frame {
                position: self.solved[last],
                rotation: self.rotations[last],
            };
            let bones = chain.bones.iter().enumerate().map(move |(i, bone)| {
                let position = match i {
                    0 => frames[chain.anchor].point(chain.root),
                    _ => self.solved[chain.first + i - 1],
                };
                (
                    bone.joint,
                    Frame {
                        position,
                        rotation: self.rotations[chain.first + i],
                    },
                )
            });
            bones.chain(chain.end.map(|joint| (joint, tip)))
        })
    }

    fn settle(&mut self, layout: &SpringLayout, frames: &[Frame]) {
        self.positions = vec![Vec3::ZERO; layout.particles];
        self.velocities = vec![Vec3::ZERO; layout.particles];
        self.rotations = vec![Quat::IDENTITY; layout.particles];
        self.previous = frames.to_vec();
        self.roots.clear();
        for chain in &layout.chains {
            let mut head = frames[chain.anchor].point(chain.root);
            self.roots.push((head, None));
            let mut rotation = frames[chain.anchor].rotation;
            for (i, bone) in chain.bones.iter().enumerate() {
                rotation *= bone.rotation;
                head += rotation * bone.tail;
                self.positions[chain.first + i] = head;
                self.rotations[chain.first + i] = rotation;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn substep(
        &mut self,
        layout: &SpringLayout,
        capsules: &[Capsule],
        frames: &[Frame],
        env: &SpringEnv,
        h: f32,
        iterations: usize,
        t: f32,
    ) {
        self.solids.clear();
        self.solids.extend(capsules.iter().map(|c| {
            let frame = self.previous[c.joint].mix(&frames[c.joint], t);
            WorldCapsule::new(frame.point(c.a), frame.point(c.b))
        }));
        self.before.clone_from(&self.positions);
        self.cohere(layout, h);

        for (i, chain) in layout.chains.iter().enumerate() {
            let anchor = self.previous[chain.anchor].mix(&frames[chain.anchor], t);
            let root_velocity = self.follow_root(i, chain, anchor.point(chain.root), env.carry, h);
            self.integrate(chain, env, &anchor, root_velocity, h);
        }
        if env.wetness > 0.02 {
            self.clump(layout, env.wetness, h);
        }
        self.find_neighbours(layout);
        for _ in 0..iterations {
            if env.rate != PhysicsRate::Simplified {
                self.pull_links(layout);
            }
            for chain in &layout.chains {
                let anchor = self.previous[chain.anchor].mix(&frames[chain.anchor], t);
                let root = anchor.point(chain.root);
                let outward = chain.outward.map(|o| anchor.rotation * o);
                self.collide(layout, chain, root, outward, env);
                self.solve_lengths(chain, root);
            }
        }
        self.solved.clone_from(&self.positions);
        for (i, chain) in layout.chains.iter().enumerate() {
            let anchor = self.previous[chain.anchor].mix(&frames[chain.anchor], t);
            self.orient(chain, &anchor, env.floor);
            if h <= 1e-6 {
                continue;
            }
            // The last corrections run from the root to the tip and do not conserve momentum: they
            // may slow a particle down but never speed it up.
            let base = self.roots[i].1.unwrap_or_default();
            for k in chain.first..chain.first + chain.bones.len() {
                let speed = ((self.solved[k] - self.before[k]) / h - base).length();
                let velocity = (self.positions[k] - self.before[k]) / h - base;
                self.velocities[k] = base + velocity.clamp_length_max(speed);
            }
        }
    }

    /// Tracks the point a chain hangs from, passes part of its acceleration on to the particles
    /// and returns its velocity.
    fn follow_root(&mut self, index: usize, chain: &Chain, root: Vec3, carry: f32, h: f32) -> Vec3 {
        let (old, old_velocity) = self.roots[index];
        if h <= 1e-6 {
            return old_velocity.unwrap_or_default();
        }
        let velocity = ((root - old) / h).clamp_length_max(MAX_SPEED);
        let particles = &mut self.velocities[chain.first..chain.first + chain.bones.len()];
        match old_velocity {
            Some(before) => {
                let push = (velocity - before) * chain.traits.carry * carry;
                particles.iter_mut().for_each(|v| *v += push);
            }
            // Appearing while moving is not a jolt.
            None if velocity != Vec3::ZERO => particles.fill(velocity),
            None => return velocity,
        }
        self.roots[index] = (root, Some(velocity));
        velocity
    }

    fn integrate(
        &mut self,
        chain: &Chain,
        env: &SpringEnv,
        anchor: &Frame,
        root_velocity: Vec3,
        h: f32,
    ) {
        let traits = &chain.traits;
        let wet = env.wetness.clamp(0.0, 1.0);
        let gust = 1.0
            + 0.45 * (env.time * 1.7 + chain.phase).sin()
            + 0.25 * (env.time * 4.3 + chain.phase * 1.7).sin();
        // Water carries the strand: a slow swell instead of wind, and hair wants to rise.
        let swell = Vec3::new(
            (env.time * 0.9 + chain.phase).sin(),
            0.4 * (env.time * 0.7 + chain.phase * 1.3).sin(),
            (env.time * 1.1 + chain.phase * 0.7).cos(),
        ) * 0.16;
        let lift = Vec3::Y * if traits.hair { 0.3 } else { 0.1 };
        let in_water = Medium {
            drag: traits.drag * 2.6 + 1.0,
            flow: swell,
            gravity: lift,
            preload: 0.0,
            stiffness: 0.4,
        };
        let in_air = Medium {
            drag: traits.drag * (1.0 - 0.45 * wet),
            flow: env.wind * gust,
            gravity: Vec3::NEG_Y * GRAVITY * (env.weight + 0.2 * wet),
            preload: 1.0 - 0.45 * wet,
            stiffness: 1.0,
        };
        let damping = traits.damping * (1.0 + 1.8 * wet);

        let mut head = anchor.point(chain.root);
        let root_height = head.y;
        let mut parent = anchor.rotation;
        // Velocity of the point a particle hangs from: only motion relative to it is damped.
        let mut head_velocity = root_velocity;
        for (i, bone) in chain.bones.iter().enumerate() {
            let k = chain.first + i;
            let natural = parent * bone.rotation;
            let flutter = Vec3::new(
                (env.time * 5.1 + chain.phase + i as f32 * 0.9).sin(),
                0.3 * (env.time * 3.7 + i as f32 * 1.3).sin(),
                (env.time * 4.4 + chain.phase * 1.9 + i as f32 * 0.8).cos(),
            ) * 0.12;
            let medium = if self.positions[k].y < env.water {
                &in_water
            } else {
                &in_air
            };
            let flow = medium.flow + flutter * medium.flow.length();
            let mut v = self.velocities[k];
            let relative = v - head_velocity;
            // Implicit in the quadratic part, so it can only slow things down.
            v = head_velocity
                + relative * (-damping * h).exp() / (1.0 + WHIP_DAMPING * relative.length() * h);
            v = flow + (v - flow) * (-medium.drag * h).exp();
            if traits.hair && env.settling > 0.0 && self.positions[k].y >= env.water {
                let over = (self.positions[k].y - root_height - OVERHEAD.0) / OVERHEAD.1;
                let over = over.clamp(0.0, 1.0) * env.settling;
                let rising = (v.y - root_velocity.y).max(0.0);
                v.y -= rising * (1.0 - (-18.0 * over * h).exp()) + 3.5 * GRAVITY * over * h;
            }
            v += (medium.gravity - anchor.rotation * bone.preload * medium.preload) * h;
            v = head_velocity + (v - head_velocity).clamp_length_max(MAX_SPEED);
            let mut p = self.positions[k] + v * h;
            // Implicit spring towards the modelled bend: stable for any stiffness and step.
            let w = (bone.stiffness * medium.stiffness * h).powi(2);
            let target = head + natural * bone.tail;
            p += (target - p) * (w / (1.0 + w));
            if traits.hair && env.settling > 0.0 && p.y >= env.water {
                // Her head may also drop away from under it, faster than anything falls.
                let over = (p.y - root_height - OVERHEAD.0).max(0.0);
                p.y -= over * (1.0 - (-22.0 * env.settling * h).exp());
            }
            self.velocities[k] = v;
            self.positions[k] = p;
            parent = Quat::from_rotation_arc(
                (natural * bone.tail).normalize_or(Vec3::NEG_Y),
                (p - head).normalize_or(Vec3::NEG_Y),
            ) * natural;
            head = p;
            head_velocity = v;
        }
    }

    /// Friction between the strands of a lock, or the panels of a skirt.
    fn cohere(&mut self, layout: &SpringLayout, h: f32) {
        let share = 1.0 - (-COHESION * h).exp();
        for cohort in &layout.cohorts {
            pull_together(&mut self.velocities, &cohort.particles, share);
        }
    }

    /// Wet strands of the same lock stick together.
    fn clump(&mut self, layout: &SpringLayout, wetness: f32, h: f32) {
        let pull = 1.0 - (-2.5 * wetness * h).exp();
        for cohort in layout.cohorts.iter().filter(|c| c.hair && c.depth >= 2) {
            pull_together(&mut self.positions, &cohort.particles, pull);
        }
    }

    /// Finds out which capsules matter for every particle before iterating over them.
    fn find_neighbours(&mut self, layout: &SpringLayout) {
        const { assert!(MAX_CAPSULES <= u32::BITS as usize) };
        self.near.clear();
        for chain in &layout.chains {
            for (i, bone) in chain.bones.iter().enumerate() {
                let k = chain.first + i;
                // Half a bone, because its middle is tested too, and some room to be pushed around.
                let margin = bone.length * 0.5 + 0.05;
                let margin = margin + if chain.outward.is_some() { 0.2 } else { 0.0 };
                let mut near = 0;
                for (c, (solid, limit)) in self.solids.iter().zip(layout.limits(k)).enumerate() {
                    if *limit > 0.0
                        && solid.offset(self.positions[k]).length_squared()
                            < (limit + margin).powi(2)
                    {
                        near |= 1 << c;
                    }
                }
                self.near.push(near);
            }
        }
    }

    fn pull_links(&mut self, layout: &SpringLayout) {
        for link in &layout.links {
            let delta = self.positions[link.b] - self.positions[link.a];
            let distance = delta.length();
            // Folds are welcome; tearing apart and bunching up are not.
            let error = distance - distance.clamp(link.rest * 0.72, link.rest * 1.12);
            if error != 0.0 && distance > 1e-5 {
                let correction = delta / distance * error * 0.5;
                self.positions[link.a] += correction;
                self.positions[link.b] -= correction;
            }
        }
    }

    fn avoid_blade(&mut self, chain: &Chain, root: Vec3, sword: Frame) -> bool {
        for pass in 0..6 {
            let mut touched = false;
            for (i, bone) in chain.bones.iter().enumerate() {
                let k = chain.first + i;
                let gap = |p| blade_contact(sword, p, chain.sword_side, bone.radius);
                let push = gap(self.positions[k]);
                touched |= push != Vec3::ZERO;
                self.positions[k] += push;
                if i > 0 {
                    let push = gap((self.positions[k - 1] + self.positions[k]) * 0.5);
                    touched |= push != Vec3::ZERO;
                    self.positions[k] += push;
                    self.positions[k - 1] += push;
                }
            }
            if !touched {
                return pass != 0;
            }
            self.solve_lengths(chain, root);
        }
        true
    }

    fn collide(
        &mut self,
        layout: &SpringLayout,
        chain: &Chain,
        root: Vec3,
        outward: Option<Vec3>,
        env: &SpringEnv,
    ) {
        let floor = env.floor.unwrap_or(f32::MIN);
        let mut head = root;
        for (i, bone) in chain.bones.iter().enumerate() {
            let k = chain.first + i;
            let mut near = self.near[k];
            while near != 0 {
                let c = near.trailing_zeros() as usize;
                near &= near - 1;
                let (solid, limit) = (self.solids[c], layout.limits(k)[c]);
                let outward = outward.filter(|_| layout.legs >> c & 1 == 1);
                let push_out = |p: Vec3, limit: f32| match outward {
                    Some(outward) => push_aside(p, &solid, limit, outward),
                    None => push_out(p, &solid, limit),
                };
                if let Some(push) = push_out(self.positions[k], limit) {
                    self.positions[k] += push;
                }
                // The middle of the bone must stay outside as well.
                if i > 0 && env.rate != PhysicsRate::Simplified && layout.limits(k - 1)[c] > 0.0 {
                    let middle = (head + self.positions[k]) * 0.5;
                    let limit = limit.min(layout.limits(k - 1)[c]) * 0.94;
                    if let Some(push) = push_out(middle, limit) {
                        self.positions[k] += push;
                        self.positions[k - 1] += push;
                    }
                }
            }
            let p = &mut self.positions[k];
            if let Some(cradle) = env.cradle {
                *p = cradle.hold(*p);
            }
            p.y = p.y.max(floor + bone.radius);
            head = *p;
        }
    }

    /// Restores all bone lengths of a chain at once. Every particle weighs the same and pulls on its
    /// neighbours, so momentum is conserved and tips do not crack like a whip.
    fn solve_lengths(&mut self, chain: &Chain, root: Vec3) {
        // Tridiagonal system of the linearised distance constraints (Thomas algorithm).
        self.links.clear();
        let mut head = root;
        for (i, bone) in chain.bones.iter().enumerate() {
            let p = self.positions[chain.first + i];
            let delta = p - head;
            let distance = delta.length();
            let normal = if distance > 1e-6 {
                delta / distance
            } else {
                Vec3::NEG_Y
            };
            let error = distance - bone.length;
            self.links.push(match self.links.last() {
                None => (normal, 1.0, error),
                Some(&(previous, pivot, tension)) => {
                    let coupling = -previous.dot(normal) / pivot;
                    (
                        normal,
                        2.0 - coupling * coupling * pivot,
                        error - coupling * tension,
                    )
                }
            });
            head = p;
        }
        // Back substitution, from the tip.
        let mut next: Option<(Vec3, f32)> = None;
        for (i, &(normal, pivot, error)) in self.links.iter().enumerate().rev() {
            let pull = next.map_or(0.0, |(n, tension)| normal.dot(n) * tension);
            let tension = (error + pull) / pivot;
            let p = &mut self.positions[chain.first + i];
            *p -= normal * tension;
            if let Some((n, t)) = next {
                *p += n * t;
            }
            next = Some((normal, tension));
        }
    }

    /// Bone rotations that follow the particles without twisting. Also removes what is left of the
    /// length error and unfolds bends that the material would not allow.
    fn orient(&mut self, chain: &Chain, anchor: &Frame, floor: Option<f32>) {
        let mut head = anchor.point(chain.root);
        let mut parent = anchor.rotation;
        for (i, bone) in chain.bones.iter().enumerate() {
            let natural = parent * bone.rotation;
            let from = (natural * bone.tail).normalize_or(Vec3::NEG_Y);
            let to = (self.positions[chain.first + i] - head).normalize_or(from);
            let to = within(
                from,
                to,
                if i == 0 {
                    chain.traits.bend.0
                } else {
                    chain.traits.bend.1
                },
            );
            // The floor wins over the bend limit: cloth folds rather than sinking into the ground.
            let to = floor.map_or(to, |floor| {
                lifted(to, (floor + bone.radius - head.y) / bone.length)
            });
            let tail = head + to * bone.length;
            parent = (Quat::from_rotation_arc(from, to) * natural).normalize();
            self.positions[chain.first + i] = tail;
            self.rotations[chain.first + i] = parent;
            head = tail;
        }
    }
}

/// `direction` turned back until it is no more than `limit` radians away from `axis`.
fn within(axis: Vec3, direction: Vec3, limit: f32) -> Vec3 {
    let (sin, cos) = limit.sin_cos();
    let along = axis.dot(direction);
    if along >= cos {
        return direction;
    }
    let across = (direction - axis * along)
        .try_normalize()
        .unwrap_or_else(|| axis.any_orthonormal_vector());
    axis * cos + across * sin
}

/// `direction` raised in its vertical plane until it climbs at least `lowest`.
fn lifted(direction: Vec3, lowest: f32) -> Vec3 {
    if direction.y >= lowest || lowest <= -1.0 {
        return direction;
    }
    let climb = lowest.min(1.0);
    let ahead = direction.with_y(0.0).normalize_or(Vec3::X);
    ahead * (1.0 - climb * climb).sqrt() + Vec3::Y * climb
}

/// Shortest way out of a capsule inflated to `limit`.
fn push_out(p: Vec3, solid: &WorldCapsule, limit: f32) -> Option<Vec3> {
    let offset = solid.offset(p);
    let squared = offset.length_squared();
    if squared >= limit * limit {
        return None;
    }
    let distance = squared.sqrt();
    let normal = if distance > 1e-5 {
        offset / distance
    } else {
        solid
            .along
            .try_normalize()
            .map_or(Vec3::X, |along| along.any_orthonormal_vector())
    };
    Some(normal * (limit - distance))
}

/// Like [`push_out`], but along `outward`, also from behind the capsule: a knee that rises between
/// two strands of a skirt takes them along instead of parting them.
fn push_aside(p: Vec3, solid: &WorldCapsule, limit: f32, outward: Vec3) -> Option<Vec3> {
    let near = || push_out(p, solid, limit);
    let from = p - solid.a;
    let axis = solid.along * solid.scale.sqrt();
    let slope = outward.dot(axis);
    let across = outward - axis * slope;
    let speed = across.length();
    if speed < 0.2 {
        return near();
    }
    let out = across / speed;
    let offset = from - axis * from.dot(axis);
    let height = offset.dot(out);
    let aside = (offset - out * height).length_squared();
    let needed = (limit * limit - aside).max(0.0).sqrt();
    // Where the way out goes through the axis: past the ends there is nothing to go around.
    let crossing = from.dot(axis) - height / speed * slope;
    if aside >= limit * limit || !(0.0..=1.0 / solid.scale.sqrt()).contains(&crossing) {
        return near();
    }
    // Little by little, or the cloth would be thrown into the air.
    (height < needed).then(|| outward * ((needed - height) / speed).min(CATCH_UP))
}

/// Moves some of the `values` a part of the way towards their mean.
fn pull_together(values: &mut [Vec3], members: &[usize], share: f32) {
    let mean = members.iter().map(|&i| values[i]).sum::<Vec3>() / members.len() as f32;
    for &i in members {
        values[i] += (mean - values[i]) * share;
    }
}
