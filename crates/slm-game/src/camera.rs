//! Third person camera.
//!
//! The rig is simulated at the fixed step and interpolated like everything else, except the look
//! angles: mouse and stick motion is applied on the frame it arrives, so aiming never lags behind
//! the display whatever the frame rate.

use glam::{EulerRot, Quat, Vec2, Vec3};
use rapier3d::prelude::Ball;
use slm_core::events::{GameEvent, Thing};
use slm_core::input::InputDevice;
use slm_core::math::{
    Spring, approach, damp, damp_vec3, flat, look_dir, smoothstep, wrap_angle, yaw_forward, yaw_of,
};
use slm_core::view::{CameraView, Focus, Side};
use slm_level::metrics;

use crate::physics::{Physics, group};
use crate::player::{CameraCue, Pace, ViewDir};

const PITCH_MIN: f32 = -1.2;
const PITCH_MAX: f32 = 1.05;
const REST_PITCH: f32 = -0.16;
const PROBE_RADIUS: f32 = 0.18;
/// Length of the flight from the title view into the game.
const FLIGHT_TIME: f32 = 2.8;
const BASE_FOV: f32 = 0.92;
/// Air left between the orbit point and a ceiling, so moving along it never counts as a touch.
const CEILING_GAP: f32 = 0.05;
/// How fast the view dips under a low ceiling (m/s).
const DIP_SPEED: f32 = 3.6;

/// A camera position chosen by the story. The simulation decides who controls Silver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov_y: f32,
    /// Seconds to blend in, hold and blend out.
    pub blend_in: f32,
    pub hold: f32,
    pub blend_out: f32,
}

/// Wishes of other systems for this step.
#[derive(Clone, Copy, Debug, Default)]
pub struct CameraAsk {
    /// Keep this point framed together with Silver.
    pub lock_on: Option<Vec3>,
    /// Over the shoulder view for the pistols.
    pub aiming: bool,
    /// Point the pistols settled on. A resting hand is helped towards it.
    pub assist: Option<Vec3>,
    /// Enemies around: step back a little to see them.
    pub fighting: bool,
    /// Several of them close by: frame them together with her.
    pub group: Option<Group>,
    /// She leaps from one enemy to the next and comes down here: the picture must not hop with her.
    pub landing: Option<Vec3>,
}

/// A crowd as the camera sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub center: Vec3,
    pub radius: f32,
    pub count: u8,
    /// Whoever strikes next.
    pub threat: Option<Vec3>,
    /// Whoever stands between the camera and her.
    pub veil: Option<Vec3>,
}

#[derive(Clone, Copy, Debug)]
struct Rig {
    /// Point the camera orbits, lagging slightly behind the player.
    pivot: Vec3,
    /// Yaw and pitch added by the rig itself on top of the player's look input.
    yaw: f32,
    pitch: f32,
    distance: f32,
    shoulder: f32,
    /// Sideways room for the shoulder. Lost at once, regained gradually.
    aside: f32,
    fov: f32,
    roll: f32,
    /// Distance the environment allows, recovering gradually.
    clear: f32,
    /// How much lower than the view direction the arm points to pass under something.
    duck: f32,
    shake: Vec3,
}

impl Rig {
    /// Shoulder offset that fits, with its sign.
    fn side(&self) -> f32 {
        self.shoulder.clamp(-self.aside, self.aside)
    }
}

/// Target values for a pace of movement.
struct Framing {
    distance: f32,
    height: f32,
    shoulder: f32,
    fov: f32,
    roll: f32,
}

enum Mode {
    Title,
    Flight(f32),
    Play,
}

pub struct Camera {
    look_yaw: f32,
    look_pitch: f32,
    prev: Rig,
    now: Rig,
    distance: Spring,
    height: Spring,
    shoulder: Spring,
    fov: Spring,
    roll: Spring,
    lead: Vec3,
    /// Shift of the orbit point towards a group.
    aside: Vec3,
    mode: Mode,
    /// Yaw and pitch the player added since the title: both ends of the flight turn with them.
    flight_look: Vec2,
    /// Seconds without look input.
    idle: f32,
    title_time: f32,
    trauma: f32,
    rumble: f32,
    rumble_time: f32,
    shake_scale: f32,
    clock: f32,
    shot: Option<(Shot, f32)>,
    /// A target is locked: the look input switches targets instead of turning the view.
    locked: bool,
    flick: f32,
    /// Direction already acted on, until the hand rests or reverses.
    flick_used: f32,
    flick_idle: f32,
    /// 0..1, how much the group decides about the picture.
    crowd: f32,
    /// Yaw per second added for the group.
    crowd_turn: f32,
    /// Yaw of the last step and how fast it changes, whoever turns it.
    facing: f32,
    spin: f32,
}

/// Far enough to the side that Silver does not hide whoever is in front of her.
const FIGHT_SHOULDER: f32 = 0.95;
/// Among several the view is higher and more central: whoever is on either side has to fit.
const GROUP_HEIGHT: f32 = 1.8;
const GROUP_SHOULDER: f32 = 0.35;
const GROUP_PITCH: f32 = -0.36;
/// Fastest turn towards a group, in radians per second, and how long the hand has to rest before.
const GROUP_TURN: f32 = 0.6;
const GROUP_PATIENCE: f32 = 0.8;
/// How far from the middle of the picture the group and whoever strikes next may be, in radians.
const GROUP_SLACK: f32 = 0.32;
const THREAT_SLACK: f32 = 0.5;
/// Turn that uncovers her when somebody stands in front of her, in radians.
const UNVEIL: f32 = 0.24;
/// Whoever is further round than this stays behind her: warnings tell of him, not the camera.
const THREAT_BEHIND: f32 = 1.9;
/// Fastest turn of a locked view, in radians per second. Targets that jump over her are not
/// worth a whip of the camera.
const LOCK_TURN: f32 = 3.6;
/// Look input, in radians, that counts as a flick towards another target.
const FLICK: f32 = 0.22;

