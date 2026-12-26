//! Enemies of the prologue and the control the story has over them.
//!
//! Enemies live in groups called [`Encounter`]s. Statues, the camp and the Warden are in the level
//! from the start; the drones fly in when the story spawns them. The story decides *when* a fight
//! begins ([`Enemies::wake`]); from then on the enemies look after themselves.
//!
//! * [`body`] — what all of them share: moving, being hit, thrown, staggered and dying;
//! * [`senses`] — sight, hearing and the awareness meter;
//! * [`melee`] — swings with an honest glint, and the guardian;
//! * [`warden`], [`trooper`], [`drone`] — one brain each;
//! * [`soren`] — an actor, not an enemy: the story poses him.

pub mod body;
mod drone;
mod melee;
pub mod senses;
pub mod soren;
mod trooper;
mod warden;

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::view::{ActorId, ActorKind};

pub use body::{Act, Effect, Enemy, Lift, Source, Wound};
pub use senses::Noise;
pub use soren::Soren;

use crate::combat::shots::Bullet;
use crate::combat::tuning as t;
use crate::physics::Physics;

/// Groups of enemies that fight together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Encounter {
    /// The statue in front of the shrine.
    Guardian,
    /// Two scouts that fly in from the temple.
    Drones,
    /// Three riflemen around the drill.
    Camp,
    /// The Dawn Warden in the arena.
    Warden,
}

impl Encounter {
    pub const ALL: [Encounter; 4] = [
        Encounter::Guardian,
        Encounter::Drones,
        Encounter::Camp,
        Encounter::Warden,
    ];

    /// Actors of an encounter are numbered from here.
    pub fn first_id(self) -> ActorId {
        10 * (self as ActorId + 1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Nobody was spawned.
    Absent,
    /// Statues asleep, patrols that suspect nothing.
    Unaware,
    Fighting,
    Defeated,
}

/// What enemies know about Silver during a step.
#[derive(Clone, Copy, Debug)]
pub struct Prey {
    pub feet: Vec3,
    pub center: Vec3,
    pub head: Vec3,
    pub velocity: Vec3,
    /// 0..1, how well tall grass hides her.
    pub cover: f32,
    /// Crouching or sliding.
    pub low: bool,
    /// Defeated, asleep or being put back: nobody attacks.
    pub out: bool,
}

/// Everything an enemy can see and touch during a step.
pub struct Scene<'a> {
    pub dt: f32,
    pub physics: &'a Physics,
    pub prey: Prey,
    pub noises: &'a [Noise],
    /// Where the others are, to keep apart.
    pub peers: &'a [(ActorId, Vec3, f32)],
    pub tokens: &'a mut Tokens,
    pub blows: &'a mut Vec<Blow>,
    pub bullets: &'a mut Vec<Bullet>,
    pub events: &'a mut Vec<GameEvent>,
}

/// Where the enemies leave what they do to Silver.
pub struct Fire<'a> {
    pub blows: &'a mut Vec<Blow>,
    pub bullets: &'a mut Vec<Bullet>,
    pub events: &'a mut Vec<GameEvent>,
}

/// A melee attack in the step in which it connects.
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub owner: ActorId,
    pub from: Vec3,
    pub dir: Vec3,
    pub height: f32,
    pub swing: t::Swing,
}

/// Permission to attack. Keeps groups readable: only a few attack at once, never in the same beat.
#[derive(Clone, Debug, Default)]
pub struct Tokens {
    holders: Vec<ActorId>,
    rest: f32,
}

impl Tokens {
    pub fn take(&mut self, id: ActorId) -> bool {
        if self.holders.contains(&id) {
            return true;
        }
        if self.rest > 0.0 || self.holders.len() >= t::ATTACK_TOKENS {
            return false;
        }
        self.holders.push(id);
        self.rest = t::TOKEN_REST;
        true
    }

    pub fn give_back(&mut self, id: ActorId) {
        self.holders.retain(|h| *h != id);
    }

    pub fn holders(&self) -> usize {
        self.holders.len()
    }
}

pub struct Enemies {
    list: Vec<Enemy>,
    tokens: Tokens,
    defeated: [bool; Encounter::ALL.len()],
}

impl Enemies {
    /// Everybody that is in the level before the story starts.
    pub fn new(physics: &mut Physics) -> Self {
        let mut enemies = Self {
            list: Vec::new(),
            tokens: Tokens::default(),
            defeated: [false; Encounter::ALL.len()],
        };
        for encounter in [Encounter::Guardian, Encounter::Camp, Encounter::Warden] {
            enemies.spawn(encounter, physics);
        }
        enemies
    }

    /// Places an encounter at its starting positions, replacing whatever was left of it.
    pub fn spawn(&mut self, encounter: Encounter, physics: &mut Physics) {
        self.remove(encounter, physics);
        self.defeated[encounter as usize] = false;
        let layout = slm_level::layout();
        let id = encounter.first_id();
        match encounter {
            Encounter::Guardian => {
                let home = body::Home::still(layout.guardian, layout.guardian_yaw);
                self.list.push(Enemy::new(
                    id,
                    ActorKind::Guardian,
                    encounter,
                    home,
                    physics,
                ));
            }
            Encounter::Drones => {
                for (i, &(from, hover)) in layout.drones.iter().enumerate() {
                    let yaw = slm_core::math::yaw_of(hover - from);
                    let home = body::Home::still(from, yaw).then(hover);
                    let id = id + i as ActorId;
                    self.list
                        .push(Enemy::new(id, ActorKind::Drone, encounter, home, physics));
                }
            }
            Encounter::Camp => {
                for (i, patrol) in layout.troopers.iter().enumerate() {
                    let home = body::Home::patrol(patrol);
                    let id = id + i as ActorId;
                    self.list
                        .push(Enemy::new(id, ActorKind::Trooper, encounter, home, physics));
                }
            }
            Encounter::Warden => {
                let home = body::Home::still(layout.warden, std::f32::consts::PI);
                self.list
                    .push(Enemy::new(id, ActorKind::Warden, encounter, home, physics));
            }
        }
    }

