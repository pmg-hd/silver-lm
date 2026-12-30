//! The story of the prologue: a set of moments that react to where Silver is and what happened.
//!
//! Nothing here blocks. A moment starts when its conditions hold, whatever the order in which the
//! player gets there, and all of it runs while Silver keeps moving. State that matters (who is
//! awake, which way is open) is derived from the world every step instead of being remembered, so
//! dying, restarting or skipping ahead can never leave a door closed for good.

mod battles;
mod escape;
pub mod script;
mod voice;

use std::collections::BTreeSet;

use glam::Vec3;
use slm_core::events::{GameEvent, PropSound};
use slm_core::math::{damp, flat, smoothstep, yaw_of};
use slm_core::ui_model::{Card, Subtitle};
use slm_core::view::ActorView;
use slm_level::{CheckpointId, DynamicId};

use crate::camera::Shot;
use crate::director::{Echo, Pose};
use crate::player::State;
use crate::sim::Sim;
use battles::Battles;
use escape::{Blast, Escape};
use script::Cue;
use voice::Voice;

/// Ids of the echoes that belong to the story, above those of the tutorial director.
const FIRST_ECHO: u32 = 0x1000_0000;
/// Seconds between the first beep and the explosion. Soren is a precise man.
const COUNTDOWN: f32 = 10.0;

/// One-off moments, in the order in which the level meets them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Moment {
    Wake,
    Sanctum,
    Vista,
    Flicker,
    Chasm,
    Garden,
    Shrine,
    GuardianFalls,
    DronesFall,
    CampFalls,
    ReliefArrives,
    ReliefFalls,
    Gate,
    Hall,
    WardenFalls,
    Blast,
    BridgeSwing,
    Tower,
    Finale,
}

impl Moment {
    const ALL: [Moment; 19] = [
        Moment::Wake,
        Moment::Sanctum,
        Moment::Vista,
        Moment::Flicker,
        Moment::Chasm,
        Moment::Garden,
        Moment::Shrine,
        Moment::GuardianFalls,
        Moment::DronesFall,
        Moment::CampFalls,
        Moment::ReliefArrives,
        Moment::ReliefFalls,
        Moment::Gate,
        Moment::Hall,
        Moment::WardenFalls,
        Moment::Blast,
        Moment::BridgeSwing,
        Moment::Tower,
        Moment::Finale,
    ];
}

/// The first moment still ahead when the player starts from a checkpoint.
fn first_after(id: CheckpointId) -> Moment {
    match id {
        CheckpointId::Pod => Moment::Sanctum,
        CheckpointId::Arcade | CheckpointId::Causeway | CheckpointId::SlideSlab => Moment::Vista,
        CheckpointId::WallRunExit | CheckpointId::UpperTerrace => Moment::Chasm,
        CheckpointId::GardenEdge => Moment::Garden,
        CheckpointId::Rampart | CheckpointId::Armoury | CheckpointId::Shrine => Moment::Shrine,
        CheckpointId::Camp => Moment::CampFalls,
        CheckpointId::Hall => Moment::Hall,
        CheckpointId::EscapeStart | CheckpointId::EscapeMiddle => Moment::BridgeSwing,
        CheckpointId::EscapeSwing => Moment::Tower,
        CheckpointId::Aqueduct | CheckpointId::Quarry | CheckpointId::Mill | CheckpointId::Aurelia => Moment::Finale,
    }
}

struct Title {
    title: &'static str,
    subtitle: &'static str,
    time: f32,
    duration: f32,
}

/// Shake of the ground that makes the Meridian flicker.
struct Tremor {
    time: f32,
    length: f32,
    strength: f32,
}

#[derive(Default)]
pub struct Story {
    voice: Voice,
    told: BTreeSet<Moment>,
    title: Option<Title>,
    tremor: Option<Tremor>,
    /// Echoes that remember something, with no lesson to teach.
    echoes: Vec<Echo>,
    echo_count: u32,
    /// Time since the first charge beeped.
    countdown: Option<f32>,
    blast: Option<Blast>,
    escape: Option<Escape>,
    battles: Battles,
    /// She was beaten, not just clumsy, and is not back on her feet yet.
    beaten: bool,
    /// 0..1 cinematic bars.
    letterbox: f32,
    /// Slow part of the fracture, without tremors.
    fracture: f32,
    clock: f32,
    pub(crate) departure: Option<f32>,
    finished: bool,
}

