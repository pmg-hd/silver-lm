//! Turns SDL3 events into one [`InputFrame`] per rendered frame.

use glam::Vec2;
use sdl3::event::Event;
use sdl3::gamepad::{Axis, Button, Gamepad, GamepadType};
use sdl3::joystick::JoystickId;
use sdl3::keyboard::Scancode;
use sdl3::mouse::MouseButton;
use slm_core::input::{Buttons, InputDevice, InputFrame, Pointer};
use slm_core::settings::ControlSettings;

const MOUSE_RADIANS_PER_PIXEL: f32 = 0.0022;
/// Full stick deflection in radians per second (yaw, pitch).
const STICK_SPEED: Vec2 = Vec2::new(3.4, 2.2);
const STICK_DEAD_ZONE: f32 = 0.16;
const TRIGGER_THRESHOLD: f32 = 0.35;

/// Keyboard bindings. `slm_core::settings::binding` documents the same layout for prompts.
const KEYS: &[(Scancode, Buttons)] = &[
    (Scancode::Space, Buttons::JUMP.union(Buttons::UI_ACCEPT)),
    (Scancode::LShift, Buttons::DODGE),
    (Scancode::C, Buttons::CROUCH),
    (Scancode::LCtrl, Buttons::CROUCH),
    (Scancode::R, Buttons::HEAVY),
    (Scancode::Q, Buttons::PARRY),
    (Scancode::F, Buttons::GRAPPLE),
    (Scancode::E, Buttons::INTERACT),
    (Scancode::V, Buttons::HEAL),
    (Scancode::Tab, Buttons::LOCK_ON),
    (Scancode::Escape, Buttons::PAUSE.union(Buttons::UI_BACK)),
    (Scancode::Return, Buttons::UI_ACCEPT),
    (Scancode::KpEnter, Buttons::UI_ACCEPT),
    (Scancode::Backspace, Buttons::UI_BACK),
    (Scancode::Up, Buttons::UI_UP),
    (Scancode::Down, Buttons::UI_DOWN),
    (Scancode::Left, Buttons::UI_LEFT),
    (Scancode::Right, Buttons::UI_RIGHT),
    (Scancode::W, Buttons::UI_UP),
    (Scancode::S, Buttons::UI_DOWN),
    (Scancode::A, Buttons::UI_LEFT),
    (Scancode::D, Buttons::UI_RIGHT),
];

const PAD: &[(Button, Buttons)] = &[
    (Button::South, Buttons::JUMP.union(Buttons::UI_ACCEPT)),
    (Button::East, Buttons::DODGE.union(Buttons::UI_BACK)),
    (Button::West, Buttons::LIGHT),
    (Button::North, Buttons::HEAVY),
    (Button::LeftShoulder, Buttons::PARRY),
    (Button::RightShoulder, Buttons::GRAPPLE),
    (Button::LeftStick, Buttons::CROUCH),
    (Button::RightStick, Buttons::LOCK_ON),
    (Button::Start, Buttons::PAUSE),
    (Button::DPadUp, Buttons::HEAL.union(Buttons::UI_UP)),
    (Button::DPadDown, Buttons::INTERACT.union(Buttons::UI_DOWN)),
    (Button::DPadLeft, Buttons::UI_LEFT),
    (Button::DPadRight, Buttons::UI_RIGHT),
];

/// Buttons whose toggle behaviour can be enabled in the options.
#[derive(Default)]
struct Toggles {
    sprint: bool,
    crouch: bool,
}

#[derive(Default)]
pub struct InputMapper {
    keys: Vec<Scancode>,
    mouse_left: bool,
    mouse_right: bool,
    mouse_middle: bool,
    mouse_motion: Vec2,
    pads: Vec<Gamepad>,
    held: Buttons,
    /// Presses shorter than one frame are still reported.
    tapped: Buttons,
    toggles: Toggles,
    pointer: Pointer,
    device: InputDevice,
    /// Pixels per window coordinate (high density displays).
    pub pixel_density: f32,
}

impl InputMapper {
    pub fn new() -> Self {
        Self { pixel_density: 1.0, ..Self::default() }
    }

    pub fn connect(&mut self, pad: Gamepad) {
        log::info!("gamepad connected: {}", pad.name().unwrap_or_default());
        self.pads.push(pad);
    }

