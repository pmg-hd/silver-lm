//! Read-only picture of the simulation after a tick. Produced by `slm-game`.

use glam::{Mat4, Quat, Vec3};
use serde::Deserialize;

use crate::audio::AudioState;
use crate::duet::{DuetId, DuetRole};
use crate::events::{GameEvent, Rub};
use crate::math::{wrap_angle, yaw_of};
use crate::ui_model::HudModel;

/// Everything with a skeleton or an individual look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActorKind {
    Silver,
    /// Aether memory of a Silver Valkyrie: Silver's model drawn with the ghost shader.
    Echo,
    /// Stone and silver mechanical guardian (~2.3 m). Melee only.
    Guardian,
    /// Mini-boss guardian (~3.4 m) carrying a tower shield that the grapple can tear off.
    Warden,
    /// Iron Syndicate rifleman.
    Trooper,
    /// Hovering Syndicate scout. No skeleton: drawn as a rigid prop with spinning parts.
    Drone,
    /// Soren Halberg.
    Soren,
    Resident(Resident),
    Passerby(Passerby),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Passerby {
    Shopper,
    Porter,
    Scholar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Resident {
    Iria,
    Mara,
    Teo,
    Alba,
    Ines,
}

/// Stable identity of an actor between frames (animation state is keyed by it).
pub type ActorId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Side {
    #[serde(alias = "L")]
    Left,
    #[serde(alias = "R")]
    Right,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Where something is around a body, from its own point of view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quarter {
    Front,
    Back,
    Left,
    Right,
}

impl Quarter {
    /// Quarter of the direction `toward` around a body that faces `yaw`.
    pub fn of(yaw: f32, toward: Vec3) -> Self {
        use std::f32::consts::FRAC_PI_4;
        let angle = wrap_angle(yaw_of(toward) - yaw);
        if angle.abs() <= FRAC_PI_4 {
            Self::Front
        } else if angle.abs() >= 3.0 * FRAC_PI_4 {
            Self::Back
        } else if angle > 0.0 {
            Self::Left
        } else {
            Self::Right
        }
    }
}

/// How she travels to the next enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeapStyle {
    /// Low turn over a short gap.
    Spin,
    /// Forward somersault.
    Flip,
    /// Hands on the shoulders of whoever is in the way.
    Over,
}

/// What the body is doing. The simulation owns timing; animation only visualises it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// Grounded movement; idle, walk, run and sprint are blended from `velocity`.
    Ground,
    /// Grounded movement while crouched.
    Crouch,
    JumpStart,
    /// Airborne, rising or falling according to `velocity.y`.
    Air,
    Land {
        hard: bool,
    },
    /// Forward roll out of a fast landing.
    LandRoll,
    Slide,
    WallRun {
        side: Side,
    },
    /// Hanging from a ledge by the hands.
    LedgeHang,
    /// Pulling up; `t` follows `progress`.
    LedgeClimb,
    /// Low obstacle vault.
    Vault,
    /// Hanging from the energy beam; the hand reaches for the beam origin in `reach`.
    Swing,
    /// Being reeled towards a grapple point or an enemy.
    Zip,
    /// Standing and yanking a mechanism or a shield with the beam.
    Pull,
    /// Surface swimming (idle/forward from velocity).
    Swim,
    /// Submerged swimming, body pitched along velocity.
    Dive,
    /// Close combat jab, cross and spinning kick.
    Melee { step: u8 },
    /// Light combo step, 0..=3.
    Light {
        step: u8,
    },
    /// Launcher uppercut slash.
    Launcher,
    /// Light attack while airborne, 0..=2.
    AirLight {
        step: u8,
    },
    /// Downward slam.
    Plunge,
    /// Guard raised; becomes `ParryDeflect` when it catches something.
    ParryStance,
    ParryDeflect,
    /// Directional evasive dash. `dir` is in character space (x right, z backwards).
    Dodge {
        dir: Vec3,
    },
    /// Flight to the next enemy and the cut she arrives with. `progress` covers all of it.
    Leap {
        style: LeapStyle,
    },
    /// Half of a move for two. Everything else about it is in [`BodyState::duet`].
    Duet {
        id: DuetId,
        role: DuetRole,
    },
    Takedown,
    Hurt,
    Knockdown,
    Death,
    /// Lying in the stasis pod and getting up; `progress` 0..1.
    Wake,
    Interact,
    /// Pulling the sword out of the altar.
    TakeSword,
    TakePistols,
    Drink,
    // --- Enemies ---
    /// Dormant statue pose.
    Dormant,
    /// Attack wind-up, swing and recovery; `variant` selects the clip, `progress` covers all three.
    EnemyAttack {
        variant: u8,
    },
    /// Rifle shouldered and aiming along `aim`.
    EnemyAim,
    Stagger,
    /// Thrown in the air by the launcher.
    Juggled,
    /// Flying out of her hands, or knocked over by somebody who does.
    Thrown,
    /// Looking around / suspicious.
    Search,
    /// Standing with arms folded, talking.
    Talk,
}

