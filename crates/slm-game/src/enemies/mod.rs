//! Enemies of the prologue and the control the story has over them.
//!
//! Enemies live in groups called [`Encounter`]s. All prologue squads are in the level
//! from the start, even the reserves at the tents. The story decides *when* a fight
//! begins ([`Enemies::wake`]); from then on the enemies look after themselves.
//!
//! * [`body`] — what all of them share: moving, being hit, thrown, staggered and dying;
//! * [`senses`] — sight, hearing and the awareness meter;
//! * [`melee`] — swings with an honest glint, and the guardian;
//! * [`warden`], [`trooper`], [`drone`], [`brawler`] — one brain each;
//! * [`crowd`] — turns and places in a group;
//! * [`waves`] — the groups of the arena;
//! * [`soren`] — an actor, not an enemy: the story poses him.

pub mod body;
mod brawler;
pub mod crowd;
mod drone;
mod melee;
pub mod senses;
pub mod soren;
mod trooper;
mod warden;
mod waves;
mod quarry;

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::view::{ActorId, ActorKind};

pub use body::{Act, Effect, Enemy, Lift, Source, Touch, Wound};
pub use senses::Noise;
pub use soren::Soren;

use crate::combat::shots::Bullet;
use crate::combat::tuning as t;
use crate::physics::Physics;
use crate::player::ViewDir;
use crate::scenario::Drill;
use body::{Brain, Home};
use crowd::Crowd;
use waves::Waves;

/// Groups of enemies that fight together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Encounter {
    /// The two sentry courts before the first jump.
    Vanguard,
    Patrol,
    Shield,
    /// The statue in front of the shrine.
    Guardian,
    /// The flight deck and its ground escort.
    Drones,
    /// Three riflemen around the drill.
    Camp,
    /// Reinforcements from the two tents in front of the temple.
    Relief,
    /// The Dawn Warden in the arena.
    Warden,
    /// Whoever comes in `Scenario::Arena`. Never part of the prologue.
    Arena,
    Quarry,
    Mill,
    Canopy,
}

impl Encounter {
    pub const ALL: [Encounter; 12] = [
        Encounter::Vanguard,
        Encounter::Patrol,
        Encounter::Shield,
        Encounter::Guardian,
        Encounter::Drones,
        Encounter::Camp,
        Encounter::Relief,
        Encounter::Warden,
        Encounter::Arena,
        Encounter::Quarry,
        Encounter::Mill,
        Encounter::Canopy,
    ];

    /// Actors of an encounter are numbered from here.
    pub fn first_id(self) -> ActorId {
        match self {
            Self::Vanguard => 80,
            Self::Patrol => 90,
            Self::Shield => 11,
            Self::Guardian => 10,
            Self::Drones => 20,
            Self::Camp => 30,
            Self::Relief => 60,
            Self::Warden => 40,
            // Soren is 50.
            Self::Arena => 100,
            Self::Quarry => 130,
            Self::Mill => 140,
            Self::Canopy => 160,
        }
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
    /// In the middle of something that must not be interrupted: nobody starts a blow that would
    /// land during it.
    pub committed: Option<Committed>,
    /// Links of her chain. A long one makes them hesitate.
    pub links: u32,
}

/// Moves of hers that the crowd respects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Committed {
    /// In the air, for this many seconds of the world.
    Leap { lands_in: f32 },
    /// Somebody is in her hands.
    Holding,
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
    pub crowd: &'a Crowd,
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
    crowd: Crowd,
    waves: Waves,
    quarry: quarry::Patrol,
    /// Where the player looks from, as of the last step.
    view: Option<ViewDir>,
    /// The last of a crowd fell in this step.
    brawl_won: bool,
    defeated: [bool; Encounter::ALL.len()],
}