    pub fn handle(&mut self, event: &Event) {
        match *event {
            Event::KeyDown { scancode: Some(code), repeat: false, .. } => {
                if !self.keys.contains(&code) {
                    self.keys.push(code);
                }
                self.tapped |= key_buttons(code);
                self.device = InputDevice::KeyboardMouse;
            }
            Event::KeyUp { scancode: Some(code), .. } => self.keys.retain(|k| *k != code),
            Event::MouseMotion { x, y, xrel, yrel, .. } => {
                self.mouse_motion += Vec2::new(xrel, yrel);
                self.pointer.position = Vec2::new(x, y) * self.pixel_density;
                self.pointer.moved = true;
                if xrel.abs() + yrel.abs() > 2.0 {
                    self.device = InputDevice::KeyboardMouse;
                }
            }
            Event::MouseButtonDown { mouse_btn, .. } => {
                self.device = InputDevice::KeyboardMouse;
                match mouse_btn {
                    MouseButton::Left => {
                        self.mouse_left = true;
                        self.pointer.pressed = true;
                        self.tapped |= if self.mouse_right { Buttons::FIRE } else { Buttons::LIGHT };
                    }
                    MouseButton::Right => {
                        self.mouse_right = true;
                        self.tapped |= Buttons::AIM;
                    }
                    MouseButton::Middle => {
                        self.mouse_middle = true;
                        self.tapped |= Buttons::LOCK_ON;
                    }
                    _ => {}
                }
            }
            Event::MouseButtonUp { mouse_btn, .. } => match mouse_btn {
                MouseButton::Left => {
                    self.mouse_left = false;
                    self.pointer.released = true;
                }
                MouseButton::Right => self.mouse_right = false,
                MouseButton::Middle => self.mouse_middle = false,
                _ => {}
            },
            Event::MouseWheel { y, .. } => self.pointer.wheel += y,
            Event::GamepadButtonDown { which, button, .. } => {
                self.tapped |= pad_buttons(button);
                self.device = self.pad_family(which);
            }
            Event::GamepadAxisMotion { which, value, .. } if value.unsigned_abs() > 12_000 => {
                self.device = self.pad_family(which);
            }
            Event::GamepadRemoved { which, .. } => {
                self.pads.retain(|p| p.id().is_ok_and(|id| id != which));
            }
            _ => {}
        }
    }

    /// Forgets everything held; used when the window loses focus.
    pub fn release_all(&mut self) {
        self.keys.clear();
        self.mouse_left = false;
        self.mouse_right = false;
        self.mouse_middle = false;
        self.toggles = Toggles::default();
    }

    /// Consumes the events gathered since the previous call.
    pub fn frame(&mut self, controls: &ControlSettings, dt: f32) -> (InputFrame, Pointer) {
        let key = |code: Scancode| self.keys.contains(&code);
        let axis = |positive: Scancode, negative: Scancode| key(positive) as i8 as f32 - key(negative) as i8 as f32;

        let mut held = self.keys.iter().fold(Buttons::empty(), |acc, k| acc | key_buttons(*k));
        if self.mouse_right {
            held |= Buttons::AIM;
        }
        if self.mouse_left {
            held |= if self.mouse_right { Buttons::FIRE } else { Buttons::LIGHT };
        }
        if self.mouse_middle {
            held |= Buttons::LOCK_ON;
        }

        let mut move_axis = Vec2::new(axis(Scancode::D, Scancode::A), axis(Scancode::W, Scancode::S));
        if key(Scancode::LAlt) {
            // Walk modifier for keyboards, which have no analogue range.
            move_axis *= 0.4;
        }
        let mut look = self.mouse_motion * Vec2::new(1.0, -1.0) * MOUSE_RADIANS_PER_PIXEL * controls.mouse_sensitivity;
        for pad in &self.pads {
            let stick = |x: Axis, y: Axis| dead_zone(Vec2::new(pad_axis(pad, x), -pad_axis(pad, y)));
            move_axis += stick(Axis::LeftX, Axis::LeftY);
            let turn = stick(Axis::RightX, Axis::RightY);
            // Squared response: precise near the centre, fast at the edge.
            look += turn * turn.length() * STICK_SPEED * controls.stick_sensitivity * dt;
            for (button, mapped) in PAD {
                if pad.button(*button) {
                    held |= *mapped;
                }
            }
            if pad_axis(pad, Axis::TriggerLeft) > TRIGGER_THRESHOLD {
                held |= Buttons::AIM;
            }
            if pad_axis(pad, Axis::TriggerRight) > TRIGGER_THRESHOLD {
                held |= Buttons::FIRE;
            }
        }
        if controls.invert_y {
            look.y = -look.y;
        }
        move_axis = move_axis.clamp_length_max(1.0);

        // A press and release between two frames still counts: held now, released next frame.
        held |= self.tapped;
        let pressed = (held - self.held) | self.tapped;
        let released = self.held - held;
        self.held = held;
        self.tapped = Buttons::empty();

        if controls.toggle_sprint {
            if pressed.contains(Buttons::DODGE) {
                self.toggles.sprint = !self.toggles.sprint;
            }
            if move_axis.length() < 0.1 {
                self.toggles.sprint = false;
            }
            if self.toggles.sprint {
                held |= Buttons::DODGE;
            }
        }
        if controls.toggle_crouch {
            if pressed.contains(Buttons::CROUCH) {
                self.toggles.crouch = !self.toggles.crouch;
            }
            held.set(Buttons::CROUCH, self.toggles.crouch);
        }

        self.pointer.down = self.mouse_left;
        let pointer = self.pointer;
        self.pointer = Pointer { position: pointer.position, down: pointer.down, ..Pointer::default() };
        self.mouse_motion = Vec2::ZERO;
        (InputFrame { move_axis, look, held, pressed, released, device: self.device }, pointer)
    }

