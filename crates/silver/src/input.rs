//! Turns SDL3 events into one [`InputFrame`] per rendered frame.

use glam::Vec2;
use sdl3::event::Event;
use sdl3::gamepad::{Axis, Button, Gamepad, GamepadType};
use sdl3::joystick::JoystickId;
use sdl3::keyboard::{Keycode, Mod, Scancode};
use sdl3::mouse::MouseButton;
use slm_core::input::{Buttons, InputDevice, InputFrame, Pointer};
use slm_core::settings::ControlSettings;

const MOUSE_RADIANS_PER_PIXEL: f32 = 0.0022;
/// Full stick deflection in radians per second (yaw, pitch).
const STICK_SPEED: Vec2 = Vec2::new(3.4, 2.2);
const STICK_DEAD_ZONE: f32 = 0.16;
const TRIGGER_THRESHOLD: f32 = 0.35;
const TRIGGER_RELEASE: f32 = 0.24;

/// Keyboard bindings. `slm_core::settings::binding` documents the same layout for prompts.
const KEYS: &[(Scancode, Buttons)] = &[
    (Scancode::Space, Buttons::JUMP.union(Buttons::UI_ACCEPT)),
    (Scancode::LShift, Buttons::SPRINT),
    (Scancode::RShift, Buttons::SPRINT),
    (Scancode::C, Buttons::CROUCH),
    (Scancode::LCtrl, Buttons::DODGE),
    (Scancode::R, Buttons::HEAVY),
    (Scancode::Q, Buttons::ALT_PARRY),
    (Scancode::_1, Buttons::SWORD),
    (Scancode::_2, Buttons::PISTOLS),
    (Scancode::Z, Buttons::SPECIAL_A),
    (Scancode::X, Buttons::SPECIAL_B),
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
    (Button::East, Buttons::DODGE.union(Buttons::SPRINT).union(Buttons::UI_BACK)),
    (Button::West, Buttons::LIGHT),
    (Button::North, Buttons::HEAVY),
    (Button::LeftShoulder, Buttons::PARRY),
    (Button::RightShoulder, Buttons::GRAPPLE),
    (Button::LeftStick, Buttons::CROUCH),
    (Button::RightStick, Buttons::LOCK_ON),
    (Button::Start, Buttons::PAUSE),
    (Button::DPadUp, Buttons::HEAL.union(Buttons::UI_UP)),
    (Button::DPadDown, Buttons::INTERACT.union(Buttons::UI_DOWN)),
    (Button::DPadLeft, Buttons::SWORD.union(Buttons::UI_LEFT)),
    (Button::DPadRight, Buttons::PISTOLS.union(Buttons::UI_RIGHT)),
];

