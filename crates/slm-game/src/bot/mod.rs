//! A scripted player. It answers with nothing but [`InputFrame`]s, so whatever it achieves a
//! person with a pad can achieve too.
//!
//! A route is a list of [`Section`]s, each starting at a depth along the level (the level runs
//! along -Z). After a fall the bot resumes the section it finds itself in, like a player would.
//! Steps either go somewhere or hand over to a brain: [`fight`] or [`stealth`].

mod fight;
mod arrival;
mod road;
pub use arrival::Arrival;
mod route;
mod showcase;
mod stealth;

pub use road::Road;

use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputDevice, InputFrame};
use slm_core::math::{Rng, flat, wrap_angle, yaw_forward, yaw_of};
use slm_core::view::{CombatStyle, Motion};

pub use route::{escape, garden, lake, prologue, ruins, temple};
pub use showcase::Showcase;

use crate::Game;
use crate::enemies::{Encounter, Status};
use crate::player::State;
use fight::Fighter;
use stealth::Shadow;

/// Longest stop to hear a conversation out.
const LISTEN: f32 = 24.0;
/// How long a tapped button stays down.
const TAP: f32 = 0.06;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gait {
    Still,
    Walk,
    Run,
    Sprint,
}

/// When a step is over.
#[derive(Clone, Copy, Debug)]
pub enum Until {
    /// Horizontal distance to the point the step runs towards.
    Near(f32),
    /// Distance in space from the hips to the point the step runs towards.
    Touching(f32),
    PastZ(f32),
    /// Standing on something beyond this `z`.
    LandedPastZ(f32),
    Motion(fn(Motion) -> bool),
    /// The grapple marker says a hook is in range.
    HookReady,
    Time(f32),
    Check(fn(&Game) -> bool),
    /// Nobody is talking any more.
    Quiet,
    Won(Encounter),
}

/// Who decides during a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Task {
    /// Go to `toward`.
    Go,
    Fight(Encounter),
}

#[derive(Clone, Debug)]
pub struct Step {
    pub name: &'static str,
    pub task: Task,
    pub toward: Vec3,
    pub gait: Gait,
    /// Pressed on the first frame.
    pub tap: Buttons,
    /// Held during the whole step.
    pub hold: Buttons,
    /// Point to look at; the direction of travel if `None`.
    pub look: Option<Vec3>,
    pub until: Until,
    /// Skips the step while true.
    pub moot: Option<fn(&Game) -> bool>,
    pub timeout: f32,
}

impl Step {
    pub fn to(name: &'static str, toward: [f32; 3], until: Until) -> Self {
        Self {
            name,
            task: Task::Go,
            toward: toward.into(),
            gait: Gait::Run,
            tap: Buttons::empty(),
            hold: Buttons::empty(),
            look: None,
            until,
            moot: None,
            timeout: 12.0,
        }
    }

    /// Strolls to a place with a view and hears out whoever is talking.
    pub fn listen(name: &'static str, at: [f32; 3], look: impl Into<Vec3>) -> Self {
        Self::to(name, at, Until::Quiet)
            .gait(Gait::Walk)
            .look(look)
            .timeout(LISTEN + 1.0)
    }

    pub fn fight(encounter: Encounter) -> Self {
        let name = match encounter {
            Encounter::Vanguard => "fight the first patrol",
            Encounter::Patrol => "clear the lower court",
            Encounter::Shield => "fight the shield bearer",
            Encounter::Guardian => "fight the guardian",
            Encounter::Drones => "fight the drones",
            Encounter::Camp => "fight the camp",
            Encounter::Mill => "reach the mill",
            Encounter::Quarry => "clear the quarry",
            Encounter::Relief => "fight the relief",
            Encounter::Warden => "fight the Warden",
            Encounter::Arena => "fight in the arena",
            Encounter::Canopy => "rain sanctuary",
        };
        Self {
            task: Task::Fight(encounter),
            timeout: 300.0,
            ..Self::to(name, [0.0; 3], Until::Won(encounter))
        }
    }