    pub fn rumble(&mut self, low: f32, high: f32, seconds: f32) {
        let scale = |v: f32| (v.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16;
        for pad in &mut self.pads {
            // Pads without motors report an error that is safe to ignore.
            let _ = pad.set_rumble(scale(low), scale(high), (seconds * 1000.0) as u32);
        }
    }

    fn pad_family(&self, id: JoystickId) -> InputDevice {
        let kind = self.pads.iter().find(|p| p.id().is_ok_and(|i| i == id)).map(Gamepad::r#type);
        match kind {
            Some(GamepadType::PS3 | GamepadType::PS4 | GamepadType::PS5) => InputDevice::PlayStationPad,
            _ => InputDevice::XboxPad,
        }
    }
}

fn key_buttons(code: Scancode) -> Buttons {
    KEYS.iter().filter(|(k, _)| *k == code).fold(Buttons::empty(), |acc, (_, b)| acc | *b)
}

fn pad_buttons(button: Button) -> Buttons {
    PAD.iter().filter(|(k, _)| *k == button).fold(Buttons::empty(), |acc, (_, b)| acc | *b)
}

fn pad_axis(pad: &Gamepad, axis: Axis) -> f32 {
    (f32::from(pad.axis(axis)) / 32767.0).clamp(-1.0, 1.0)
}

/// Radial dead zone rescaled so the output still covers 0..1.
fn dead_zone(v: Vec2) -> Vec2 {
    let length = v.length();
    if length < STICK_DEAD_ZONE {
        return Vec2::ZERO;
    }
    v / length * ((length - STICK_DEAD_ZONE) / (1.0 - STICK_DEAD_ZONE)).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_zone_is_continuous() {
        assert_eq!(dead_zone(Vec2::new(0.1, 0.1)), Vec2::ZERO);
        assert!((dead_zone(Vec2::X).length() - 1.0).abs() < 1e-6);
        assert!(dead_zone(Vec2::new(STICK_DEAD_ZONE + 0.01, 0.0)).x < 0.03);
    }

    #[test]
    fn tap_within_one_frame_is_reported_once() {
        let mut m = InputMapper::new();
        m.tapped = Buttons::JUMP;
        let controls = ControlSettings::default();
        let (first, _) = m.frame(&controls, 0.016);
        assert!(first.pressed(Buttons::JUMP));
        let (second, _) = m.frame(&controls, 0.016);
        assert!(!second.pressed(Buttons::JUMP) && !second.held(Buttons::JUMP));
        assert!(second.released(Buttons::JUMP));
    }

    #[test]
    fn holding_a_key_presses_once() {
        let mut m = InputMapper::new();
        m.keys.push(Scancode::Q);
        m.tapped = Buttons::PARRY;
        let controls = ControlSettings::default();
        assert!(m.frame(&controls, 0.016).0.pressed(Buttons::PARRY));
        let (second, _) = m.frame(&controls, 0.016);
        assert!(second.held(Buttons::PARRY) && !second.pressed(Buttons::PARRY));
    }
}
