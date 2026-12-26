//! What every enemy shares: moving, being hit, thrown, staggered and dying.

use glam::{Quat, Vec3};
use rapier3d::math::Pose;
use rapier3d::prelude::{ColliderBuilder, ColliderHandle};
use slm_core::events::{GameEvent, Impact, SurfaceKind, Thing};
use slm_core::math::{Rng, approach, damp_vec3, flat, wrap_angle, yaw_forward, yaw_of};
use slm_core::view::{ActorId, ActorKind, ActorView, BodyState, Fx, Loadout, Motion};
use slm_level::{Patrol, metrics, terrain};

use super::drone::Drone;
use super::melee::Guardian;
use super::trooper::Trooper;
use super::warden::Warden;
use super::{Encounter, Scene};
use crate::combat::shots::Body;
use crate::combat::tuning::{self as t, Swing};
use crate::grapple::HookAction;
use crate::motor::{self, Stance};
use crate::physics::{ColliderInfo, ColliderKind, Physics, group};

/// Seconds a statue needs to come to life.
pub const RISE_TIME: f32 = 1.7;
/// Pause in which the Warden changes phase.
const GATHER_TIME: f32 = 1.2;
/// Flight of a light enemy on the beam.
const HAUL_TIME: f32 = 0.28;

/// What an enemy is doing. Brains only run in [`Act::Free`], [`Act::Swing`] and [`Act::Aim`].
#[derive(Clone, Copy, Debug)]
pub enum Act {
    /// Statue.
    Dormant,
    /// Statue coming to life.
    Rising,
    /// Moving as its brain wants.
    Free,
    /// Melee attack; the time of the act runs from the wind-up.
    Swing(Swing),
    /// Weapon up, then a burst.
    Aim {
        fired: u8,
    },
    /// Interrupted for a moment.
    Reel {
        seconds: f32,
    },
    /// Guard broken: open to a takedown.
    Open,
    /// Thrown in the air.
    Juggled,
    /// Knocked down, then getting up.
    Floored,
    /// Flying to Silver on the energy beam.
    Hauled {
        from: Vec3,
        to: Vec3,
    },
    /// Held by a takedown until the blade goes in.
    Seized,
    /// The Warden between two phases. Nothing hurts it.
    Gather,
    Dead,
}

/// Where a wound came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Blade,
    Launcher,
    Plunge,
    Takedown,
    Bullet,
    /// Its own bullet, sent back.
    Reflected,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lift {
    None,
    /// Thrown up at this speed.
    Up(f32),
    /// Kept in the air if it already was.
    Hold(f32),
    /// Smashed down if it was in the air.
    Slam,
}

#[derive(Clone, Copy, Debug)]
pub struct Wound {
    pub source: Source,
    pub damage: f32,
    pub stagger: f32,
    /// Horizontal direction it is pushed to.
    pub dir: Vec3,
    pub push: f32,
    pub lift: Lift,
    pub point: Vec3,
}

/// What a wound did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Nothing there to hurt.
    None,
    /// Stopped by a shield.
    Blocked,
    /// Mostly caught by a raised guard.
    Guarded,
    Hurt,
    /// The guard broke with this hit.
    Broken,
    Killed,
}

/// Where it stands and walks when nothing happens.
#[derive(Clone, Debug)]
pub struct Home {
    pub route: Vec<Vec3>,
    pub yaw: f32,
}

impl Home {
    pub fn still(at: Vec3, yaw: f32) -> Self {
        Self {
            route: vec![at],
            yaw,
        }
    }

    pub fn then(mut self, next: Vec3) -> Self {
        self.route.push(next);
        self
    }