impl Story {
    /// `first` is the index of the first event of this step.
    pub fn step(&mut self, sim: &mut Sim, first: usize, dt: f32) {
        self.clock += dt;
        if sim.has_begun() && !self.finished {
            self.listen(sim, first);
            self.places(sim);
            self.battles(sim, first, dt);
            self.escape(sim, dt);
            self.finale(sim, dt);
        }
        self.letterbox = damp(self.letterbox, self.staging(), 2.5, dt);
        self.memories(sim, dt);
        self.sky(sim, dt);
        if let Some(title) = &mut self.title {
            title.time += dt;
            if title.time >= title.duration {
                if title.title == "card.final" {
                    self.departure = Some(0.0);
                    self.voice.cue(Cue::Departure);
                }
                self.title = None;
            }
        }
        self.voice.step(&mut sim.events, dt);
    }

    /// True the first time only.
    fn once(&mut self, moment: Moment) -> bool {
        self.told.insert(moment)
    }

    fn show(&mut self, title: &'static str, subtitle: &'static str, duration: f32) {
        self.title = Some(Title {
            title,
            subtitle,
            time: 0.0,
            duration,
        });
    }

    fn shake(&mut self, strength: f32, length: f32, events: &mut Vec<GameEvent>) {
        self.tremor = Some(Tremor {
            time: 0.0,
            length,
            strength,
        });
        events.push(GameEvent::Quake {
            strength: strength * 0.6,
            seconds: length,
        });
    }

    /// The player starts from a checkpoint (debugging, or a restart after the story moved on).
    pub fn start_from(&mut self, id: CheckpointId) {
        self.departure = None;
        self.finished = id.on_road();
        let next = first_after(id);
        self.told
            .extend(Moment::ALL.into_iter().filter(|m| *m < next));
        if next > Moment::WardenFalls {
            self.skip_soren();
        }
        self.voice.hush();
        self.title = None;
    }

    // --- Moments ------------------------------------------------------------------------------

    /// Things worth a remark.
    fn listen(&mut self, sim: &mut Sim, first: usize) {
        for cue in sim.director.cues.drain(..) {
            self.voice.cue(cue);
        }
        let escaping = sim.level.escape_time().is_some();
        let mut fell = false;
        for event in &sim.events[first..] {
            match event {
                GameEvent::PlayerDown { .. } => self.beaten = true,
                GameEvent::PlayerRespawn { .. } => fell = true,
                GameEvent::Parry { perfect: true, .. } => {
                    self.voice.cue(Cue::PerfectParry);
                }
                GameEvent::Dodge { perfect: true, .. } => {
                    self.voice.cue(Cue::PerfectDodge);
                }
                GameEvent::PlayerHurt { .. } if (0.01..0.35).contains(&sim.player.health) => {
                    self.voice.cue(Cue::Hurt);
                }
                GameEvent::WaterExit { .. } => {
                    self.voice.cue(Cue::Soaked);
                }
                GameEvent::PickupRelic { .. } => {
                    self.voice.cue(Cue::Relic);
                }
                GameEvent::Prop {
                    sound: PropSound::GateGrind,
                    ..
                } => {
                    self.voice.cue(Cue::GateOpens);
                }
                _ => {}
            }
        }
        if fell {
            self.voice.cue(match std::mem::take(&mut self.beaten) {
                true => Cue::Defeat,
                false if escaping => Cue::BridgeFall,
                false => Cue::Fall,
            });
            if let Some(escape) = &mut self.escape {
                let falls = escape.restart(sim.player.pos);
                sim.level.ease_bridge(0.12 * (falls - 1).min(5) as f32);
            }
        }
        if sim.player.health > 0.0 {
            self.beaten = false;
        }
        let breathing = !matches!(sim.player.state, State::Dive { .. });
        if breathing && self.voice.has_told(Cue::Relic) {
            self.voice.cue(Cue::RelicAnswer);
        }
    }

    /// Moments tied to a place of the level.
    fn places(&mut self, sim: &mut Sim) {
        let feet = sim.player.pos;
        let layout = slm_level::layout();
        let awake = !matches!(sim.player.state, State::Wake { .. });
        if self.once(Moment::Wake) {
            self.voice.cue(Cue::Wake);
        }
        let walked = flat(feet - layout.player_start).length();
        if awake && walked > 2.5 && self.once(Moment::Sanctum) {
            self.voice.cue(Cue::Sanctum);
        }
        if feet.z < -23.0 && self.once(Moment::Vista) {
            self.show("card.vista", "card.vista.subtitle", 5.0);
            self.voice.cue(Cue::Vista);
        }
        let calm = !self.voice.pending(Cue::Vista) && self.title.is_none();
        if feet.z < -30.0 && calm && self.once(Moment::Flicker) {
            self.shake(0.5, 1.9, &mut sim.events);
            self.voice.cue(Cue::Flicker);
        }
        if feet.z < slm_level::causeway::LEDGE - 2.5 && self.once(Moment::Chasm) {
            self.voice.cue(Cue::Chasm);
        }
        if feet.z < -105.0 && sim.player.grounded() && self.once(Moment::Garden) {
            self.voice.cue(Cue::Garden);
        }
        if feet.x.abs() < 18. && feet.z < -186.0 && self.once(Moment::Hall) {
            self.voice.cue(Cue::Hall);
        }
    }

