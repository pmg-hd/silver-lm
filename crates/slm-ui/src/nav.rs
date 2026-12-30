//! Menu navigation: one vocabulary for keyboard, mouse and pad.

use glam::Vec2;
use slm_core::input::{Buttons, InputDevice, InputFrame, Pointer};

const FIRST_REPEAT: f32 = 0.38;
const NEXT_REPEAT: f32 = 0.085;

/// Fires once when pressed, then repeats while held.
#[derive(Default)]
struct Repeater {
    held: bool,
    timer: f32,
    /// Already down when the screen opened: ignored until it is released.
    spent: bool,
}

impl Repeater {
    /// `pressed` catches taps shorter than a frame.
    fn step(&mut self, held: bool, pressed: bool, dt: f32) -> bool {
        if self.spent && held && !pressed {
            return false;
        }
        self.spent = false;
        if pressed || (held && !self.held) {
            self.held = held;
            self.timer = FIRST_REPEAT;
            return true;
        }
        self.held = held;
        if !held {
            return false;
        }
        self.timer -= dt;
        if self.timer <= 0.0 {
            self.timer += NEXT_REPEAT;
            return true;
        }
        false
    }
}

/// What the player asked for this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Intent {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub accept: bool,
    pub back: bool,
    pub previous_tab: bool,
    pub next_tab: bool,
    /// Secondary action (restore defaults) is being held.
    pub hold: bool,
    /// Anything at all was pressed.
    pub any: bool,
    /// Vertical stick or arrows, for free scrolling. Positive is down.
    pub scroll: f32,
    /// Pointer position in units.
    pub cursor: Vec2,
    pub moved: bool,
    pub click: bool,
    /// Mouse button is down.
    pub down_button: bool,
    pub wheel: f32,
}

#[derive(Default)]
pub struct Nav {
    directions: [Repeater; 4],
}

impl Nav {
    /// A new screen opened: whoever was running keeps running without moving its focus.
    pub fn enter_screen(&mut self) {
        for direction in &mut self.directions {
            direction.spent = true;
        }
    }

    pub fn read(
        &mut self,
        input: &InputFrame,
        pointer: Pointer,
        device: InputDevice,
        scale: f32,
        dt: f32,
    ) -> Intent {
        let axis = input.move_axis;
        let keyboard = device == InputDevice::KeyboardMouse;
        // On sticks one axis must clearly win, so a diagonal push does not move twice.
        let vertical = axis.y.abs() >= axis.x.abs();
        let wanted = [
            (Buttons::UI_UP, axis.y > 0.6 && vertical),
            (Buttons::UI_DOWN, axis.y < -0.6 && vertical),
            (Buttons::UI_LEFT, axis.x < -0.6 && !vertical),
            (Buttons::UI_RIGHT, axis.x > 0.6 && !vertical),
        ];
        let mut fired = [false; 4];
        for ((repeater, (button, stick)), fired) in
            self.directions.iter_mut().zip(wanted).zip(&mut fired)
        {
            *fired = repeater.step(input.held(button) || stick, input.pressed(button), dt);
        }
        let [up, down, left, right] = fired;
        let held = |b| f32::from(u8::from(input.held(b)));
        Intent {
            up,
            down,
            left,
            right,
            accept: input.pressed(Buttons::UI_ACCEPT),
            back: input.pressed(Buttons::UI_BACK | Buttons::PAUSE),
            previous_tab: input.pressed(Buttons::ALT_PARRY | Buttons::PARRY),
            // The d-pad already navigates, so INTERACT only counts as a key.
            next_tab: input.pressed(if keyboard {
                Buttons::INTERACT
            } else {
                Buttons::GRAPPLE
            }),
            hold: input.held(Buttons::HEAVY),
            any: !input.pressed.is_empty() || pointer.pressed,
            scroll: (held(Buttons::UI_DOWN) - held(Buttons::UI_UP) - axis.y).clamp(-1.0, 1.0),
            cursor: pointer.position / scale,
            moved: pointer.moved,
            click: pointer.pressed,
            down_button: pointer.down,
            wheel: pointer.wheel,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(held: Buttons, pressed: Buttons) -> InputFrame {
        InputFrame {
            held,
            pressed,
            ..Default::default()
        }
    }

    #[test]
    fn holding_a_direction_repeats_after_a_pause() {
        let mut nav = Nav::default();
        let mut moves = 0;
        for i in 0..60 {
            let pressed = if i == 0 {
                Buttons::UI_DOWN
            } else {
                Buttons::empty()
            };
            let input = frame(Buttons::UI_DOWN, pressed);
            let intent = nav.read(
                &input,
                Pointer::default(),
                InputDevice::KeyboardMouse,
                1.0,
                1.0 / 60.0,
            );
            moves += usize::from(intent.down);
            if i == 10 {
                assert_eq!(moves, 1);
            }
        }
        assert!((6..=10).contains(&moves), "{moves}");
    }

    #[test]
    fn a_direction_held_from_before_waits_for_a_new_press() {
        let mut nav = Nav::default();
        let step = |nav: &mut Nav, held, pressed| {
            let input = frame(held, pressed);
            nav.read(&input, Pointer::default(), InputDevice::KeyboardMouse, 1.0, 0.1)
                .down
        };
        let (none, down) = (Buttons::empty(), Buttons::UI_DOWN);
        step(&mut nav, down, down);
        nav.enter_screen();
        assert!((0..20).all(|_| !step(&mut nav, down, none)));
        assert!(!step(&mut nav, none, none));
        assert!(step(&mut nav, down, down));
        // Nothing was held: the first press acts at once.
        step(&mut nav, none, none);
        nav.enter_screen();
        assert!(step(&mut nav, down, down));
    }

    #[test]
    fn stick_and_button_together_move_once() {
        let mut nav = Nav::default();
        let mut input = frame(Buttons::UI_UP, Buttons::UI_UP);
        input.move_axis = Vec2::new(0.0, 1.0);
        let first = nav.read(&input, Pointer::default(), InputDevice::XboxPad, 1.0, 0.016);
        input.pressed = Buttons::empty();
        let second = nav.read(&input, Pointer::default(), InputDevice::XboxPad, 1.0, 0.016);
        assert!(first.up && !second.up);
    }

    #[test]
    fn dpad_down_does_not_switch_tabs() {
        let mut nav = Nav::default();
        let input = frame(Buttons::empty(), Buttons::INTERACT | Buttons::UI_DOWN);
        let pad = nav.read(
            &input,
            Pointer::default(),
            InputDevice::PlayStationPad,
            1.0,
            0.016,
        );
        assert!(!pad.next_tab && pad.down);
        let keys = nav.read(
            &input,
            Pointer::default(),
            InputDevice::KeyboardMouse,
            1.0,
            0.016,
        );
        assert!(keys.next_tab);
    }
}
