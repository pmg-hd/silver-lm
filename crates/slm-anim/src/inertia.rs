//! Inertialised transitions.
//!
//! Instead of playing two motions at once while they cross-fade, the difference between the last
//! shown pose and the new motion is remembered when the motion changes and decays like a critically
//! damped spring. The new motion is in charge from the first frame, so attacks and dodges stay
//! responsive, and neither the pose nor its velocity ever jumps.

use glam::{Quat, Vec3};

use crate::skeleton::Pose;

/// Fastest joint speed carried into a new motion, rad/s.
const MAX_SPIN: f32 = 14.0;
const MAX_DRIFT: f32 = 4.0;

/// Angle from which a joint takes longer to join the new motion, and how much longer per radian.
const FAR: f32 = 0.7;
const FAR_DELAY: f32 = 0.45;

#[derive(Clone, Copy, Debug, Default)]
struct Offset {
    value: Vec3,
    velocity: Vec3,
    /// Response of this joint, 1/s.
    omega: f32,
}

impl Offset {
    /// Exact solution of a critically damped spring at rest in zero.
    fn decay(&mut self, dt: f32) {
        let omega = self.omega;
        let j = self.velocity + self.value * omega;
        let e = (-omega * dt).exp();
        self.velocity = (self.velocity - j * omega * dt) * e;
        self.value = (self.value + j * dt) * e;
    }
}

#[derive(Clone, Debug)]
pub struct Inertia {
    joints: Vec<Offset>,
    pelvis: Offset,
    shown: Option<Pose>,
    shown_velocity: (Vec<Vec3>, Vec3),
}

impl Default for Inertia {
    fn default() -> Self {
        Self {
            joints: Vec::new(),
            pelvis: Offset::default(),
            shown: None,
            shown_velocity: (Vec::new(), Vec3::ZERO),
        }
    }
}

impl Inertia {
    /// The next [`Inertia::apply`] starts a transition that is practically over after `duration`.
    pub fn start(&mut self, pose: &Pose, duration: f32) {
        let Some(shown) = &self.shown else { return };
        let omega = 5.0 / duration.max(0.02);
        self.joints.resize(pose.rotations.len(), Offset::default());
        for (i, offset) in self.joints.iter_mut().enumerate() {
            offset.value =
                shortest(shown.rotations[i] * pose.rotations[i].inverse()).to_scaled_axis();
            let velocity = self.shown_velocity.0.get(i).copied().unwrap_or(Vec3::ZERO);
            offset.velocity = velocity.clamp_length_max(MAX_SPIN);
            // An arm on the other side of the body must not snap across it in two frames.
            offset.omega = omega / (1.0 + FAR_DELAY * (offset.value.length() - FAR).max(0.0));
        }
        self.pelvis.value = shown.pelvis - pose.pelvis;
        self.pelvis.velocity = self.shown_velocity.1.clamp_length_max(MAX_DRIFT);
        self.pelvis.omega = omega;
    }

    /// The actor turned by `turn` around its axis at once, which no body does. What was shown stays
    /// where it is, and the turn is caught up with in `duration`. `root` carries all other joints.
    pub fn rebase(&mut self, root: usize, turn: f32, duration: f32) {
        let Some(shown) = &mut self.shown else { return };
        shown.rotations[root] = Quat::from_rotation_y(-turn) * shown.rotations[root];
        self.joints.resize(shown.rotations.len(), Offset::default());
        let offset = &mut self.joints[root];
        offset.value.y -= turn;
        offset.omega = 5.0 / duration.max(0.02);
    }

    /// Adds what is left of the transition to `pose` and remembers the result.
    pub fn apply(&mut self, pose: &mut Pose, dt: f32) {
        for (offset, rotation) in self.joints.iter_mut().zip(&mut pose.rotations) {
            offset.decay(dt);
            if offset.value.length_squared() > 1e-10 {
                *rotation = (Quat::from_scaled_axis(offset.value) * *rotation).normalize();
            }
        }
        self.pelvis.decay(dt);
        pose.pelvis += self.pelvis.value;

        match &mut self.shown {
            Some(shown) if dt > 1e-5 => {
                let (spin, drift) = &mut self.shown_velocity;
                spin.clear();
                spin.extend(
                    shown
                        .rotations
                        .iter()
                        .zip(&pose.rotations)
                        .map(|(old, new)| shortest(*new * old.inverse()).to_scaled_axis() / dt),
                );
                *drift = (pose.pelvis - shown.pelvis) / dt;
                shown.clone_from(pose);
            }
            Some(_) => {}
            None => self.shown = Some(pose.clone()),
        }
    }
}

fn shortest(q: Quat) -> Quat {
    if q.w < 0.0 { -q } else { q }
}
