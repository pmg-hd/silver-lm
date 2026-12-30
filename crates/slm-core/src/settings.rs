//! User preferences, persisted as RON next to the save data.

use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::input::Buttons;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Low, Quality::Medium, Quality::High, Quality::Ultra];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AntiAliasing {
    Off,
    Fxaa,
    #[default]
    Taa,
}

/// Update rate of hair, ribbons and cloth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhysicsRate {
    Simplified,
    Half,
    #[default]
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsSettings {
    pub preset: Preset,
    pub fullscreen: bool,
    pub vsync: bool,
    /// Internal resolution factor, 0.5..=1.0.
    pub render_scale: f32,
    pub anti_aliasing: AntiAliasing,
    /// Metal reflections: Low = static stylised cubemap, Medium = dynamic sky cubemap,
    /// High = + SSR, Ultra = full resolution SSR and micro normals.
    pub reflections: Quality,
    pub water: Quality,
    pub shadows: Quality,
    /// 0..=1 fraction of blades kept.
    pub grass_density: f32,
    /// Metres.
    pub grass_distance: f32,
    pub grass_interaction: bool,
    pub hair_physics: PhysicsRate,
    /// Animated droplets and dynamic roughness; off = simple darkening.
    pub full_wetness: bool,
    pub ambient_occlusion: bool,
    pub bloom: bool,
    pub god_rays: bool,
    pub outlines: bool,
    /// Strength of the silver light that keeps the heroine readable, 0..=1. A matter of taste, so
    /// presets leave it alone.
    pub hero_light: f32,
}

impl GraphicsSettings {
    pub fn preset(preset: Preset) -> Self {
        let high = Self {
            preset: Preset::High,
            fullscreen: false,
            vsync: true,
            render_scale: 1.0,
            anti_aliasing: AntiAliasing::Taa,
            reflections: Quality::High,
            water: Quality::High,
            shadows: Quality::High,
            grass_density: 0.8,
            grass_distance: 70.0,
            grass_interaction: true,
            hair_physics: PhysicsRate::Full,
            full_wetness: true,
            ambient_occlusion: true,
            bloom: true,
            god_rays: true,
            outlines: true,
            hero_light: 0.6,
        };
        match preset {
            Preset::Low => Self {
                preset,
                render_scale: 0.67,
                anti_aliasing: AntiAliasing::Fxaa,
                reflections: Quality::Low,
                water: Quality::Low,
                shadows: Quality::Low,
                grass_density: 0.25,
                grass_distance: 30.0,
                grass_interaction: false,
                hair_physics: PhysicsRate::Simplified,
                full_wetness: false,
                ambient_occlusion: false,
                god_rays: false,
                ..high
            },
            Preset::Medium => Self {
                preset,
                render_scale: 0.85,
                anti_aliasing: AntiAliasing::Taa,
                reflections: Quality::Medium,
                water: Quality::Medium,
                shadows: Quality::Medium,
                grass_density: 0.5,
                grass_distance: 45.0,
                hair_physics: PhysicsRate::Half,
                ambient_occlusion: false,
                ..high
            },
            Preset::High | Preset::Custom => Self { preset, ..high },
            Preset::Ultra => Self {
                preset,
                reflections: Quality::Ultra,
                water: Quality::Ultra,
                shadows: Quality::Ultra,
                grass_density: 1.0,
                grass_distance: 110.0,
                ..high
            },
        }
    }

    /// Applies `preset` but keeps what is not about cost (fullscreen, vsync, hero light).
    pub fn apply_preset(&mut self, preset: Preset) {
        *self = Self {
            fullscreen: self.fullscreen,
            vsync: self.vsync,
            hero_light: self.hero_light,
            ..Self::preset(preset)
        };
    }
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self::preset(Preset::High)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    /// Silver's exertion and breathing, relative to the effects volume.
    pub voice: f32,
    pub interface: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self { master: 0.8, music: 0.7, effects: 0.9, voice: 0.8, interface: 0.7 }
    }
}

/// How much the game is allowed to help. It never pauses in any mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HintMode {
    /// Glyphs only appear when the player seems stuck.
    #[default]
    Adaptive,
    /// Only echoes and environmental cues.
    EchoesOnly,
    /// Nothing at all.
    Off,
}

/// Size of the text read while playing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubtitleSize {
    #[default]
    Normal,
    Large,
    ExtraLarge,
}

