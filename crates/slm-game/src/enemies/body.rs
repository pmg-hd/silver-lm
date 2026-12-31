//! What every enemy shares: moving, being hit, thrown, staggered and dying.

use glam::{Quat, Vec3};
use rapier3d::math::Pose;
use rapier3d::prelude::{ColliderBuilder, ColliderHandle};
use slm_core::duet::{DuetId, DuetRole, duet};
use slm_core::events::{GameEvent, Impact, SurfaceKind, Thing};
use slm_core::math::{Rng, approach, damp_vec3, flat, smoothstep, wrap_angle, yaw_forward, yaw_of};
use slm_core::view::{
    ActorId, ActorKind, ActorView, BodyState, DuetView, Fx, Loadout, Motion, Quarter,
};
use slm_level::{Patrol, kill_height, metrics, terrain};

use super::brawler::Brawler;
use super::drone::Drone;
use super::melee::Guardian;
use super::trooper::Trooper;
use super::warden::Warden;
use super::{Encounter, Scene};
use crate::combat::shots::Body;
use crate::combat::tuning::{self as t, Swing};
use crate::grapple::HookAction;
use crate::motor::{self, Stance};
use crate::physics::{ColliderInfo, ColliderKind, Hit, Physics, group};

/// Actor number of the player.
const SILVER: ActorId = 0;
/// Seconds a statue needs to come to life.
pub const RISE_TIME: f32 = 1.7;
/// Pause in which the Warden changes phase.
const GATHER_TIME: f32 = 1.2;
/// Joining a duet he moves from where he is to where it wants him in this time.
const JOIN_TIME: f32 = 0.12;
/// Farther away than this he is not dragged into it, he is simply there.
const JOIN_REACH: f32 = 3.0;
/// Fraction of [`Motion::Knockdown`] at which he lies flat.
const FLAT: f32 = 0.40;
/// Moment of the tumble at which a body is still upright: there it begins for whoever is knocked
/// off his feet.
const UPRIGHT: f32 = 0.18;
/// Seconds nobody flies longer than.
const FLIGHT_LIMIT: f32 = 3.0;
/// A newcomer takes this long to become solid to the eye.
const ARRIVAL: f32 = 0.7;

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
    Floored {
        seconds: f32,
    },
    /// Flying to Silver on the energy beam.
    Hauled {
        from: Vec3,
        to: Vec3,
    },
    /// Held by a takedown until the blade goes in.
    Seized,
    /// Half of a duet with Silver. She asks for it anew in every step: this copy of her clock and
    /// frame is all he knows, and without it he drops to the floor.
    Held {
        duet: DuetId,
        anchor: Vec3,
        yaw: f32,
        clock: f32,
    },
    /// Flying out of her hands or bowled over. Even a lethal blow can launch
    /// a body into another soldier before it lands.
    Thrown {
        /// Tells one throw from the next.
        serial: u32,
        /// 0 for whoever she threw, 1 for whoever he hit, and so on.
        depth: u8,
        /// Has already met a wall.
        bounced: bool,
    },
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
    /// Her answer to its own blow.
    Counter,
    /// Hit by a body, or by what a thrown body flew into.
    Body,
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
    /// Struck the shield, damaging its bearer without interrupting the combo.
    ShieldHit,
    /// Mostly caught by a raised guard.
    Guarded,
    Hurt,
    /// The guard broke with this hit.
    Broken,
    Killed,
}

/// What a thrown body met in this step. `combat::bodies` decides what comes of it.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    /// The hardest thing in the way, if it was not the floor.
    pub wall: Option<Hit>,
    /// What he came down on.
    pub floor: Option<ColliderHandle>,
    /// How he flew before he met it.
    pub velocity: Vec3,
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
    Brawler(Brawler),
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
    pub alert_flash: f32,
    pub chill: f32,
    /// It knows where Silver is and fights.
    pub alert: bool,
    /// Phase of a boss, from 1; 0 for everybody else.
    pub phase: u8,
    /// The Warden still carries its shield.
    pub shield: bool,
    /// Lost its rifle.
    pub disarmed: bool,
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

    /// Visible at the tent, still waiting for the order to advance.
    pub(super) reserve: bool,
    /// Holds this position until the squad is alerted, including after a retry.
    pub(super) sentry: bool,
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
    /// Where the last blow pushed, as long as it was strong.
    blow: Vec3,
    flash: f32,
    recoil: f32,
    turn_rate: f32,
    juggled_for: f32,
    /// Direction that got around the last obstacle.
    detour: f32,
    /// Counts down while a newcomer fades in.
    arriving: f32,
    /// Way left to his place in a duet when he joined it, in metres and radians, and the clock
    /// at which he did.
    joined: (Vec3, f32, f32),
    touch: Option<Touch>,
    /// The last throw that hit him, or that he was.
    struck_by: Option<u32>,
    /// Died in the air or on the floor: he does not fall over a second time.
    lying: bool,
    pub unconscious: bool,
    pub(super) discovered: bool,
    /// Seconds of the tumble of [`Motion::Thrown`]. Dying in flight does not start it anew.
    tumble: f32,
    brain: Brain,
    collider: ColliderHandle,
}

