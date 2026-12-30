//! Tutorial director. It watches; it never pauses, slows down or steers anything.
//!
//! Every lesson has a clock that only runs while the player stands in front of it without getting
//! anywhere. The clock climbs a ladder: an echo of the Order performs the move, then a small glyph
//! appears, then a verb and a thought of Silver. Performing the move anywhere, at any time, ends
//! its lesson for good, so whoever already knows never meets the director at all.

mod duel;
mod echo;
mod lessons;

use std::collections::BTreeSet;

use glam::{Vec2, Vec3};
use slm_core::events::{GameEvent, PropSound};
use slm_core::math::{approach, flat, yaw_of};
use slm_core::settings::HintMode;
use slm_core::ui_model::{Prompt, PromptAnchor};
use slm_core::view::{ActorView, BeamView};
use slm_level::Lesson;

pub use echo::{Echo, Pose};
pub use lessons::{LADDER, Ladder, Topic};
use lessons::{Site, glyph, hurdles, ladder, sites};

use crate::combat::PlayerActs;
use crate::enemies::{Encounter, Status};
use crate::level::Pickup;
use crate::player::State;
use crate::sim::Sim;
use crate::story::script::Cue;

/// An echo repeats its move this often.
const REPEAT: f32 = 6.0;
/// It stays at least this long after finishing, so there is something to run after.
const LINGER: f32 = 1.2;
/// Falling and coming back counts as this much hesitation.
const FALL_PENALTY: f32 = 3.0;
/// Falls in the same stretch of the collapsing bridge before the obstacle ahead gets its glyph.
const BRIDGE_FALLS: u32 = 3;
/// Metres before the obstacle where that glyph appears.
const HURDLE_SIGHT: f32 = 9.0;
/// Late blocks that are worth one perfect parry as proof that she has got it.
const BLOCKS_LEARNT: u32 = 3;
/// Metres a swing or a wall run has to carry her before it counts.
const CARRIED: f32 = 5.0;
/// Progress slower than this is not progress, m/s.
const CRAWL: f32 = 0.5;
/// Camera motion after which looking around needs no explanation, radians.
const LOOK_LEARNT: f32 = 0.5;
/// Metres walked after which moving needs no explanation.
const MOVE_LEARNT: f32 = 0.8;

#[derive(Clone, Debug)]
struct Clock {
    topic: Topic,
    /// Seconds of hesitation.
    time: f32,
    /// Furthest point reached along the level (which runs along -Z).
    best: f32,
    spoken: bool,
}

/// What would help right now.
#[derive(Clone, Copy, Debug)]
struct Need {
    topic: Topic,
    /// Nothing is happening: the clock runs.
    stalled: bool,
    anchor: PromptAnchor,
    /// The glyph only makes sense in this very moment (an incoming blow).
    now: bool,
    /// Enough has gone wrong already: no waiting for the ladder.
    at_once: bool,
}

impl Need {
    fn beside(topic: impl Into<Topic>) -> Self {
        Self {
            topic: topic.into(),
            stalled: true,
            anchor: PromptAnchor::BesidePlayer,
            now: true,
            at_once: false,
        }
    }