impl SubtitleSize {
    pub const ALL: [SubtitleSize; 3] = [SubtitleSize::Normal, SubtitleSize::Large, SubtitleSize::ExtraLarge];

    pub fn factor(self) -> f32 {
        match self {
            SubtitleSize::Normal => 1.0,
            SubtitleSize::Large => 1.3,
            SubtitleSize::ExtraLarge => 1.6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameplaySettings {
    pub hints: HintMode,
    pub subtitles: bool,
    pub subtitle_size: SubtitleSize,
    /// A dark panel behind the subtitles.
    pub subtitle_background: bool,
    /// Multiplies the parry and perfect dodge windows, 1.0..=2.0 (accessibility).
    pub timing_assist: f32,
    pub camera_shake: f32,
}

impl Default for GameplaySettings {
    fn default() -> Self {
        Self {
            hints: HintMode::Adaptive,
            subtitles: true,
            subtitle_size: SubtitleSize::Normal,
            subtitle_background: false,
            timing_assist: 1.0,
            camera_shake: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlSettings {
    /// 0.1..=3.0
    pub mouse_sensitivity: f32,
    pub stick_sensitivity: f32,
    pub invert_y: bool,
    pub rumble: bool,
    /// Sprint and crouch toggle instead of hold.
    pub toggle_sprint: bool,
    pub toggle_crouch: bool,
}

impl Default for ControlSettings {
    fn default() -> Self {
        Self {
            mouse_sensitivity: 1.0,
            stick_sensitivity: 1.0,
            invert_y: false,
            rumble: true,
            toggle_sprint: false,
            toggle_crouch: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub graphics: GraphicsSettings,
    pub audio: AudioSettings,
    pub gameplay: GameplaySettings,
    pub controls: ControlSettings,
}

/// Physical control printed on a prompt glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Physical {
    /// Keyboard key cap text (not localised: it is what is printed on the key).
    Key(&'static str),
    MouseLeft,
    MouseRight,
    MouseMiddle,
    MouseMove,
    /// Pad face button by position.
    PadSouth,
    PadEast,
    PadWest,
    PadNorth,
    PadL1,
    PadR1,
    PadL2,
    PadR2,
    PadL3,
    PadR3,
    PadStickLeft,
    PadStickRight,
    PadUp,
    PadDown,
    PadLeft,
    PadRight,
}

/// Default bindings: single source of truth for the input mapper and for prompt glyphs.
/// Returns `(keyboard_mouse, gamepad)`.
pub fn binding(button: Buttons) -> (Physical, Physical) {
    use Physical::*;
    if button == Buttons::JUMP {
        (Key("Space"), PadSouth)
    } else if button == Buttons::DODGE {
        (Key("Ctrl"), PadEast)
    } else if button == Buttons::SPRINT {
        (Key("Shift"), PadEast)
    } else if button == Buttons::CROUCH {
        (Key("C"), PadL3)
    } else if button == Buttons::SWORD {
        (Key("1"), PadLeft)
    } else if button == Buttons::PISTOLS {
        (Key("2"), PadRight)
    } else if button == Buttons::LIGHT {
        (MouseLeft, PadWest)
    } else if button == Buttons::HEAVY {
        (Key("R"), PadNorth)
    } else if button == Buttons::PARRY {
        (MouseRight, PadL1)
    } else if button == Buttons::ALT_PARRY {
        (Key("Q"), PadL1)
    } else if button == Buttons::AIM {
        (MouseRight, PadL2)
    } else if button == Buttons::FIRE {
        (MouseLeft, PadR2)
    } else if button == Buttons::GRAPPLE {
        (Key("F"), PadR1)
    } else if button == Buttons::INTERACT {
        (Key("E"), PadDown)
    } else if button == Buttons::HEAL {
        (Key("V"), PadUp)
    } else if button == Buttons::LOCK_ON {
        (MouseMiddle, PadR3)
    } else {
        (Key("Esc"), PadSouth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_keep_personal_taste() {
        let mut g = GraphicsSettings { fullscreen: true, vsync: false, hero_light: 0.2, ..Default::default() };
        g.apply_preset(Preset::Low);
        assert!(g.fullscreen && !g.vsync && g.hero_light == 0.2);
        assert_eq!(g.shadows, Quality::Low);
    }
}