    /// Takes an encounter out of the level without a fight.
    pub fn remove(&mut self, encounter: Encounter, physics: &mut Physics) {
        let (gone, kept) = std::mem::take(&mut self.list)
            .into_iter()
            .partition::<Vec<_>, _>(|e| e.encounter == encounter);
        self.list = kept;
        for enemy in gone {
            self.tokens.give_back(enemy.id);
            enemy.leave(physics);
        }
    }

    /// Leaves only one member of an encounter (tests and debugging).
    pub fn keep_only(&mut self, encounter: Encounter, id: ActorId, physics: &mut Physics) {
        let (gone, kept) = std::mem::take(&mut self.list)
            .into_iter()
            .partition::<Vec<_>, _>(|e| e.encounter == encounter && e.id != id);
        self.list = kept;
        for enemy in gone {
            enemy.leave(physics);
        }
    }

    /// Marks an encounter as already won (starting from a later checkpoint).
    pub fn skip(&mut self, encounter: Encounter, physics: &mut Physics) {
        self.remove(encounter, physics);
        self.defeated[encounter as usize] = true;
    }

    /// Statues come to life; patrols learn where Silver is.
    pub fn wake(&mut self, encounter: Encounter, events: &mut Vec<GameEvent>) {
        for enemy in self.list.iter_mut().filter(|e| e.encounter == encounter) {
            enemy.wake(events);
        }
    }

    /// After Silver was defeated: survivors go back to their places and heal, the fallen stay
    /// down. The Warden keeps the phase it had reached.
    pub fn retry(&mut self, physics: &mut Physics) {
        for enemy in &mut self.list {
            if enemy.alive() {
                enemy.go_home(physics);
            }
        }
        self.tokens = Tokens::default();
    }

    // --- Questions ----------------------------------------------------------------------------

    pub fn iter(&self) -> impl Iterator<Item = &Enemy> {
        self.list.iter()
    }

    pub fn get(&self, id: ActorId) -> Option<&Enemy> {
        self.list.iter().find(|e| e.id == id)
    }

    pub fn get_mut(&mut self, id: ActorId) -> Option<&mut Enemy> {
        self.list.iter_mut().find(|e| e.id == id)
    }

    pub fn of(&self, encounter: Encounter) -> impl Iterator<Item = &Enemy> {
        self.list.iter().filter(move |e| e.encounter == encounter)
    }

    pub fn alive(&self, encounter: Encounter) -> usize {
        self.of(encounter).filter(|e| e.alive()).count()
    }

    pub fn status(&self, encounter: Encounter) -> Status {
        if self.of(encounter).any(|e| e.alive() && e.hostile()) {
            Status::Fighting
        } else if self.alive(encounter) > 0 {
            Status::Unaware
        } else if self.defeated[encounter as usize] || self.of(encounter).next().is_some() {
            // Bodies count from the very moment the last one falls.
            Status::Defeated
        } else {
            Status::Absent
        }
    }

    /// The attack that will connect next: who and in how many seconds.
    pub fn next_contact(&self) -> Option<(ActorId, f32)> {
        self.list
            .iter()
            .filter_map(|e| Some((e.id, e.contact_in()?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub fn tokens(&self) -> &Tokens {
        &self.tokens
    }

    // --- Simulation ---------------------------------------------------------------------------

    pub fn step(
        &mut self,
        prey: Prey,
        noises: &[Noise],
        physics: &mut Physics,
        fire: &mut Fire,
        dt: f32,
    ) {
        self.tokens.rest = (self.tokens.rest - dt).max(0.0);
        let peers: Vec<_> = self
            .list
            .iter()
            .filter(|e| e.alive())
            .map(|e| (e.id, e.pos, e.stance().radius))
            .collect();
        for enemy in &mut self.list {
            // Interrupted attacks free their turn.
            if !enemy.is_attacking() {
                self.tokens.give_back(enemy.id);
            }
            enemy.step(&mut Scene {
                dt,
                physics,
                prey,
                noises,
                peers: &peers,
                tokens: &mut self.tokens,
                blows: fire.blows,
                bullets: fire.bullets,
                events: fire.events,
            });
            enemy.sync(physics);
        }
        self.pass_the_word(physics);
        for encounter in Encounter::ALL {
            let mut group = self
                .list
                .iter()
                .filter(|e| e.encounter == encounter)
                .peekable();
            if group.peek().is_some() && !group.any(Enemy::alive) {
                self.defeated[encounter as usize] = true;
            }
        }
        self.list.retain(|e| !e.vanished());
    }

    /// Troopers that found Silver call the ones in range; the ones that saw somebody fall look
    /// for the reason.
    fn pass_the_word(&mut self, physics: &Physics) {
        let calls: Vec<_> = self
            .list
            .iter_mut()
            .filter_map(|e| e.take_call().map(|clue| (e.pos, clue)))
            .collect();
        for (from, clue) in calls {
            for enemy in &mut self.list {
                if enemy.pos.distance(from) < t::CALL_RANGE {
                    enemy.hear_call(clue);
                }
            }
        }
        let fallen: Vec<_> = self
            .list
            .iter()
            .filter(|e| e.just_fell())
            .map(|e| e.pos + Vec3::Y * 0.8)
            .collect();
        for body in fallen {
            for enemy in &mut self.list {
                enemy.witness(body, physics);
            }
        }
    }
}
