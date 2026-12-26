//! Renderer input. The application builds one [`SceneFrame`] per rendered frame.

use glam::{Mat4, Vec2, Vec3};

use crate::mesh::ModelData;
use crate::view::{Atmosphere, CameraView, Fx};

/// Handle returned by the renderer when a model is uploaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModelId(pub u32);

#[derive(Clone, Debug)]
pub struct RigidInstance {
    pub model: ModelId,
    pub transform: Mat4,
    pub fx: Fx,
}

#[derive(Clone, Debug)]
pub struct SkinnedInstance {
    pub model: ModelId,
    /// Stable key used to keep the previous palette for motion vectors.
    pub key: u64,
    /// World space skinning matrices (`world * joint * inverse_bind`).
    pub palette: Vec<Mat4>,
    /// World-space centre and radius used for culling, shadow fitting and fades.
    pub center: Vec3,
    pub radius: f32,
    /// World-space forward of the head, used by [`crate::material::Shading::Face`].
    pub face_forward: Vec3,
    pub fx: Fx,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLight {
    pub position: Vec3,
    pub radius: f32,
    /// Linear HDR radiance.
    pub color: Vec3,
}

/// Camera facing strip between two edges (sword trails, the energy beam, tracer rounds).
#[derive(Clone, Debug)]
pub struct Ribbon {
    pub kind: RibbonKind,
    /// `(edge_a, edge_b, life)`, oldest first; life 0 = just born, 1 = gone.
    pub points: Vec<(Vec3, Vec3, f32)>,
    /// Linear HDR colour.
    pub color: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RibbonKind {
    SwordTrail,
    /// `points` form the centre line; both edges are equal and the shader gives it width.
    EnergyBeam,
    Tracer,
}

/// One-shot particle effects. The renderer owns the particle simulation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxBurst {
    pub kind: FxKind,
    pub position: Vec3,
    /// Main direction (surface normal, slash direction...). May be zero.
    pub direction: Vec3,
    /// 1.0 = normal size/amount.
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FxKind {
    FootDust,
    LandDust,
    SlideDust,
    GrassClippings,
    WaterSplash,
    WaterRing,
    /// Small drops shed by a wet character.
    Drips,
    Bubbles,
    StoneChips,
    MetalSparks,
    /// Blue aether burst: sword hits, echo dissolve, checkpoint.
    AetherBurst,
    /// Wide flash ring plus sparks of a perfect parry.
    ParryFlash,
    DodgeAfterimage,
    /// Four-point star glint announcing an attack. `scale` < 0 draws it red (unblockable).
    TelegraphGlint,
    MuzzleFlashBlue,
    MuzzleFlashRed,
    HealMotes,
    /// Orange-red explosion with smoke.
    Explosion,
    /// Falling rubble and dust curtain.
    Collapse,
    GrappleSpark,
}

/// A grass blade clump. Placed once by the level art, culled and animated on the GPU.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GrassBlade {
    pub position: [f32; 3],
    /// Metres. Meadow ~0.25-0.45, tall stealth grass ~1.1-1.5.
    pub height: f32,
    /// Facing angle in radians.
    pub yaw: f32,
    /// 0..1 variation used for hue, stiffness and phase.
    pub seed: f32,
    /// 0 = meadow, 1 = tall tactical grass.
    pub tall: f32,
    /// 0..1 chance of carrying a flower head.
    pub flower: f32,
}

/// Something that pushes grass aside and disturbs the water surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Displacer {
    pub position: Vec3,
    pub radius: f32,
    pub velocity: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterBody {
    pub center: Vec2,
    pub half_extent: Vec2,
    /// World height of the calm surface.
    pub level: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waterfall {
    /// Centre of the lip and of the foot.
    pub top: Vec3,
    pub bottom: Vec3,
    pub width: f32,
}

/// Everything that is uploaded once per level.
#[derive(Clone, Debug, Default)]
pub struct StaticScene {
    /// Models with all their placements.
    pub models: Vec<(ModelData, Vec<Mat4>)>,
    pub grass: Vec<GrassBlade>,
    pub water: Vec<WaterBody>,
    pub waterfalls: Vec<Waterfall>,
    pub lights: Vec<PointLight>,
    /// Boxes `(min, max)` in which petals, dust motes and aether specks drift.
    pub ambient_motes: Vec<(Vec3, Vec3)>,
    /// Direction *towards* the sun.
    pub sun_direction: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct SceneFrame {
    /// Seconds since the application started (drives wind, water and glows).
    pub time: f32,
    /// Real time since the previous frame.
    pub dt: f32,
    pub camera: CameraView,
    pub atmosphere: Atmosphere,
    pub rigid: Vec<RigidInstance>,
    pub skinned: Vec<SkinnedInstance>,
    pub ribbons: Vec<Ribbon>,
    pub bursts: Vec<FxBurst>,
    pub lights: Vec<PointLight>,
    pub displacers: Vec<Displacer>,
}
