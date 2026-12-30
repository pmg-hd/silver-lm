//! Device independent input snapshot consumed by the simulation and the UI.

use bitflags::bitflags;
use glam::Vec2;
use serde::{Deserialize, Serialize};

bitflags! {
    /// Logical buttons. Physical bindings live in [`crate::settings::ControlSettings`] and the
    /// application crate.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub struct Buttons: u32 {
        const JUMP      = 1 << 0;
        const DODGE     = 1 << 1;
        /// Independent of dodge on keyboard. The gamepad shares the east button.
        const SPRINT    = 1 << 24;
        /// Hold to crouch, press while sprinting to slide, dive while swimming.
        const CROUCH    = 1 << 2;
        const LIGHT     = 1 << 3;
        const HEAVY     = 1 << 4;
        const PARRY     = 1 << 5;
        /// Hold to raise both pistols.
        const AIM       = 1 << 6;
        /// Fires the pistols. On mouse it shares the physical button with LIGHT; the application
        /// sets FIRE instead of LIGHT while AIM is held.
        const FIRE      = 1 << 7;
        const GRAPPLE   = 1 << 8;
        const INTERACT  = 1 << 9;
        const HEAL      = 1 << 10;
        const LOCK_ON   = 1 << 11;
        const PAUSE     = 1 << 12;
        const UNARMED   = 1 << 13;
        const SWORD     = 1 << 14;
        const PISTOLS   = 1 << 15;

        const UI_UP     = 1 << 16;
        const UI_DOWN   = 1 << 17;
        const UI_LEFT   = 1 << 18;
        const UI_RIGHT  = 1 << 19;
        const UI_ACCEPT = 1 << 20;
        const UI_BACK   = 1 << 21;
        const STYLE_PREV = 1 << 22;
        const STYLE_NEXT = 1 << 23;
    }
}

/// Which glyph set prompts should use. Follows the last device that produced input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputDevice {
    #[default]
    KeyboardMouse,
    XboxPad,
    PlayStationPad,
}

/// Input for one simulation tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct InputFrame {
    /// Movement stick: x = right, y = forward, length <= 1.
    pub move_axis: Vec2,
    /// Camera motion for this tick in radians, sensitivity already applied.
    /// x > 0 turns the view right, y > 0 looks up.
    pub look: Vec2,
    pub held: Buttons,
    pub pressed: Buttons,
    pub released: Buttons,
    pub device: InputDevice,
}

impl InputFrame {
    pub fn held(&self, b: Buttons) -> bool {
        self.held.intersects(b)
    }

    pub fn pressed(&self, b: Buttons) -> bool {
        self.pressed.intersects(b)
    }

    pub fn released(&self, b: Buttons) -> bool {
        self.released.intersects(b)
    }
}

/// Pointer state for menus, in physical pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    pub position: Vec2,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub wheel: f32,
    /// True when the pointer moved this frame (hover steals focus from pad navigation).
    pub moved: bool,
}