impl Enemies {
    /// Everybody that is in the level before the story starts.
    pub fn new(physics: &mut Physics) -> Self {
        let mut enemies = Self {
            list: Vec::new(),
            tokens: Tokens::default(),
            crowd: Crowd::default(),
            waves: Waves::default(),
            quarry: Default::default(),
            view: None,
            brawl_won: false,
            defeated: [false; Encounter::ALL.len()],
        };
        for encounter in [
            Encounter::Vanguard,
            Encounter::Patrol,
            Encounter::Guardian,
            Encounter::Shield,
            Encounter::Camp,
            Encounter::Warden,
        ] {
            enemies.spawn(encounter, physics);
        }
        enemies.airfield(physics);
        enemies.post_relief(physics);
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
                let home = Home::still(layout.guardian, layout.guardian_yaw);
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
                    let home = Home::still(from, yaw).then(hover);
                    let id = id + i as ActorId;
                    self.list
                        .push(Enemy::new(id, ActorKind::Drone, encounter, home, physics));
                }
            }
            Encounter::Camp => {
                for (i, patrol) in layout.troopers.iter().enumerate() {
                    let home = Home::patrol(patrol);
                    let id = id + i as ActorId;
                    self.list
                        .push(Enemy::new(id, ActorKind::Trooper, encounter, home, physics));
                }
            }
            Encounter::Warden => {
                let home = Home::still(layout.warden, std::f32::consts::PI);
                self.list
                    .push(Enemy::new(id, ActorKind::Warden, encounter, home, physics));
            }
            Encounter::Shield => {
                let home = Home::still(slm_level::KNIGHT, -std::f32::consts::FRAC_PI_2);
                let mut guard = Enemy::new(id, ActorKind::Guardian, encounter, home, physics);
                guard.shield = true;
                self.list.push(guard);
            }
            Encounter::Vanguard | Encounter::Patrol => {
                let z = if encounter == Encounter::Vanguard {
                    46.
                } else {
                    4.
                };
                for (i, (x, dz)) in [
                    (-7., 4.),
                    (5., 5.),
                    (-2., 1.),
                    (8., -2.),
                    (-6., -6.),
                    (2., -7.),
                ]
                .into_iter()
                .enumerate()
                {
                    let pos = Vec3::new(x, 0., z + dz);
                    self.sentry(physics, encounter, id + i as u32, pos, std::f32::consts::PI);
                }
            }
            Encounter::Mill => {
                let post = slm_level::aurelia::MILL;
                for (i,(x,z)) in [(-4.,4.),(3.,2.),(6.,-2.),(-2.,-6.)].into_iter().enumerate() {
                    self.sentry(physics, encounter, id + i as u32, post + Vec3::new(x,0.,z), std::f32::consts::PI);
                }
            }
            Encounter::Quarry => {
                self.post_quarry(physics);
                self.start_quarry(slm_level::road::YARD);
            }
            Encounter::Relief => {
                self.post_relief(physics);
                self.open_relief();
            }
            Encounter::Canopy => self.rain_guard(1, physics),
            Encounter::Arena => {
                self.waves = Waves::new(self.waves.drill);
                self.crowd = Crowd::for_drill(self.waves.drill);
                self.send_wave(None, physics, 0.0);
            }
        }
    }

    /// One court is active at a time. Keep different ids across rooms
    /// so a lock or an interpolated pose can't jump to the next squad.
    pub(crate) fn rain_guard(&mut self, room: usize, physics: &mut Physics) {
        use slm_level::canopy::*;
        let group = Encounter::Canopy;
        self.remove(group, physics);
        self.defeated[group as usize] = false;
        let base = group.first_id() + room as u32 * 10;
        let origin = match room {
            1 => COURT,
            2 => NEST,
            3 => WELL,
            5 => CROWN,
            _ => return,
        };
        let count = match room {
            1 => 5,
            2 => 3,
            3 => 7,
            _ => 1,
        };
        for i in 0..count {
            let a = i as f32 * 2.4;
            let delta = Vec3::new(a.sin() * 5., 0., a.cos() * 4.);
            let id = base + i;
            let mut e = match room {
                5 => Enemy::new(
                    id,
                    ActorKind::Guardian,
                    group,
                    Home::still(origin, 0.),
                    physics,
                ),
                2 => {
                    // Keep the western sentry on the near side of the grapple gallery.
                    let p = origin + delta.with_x(delta.x.max(-1.65)) + Vec3::new(0., 3.6, -2.);
                    Enemy::new(
                        id,
                        ActorKind::Drone,
                        group,
                        Home::still(p + Vec3::Y * 3., 0.).then(p),
                        physics,
                    )
                }
                _ => Enemy::with_brain(
                    id,
                    ActorKind::Trooper,
                    Brain::Brawler(Default::default()),
                    group,
                    Home::still(origin + delta, if i < 2 { 0. } else { a }),
                    physics,
                ),
            };
            if room == 1 {
                e.sentry = true;
                e.alert = false;
            }
            self.list.push(e);
        }
    }

    fn sentry(
        &mut self,
        physics: &mut Physics,
        group: Encounter,
        id: ActorId,
        pos: Vec3,
        yaw: f32,
    ) {
        let mut soldier = Enemy::with_brain(
            id,
            ActorKind::Trooper,
            Brain::Brawler(Default::default()),
            group,
            Home::still(pos, yaw),
            physics,
        );
        soldier.sentry = true;
        soldier.alert = false;
        self.list.push(soldier);
    }

    pub(crate) fn airfield(&mut self, physics: &mut Physics) {
        let group = Encounter::Drones;
        self.remove(group, physics);
        self.defeated[group as usize] = false;
        let id = group.first_id();
        let center = slm_level::AIRFIELD;
        for (i, (x, z)) in [(-6., -8.), (0., 9.), (11., -1.)].into_iter().enumerate() {
            let perch = center + Vec3::new(x, 7.0, z);
            let hover = center + Vec3::new(x - 7., 4.7, z * 0.6);
            let home = Home::still(perch, std::f32::consts::FRAC_PI_2).then(hover);
            let mut drone = Enemy::new(id + i as u32, ActorKind::Drone, group, home, physics);
            drone.sentry = true;
            drone.alert = false;
            self.list.push(drone);
        }
        for (i, (x, z)) in [(-12., 5.), (-9., -4.), (1., 1.), (7., -8.), (11., 6.)]
            .into_iter()
            .enumerate()
        {
            self.sentry(
                physics,
                group,
                id + 3 + i as u32,
                center + Vec3::new(x, 0., z),
                std::f32::consts::FRAC_PI_2,
            );
        }
    }

    /// Fills the arena from the first group on.
    pub fn open_arena(&mut self, drill: Drill, physics: &mut Physics) {
        self.waves = Waves::new(drill);
        self.spawn(Encounter::Arena, physics);
    }

    pub(crate) fn post_relief(&mut self, physics: &mut Physics) {
        self.post_guards(physics, Encounter::Relief, waves::relief_posts());
    }

    fn post_guards(
        &mut self,
        physics: &mut Physics,
        group: Encounter,
        posts: impl IntoIterator<Item = Home>,
    ) {
        self.remove(group, physics);
        self.defeated[group as usize] = false;
        for (i, home) in posts.into_iter().enumerate() {
            let mut guard = Enemy::with_brain(
                group.first_id() + i as u32,
                ActorKind::Trooper,
                Brain::Brawler(Default::default()),
                group,
                home,
                physics,
            );
            guard.reserve = true;
            guard.sentry = group == Encounter::Relief && i >= slm_level::forecourt::POSTS.len();
            guard.alert = false;
            guard.distracted = true;
            self.list.push(guard);
        }
    }

    /// Keep sealed courtyards quiet. Once accessible, even the flanking guards
    /// use their own line of sight before the first shout.
    pub(crate) fn watch_posts(&mut self, pistols: bool, z: f32) {
        let first_clear = self.status(Encounter::Vanguard) == Status::Defeated;
        for enemy in &mut self.list {
            if enemy.alert {
                continue;
            }
            enemy.distracted = match enemy.encounter {
                Encounter::Vanguard => z > 70.0,
                Encounter::Patrol => !first_clear || z > 28.0,
                Encounter::Drones => !pistols,
                Encounter::Relief => enemy.reserve || z > slm_level::forecourt::ENTRY,
                _ => continue,
            };
        }
    }

    pub(crate) fn relief_waiting(&self) -> bool {
        self.list.iter().any(|e| e.encounter == Encounter::Relief && e.reserve)
    }

    /// The first patrol files in from the tents while she is still near the drill.
    pub(crate) fn open_relief(&mut self) {
        self.crowd = Crowd::default();
        for enemy in &mut self.list {
            if enemy.encounter == Encounter::Relief {
                enemy.reserve = false;
            }
        }
    }

    /// The next group, if it is due.
    fn send_wave(&mut self, prey: Option<&Prey>, physics: &mut Physics, dt: f32) {
        let encounter = Encounter::Arena;
        let left = self.alive(encounter);
        for home in self.waves.next(left, prey, self.view.as_ref(), dt) {
            // Bodies of the group before may still be there.
            let taken = |id| self.list.iter().any(|e| e.id == id);
            let first = encounter.first_id();
            let id = (first..).find(|id| !taken(*id)).expect("ids do not end");
            let brain = Brain::Brawler(Default::default());
            let mut enemy =
                Enemy::with_brain(id, ActorKind::Trooper, brain, encounter, home, physics);
            enemy.alert = true;
            if prey.is_some() {
                enemy.arrive();
            }
            self.list.push(enemy);
            self.defeated[encounter as usize] = false;
        }
    }

    pub(crate) fn reset_road(&mut self, physics: &mut Physics) {
        self.remove(Encounter::Mill, physics);
        self.defeated[Encounter::Mill as usize] = false;
        self.remove(Encounter::Quarry, physics);
        self.defeated[Encounter::Quarry as usize] = false;
    }

    /// Takes an encounter out of the level without a fight.
    pub fn remove(&mut self, encounter: Encounter, physics: &mut Physics) {
        if encounter == Encounter::Quarry {
            self.quarry = Default::default();
        }
        if Encounter::Arena == encounter {
            self.waves.sent = 0;
        }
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
        for enemy in self
            .list
            .iter_mut()
            .filter(|e| e.encounter == encounter && !e.reserve)
        {
            enemy.wake(events);
        }
    }

    /// After Silver was defeated: survivors go back to their places and heal, the fallen stay
    /// down. The Warden keeps the phase it had reached.
    pub fn retry(&mut self, physics: &mut Physics) {
        if self.status(Encounter::Quarry) != Status::Defeated {
            self.remove(Encounter::Quarry, physics);
        }
        // Let the first group return when she reaches the forecourt again. Otherwise they would
        // charge all the way back to the camp checkpoint while she was getting to her feet.
        if matches!(
            self.status(Encounter::Relief),
            Status::Fighting | Status::Unaware
        ) {
            self.post_relief(physics);
        }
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
        self.list
            .iter()
            .filter(move |e| e.encounter == encounter && !e.reserve)
    }

    pub fn alive(&self, encounter: Encounter) -> usize {
        self.of(encounter).filter(|e| e.alive()).count()
    }

    pub fn status(&self, encounter: Encounter) -> Status {
        if self.of(encounter).any(|e| e.alive() && e.hostile()) {
            Status::Fighting
        } else if self.alive(encounter) > 0 {
            Status::Unaware
        } else if (encounter == Encounter::Arena && self.awaiting_wave())
            || (encounter == Encounter::Quarry && self.quarry.waiting())
        {
            // The last one is down and the next group is on its way.
            Status::Fighting
        } else if self.defeated[encounter as usize] || self.of(encounter).next().is_some() {
            // Bodies count from the very moment the last one falls.
            Status::Defeated
        } else {
            Status::Absent
        }
    }

    /// A fight has started and somebody has still to come.
    fn awaiting_wave(&self) -> bool {
        self.waves.sent > 0 && self.waves.pending()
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

    /// Whether a blow of his comes from where the player does not look.
    pub fn unseen(&self, id: ActorId) -> bool {
        self.crowd.unseen(id)
    }

    /// True once, when the last soldier of a crowd falls.
    pub fn take_victory(&mut self) -> bool {
        std::mem::take(&mut self.brawl_won)
    }

    // --- Simulation ---------------------------------------------------------------------------

    /// What the player sees. Nobody out of the picture may surprise her without a warning.
    pub fn watch(&mut self, view: ViewDir) {
        self.view = Some(view);
    }

    pub fn step(
        &mut self,
        prey: Prey,
        noises: &[Noise],
        physics: &mut Physics,
        fire: &mut Fire,
        dt: f32,
    ) {
        self.tokens.rest = (self.tokens.rest - dt).max(0.0);
        if self.quarry.waiting() && !prey.out {
            self.reinforce_quarry(prey.center, dt);
        }
        if self.awaiting_wave() && !prey.out {
            self.send_wave(Some(&prey), physics, dt);
        }
        self.crowd.step(&self.list, &prey, self.view.as_ref(), dt);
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
            enemy.chill = (enemy.chill - dt).max(0.);
            let rate = if enemy.chill <= 0. || !enemy.alive() {
                1.
            } else if matches!(enemy.kind, ActorKind::Guardian | ActorKind::Warden) {
                0.78
            } else {
                0.5
            };
            enemy.step(&mut Scene {
                dt: dt * rate,
                physics,
                prey,
                noises,
                peers: &peers,
                tokens: &mut self.tokens,
                crowd: &self.crowd,
                blows: fire.blows,
                bullets: fire.bullets,
                events: fire.events,
            });
            enemy.sync(physics);
        }
        self.pass_the_word(physics, fire.events);
        for encounter in Encounter::ALL {
            let mut group = self
                .list
                .iter()
                .filter(|e| e.encounter == encounter)
                .peekable();
            let brawl = group.peek().is_some_and(|e| e.is_brawler());
            let more = encounter == Encounter::Arena && self.awaiting_wave();
            if !more && group.peek().is_some() && !group.any(Enemy::alive) {
                let known = std::mem::replace(&mut self.defeated[encounter as usize], true);
                self.brawl_won |= brawl && !known;
            }
        }
        self.list.retain(|e| !e.vanished());
    }

    /// Troopers that found Silver call the ones in range; the ones that saw somebody fall look
    /// for the reason.
    fn pass_the_word(&mut self, physics: &Physics, events: &mut Vec<GameEvent>) {
        let calls: Vec<_> = self
            .list
            .iter_mut()
            .filter_map(|e| e.take_call().map(|clue| (e.encounter, e.pos, clue)))
            .collect();
        for (squad, from, clue) in calls {
            for enemy in &mut self.list {
                if enemy.encounter == Encounter::Quarry && enemy.reserve {
                    continue;
                }
                // Both details guard the same gate. A call can cross the camp perimeter,
                // but never pull soldiers through the seals of a different courtyard.
                let gate = |e| matches!(e, Encounter::Camp | Encounter::Relief);
                let distance = enemy.pos.distance(from);
                if (enemy.encounter == squad && distance < t::CALL_RANGE)
                    || (gate(squad) && gate(enemy.encounter) && distance < 12.0)
                {
                    enemy.hear_call(clue, events);
                }
            }
        }
        // Recheck a patrol's sightline at 4 Hz. The body, never the
        // player's current position, is the clue passed on to the squad.
        for i in 0..self.list.len() {
            let e = &self.list[i];
            if e.alive()
                || (!e.just_fell()
                    && (e.kind != ActorKind::Trooper || e.time % 0.25 >= crate::STEP))
            {
                continue;
            }
            let (squad, body, known, can_help) = (
                e.encounter,
                e.pos + Vec3::Y * 0.35,
                e.discovered,
                e.unconscious && e.time > 3.,
            );
            let hidden = slm_level::layout()
                .tall_grass
                .iter()
                .any(|p| p.cover(body.x, body.z) > 0.15);
            let mut found = known;
            let mut rescued = false;
            for enemy in &mut self.list {
                if enemy.encounter != squad || !enemy.alive() || enemy.reserve {
                    continue;
                }
                let d = enemy.pos.distance(body);
                if hidden && d > 2. {
                    continue;
                }
                if !known && enemy.witness(body, physics) {
                    found = true;
                    if squad != Encounter::Arena {
                        enemy.alarm(events);
                    }
                }
                if can_help
                    && found
                    && enemy.kind == ActorKind::Trooper
                    && d < 2.05
                    && matches!(enemy.act, Act::Free)
                    && physics.clear(enemy.eyes(), body, crate::physics::group::OPAQUE)
                {
                    rescued = true;
                    break;
                }
            }
            self.list[i].discovered = found;
            if rescued {
                self.list[i].revive(events);
            }
        }
    }
}