impl Camera {
    pub fn title(facing: f32, feet: Vec3) -> Self {
        let rig = Rig {
            pivot: feet + Vec3::Y * 1.45,
            yaw: 0.0,
            pitch: 0.0,
            distance: 3.4,
            shoulder: 0.4,
            aside: 1.0,
            fov: BASE_FOV,
            roll: 0.0,
            clear: 3.4,
            duck: 0.0,
            shake: Vec3::ZERO,
        };
        Self {
            look_yaw: facing,
            look_pitch: REST_PITCH,
            prev: rig,
            now: rig,
            distance: Spring::at(rig.distance),
            height: Spring::at(1.45),
            shoulder: Spring::at(rig.shoulder),
            fov: Spring::at(rig.fov),
            roll: Spring::at(0.0),
            lead: Vec3::ZERO,
            aside: Vec3::ZERO,
            mode: Mode::Title,
            flight_look: Vec2::ZERO,
            idle: 0.0,
            title_time: 0.0,
            trauma: 0.0,
            rumble: 0.0,
            rumble_time: 0.0,
            shake_scale: 1.0,
            clock: 0.0,
            shot: None,
            locked: false,
            flick: 0.0,
            flick_used: 0.0,
            flick_idle: 0.0,
            crowd: 0.0,
            crowd_turn: 0.0,
            facing,
            spin: 0.0,
        }
    }

    pub fn set_shake_scale(&mut self, scale: f32) {
        self.shake_scale = scale;
    }

    /// Leaves the title view. No cut: both views keep moving while one turns into the other.
    pub fn begin(&mut self) {
        if matches!(self.mode, Mode::Title) {
            self.mode = Mode::Flight(0.0);
        }
    }

    /// Skips the title and any flight (debug teleports).
    pub fn cut_to_play(&mut self) {
        self.mode = Mode::Play;
        self.shot = None;
    }

    pub fn is_title(&self) -> bool {
        matches!(self.mode, Mode::Title)
    }

    /// Jumps behind a character standing at `feet`.
    pub fn snap(&mut self, physics: &Physics, feet: Vec3, yaw: Option<f32>) {
        if let Some(yaw) = yaw {
            self.look_yaw = yaw;
            self.look_pitch = REST_PITCH;
            self.now.yaw = 0.0;
            self.now.pitch = 0.0;
        }
        self.lead = Vec3::ZERO;
        self.aside = Vec3::ZERO;
        self.now.duck = 0.0;
        self.now.shake = Vec3::ZERO;
        self.trauma = 0.0;
        self.rumble_time = 0.0;
        self.rumble = 0.0;
        self.crowd = 0.0;
        self.crowd_turn = 0.0;
        self.locked = false;
        self.flick = 0.0;
        self.flick_used = 0.0;
        self.facing = self.look_yaw + self.now.yaw;
        self.spin = 0.0;
        let (roof, _) = headroom(physics, feet, Vec3::ZERO);
        self.now.pivot = feet + Vec3::Y * self.height.value.min(roof);
        self.now.clear = self.now.distance;
        self.prev = self.now;
    }

    /// Player look input of a rendered frame.
    pub fn look(&mut self, x: f32, y: f32) {
        if self.is_title() {
            return;
        }
        if self.locked && self.shot.is_none() {
            if x != 0.0 {
                self.flick_idle = 0.0;
                if x * self.flick_used < 0.0 {
                    self.flick_used = 0.0;
                }
                if self.flick_used == 0.0 {
                    self.flick += x;
                }
            }
            return;
        }
        if x != 0.0 || y != 0.0 {
            self.idle = 0.0;
        }
        self.look_yaw = wrap_angle(self.look_yaw - x);
        let pitch = (self.look_pitch + self.now.pitch + y).clamp(PITCH_MIN, PITCH_MAX);
        let turn = Vec2::new(-x, pitch - self.now.pitch - self.look_pitch);
        self.look_pitch = pitch - self.now.pitch;
        if matches!(self.mode, Mode::Flight(_)) {
            self.flight_look += turn;
        }
    }

    /// Direction (-1 left, 1 right) in which the player wants another target, once per flick.
    pub fn take_flick(&mut self) -> f32 {
        if self.flick.abs() < FLICK {
            return 0.0;
        }
        self.flick_used = std::mem::take(&mut self.flick).signum();
        self.flick_used
    }

    pub fn play_shot(&mut self, shot: Shot) {
        self.shot = Some((shot, 0.0));
    }

    pub fn end_shot(&mut self) {
        if let Some((shot, t)) = &mut self.shot {
            *t = shot.blend_in + shot.hold + shot.blend_out * (1. - (*t / shot.blend_in.max(0.001)).min(1.));
        }
    }

