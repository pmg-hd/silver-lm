//! Turns [`InputFrame`]s of any frame rate into per-step input with buffering.

use glam::{Vec2, Vec3};
use slm_core::input::{Buttons, InputDevice, InputFrame};
use slm_core::math::yaw_forward;
use slm_core::settings::ControlSettings;

/// How long a press is remembered while the current move cannot be cancelled yet.
pub const BUFFER: f32 = 0.15;
const TRACKED: usize = 16;

/// Input as seen by one simulation step.
#[derive(Clone, Debug)]
pub struct Controls {
    pub settings: ControlSettings,
    pub device: InputDevice,
    /// Movement stick, x right, y forward, length <= 1.
    pub stick: Vec2,
    /// Stick in world space, relative to the camera.
    pub wish: Vec3,
    held: Buttons,
    pressed: Buttons,
    released: Buttons,
    /// Seconds since each button was last pressed, until something consumes it.
    age: [f32; TRACKED],
    /// Toggle modes and "keep running": stays on until the stick rests.
    sprint_latch: bool,
    crouch_latch: bool,
    stick_rest: f32,
    /// Edges that arrived on frames too short to contain a step.
    waiting_pressed: Buttons,
    waiting_released: Buttons,
    /// The game was frozen by a menu since the last frame.
    paused: bool,
}

impl Controls {
    pub fn new(settings: ControlSettings) -> Self {
        Self {
            settings,
            device: InputDevice::default(),
            stick: Vec2::ZERO,
            wish: Vec3::ZERO,
            held: Buttons::empty(),
            pressed: Buttons::empty(),
            released: Buttons::empty(),
            age: [f32::INFINITY; TRACKED],
            sprint_latch: false,
            crouch_latch: false,
            stick_rest: 0.0,
            waiting_pressed: Buttons::empty(),
            waiting_released: Buttons::empty(),
            paused: false,
        }
    }

    /// A menu is open: nothing that happens to the buttons meanwhile is meant for Silver.
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Takes the input of a rendered frame.
    pub fn frame(&mut self, input: &InputFrame) {
        // Edges are also derived from the held state so a source that only reports it works.
        let mut fresh = input.held - self.held;
        if std::mem::take(&mut self.paused) {
            // Still down from closing the menu: it was not pressed for the game.
            fresh = Buttons::empty();
        }
        let mut pressed = input.pressed | fresh;
        // On a mouse the trigger and the sword are one button: letting go of the aim first does not
        // press it again.
        if input.device == InputDevice::KeyboardMouse
            && self.held(Buttons::FIRE)
            && !input.held(Buttons::FIRE)
        {
            pressed -= Buttons::LIGHT;
        }
        self.waiting_pressed |= pressed;
        self.waiting_released |= input.released | (self.held - input.held);
        self.held = input.held;
        self.stick = input.move_axis.clamp_length_max(1.0);
        self.device = input.device;
    }

    /// Prepares the next simulation step.
    pub fn step(&mut self, camera_yaw: f32, dt: f32) {
        self.pressed = std::mem::take(&mut self.waiting_pressed);
        self.released = std::mem::take(&mut self.waiting_released);
        for (i, age) in self.age.iter_mut().enumerate() {
            *age = if self.pressed.bits() >> i & 1 == 1 {
                0.0
            } else {
                *age + dt
            };
        }
        let stick = if self.stick.length() < 0.12 {
            Vec2::ZERO
        } else {
            self.stick
        };
        self.wish = yaw_forward(camera_yaw) * stick.y
            + yaw_forward(camera_yaw - std::f32::consts::FRAC_PI_2) * stick.x;

        self.stick_rest = if stick == Vec2::ZERO {
            self.stick_rest + dt
        } else {
            0.0
        };
        if self.settings.toggle_sprint {
            self.sprint_latch |= self.pressed(Buttons::DODGE);
        }
        if self.stick_rest > 0.2 || !self.settings.toggle_sprint {
            self.sprint_latch = false;
        }
        if self.settings.toggle_crouch {
            self.crouch_latch ^= self.pressed(Buttons::CROUCH);
        } else {
            self.crouch_latch = false;
        }
    }

    pub fn held(&self, button: Buttons) -> bool {
        self.held.intersects(button)
    }

    pub fn pressed(&self, button: Buttons) -> bool {
        self.pressed.intersects(button)
    }

    pub fn released(&self, button: Buttons) -> bool {
        self.released.intersects(button)
    }

    /// Sprint requested, by holding or toggling, and actually going somewhere.
    pub fn sprint(&self) -> bool {
        (self.held(Buttons::DODGE) || self.sprint_latch) && self.stick.length() > 0.35
    }

    pub fn crouch(&self) -> bool {
        if self.settings.toggle_crouch {
            self.crouch_latch
        } else {
            self.held(Buttons::CROUCH)
        }
    }

    /// Starts a toggled crouch, whatever it was before: diving goes down with every press.
    pub fn go_low(&mut self) {
        self.crouch_latch = self.settings.toggle_crouch;
    }

    /// Leaves a toggled crouch, e.g. when a move ends standing up.
    pub fn stand_up(&mut self) {
        self.crouch_latch = false;
    }