/// A move two bodies make together, as one of them needs to know it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DuetView {
    pub id: DuetId,
    pub role: DuetRole,
    pub partner: ActorId,
    /// Pair frame: origin, and heading of its -Z, which points from the lead to the partner.
    pub anchor: Vec3,
    pub yaw: f32,
    /// Authored seconds. The simulation has already stretched them.
    pub clock: f32,
}

/// Contextual follow-ups to a weapon change in combat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchAttack {
    RisingSlash,
    LungeSlash,
    SpinKick,
    Backflip,
}

/// Input of the animation system for one actor.
#[derive(Clone, Debug)]
pub struct BodyState {
    pub motion: Motion,
    pub switch_attack: Option<SwitchAttack>,
    /// Seconds since `motion` was entered.
    pub time: f32,
    /// Normalised progress for timed motions, or the cyclic stroke phase when swimming.
    /// Zero for motions without simulation-driven timing.
    pub progress: f32,
    /// World velocity in m/s.
    pub velocity: Vec3,
    pub grounded: bool,
    pub ground_normal: Vec3,
    /// World direction both arms (Silver: pistols) or the rifle aim along. Overlays the upper body.
    pub aim: Option<Vec3>,
    /// Seconds since the left / right pistol fired, for recoil.
    pub recoil: [f32; 2],
    /// Normalized progress through the dual pistol reload.
    pub reload: Option<f32>,
    /// World direction of the last blow taken, as long as it was strong (0..1), and seconds since then.
    pub blow: Vec3,
    pub since_blow: f32,
    /// World point the head and eyes turn to.
    pub look_at: Option<Vec3>,
    /// World point the right hand reaches for (beam origin, ledge, lever).
    pub reach: Option<Vec3>,
    /// World points for both hands when holding a ledge, `[left, right]`.
    pub hand_holds: Option<[Vec3; 2]>,
    /// Turn rate in rad/s, used for leaning.
    pub turn_rate: f32,
    /// 0..1, drives heavier breathing and posture.
    pub exertion: f32,
    /// 0..1 facial expression weights.
    pub face: Expression,
    /// Set while `motion` is [`Motion::Duet`].
    pub duet: Option<DuetView>,
}