    /// Kick from a hit, a landing or a shot; decays in well under a second.
    pub fn shake(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).min(1.0);
    }

    pub fn on_event(&mut self, event: &GameEvent) {
        match *event {
            GameEvent::Land { impact, .. } if impact > 0.4 => self.shake((impact - 0.3) * 0.7),
            // What he weighs is felt when she lets go of him, not when she leaps.
            GameEvent::Throw { .. } => self.shake(0.16),
            GameEvent::Impact { hit, .. } if hit.thing == Thing::Trooper && hit.speed > 5.0 => {
                self.shake((hit.speed * 0.022).min(0.3));
            }
            GameEvent::Quake { strength, seconds } => {
                self.rumble = self.rumble.max(strength);
                self.rumble_time = self.rumble_time.max(seconds);
            }
            _ => {}
        }
    }

    /// View direction for the simulation: movement is relative to it and hooks are picked by it.
    pub fn direction(&self) -> ViewDir {
        let (yaw, pitch) = self.angles(1.0);
        let forward = look_dir(yaw, pitch);
        ViewDir {
            eye: self.now.pivot - forward * self.now.clear,
            forward,
            yaw,
            pitch,
        }
    }

    /// Where the picture is really taken from: over the shoulder and with the arm swung down.
    pub fn eye(&self) -> Vec3 {
        let (yaw, pitch) = self.angles(1.0);
        let right = yaw_forward(yaw - std::f32::consts::FRAC_PI_2);
        let arm = look_dir(yaw, pitch + self.now.duck);
        self.now.pivot + right * self.now.side() - arm * self.now.clear
    }

    fn angles(&self, alpha: f32) -> (f32, f32) {
        let yaw = self.prev.yaw + wrap_angle(self.now.yaw - self.prev.yaw) * alpha;
        let pitch = self.prev.pitch + (self.now.pitch - self.prev.pitch) * alpha;
        (
            wrap_angle(self.look_yaw + yaw),
            (self.look_pitch + pitch).clamp(PITCH_MIN, PITCH_MAX),
        )
    }

    pub fn step(
        &mut self,
        cue: &CameraCue,
        ask: CameraAsk,
        device: InputDevice,
        physics: &Physics,
        dt: f32,
    ) {
        self.prev = self.now;
        self.clock += dt;
        self.idle += dt;
        self.locked = ask.lock_on.is_some();
        self.flick_idle += dt;
        if !self.locked || self.flick_idle > 0.09 {
            self.flick_used = 0.0;
            self.flick = 0.0;
        }
        self.flick = damp(self.flick, 0.0, 6.0, dt);
        match &mut self.mode {
            Mode::Title => self.title_time += dt,
            Mode::Flight(t) => {
                self.title_time += dt;
                *t += dt;
                if *t >= FLIGHT_TIME {
                    self.mode = Mode::Play;
                }
            }
            Mode::Play => {}
        }
        if let Some((shot, t)) = &mut self.shot {
            *t += dt;
            if *t > shot.blend_in + shot.hold + shot.blend_out {
                self.shot = None;
            }
        }

        let mut frame = framing(cue);
        let group = ask.group.filter(|_| !ask.aiming);
        let (into, pace) = if group.is_some() {
            (1.0, 0.45)
        } else {
            (0.0, 1.2)
        };
        self.crowd = approach(self.crowd, into, dt / pace);
        let crowd = smoothstep(0.0, 1.0, self.crowd);
        if ask.aiming {
            frame = Framing {
                distance: 1.75,
                height: 1.5,
                shoulder: 0.52,
                fov: 0.7,
                roll: 0.0,
            };
        } else if let Some(target) = ask.lock_on {
            // Step back as the target gets further away so both stay in the picture.
            frame.distance = 3.9 + (target.distance(cue.feet) * 0.12).min(1.4);
            frame.height = 1.75;
            frame.shoulder = FIGHT_SHOULDER;
        } else if ask.fighting {
            frame.distance += 0.85;
            frame.height += 0.25;
            frame.shoulder = FIGHT_SHOULDER;
        }
        if let Some(group) = group {
            // The same for every step she takes among them: a dance needs a steady frame.
            frame = frame.towards(&group_framing(&group), crowd);
        }
        let quick = if ask.aiming { 4.0 } else { 1.0 };
        self.now.distance = self.distance.update(frame.distance, 1.1 * quick, 1.0, dt);
        self.now.shoulder = self.shoulder.update(frame.shoulder, 1.0 * quick, 1.0, dt);
        self.now.fov = self.fov.update(frame.fov, 1.5 * quick, 0.9, dt);
        self.now.roll = self.roll.update(frame.roll, 2.2, 0.9, dt);
        let height = self.height.update(frame.height, 2.0, 1.0, dt);

        // Look a little ahead of where she is going.
        let ahead = (flat(cue.velocity) * 0.09).clamp_length_max(0.85);
        self.lead = damp_vec3(
            self.lead,
            if ask.aiming { Vec3::ZERO } else { ahead },
            3.2,
            dt,
        );
        let aside = group
            .filter(|_| ask.lock_on.is_none())
            .map_or(Vec3::ZERO, |g| {
                (flat(g.center - cue.feet) * 0.2).clamp_length_max(0.85) * crowd
            });
        self.aside = damp_vec3(self.aside, aside, 2.5, dt);
        let goal = cue.feet + Vec3::Y * height + self.lead + self.aside;
        let lag = goal - self.now.pivot;
        // Tight sideways, lazy upwards while she is close: jumps read as jumps instead of moving
        // the whole world.
        let aloft = ask.landing.is_some() || matches!(cue.pace, Pace::Air | Pace::Slide);
        let vertical = if aloft && lag.y.abs() < 1.1 {
            3.4 - 1.4 * crowd
        } else {
            9.0 + 4.0 * lag.y.abs()
        };
        // Among several she darts ahead and the picture glides after her.
        let tight = 24.0 - 12.0 * crowd;
        let level = damp_vec3(flat(self.now.pivot), flat(goal), tight, dt);
        let (low, soon) = headroom(physics, cue.feet, cue.velocity);
        let roof = cue.feet.y + low.min(soon);
        let y = if roof < self.now.pivot.y {
            // In time for what comes, but gliding: a slide under a beam is no drop.
            let down = damp(self.now.pivot.y, goal.y.min(roof), 16.0, dt);
            down.max(self.now.pivot.y - DIP_SPEED * dt)
        } else {
            damp(self.now.pivot.y, goal.y.min(roof), vertical, dt)
        };
        // However lazy, never under her knees: slopes and ledges begin there.
        let y = y.max(cue.feet.y + 0.55).min(cue.feet.y + low);
        // Looking ahead must not push the orbit point into a wall she is running at.
        let axis = cue.feet.with_y(y);
        let out = level.with_y(y) - axis;
        let reach = out.length();
        let dir = out.normalize_or(Vec3::X);
        let ball = Ball::new(PROBE_RADIUS);
        let blocked = physics.sweep(&ball, axis, dir, reach, 0.02, group::OPAQUE);
        self.now.pivot = axis + dir * blocked.map_or(reach, |hit| hit.distance);

        self.align(cue, ask, device, dt);
        let (yaw, _) = self.angles(1.0);
        let turned = wrap_angle(yaw - std::mem::replace(&mut self.facing, yaw)) / dt;
        self.spin = damp(self.spin, turned.clamp(-4.0, 4.0), 12.0, dt);
        self.collide(cue, ask.landing, cue.feet.y + soon, physics, dt);
        self.tremble(dt);
    }

    /// Turns by itself towards the action when the player leaves the camera alone.
    fn align(&mut self, cue: &CameraCue, ask: CameraAsk, device: InputDevice, dt: f32) {
        let (yaw, pitch) = self.angles(1.0);
        if let Some(target) = ask.lock_on {
            let to = target - self.now.pivot;
            let delta = wrap_angle(yaw_of(to) - yaw);
            let slope = (to.y / flat(to).length().max(1.5)).atan() * 0.6 - 0.1;
            // Keep the floor visible around a locked melee target. Let elevated targets
            // and the pistol sights take precedence.
            let slope = if ask.aiming || ask.group.is_none() {
                slope
            } else {
                let level = 1.0 - smoothstep(0.0, 2.0, to.y);
                slope + (GROUP_PITCH - slope) * level * self.crowd
            };
            // Right over her head a target has no direction: wait until it comes down on one side.
            let clear = smoothstep(0.5, 2.4, flat(to).length());
            let turn = delta * (1.0 - (-7.0 * dt).exp()) * clear;
            let most = LOCK_TURN * dt;
            self.now.yaw = wrap_angle(self.now.yaw + turn.clamp(-most, most));
            self.now.pitch += (slope - pitch) * (1.0 - (-5.0 * dt).exp());
            return;
        }
        if ask.aiming {
            // Never against the player: only while the hand rests, and only what is almost there.
            let pull = if device == InputDevice::KeyboardMouse {
                1.6
            } else {
                4.5
            };
            if let Some(target) = ask.assist.filter(|_| self.idle > 0.05) {
                let eye = self.now.pivot - look_dir(yaw, pitch) * self.now.clear;
                let to = target - eye;
                let turn = wrap_angle(yaw_of(to) - yaw);
                let rise = (to.y / flat(to).length().max(1.0)).atan() - pitch;
                let k = 1.0 - (-pull * dt).exp();
                self.now.yaw = wrap_angle(self.now.yaw + turn * k);
                self.now.pitch += rise * k;
            }
            return;
        }
        if let Some(group) = ask.group {
            self.attend(cue, &group, yaw, pitch, dt);
            return;
        }
        self.crowd_turn = 0.0;
        // A hand on the mouse is more precise than one on a stick: wait longer before helping.
        let patience = if device == InputDevice::KeyboardMouse {
            1.4
        } else {
            0.45
        };
        let trust = smoothstep(patience, patience + 0.8, self.idle);
        let Some((dir, strength)) = cue.align.filter(|_| trust > 0.0) else {
            return;
        };
        let delta = wrap_angle(yaw_of(dir) - yaw);
        // Walking towards the camera must not make it spin around.
        let relevant = 1.0 - smoothstep(1.7, 2.6, delta.abs());
        let speed = strength * 1.9 * relevant * trust;
        self.now.yaw = wrap_angle(self.now.yaw + delta * (1.0 - (-speed * dt).exp()));
        let rest = match cue.pace {
            Pace::Swing => -0.02,
            Pace::Slide => -0.08,
            Pace::Dive => return,
            _ => REST_PITCH,
        };
        let settle = 0.9 * trust * relevant * strength;
        self.now.pitch += (rest - pitch) * (1.0 - (-settle * dt).exp());
    }

    /// Brings the group, or whoever strikes next, back into the picture: slowly, only as far as
    /// needed, and never while the player looks around.
    fn attend(&mut self, cue: &CameraCue, group: &Group, yaw: f32, pitch: f32, dt: f32) {
        // Seen from the camera, or somebody between it and her would count as in front.
        let eye = self.now.pivot - look_dir(yaw, pitch) * self.now.clear;
        let off = |at: Vec3| wrap_angle(yaw_of(flat(at - eye)) - yaw);
        let beyond = |delta: f32, slack: f32| delta.signum() * (delta.abs() - slack).max(0.0);
        let threat = group
            .threat
            .map(off)
            .filter(|delta| delta.abs() < THREAT_BEHIND);
        let turn = match threat {
            Some(delta) => beyond(delta, THREAT_SLACK),
            None => {
                // In the middle of them they have no direction.
                let to = flat(group.center - cue.feet);
                let delta = wrap_angle(yaw_of(to) - yaw);
                // Right behind, either way would do: keep the one already taken.
                let delta = if delta.abs() > 2.5 && self.crowd_turn != 0.0 {
                    delta.abs() * self.crowd_turn.signum()
                } else {
                    delta
                };
                beyond(delta, GROUP_SLACK) * smoothstep(0.8, 2.4, to.length())
            }
        };
        // Around her the eye goes to the side that is already the shorter one. A blow on its way
        // at the edge of the picture is worth more.
        let turn = match group.veil {
            Some(at) if turn.abs() < UNVEIL => {
                let right = yaw_forward(yaw - std::f32::consts::FRAC_PI_2);
                let aside = flat(at - cue.feet).dot(right);
                let way = if self.crowd_turn.abs() > 0.1 {
                    self.crowd_turn.signum()
                } else {
                    -aside.signum()
                };
                way * UNVEIL
            }
            _ => turn,
        };
        let rested = smoothstep(GROUP_PATIENCE, GROUP_PATIENCE + 0.4, self.idle);
        let speed = (turn * 2.2).clamp(-GROUP_TURN, GROUP_TURN) * rested;
        // The hand of the player stops it at once.
        self.crowd_turn = if rested > 0.0 {
            damp(self.crowd_turn, speed, 5.0, dt)
        } else {
            0.0
        };
        self.now.yaw = wrap_angle(self.now.yaw + self.crowd_turn * dt);
        self.now.pitch += (GROUP_PITCH - pitch) * (1.0 - (-1.6 * rested * dt).exp());
    }

    /// Fits the arm into the space behind her, looking a moment ahead so that ceilings and
    /// corners move the camera instead of cutting to a close-up.
    fn collide(
        &mut self,
        cue: &CameraCue,
        landing: Option<Vec3>,
        roof: f32,
        physics: &Physics,
        dt: f32,
    ) {
        const ANTICIPATION: f32 = 0.24;
        /// Metres per second when closing in for a predicted obstruction.
        const PREVIEW_SPEED: f32 = 12.0;
        /// Response time for a column already obstructing the wide view.
        const RETREAT_TIME: f32 = 0.03;
        /// Where a leap ends is known from its first moment.
        const FLIGHT: f32 = 0.5;
        let (yaw, pitch) = self.angles(1.0);
        let here = self.now.pivot;
        let wide = shoulder_point(physics, here, yaw, self.now.shoulder).distance(here);
        self.now.aside = wide.min(damp(self.now.aside, wide, 6.0, dt));
        let (shoulder, distance) = (self.now.side(), self.now.distance);
        // The orbit point follows jumps lazily, so only part of the climb will show by then.
        let orbit_lead = ANTICIPATION + 0.08 * self.crowd;
        let climb = cue.velocity.y.clamp(0.0, 8.0) * 0.5 * orbit_lead;
        let there = here + flat(cue.velocity) * orbit_lead;
        let there = there.with_y((here.y + climb).min(roof));
        let ahead = if physics.clear(here, there, group::OPAQUE) {
            there
        } else {
            here
        };
        // The group can move the pivot past a column while Silver herself is still
        // behind it. Predict obstructions along her sight line as well as the arm.
        let chest = cue.feet + Vec3::Y * 1.2;
        let free_at = |pivot, yaw, duck| {
            let arm = pitch + duck;
            let free = free_distance(physics, pivot, yaw, arm, shoulder, distance);
            if self.crowd <= 0.0 {
                return free;
            }
            let from = chest + (pivot - here);
            let right = yaw_forward(yaw - std::f32::consts::FRAC_PI_2);
            let eye = pivot + right * shoulder - look_dir(yaw, arm) * free;
            let sight = eye - from;
            let length = sight.length().max(0.01);
            physics
                .sweep(
                    &Ball::new(PROBE_RADIUS),
                    from,
                    sight / length,
                    length,
                    0.05,
                    group::OPAQUE,
                )
                .map_or(free, |hit| free * (hit.distance / length))
        };
        let free_from = |pivot, duck| free_at(pivot, yaw, duck);
        // Around a group the view keeps turning: it knows which column comes next.
        let swept = self.spin * orbit_lead;
        let turning = self.crowd > 0.0 && swept.abs() > 0.01;
        let room = |duck: f32| {
            let free = free_from(here, duck).min(free_from(ahead, duck));
            if !turning {
                return free;
            }
            free.min(free_at(here, yaw + swept * 0.5, duck))
                .min(free_at(here, yaw + swept, duck))
        };
        // Under something low the arm swings down until it fits, while the view stays level.
        let mut duck = 0.0;
        let mut best = room(0.0);
        // Once down it stays there until the view behind is clear, instead of catching the edge.
        let (enough, gain) = if self.now.duck > 0.03 {
            (0.97, 0.1)
        } else {
            (0.8, 0.6)
        };
        if best < enough * distance {
            for lower in [0.12, 0.24, 0.38, 0.52, 0.68] {
                let free = room(lower);
                if free > best + gain {
                    (best, duck) = (free, lower);
                }
                if free > 0.95 * distance {
                    break;
                }
            }
        }
        // The rates are for small changes; the arm never swings faster than the eye can follow.
        let (rate, most) = if duck > self.now.duck {
            (14.0, 2.2)
        } else {
            (5.0, 1.5)
        };
        let swing = damp(self.now.duck, duck, rate, dt) - self.now.duck;
        self.now.duck += swing.clamp(-most * dt, most * dt);
        let clear = self.now.clear;
        let hurry = distance / orbit_lead;
        let free = free_from(here, duck).min(free_from(here, self.now.duck));
        let mut next = if free < clear {
            // The wide crowd view lags behind her. When a column is within
            // a stride, retract sooner so she cannot slip behind it mid-punch.
            let close = 1.0 - smoothstep(0.5, 1.5, free);
            let retreat = (clear - free) * self.crowd * close / RETREAT_TIME;
            approach(clear, free, hurry.max(retreat) * dt)
        } else {
            damp(clear, free, 3.0, dt).min(distance)
        };
        // Along a leap, or running among several, there is time to come closer without a rush.
        let way = match landing {
            Some(at) => Some(flat(at - cue.feet)),
            None if self.crowd > 0.0 => Some(flat(cue.velocity) * FLIGHT),
            None => None,
        };
        // What is `soon` seconds ahead leaves that long to come closer. At full speed the wide shot of
        // a group darted in at every column long before it was in the way.
        let mut expect = |free: f32, soon: f32| {
            if free < clear {
                let pace = way.map_or(hurry, |_| {
                    hurry.min((clear - free) / soon).min(PREVIEW_SPEED)
                });
                next = next.min(approach(clear, free, pace * dt));
            }
        };
        expect(free_from(ahead, duck), orbit_lead);
        if turning {
            expect(free_at(here, yaw + swept * 0.5, duck), orbit_lead * 0.5);
            expect(free_at(here, yaw + swept, duck), orbit_lead);
        }
        for k in [0.4, 0.7, 1.0] {
            let there = here + way.unwrap_or_default() * k;
            if way.is_some() && physics.clear(here, there, group::OPAQUE) {
                let turned = yaw + self.spin * FLIGHT * k;
                let free = free_from(there, self.now.duck);
                expect(free.min(free_at(there, turned, self.now.duck)), FLIGHT * k);
            }
        }
        self.now.clear = next;
    }

    fn tremble(&mut self, dt: f32) {
        self.trauma = (self.trauma - 1.5 * dt).max(0.0);
        self.rumble_time -= dt;
        if self.rumble_time <= 0.0 {
            self.rumble = damp(self.rumble, 0.0, 5.0, dt);
        }
        let power = (self.trauma * self.trauma + 0.42 * self.rumble).min(1.2) * self.shake_scale;
        let t = self.clock;
        let noise = Vec3::new(
            (t * 47.0).sin() + 0.6 * (t * 83.0 + 1.0).sin(),
            (t * 53.0 + 2.0).sin() + 0.6 * (t * 71.0).sin(),
            (t * 41.0 + 4.0).sin(),
        );
        self.now.shake = noise * power * 0.016;
    }

    /// Final camera for a rendered frame, `alpha` of the way between the last two steps.
    pub fn view(&self, physics: &Physics, alpha: f32) -> CameraView {
        let play = self.play_view(physics, alpha);
        let mut view = match self.mode {
            Mode::Title => self.title_view(alpha),
            Mode::Flight(t) => {
                let k = ((t + (alpha - 1.0) * crate::STEP) / FLIGHT_TIME).clamp(0.0, 1.0);
                blend(self.title_view(alpha), play, ease(k), 0.35)
            }
            Mode::Play => play,
        };
        if let Some((shot, t)) = &self.shot {
            let t = t + (alpha - 1.0) * crate::STEP;
            let into = if shot.blend_in > 0.0 {
                t / shot.blend_in
            } else {
                1.0
            };
            let left = shot.blend_in + shot.hold + shot.blend_out - t;
            let out = if shot.blend_out > 0.0 {
                left / shot.blend_out
            } else {
                1.0
            };
            let weight = ease(into.min(out).clamp(0.0, 1.0));
            let forward = (shot.target - shot.eye).normalize_or(Vec3::NEG_Z);
            let staged = CameraView {
                position: shot.eye,
                rotation: orientation(yaw_of(forward), forward.y.asin()),
                fov_y: shot.fov_y,
                focus: Some(Focus {
                    distance: shot.eye.distance(shot.target),
                    blur: 1.0,
                }),
            };
            view = blend(view, staged, weight, 0.0);
        }
        view
    }

    fn play_view(&self, physics: &Physics, alpha: f32) -> CameraView {
        let mix = |a: f32, b: f32| a + (b - a) * alpha;
        let (prev, now) = (&self.prev, &self.now);
        let (yaw, pitch) = self.angles(alpha);
        let pivot = prev.pivot.lerp(now.pivot, alpha);
        let shoulder = mix(prev.side(), now.side());
        let distance = mix(prev.distance, now.distance);
        // The look angles may be newer than the last step: check again so a fast flick never
        // shows the inside of a wall. Thin things may cross the picture while the arm shortens.
        let arm = pitch + mix(prev.duck, now.duck);
        let free = free_distance(physics, pivot, yaw, arm, shoulder, distance);
        let start = shoulder_point(physics, pivot, yaw, shoulder);
        let wanted = mix(prev.clear, now.clear);
        let eye = start - look_dir(yaw, arm) * wanted;
        let back = if wanted <= free || only_grazed(physics, start, eye) {
            wanted
        } else {
            free
        };
        let shake = prev.shake.lerp(now.shake, alpha);
        let rotation = orientation(yaw, pitch)
            * Quat::from_euler(
                EulerRot::YXZ,
                shake.x,
                shake.y,
                mix(prev.roll, now.roll) + shake.z,
            );
        CameraView {
            position: start - look_dir(yaw, arm) * back,
            rotation,
            fov_y: mix(prev.fov, now.fov),
            focus: None,
        }
    }

    /// Slow drift around the pod. Silver rests on the right of the picture, the doorway and its
    /// light fall behind her and the left side stays quiet for the logo.
    fn title_view(&self, alpha: f32) -> CameraView {
        let t = self.title_time + (alpha - 1.0) * crate::STEP;
        let layout = slm_level::layout();
        let angle = 0.62 + 0.3 * (t * 0.085).sin();
        let radius = 3.35 + 0.18 * (t * 0.061 + 1.0).sin();
        let subject = layout.pod + Vec3::Y * 0.75;
        let eye = subject
            + Vec3::new(
                angle.sin() * radius,
                0.75 + 0.12 * (t * 0.11).sin(),
                angle.cos() * radius,
            );
        let to = subject - eye;
        // Turning left pushes the subject to the right third.
        let yaw = yaw_of(to) + 0.3;
        let pitch = (to.y / flat(to).length()).atan() + 0.06;
        CameraView {
            position: eye,
            rotation: orientation(yaw + self.flight_look.x, pitch + self.flight_look.y),
            fov_y: 0.82,
            focus: Some(Focus {
                distance: to.length(),
                blur: 1.0,
            }),
        }
    }
}