    /// Two sisters remember the day they hid the weapons, until Silver walks into the memory.
    fn memories(&mut self, sim: &mut Sim, dt: f32) {
        let feet = sim.player.pos;
        let altar = slm_level::layout().altar;
        let distance = flat(feet - altar).length();
        let floor = Vec3::new(altar.x, 3.0, altar.z);
        if distance < 26.0 && sim.level.sword_in_altar && self.once(Moment::Shrine) {
            for side in [-1.0, 1.0] {
                let spot = floor + Vec3::new(1.55 * side, 0.0, 0.25);
                self.remember(Pose::Talk, spot, yaw_of(floor - spot));
            }
        }
        if !self.echoes.is_empty() && sim.finale.is_none() {
            if distance < 11.0 {
                self.voice.cue(Cue::ShrineEcho);
            }
            let heard = self.voice.has_told(Cue::ShrineEcho);
            if distance < 2.7 || heard || !sim.level.sword_in_altar {
                self.echoes.iter_mut().for_each(Echo::fade);
            }
        }
        for echo in &mut self.echoes {
            echo.step(sim, dt);
        }
        self.echoes.retain(|e| !e.is_gone());
    }

    fn remember(&mut self, pose: Pose, position: Vec3, yaw: f32) {
        let number = FIRST_ECHO + self.echo_count;
        self.echo_count += 1;
        self.echoes
            .push(Echo::pose(pose, None, position, yaw, number));
    }

    // --- The bridge ---------------------------------------------------------------------------

    fn escape(&mut self, sim: &mut Sim, dt: f32) {
        let feet = sim.player.pos;
        if let Some(t) = &mut self.countdown {
            let before = *t;
            *t += dt;
            let interval = beep_interval(*t);
            if before == 0.0 || (before / interval).floor() < (*t / interval).floor() {
                for &pos in &slm_level::layout().charges {
                    sim.events.push(GameEvent::Prop {
                        pos,
                        sound: PropSound::ChargeBeep,
                    });
                }
            }
            // Whoever is already past the charges does not have to wait for them.
            if *t >= COUNTDOWN || feet.z < -239.0 {
                self.countdown = None;
                self.blast = Some(Blast::new());
                sim.level.start_escape(&mut sim.events);
            }
        }
        if let Some(blast) = &mut self.blast {
            blast.step(&mut sim.events, dt);
        }
        if sim.level.escape_time().is_none() {
            return;
        }
        sim.level.charges_armed = false;
        if self.once(Moment::Blast) {
            self.shake(1.0, 2.4, &mut sim.events);
            self.voice.cue(Cue::Collapse);
        }
        let pace = -sim.player.vel.z;
        self.escape.get_or_insert_with(Escape::new).step(
            feet,
            pace.max(0.0),
            &mut sim.level,
            &mut sim.events,
            dt,
        );
        if feet.z < -286.0 && self.once(Moment::BridgeSwing) {
            self.voice.cue(Cue::BridgeSwing);
        }
        if feet.z < -311.0 && sim.player.grounded() && self.once(Moment::Tower) {
            self.voice.cue(Cue::Tower);
        }
    }

    /// Arms the charges at the temple exit and opens the way out.
    fn arm_charges(&mut self, sim: &mut Sim) {
        sim.level.charges_armed = true;
        sim.level
            .set_barrier(DynamicId::ArenaExit, false, &mut sim.events);
        self.countdown = Some(0.0);
    }

    // --- The end ------------------------------------------------------------------------------

    /// Silver's mark between the echoes, clear of the balustrade.
    pub(crate) const BALCONY_MARK: Vec3 = Vec3::new(0.4, 12.0, -345.8);

    fn finale(&mut self, sim: &mut Sim, dt: f32) {
        let Some(time) = sim.finale else {
            return;
        };
        let layout = slm_level::layout();
        if self.once(Moment::Finale) {
            self.voice.cue(Cue::Finale);
            let floor = layout.finale.min.y + 1.0;
            for (x, z) in [(-3.7, -345.9), (-1.9, -346.4), (3.2, -346.2)] {
                let spot = Vec3::new(x, floor, z);
                self.remember(
                    Pose::Wait(layout.aurelia),
                    spot,
                    yaw_of(layout.aurelia - spot),
                );
            }
            let eye = Vec3::new(-1.2, floor + 2.7, -335.6);
            sim.camera.play_shot(Shot {
                eye,
                target: eye + (layout.aurelia - eye).normalize() * 40.0,
                fov_y: 0.72,
                blend_in: 4.0,
                hold: 600.0,
                blend_out: 1.0,
            });
        }
        if let Some(t) = self.departure {
            self.departure = Some(t + dt);
            self.follow_descent(sim, t);
            return;
        }
        let said = !self.voice.pending(Cue::Finale);
        if said && time > 5.0 && self.title.is_none() && !self.finished {
            self.show("card.final", "card.final.subtitle", 9.0);
        }
    }