impl Default for BodyState {
    fn default() -> Self {
        Self {
            motion: Motion::Ground,
            switch_attack: None,
            time: 0.0,
            progress: 0.0,
            velocity: Vec3::ZERO,
            grounded: true,
            ground_normal: Vec3::Y,
            aim: None,
            recoil: [10.0; 2],
            reload: None,
            blow: Vec3::ZERO,
            since_blow: 10.0,
            look_at: None,
            reach: None,
            hand_holds: None,
            turn_rate: 0.0,
            exertion: 0.0,
            face: Expression::default(),
            duet: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Expression {
    pub blink: f32,
    pub smile: f32,
    pub focus: f32,
    pub pain: f32,
    pub mouth_open: f32,
}

/// Silver's selected fighting style, independent of weapon ownership.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CombatStyle {
    #[default]
    Unarmed,
    Sword,
    Pistols,
}

/// Which weapon models are visible and where they sit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loadout {
    pub unarmed: bool,
    pub has_sword: bool,
    pub has_pistols: bool,
    /// 0 = sword stored on the back, 1 = in the right hand.
    pub sword_out: f32,
    /// 0 = holstered on the thighs, 1 = in both hands.
    pub pistols_out: f32,
    /// Aether glow of the blade, 0..1 (rises on parry and heavy attacks).
    pub blade_charge: f32,
    /// Trail intensity while the blade is cutting, 0..1.
    pub blade_trail: f32,
    /// Warden only: the tower shield is still attached.
    pub shield: bool,
    /// Soldiers only: the rifle is not in their hands.
    pub disarmed: bool,
}

/// Per-instance shading effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fx {
    /// 0 dry .. 1 soaked.
    pub wetness: f32,
    /// 0 solid .. 1 fully dissolved into aether motes.
    pub dissolve: f32,
    /// 0 normal .. 1 translucent aether hologram.
    pub ghost: f32,
    /// Additive hit flash, linear RGB.
    pub flash: [f32; 3],
    /// Multiplies emissive details (guardian runes, crystals).
    pub glow: f32,
    /// Fades close to the camera so the player is never hidden by their own character.
    pub near_fade: f32,
    /// 0 none .. 1 full share of the light that keeps the heroine readable anywhere.
    pub hero: f32,
}

impl Default for Fx {
    fn default() -> Self {
        Self {
            wetness: 0.0,
            dissolve: 0.0,
            ghost: 0.0,
            flash: [0.0; 3],
            glow: 1.0,
            near_fade: 1.0,
            hero: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ActorView {
    pub id: ActorId,
    pub kind: ActorKind,
    /// Feet position.
    pub position: Vec3,
    pub rotation: Quat,
    pub body: BodyState,
    pub loadout: Loadout,
    pub fx: Fx,
}

/// Movable or stateful pieces of the level. Static architecture never appears here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PropKind {
    /// Half of the stasis pod shell, 0 left and 1 right; `state` 0 closed .. 1 open.
    PodWing(u8),
    /// Weapon altar; `state` 1 while the sword is still in it.
    AltarSword,
    /// Temple gate slab; the transform moves, `state` = opening 0..1.
    TempleGate,
    /// Counterweight ring pulled by the grapple.
    GateRing,
    /// Floating crystal ring used as swing anchor; `state` = highlight 0..1.
    GrappleAnchor,
    /// Grooved wheel and hand grip suspended from the canopy cable.
    CableRunner,
    /// Aether curtain that seals the arena; `state` = opacity.
    Barrier,
    /// One slab of the collapsing bridge (index into `slm_level` dynamic solids).
    BridgeSlab(u8),
    /// The regulator core above the arena; `state` 0 calm .. 1 unstable.
    Core,
    /// Healing vial pickup.
    Vial,
    /// Sunken relic at the bottom of the lake.
    Relic,
    Mailbag,
    Kite,
    Spool,
    Wick,
    /// Syndicate demolition charge; `state` blinks.
    Charge,
    /// Syndicate extraction drill; `state` = spinning 0..1.
    Drill,
    /// Destructible crate; `state` 1 intact.
    Crate,
    /// Warden shield after being torn off.
    WardenShield,
    /// Something small and loose that obeys physics.
    Piece(Piece),
}

/// What breaks off, falls down or is thrown out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Piece {
    /// Side of a crate, thin along Z.
    Panel,
    /// Edge of a crate, long along Z.
    Beam,
    /// Chunk of stone, larger with the number.
    Rubble(u8),
    /// Spent casing, standing along Y.
    Casing,
}

impl Piece {
    /// Sizes of rubble.
    pub const RUBBLE: u8 = 4;