    fn at(self, point: Vec3) -> Self {
        Self {
            anchor: PromptAnchor::World(point),
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Shown {
    topic: Topic,
    anchor: PromptAnchor,
    word: bool,
    alpha: f32,
}

pub struct Director {
    learnt: BTreeSet<Topic>,
    sites: Vec<Site>,
    clocks: Vec<Clock>,
    echo: Option<Echo>,
    /// Seconds since the current or last echo appeared.
    since_echo: f32,
    echoes: u32,
    fulfilled: u32,
    shown: Vec<Shown>,
    looked: f32,
    walked: f32,
    /// Seconds spent crouched near somebody who has not noticed.
    sneaked: f32,
    /// Lesson of the last site she stood in, to blame a fall on.
    last_site: Option<Lesson>,
    /// A swing or a wall run that has not reached the other side yet, and where it began.
    attempt: Option<(Lesson, Vec3)>,
    /// Blows blocked late so far.
    blocks: u32,
    /// Unlike the other lessons, the defence button is explained just once.
    parry_shown: bool,
    /// Falls from the collapsing bridge in a row, and where the last one put her back.
    bridge_falls: (u32, f32),
    /// Moments for the story to comment on.
    pub cues: Vec<Cue>,
}

impl Default for Director {
    fn default() -> Self {
        Self {
            learnt: BTreeSet::new(),
            sites: Vec::new(),
            clocks: Vec::new(),
            echo: None,
            since_echo: REPEAT,
            echoes: 0,
            fulfilled: 0,
            shown: Vec::new(),
            looked: 0.0,
            walked: 0.0,
            sneaked: 0.0,
            last_site: None,
            attempt: None,
            blocks: 0,
            parry_shown: false,
            bridge_falls: (0, 0.0),
            cues: Vec::new(),
        }
    }
}

impl Director {
    pub fn new() -> Self {
        Self {
            sites: sites(),
            ..Self::default()
        }
    }

    pub fn has_learnt(&self, lesson: Lesson) -> bool {
        self.knows(lesson.into())
    }

    fn knows(&self, topic: Topic) -> bool {
        self.learnt.contains(&topic)
    }

    /// Hesitation in front of `lesson` so far, in seconds.
    pub fn hesitation(&self, lesson: Lesson) -> f32 {
        let topic = lesson.into();
        self.clocks
            .iter()
            .find(|c| c.topic == topic)
            .map_or(0.0, |c| c.time)
    }

    /// Look input of a rendered frame, in radians.
    pub fn looked(&mut self, look: Vec2) {
        self.looked += look.length();
    }

    /// Marks a lesson as learnt for good. The echo that was teaching it dissolves in approval.
    fn learn(&mut self, topic: Topic, events: &mut Vec<GameEvent>) {
        if !self.learnt.insert(topic) {
            return;
        }
        if let Some(echo) = &mut self.echo
            && echo.topic == Some(topic)
            && !echo.is_fading()
        {
            echo.fulfil();
            events.push(GameEvent::EchoFulfilled {
                pos: echo.position(),
            });
            self.fulfilled += 1;
            match self.fulfilled {
                1 => self.cues.push(Cue::FirstEcho),
                2 => self.cues.push(Cue::SecondEcho),
                _ => {}
            }
        }
    }

    /// `first` is the index of the first event of this step.
    pub fn step(&mut self, sim: &mut Sim, first: usize, dt: f32) {
        self.watch(sim, first, dt);
        let mode = sim.gameplay.hints;
        let need = self.need(sim).filter(|_| mode != HintMode::Off);
        let hesitation = need.map_or(0.0, |need| self.wait(need, sim.player.pos, dt));

        let parry = self.parry_in_mind(sim).filter(|_| mode != HintMode::Off);
        match parry {
            Some(parry) if need.is_none_or(|n| n.topic != parry.topic) => {
                let hesitation = self.wait(parry, sim.player.pos, dt);
                self.step_echo(sim, Some(parry), hesitation, dt);
            }
            _ => self.step_echo(sim, need, hesitation, dt),
        }

        let steps = need.map_or(LADDER, |n| ladder(n.topic));
        let glyph = need.filter(|n| {
            let stuck = hesitation >= steps.glyph || n.at_once;
            mode == HintMode::Adaptive && stuck && n.now
        });
        let word = hesitation >= steps.word || glyph.is_some_and(|n| n.at_once);
        // One hint at a time: a new one does not wait for the old one to fade.
        if let Some(need) = glyph {
            self.shown.retain(|s| s.topic == need.topic);
        }
        let immediate = |topic| {
            matches!(
                topic,
                Topic::Lesson(Lesson::Parry | Lesson::Dodge) | Topic::Counter
            )
        };
        for shown in &mut self.shown {
            let wanted = glyph.is_some_and(|n| n.topic == shown.topic);
            let target = f32::from(u8::from(wanted));
            shown.alpha = if immediate(shown.topic) {
                target
            } else {
                approach(shown.alpha, target, dt / 0.25)
            };
        }
        self.shown.retain(|s| s.alpha > 0.0);
        if let Some(need) = glyph {
            self.parry_shown |= matches!(need.topic, Topic::Lesson(Lesson::Parry) | Topic::Counter);
            match self.shown.iter_mut().find(|s| s.topic == need.topic) {
                Some(shown) => {
                    (shown.anchor, shown.word) = (need.anchor, word);
                }
                None => self.shown.push(Shown {
                    topic: need.topic,
                    anchor: need.anchor,
                    word,
                    alpha: if immediate(need.topic) {
                        1.0
                    } else {
                        dt / 0.25
                    },
                }),
            }
            let clock = self.clock(need.topic, sim.player.pos.z);
            if word && !clock.spoken && need.topic != Topic::Lesson(Lesson::Parry) {
                clock.spoken = true;
                match need.topic {
                    Topic::Lesson(lesson) => self.cues.push(Cue::Stuck(lesson)),
                    Topic::TearShield => self.cues.push(Cue::StuckOnShield),
                    Topic::LockOn
                    | Topic::Chain
                    | Topic::Counter
                    | Topic::Throw
                    | Topic::TwinAltar => {}
                }
            }
        }
    }

    /// Recognises moves, wherever they are performed.
    fn watch(&mut self, sim: &mut Sim, first: usize, dt: f32) {
        let mut done = Vec::new();
        match sim.player.state {
            State::Vault(_) => done.push(Lesson::Vault),
            State::Slide(_) => done.push(Lesson::Slide),
            State::WallRun(_) => self.attempts(Lesson::WallRun, sim.player.pos),
            State::Climb(_) => done.push(Lesson::Climb),
            State::Swing(_) => self.attempts(Lesson::Swing, sim.player.pos),
            State::Zip(_) => done.push(Lesson::Zip),
            State::Dive { deliberate: true } => done.push(Lesson::Dive),
            State::Ground if sim.controls.stick != Vec2::ZERO => {
                self.walked += sim.player.speed() * dt;
            }
            _ => {}
        }
        // Crossing the yard during combat is not hesitation at the ring.
        // Start fresh if she leaves the gate and returns after the fight.
        if let Some(clock) = self
            .clocks
            .iter_mut()
            .find(|c| c.topic == Topic::Lesson(Lesson::Pull))
            && !self
                .sites
                .iter()
                .any(|s| s.lesson == Lesson::Pull && s.zone.contains(sim.player.pos))
        {
            clock.time = 0.0;
            clock.best = sim.player.pos.z;
        }
        let acts = sim.combat.acts;
        if matches!(sim.player.state, State::Leap(_)) {
            self.learn(Topic::Chain, &mut sim.events);
        }
        if acts.contains(PlayerActs::COUNTER) {
            self.learn(Topic::Counter, &mut sim.events);
        }
        if acts.contains(PlayerActs::THROW) {
            self.learn(Topic::Throw, &mut sim.events);
        }
        for (act, lesson) in [
            (PlayerActs::TAKE_WEAPONS, Lesson::TakeWeapons),
            (PlayerActs::PARRY_PERFECT, Lesson::Parry),
            (PlayerActs::DODGE_OK, Lesson::Dodge),
            (PlayerActs::LAUNCH_OK, Lesson::Launcher),
            (PlayerActs::SHOOT, Lesson::Pistols),
            (PlayerActs::STEALTH_KILL, Lesson::Stealth),
            (PlayerActs::HEAL, Lesson::Heal),
        ] {
            if acts.intersects(act) {
                done.push(lesson);
            }
        }
        // The same button sprints: only a dodge away from somebody's blow says anything.
        let threat = sim
            .enemies
            .next_contact()
            .is_some_and(|(_, t)| t < duel::WINDUP);
        if acts.contains(PlayerActs::DODGE) && threat {
            done.push(Lesson::Dodge);
        }
        if acts.contains(PlayerActs::PARRY_OK) {
            self.blocks += 1;
            if self.blocks >= BLOCKS_LEARNT {
                done.push(Lesson::Parry);
            }
        }
        let z = sim.player.pos.z;
        if acts.contains(PlayerActs::GUARD_FAILED) && !self.has_learnt(Lesson::Dodge) {
            // She did what she was taught and it was wrong: say so now, not at the third time.
            let clock = self.clock(Lesson::Dodge.into(), z);
            clock.time += FALL_PENALTY;
            if !std::mem::replace(&mut clock.spoken, true) {
                self.cues.push(Cue::Stuck(Lesson::Dodge));
            }
        }
        if sim.combat.lock.is_some() {
            self.learn(Topic::LockOn, &mut sim.events);
        }
        // The shield takes several pulls; whoever has given one knows what to do.
        let pulls = acts.contains(PlayerActs::GRAPPLE_FOE)
            && duel::opponent(sim).is_some_and(|foe| foe.shield);
        if pulls || acts.contains(PlayerActs::SHIELD_TEAR) {
            self.learn(Topic::TearShield, &mut sim.events);
        }
        if self.sneaks(sim, dt) {
            done.push(Lesson::Stealth);
        }
        let mut fell = false;
        for event in &sim.events[first..] {
            match event {
                GameEvent::Jump { .. } => done.push(Lesson::Jump),
                GameEvent::MeleeHit { .. } | GameEvent::SwordSwing { combo: 1.., .. } => {
                    done.push(Lesson::LightCombo)
                }
                GameEvent::PlayerRespawn { .. } => fell = true,
                GameEvent::Prop {
                    sound: PropSound::GateGrind,
                    ..
                } => done.push(Lesson::Pull),
                _ => {}
            }
        }
        if fell {
            self.attempt = None;
            if sim.level.escape_time().is_some() {
                let (falls, z) = self.bridge_falls;
                let back = sim.player.pos.z;
                let again = (back - z).abs() < 3.0;
                self.bridge_falls = (if again { falls + 1 } else { 1 }, back);
            }
        }
        let steady = sim.player.grounded() && !sim.rescue.active();
        if let Some((lesson, start)) = self.attempt.filter(|_| steady) {
            // Only what takes her somewhere is a move she knows.
            self.attempt = None;
            if flat(sim.player.pos - start).length() > CARRIED {
                done.push(lesson);
            }
        }
        if self.walked > MOVE_LEARNT {
            done.push(Lesson::Move);
        }
        if self.looked > LOOK_LEARNT {
            done.push(Lesson::Look);
        }
        for lesson in done {
            self.learn(lesson.into(), &mut sim.events);
        }
        if let Some(lesson) = self.last_site.filter(|l| fell && !self.has_learnt(*l)) {
            self.clock(lesson.into(), f32::INFINITY).time += FALL_PENALTY;
        }
    }

    fn attempts(&mut self, lesson: Lesson, feet: Vec3) {
        if self.attempt.is_none_or(|(l, _)| l != lesson) {
            self.attempt = Some((lesson, feet));
        }
    }

    /// The glyph of the obstacle that keeps throwing her off the bridge.
    fn hurdle(&self, sim: &Sim) -> Option<Need> {
        let z = sim.player.pos.z;
        if sim.level.escape_time().is_none() || self.bridge_falls.0 < BRIDGE_FALLS {
            return None;
        }
        let ahead = hurdles()
            .into_iter()
            .find(|h| (h.until..h.from).contains(&z) && z - h.anchor.z < HURDLE_SIGHT)?;
        Some(Need {
            at_once: true,
            ..Need::beside(ahead.lesson).at(ahead.anchor)
        })
    }

    /// The one thing worth helping with at this moment.
    fn need(&mut self, sim: &mut Sim) -> Option<Need> {
        if !sim.has_begun() || matches!(sim.player.state, State::Wake { .. }) {
            return None;
        }
        let feet = sim.player.pos;
        let open = |lesson| !self.has_learnt(lesson);
        let threat = sim
            .enemies
            .next_contact()
            .is_some_and(|(_, t)| t < duel::WINDUP);
        let hurt = (0.0..0.45).contains(&sim.player.health) && sim.player.vials > 0;
        if open(Lesson::Heal) && hurt && !threat {
            return Some(Need::beside(Lesson::Heal));
        }
        // The way out of a fight is worth knowing in the middle of it.
        let gate = |s: &Site| s.lesson == Lesson::Pull && s.zone.contains(feet);
        let duelling = duel::opponent(sim).and_then(|foe| foe.contact_in());
        let answering = duelling.is_some_and(|t| t < duel::WINDUP);
        let at_gate = open(Lesson::Pull) && !answering && self.sites.iter().any(gate);
        // Keep the escape visible to somebody stuck by the door. While chaining hits,
        // the same button is for throws and the gate's clock must not advance.
        if [Encounter::Vanguard, Encounter::Patrol]
            .iter()
            .any(|&e| sim.enemies.status(e) == Status::Fighting)
        {
            if threat {
                return self.relief(sim);
            }
            return open(Lesson::LightCombo).then(|| Need::beside(Lesson::LightCombo));
        }
        if sim.enemies.status(Encounter::Relief) == Status::Fighting
            && (!at_gate || sim.player.flow.links() > 0)
        {
            return self.relief(sim);
        }
        if !at_gate && let Some(need) = self.fight(sim) {
            return Some(need);
        }
        if let Some(need) = self.hurdle(sim) {
            return Some(need);
        }
        if open(Lesson::Dive) && matches!(sim.player.state, State::Swim) {
            let relic = slm_level::layout().relic;
            let left = sim
                .world
                .query_mut::<&Pickup>()
                .into_iter()
                .any(|p| *p == Pickup::Relic);
            let close = flat(relic - feet).length() < 9.0;
            return (left && close).then_some(Need::beside(Lesson::Dive));
        }
        if sim.combat.fighting && !at_gate {
            return None;
        }
        let site = self.sites.iter().find(|s| {
            open(s.lesson) && feet.z > s.done_z && s.zone.contains(feet)
                // Somebody who has not moved yet has more urgent questions than the camera.
                && (s.lesson != Lesson::Look || !open(Lesson::Move))
        })?;
        let lesson = site.lesson;
        let need = Need {
            topic: lesson.into(),
            stalled: false,
            anchor: site.anchor,
            now: true,
            at_once: false,
        };
        self.last_site = Some(lesson);
        Some(need)
    }

    fn clock(&mut self, topic: Topic, z: f32) -> &mut Clock {
        let index = self
            .clocks
            .iter()
            .position(|c| c.topic == topic)
            .unwrap_or_else(|| {
                self.clocks.push(Clock {
                    topic,
                    time: 0.0,
                    best: z,
                    spoken: false,
                });
                self.clocks.len() - 1
            });
        &mut self.clocks[index]
    }

    /// Runs the clock of `need` unless the player is getting somewhere.
    fn wait(&mut self, need: Need, feet: Vec3, dt: f32) -> f32 {
        let clock = self.clock(need.topic, feet.z);
        let advancing = clock.best - feet.z > CRAWL * dt;
        clock.best = clock.best.min(feet.z);
        if need.stalled || !advancing {
            clock.time += dt;
        }
        clock.time
    }

    fn step_echo(&mut self, sim: &mut Sim, need: Option<Need>, hesitation: f32, dt: f32) {
        self.since_echo += dt;
        if let Some(mut echo) = self.echo.take() {
            let wanted = need.is_some_and(|n| Some(n.topic) == echo.topic);
            if echo.topic == Some(Lesson::Parry.into()) {
                self.accompany(sim, &mut echo, wanted, dt);
            }
            echo.step(sim, dt);
            let rested = echo.is_waiting() && echo.waited() > LINGER;
            if rested && (!wanted || self.since_echo > REPEAT - 0.8) {
                echo.fade();
            }
            self.echo = Some(echo).filter(|e| !e.is_gone());
        }
        let Some(need) = need.filter(|n| hesitation >= ladder(n.topic).echo && self.echo.is_none())
        else {
            return;
        };
        let Topic::Lesson(lesson) = need.topic else {
            return;
        };
        if self.since_echo < REPEAT && self.echoes > 0 {
            return;
        }
        let silver = sim.player.pos;
        let number = self.echoes;
        let pose = |pose, spot: Vec3, target: Vec3| {
            let yaw = yaw_of(flat(target - spot));
            Some(Echo::pose(pose, Some(need.topic), spot, yaw, number))
        };
        let echo = match lesson {
            Lesson::Pull => {
                let spot = clear_of(Vec3::new(2.4, 4.0, -175.0), silver);
                pose(Pose::Pull, spot, slm_level::layout().gate_ring)
            }
            Lesson::Parry => duel::opponent(sim)
                .and_then(|foe| pose(Pose::Guard, echo::beside(silver, foe.pos), foe.pos)),
            _ => Echo::perform(lesson, number),
        };
        if let Some(echo) = echo {
            self.echo = Some(echo);
            self.echoes += 1;
            self.since_echo = 0.0;
            self.cues.push(Cue::Echo(lesson));
        }
    }

    pub fn prompts(&self, style: slm_core::view::CombatStyle) -> Vec<Prompt> {
        self.shown
            .iter()
            .map(|shown| {
                let (glyph, label) = glyph(shown.topic, style);
                Prompt {
                    id: shown.topic.id(),
                    anchor: shown.anchor,
                    glyph,
                    label: shown.word.then_some(label),
                    alpha: shown.alpha,
                    ring: None,
                }
            })
            .collect()
    }

    pub fn actors(&self, silver: Vec3) -> impl Iterator<Item = ActorView> + '_ {
        self.echo.iter().map(move |e| e.view(silver))
    }

    pub fn beams(&self) -> impl Iterator<Item = BeamView> + '_ {
        self.echo.iter().filter_map(Echo::beam)
    }
}

/// `spot`, or a step to its right when Silver is standing there.
fn clear_of(spot: Vec3, silver: Vec3) -> Vec3 {
    if flat(spot - silver).length() < 1.4 {
        spot + Vec3::X * 1.8
    } else {
        spot
    }
}