    pub fn gait(mut self, gait: Gait) -> Self {
        self.gait = gait;
        self
    }

    pub fn tap(mut self, buttons: Buttons) -> Self {
        self.tap = buttons;
        self
    }

    /// Pressed at the start and kept down until the step ends.
    pub fn hold(mut self, buttons: Buttons) -> Self {
        self.hold = buttons;
        self
    }

    pub fn look(mut self, at: impl Into<Vec3>) -> Self {
        self.look = Some(at.into());
        self
    }

    pub fn unless(mut self, moot: fn(&Game) -> bool) -> Self {
        self.moot = Some(moot);
        self
    }

    pub fn timeout(mut self, seconds: f32) -> Self {
        self.timeout = seconds;
        self
    }
}

#[derive(Clone, Debug)]
pub struct Section {
    pub name: &'static str,
    /// The section applies from this depth on.
    pub from_z: f32,
    pub steps: Vec<Step>,
}

/// One finished step, for timing reports.
#[derive(Clone, Copy, Debug)]
pub struct Lap {
    pub section: &'static str,
    pub step: &'static str,
    pub seconds: f32,
}

/// Who is holding the pad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// Knows the game: combos, parries, a dive for the relic.
    #[default]
    Expert,
    /// Goes through the camp unseen.
    Stealthy,
    /// Hesitates in front of everything, mashes and parries late.
    Clumsy,
}

/// What a brain wants in this frame.
#[derive(Clone, Copy, Debug, Default)]
struct Order {
    /// World direction, length 0..1.
    go: Vec3,
    look: Look,
    held: Buttons,
}

#[derive(Clone, Copy, Debug, Default)]
enum Look {
    /// Along the way.
    #[default]
    Ahead,
    At(Vec3),
    /// Following a target with a gun.
    Aim(Vec3),
    /// The camera frames a locked target by itself.
    Keep,
}

pub struct Bot {
    route: Vec<Section>,
    style: Style,
    section: usize,
    step: usize,
    /// Time in the current step and in the whole run.
    step_time: f32,
    pub time: f32,
    pub laps: Vec<Lap>,
    pub falls: u32,
    /// Description of the last step that timed out.
    pub stuck: Option<String>,
    pub done: bool,
    started: bool,
    held: Buttons,
    rng: Rng,
    /// Human imprecision: sideways offset of the current target.
    drift: f32,
    /// Seconds left of doing nothing, for whoever hesitates.
    pondering: f32,
    fighter: Fighter,
    relief: Showcase,
    shadow: Shadow,
    detour: Detour,
    /// Angular speed of the right thumb.
    turn: Vec2,
}

impl Bot {
    /// Plays the whole prologue.
    pub fn new(seed: u64) -> Self {
        Self::with_style(seed, Style::Expert)
    }

    pub fn with_style(seed: u64, style: Style) -> Self {
        Self::playing(prologue(), seed, style)
    }

