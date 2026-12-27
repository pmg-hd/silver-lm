//! What the HUD should show. Pure data; layout, springs and text live in `slm-ui`.

use glam::Vec3;

use crate::input::Buttons;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Speaker {
    Silver,
    Soren,
    /// Voices kept by the echoes of the Order.
    Echo,
    Trooper,
}

impl Speaker {
    /// Localisation key of the displayed name.
    pub fn name_key(self) -> &'static str {
        match self {
            Speaker::Silver => "speaker.silver",
            Speaker::Soren => "speaker.soren",
            Speaker::Echo => "speaker.echo",
            Speaker::Trooper => "speaker.trooper",
        }
    }
}

/// Where a prompt is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PromptAnchor {
    /// Pinned to a world position, clamped to the screen edges.
    World(Vec3),
    /// Small glyph floating beside Silver.
    BesidePlayer,
}

/// An input glyph. The tutorial never pauses the game nor opens a text box: this small floating
/// glyph is the loudest thing it can do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prompt {
    /// Stable identity so the UI can animate it in and out.
    pub id: u32,
    pub anchor: PromptAnchor,
    pub glyph: PromptGlyph,
    /// Optional one or two word verb (localisation key), shown only at the highest hint level.
    pub label: Option<&'static str>,
    /// 0..1 fade requested by the simulation.
    pub alpha: f32,
    /// Ring around the glyph for hold / timing prompts, 0..1. For parry prompts it closes in and
    /// reaches 1 exactly when the button should be pressed.
    pub ring: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptGlyph {
    Move,
    Look,
    Press(Buttons),
    Hold(Buttons),
    /// Two buttons in sequence or together, e.g. sprint + crouch.
    Combo(Buttons, Buttons),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subtitle {
    pub speaker: Speaker,
    pub key: &'static str,
    /// Seconds since the line started and its total length.
    pub time: f32,
    pub duration: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnemyBar {
    pub id: u32,
    /// World position above the head.
    pub position: Vec3,
    pub health: f32,
    /// 0..1, a full bar means the next hit breaks the guard.
    pub stagger: f32,
    pub targeted: bool,
    /// 0..1 awareness meter while the enemy is only suspicious; `None` once in combat.
    pub awareness: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossBar {
    pub name_key: &'static str,
    pub health: f32,
    pub stagger: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reticle {
    /// World point currently aimed at.
    pub target: Vec3,
    pub on_enemy: bool,
    /// 0..1 bloom after shots.
    pub spread: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrappleMarker {
    pub position: Vec3,
    /// 0..1, 1 = in range and usable right now.
    pub ready: f32,
}

/// A blow on its way, shown at the edge of the screen while its owner is out of sight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warning {
    /// World position of whoever strikes.
    pub pos: Vec3,
    /// Seconds until it lands.
    pub left: f32,
    pub unblockable: bool,
}

/// Large centred text cards (area names, final title).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub title_key: &'static str,
    pub subtitle_key: Option<&'static str>,
    pub time: f32,
    pub duration: f32,
}

#[derive(Clone, Debug, Default)]
pub struct HudModel {
    pub health: f32,
    /// Aether energy for the grapple and heavy attacks, 0..1.
    pub aether: f32,
    pub vials: u8,
    /// Remaining oxygen 0..1 while submerged, drawn as a thin ring around Silver.
    pub oxygen: Option<f32>,
    /// World position of Silver's hips (anchor for diegetic elements).
    pub player_anchor: Vec3,
    /// True while bars should stay on screen; the UI fades them out otherwise.
    pub in_combat: bool,
    pub prompts: Vec<Prompt>,
    pub subtitle: Option<Subtitle>,
    pub enemies: Vec<EnemyBar>,
    pub boss: Option<BossBar>,
    pub reticle: Option<Reticle>,
    pub grapple: Option<GrappleMarker>,
    pub lock_on: Option<Vec3>,
    pub card: Option<Card>,
    /// 0..1 cinematic bars.
    pub letterbox: f32,
    /// World positions damage recently came from with their remaining life 0..1.
    pub threats: Vec<(Vec3, f32)>,
    /// Blows that have not landed yet and that she cannot see.
    pub warnings: Vec<Warning>,
    /// Links of the current chain. Never drawn as a number.
    pub flow: u32,
    /// The chain is long enough for the group finisher.
    pub finisher_ready: bool,
}