impl Framing {
    fn towards(&self, other: &Self, k: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Self {
            distance: mix(self.distance, other.distance),
            height: mix(self.height, other.height),
            shoulder: mix(self.shoulder, other.shoulder),
            fov: mix(self.fov, other.fov),
            roll: mix(self.roll, other.roll),
        }
    }
}

/// The more room they take, the further back.
fn group_framing(group: &Group) -> Framing {
    Framing {
        distance: (4.7 + 0.22 * (group.radius - 2.0)).clamp(4.7, 5.8),
        // Over the shoulders of whoever stands between her and the camera.
        height: GROUP_HEIGHT + 0.06 * (group.count as f32 - 3.0).clamp(0.0, 4.0),
        shoulder: GROUP_SHOULDER,
        fov: BASE_FOV + 0.04 + 0.04 * smoothstep(3.0, 7.0, group.radius),
        roll: 0.0,
    }
}

fn framing(cue: &CameraCue) -> Framing {
    let f = |distance, height, shoulder, fov, roll| Framing {
        distance,
        height,
        shoulder,
        fov,
        roll,
    };
    let speed = flat(cue.velocity).length();
    match cue.pace {
        Pace::Calm => f(3.3 + 0.04 * speed, 1.46, 0.42, BASE_FOV, 0.0),
        Pace::Sprint => {
            let rush = smoothstep(metrics::RUN_SPEED, 9.5, speed);
            f(
                3.7 + 0.25 * rush,
                1.4,
                0.3,
                BASE_FOV + 0.04 + 0.12 * rush,
                0.0,
            )
        }
        Pace::Low => f(2.8, 1.0, 0.5, BASE_FOV - 0.04, 0.0),
        Pace::Slide => f(3.5, 0.85, 0.25, BASE_FOV + 0.17, 0.0),
        Pace::Air => f(
            3.8 + 0.04 * speed,
            1.45,
            0.3,
            BASE_FOV + 0.012 * speed.min(12.0),
            0.0,
        ),
        // Lean away from the wall and look from its open side.
        Pace::Wall(Side::Right) => f(4.0, 1.4, -0.75, BASE_FOV + 0.16, 0.075),
        Pace::Wall(Side::Left) => f(4.0, 1.4, 0.75, BASE_FOV + 0.16, -0.075),
        Pace::Ledge => f(3.6, 1.7, 0.35, BASE_FOV, 0.0),
        Pace::Swing => f(5.6, 1.6, 0.0, BASE_FOV + 0.17, 0.0),
        Pace::Zip => f(4.6, 1.2, 0.2, BASE_FOV + 0.26, 0.0),
        Pace::Swim => f(3.7, 1.75, 0.3, BASE_FOV, 0.0),
        Pace::Dive => f(3.4, 1.1, 0.2, BASE_FOV + 0.08, 0.0),
    }
}

