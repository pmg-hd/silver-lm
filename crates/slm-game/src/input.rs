//! Turns [`InputFrame`]s of any frame rate into per-step input with buffering.

use glam::{Vec2, Vec3};
use slm_core::input::{Buttons, InputDevice, InputFrame};
use slm_core::math::yaw_forward;
use slm_core::settings::ControlSettings;
use slm_core::view::CombatStyle;

/// How long a press is remembered while the current move cannot be cancelled yet.
pub const BUFFER: f32 = 0.15;
const TRACKED: usize = 24;
/// A stick that was at rest at the press still says where to if it tilts this soon after it: thumb
/// and finger never move at the very same moment.
pub const LATE_STICK: f32 = 0.06;

/// Input as seen by one simulation step.
#[derive(Clone, Debug)]
pub struct Controls {
    pub settings: ControlSettings,
    pub device: InputDevice,
    /// Movement stick, x right, y forward, length <= 1.
    pub stick: Vec2,
    /// Stick in world space, relative to the camera.
    pub wish: Vec3,
    blocked: bool,
    peaceful: bool,
    menu_axis: bool,
    raw_stick_y: f32,
    held: Buttons,
    pressed: Buttons,
    released: Buttons,
    /// Seconds since each button was last pressed, until something consumes it.
    age: [f32; TRACKED],
    /// Seconds since each button was last pressed, whether something consumed it or not.
    since: [f32; TRACKED],
    /// Stick at the last press of each button: where the player meant it to go. The world
    /// direction is fixed in the step of the press, so a turning camera does not bend it.
    press_stick: [Vec2; TRACKED],
    meant: [Vec3; TRACKED],
    /// Toggle modes and "keep running": stays on until the stick rests.
    sprint_latch: bool,
    crouch_latch: bool,
    combat_crouch: bool,
    pub(crate) combat_dodge: bool,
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
            blocked: false,
            peaceful: false,
            menu_axis: false,
            raw_stick_y: 0.,
            held: Buttons::empty(),
            pressed: Buttons::empty(),
            released: Buttons::empty(),
            age: [f32::INFINITY; TRACKED],
            since: [f32::INFINITY; TRACKED],
            press_stick: [Vec2::ZERO; TRACKED],
            meant: [Vec3::ZERO; TRACKED],
            sprint_latch: false,
            crouch_latch: false,
            combat_crouch: false,
            combat_dodge: false,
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
        self.raw_stick_y = self.stick.y;
        if self.raw_stick_y.abs() < 0.32 {
            self.menu_axis = false;
        }
        for (i, stick) in self.press_stick.iter_mut().enumerate() {
            if pressed.bits() >> i & 1 == 1 {
                *stick = self.stick;
            }
        }
        self.device = input.device;
    }

    /// Prepares the next simulation step.
    pub fn step(&mut self, camera_yaw: f32, dt: f32) {
        self.blocked = false;
        self.peaceful = false;
        self.pressed = std::mem::take(&mut self.waiting_pressed);
        self.released = std::mem::take(&mut self.waiting_released);
        if !self.held(Buttons::CROUCH) || self.pressed(Buttons::CROUCH) {
            self.combat_crouch = false;
        }
        if self.pressed(Buttons::DODGE) {
            self.combat_dodge = false;
        }
        let world = |stick: Vec2| {
            if stick.length() < 0.12 {
                Vec3::ZERO
            } else {
                yaw_forward(camera_yaw) * stick.y
                    + yaw_forward(camera_yaw - std::f32::consts::FRAC_PI_2) * stick.x
            }
        };
        let stick = if self.stick.length() < 0.12 {
            Vec2::ZERO
        } else {
            self.stick
        };
        self.wish = world(self.stick);
        for i in 0..TRACKED {
            if self.pressed.bits() >> i & 1 == 1 {
                self.age[i] = 0.0;
                self.since[i] = 0.0;
                self.meant[i] = world(self.press_stick[i]);
            } else {
                self.age[i] += dt;
                self.since[i] += dt;
            }
            if self.meant[i] == Vec3::ZERO && self.since[i] <= LATE_STICK {
                self.meant[i] = self.wish;
            }
        }

        self.stick_rest = if stick == Vec2::ZERO {
            self.stick_rest + dt
        } else {
            0.0
        };
        if self.settings.toggle_sprint && self.pressed(Buttons::SPRINT) {
            self.sprint_latch = !self.sprint_latch;
            // A tap just before moving counts as well.
            self.stick_rest = 0.0;
        } else if self.stick_rest > 0.2 || !self.settings.toggle_sprint {
            self.sprint_latch = false;
        }
        if self.settings.toggle_crouch {
            self.crouch_latch ^= self.pressed(Buttons::CROUCH);
        } else {
            self.crouch_latch = false;
        }
    }

    const COMBAT: Buttons = Buttons::from_bits_retain(
        Buttons::SPECIAL_A.bits() | Buttons::SPECIAL_B.bits() |
        Buttons::LIGHT.bits() | Buttons::HEAVY.bits() | Buttons::PARRY.bits() | Buttons::ALT_PARRY.bits()
        | Buttons::AIM.bits() | Buttons::FIRE.bits() | Buttons::LOCK_ON.bits()
        | Buttons::GRAPPLE.bits() | Buttons::SWORD.bits() | Buttons::PISTOLS.bits());

    /// Suppress offensive input at the bridge without losing held keys or locomotion.
    pub fn peaceful(&mut self) {
        self.peaceful = true;
        self.pressed -= Self::COMBAT;
        self.released -= Self::COMBAT;
        for button in Self::COMBAT.iter() {
            self.forget(button);
        }
    }

    pub fn held(&self, button: Buttons) -> bool {
        let held = if self.peaceful { self.held - Self::COMBAT } else { self.held };
        !self.blocked && held.intersects(button)
    }

    pub fn pressed(&self, button: Buttons) -> bool {
        self.pressed.intersects(button)
    }

    pub fn released(&self, button: Buttons) -> bool {
        self.released.intersects(button)
    }

    /// The pad's shoulder is always PARRY. Resolve shared keyboard and mouse
    /// controls after a weapon toggle so a simultaneous click uses the new style.
    pub(crate) fn guard_shortcuts(&self, style: CombatStyle) -> Buttons {
        match style {
            CombatStyle::Sword => Buttons::AIM,
            CombatStyle::Unarmed if self.device == InputDevice::KeyboardMouse => {
                Buttons::AIM | Buttons::ALT_PARRY
            }
            CombatStyle::Unarmed | CombatStyle::Pistols => Buttons::ALT_PARRY,
        }
    }

    pub(crate) fn route_guard(&mut self, style: CombatStyle) {
        let shortcuts = self.guard_shortcuts(style);
        if let Some(source) = (self.pressed & shortcuts).iter().next() {
            // One buffered press, even if both shortcuts went down together.
            // A change of style while holding the button never creates a fresh parry.
            self.redirect_press(source, Buttons::PARRY);
        }
    }

    fn redirect_press(&mut self, source: Buttons, action: Buttons) {
        self.pressed.insert(action);
        self.renew(action);
        self.since[index(action)] = 0.0;
        self.meant[index(action)] = self.meant(source);
    }

    /// Sprint requested, by holding or toggling, and actually going somewhere.
    pub fn sprint(&self) -> bool {
        (if self.settings.toggle_sprint {
            self.sprint_latch
        } else {
            self.held(Buttons::SPRINT)
        }) && self.stick.length() > 0.35
    }

    /// Route the press through the same buffer as a sidestep. Suppress crouching
    /// for the whole press, even if combat ends before the button comes up.
    pub(crate) fn evade_in_combat(&mut self) {
        if self.pressed(Buttons::CROUCH) {
            self.stand_up();
            self.combat_crouch = true;
            self.combat_dodge = true;
            self.forget(Buttons::CROUCH);
            self.redirect_press(Buttons::CROUCH, Buttons::DODGE);
        }
    }

    pub fn crouch(&self) -> bool {
        if self.combat_crouch {
            return false;
        }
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

    /// Where the stick pointed when `button` was last pressed, in the world. Zero at rest.
    pub fn meant(&self, button: Buttons) -> Vec3 {
        self.meant[index(button)]
    }

    /// Seconds since `button` was last pressed, whether something consumed it or not.
    pub fn since(&self, button: Buttons) -> f32 {
        self.since[index(button)]
    }

    /// A move that cannot be cut keeps what was pressed in its last `since` seconds, however long
    /// it takes. Of two answers to a blow, or two cuts, the later press is the one that counts.
    pub fn keep(&mut self, since: f32) {
        for (one, other) in [
            (Buttons::DODGE, Buttons::PARRY),
            (Buttons::LIGHT, Buttons::HEAVY),
        ] {
            match (self.pressed(one), self.pressed(other)) {
                (true, false) => self.forget(other),
                (false, true) => self.forget(one),
                _ => {}
            }
        }
        for button in [
            Buttons::DODGE,
            Buttons::PARRY,
            Buttons::JUMP,
            Buttons::LIGHT,
            Buttons::HEAVY,
            Buttons::GRAPPLE,
        ] {
            let age = &mut self.age[index(button)];
            if *age <= since {
                *age = 0.0;
            }
        }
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
    /// One menu step per stick deflection, with hysteresis around the dead zone.
    pub fn menu_direction(&mut self) -> i32 {
        let y = self.raw_stick_y;
        let moved = !self.menu_axis && y.abs() > 0.6;
        self.menu_axis |= moved;
        if self.pressed(Buttons::UI_UP) || (moved && y > 0.) {
            -1
        } else if self.pressed(Buttons::UI_DOWN) || (moved && y < 0.) {
            1
        } else {
            0
        }
    }

    /// Keep the physical held state so a held confirm never becomes a fresh jump.
    pub fn consume_menu(&mut self) {
        self.flush();
        self.menu_axis |= self.raw_stick_y.abs() > 0.6;
        self.blocked = true;
        self.pressed = Buttons::empty();
        self.released = Buttons::empty();
        self.wish = Vec3::ZERO;
        self.stick = Vec2::ZERO;
    }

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
    fn a_press_remembers_where_the_stick_pointed() {
        let mut c = Controls::new(ControlSettings::default());
        let light = |x: f32| InputFrame {
            held: Buttons::LIGHT,
            move_axis: Vec2::new(x, 0.0),
            ..Default::default()
        };
        // Two pictures within one step: the stick of the press counts, not the last one.
        c.frame(&light(1.0));
        c.frame(&InputFrame::default());
        c.step(0.0, DT);
        for _ in 0..20 {
            c.step(1.0, DT);
        }
        assert!(c.meant(Buttons::LIGHT).distance(Vec3::X) < 1e-5);
        // The thumb comes a moment after the finger, but not half a second after it.
        for (wait, meant) in [(4, Vec3::X), (60, Vec3::ZERO)] {
            c.frame(&InputFrame::default());
            c.step(0.0, DT);
            c.frame(&light(0.0));
            for _ in 0..wait {
                c.step(0.0, DT);
            }
            c.frame(&light(1.0));
            c.step(0.0, DT);
            assert!(c.meant(Buttons::LIGHT).distance(meant) < 1e-5);
        }
    }

    #[test]
    fn a_kept_press_waits_and_the_later_answer_wins() {
        let mut c = Controls::new(ControlSettings::default());
        let press = |c: &mut Controls, held: Buttons| {
            c.frame(&InputFrame {
                held,
                ..Default::default()
            });
            c.step(0.0, DT);
        };
        let mut time = 0.0;
        press(&mut c, Buttons::LIGHT);
        press(&mut c, Buttons::empty());
        for i in 0..80 {
            time += DT;
            press(
                &mut c,
                match i {
                    5 => Buttons::PARRY,
                    20 => Buttons::DODGE,
                    _ => Buttons::empty(),
                },
            );
            c.keep(time);
        }
        assert!(!c.peek(Buttons::LIGHT, 0.24), "from before the move");
        assert!(c.take(Buttons::DODGE) && !c.take(Buttons::PARRY));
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
            held: Buttons::SPRINT,
            ..run
        });
        c.step(0.0, DT);
        c.frame(&run);
        for _ in 0..60 {
            c.step(0.0, DT);
        }
        assert!(c.sprint());
        let press = InputFrame {
            held: Buttons::SPRINT,
            ..run
        };
        c.frame(&press);
        c.step(0.0, DT);
        assert!(!c.sprint());
        c.frame(&run);
        c.step(0.0, DT);
        c.frame(&press);
        c.step(0.0, DT);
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