    /// Move from the title composition to a chase shot. Track the simulated
    /// body so the camera follows the actual pendulum and touchdown.
    fn follow_descent(&mut self, sim: &mut Sim, t: f32) {
        if t == 0.0 {
            self.echoes.iter_mut().for_each(Echo::fade);
            sim.camera.snap(&sim.physics, sim.player.pos, Some(0.0));
        }
        let p = sim.player.pos;
        let start = Vec3::new(-1.2, 14.7, -335.6);
        let pull = smoothstep(0.0, 2.9, t);
        let dive = smoothstep(-348.0, -357.0, p.z);
        let home = smoothstep(-363.0, -382.0, p.z);
        let offset = Vec3::new(-1.2, 2.4, 4.3)
            .lerp(Vec3::new(-5.0, 4.2, 4.1), dive)
            .lerp(Vec3::new(0.5, 2.5, 4.4), home);
        let eye = start.lerp(p + offset, pull);
        let aim = (slm_level::layout().aurelia - start)
            .normalize()
            .lerp((p + Vec3::Y - eye).normalize(), pull);
        if sim.level.checkpoint != CheckpointId::Aqueduct {
            sim.camera.play_shot(Shot {
                eye,
                target: eye + aim,
                fov_y: 0.72 + pull * 0.23 + dive * (1.0 - home) * 0.18,
                blend_in: 0.0,
                hold: 0.0,
                blend_out: 0.48,
            });
        } else if matches!(sim.player.state, State::Ground) {
            self.finished = true;
            self.departure = None;
            self.escape = None;
            sim.finale = None;
            sim.controls.flush();
            sim.controls.pause();
            self.show("card.chapter", "card.road", 4.5);
        }
    }

    /// The prologue is complete once Silver recovers control on the aqueduct.
    pub fn finished(&self) -> bool {
        self.finished
    }

    // --- Mood ---------------------------------------------------------------------------------

    /// The fracture grows along the level; tremors make it flare up for a moment.
    fn sky(&mut self, sim: &mut Sim, dt: f32) {
        let z = sim.player.pos.z;
        let target = if sim.finale.is_some() || self.finished {
            0.5
        } else if let Some(t) = sim.level.escape_time() {
            let way = smoothstep(-235.0, -330.0, z);
            (0.45 + 0.35 * way + 0.02 * t.min(10.0)).min(1.0)
        } else if self.countdown.is_some() {
            0.4
        } else {
            0.05 * smoothstep(-22.0, -110.0, z) + 0.12 * smoothstep(-110.0, -215.0, z)
        };
        self.fracture = damp(self.fracture, target, 0.9, dt);
        let mut flare = 0.0;
        if let Some(tremor) = &mut self.tremor {
            tremor.time += dt;
            let k = tremor.time / tremor.length;
            if k >= 1.0 {
                self.tremor = None;
            } else {
                // Irregular, like a lamp with a bad contact.
                let t = tremor.time;
                let lamp = 0.5 + 0.5 * (t * 23.0).sin() * (t * 9.7 + 1.0).sin();
                flare = tremor.strength * lamp * smoothstep(0.0, 0.12, k) * (1.0 - k);
            }
        }
        sim.atmosphere.fracture = (self.fracture + flare).min(1.0);
    }

    // --- Pictures -----------------------------------------------------------------------------

    pub fn subtitle(&self) -> Option<Subtitle> {
        self.voice.subtitle()
    }

    /// Seconds since the last conversation ended; zero during one.
    pub fn quiet_for(&self) -> f32 {
        self.voice.quiet_for()
    }

    pub fn letterbox(&self) -> f32 {
        if self.letterbox < 0.005 {
            0.0
        } else {
            self.letterbox
        }
    }

    pub fn card(&self) -> Option<Card> {
        self.title.as_ref().map(|t| Card {
            title_key: t.title,
            subtitle_key: Some(t.subtitle),
            time: t.time,
            duration: t.duration,
        })
    }

    pub fn actors(&self, silver: Vec3) -> impl Iterator<Item = ActorView> + '_ {
        self.echoes.iter().map(move |e| e.view(silver))
    }
}

/// Seconds between beeps, shorter and shorter.
fn beep_interval(time: f32) -> f32 {
    match time {
        t if t < 4.0 => 1.0,
        t if t < 7.0 => 0.5,
        t if t < 9.0 => 0.25,
        _ => 0.125,
    }
}
