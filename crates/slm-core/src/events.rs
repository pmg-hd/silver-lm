//! One-shot things that happened during a simulation tick.
//!
//! The application forwards them to audio (sounds and stingers), to the renderer (particle bursts,
//! see [`crate::scene::FxBurst`]) and to pad rumble. The simulation never waits for an answer.

use glam::Vec3;

/// What a foot, a blade or a bullet touched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SurfaceKind {
    #[default]
    Stone,
    Grass,
    Dirt,
    Water,
    Metal,
    Crystal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropSound {
    PodOpen,
    AltarRelease,
    GateGrind,
    GateThud,
    StatueAwaken,
    BarrierUp,
    BarrierDown,
    MechanismClick,
    CoreHum,
    ChargeBeep,
    ChargeExplosion,
}

/// A foot of the animated picture coming down on something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footfall {
    pub kind: crate::view::ActorKind,
    pub pos: Vec3,
    pub surface: SurfaceKind,
    /// 0 shifting her weight .. 1 sprinting.
    pub force: f32,
    /// Seconds between the heel and the ball of the foot; 0 when it lands flat.
    pub roll: f32,
}

/// Something solid that falls or is thrown, with a size and a material of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    /// Tower shield of the Warden.
    Shield,
    /// A soldier in light armour.
    Trooper,
    Guardian,
    Warden,
    Drone,
    /// A sword meeting a wall instead of a body.
    Blade,
    /// Debris, rubble and casings.
    Piece(crate::view::Piece),
}

impl Thing {
    /// What the body of an actor is when it hits the floor. Silver has recordings of her own, and
    /// echoes are made of light.
    pub fn body(kind: crate::view::ActorKind) -> Option<Self> {
        use crate::view::ActorKind;
        match kind {
            ActorKind::Trooper | ActorKind::Soren => Some(Self::Trooper),
            ActorKind::Guardian => Some(Self::Guardian),
            ActorKind::Warden => Some(Self::Warden),
            ActorKind::Drone => Some(Self::Drone),
            ActorKind::Silver | ActorKind::Resident(_) | ActorKind::Passerby(_) | ActorKind::Echo => None,
        }
    }
}

/// Two things meeting. The sound follows from what they are and how hard they meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub pos: Vec3,
    pub thing: Thing,
    /// What it hits.
    pub surface: SurfaceKind,
    /// Metres per second towards the surface.
    pub speed: f32,
}

/// What slides, scrapes or rolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slider {
    /// Silver on the ground.
    Boots,
    /// Her hand along a wall.
    Hand,
    Blade,
    /// Tower shield of the Warden.
    Shield,
    Piece(crate::view::Piece),
}

/// Two things rubbing against each other. Unlike an event it lasts: it is there in every picture
/// for as long as they do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rub {
    /// Tells one contact from the others while it lasts.
    pub key: u64,
    pub what: Slider,
    pub surface: SurfaceKind,
    pub pos: Vec3,
    pub velocity: Vec3,
    /// 1 slides, 0 rolls without slipping.
    pub slip: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GameEvent {
    // --- Locomotion ---
    /// Noise of Silver walking, for the ears of her enemies. What the player hears and sees comes
    /// from the animated feet instead: see [`Footfall`].
    Footstep { pos: Vec3, surface: SurfaceKind, intensity: f32 },
    Jump { pos: Vec3, surface: SurfaceKind },
    /// Stamina starts to recover after a sustained sprint.
    CatchBreath,
    /// `impact` 0..1; above ~0.6 the character rolls out of it.
    Land { pos: Vec3, surface: SurfaceKind, impact: f32 },
    SlideStart { pos: Vec3 },
    SlideEnd { pos: Vec3 },
    WallRunStart { pos: Vec3 },
    LedgeGrab { pos: Vec3 },
    Climb { pos: Vec3 },
    GrappleFire { from: Vec3, to: Vec3 },
    GrappleAttach { pos: Vec3 },
    GrappleRelease { pos: Vec3 },
    WaterEnter { pos: Vec3, speed: f32 },
    WaterExit { pos: Vec3 },
    Submerge,
    Surface,
    SwimStroke { pos: Vec3 },
    GrassRustle { pos: Vec3, intensity: f32 },

    // --- Combat ---
    SwordDraw { pos: Vec3 },
    /// `combo` counts from 0; `heavy` marks launcher and plunge attacks.
    SwordSwing { pos: Vec3, dir: Vec3, combo: u8, heavy: bool },
    SwordHit { pos: Vec3, dir: Vec3, surface: SurfaceKind, heavy: bool },
    /// Start of a punch or kick. One per swing, regardless of the number of targets.
    MeleeSwing { combo: u8 },
    /// A gauntlet or boot landing, including the immediate return from a hand parry.
    MeleeHit { pos: Vec3, dir: Vec3, heavy: bool },
    PistolDraw { pos: Vec3 },
    PistolReload { pos: Vec3 },
    PistolShot { muzzle: Vec3, dir: Vec3, left_hand: bool },
    EnemyShot { muzzle: Vec3, dir: Vec3 },
    BulletImpact { pos: Vec3, normal: Vec3, surface: SurfaceKind },
    /// Bright glint shown exactly one parry lead time before an attack connects.
    EnemyTelegraph { pos: Vec3, unblockable: bool },
    /// Somebody out of her sight begins a blow: a low breath, well before the glint.
    BlowComing { pos: Vec3 },
    /// `turned`: under a blow from behind, and on into an answer.
    Parry { pos: Vec3, dir: Vec3, perfect: bool, turned: bool },
    /// Silver takes off towards the next enemy.
    Leap { pos: Vec3, dir: Vec3 },
    /// Her hand closes around somebody.
    Seize { pos: Vec3 },
    /// She lets him go at this speed.
    Throw { pos: Vec3, velocity: Vec3 },
    Dodge { pos: Vec3, perfect: bool },
    PlayerHurt { pos: Vec3, amount: f32 },
    PlayerDown { pos: Vec3 },
    PlayerRespawn { pos: Vec3 },
    Heal { pos: Vec3 },
    EnemyAlert { pos: Vec3 },
    EnemyStagger { pos: Vec3 },
    EnemyDeath { pos: Vec3, kind: crate::view::ActorKind },
    ShieldTorn { pos: Vec3 },
    /// Something heavy came down. Enemies notice it up to `noise` metres away.
    Impact { hit: Impact, noise: f32 },
    Takedown { pos: Vec3 },
    /// A crate comes apart.
    CrateBreak { pos: Vec3 },
    CombatStart,
    CombatEnd,

    // --- World and story ---
    Prop { pos: Vec3, sound: PropSound },
    Checkpoint,
    PickupVial { pos: Vec3 },
    PickupRelic { pos: Vec3 },
    /// Ground shake; `strength` 0..1.
    Quake { strength: f32, seconds: f32 },
    /// A piece of the bridge let go.
    Collapse { pos: Vec3, size: f32 },
    /// The player performed a move being taught by an echo; the echo dissolves in approval.
    EchoFulfilled { pos: Vec3 },
    /// A spoken line started. `key` is the localisation key.
    Line { key: &'static str, speaker: crate::ui_model::Speaker },
    PrologueComplete,
}