    pub fn all() -> impl Iterator<Item = Self> {
        [Self::Panel, Self::Beam, Self::Casing]
            .into_iter()
            .chain((0..Self::RUBBLE).map(Self::Rubble))
    }

    /// Half extents, shared by the model and the solver.
    pub fn half(self) -> Vec3 {
        match self {
            Self::Panel => Vec3::new(0.44, 0.44, 0.022),
            Self::Beam => Vec3::new(0.05, 0.05, 0.49),
            Self::Rubble(size) => {
                Vec3::new(0.055, 0.038, 0.046) * [1.0, 1.9, 3.0, 4.4][size as usize]
            }
            Self::Casing => Vec3::new(0.009, 0.026, 0.009),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PropView {
    pub kind: PropKind,
    pub transform: Mat4,
    pub state: f32,
    pub fx: Fx,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileView {
    pub position: Vec3,
    pub direction: Vec3,
    /// Player shots are aether blue, Syndicate shots are unstable red.
    pub hostile: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamView {
    /// `None` = right bracer of Silver (resolved by the application from the hand socket).
    pub from: Option<Vec3>,
    pub to: Vec3,
    /// 0..1 while shooting out, 1 when attached.
    pub extension: f32,
    /// Slack makes the beam sag and wobble.
    pub slack: f32,
}

/// Lens of a staged shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    /// Metres from the camera to what stays sharp.
    pub distance: f32,
    /// 0..1, how much everything else blurs. Shots fade this instead of moving the focus.
    pub blur: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraView {
    pub position: Vec3,
    pub rotation: Quat,
    /// Vertical field of view in radians.
    pub fov_y: f32,
    /// `None` disables depth of field.
    pub focus: Option<Focus>,
}

impl Default for CameraView {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 1.6, 4.0),
            rotation: Quat::IDENTITY,
            fov_y: 0.9,
            focus: None,
        }
    }
}

/// Global state of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    /// Simulation speed currently applied (perfect dodge slows time down).
    pub time_scale: f32,
    /// 0..1 desaturated blue vignette of the perfect dodge.
    pub focus_time: f32,
    /// 0..1 how deep the fracture has progressed: reddens the horizon and shakes the sky.
    pub fracture: f32,
    /// Horizontal wind velocity in m/s.
    pub wind: Vec3,
    /// 0..1 full screen fade; colour is black below 0.5 brightness flag.
    pub fade: f32,
    pub fade_white: bool,
    /// 0..1 crouched inside tall grass: blades near the screen centre are dithered away.
    pub grass_hidden: f32,
}

impl Default for Atmosphere {
    fn default() -> Self {
        Self {
            time_scale: 1.0,
            focus_time: 0.0,
            fracture: 0.0,
            wind: Vec3::new(1.2, 0.0, -0.6),
            fade: 0.0,
            fade_white: false,
            grass_hidden: 0.0,
        }
    }
}

/// Output of one simulation tick.
#[derive(Clone, Debug, Default)]
pub struct GameView {
    /// Simulated seconds since the level started.
    pub time: f64,
    /// Index 0 is always Silver.
    pub actors: Vec<ActorView>,
    pub props: Vec<PropView>,
    pub projectiles: Vec<ProjectileView>,
    pub beams: Vec<BeamView>,
    pub camera: CameraView,
    pub atmosphere: Atmosphere,
    pub hud: HudModel,
    pub audio: AudioState,
    /// What slides or rolls right now.
    pub rubs: Vec<Rub>,
    pub events: Vec<GameEvent>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarters_go_round_the_body() {
        // Facing -X, so -Z is on the right.
        let yaw = std::f32::consts::FRAC_PI_2;
        for (toward, quarter) in [
            (Vec3::NEG_X, Quarter::Front),
            (Vec3::X, Quarter::Back),
            (Vec3::NEG_Z, Quarter::Right),
            (Vec3::Z, Quarter::Left),
        ] {
            assert_eq!(Quarter::of(yaw, toward), quarter);
        }
    }
}