/// Keys that belong to the system: pressing them is not an answer to "press any key".
const SYSTEM_KEYS: [Scancode; 5] =
    [Scancode::LAlt, Scancode::RAlt, Scancode::LGui, Scancode::RGui, Scancode::PrintScreen];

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
    /// Pressed since the last menu opened.
    menu_presses: Buttons,
    /// Buttons that already did their job in a menu and stay silent until they are released.
    swallowed: Buttons,
    /// Any key or button at all went down, bound to something or not.
    any: bool,
    screenshot: bool,
    pointer: Pointer,
    device: InputDevice,
    /// Pad that produced the last input, if a pad did.
    active_pad: Option<JoystickId>,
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

    /// Forgets a pad. Returns true when it was the one being played with.
    pub fn disconnect(&mut self, which: JoystickId) -> bool {
        self.pads.retain(|p| p.id().is_ok_and(|id| id != which));
        if self.pads.is_empty() {
            self.device = InputDevice::KeyboardMouse;
        }
        self.active_pad.take_if(|id| *id == which).is_some()
    }

    /// Call when the game gives way to a menu and back. The button that closed the menu must not
    /// reach Silver, while whatever was held before it opened, a crouch for example, goes on.
    pub fn menu(&mut self, open: bool) {
        if !open {
            self.swallowed = self.held & self.menu_presses;
        }
        self.menu_presses = Buttons::empty();
    }

    /// True once after any key or button went down.
    pub fn take_any(&mut self) -> bool {
        std::mem::take(&mut self.any)
    }

    /// Consume only after the renderer has presented a frame.
    pub fn take_screenshot(&mut self) -> bool {
        std::mem::take(&mut self.screenshot)
    }

    fn use_keyboard(&mut self) {
        self.device = InputDevice::KeyboardMouse;
        self.active_pad = None;
    }

    fn use_pad(&mut self, id: JoystickId) {
        self.device = self.pad_family(id);
        self.active_pad = Some(id);
    }

    pub fn handle(&mut self, event: &Event) {
        match *event {
            // Keep the title screen and the current controller prompts intact.
            Event::KeyDown { scancode: Some(Scancode::F12), repeat: false, .. } => self.screenshot = true,
            Event::KeyDown { scancode: Some(code), repeat: false, .. } => {
                if !self.keys.contains(&code) {
                    self.keys.push(code);
                }
                self.tapped |= key_buttons(code);
                self.any |= !SYSTEM_KEYS.contains(&code);
                self.use_keyboard();
            }
            Event::KeyUp { scancode: Some(code), .. } => self.keys.retain(|k| *k != code),
            Event::MouseMotion { x, y, xrel, yrel, .. } => {
                self.mouse_motion += Vec2::new(xrel, yrel);
                self.pointer.position = Vec2::new(x, y) * self.pixel_density;
                self.pointer.moved = true;
                if xrel.abs() + yrel.abs() > 2.0 {
                    self.use_keyboard();
                }
            }
            Event::MouseButtonDown { mouse_btn, .. } => {
                self.any = true;
                self.use_keyboard();
                match mouse_btn {
                    MouseButton::Left => {
                        self.mouse_left = true;
                        self.pointer.pressed = true;
                        self.tapped |= Buttons::LIGHT;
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
                self.any = true;
                self.use_pad(which);
            }
            Event::GamepadAxisMotion { which, value, .. } if value.unsigned_abs() > 12_000 => self.use_pad(which),
            _ => {}
        }
    }

    /// Forgets everything held; used when the window loses focus.
    pub fn release_all(&mut self) {
        self.keys.clear();
        self.mouse_left = false;
        self.mouse_right = false;
        self.mouse_middle = false;
        self.mouse_motion = Vec2::ZERO;
        self.pointer = Pointer { position: self.pointer.position, ..Pointer::default() };
        self.tapped = Buttons::empty();
        self.any = false;
        self.screenshot = false;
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
            held |= Buttons::LIGHT;
        }
        if self.mouse_middle {
            held |= Buttons::LOCK_ON;
        }

        let mut move_axis = Vec2::new(axis(Scancode::D, Scancode::A), axis(Scancode::W, Scancode::S));
        if key(Scancode::LAlt) {
            // Walk modifier for keyboards, which have no analogue range.
            move_axis = move_axis.clamp_length_max(1.0) * 0.4;
        }
        let mut look = self.mouse_motion * Vec2::new(1.0, -1.0) * MOUSE_RADIANS_PER_PIXEL * controls.mouse_sensitivity;
        let mut special = false;
        for pad in &self.pads {
            special |= pad.button(Button::Back);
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
            if trigger(pad_axis(pad, Axis::TriggerLeft), self.held.contains(Buttons::AIM)) {
                held |= Buttons::AIM;
            }
            if trigger(pad_axis(pad, Axis::TriggerRight), self.held.contains(Buttons::FIRE)) {
                held |= Buttons::FIRE;
            }
        }
        if controls.invert_y {
            look.y = -look.y;
        }
        move_axis = move_axis.clamp_length_max(1.0);

        // A press and release between two frames still counts: held now, released next frame.
        self.swallowed &= held - self.tapped;
        held |= self.tapped;
        // Releasing View before the face button must not start a regular attack.
        for (normal, spell) in [
            (Buttons::LIGHT, Buttons::SPECIAL_A),
            (Buttons::HEAVY, Buttons::SPECIAL_B),
        ] {
            if held.contains(normal) && (special || self.held.contains(spell)) {
                held.remove(normal);
                self.tapped.remove(normal);
                held.insert(spell);
            }
        }
        let pressed = ((held - self.held) | self.tapped) - self.swallowed;
        let released = self.held - held;
        self.menu_presses |= pressed;
        self.held = held;
        self.tapped = Buttons::empty();
        held -= self.swallowed;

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

/// What this keyboard has printed on the keys that prompts mention, by their QWERTY label.
/// Input goes by position, so on an AZERTY keyboard the key of `Q` says `A`.
pub fn key_names() -> impl Iterator<Item = (&'static str, String)> {
    const LABELS: [(Scancode, &str); 13] = [
        (Scancode::_1, "1"),
        (Scancode::_2, "2"),
        (Scancode::_3, "3"),
        (Scancode::Q, "Q"),
        (Scancode::W, "W"),
        (Scancode::E, "E"),
        (Scancode::R, "R"),
        (Scancode::A, "A"),
        (Scancode::S, "S"),
        (Scancode::D, "D"),
        (Scancode::F, "F"),
        (Scancode::C, "C"),
        (Scancode::V, "V"),
    ];
    LABELS.into_iter().filter_map(|(code, label)| {
        // As for a key event: layouts without Latin letters, which print both, count as QWERTY.
        let name = Keycode::from_scancode(code, Mod::NOMOD, true)?.name();
        Some((label, name))
    })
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

/// A finger resting around the threshold should not fire twice or pump the zoom.
fn trigger(value: f32, held: bool) -> bool {
    value > if held { TRIGGER_RELEASE } else { TRIGGER_THRESHOLD }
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
    fn a_trigger_has_to_come_back_before_it_can_fire_again() {
        let mut down = false;
        for (value, expected) in [(0.32, false), (0.36, true), (0.31, true), (0.20, false)] {
            down = trigger(value, down);
            assert_eq!(down, expected);
        }
    }

    #[test]
    fn walking_diagonally_is_still_walking() {
        let mut m = InputMapper::new();
        m.keys.extend([Scancode::LAlt, Scancode::W, Scancode::A]);
        let (frame, _) = m.frame(&ControlSettings::default(), 0.016);
        assert!((frame.move_axis.length() - 0.4).abs() < 1e-6);
    }

    #[test]
    fn losing_focus_discards_an_unsent_click_and_look() {
        let mut m = InputMapper::new();
        m.tapped = Buttons::LIGHT;
        m.mouse_left = true;
        m.any = true;
        m.mouse_motion = Vec2::splat(60.0);
        m.pointer.pressed = true;
        m.release_all();
        let (frame, pointer) = m.frame(&ControlSettings::default(), 0.016);
        assert!(!m.take_any() && !pointer.pressed && !pointer.down);
        assert!(frame.pressed.is_empty() && frame.held.is_empty());
        assert_eq!(frame.look, Vec2::ZERO);
    }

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
    fn switching_out_of_aim_keeps_the_mouse_on_the_primary_attack() {
        let mut m = InputMapper::new();
        m.mouse_right = true;
        m.mouse_left = true;
        m.keys.push(Scancode::_1);
        let frame = m.frame(&ControlSettings::default(), 0.016).0;
        assert!(frame.held.contains(Buttons::LIGHT | Buttons::SWORD | Buttons::AIM));
        assert!(!frame.held(Buttons::FIRE));
    }

    #[test]
    fn number_keys_and_dpad_toggle_the_same_weapons() {
        for (key, pad, weapon, menu) in [
            (Scancode::_1, Button::DPadLeft, Buttons::SWORD, Buttons::UI_LEFT),
            (Scancode::_2, Button::DPadRight, Buttons::PISTOLS, Buttons::UI_RIGHT),
        ] {
            assert!(KEYS.contains(&(key, weapon)));
            assert!(PAD.contains(&(pad, weapon | menu)));
        }
        assert!(!KEYS.iter().any(|(key, _)| *key == Scancode::_3));
    }

    #[test]
    fn holding_a_key_presses_once() {
        let mut m = InputMapper::new();
        m.keys.push(Scancode::Q);
        m.tapped = key_buttons(Scancode::Q);
        assert_eq!(m.tapped, Buttons::ALT_PARRY);
        assert_eq!(pad_buttons(Button::LeftShoulder), Buttons::PARRY);
        let controls = ControlSettings::default();
        assert!(m.frame(&controls, 0.016).0.pressed(Buttons::ALT_PARRY));
        let (second, _) = m.frame(&controls, 0.016);
        assert!(second.held(Buttons::ALT_PARRY) && !second.pressed(Buttons::ALT_PARRY));
    }

    #[test]
    fn the_button_that_closed_a_menu_does_not_reach_the_game() {
        let controls = ControlSettings::default();
        for button in [Scancode::Space, Scancode::LShift, Scancode::Backspace] {
            let logical = key_buttons(button);
            let mut m = InputMapper::new();
            m.keys.push(button);
            m.tapped = logical;
            assert!(m.frame(&controls, 0.016).0.pressed(logical));
            m.menu(false);
            for _ in 0..5 {
                let (frame, _) = m.frame(&controls, 0.016);
                assert!(!frame.held(logical) && !frame.pressed(logical));
            }
            m.keys.clear();
            m.frame(&controls, 0.016);
            m.keys.push(button);
            m.tapped = logical;
            let (again, _) = m.frame(&controls, 0.016);
            assert!(again.held(logical) && again.pressed(logical));
        }
    }

    #[test]
    fn what_was_held_before_the_menu_goes_on() {
        let controls = ControlSettings::default();
        let mut m = InputMapper::new();
        m.keys.push(Scancode::C);
        m.tapped = Buttons::CROUCH;
        m.frame(&controls, 0.016);
        m.menu(true);
        m.frame(&controls, 0.016);
        m.menu(false);
        assert!(m.frame(&controls, 0.016).0.held(Buttons::CROUCH));
    }

    #[test]
    fn a_new_press_right_after_a_menu_counts() {
        let controls = ControlSettings::default();
        let mut m = InputMapper::new();
        m.mouse_left = true;
        m.tapped = Buttons::LIGHT;
        m.frame(&controls, 0.016);
        m.menu(false);
        // Released and clicked again within one frame.
        m.tapped = Buttons::LIGHT;
        let (frame, _) = m.frame(&controls, 0.016);
        assert!(frame.pressed(Buttons::LIGHT) && frame.held(Buttons::LIGHT));
    }

    #[test]
    fn keyboard_sprint_never_dodges_or_slides() {
        assert_eq!(key_buttons(Scancode::LShift), Buttons::SPRINT);
        assert_eq!(key_buttons(Scancode::RShift), Buttons::SPRINT);
        assert_eq!(key_buttons(Scancode::LCtrl), Buttons::DODGE);
        assert_eq!(key_buttons(Scancode::C), Buttons::CROUCH);
        assert!(pad_buttons(Button::East).contains(Buttons::DODGE | Buttons::SPRINT));
    }

    /// Toggling is the simulation's business; a second latch here would disagree with it.
    #[test]
    fn toggle_options_do_not_change_what_is_held() {
        let controls = ControlSettings { toggle_crouch: true, toggle_sprint: true, ..Default::default() };
        let both = Buttons::CROUCH | Buttons::SPRINT;
        let mut m = InputMapper::new();
        m.tapped = both;
        assert!(m.frame(&controls, 0.016).0.pressed(both));
        assert!(!m.frame(&controls, 0.016).0.held(both));
    }

    #[test]
    fn screenshot_survives_a_skipped_frame_without_advancing_the_title() {
        let press = |repeat| Event::KeyDown {
            timestamp: 0,
            window_id: 0,
            keycode: None,
            scancode: Some(Scancode::F12),
            keymod: Mod::NOMOD,
            repeat,
            which: 0,
            raw: 0,
        };
        let mut m = InputMapper::new();
        m.device = InputDevice::XboxPad;
        m.handle(&press(false));
        let (frame, _) = m.frame(&ControlSettings::default(), 0.016);
        assert_eq!(frame.device, InputDevice::XboxPad);
        assert!(frame.held.is_empty() && frame.pressed.is_empty() && !m.take_any());
        assert!(m.take_screenshot());
        m.handle(&press(true));
        assert!(!m.take_screenshot());
        m.handle(&press(false));
        m.release_all();
        assert!(!m.take_screenshot());
    }

    #[test]
    fn unbound_keys_count_as_any_key_but_system_keys_do_not() {
        let press = |scancode| Event::KeyDown {
            timestamp: 0,
            window_id: 0,
            keycode: None,
            scancode: Some(scancode),
            keymod: Mod::NOMOD,
            repeat: false,
            which: 0,
            raw: 0,
        };
        let mut m = InputMapper::new();
        m.handle(&press(Scancode::J));
        assert!(m.take_any() && !m.take_any());
        m.handle(&press(Scancode::LAlt));
        assert!(!m.take_any());
    }
}