/// Highest orbit point over the feet that fits under the ceiling, now and in the next moments.
fn headroom(physics: &Physics, feet: Vec3, velocity: Vec3) -> (f32, f32) {
    const KNEES: f32 = 0.45;
    const OPEN: f32 = 2.2;
    let ball = Ball::new(PROBE_RADIUS);
    let from = feet + Vec3::Y * KNEES;
    let over = |point: Vec3| {
        let hit = physics.sweep(&ball, point, Vec3::Y, OPEN, 0.02, group::OPAQUE);
        // Nothing she fits under is this low: she is climbing over it and brushes it.
        hit.map(|h| h.distance)
            .filter(|d| *d > 0.12)
            .map_or(OPEN, |d| d - CEILING_GAP)
            + KNEES
    };
    let now = over(from);
    let soon = [0.12, 0.24, 0.36]
        .into_iter()
        .map(|t| from + flat(velocity) * t)
        .take_while(|p| physics.clear(from, *p, group::OPAQUE))
        .map(over)
        .fold(now, f32::min);
    (now, soon)
}

/// How far back the camera can go from the shoulder point before touching something.
fn free_distance(
    physics: &Physics,
    pivot: Vec3,
    yaw: f32,
    arm: f32,
    shoulder: f32,
    distance: f32,
) -> f32 {
    let start = shoulder_point(physics, pivot, yaw, shoulder);
    let sweep = |radius| {
        physics
            .sweep(
                &Ball::new(radius),
                start,
                -look_dir(yaw, arm),
                distance,
                0.02,
                group::OPAQUE,
            )
            .map_or(distance, |hit| hit.distance)
    };
    // Grazing a wall it already touches is a blind spot of the shape cast; a slimmer ball starts
    // clear of it.
    sweep(PROBE_RADIUS).min(sweep(PROBE_RADIUS * 0.6))
}

