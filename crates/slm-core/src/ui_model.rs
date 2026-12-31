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
    /// Progress of a held action, 0..1. Defence cues are immediate taps.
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
    /// A visible attacker in a crowd. Hidden blows use the directional warning instead.
    pub attack: Option<Warning>,
    /// 0..1 awareness meter while the enemy is only suspicious; `None` once in combat.
    pub awareness: Option<f32>,
    /// Seconds remaining on the short confirmation above a newly alerted enemy.
    pub alert_flash: f32,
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

/// A blow on its way, shown above the attacker or at the edge of the screen.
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

/// Six rounds in each pistol. The reserve is unlimited.
pub const PISTOL_CAPACITY: u8 = 12;

#[derive(Clone, Debug, Default)]
pub struct HudModel {
    pub talents: crate::talents::Palette,
    pub conversation: Option<Conversation>,
    pub quests: Vec<QuestView>,
    pub contacts: Vec<Contact>,
    /// Available after collecting the weapons in the shrine.
    pub style: Option<crate::view::CombatStyle>,
    pub styles_unlocked: u8,
    pub rounds: u8,
    pub reload: Option<f32>,
    pub health: f32,
    /// Readiness of the grapple for pulling a light enemy, 0..1.
    pub aether: f32,
    pub vials: u8,
    pub stamina: Option<f32>,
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

/// Text is localized at draw time, including when switching languages mid-conversation.
#[derive(Clone,Debug)]
pub struct Conversation {
    pub notice: bool,
    pub role: &'static str,
    pub title: &'static str,
    pub line: &'static str,
    pub choices: Vec<&'static str>,
    pub selected: usize,
}

#[derive(Clone,Debug)]
pub struct QuestView {
    pub distance: f32,
    pub title: &'static str,
    pub goals: Vec<Goal>,
    pub target: Vec3,
}

#[derive(Clone,Debug)]
pub struct Goal {
    pub label: &'static str,
    pub count: usize,
    pub total: usize,
}

#[derive(Clone,Debug)]
pub struct Contact {
    pub at: Vec3,
    pub label: &'static str,
    pub nearby: bool,
    pub icon: ContactIcon,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ContactIcon {
    Offer,
    Report,
    Item,
    Idle,
}