    fn playing(route: Vec<Section>, seed: u64, style: Style) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            style,
            fighter: Fighter::new(style, rng.next_u64()),
            relief: Showcase::relief(seed),
            shadow: Shadow::default(),
            rng,
            ..Self::with_route(route)
        }
    }

    pub fn with_route(route: Vec<Section>) -> Self {
        Self {
            route,
            style: Style::Expert,
            section: 0,
            step: 0,
            step_time: 0.0,
            time: 0.0,
            laps: Vec::new(),
            falls: 0,
            stuck: None,
            done: false,
            started: false,
            held: Buttons::empty(),
            rng: Rng::new(1),
            drift: 0.0,
            pondering: 0.0,
            fighter: Fighter::new(Style::Expert, 1),
            relief: Showcase::relief(1),
            shadow: Shadow::default(),
            detour: Detour::default(),
            turn: Vec2::ZERO,
        }
    }

    /// Input for the next frame of `dt` seconds.
    pub fn input(&mut self, game: &Game, dt: f32) -> InputFrame {
        let view = game.view();
        let silver = &view.actors[0];
        let feet = silver.position;
        self.time += dt;
        self.step_time += dt;
        if view
            .events
            .iter()
            .any(|e| matches!(e, GameEvent::PlayerRespawn { .. }))
        {
            self.falls += u32::from(self.started && self.time > 0.5);
            self.resume(feet);
        }
        if !self.started {
            self.started = true;
            self.resume(feet);
        }
        while !self.done && self.finished_step(game) {
            self.next();
        }
        if self.done {
            return self.frame(InputFrame::default(), Buttons::empty());
        }
        if self.step_time > self.current().timeout {
            let step = self.current();
            self.stuck = Some(format!(
                "{} / {}: {:?} at {feet:.2} after {:.1}s",
                self.route[self.section].name, step.name, silver.body.motion, self.step_time
            ));
            self.resume(feet);
        }

        if self.pondering > 0.0 {
            // Hands off the pad: the clock of the step waits as well.
            self.pondering -= dt;
            self.step_time -= dt;
            self.turn = Vec2::ZERO;
            return self.frame(InputFrame::default(), Buttons::empty());
        }
        let order = match self.current().task {
            Task::Go => self.follow(game),
            Task::Fight(Encounter::Camp)
                if self.style == Style::Stealthy
                    && game.sim().enemies.status(Encounter::Camp) == Status::Unaware =>
            {
                self.shadow.think(game, dt)
            }
            Task::Fight(Encounter::Relief)
                if self.style != Style::Clumsy
                    && game.sim().enemies.status(Encounter::Relief) == Status::Fighting =>
            {
                let input = self.relief.input(game, dt);
                return self.frame(input, input.held);
            }
            Task::Fight(encounter) => self.fighter.think(game, encounter, dt),
        };
        let mut order = order;
        if matches!(self.current().task, Task::Fight(_)) {
            order.go = self.detour.steer(game, order.go, dt);
        }
        // Draw on the same press as the action. This also covers scripted shots
        // and the first silent takedown after leaving the flight deck.
        let player = &game.sim().player;
        if order.held.intersects(Buttons::AIM | Buttons::FIRE) {
            if player.arms.pistols && player.style != CombatStyle::Pistols {
                order.held |= Buttons::PISTOLS;
            }
        } else if order
            .held
            .intersects(Buttons::LIGHT | Buttons::HEAVY | Buttons::PARRY)
            && player.arms.sword
            && player.style != CombatStyle::Sword
        {
            order.held |= Buttons::SWORD;
        }
        let camera_yaw = yaw_of(view.camera.rotation * Vec3::NEG_Z);
        let angle = yaw_of(order.go) - camera_yaw;
        let speed = flat(order.go).length();
        let move_axis = if silver.body.motion == Motion::Dive && !matches!(order.look, Look::Ahead)
        {
            // Under water, forward goes where the camera looks.
            Vec2::Y * speed
        } else if speed > 0.01 {
            Vec2::new(-angle.sin(), angle.cos()) * speed
        } else {
            Vec2::ZERO
        };
        let look = self.look(game, &order, dt);
        self.frame(
            InputFrame {
                move_axis,
                look,
                device: InputDevice::XboxPad,
                ..Default::default()
            },
            order.held,
        )
    }

    /// Walks the current step.
    fn follow(&self, game: &Game) -> Order {
        let step = self.current();
        let feet = game.view().actors[0].position;
        let mut held = step.hold;
        let player = &game.sim().player;
        if self.style == Style::Expert && player.vials > 0 && player.health < 0.45 {
            held |= Buttons::HEAL;
        }
        if self.step_time < 0.05 {
            held |= step.tap;
        }
        let side = yaw_forward(yaw_of(step.toward - feet) - std::f32::consts::FRAC_PI_2);
        let far = flat(step.toward - feet).length().min(6.0) / 6.0;
        let mut toward = flat(step.toward + side * self.drift * far - feet);
        // A fight can end between a column and the rail. Clear the columns
        // before heading lengthwise down the narrow approach to the flight deck.
        if (-135.0..-111.0).contains(&feet.x)
            && (feet.z + 180.0).abs() < 5.0
            && (feet.z + 180.0).abs() > 2.5
            && step.toward.x > feet.x
        {
            toward = Vec3::Z * (-180.0 - feet.z);
        }
        let speed = match step.gait {
            Gait::Still => 0.0,
            Gait::Walk => 0.45,
            Gait::Run => 1.0,
            Gait::Sprint => {
                held |= Buttons::SPRINT;
                1.0
            }
        };
        Order {
            // Slow steps are strolls: they end on the spot instead of circling around it.
            go: if toward.length() > if step.gait == Gait::Walk { 0.35 } else { 0.05 } {
                toward.normalize() * speed
            } else {
                Vec3::ZERO
            },
            look: step.look.map_or(Look::Ahead, Look::At),
            held,
        }
    }

    /// Turns the camera like a relaxed hand would: it accelerates, never snaps.
    fn look(&mut self, game: &Game, order: &Order, dt: f32) -> Vec2 {
        let camera = game.view().camera;
        let forward = camera.rotation * Vec3::NEG_Z;
        let towards = |at: Vec3| {
            let to = at - camera.position;
            (yaw_of(to), (to.y / flat(to).length().max(0.5)).atan())
        };
        let (yaw, pitch, rate, limit) = match order.look {
            Look::Keep => {
                self.turn = Vec2::ZERO;
                return Vec2::ZERO;
            }
            Look::At(at) => {
                let (yaw, pitch) = towards(at);
                (yaw, pitch, 6.5, 3.2)
            }
            Look::Aim(at) => {
                let (yaw, pitch) = towards(at);
                (yaw, pitch, 15.0, 6.0)
            }
            Look::Ahead if order.go.length() > 0.05 => (yaw_of(order.go), -0.14, 5.0, 2.8),
            Look::Ahead => (yaw_of(forward), -0.1, 3.0, 1.5),
        };
        let error = Vec2::new(-wrap_angle(yaw - yaw_of(forward)), pitch - forward.y.asin());
        // Critically damped spring on the angle.
        let pull = error * rate * rate - self.turn * 2.0 * rate;
        self.turn = (self.turn + pull * dt.min(1.0 / 30.0)).clamp_length_max(limit);
        self.turn * dt
    }

    fn frame(&mut self, mut input: InputFrame, held: Buttons) -> InputFrame {
        input.held = held;
        input.pressed = held - self.held;
        input.released = self.held - held;
        self.held = held;
        input
    }

    fn current(&self) -> &Step {
        &self.route[self.section].steps[self.step]
    }

    fn finished_step(&self, game: &Game) -> bool {
        let view = game.view();
        let silver = &view.actors[0];
        let feet = silver.position;
        let step = self.current();
        if step.moot.is_some_and(|moot| moot(game)) {
            return true;
        }
        // Every tap lasts a few frames; do not swallow it.
        if step.tap != Buttons::empty() && self.step_time < 0.05 {
            return false;
        }
        match step.until {
            Until::Near(radius) => flat(step.toward - feet).length() < radius,
            Until::Touching(radius) => (feet + Vec3::Y * 0.9).distance(step.toward) < radius,
            Until::PastZ(z) => feet.z < z,
            Until::LandedPastZ(z) => feet.z < z && silver.body.grounded,
            Until::Motion(test) => test(silver.body.motion),
            Until::HookReady => view.hud.grapple.is_some_and(|m| m.ready >= 1.0),
            Until::Time(seconds) => self.step_time >= seconds,
            Until::Check(test) => test(game),
            // Whatever the place has to say starts a moment after she arrives.
            Until::Quiet => {
                let quiet = game.sim().story.quiet_for() > 0.6 && self.step_time > 1.6;
                quiet || self.step_time > LISTEN
            }
            Until::Won(encounter) => game.sim().enemies.status(encounter) == Status::Defeated,
        }
    }

    fn next(&mut self) {
        let (section, step) = (self.route[self.section].name, self.current().name);
        self.laps.push(Lap {
            section,
            step,
            seconds: self.step_time,
        });
        self.step_time = 0.0;
        self.step += 1;
        self.drift = self.rng.range(-0.25, 0.25);
        if self.step == self.route[self.section].steps.len() {
            self.step = 0;
            self.section += 1;
            if self.section == self.route.len() {
                self.section -= 1;
                self.done = true;
            }
        }
        // Stops to think before a new section, never in the middle of a move.
        if self.style == Style::Clumsy && self.step == 0 && !self.done && self.rng.unit() < 0.6 {
            self.pondering = self.rng.range(2.0, 11.0);
        }
    }

    /// Restarts the section that covers `feet`.
    fn resume(&mut self, feet: Vec3) {
        // A person lets go of everything after a fall and presses again.
        self.held = Buttons::empty();
        self.section = self
            .route
            .iter()
            .rposition(|s| feet.z <= s.from_z)
            .unwrap_or(0);
        if feet.x < -37. {
            if let Some(section) = self.route.iter().position(|s| s.name == "duel") {
                self.section = section;
            }
        }
        self.step = 0;
        self.step_time = 0.0;
        self.drift = 0.0;
    }
}