    /// True once per press if `button` went down in the last [`BUFFER`] seconds.
    pub fn take(&mut self, button: Buttons) -> bool {
        self.take_within(button, BUFFER)
    }

    pub fn take_within(&mut self, button: Buttons, window: f32) -> bool {
        let fresh = self.peek(button, window);
        if fresh {
            self.age[index(button)] = f32::INFINITY;
        }
        fresh
    }

    pub fn peek(&self, button: Buttons, window: f32) -> bool {
        self.age[index(button)] <= window
    }

    /// Forgets a buffered press.
    pub fn forget(&mut self, button: Buttons) {
        self.age[index(button)] = f32::INFINITY;
    }

    /// Takes a press back: what it asked for was interrupted and is still wanted.
    pub fn renew(&mut self, button: Buttons) {
        self.age[index(button)] = 0.0;
    }

    /// Forgets every buffered press (respawn, scripted moments).
    pub fn flush(&mut self) {
        self.age = [f32::INFINITY; TRACKED];
        self.sprint_latch = false;
        self.crouch_latch = false;
    }
}

fn index(button: Buttons) -> usize {
    let i = button.bits().trailing_zeros() as usize;
    debug_assert!(i < TRACKED, "only gameplay buttons are buffered");
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = crate::STEP;

    #[test]
    fn short_frames_do_not_lose_presses() {
        let mut c = Controls::new(ControlSettings::default());
        // Pressed and released between two steps.
        c.frame(&InputFrame {
            held: Buttons::JUMP,
            pressed: Buttons::JUMP,
            ..Default::default()
        });
        c.frame(&InputFrame {
            released: Buttons::JUMP,
            ..Default::default()
        });
        c.step(0.0, DT);
        assert!(c.pressed(Buttons::JUMP) && c.released(Buttons::JUMP) && !c.held(Buttons::JUMP));
        c.step(0.0, DT);
        assert!(!c.pressed(Buttons::JUMP));
        assert!(c.take(Buttons::JUMP) && !c.take(Buttons::JUMP));
    }

    #[test]
    fn buffer_expires() {
        let mut c = Controls::new(ControlSettings::default());
        c.frame(&InputFrame {
            held: Buttons::JUMP,
            ..Default::default()
        });
        for _ in 0..30 {
            c.step(0.0, DT);
        }
        assert!(!c.take(Buttons::JUMP));
    }

    #[test]
    fn stick_is_camera_relative() {
        let mut c = Controls::new(ControlSettings::default());
        c.frame(&InputFrame {
            move_axis: Vec2::new(1.0, 0.0),
            ..Default::default()
        });
        c.step(0.0, DT);
        assert!(c.wish.distance(Vec3::X) < 1e-5);
        c.step(std::f32::consts::FRAC_PI_2, DT);
        // Looking at -X, right is -Z.
        assert!(c.wish.distance(Vec3::NEG_Z) < 1e-5, "{}", c.wish);
    }

    #[test]
    fn toggled_sprint_ends_when_the_stick_rests() {
        let mut c = Controls::new(ControlSettings {
            toggle_sprint: true,
            ..Default::default()
        });
        let run = InputFrame {
            move_axis: Vec2::Y,
            ..Default::default()
        };
        c.frame(&InputFrame {
            held: Buttons::DODGE,
            ..run
        });
        c.step(0.0, DT);
        c.frame(&run);
        for _ in 0..60 {
            c.step(0.0, DT);
        }
        assert!(c.sprint());
        c.frame(&InputFrame::default());
        for _ in 0..60 {
            c.step(0.0, DT);
        }
        c.frame(&run);
        c.step(0.0, DT);
        assert!(!c.sprint());
    }

    #[test]
    fn closing_a_menu_presses_nothing() {
        for button in [Buttons::JUMP, Buttons::DODGE, Buttons::LIGHT] {
            let mut c = Controls::new(ControlSettings::default());
            c.pause();
            let down = InputFrame {
                held: button,
                ..Default::default()
            };
            for _ in 0..12 {
                c.frame(&down);
                c.step(0.0, DT);
                assert!(!c.peek(button, BUFFER), "{button:?}");
            }
            c.frame(&InputFrame::default());
            c.step(0.0, DT);
            c.frame(&down);
            c.step(0.0, DT);
            assert!(c.pressed(button), "the next press counts");
        }
    }

    #[test]
    fn a_toggled_crouch_survives_the_menu() {
        let mut c = Controls::new(ControlSettings {
            toggle_crouch: true,
            ..Default::default()
        });
        let down = InputFrame {
            held: Buttons::CROUCH,
            ..Default::default()
        };
        c.frame(&down);
        c.step(0.0, DT);
        assert!(c.crouch());
        c.pause();
        c.frame(&down);
        c.step(0.0, DT);
        assert!(c.crouch());
    }

    #[test]
    fn letting_go_of_the_aim_first_does_not_swing_the_sword() {
        let mut c = Controls::new(ControlSettings::default());
        for held in [Buttons::AIM | Buttons::FIRE, Buttons::LIGHT] {
            c.frame(&InputFrame {
                held,
                pressed: held,
                ..Default::default()
            });
            c.step(0.0, DT);
        }
        assert!(!c.peek(Buttons::LIGHT, BUFFER));
    }
}