/// True if whatever stands between `start` and `eye` is a column, a beam or a corner: the eye is in
/// the open and moving a little to some side restores the view.
fn only_grazed(physics: &Physics, start: Vec3, eye: Vec3) -> bool {
    const ASIDE: f32 = 0.65;
    if physics.overlaps(&Ball::new(PROBE_RADIUS), eye, group::OPAQUE) {
        return false;
    }
    let side = flat(eye - start).normalize_or_zero().cross(Vec3::Y);
    [side, -side, Vec3::Y, Vec3::NEG_Y].into_iter().any(|dir| {
        let shift = dir * ASIDE;
        physics.clear(start, start + shift, group::OPAQUE)
            && physics.clear(start + shift, eye + shift, group::OPAQUE)
    })
}

/// Orbit point moved to the side, pulled in when a wall is in the way.
fn shoulder_point(physics: &Physics, pivot: Vec3, yaw: f32, shoulder: f32) -> Vec3 {
    if shoulder.abs() < 1e-3 {
        return pivot;
    }
    let side = yaw_forward(yaw - std::f32::consts::FRAC_PI_2) * shoulder.signum();
    let ball = Ball::new(PROBE_RADIUS);
    let free = physics
        .sweep(&ball, pivot, side, shoulder.abs(), 0.02, group::OPAQUE)
        .map_or(shoulder.abs(), |hit| hit.distance);
    pivot + side * free
}