    pub fn patrol(patrol: &Patrol) -> Self {
        Self {
            route: patrol.points.clone(),
            yaw: patrol.yaw,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Brain {
    Guardian(Guardian),
    Warden(Warden),
    Trooper(Trooper),
    Drone(Drone),
}

pub struct Enemy {
    pub id: ActorId,
    pub kind: ActorKind,
    pub encounter: Encounter,
    /// Feet; the centre of the hull for drones.
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub act: Act,
    /// Seconds in the current act.
    pub time: f32,
    /// Hit points left.
    pub health: f32,
    /// 0..1, how close the guard is to breaking.
    pub stagger: f32,
    /// 0..1 while it only suspects something.
    pub awareness: f32,
    /// It knows where Silver is and fights.
    pub alert: bool,
    /// Phase of a boss, from 1; 0 for everybody else.
    pub phase: u8,
    /// The Warden still carries its shield.
    pub shield: bool,
    /// Pulls of the beam its shield still withstands.
    grip: u8,
    /// Where the weapon points while aiming.
    pub aim: Option<Vec3>,
    /// Crouched behind cover.
    pub low: bool,
    /// Looking around for whatever made it suspicious.
    pub searching: bool,
    /// Something else has its attention: deaf, and blind beyond a few steps. Set by the story.
    pub distracted: bool,

    pub(super) home: Home,
    /// Last place where it saw or heard Silver.
    pub(super) clue: Vec3,
    /// Seconds since the last clue.
    pub(super) clue_age: f32,
    /// Counts down to warning the others.
    pub(super) call: Option<f32>,
    pub(super) rng: Rng,
    grounded: bool,
    /// Seconds since the last wound.
    unhurt: f32,
    flash: f32,
    recoil: f32,
    turn_rate: f32,
    juggled_for: f32,
    /// Direction that got around the last obstacle.
    detour: f32,
    brain: Brain,
    collider: ColliderHandle,
}

impl Enemy {
    pub(super) fn new(
        id: ActorId,
        kind: ActorKind,
        encounter: Encounter,
        home: Home,
        physics: &mut Physics,
    ) -> Self {
        let brain = match kind {
            ActorKind::Guardian => Brain::Guardian(Guardian::default()),
            ActorKind::Warden => Brain::Warden(Warden::default()),
            ActorKind::Drone => Brain::Drone(Drone::default()),
            _ => Brain::Trooper(Trooper::default()),
        };
        let stance = stance_of(kind);
        let shape = ColliderBuilder::new(slm_shape(stance))
            .position(Pose::from_translation(home.route[0] + stance.center()));
        let info = ColliderInfo {
            kind: ColliderKind::Entity,
            surface: SurfaceKind::Metal,
            runnable: false,
        };
        let collider = physics.add(shape, group::BODY, info);
        let mut enemy = Self {
            id,
            kind,
            encounter,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            yaw: 0.0,
            act: Act::Free,
            time: 0.0,
            health: 0.0,
            stagger: 0.0,
            awareness: 0.0,
            alert: false,
            phase: u8::from(kind == ActorKind::Warden),
            shield: kind == ActorKind::Warden,
            grip: t::WARDEN_GRIP,
            aim: None,
            low: false,
            searching: false,
            distracted: false,
            home,
            clue: Vec3::ZERO,
            clue_age: f32::MAX,
            call: None,
            rng: Rng::new(0x5117E2 + id as u64),
            grounded: true,
            unhurt: f32::MAX,
            flash: 0.0,
            recoil: 10.0,
            turn_rate: 0.0,
            juggled_for: 0.0,
            detour: 0.0,
            brain,
            collider,
        };
        enemy.health = enemy.max_health();
        enemy.go_home(physics);
        enemy
    }

    /// Back to the start of its route, healthy and unsuspecting. A phase, once reached, is kept.
    pub(super) fn go_home(&mut self, physics: &mut Physics) {
        self.pos = self.home.route[0];
        self.yaw = self.home.yaw;
        self.vel = Vec3::ZERO;
        self.stagger = 0.0;
        self.awareness = 0.0;
        self.clue_age = f32::MAX;
        self.call = None;
        self.aim = None;
        self.low = false;
        self.searching = false;
        self.flash = 0.0;
        self.grounded = true;
        self.health = self.max_health();
        let was_awake = !matches!(self.act, Act::Dormant) && self.alert;
        self.brain = match self.brain {
            Brain::Guardian(_) => Brain::Guardian(Guardian::default()),
            Brain::Trooper(_) => Brain::Trooper(Trooper::default()),
            Brain::Drone(_) => {
                // They do not fly in a second time.
                if was_awake {
                    self.pos = self.home.route[1];
                }
                Brain::Drone(Drone::default())
            }
            Brain::Warden(_) => {
                self.health *= match self.phase {
                    2 => t::WARDEN_PHASES[0],
                    3 => t::WARDEN_PHASES[1],
                    _ => 1.0,
                };
                Brain::Warden(Warden::default())
            }
        };
        // Whoever was already fighting keeps fighting: she knows them, and nobody waits twice.
        let statue = matches!(self.kind, ActorKind::Guardian | ActorKind::Warden);
        self.alert = (statue && was_awake) || self.kind == ActorKind::Drone;
        self.enter(if statue && !was_awake {
            Act::Dormant
        } else {
            Act::Free
        });
        self.sync(physics);
    }

    /// Gives it a new place to guard.
    pub fn post(&mut self, at: Vec3, yaw: f32) {
        self.home = Home::still(at, yaw);
        self.pos = at;
        self.yaw = yaw;
    }

    pub(super) fn leave(self, physics: &mut Physics) {
        physics.set_enabled(self.collider, false);
    }

    pub(super) fn enter(&mut self, act: Act) {
        self.act = act;
        self.time = 0.0;
    }

    pub(super) fn wake(&mut self, events: &mut Vec<GameEvent>) {
        if let Act::Dormant = self.act {
            self.enter(Act::Rising);
            events.push(GameEvent::Prop {
                pos: self.pos,
                sound: slm_core::events::PropSound::StatueAwaken,
            });
            self.alert = true;
        } else if self.alive() && !self.alert {
            self.alarm(events);
        }
    }

    /// From now on it fights.
    pub(super) fn alarm(&mut self, events: &mut Vec<GameEvent>) {
        if self.alert || !self.alive() {
            return;
        }
        self.alert = true;
        self.awareness = 1.0;
        self.searching = false;
        self.call = Some(t::CALL_DELAY);
        events.push(GameEvent::EnemyAlert {
            pos: self.pos + Vec3::Y * self.stance().height,
        });
    }

    // --- Questions ----------------------------------------------------------------------------

    pub fn alive(&self) -> bool {
        !matches!(self.act, Act::Dead)
    }

    /// Takes part in a fight right now.
    pub fn hostile(&self) -> bool {
        self.alert && self.alive() && !matches!(self.act, Act::Dormant)
    }

    /// Does not expect an attack: a takedown is possible from any side but the front.
    pub fn unaware(&self) -> bool {
        self.kind == ActorKind::Trooper && self.alive() && !self.alert
    }

    /// Guard broken: helpless until it recovers.
    pub fn is_open(&self) -> bool {
        matches!(self.act, Act::Open)
    }

    pub fn is_attacking(&self) -> bool {
        matches!(self.act, Act::Swing(_) | Act::Aim { .. })
    }

    /// Off the ground and helpless.
    pub fn is_juggled(&self) -> bool {
        matches!(self.act, Act::Juggled)
    }

    /// Seconds until its current attack connects.
    pub fn contact_in(&self) -> Option<f32> {
        match (&self.act, &self.brain) {
            (Act::Swing(swing), _) => Some(swing.contact - self.time).filter(|s| *s > 0.0),
            (Act::Aim { .. }, Brain::Trooper(b)) => b.contact_in(self.time),
            (Act::Aim { .. }, Brain::Drone(b)) => b.contact_in(self.time),
            _ => None,
        }
    }

    pub fn max_health(&self) -> f32 {
        match self.kind {
            ActorKind::Guardian => t::GUARDIAN_HEALTH,
            ActorKind::Warden => t::WARDEN_HEALTH,
            ActorKind::Drone => t::DRONE_HEALTH,
            _ => t::TROOPER_HEALTH,
        }
    }

    pub fn stance(&self) -> Stance {
        stance_of(self.kind)
    }

    pub fn facing(&self) -> Vec3 {
        yaw_forward(self.yaw)
    }

    /// Where blades and beams aim.
    pub fn center(&self) -> Vec3 {
        self.pos + Vec3::Y * self.stance().height * self.middle()
    }

    fn middle(&self) -> f32 {
        if self.kind == ActorKind::Drone {
            0.0
        } else if self.low {
            0.35
        } else {
            0.58
        }
    }

    pub fn eyes(&self) -> Vec3 {
        let height = self.stance().height;
        let up = match self.kind {
            ActorKind::Drone => 0.0,
            _ if self.low => height * 0.55,
            _ => height * 0.92,
        };
        self.pos + Vec3::Y * up
    }

    /// The spot where bullets hurt most, if it shows: the core of the Warden, the eye of a drone,
    /// the head of a man.
    pub fn weak_point(&self) -> Option<Vec3> {
        match self.kind {
            ActorKind::Warden if !self.shield => {
                Some(self.pos + Vec3::Y * 2.45 + self.facing() * 0.42)
            }
            ActorKind::Drone => Some(self.pos),
            ActorKind::Trooper => Some(self.eyes()),
            _ => None,
        }
    }

    pub fn hull(&self) -> Body {
        let Stance { height, radius, .. } = self.stance();
        match self.kind {
            ActorKind::Drone => Body {
                feet: self.pos - Vec3::Y * radius,
                height: 2.0 * radius,
                radius,
            },
            _ => Body {
                feet: self.pos,
                height: if self.low { height * 0.65 } else { height },
                radius,
            },
        }
    }

    /// What the beam would do with it right now, and where it sticks.
    pub fn hook(&self) -> Option<(HookAction, Vec3)> {
        let action = match (self.kind, &self.act) {
            (_, Act::Dormant | Act::Rising | Act::Dead | Act::Seized | Act::Gather) => return None,
            (_, Act::Hauled { .. }) => return None,
            // Pulled off balance it holds on with both hands: one pull at a time.
            (ActorKind::Warden, Act::Reel { .. }) if self.shield => return None,
            (ActorKind::Warden, _) if self.shield => {
                return Some((HookAction::Yank, self.center() + self.facing() * 0.7));
            }
            (ActorKind::Warden | ActorKind::Guardian, _) => HookAction::ZipTo,
            _ => HookAction::Yank,
        };
        Some((action, self.center()))
    }

    pub(super) fn just_fell(&self) -> bool {
        matches!(self.act, Act::Dead) && self.time <= crate::STEP
    }

    pub(super) fn vanished(&self) -> bool {
        matches!(self.act, Act::Dead) && self.time > t::CORPSE_TIME + t::DISSOLVE_TIME
    }

    // --- Simulation ---------------------------------------------------------------------------

    pub(super) fn step(&mut self, scene: &mut Scene) {
        let dt = scene.dt;
        self.time += dt;
        self.unhurt += dt;
        self.recoil += dt;
        self.flash = approach(self.flash, 0.0, dt / 0.16);
        if self.unhurt > t::STAGGER_REST && !self.is_open() {
            self.stagger = approach(self.stagger, 0.0, t::STAGGER_RECOVERY * dt);
        }
        let yaw = self.yaw;
        match self.act {
            Act::Dormant => {}
            Act::Rising if self.time >= RISE_TIME => self.enter(Act::Free),
            Act::Gather if self.time >= GATHER_TIME => self.enter(Act::Free),
            Act::Rising | Act::Gather => self.settle(scene),
            Act::Free | Act::Swing(_) | Act::Aim { .. } => {
                self.sense(scene);
                self.think(scene);
            }
            Act::Reel { seconds } if self.time >= seconds => self.enter(Act::Free),
            Act::Reel { .. } => self.settle(scene),
            Act::Open => {
                self.settle(scene);
                if self.time >= self.open_time() {
                    self.stagger = 0.0;
                    self.enter(Act::Free);
                }
            }
            Act::Juggled => self.fall(scene),
            Act::Floored => {
                self.settle(scene);
                if self.time >= t::FLOORED_TIME {
                    self.enter(Act::Free);
                }
            }
            Act::Hauled { from, to } => {
                let k = (self.time / HAUL_TIME).min(1.0);
                let arc = Vec3::Y * 1.1 * (4.0 * k * (1.0 - k));
                self.vel = (to - from) / HAUL_TIME;
                self.pos = from.lerp(to, k) + arc;
                if k >= 1.0 {
                    self.vel = Vec3::ZERO;
                    self.pos =
                        motor::unstick(scene.physics, self.stance(), self.pos, group::WALKABLE);
                    // Arrives off balance: whatever she does next connects.
                    if self.kind == ActorKind::Trooper {
                        self.stagger = self.stagger.max(t::TROOPER_DRAGGED_STAGGER);
                        self.enter(Act::Reel {
                            seconds: t::TROOPER_DRAGGED,
                        });
                    } else {
                        self.stagger = 1.0;
                        self.enter(Act::Open);
                    }
                }
            }
            // The takedown decides; this is only a way out if she was interrupted.
            Act::Seized if self.time > t::TAKEDOWN_TIME * 1.5 => self.enter(Act::Free),
            Act::Seized => self.settle(scene),
            Act::Dead => self.drop_dead(scene),
        }
        self.turn_rate = wrap_angle(self.yaw - yaw) / dt;
    }

    fn think(&mut self, scene: &mut Scene) {
        let mut brain = self.brain;
        match &mut brain {
            Brain::Guardian(b) => b.step(self, scene),
            Brain::Warden(b) => b.step(self, scene),
            Brain::Trooper(b) => b.step(self, scene),
            Brain::Drone(b) => b.step(self, scene),
        }
        self.brain = brain;
    }

    fn open_time(&self) -> f32 {
        match self.kind {
            ActorKind::Guardian => t::GUARDIAN_STAGGER_TIME,
            ActorKind::Warden => t::WARDEN_STAGGER_TIME,
            ActorKind::Drone => t::DRONE_STUN_TIME,
            _ => t::TROOPER_STAGGER_TIME,
        }
    }

    /// Loses its momentum; hangs lower if it is a drone out of balance.
    fn settle(&mut self, scene: &mut Scene) {
        if self.kind == ActorKind::Drone {
            let floor = ground_under(scene.physics, self.pos).unwrap_or(self.pos.y - 1.2);
            let sink = Vec3::Y * (floor + 1.15 - self.pos.y) * 5.0;
            self.vel = damp_vec3(self.vel, sink, 6.0, scene.dt);
            self.pos += self.vel * scene.dt;
        } else {
            self.vel = damp_vec3(self.vel, Vec3::ZERO, 5.0, scene.dt);
            self.walk(scene);
        }
    }

    /// Walks with an acceleration that suits its weight, around obstacles and never into the void
    /// or the lake.
    pub(super) fn go(&mut self, scene: &Scene, goal: Vec3, speed: f32) {
        let to = flat(goal - self.pos);
        let distance = to.length();
        let dir = to.normalize_or_zero();
        let speed = speed.min(distance * 3.0);
        let dir = self.around(scene, dir, distance);
        self.steer(scene, dir * speed);
    }

    pub(super) fn steer(&mut self, scene: &Scene, target: Vec3) {
        let apart = self.apart(scene);
        let rate = if self.kind == ActorKind::Trooper {
            9.0
        } else {
            5.0
        };
        self.vel = damp_vec3(flat(self.vel), target + apart, rate, scene.dt);
        self.walk(scene);
    }

    /// Closest free direction to `dir`.
    fn around(&mut self, scene: &Scene, dir: Vec3, distance: f32) -> Vec3 {
        const LOOK: f32 = 1.7;
        if dir == Vec3::ZERO {
            return dir;
        }
        let stance = self.stance();
        let free = |angle: f32| {
            let dir = Quat::from_rotation_y(angle) * dir;
            let ahead = LOOK.min(distance);
            let shape = stance.capsule();
            let from = self.pos + stance.center();
            scene
                .physics
                .sweep(&shape, from, dir, ahead, motor::SKIN, group::WALKABLE)
                .is_none()
                && firm(scene.physics, stance, self.pos + dir * ahead.min(1.0))
        };
        // The side that worked a moment ago is tried first, or it would tremble at a corner.
        let side = if self.detour < 0.0 { -1.0 } else { 1.0 };
        for angle in [0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5, 2.1, -2.1] {
            if free(angle * side) {
                if angle != 0.0 {
                    self.detour = angle * side;
                }
                return Quat::from_rotation_y(angle * side) * dir;
            }
        }
        Vec3::ZERO
    }

    /// Push away from the others, so that a group never becomes one blob.
    fn apart(&self, scene: &Scene) -> Vec3 {
        let radius = self.stance().radius;
        scene
            .peers
            .iter()
            .filter(|(id, ..)| *id != self.id)
            .map(|(_, pos, other)| {
                let away = flat(self.pos - *pos);
                let gap = away.length() - radius - other;
                away.normalize_or(Vec3::X) * (0.9 - gap).clamp(0.0, 0.9) * 2.5
            })
            .sum()
    }

    fn walk(&mut self, scene: &Scene) {
        let stance = self.stance();
        let before = self.pos;
        let delta = flat(self.vel) * scene.dt;
        let out = motor::slide(
            scene.physics,
            stance,
            self.pos,
            delta,
            true,
            group::WALKABLE,
        );
        self.vel = flat(out.clip(self.vel));
        self.pos = out.feet;
        match motor::probe(scene.physics, stance, self.pos, 0.6, group::WALKABLE) {
            Some(ground) if firm(scene.physics, stance, self.pos) => {
                self.pos.y = ground.height;
                self.grounded = true;
            }
            _ => {
                // Never leaves solid ground on its own feet.
                self.pos = before;
                self.vel = Vec3::ZERO;
            }
        }
    }

    pub(super) fn face(&mut self, dir: Vec3, rate: f32, dt: f32) {
        if dir.length_squared() < 1e-4 {
            return;
        }
        let delta = wrap_angle(yaw_of(dir) - self.yaw);
        let step = delta * (1.0 - (-rate * dt).exp());
        self.yaw = wrap_angle(self.yaw + step.clamp(-5.5 * dt, 5.5 * dt));
    }

    fn fall(&mut self, scene: &mut Scene) {
        let dt = scene.dt;
        self.juggled_for += dt;
        // The longer it lasts, the heavier it gets.
        let tired = (self.juggled_for / t::JUGGLE_LIMIT).min(1.0);
        let gravity = t::JUGGLE_GRAVITY * (1.0 + 1.5 * tired * tired);
        self.vel.y -= gravity * dt;
        let brake = damp_vec3(flat(self.vel), Vec3::ZERO, 1.2, dt);
        self.vel = brake + Vec3::Y * self.vel.y;
        let speed = -self.vel.y;
        if self.fly(scene) {
            self.vel = Vec3::ZERO;
            self.crash(scene, speed, t::JUGGLED_NOISE);
            if self.kind == ActorKind::Drone {
                self.stagger = 1.0;
                self.enter(Act::Open);
            } else {
                self.enter(Act::Floored);
            }
        }
    }

    /// Free flight; true once it touches the ground.
    fn fly(&mut self, scene: &Scene) -> bool {
        let stance = self.stance();
        let delta = self.vel * scene.dt;
        let out = motor::slide(
            scene.physics,
            stance,
            self.pos,
            delta,
            false,
            group::WALKABLE,
        );
        self.pos = out.feet;
        self.vel = out.clip(self.vel);
        if self.vel.y > 0.5 {
            return false;
        }
        let floor = if self.kind == ActorKind::Drone {
            ground_under(scene.physics, self.pos)
                .map(|y| y + 0.25)
                .filter(|y| self.pos.y - y < stance.radius)
        } else {
            motor::probe(scene.physics, stance, self.pos, 0.05, group::WALKABLE).map(|g| g.height)
        };
        if let Some(floor) = floor {
            self.pos.y = floor;
            self.grounded = true;
        }
        floor.is_some()
    }

    /// Comes down at `speed` where it is.
    fn crash(&self, scene: &mut Scene, speed: f32, noise: f32) {
        let Some(thing) = Thing::body(self.kind) else {
            return;
        };
        let physics = scene.physics;
        let from = self.pos + Vec3::Y * 0.3;
        let floor = physics.ray(from, Vec3::NEG_Y, 1.5, group::WALKABLE);
        let hit = Impact {
            pos: self.pos,
            thing,
            surface: floor.map_or(SurfaceKind::Dirt, |f| physics.surface(f.collider, f.point)),
            speed: speed.max(0.0),
        };
        scene.events.push(GameEvent::Impact { hit, noise });
    }

    fn drop_dead(&mut self, scene: &mut Scene) {
        if self.grounded {
            return;
        }
        self.vel.y -= metrics::GRAVITY * scene.dt;
        if self.kind == ActorKind::Drone {
            self.yaw += 9.0 * scene.dt;
        }
        let (wreck, speed) = (self.pos, -self.vel.y);
        if self.fly(scene) {
            self.vel = Vec3::ZERO;
            // Bodies with limbs are heard as they are seen falling: see `slm_anim::Thud`.
            if self.kind == ActorKind::Drone {
                self.crash(scene, speed, 0.0);
                scene.events.push(GameEvent::Collapse {
                    pos: wreck,
                    size: 0.5,
                });
            }
        }
    }

    pub(super) fn sync(&mut self, physics: &mut Physics) {
        let solid = !matches!(
            self.act,
            Act::Juggled | Act::Dead | Act::Hauled { .. } | Act::Seized
        );
        physics.set_enabled(self.collider, solid);
        if solid {
            let stance = self.stance();
            physics.place(
                self.collider,
                Pose::from_translation(self.pos + stance.center()),
            );
        }
    }

    // --- Being hit ----------------------------------------------------------------------------

    /// Resistances by kind: `(damage, stagger)` factors.
    fn resistance(&self, wound: &Wound) -> (f32, f32) {
        let bullet = wound.source == Source::Bullet;
        let weak = self
            .weak_point()
            .is_some_and(|w| bullet && w.distance(wound.point) < 0.45);
        let bonus = if weak { t::WEAK_POINT_BONUS } else { 1.0 };
        let guard = if self.exposed() { 1.0 } else { t::GUARDED };
        match self.kind {
            ActorKind::Guardian if bullet => (t::GUARDIAN_BULLETS, t::GUARDIAN_POISE),
            ActorKind::Guardian => (guard, t::GUARDIAN_POISE),
            ActorKind::Warden if weak => (t::WARDEN_CORE_BONUS, 0.6),
            ActorKind::Warden if bullet => (t::WARDEN_BULLETS, t::WARDEN_POISE),
            ActorKind::Warden => (guard, t::WARDEN_POISE),
            _ => (bonus, 1.0),
        }
    }

    pub fn take(&mut self, wound: &Wound, events: &mut Vec<GameEvent>) -> Effect {
        if matches!(
            self.act,
            Act::Dead | Act::Dormant | Act::Rising | Act::Gather
        ) {
            return Effect::None;
        }
        if matches!(self.act, Act::Seized) && wound.source != Source::Takedown {
            return Effect::None;
        }
        self.unhurt = 0.0;
        if wound.source != Source::Takedown {
            self.alarm(events);
        }
        let front = flat(wound.dir).dot(self.facing()) < 0.25;
        if self.shield && front && !self.exposed() && wound.source != Source::Takedown {
            self.flash = 0.35;
            return Effect::Blocked;
        }
        let (toughness, poise) = self.resistance(wound);
        let open = self.is_open() || self.is_juggled();
        let bonus = if open { t::OPEN_BONUS } else { 1.0 };
        let damage = wound.damage
            * if wound.source == Source::Takedown {
                match self.kind {
                    ActorKind::Warden => t::WARDEN_TAKEDOWN,
                    _ => 1.0,
                }
            } else {
                toughness * bonus
            };
        let heavy = matches!(self.kind, ActorKind::Guardian | ActorKind::Warden);
        let blade = matches!(
            wound.source,
            Source::Blade | Source::Launcher | Source::Plunge
        );
        let guarded = heavy && blade && !self.exposed();
        self.flash = if guarded { 0.45 } else { 1.0 };
        self.health -= damage;
        if self.shield {
            // The first phase only ends when the shield comes off.
            self.health = self.health.max(t::WARDEN_HEALTH * t::WARDEN_PHASES[0]);
        }
        if self.health <= 0.0 {
            self.die(wound, events);
            return Effect::Killed;
        }
        if let Brain::Warden(_) = self.brain
            && self.change_phase(events)
        {
            return Effect::Hurt;
        }

        let was_open = self.is_open();
        if !was_open && !self.is_juggled() {
            self.stagger = (self.stagger + wound.stagger * poise).min(1.0);
        }
        match wound.lift {
            Lift::Up(speed) if self.is_loose() || self.stagger >= 1.0 && !self.is_boss() => {
                self.throw(Vec3::Y * speed);
                return Effect::Hurt;
            }
            Lift::Hold(speed) if self.is_juggled() => {
                self.vel = Vec3::Y * self.vel.y.max(speed);
                return Effect::Hurt;
            }
            Lift::Slam if self.is_juggled() => {
                self.vel = wound.dir * 2.0 - Vec3::Y * t::SLAM_SPEED;
                return Effect::Hurt;
            }
            _ => {}
        }
        if self.is_juggled() {
            return Effect::Hurt;
        }
        if self.stagger >= 1.0 && !was_open {
            self.break_guard(events);
            return Effect::Broken;
        }
        let push = wound.push * if heavy { 0.3 } else { 1.0 };
        self.vel += wound.dir * push;
        if !heavy && wound.source != Source::Bullet && !was_open {
            self.enter(Act::Reel { seconds: 0.38 });
        } else if heavy && wound.source == Source::Plunge && !was_open && !self.is_attacking() {
            self.enter(Act::Reel { seconds: 0.45 });
        }
        if guarded {
            Effect::Guarded
        } else {
            Effect::Hurt
        }
    }

    fn is_boss(&self) -> bool {
        self.kind == ActorKind::Warden
    }

    /// The launcher would throw it up right now. Stone only leaves the ground when its guard is
    /// down, the Warden never does.
    pub fn is_loose(&self) -> bool {
        match self.kind {
            ActorKind::Warden => false,
            ActorKind::Guardian => self.is_open() || self.recovering(),
            _ => self.alive(),
        }
    }

    /// Cannot defend itself: parried, off balance, or its own attack is spent.
    fn exposed(&self) -> bool {
        self.is_open()
            || self.is_juggled()
            || self.recovering()
            || matches!(self.act, Act::Reel { .. } | Act::Seized)
    }

    /// After its own attack, before the guard is up again.
    fn recovering(&self) -> bool {
        matches!(self.act, Act::Swing(s) if self.time > s.contact)
    }

    /// Off the ground.
    pub(super) fn throw(&mut self, velocity: Vec3) {
        if !self.is_juggled() {
            self.juggled_for = 0.0;
        }
        self.vel = velocity;
        self.grounded = false;
        self.aim = None;
        self.low = false;
        self.enter(Act::Juggled);
    }

    fn break_guard(&mut self, events: &mut Vec<GameEvent>) {
        self.stagger = 1.0;
        self.aim = None;
        self.low = false;
        self.enter(Act::Open);
        events.push(GameEvent::EnemyStagger { pos: self.center() });
    }

    /// Silver caught its blow late. It keeps its feet, but that costs strength too.
    pub fn blocked(&mut self, events: &mut Vec<GameEvent>) {
        if !self.alive() || self.is_open() {
            return;
        }
        self.unhurt = 0.0;
        self.stagger = (self.stagger + self.parry_share() * t::BLOCK_STAGGER).min(1.0);
        if self.stagger >= 1.0 {
            self.break_guard(events);
        }
    }

    /// Stagger of a perfect parry.
    fn parry_share(&self) -> f32 {
        match self.kind {
            ActorKind::Guardian => t::GUARDIAN_PARRIED,
            ActorKind::Warden => t::WARDEN_PARRIED,
            _ => 1.0,
        }
    }

    /// Silver threw its blow aside. Returns true when that broke the guard.
    pub fn parried(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if !self.alive() || self.is_open() {
            return false;
        }
        self.unhurt = 0.0;
        self.flash = 0.6;
        self.stagger = (self.stagger + self.parry_share()).min(1.0);
        if self.stagger >= 1.0 {
            self.break_guard(events);
            return true;
        }
        // Strings go on: every blow of them wants its own parry.
        if !matches!(self.act, Act::Swing(s) if s.chain) {
            self.vel = -self.facing() * 3.0;
            self.enter(Act::Reel { seconds: 0.95 });
        }
        false
    }

    /// The beam pulls it to `to`.
    pub fn haul(&mut self, to: Vec3, events: &mut Vec<GameEvent>) {
        self.alarm(events);
        self.aim = None;
        self.low = false;
        self.unhurt = 0.0;
        self.enter(Act::Hauled { from: self.pos, to });
    }

    /// The beam pulls at the shield. The first pulls only drag it aside; the last one tears it off
    /// and returns where it was.
    pub fn pull_shield(&mut self, events: &mut Vec<GameEvent>) -> Option<Vec3> {
        self.grip = self.grip.saturating_sub(1);
        if self.grip == 0 {
            return self.tear_shield(events);
        }
        self.unhurt = 0.0;
        self.flash = 0.6;
        self.vel = self.facing() * 2.0;
        self.enter(Act::Reel {
            seconds: t::WARDEN_DRAGGED,
        });
        None
    }

    pub fn tear_shield(&mut self, events: &mut Vec<GameEvent>) -> Option<Vec3> {
        if !std::mem::take(&mut self.shield) {
            return None;
        }
        let at = self.center() + self.facing() * 0.7;
        events.push(GameEvent::ShieldTorn { pos: at });
        self.health = self.health.min(t::WARDEN_HEALTH * t::WARDEN_PHASES[0]);
        self.phase = 2;
        self.break_guard(events);
        Some(at)
    }

    pub fn seize(&mut self, facing: Vec3) {
        self.vel = Vec3::ZERO;
        self.aim = None;
        self.low = false;
        self.yaw = yaw_of(facing);
        self.enter(Act::Seized);
    }

    /// Let go by a takedown it survived.
    pub fn release(&mut self) {
        self.stagger = 0.0;
        self.enter(Act::Floored);
    }

    fn die(&mut self, wound: &Wound, events: &mut Vec<GameEvent>) {
        let airborne = self.is_juggled() || self.kind == ActorKind::Drone;
        self.health = 0.0;
        self.stagger = 0.0;
        self.aim = None;
        self.low = false;
        self.call = None;
        self.grounded = !airborne;
        self.vel = if airborne {
            wound.dir * 3.0 + Vec3::Y * self.vel.y.max(1.5)
        } else {
            Vec3::ZERO
        };
        self.enter(Act::Dead);
        events.push(GameEvent::EnemyDeath {
            pos: self.center(),
            kind: self.kind,
        });
    }

    fn change_phase(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.phase != 2 || self.health > t::WARDEN_HEALTH * t::WARDEN_PHASES[1] {
            return false;
        }
        self.phase = 3;
        self.health = t::WARDEN_HEALTH * t::WARDEN_PHASES[1];
        self.stagger = 0.0;
        self.enter(Act::Gather);
        events.push(GameEvent::Quake {
            strength: 0.35,
            seconds: 0.8,
        });
        events.push(GameEvent::EnemyAlert { pos: self.center() });
        true
    }

    // --- Picture ------------------------------------------------------------------------------

    pub(super) fn kick(&mut self) {
        self.recoil = 0.0;
    }

    fn motion(&self) -> (Motion, f32) {
        let t = self.time;
        match self.act {
            Act::Dormant => (Motion::Dormant, 0.0),
            Act::Rising if t < 0.35 => (Motion::Dormant, 0.0),
            Act::Free if self.low => (Motion::Crouch, 0.0),
            Act::Free if self.searching && flat(self.vel).length() < 0.4 => (Motion::Search, 0.0),
            Act::Free if self.aim.is_some() => (Motion::EnemyAim, 0.0),
            Act::Free | Act::Rising | Act::Gather => (Motion::Ground, 0.0),
            Act::Swing(swing) => (
                Motion::EnemyAttack {
                    variant: swing.variant,
                },
                swing_progress(&swing, t),
            ),
            Act::Aim { .. } => (Motion::EnemyAim, 0.0),
            Act::Reel { seconds } => (Motion::Hurt, (t / seconds).min(1.0)),
            Act::Open => (Motion::Stagger, (t / self.open_time()).min(1.0)),
            Act::Juggled | Act::Hauled { .. } => (Motion::Juggled, 0.0),
            Act::Floored => (Motion::Knockdown, (t / t::FLOORED_TIME).min(1.0)),
            Act::Seized => (Motion::Stagger, (t / t::TAKEDOWN_TIME).min(1.0)),
            Act::Dead => (Motion::Death, 0.0),
        }
    }

    /// Runes and lenses: dim in a statue, bright while it winds up.
    fn glow(&self) -> f32 {
        match self.act {
            Act::Dormant => 0.12,
            Act::Rising => 0.12 + 1.3 * (self.time / RISE_TIME).min(1.0),
            Act::Swing(s) if self.time < s.contact => 1.0 + 1.6 * self.time / s.contact,
            Act::Aim { .. } => 2.4,
            Act::Open => 0.45 + 0.25 * (self.time * 14.0).sin(),
            Act::Gather => 3.0,
            Act::Dead => 0.0,
            _ => 1.0,
        }
    }

    pub fn view(&self) -> ActorView {
        let (motion, progress) = self.motion();
        let dead = matches!(self.act, Act::Dead);
        let dissolve = if dead {
            ((self.time - t::CORPSE_TIME) / t::DISSOLVE_TIME).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cutting = matches!(self.act, Act::Swing(s)
            if (s.contact - 0.16..s.contact + 0.12).contains(&self.time));
        // Hits on open enemies look hotter: this is the moment to press on.
        // Bright enough to confirm the hit, dim enough to keep the pose readable.
        let flash = [0.2, 0.34, 0.5].map(|c: f32| c * self.flash * self.flash);
        let lean = if self.kind == ActorKind::Drone {
            let local = Quat::from_rotation_y(-self.yaw) * self.vel;
            Quat::from_euler(
                glam::EulerRot::XYZ,
                (local.z * 0.06).clamp(-0.4, 0.4),
                0.0,
                (-local.x * 0.06).clamp(-0.4, 0.4),
            )
        } else {
            Quat::IDENTITY
        };
        ActorView {
            id: self.id,
            kind: self.kind,
            position: self.pos,
            rotation: Quat::from_rotation_y(self.yaw) * lean,
            body: BodyState {
                motion,
                time: self.time,
                progress,
                velocity: self.vel,
                grounded: self.grounded,
                aim: self.aim,
                recoil: [10.0, self.recoil],
                look_at: (self.alive() && self.clue_age < 6.0).then_some(self.clue),
                turn_rate: self.turn_rate,
                ..BodyState::default()
            },
            loadout: Loadout {
                blade_trail: if cutting { 1.0 } else { 0.0 },
                shield: self.shield,
                ..Loadout::default()
            },
            fx: Fx {
                dissolve,
                flash,
                glow: self.glow(),
                ..Fx::default()
            },
        }
    }
}

/// Wind-ups and recoveries have their own length; the clip only cares about its contact frame.
fn swing_progress(swing: &Swing, time: f32) -> f32 {
    if time < swing.contact {
        time / swing.contact * t::ENEMY_CONTACT
    } else {
        let rest = (time - swing.contact) / swing.recovery;
        (t::ENEMY_CONTACT + rest * (1.0 - t::ENEMY_CONTACT)).min(1.0)
    }
}

fn stance_of(kind: ActorKind) -> Stance {
    let (height, radius, lift) = match kind {
        ActorKind::Guardian => (2.3, 0.5, metrics::STEP_HEIGHT),
        ActorKind::Warden => (3.4, 0.8, metrics::STEP_HEIGHT),
        // Centred on the hull.
        ActorKind::Drone => (0.42, 0.42, -0.42),
        _ => (1.82, metrics::PLAYER_RADIUS, metrics::STEP_HEIGHT),
    };
    Stance {
        height,
        radius,
        lift,
    }
}

fn slm_shape(stance: Stance) -> rapier3d::prelude::SharedShape {
    let capsule = stance.capsule();
    rapier3d::prelude::SharedShape::new(capsule)
}

pub(super) fn ground_under(physics: &Physics, from: Vec3) -> Option<f32> {
    let hit = physics.ray(from + Vec3::Y * 0.3, Vec3::NEG_Y, 14.0, group::WALKABLE)?;
    Some(hit.point.y)
}

/// Solid, dry ground to stand on.
pub(super) fn firm(physics: &Physics, stance: Stance, feet: Vec3) -> bool {
    let shore = terrain::LAKE_LEVEL + 0.15;
    if terrain::lake(feet.x, feet.z) > -0.02 && feet.y < shore {
        return false;
    }
    motor::probe(physics, stance, feet, 0.7, group::WALKABLE).is_some()
}