impl Enemy {
    /// With the brain that goes with its kind.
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
        Self::with_brain(id, kind, brain, encounter, home, physics)
    }

    pub(super) fn with_brain(
        id: ActorId,
        kind: ActorKind,
        brain: Brain,
        encounter: Encounter,
        home: Home,
        physics: &mut Physics,
    ) -> Self {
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
            alert_flash: 0.0,
            chill: 0.,
            alert: false,
            phase: u8::from(kind == ActorKind::Warden),
            shield: kind == ActorKind::Warden,
            disarmed: false,
            grip: t::WARDEN_GRIP,
            aim: None,
            low: false,
            searching: false,
            distracted: false,
            home,
            reserve: false,
            sentry: false,
            clue: Vec3::ZERO,
            clue_age: f32::MAX,
            call: None,
            rng: Rng::new(0x5117E2 + id as u64),
            grounded: true,
            unhurt: f32::MAX,
            blow: Vec3::ZERO,
            flash: 0.0,
            recoil: 10.0,
            turn_rate: 0.0,
            juggled_for: 0.0,
            detour: 0.0,
            arriving: 0.0,
            joined: (Vec3::ZERO, 0.0, 0.0),
            touch: None,
            struck_by: None,
            lying: false,
            unconscious: false,
            discovered: false,
            tumble: 0.0,
            brain,
            collider,
        };
        enemy.health = enemy.max_health();
        enemy.go_home(physics);
        enemy
    }

    /// Back to the start of its route, healthy and unsuspecting. A phase, once reached, is kept.
    pub(super) fn go_home(&mut self, physics: &mut Physics) {
        self.chill = 0.0;
        self.pos = self.home.route[0];
        self.yaw = self.home.yaw;
        self.vel = Vec3::ZERO;
        self.stagger = 0.0;
        self.awareness = 0.0;
        self.alert_flash = 0.0;
        self.clue_age = f32::MAX;
        self.call = None;
        self.aim = None;
        self.low = false;
        self.searching = false;
        self.disarmed = false;
        self.touch = None;
        self.lying = false;
        self.unconscious = false;
        self.discovered = false;
        self.flash = 0.0;
        self.grounded = true;
        self.health = self.max_health();
        let was_awake = !matches!(self.act, Act::Dormant) && self.alert;
        self.brain = match self.brain {
            Brain::Guardian(_) => Brain::Guardian(Guardian::default()),
            Brain::Trooper(_) => Brain::Trooper(Trooper::default()),
            Brain::Brawler(_) => Brain::Brawler(Brawler::default()),
            Brain::Drone(_) => {
                // They do not fly in a second time.
                if was_awake && !self.sentry {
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
        self.alert = (statue && was_awake)
            || self.kind == ActorKind::Drone
            || matches!(self.brain, Brain::Brawler(_));
        if self.posted() {
            self.alert = false;
        }
        self.enter(if statue && !was_awake {
            Act::Dormant
        } else {
            Act::Free
        });
        self.sync(physics);
    }

    fn posted(&self) -> bool {
        self.reserve || self.sentry
    }

    /// Entrance effect for the practice arena.
    pub(super) fn arrive(&mut self) {
        self.arriving = ARRIVAL;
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
        self.reserve = false;
        self.distracted = false;
        self.clue_age = 0.0;
        self.alert_flash = 0.9;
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
        self.health > 0.0 && !matches!(self.act, Act::Dead)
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

    /// Can be seized and thrown.
    pub fn is_light(&self) -> bool {
        self.kind == ActorKind::Trooper
    }

    /// Fights hand to hand in a group.
    pub fn is_brawler(&self) -> bool {
        matches!(self.brain, Brain::Brawler(_))
    }

    /// Seconds since something last hurt it.
    pub(super) fn unhurt(&self) -> f32 {
        self.unhurt
    }

    /// Knocked down or getting up.
    pub fn is_floored(&self) -> bool {
        matches!(self.act, Act::Floored { .. })
    }

    /// Held by Silver or flying out of her hands: solid for nobody and a target of nothing else.
    pub fn in_her_hands(&self) -> bool {
        matches!(self.act, Act::Held { .. } | Act::Thrown { .. })
    }

    /// Seconds until its melee blow lands, and whether that blow cannot be parried.
    pub fn blow_in(&self) -> Option<(f32, bool)> {
        match &self.act {
            Act::Swing(swing) => Some((swing.contact - self.time, swing.unblockable)),
            _ => None,
        }
        .filter(|(seconds, _)| *seconds > 0.0)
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
        if let Brain::Brawler(_) = self.brain {
            return t::BRAWLER_HEALTH;
        }
        match self.kind {
            ActorKind::Guardian if self.encounter == Encounter::Canopy => t::KEEPER_HEALTH,
            ActorKind::Guardian if self.id == Encounter::Guardian.first_id() + 1 => 320.0,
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
            (_, Act::Hauled { .. } | Act::Held { .. } | Act::Thrown { .. }) => return None,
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
        !self.alive() && self.time <= crate::STEP
    }

    pub(crate) fn knock_out(&mut self) {
        self.enter(Act::Dead);
        self.unconscious = true;
        self.discovered = false;
        self.lying = true;
        self.grounded = true;
        self.vel = Vec3::ZERO;
        self.aim = None;
        self.call = None;
        self.alert = false;
    }

    pub(super) fn revive(&mut self, events: &mut Vec<GameEvent>) {
        self.unconscious = false;
        self.lying = false;
        self.health = self.health.min(self.max_health() * 0.45);
        self.enter(Act::Floored { seconds: 1.25 });
        self.time = 1.25 * FLAT;
        self.alarm(events);
        self.clue = self.pos;
    }

    fn rest_time(&self) -> f32 {
        if self.kind == ActorKind::Trooper && self.encounter != Encounter::Arena {
            75.
        } else {
            t::CORPSE_TIME
        }
    }

    pub(super) fn vanished(&self) -> bool {
        !self.alive() && self.time > self.rest_time() + t::DISSOLVE_TIME
    }

    // --- Simulation ---------------------------------------------------------------------------

    pub(super) fn step(&mut self, scene: &mut Scene) {
        let dt = scene.dt;
        self.time += dt;
        self.alert_flash = (self.alert_flash - dt).max(0.0);
        self.unhurt += dt;
        self.tumble += dt;
        self.recoil += dt;
        self.arriving = (self.arriving - dt).max(0.0);
        self.flash = approach(self.flash, 0.0, dt / 0.16);
        if self.unhurt > t::STAGGER_REST && !self.is_open() {
            self.stagger = approach(self.stagger, 0.0, t::STAGGER_RECOVERY * dt);
        }
        let yaw = self.yaw;
        match self.act {
            Act::Dormant => {}
            Act::Rising if self.time >= RISE_TIME => {
                self.alert_flash = 0.9;
                self.enter(Act::Free);
            }
            Act::Gather if self.time >= GATHER_TIME => self.enter(Act::Free),
            Act::Rising | Act::Gather => self.settle(scene),
            Act::Free | Act::Swing(_) | Act::Aim { .. } => {
                self.sense(scene);
                if self.alert
                    && self.clue_age > 0.35
                    && matches!(self.act, Act::Free)
                    && (self.is_brawler() || self.kind == ActorKind::Drone)
                {
                    // A concealed target leaves a last known position, not a live aim point.
                    self.face(flat(self.clue - self.pos), 3.0, dt);
                    if self.is_brawler() && flat(self.clue - self.pos).length() > 1.5 {
                        self.go(scene, self.clue, 3.0);
                    } else {
                        self.settle(scene);
                    }
                } else if !self.alert && self.posted() {
                    if self.awareness > t::SUSPICION {
                        self.face(flat(self.clue - self.pos), 3.0, dt);
                    }
                } else {
                    self.think(scene);
                }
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
            Act::Floored { seconds } => {
                self.settle(scene);
                if self.time >= seconds {
                    // A rifleman picks his rifle up again; a brawler goes on with his fists.
                    self.disarmed &= self.is_brawler();
                    self.enter(Act::Free);
                }
            }
            Act::Hauled { from, to } => {
                // Torn off his feet, not teleported into full speed; he never quite stops either.
                let k = (self.time / t::HAUL_TIME).min(1.0);
                let (s, pace) = (
                    k * (0.35 + 1.95 * k - 1.3 * k * k),
                    0.35 + 3.9 * k * (1.0 - k),
                );
                let arc = Vec3::Y * 0.9 * (4.0 * k * (1.0 - k)).powi(2);
                self.vel = (to - from) * pace / t::HAUL_TIME;
                self.pos = from.lerp(to, s) + arc;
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
            // Her steps move him, see `hold`. Whoever she forgot falls out of the duet.
            Act::Held { .. } if self.time > crate::STEP * 1.5 => self.release(),
            Act::Held { .. } => {}
            Act::Thrown { .. } => self.tumble(scene),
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
            Brain::Brawler(b) => b.step(self, scene),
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

    /// Moves with this velocity, or around whatever is in the way.
    pub(super) fn stroll(&mut self, scene: &Scene, wish: Vec3) {
        let speed = wish.length();
        let dir = self.around(scene, wish.normalize_or_zero(), speed * 0.4);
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
        self.turn(dir, rate, 5.5, dt);
    }

    /// Turns towards `dir`, the faster the more is missing, up to `limit` radians per second.
    pub(super) fn turn(&mut self, dir: Vec3, rate: f32, limit: f32, dt: f32) {
        if dir.length_squared() < 1e-4 {
            return;
        }
        let delta = wrap_angle(yaw_of(dir) - self.yaw);
        let step = delta * (1.0 - (-rate * dt).exp());
        self.yaw = wrap_angle(self.yaw + step.clamp(-limit * dt, limit * dt));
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
        if self.pos.y < kill_height(self.pos.z) {
            return self.perish(scene.events);
        }
        if self.fly(scene.physics, dt).is_some() {
            self.vel = Vec3::ZERO;
            self.crash(scene.physics, scene.events, speed, t::JUGGLED_NOISE);
            if self.kind == ActorKind::Drone {
                self.stagger = 1.0;
                self.enter(Act::Open);
            } else {
                self.enter(Act::Floored {
                    seconds: t::FLOORED_TIME,
                });
            }
        }
    }

    /// Out of her hands. What he meets is the business of `combat::bodies`.
    fn tumble(&mut self, scene: &mut Scene) {
        let dt = scene.dt;
        self.vel.y -= t::THROWN_GRAVITY * dt;
        // He goes backwards, as he left her hands: arms and legs trail behind.
        let back = -flat(self.vel);
        if back.length() > 2.0 {
            let delta = wrap_angle(yaw_of(back) - self.yaw);
            self.yaw = wrap_angle(self.yaw + delta * (1.0 - (-9.0 * dt).exp()));
        }
        let velocity = self.vel;
        let before = self.pos;
        let floor = self.fly(scene.physics, dt);
        let wall = self.wall_met(scene.physics, before, velocity, dt);
        if floor.is_some() || wall.is_some() {
            self.touch = Some(Touch {
                wall,
                floor,
                velocity,
            });
        }
        let lost = self.pos.y < kill_height(self.pos.z) || self.time > FLIGHT_LIMIT;
        if lost || drowned(self.pos) {
            if self.alive() {
                self.perish(scene.events);
            } else {
                // Already counted at the point of impact. Keep the dissolve clock.
                self.act = Act::Dead;
            }
        }
    }

    /// Whatever stood in the way of the last move, unless it was the floor.
    fn wall_met(&self, physics: &Physics, from: Vec3, velocity: Vec3, dt: f32) -> Option<Hit> {
        let dir = velocity.try_normalize()?;
        let stance = self.stance();
        let ahead = velocity.length() * dt + 0.01;
        let shape = stance.capsule();
        let center = from + stance.center();
        physics
            .sweep(&shape, center, dir, ahead, motor::SKIN, group::WALKABLE)
            .filter(|hit| hit.normal.y.abs() < 0.6)
    }

    /// Serial of the last throw he took part in: no throw hits anybody twice.
    pub fn struck_by(&self) -> Option<u32> {
        self.struck_by
    }

    pub fn meet_throw(&mut self, serial: u32) {
        self.struck_by = Some(serial);
    }

    /// What the flight met in the step that just ended.
    pub fn take_touch(&mut self) -> Option<Touch> {
        self.touch.take()
    }

    /// Fell where nobody can help him.
    fn perish(&mut self, events: &mut Vec<GameEvent>) {
        let wound = Wound {
            source: Source::Body,
            damage: self.health,
            stagger: 0.0,
            dir: flat(self.vel).normalize_or(self.facing()),
            push: 0.0,
            lift: Lift::None,
            point: self.center(),
        };
        self.die(&wound, events);
    }

    /// End of a flight: he slides on for a moment and stays down.
    pub fn sprawl(&mut self, physics: &Physics, events: &mut Vec<GameEvent>, speed: f32) {
        self.crash(physics, events, speed, t::JUGGLED_NOISE);
        self.vel = flat(self.vel).clamp_length_max(t::THROWN_SKID);
        self.grounded = true;
        // Whoever died of it lies where he fell.
        if self.alive() {
            self.enter(Act::Floored {
                seconds: t::ENEMY_FLOORED,
            });
        } else {
            self.act = Act::Dead;
        }
    }

    /// Free flight. What it stands on once it touches the ground.
    fn fly(&mut self, physics: &Physics, dt: f32) -> Option<ColliderHandle> {
        let stance = self.stance();
        let delta = self.vel * dt;
        let out = motor::slide(physics, stance, self.pos, delta, false, group::WALKABLE);
        self.pos = out.feet;
        self.vel = out.clip(self.vel);
        if self.vel.y > 0.5 {
            return None;
        }
        let floor = if self.kind == ActorKind::Drone {
            physics
                .ray(self.pos + Vec3::Y * 0.3, Vec3::NEG_Y, 14.0, group::WALKABLE)
                .map(|hit| (hit.point.y + 0.25, hit.collider))
                .filter(|(y, _)| self.pos.y - y < stance.radius)
        } else {
            motor::probe(physics, stance, self.pos, 0.05, group::WALKABLE)
                .map(|ground| (ground.height, ground.collider))
        };
        let (height, collider) = floor?;
        self.pos.y = height;
        self.grounded = true;
        Some(collider)
    }

    /// Comes down at `speed` where it is.
    fn crash(&self, physics: &Physics, events: &mut Vec<GameEvent>, speed: f32, noise: f32) {
        let Some(thing) = Thing::body(self.kind) else {
            return;
        };
        let from = self.pos + Vec3::Y * 0.3;
        let floor = physics.ray(from, Vec3::NEG_Y, 1.5, group::WALKABLE);
        let hit = Impact {
            pos: self.pos,
            thing,
            surface: floor.map_or(SurfaceKind::Dirt, |f| physics.surface(f.collider, f.point)),
            speed: speed.max(0.0),
        };
        events.push(GameEvent::Impact { hit, noise });
    }

    fn drop_dead(&mut self, scene: &mut Scene) {
        if self.grounded {
            if self.lying && self.vel.length_squared() > 0.01 {
                self.settle(scene);
            }
            return;
        }
        self.vel.y -= metrics::GRAVITY * scene.dt;
        if self.kind == ActorKind::Drone {
            self.yaw += 9.0 * scene.dt;
        }
        let (wreck, speed) = (self.pos, -self.vel.y);
        if self.fly(scene.physics, scene.dt).is_some() {
            if self.lying {
                self.sprawl(scene.physics, scene.events, speed);
                return;
            }
            self.vel = Vec3::ZERO;
            // Bodies with limbs are heard as they are seen falling: see `slm_anim::Thud`.
            if self.kind == ActorKind::Drone {
                self.crash(scene.physics, scene.events, speed, 0.0);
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
            Act::Juggled
                | Act::Dead
                | Act::Hauled { .. }
                | Act::Seized
                | Act::Held { .. }
                | Act::Thrown { .. }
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
    fn resistance(&self, wound: &Wound, shield_hit: bool) -> (f32, f32) {
        let bullet = wound.source == Source::Bullet;
        let weak = self
            .weak_point()
            .is_some_and(|w| bullet && w.distance(wound.point) < 0.45);
        let bonus = if weak { t::WEAK_POINT_BONUS } else { 1.0 };
        let guard = if self.exposed() { 1.0 } else { t::GUARDED };
        match self.kind {
            ActorKind::Guardian if bullet && self.encounter == Encounter::Canopy => {
                (1., t::GUARDIAN_POISE)
            }
            ActorKind::Guardian if bullet => (t::GUARDIAN_BULLETS, t::GUARDIAN_POISE),
            ActorKind::Guardian if shield_hit => (0.55, t::GUARDIAN_POISE),
            ActorKind::Guardian => (guard, t::GUARDIAN_POISE),
            ActorKind::Warden if weak => (t::WARDEN_CORE_BONUS, 0.6),
            ActorKind::Warden if bullet => (t::WARDEN_BULLETS, t::WARDEN_POISE),
            ActorKind::Warden if shield_hit => (1.0, t::WARDEN_POISE),
            ActorKind::Warden => (t::WARDEN_UNSHIELDED, t::WARDEN_POISE),
            _ => (bonus, 1.0),
        }
    }

    pub fn take(&mut self, wound: &Wound, events: &mut Vec<GameEvent>) -> Effect {
        if !self.alive() || matches!(self.act, Act::Dormant | Act::Rising) {
            return Effect::None;
        }
        if matches!(self.act, Act::Seized) && wound.source != Source::Takedown {
            return Effect::None;
        }
        // In her hands only her answer reaches him, in the air only what he flies into.
        let reached = match self.act {
            Act::Held { .. } => wound.source == Source::Counter,
            Act::Thrown { .. } => wound.source == Source::Body,
            _ => true,
        };
        if !reached {
            return Effect::None;
        }
        self.unhurt = 0.0;
        let weight = if wound.source == Source::Bullet {
            0.3
        } else {
            1.0
        };
        self.blow = flat(wound.dir).normalize_or_zero() * weight;
        if wound.source != Source::Takedown {
            self.alarm(events);
        }
        let front = flat(wound.dir).dot(self.facing()) < 0.25;
        let shield_hit =
            self.shield && front && !self.exposed() && wound.source != Source::Takedown;
        let (toughness, poise) = self.resistance(wound, shield_hit);
        let open = self.is_open() || self.is_juggled();
        let floored = self.is_floored();
        let bonus = match open {
            true => t::OPEN_BONUS,
            // The floor takes part of the blow.
            false if floored => t::FLOORED_HURT,
            false => 1.0,
        };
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
        let guarded = self.kind == ActorKind::Guardian && blade && !self.exposed();
        self.flash = if guarded { 0.45 } else { 1.0 };
        self.health -= damage;
        if self.health <= 0.0 {
            self.die(wound, events);
            return Effect::Killed;
        }
        let breaks_at = if self.kind == ActorKind::Guardian {
            self.max_health() * 0.55
        } else {
            t::WARDEN_HEALTH * t::WARDEN_PHASES[0]
        };
        if self.shield && self.health <= breaks_at {
            self.tear_shield(events);
            return Effect::Broken;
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
        // Her answer throws him down.
        if wound.source == Source::Counter && self.is_light() {
            self.vel = wound.dir * wound.push;
            self.enter(Act::Floored {
                seconds: t::FLOORED_TIME,
            });
            return Effect::Hurt;
        }
        // Whoever flies, lies or is in her hands stays there.
        if self.is_juggled() || self.in_her_hands() {
            return Effect::Hurt;
        }
        if floored {
            self.stagger = self.stagger.min(0.9);
            self.vel += wound.dir * wound.push * 0.2;
            return Effect::Hurt;
        }
        // Torn out of the pull of the beam he has no floor under his feet.
        if let Act::Hauled { .. } = self.act
            && self.is_light()
        {
            let on = flat(self.vel).clamp_length_max(2.0) + wound.dir * wound.push * 0.5;
            self.throw(on + Vec3::Y * t::JUGGLE_CUT_LIFT * 1.6);
            return Effect::Hurt;
        }
        if self.stagger >= 1.0 && !was_open {
            self.break_guard(events);
            return Effect::Broken;
        }
        // Far enough into his blow a plain cut hurts him but does not stop him: whoever keeps
        // cutting without looking pays for it. Her answer, the beam and other bodies still do.
        if self.is_brawler()
            && matches!(wound.source, Source::Blade)
            && self.blow_in().is_some_and(|(left, _)| left <= t::COMMITTED)
        {
            return Effect::Hurt;
        }
        let push = wound.push * if heavy { 0.3 } else { 1.0 };
        self.vel += wound.dir * push;
        if !heavy && wound.source != Source::Bullet && !was_open {
            self.enter(Act::Reel { seconds: 0.38 });
        } else if heavy && wound.source == Source::Plunge && !was_open && !self.is_attacking() {
            self.enter(Act::Reel { seconds: 0.45 });
        }
        if shield_hit {
            Effect::ShieldHit
        } else if guarded {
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
            || matches!(
                self.act,
                Act::Reel { .. } | Act::Seized | Act::Held { .. } | Act::Thrown { .. }
            )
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
        // A mid-air shield break must keep gravity and the landing response.
        // Open is a standing pose and its ground probe cannot reach the floor.
        if !self.is_juggled() {
            self.enter(Act::Open);
        }
        events.push(GameEvent::EnemyStagger { pos: self.center() });
    }

    /// Silver caught its blow late. It keeps its feet, but that costs strength too.
    pub fn blocked(&mut self, events: &mut Vec<GameEvent>) {
        if !self.alive() || self.is_open() {
            return;
        }
        self.unhurt = 0.0;
        self.blow = -self.facing();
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
        self.blow = -self.facing();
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

    /// Silver turned under its blow. `quarter` is where it stood, as seen by her.
    pub fn countered(&mut self, _quarter: Quarter, events: &mut Vec<GameEvent>) {
        if !self.is_light() || !self.alive() {
            self.parried(events);
            return;
        }
        // Not a broken guard: his weight goes past her and he is hers until she has answered.
        self.unhurt = 0.0;
        self.flash = 0.35;
        self.vel = self.facing() * 1.2;
        self.enter(Act::Reel { seconds: 0.95 });
    }

    /// Somebody was thrown at it, and it is too heavy to fall.
    pub fn rammed(&mut self, dir: Vec3, events: &mut Vec<GameEvent>) {
        let asleep = matches!(self.act, Act::Dormant | Act::Rising | Act::Gather);
        if !self.alive() || asleep || self.is_open() || self.is_juggled() {
            return;
        }
        self.unhurt = 0.0;
        self.flash = 0.6;
        self.stagger = (self.stagger + t::RAMMED_STAGGER).min(1.0);
        self.vel += dir * 1.5;
        if self.stagger >= 1.0 {
            self.break_guard(events);
        } else {
            self.enter(Act::Reel {
                seconds: t::RAMMED_TIME,
            });
        }
    }

    /// Hit by somebody flying: he flies too, one link further down the row.
    pub fn bowl_over(&mut self, velocity: Vec3, serial: u32, depth: u8) {
        self.lying = !self.alive();
        self.hurl(velocity, serial);
        self.tumble = UPRIGHT;
        self.act = Act::Thrown {
            serial,
            depth,
            bounced: false,
        };
    }

    /// Half of a duet in this step: he stands where it says. The clock is hers.
    pub fn hold(&mut self, id: DuetId, anchor: Vec3, yaw: f32, clock: f32) {
        self.aim = None;
        self.low = false;
        self.vel = Vec3::ZERO;
        self.disarmed |= matches!(id, DuetId::ThrowWhirl | DuetId::ThrowWhirlMirrored);
        let (feet, heading) = duet(id).place(DuetRole::Partner, clock, anchor, yaw);
        if !matches!(self.act, Act::Held { duet, .. } if duet == id) {
            let way = self.pos - feet;
            self.joined = if way.length() < JOIN_REACH {
                (way, wrap_angle(self.yaw - heading), clock)
            } else {
                (Vec3::ZERO, 0.0, clock)
            };
        }
        let (way, turn, since) = self.joined;
        let left = 1.0 - smoothstep(0.0, JOIN_TIME, clock - since);
        self.pos = feet + way * left;
        self.yaw = wrap_angle(heading + turn * left);
        self.enter(Act::Held {
            duet: id,
            anchor,
            yaw,
            clock,
        });
    }

    /// Silver lets go of him.
    pub fn hurl(&mut self, velocity: Vec3, serial: u32) {
        self.vel = velocity;
        self.grounded = false;
        self.aim = None;
        self.low = false;
        self.touch = None;
        self.struck_by = Some(serial);
        self.tumble = 0.0;
        self.enter(Act::Thrown {
            serial,
            depth: 0,
            bounced: false,
        });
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
        if self.kind == ActorKind::Warden {
            self.health = self.health.min(t::WARDEN_HEALTH * t::WARDEN_PHASES[0]);
            self.phase = 2;
        }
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

    /// Let go by a takedown it survived, or by a duet that broke off.
    pub fn release(&mut self) {
        self.stagger = 0.0;
        self.enter(Act::Floored {
            seconds: t::FLOORED_TIME,
        });
    }

    fn die(&mut self, wound: &Wound, events: &mut Vec<GameEvent>) {
        let thrown = matches!(self.act, Act::Thrown { .. });
        let hauled = matches!(self.act, Act::Hauled { .. });
        // Whoever is nearly up again falls like everybody else.
        let down = matches!(self.act, Act::Floored { seconds } if self.time < seconds * 0.6);
        let dir = flat(wound.dir).normalize_or(-self.facing());
        // The blow that ends a dance sweeps him off his feet, back first.
        let swept = self.is_brawler()
            && self.grounded
            && !down
            && wound.push >= t::SWEEPS
            && dir.dot(self.facing()) < 0.2;
        let airborne =
            self.is_juggled() || thrown || hauled || swept || self.kind == ActorKind::Drone;
        self.lying = thrown || down || swept;
        self.health = 0.0;
        self.stagger = 0.0;
        self.aim = None;
        self.low = false;
        self.call = None;
        self.grounded = !airborne;
        // What flies goes on flying.
        self.vel = if thrown {
            self.vel
        } else if swept {
            self.yaw = yaw_of(-dir);
            self.tumble = UPRIGHT;
            dir * wound.push + Vec3::Y * 2.6
        } else if airborne {
            let on = flat(self.vel).clamp_length_max(4.0);
            on + wound.dir * 3.0 + Vec3::Y * self.vel.y.max(1.5)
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
            Act::Floored { seconds } => (Motion::Knockdown, (t / seconds).min(1.0)),
            Act::Held {
                duet: id, clock, ..
            } => (
                Motion::Duet {
                    id,
                    role: DuetRole::Partner,
                },
                (clock / duet(id).length).min(1.0),
            ),
            Act::Thrown { .. } => (Motion::Thrown, 0.0),
            Act::Seized => (Motion::Stagger, (t / t::TAKEDOWN_TIME).min(1.0)),
            Act::Dead if self.lying && !self.grounded => (Motion::Thrown, 0.0),
            // Flat on the floor already, or about to be.
            Act::Dead if self.unconscious => (Motion::Knockdown, t.min(FLAT)),
            Act::Dead if self.lying => (Motion::Knockdown, FLAT),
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
            _ if !self.alive() => 0.0,
            _ => 1.0,
        }
    }

    pub fn view(&self) -> ActorView {
        let (motion, progress) = self.motion();
        let dead = !self.alive();
        let dissolve = if dead {
            ((self.time - self.rest_time()) / t::DISSOLVE_TIME).clamp(0.0, 1.0)
        } else {
            smoothstep(0.0, ARRIVAL, self.arriving)
        };
        let half = match self.act {
            Act::Held {
                duet,
                anchor,
                yaw,
                clock,
            } => Some(DuetView {
                id: duet,
                role: DuetRole::Partner,
                partner: SILVER,
                anchor,
                yaw,
                clock,
            }),
            _ => None,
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
                time: match half {
                    Some(duet) => duet.clock,
                    None if motion == Motion::Thrown => self.tumble,
                    None => self.time,
                },
                progress,
                velocity: self.vel,
                grounded: self.grounded,
                aim: self.aim,
                recoil: [10.0, self.recoil],
                blow: self.blow,
                since_blow: self.unhurt,
                look_at: (self.alive() && self.clue_age < 6.0).then_some(self.clue),
                turn_rate: self.turn_rate,
                duet: half,
                ..BodyState::default()
            },
            loadout: Loadout {
                blade_trail: if cutting { 1.0 } else { 0.0 },
                shield: self.shield,
                disarmed: self.disarmed,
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

/// Under the surface of the lake.
fn drowned(feet: Vec3) -> bool {
    terrain::lake(feet.x, feet.z) > 0.0 && feet.y < terrain::LAKE_LEVEL - 1.0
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