fn orientation(yaw: f32, pitch: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0)
}

fn ease(k: f32) -> f32 {
    // Quintic: starts and lands without a perceptible kick.
    k * k * k * (k * (k * 6.0 - 15.0) + 10.0)
}

fn blend(a: CameraView, b: CameraView, k: f32, arc: f32) -> CameraView {
    let position =
        a.position.lerp(b.position, k) + Vec3::Y * arc * (k * std::f32::consts::PI).sin();
    CameraView {
        position,
        rotation: a.rotation.slerp(b.rotation, k),
        fov_y: a.fov_y + (b.fov_y - a.fov_y) * k,
        focus: match (a.focus, b.focus) {
            (Some(x), Some(y)) => Some(Focus {
                distance: x.distance + (y.distance - x.distance) * k,
                blur: x.blur + (y.blur - x.blur) * k,
            }),
            // The lens opens or closes while the subject stays sharp, so nothing pops.
            (Some(x), None) => (k < 1.0).then_some(Focus {
                blur: x.blur * (1.0 - k),
                ..x
            }),
            (None, Some(y)) => (k > 0.0).then_some(Focus {
                blur: y.blur * k,
                ..y
            }),
            (None, None) => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(feet: Vec3) -> CameraCue {
        CameraCue {
            feet,
            velocity: Vec3::ZERO,
            facing: 0.0,
            pace: Pace::Calm,
            align: None,
        }
    }

    #[test]
    fn never_inside_the_walls() {
        let physics = Physics::new();
        let mut camera = Camera::title(0.0, Vec3::ZERO);
        camera.cut_to_play();
        // Back against the west wall of the corridor, spinning fast.
        let feet = Vec3::new(-2.2, 0.0, 88.0);
        camera.snap(&physics, feet, Some(0.0));
        for i in 0..600 {
            camera.look(0.11, 0.02 * (i as f32 * 0.05).sin());
            camera.step(
                &cue(feet),
                CameraAsk::default(),
                InputDevice::default(),
                &physics,
                crate::STEP,
            );
            let eye = camera.view(&physics, 0.5).position;
            assert!(
                !physics.overlaps(&Ball::new(0.08), eye, group::OPAQUE),
                "camera in a wall at {eye}"
            );
            assert!(eye.x > -2.55 && eye.x < 2.55, "{eye}");
        }
    }

    /// Someone about to strike far to the left of the picture.
    fn crowd(feet: Vec3) -> CameraAsk {
        CameraAsk {
            fighting: true,
            group: Some(Group {
                center: feet + Vec3::new(-2.0, 0.0, -1.0),
                radius: 6.0,
                count: 4,
                threat: Some(feet + Vec3::new(-6.0, 1.0, -0.5)),
                veil: None,
            }),
            ..CameraAsk::default()
        }
    }

    #[test]
    fn holding_the_stick_changes_target_once_and_keeps_the_wide_view() {
        let physics = Physics::new();
        let feet = slm_level::layout().arena_center;
        let mut camera = Camera::title(0.0, feet);
        camera.cut_to_play();
        let ask = CameraAsk {
            lock_on: Some(feet + Vec3::new(0.0, 1.0, -2.5)),
            ..crowd(feet)
        };
        let step = |camera: &mut Camera, x| {
            camera.look(x, 0.0);
            camera.step(
                &cue(feet),
                ask,
                InputDevice::default(),
                &physics,
                crate::STEP,
            );
            camera.take_flick()
        };
        step(&mut camera, 0.0);
        let changes: f32 = (0..240).map(|_| step(&mut camera, 3.4 * crate::STEP)).sum();
        assert_eq!(changes, 1.0);
        assert!(camera.now.distance > 5.3 && camera.direction().pitch < -0.34);
        for _ in 0..15 {
            assert_eq!(step(&mut camera, 0.0), 0.0);
        }
        assert_eq!(step(&mut camera, 0.3), 1.0);
        assert_eq!(step(&mut camera, -0.3), -1.0);
        camera.snap(&physics, feet, Some(0.0));
        camera.look(0.3, 0.0);
        assert_eq!(camera.take_flick(), 0.0);
    }

    #[test]
    fn a_group_turns_the_view_slowly_and_never_against_the_player() {
        let physics = Physics::new();
        let feet = slm_level::layout().arena_center;
        let mut camera = Camera::title(0.0, feet);
        camera.cut_to_play();
        camera.snap(&physics, feet, Some(0.0));
        let step = |camera: &mut Camera| {
            let before = camera.direction().yaw;
            let device = InputDevice::default();
            camera.step(&cue(feet), crowd(feet), device, &physics, crate::STEP);
            wrap_angle(camera.direction().yaw - before) / crate::STEP
        };
        // While she looks around, and for a moment after, it is her camera.
        for i in 0..240 {
            if i < 150 {
                camera.look(0.0, 0.002);
            }
            assert_eq!(step(&mut camera), 0.0);
        }
        let mut turned = 0.0;
        for _ in 0..360 {
            let speed = step(&mut camera);
            assert!((-1e-3..=GROUP_TURN + 1e-3).contains(&speed), "{speed}");
            turned += speed * crate::STEP;
        }
        assert!(turned > 0.3, "{turned}");
        // It stops as soon as he is in the picture instead of putting him in the middle.
        let to = crowd(feet).group.unwrap().threat.unwrap() - camera.direction().eye;
        let off = wrap_angle(yaw_of(flat(to)) - camera.direction().yaw).abs();
        assert!((0.3..0.62).contains(&off), "{off}");
    }

    #[test]
    fn a_leap_does_not_lift_the_picture() {
        let physics = Physics::new();
        let feet = slm_level::layout().arena_center;
        let mut camera = Camera::title(0.0, feet);
        camera.cut_to_play();
        camera.snap(&physics, feet, Some(0.0));
        let device = InputDevice::default();
        for _ in 0..240 {
            camera.step(&cue(feet), crowd(feet), device, &physics, crate::STEP);
        }
        let rest = camera.now.pivot.y;
        let mut most: f32 = 0.0;
        for i in 0..56 {
            let t = i as f32 * crate::STEP;
            let up = Vec3::Y * (5.06 * t - 11.0 * t * t).max(0.0);
            let landing = Some(feet);
            let ask = CameraAsk {
                landing,
                ..crowd(feet)
            };
            camera.step(&cue(feet + up), ask, device, &physics, crate::STEP);
            most = most.max((camera.now.pivot.y - rest).abs());
        }
        assert!(most < 0.25, "{most}");
    }

    #[test]
    fn look_is_applied_without_a_step() {
        let physics = Physics::new();
        let mut camera = Camera::title(0.0, Vec3::ZERO);
        camera.cut_to_play();
        let before = camera.view(&physics, 1.0).rotation;
        camera.look(0.2, 0.0);
        let after = camera.view(&physics, 1.0).rotation;
        assert!((before.angle_between(after) - 0.2).abs() < 0.01);
        // Positive x turns right.
        assert!((after * Vec3::NEG_Z).x > (before * Vec3::NEG_Z).x);
    }

    /// Spinning the view several times during the flight neither snaps nor feels dampened.
    #[test]
    fn look_is_direct_during_the_flight() {
        let physics = Physics::new();
        let feet = slm_level::layout().player_start;
        let mut camera = Camera::title(0.0, feet);
        camera.begin();
        let mut last = camera.view(&physics, 1.0).rotation;
        let mut turned = 0.0;
        for i in 0..300 {
            camera.look(0.05, 0.0);
            camera.step(
                &cue(feet),
                CameraAsk::default(),
                InputDevice::default(),
                &physics,
                crate::STEP,
            );
            let now = camera.view(&physics, 1.0).rotation;
            let step = now.angle_between(last);
            assert!((0.02..0.08).contains(&step), "{step} at step {i}");
            turned += step;
            last = now;
        }
        assert!(turned > 12.0, "{turned}");
    }

    /// Silver sleeps on the right of the picture, in plain sight, for as long as the title stays.
    #[test]
    fn title_leaves_room_for_the_logo() {
        let physics = Physics::new();
        let feet = slm_level::layout().player_start;
        let head = slm_level::layout().pod + Vec3::new(0.0, 0.45, 0.6);
        let mut camera = Camera::title(0.0, feet);
        for i in 0..120 * 180 {
            camera.step(
                &cue(feet),
                CameraAsk::default(),
                InputDevice::default(),
                &physics,
                crate::STEP,
            );
            if i % 60 != 0 {
                continue;
            }
            let view = camera.view(&physics, 1.0);
            let local = view.rotation.inverse() * (head - view.position);
            let half = (view.fov_y * 0.5).tan() * 16.0 / 9.0;
            let x = local.x / -local.z / half;
            assert!(
                local.z < 0.0 && (0.12..0.75).contains(&x),
                "horizontal position {x}"
            );
            assert!(
                physics.clear(view.position, head, group::OPAQUE),
                "hidden from {}",
                view.position
            );
        }
    }

    #[test]
    fn flight_has_no_cuts() {
        let physics = Physics::new();
        let feet = slm_level::layout().player_start;
        let mut camera = Camera::title(0.0, feet);
        let mut last = camera.view(&physics, 1.0);
        for i in 0..720 {
            if i == 120 {
                camera.begin();
            }
            camera.step(
                &cue(feet),
                CameraAsk::default(),
                InputDevice::default(),
                &physics,
                crate::STEP,
            );
            let view = camera.view(&physics, 1.0);
            assert!(
                view.position.distance(last.position) < 0.06,
                "jump at step {i}"
            );
            assert!(
                view.rotation.angle_between(last.rotation) < 0.03,
                "snap at step {i}"
            );
            last = view;
        }
        assert!(matches!(camera.mode, Mode::Play));
    }
}
