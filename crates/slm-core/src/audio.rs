//! Continuous state the adaptive score and the mixer react to.

use glam::Vec3;

/// Musical palette of the current place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MusicArea {
    /// Title screen: Silver's theme, sparse.
    #[default]
    Title,
    /// Inside the sanctum: reverberant, mysterious.
    Ruins,
    /// Open sky, causeway and garden: light and airy.
    Garden,
    /// Temple hall before and after the Warden.
    Temple,
    /// The collapsing bridge: propulsive.
    Escape,
    /// Final vista and credits.
    Resolution,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioState {
    pub area: MusicArea,
    /// 0 calm .. 1 full combat.
    pub threat: f32,
    /// 0..1 crouched near unaware enemies.
    pub stealth: f32,
    /// 0..1 camera under water: low-pass and submarine ambience.
    pub underwater: f32,
    /// 1 at full health; the mix thins out and a heartbeat enters below ~0.3.
    pub health: f32,
    /// 0 no boss, 1.. = current boss phase.
    pub boss_phase: u8,
    /// Current simulation speed, pitches ambience during perfect dodges.
    pub time_scale: f32,
    /// 0..1 loudness of wind for the listener's altitude and speed.
    pub wind: f32,
    /// Distance to the waterfall and to the core drive two spatial ambience loops.
    pub waterfall_pos: Vec3,
    pub core_pos: Vec3,
    pub listener_pos: Vec3,
    pub listener_right: Vec3,
    /// Menus open: music ducks, world sounds pause.
    pub paused: bool,
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            area: MusicArea::Title,
            threat: 0.0,
            stealth: 0.0,
            underwater: 0.0,
            health: 1.0,
            boss_phase: 0,
            time_scale: 1.0,
            wind: 0.3,
            waterfall_pos: Vec3::ZERO,
            core_pos: Vec3::ZERO,
            listener_pos: Vec3::ZERO,
            listener_right: Vec3::X,
            paused: false,
        }
    }
}

/// Interface sounds, triggered by the UI layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiSound {
    Move,
    Accept,
    Back,
    Toggle,
    Slider,
    StartGame,
}
