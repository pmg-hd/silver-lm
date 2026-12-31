//! Level art: dresses the blockout of `slm-level` with ruins, cliffs, plants and props.
//!
//! Everything is generated from [`slm_level::layout`] and a handful of seeds, so the same scene
//! comes out on every machine. `kit` holds the modelling tools, the other modules the parts of the
//! world. Textures are painted offline by `tools/textures/generate.py`.
//!
//! The public surface below is the contract used by the application crate. Keep the signatures.

mod camp;
mod canopy;
mod causeway;
mod dress;
mod garden;
mod kit;
mod masonry;
mod organic;
mod ornament;
mod props;
pub use props::pistol_holster;
mod sanctum;
mod scene;
mod skyline;
mod valley;
mod quarry;
mod aurelia;
mod temple;

use glam::{Mat4, Vec3};
use slm_core::mesh::ModelData;
use slm_core::scene::StaticScene;
use slm_core::view::PropKind;

/// Direction towards the sun (unit): behind the player's right shoulder along the whole route. It
/// rakes the causeway, falls through the breach of the sanctum dome and lights Aurelia frontally.
pub(crate) const SUN: Vec3 = Vec3::new(0.538_8, 0.678_5, 0.498_9);

/// Generates the whole static scene. Deterministic; runs once while the title screen loads.
pub fn build_static() -> StaticScene {
    scene::build()
}

/// Model for a movable prop, centred on its own origin. `BridgeSlab(i)` differs per index.
pub fn build_prop(kind: PropKind) -> ModelData {
    props::build(kind)
}

/// Motion of a prop's own parts (lid hinge, spinning auger, trembling core, rising curtain).
/// Multiply it to the right of [`slm_core::view::PropView::transform`].
pub fn prop_pose(kind: PropKind, state: f32, time: f32) -> Mat4 {
    props::pose(kind, state, time)
}

/// Socket of the sword while it stands in the altar, relative to the `AltarSword` prop.
pub fn altar_sword_socket() -> Mat4 {
    props::altar_sword_socket()
}