/// Walks around whatever is in the way: the brains only know straight lines.
#[derive(Default)]
struct Detour {
    /// Seconds of pushing without getting anywhere.
    pushing: f32,
    /// Seconds left of going sideways, and to which side.
    left: f32,
    side: f32,
}

impl Detour {
    fn steer(&mut self, game: &Game, go: Vec3, dt: f32) -> Vec3 {
        let player = &game.sim().player;
        let walking = matches!(player.state, State::Ground | State::Crouch);
        let blocked = walking && go.length() > 0.25 && flat(player.vel).length() < 0.5;
        self.pushing = if blocked { self.pushing + dt } else { 0.0 };
        if self.pushing > 0.35 {
            // The other side if this one did not lead anywhere.
            self.side = if self.side > 0.0 { -1.0 } else { 1.0 };
            self.left = 1.1;
            self.pushing = 0.0;
        }
        if self.left <= 0.0 {
            return go;
        }
        self.left -= dt;
        go * 0.25 + Vec3::new(-go.z, 0.0, go.x) * self.side
    }
}

/// Buttons on their way down and up again.
#[derive(Default)]
struct Taps {
    /// `(button, seconds left down, seconds until it may be pressed again)`.
    live: Vec<(Buttons, f32, f32)>,
}

impl Taps {
    /// Presses `button` for `seconds` unless a finger is still on it.
    fn press(&mut self, button: Buttons, seconds: f32) -> bool {
        let free = !self.live.iter().any(|(b, ..)| b.intersects(button));
        if free {
            self.live.push((button, seconds, seconds + 0.05));
        }
        free
    }

    fn tap(&mut self, button: Buttons) -> bool {
        self.press(button, TAP)
    }

    fn step(&mut self, dt: f32) -> Buttons {
        let held = self
            .live
            .iter()
            .filter(|(_, left, _)| *left > 0.0)
            .fold(Buttons::empty(), |all, (b, ..)| all | *b);
        for (_, left, rest) in &mut self.live {
            *left -= dt;
            *rest -= dt;
        }
        self.live.retain(|(_, _, rest)| *rest > 0.0);
        held
    }
}
