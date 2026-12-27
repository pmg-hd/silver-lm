//! Character assets, skeletal animation and secondary motion.
//!
//! The application loads one [`CharacterAsset`] per model and one [`ClipLibrary`], keeps an
//! [`Animator`] per actor, and feeds it the [`slm_core::view::ActorView`] of every frame.
//!
//! How a frame is built, from the simulation to the palette:
//!
//! 1. `motions` turns the [`slm_core::view::Motion`] of the actor into a full pose: library clips
//!    warped onto the timing of the simulation, plus inverse kinematics where the world matters;
//! 2. `inertia` hides the seam between the previous motion and the new one;
//! 3. `layers` carries and aims weapons, turns the head and breathes;
//! 4. `feet` plants the soles on the real ground and leans the body over them;
//! 5. `springs` simulates hair and cloth, `face` appends expressions, `sockets` places weapons.

mod animator;
mod asset;
mod body;
mod clips;
mod duet;
#[cfg(test)]
mod duet_check;
mod face;
mod feet;
mod gait;
mod ik;
mod inertia;
mod layers;
mod motions;
pub mod people;
mod skeleton;
mod sockets;
mod springs;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod tread;
mod tumble;

pub use animator::{AnimEnv, Animator, FindJoint};
pub use asset::{CharacterAsset, load_rigid, load_rigid_placed};
pub use clips::{Clip, ClipId, ClipLibrary};
pub use gait::step_length;
pub use sockets::Sockets;
pub use tread::Footfall;
pub use tumble::Thud;
