//! Game-thread half: decides which sounds an event makes, with enough chance that nothing is
//! heard twice the same way.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::JoinHandle;

use glam::Vec3;
use slm_core::audio::{AudioState, MusicArea, UiSound};
use slm_core::events::{Footfall, GameEvent, Impact, PropSound, Rub, Slider, SurfaceKind, Thing};
use slm_core::settings::AudioSettings;
use slm_core::ui_model::Speaker;
use slm_core::view::{ActorKind, Piece};

use crate::friction::{Rubber, Rubbing};
use crate::physical::{Blow, Sounding, contact_time};
use crate::ring::Sender;
use crate::score::stingers::Cue;
use crate::sfx::Sfx;
use crate::shared::Shared;
use crate::voices::{Command, Place, Shot};

/// Perfect parries this close together climb the theme.
const CHAIN_SECS: f32 = 3.5;
/// Checkpoints closer together than this share one chime.
const CHIME_SECS: f32 = 12.0;
/// Pause between examples of the effects volume.
const SAMPLE_SECS: f32 = 0.35;
/// Landings up to this are part of a move and make no more noise than a careful step.
const SOFT_LANDING: f32 = 0.06;
/// Head of the theme, in semitones above the ring of the first parry.
const CHAIN: [f32; 6] = [0.0, 2.0, 7.0, 9.0, 12.0, 14.0];

/// Background work that renders effects and score.
pub(crate) struct Loader {
    pub thread: Option<JoinHandle<()>>,
    pub abandon: Arc<AtomicBool>,
}

impl Drop for Loader {
    fn drop(&mut self) {
        self.abandon.store(true, Relaxed);
    }
}

/// Forwards the game to the audio thread. Lives on the game thread.
pub struct AudioControl {
    shared: Arc<Shared>,
    outbox: Sender,
    loader: Loader,
    rng: u32,
    /// Last variant used of every sound.
    last: Vec<u8>,
    state: AudioState,
    chain: usize,
    since_perfect: f32,
    since_chime: f32,
    since_sample: f32,
    effects_volume: f32,
    voice_volume: f32,
    /// The strongest vocal reaction requested this frame, e.g. a plunge over its landing.
    pending_effort: Option<Ask>,
    last_effort: Option<Sfx>,
    since_effort: f32,
    cry_rest: f32,
    submerged: bool,
    /// Seconds until the place makes a small sound of its own.
    next_life: f32,
    /// What was sliding in the last frame.
    rubbing: Vec<Rubbing>,
}

/// A sound about to be sent, with the usual amount of chance.
struct Ask {
    sfx: Sfx,
    place: Place,
    gain: f32,
    pitch: f32,
    delay: f32,
    hold: f32,
    /// How far pitch and level may stray.
    loose: f32,
}

fn at(sfx: Sfx, pos: Vec3) -> Ask {
    Ask {
        sfx,
        place: Place::At(pos),
        gain: 1.0,
        pitch: 1.0,
        delay: 0.0,
        hold: 0.0,
        loose: 1.0,
    }
}

fn inside(sfx: Sfx) -> Ask {
    Ask {
        place: Place::Nowhere,
        ..at(sfx, Vec3::ZERO)
    }
}

impl Ask {
    fn gain(self, gain: f32) -> Self {
        Self { gain, ..self }
    }

    fn pitch(self, pitch: f32) -> Self {
        Self { pitch, ..self }
    }

    fn after(self, delay: f32) -> Self {
        Self { delay, ..self }
    }

    /// Sustains a loop, moving along with the listener.
    fn held(self, hold: f32) -> Self {
        let place = match self.place {
            Place::At(p) => Place::With(p),
            other => other,
        };
        Self {
            hold,
            place,
            ..self
        }
    }

    /// Cues the player must recognise, and anything tuned, stay the way they are.
    fn exact(self) -> Self {
        Self { loose: 0.0, ..self }
    }
}

impl AudioControl {
    pub(crate) fn new(
        shared: Arc<Shared>,
        outbox: Sender,
        loader: Loader,
        settings: &AudioSettings,
    ) -> Self {
        Self {
            effects_volume: settings.effects,
            voice_volume: settings.voice,
            pending_effort: None,
            last_effort: None,
            since_effort: f32::INFINITY,
            cry_rest: 0.0,
            submerged: false,
            since_sample: f32::INFINITY,
            shared,
            outbox,
            loader,
            rng: 0x5117_BE4D,
            last: vec![u8::MAX; Sfx::ALL.len()],
            state: AudioState::default(),
            chain: 0,
            since_perfect: f32::INFINITY,
            since_chime: f32::INFINITY,
            next_life: 3.0,
            rubbing: Vec::new(),
        }
    }

    /// Blocks until every effect and the whole score are rendered. Only offline captures need this:
    /// during play sounds join by themselves as soon as they are ready.
    pub fn wait_until_ready(&mut self) {
        if let Some(thread) = self.loader.thread.take() {
            // A panic while rendering leaves gaps in the banks, which playback tolerates.
            let _ = thread.join();
        }
    }

    /// Call once per frame after its events, so only one vocal reaction wins.
    pub fn update(&mut self, state: &AudioState, dt: f32) {
        self.shared.publish(state);
        self.state = *state;
        self.since_perfect += dt;
        self.since_chime += dt;
        self.since_sample += dt;
        self.finish_effort(dt);
        if !state.paused {
            self.next_life -= dt;
            if self.next_life <= 0.0 {
                self.next_life = self.live();
            }
        }
    }

    /// Returns true when the volume of the effects is among what changed.
    pub fn set_settings(&mut self, settings: &AudioSettings) -> bool {
        self.shared.publish_volumes(settings);
        let effects_changed =
            std::mem::replace(&mut self.effects_volume, settings.effects) != settings.effects;
        let voice_changed =
            std::mem::replace(&mut self.voice_volume, settings.voice) != settings.voice;
        if voice_changed && !effects_changed && settings.voice > 0.0 && self.since_sample > 0.55 {
            self.since_sample = 0.0;
            self.play(inside(Sfx::SilverEffort).exact());
        }
        effects_changed
    }

    /// A cut on metal, so that the volume of the effects can be judged from the menu. Dragging the
    /// slider does not pile them up.
    pub fn sample_effects(&mut self) {
        if self.since_sample > SAMPLE_SECS {
            self.since_sample = 0.0;
            self.play(inside(Sfx::SwingFirst).exact());
            self.play(inside(Sfx::HitMetal).after(0.12).exact());
        }
    }

    pub fn ui(&mut self, sound: UiSound) {
        let sfx = match sound {
            UiSound::Move => Sfx::UiMove,
            UiSound::Accept => Sfx::UiAccept,
            UiSound::Back => Sfx::UiBack,
            UiSound::Toggle => Sfx::UiToggle,
            UiSound::Slider => Sfx::UiSlider,
            UiSound::StartGame => Sfx::UiStart,
        };
        self.play(inside(sfx).exact());
    }

    fn reset_efforts(&mut self) {
        self.submerged = false;
        self.pending_effort = None;
        self.last_effort = None;
        self.since_effort = f32::INFINITY;
        self.cry_rest = 0.0;
    }

    /// Keep breathing, acrobatics and combat on one timeline. Ordinary swings leave
    /// enough room for the finisher, even if multiple enemies are struck at once.
    fn effort(&mut self, sfx: Sfx, gain: f32) {
        if self
            .pending_effort
            .as_ref()
            .is_none_or(|old| old.sfx.spec().priority < sfx.spec().priority)
        {
            self.pending_effort = Some(inside(sfx).gain(gain));
        }
    }

    fn finish_effort(&mut self, dt: f32) {
        let pending = self.pending_effort.take();
        if self.state.area == MusicArea::Title {
            self.reset_efforts();
            return;
        }
        if self.state.paused {
            return;
        }
        self.since_effort += dt;
        self.cry_rest -= dt;
        let Some(mut ask) = pending else { return };
        let hurt = ask.sfx == Sfx::SilverHurt;
        if self.submerged || (!hurt && (self.state.health <= 0.0 || self.state.stealth > 0.2)) {
            return;
        }
        // Alternate loud cries with lighter efforts during a run of throws and finishers.
        if ask.sfx == Sfx::SilverCry && self.cry_rest > 0.0 {
            ask.sfx = Sfx::SilverEffort;
        }
        let rest = match ask.sfx {
            Sfx::SilverHurt if self.last_effort != Some(Sfx::SilverHurt) => 0.0,
            Sfx::SilverHurt => 0.8,
            _ if self.last_effort == Some(Sfx::SilverGasp) => 1.25,
            Sfx::SilverCry => 0.50,
            Sfx::SilverGasp => 0.65,
            Sfx::SilverBreath => 1.45,
            _ => 1.1,
        };
        if self.since_effort < rest {
            return;
        }
        if ask.sfx == Sfx::SilverCry {
            self.cry_rest = self.range(2.8, 4.3);
        }
        self.last_effort = Some(ask.sfx);
        self.since_effort = 0.0;
        // The takes carry most of the variation. Keep pitch within a third of a semitone.
        ask.loose = 0.35;
        self.play(ask);
    }

    pub fn event(&mut self, event: &GameEvent) {
        match *event {
            // Heard through `footfall`, in step with the picture.
            GameEvent::Footstep { .. } => {}
            GameEvent::Jump { pos, surface } => {
                self.effort(Sfx::SilverEffort, 1.0);
                self.play(at(sole_on(surface), pos).gain(1.5));
                self.play(at(Sfx::Jump, pos));
                self.play(at(Sfx::Gear, pos).gain(0.8).after(0.03));
            }
            GameEvent::CatchBreath => self.effort(Sfx::SilverBreath, 1.15),
            GameEvent::Land {
                pos,
                surface,
                impact,
            } => {
                let impact = impact.clamp(0.0, 1.0);
                // Both feet, never quite together.
                let second = self.range(0.012, 0.030);
                if impact <= SOFT_LANDING {
                    // On the balls of her feet: soles and cloth, no heel.
                    self.play(at(sole_on(surface), pos).gain(0.9));
                    self.play(at(sole_on(surface), pos).gain(0.6).after(second + 0.03));
                    self.play(at(Sfx::Cloth, pos).gain(1.4).after(0.04));
                    return;
                }
                self.play(at(heel_on(surface), pos).gain(1.0 + impact));
                self.play(at(sole_on(surface), pos).gain(1.2 + impact).after(second));
                if impact > 0.6 {
                    self.effort(Sfx::SilverEffort, 0.85);
                    self.play(at(Sfx::LandHard, pos).gain(0.5 + 0.5 * impact));
                    self.play(at(Sfx::Gear, pos).gain(2.0).after(0.05));
                    self.play(at(Sfx::Cloth, pos).gain(2.0).after(0.18));
                } else {
                    self.play(at(Sfx::LandSoft, pos).gain(0.5 + 0.8 * impact));
                    self.play(at(Sfx::Gear, pos).gain(1.2).after(0.03));
                }
            }
            GameEvent::SlideStart { pos } => {
                self.play(at(Sfx::SlideStart, pos));
            }
            GameEvent::SlideEnd { pos } => {
                self.play(at(Sfx::SlideEnd, pos));
            }
            GameEvent::WallRunStart { pos } => {
                self.play(at(Sfx::WallRun, pos));
                self.play(at(Sfx::Cloth, pos).gain(1.8));
            }
            GameEvent::LedgeGrab { pos } => {
                self.play(at(Sfx::LedgeGrab, pos));
                self.play(at(Sfx::Gear, pos).gain(1.6).after(0.05));
            }
            GameEvent::Climb { pos } => {
                self.effort(Sfx::SilverEffort, 0.8);
                self.play(at(Sfx::Climb, pos));
                self.play(at(Sfx::Cloth, pos).gain(1.5).after(0.08));
            }
            GameEvent::GrappleFire { from, .. } => {
                self.play(at(Sfx::GrappleFire, from));
                self.play(at(Sfx::GrappleHum, from).after(0.08).held(6.0).exact());
            }
            GameEvent::GrappleAttach { pos } => self.play(at(Sfx::GrappleAttach, pos)),
            GameEvent::GrappleRelease { pos } => {
                self.send(Command::Release(Sfx::GrappleHum));
                self.play(at(Sfx::GrappleRelease, pos));
            }
            GameEvent::WaterEnter { pos, speed } => {
                if speed > 4.5 {
                    self.play(at(Sfx::SplashBig, pos).gain((speed / 11.0).clamp(0.6, 1.2)));
                } else {
                    self.play(at(Sfx::SplashSmall, pos).gain((speed / 3.0).clamp(0.5, 1.2)));
                }
            }
            GameEvent::WaterExit { pos } => self.play(at(Sfx::WaterExit, pos)),
            GameEvent::Submerge => {
                self.submerged = true;
                if let Some(sfx) = self.last_effort {
                    self.send(Command::Release(sfx));
                }
                self.play(inside(Sfx::Submerge));
            }
            GameEvent::Surface => {
                self.submerged = false;
                self.effort(Sfx::SilverGasp, 1.0);
                self.play(inside(Sfx::Emerge));
            }
            GameEvent::SwimStroke { pos } => self.play(at(Sfx::SwimStroke, pos)),
            GameEvent::GrassRustle { pos, intensity } => {
                self.play(at(Sfx::Grass, pos).gain(0.45 + 0.75 * intensity.clamp(0.0, 1.0)));
            }

            GameEvent::SwordDraw { pos } => self.play(at(Sfx::SwordDraw, pos)),
            GameEvent::SwordSwing {
                pos, combo, heavy, ..
            } => {
                if heavy || combo >= 3 {
                    self.effort(Sfx::SilverCry, 1.0);
                } else if combo == 0 {
                    self.effort(Sfx::SilverEffort, 1.05);
                }
                let sfx = match (heavy, combo % 4) {
                    (true, _) => Sfx::SwingHeavy,
                    (_, 0) => Sfx::SwingFirst,
                    (_, 1) => Sfx::SwingSecond,
                    (_, 2) => Sfx::SwingThird,
                    _ => Sfx::SwingLast,
                };
                self.play(at(sfx, pos));
                self.play(at(Sfx::Cloth, pos).gain(1.6));
            }
            GameEvent::SwordHit {
                pos,
                surface,
                heavy,
                ..
            } => {
                let sfx = match surface {
                    SurfaceKind::Stone => Sfx::HitStone,
                    SurfaceKind::Metal => Sfx::HitMetal,
                    SurfaceKind::Crystal => Sfx::HitCrystal,
                    SurfaceKind::Grass | SurfaceKind::Dirt | SurfaceKind::Water => Sfx::HitBody,
                };
                self.play(at(sfx, pos));
                self.cut(pos, surface, if heavy { 1.25 } else { 0.9 });
                if heavy {
                    self.play(at(Sfx::HitWeight, pos));
                    self.send(Command::Duck {
                        depth: 0.6,
                        secs: 0.16,
                    });
                }
            }
            GameEvent::MeleeSwing { combo } => match combo {
                0 => self.effort(Sfx::SilverEffort, 1.05),
                2 => self.effort(Sfx::SilverCry, 0.9),
                _ => {}
            },
            GameEvent::MeleeHit { pos, heavy, .. } => {
                // Keep the transient of the gauntlet short through rapid combinations.
                self.play(at(Sfx::HitBody, pos).gain(1.2));
                self.play(at(Sfx::Cloth, pos).after(0.025));
                if heavy {
                    self.play(at(Sfx::HitWeight, pos));
                    self.send(Command::Duck { depth: 0.45, secs: 0.10 });
                }
            }
            GameEvent::PistolDraw { pos } | GameEvent::PistolReload { pos } => {
                self.play(at(Sfx::PistolDraw, pos))
            }
            GameEvent::PistolShot {
                muzzle, left_hand, ..
            } => {
                self.play(at(
                    if left_hand {
                        Sfx::PistolLeft
                    } else {
                        Sfx::PistolRight
                    },
                    muzzle,
                ));
            }
            GameEvent::EnemyShot { muzzle, .. } => self.play(at(Sfx::RifleShot, muzzle)),
            GameEvent::BulletImpact { pos, surface, .. } => {
                let sfx = match surface {
                    SurfaceKind::Stone => Sfx::ImpactStone,
                    SurfaceKind::Metal => Sfx::ImpactMetal,
                    SurfaceKind::Crystal => Sfx::ImpactCrystal,
                    SurfaceKind::Grass | SurfaceKind::Dirt => Sfx::ImpactSoft,
                    SurfaceKind::Water => Sfx::ImpactWater,
                };
                self.play(at(sfx, pos));
                let ringing = match surface {
                    SurfaceKind::Stone => Sounding::Slab,
                    SurfaceKind::Metal => Sounding::Armour,
                    SurfaceKind::Crystal => Sounding::Crystal,
                    SurfaceKind::Grass | SurfaceKind::Dirt | SurfaceKind::Water => return,
                };
                let size = self.range(0.7, 1.15);
                self.strike(Blow {
                    size,
                    gain: 0.6,
                    // Aether is lighter and quicker than anything solid.
                    contact: 4e-5,
                    ..Blow::on(ringing, pos)
                });
            }
            GameEvent::EnemyTelegraph { pos, unblockable } => {
                let sfx = if unblockable {
                    Sfx::TelegraphDanger
                } else {
                    Sfx::Telegraph
                };
                self.play(at(sfx, pos).exact());
            }
            GameEvent::Parry {
                pos,
                perfect: false,
                ..
            } => self.play(at(Sfx::Parry, pos)),
            GameEvent::Parry {
                pos, perfect: true, ..
            } => {
                self.chain = if self.since_perfect < CHAIN_SECS {
                    (self.chain + 1).min(CHAIN.len() - 1)
                } else {
                    0
                };
                self.since_perfect = 0.0;
                let climb = 2f32.powf(CHAIN[self.chain] / 12.0);
                self.play(at(Sfx::ParryPerfect, pos));
                self.play(inside(Sfx::ParryRing).pitch(climb).exact());
                self.send(Command::Duck {
                    depth: 0.45,
                    secs: 0.45,
                });
            }
            GameEvent::Dodge { pos, perfect } => {
                self.play(at(Sfx::Dodge, pos));
                if perfect {
                    self.effort(Sfx::SilverEffort, 0.8);
                    self.play(inside(Sfx::DodgePerfect).exact());
                    self.send(Command::Duck {
                        depth: 0.55,
                        secs: 0.6,
                    });
                }
            }
            GameEvent::PlayerHurt { pos, amount } => {
                self.effort(Sfx::SilverHurt, (0.8 + amount).clamp(0.8, 1.15));
                self.play(at(Sfx::Hurt, pos).gain((0.7 + amount).clamp(0.7, 1.4)));
                self.play(at(Sfx::Gear, pos).gain(2.2).after(0.02));
                self.send(Command::Duck {
                    depth: 0.65,
                    secs: 0.25,
                });
            }
            GameEvent::PlayerDown { .. } => {
                self.play(inside(Sfx::Down).exact());
                self.send(Command::Duck {
                    depth: 0.2,
                    secs: 2.6,
                });
            }
            GameEvent::PlayerRespawn { .. } => {
                self.reset_efforts();
                self.play(inside(Sfx::Respawn).exact());
            }
            GameEvent::Heal { .. } => self.play(inside(Sfx::Heal).exact()),
            GameEvent::EnemyAlert { pos } => self.play(at(Sfx::Alert, pos)),
            GameEvent::EnemyStagger { pos } => self.play(at(Sfx::Stagger, pos)),
            GameEvent::EnemyDeath { pos, kind } => self.death(pos, kind),
            GameEvent::ShieldTorn { pos } => {
                self.play(at(Sfx::ShieldTorn, pos).exact());
                self.send(Command::Duck {
                    depth: 0.5,
                    secs: 1.2,
                });
            }
            GameEvent::Impact { hit, .. } => self.impact(&hit),
            GameEvent::CrateBreak { pos } => self.shatter(pos),
            GameEvent::Takedown { pos } => self.play(at(Sfx::Takedown, pos)),
            GameEvent::BlowComing { pos } => {
                // From where it comes, but never so far away that it is missed.
                self.play(at(Sfx::Behind, pos).exact());
            }
            GameEvent::Leap { pos, .. } => {
                if self.since_effort > 1.9 {
                    self.effort(Sfx::SilverEffort, 0.95);
                }
                self.play(at(Sfx::LeapWind, pos + Vec3::Y));
                self.play(at(Sfx::Cloth, pos).gain(1.8).after(0.05));
            }
            GameEvent::Seize { pos } => {
                self.play(at(Sfx::Grip, pos));
                self.play(at(Sfx::Cloth, pos).gain(1.8).after(0.10));
            }
            GameEvent::Throw { pos, velocity } => {
                self.effort(Sfx::SilverCry, 1.0);
                let force = (velocity.length() / 11.0).clamp(0.6, 1.3);
                self.play(at(Sfx::Hurl, pos).gain(force));
                self.play(at(Sfx::Cloth, pos).gain(2.0).after(0.04));
            }
            GameEvent::CombatStart => self.send(Command::Cue(Cue::FightStart)),
            GameEvent::CombatEnd => {
                self.effort(Sfx::SilverBreath, 0.95);
                self.send(Command::Cue(Cue::FightEnd));
            }

            GameEvent::Prop { pos, sound } => self.prop(pos, sound),
            GameEvent::Checkpoint => {
                let fleeing = self.state.area == MusicArea::Escape;
                if !fleeing && self.since_chime > CHIME_SECS {
                    self.since_chime = 0.0;
                    self.send(Command::Cue(Cue::Checkpoint));
                }
            }
            GameEvent::PickupVial { pos } => self.play(at(Sfx::Vial, pos)),
            GameEvent::PickupRelic { pos } => {
                self.play(at(Sfx::RelicGlow, pos).exact());
                self.send(Command::Cue(Cue::Relic));
            }
            GameEvent::Quake { strength, seconds } => {
                let gain = 0.35 + 0.85 * strength.clamp(0.0, 1.0);
                self.play(inside(Sfx::Quake).gain(gain).held(seconds.max(0.2)));
            }
            GameEvent::Collapse { pos, size } => {
                if size > 2.5 {
                    self.play(at(Sfx::CollapseBig, pos).gain((size / 6.0).clamp(0.6, 1.2)));
                } else {
                    self.play(at(Sfx::CollapseSmall, pos).gain((size / 1.6).clamp(0.5, 1.2)));
                }
            }
            GameEvent::EchoFulfilled { pos } => self.play(at(Sfx::EchoFulfilled, pos).exact()),
            GameEvent::Line { speaker, .. } => {
                let sfx = match speaker {
                    Speaker::Silver => Sfx::VoiceSilver,
                    Speaker::Soren => Sfx::VoiceSoren,
                    Speaker::Echo => Sfx::VoiceEcho,
                    Speaker::Trooper => Sfx::VoiceTrooper,
                };
                self.play(inside(sfx));
                self.send(Command::Duck {
                    depth: 0.7,
                    secs: 2.6,
                });
            }
            GameEvent::PrologueComplete => self.send(Command::Cue(Cue::Finale)),
        }
    }

    /// A foot of the picture came down. The harder it lands the more the heel and the boot ring;
    /// a careful one is mostly the sole.
    pub fn footfall(&mut self, step: &Footfall) {
        let Footfall { pos, surface, .. } = *step;
        let force = step.force.clamp(0.0, 1.0);
        let settling = force < 0.15;
        // Size of the walker: heavier ones sound lower.
        let (weight, pitch) = match step.kind {
            ActorKind::Guardian => (1.0, 0.78),
            ActorKind::Warden => (1.5, 0.64),
            ActorKind::Trooper | ActorKind::Soren => (0.7, 0.88),
            _ => (1.0, 0.90 + 0.14 * force),
        };
        if !settling {
            self.play(
                at(heel_on(surface), pos)
                    .gain(weight * (0.10 + 1.0 * force))
                    .pitch(pitch),
            );
        }
        self.play(
            at(sole_on(surface), pos)
                .gain(weight * (0.40 + 0.45 * force))
                .pitch(pitch)
                .after(step.roll),
        );
        match step.kind {
            ActorKind::Guardian | ActorKind::Warden => {
                self.play(
                    at(Sfx::ColossusStep, pos)
                        .gain(weight * (0.3 + 0.7 * force))
                        .pitch(pitch.sqrt()),
                );
            }
            ActorKind::Trooper | ActorKind::Soren => {
                if self.chance(0.5 * force) {
                    self.play(at(Sfx::Gear, pos).gain(0.7 * force).pitch(0.9).after(0.03));
                }
            }
            _ => {
                // Plate rings against stone, not against a lawn.
                let answer = match surface {
                    SurfaceKind::Stone | SurfaceKind::Metal | SurfaceKind::Crystal => 1.0,
                    SurfaceKind::Dirt => 0.5,
                    SurfaceKind::Grass | SurfaceKind::Water => 0.3,
                };
                if !settling {
                    self.play(at(Sfx::Sabaton, pos).gain(answer * force.powf(1.5)));
                }
                if self.chance(0.35 + 0.4 * force) {
                    self.play(at(Sfx::Cloth, pos).gain(0.4 + 0.7 * force).after(0.02));
                }
                if self.chance(0.1 + 0.4 * force) {
                    self.play(at(Sfx::Gear, pos).gain(0.35 + 0.65 * force).after(0.03));
                }
            }
        }
    }

    /// Call once per frame with everything that slides or rolls in it.
    pub fn rub(&mut self, rubs: &[Rub]) {
        let before = std::mem::take(&mut self.rubbing);
        for rub in rubs {
            let (what, load, size) = match rub.what {
                Slider::Boots => (Rubber::Boots, 1.0, 1.0),
                Slider::Hand => (Rubber::Hand, 1.0, 1.0),
                Slider::Blade => (Rubber::Blade, 1.0, 1.0),
                // Any louder and it would drown the fight.
                Slider::Shield => (Rubber::Shield, 0.5, 1.0),
                Slider::Piece(Piece::Panel) => (Rubber::Sheet, 1.0, 1.0),
                Slider::Piece(Piece::Beam) => (Rubber::Beam, 1.0, 1.0),
                Slider::Piece(Piece::Rubble(k)) => {
                    let k = k as usize;
                    (
                        Rubber::Rock,
                        [0.35, 0.6, 1.0, 1.3][k],
                        [0.32, 0.6, 1.0, 1.5][k],
                    )
                }
                Slider::Piece(Piece::Casing) => (Rubber::Casing, 1.0, 1.0),
            };
            let rubbing = Rubbing {
                key: (rub.key ^ rub.key >> 32) as u32,
                what,
                on: rub.surface,
                pos: rub.pos,
                speed: rub.velocity.length(),
                slip: rub.slip,
                load,
                size,
            };
            self.send(Command::Rub(rubbing));
            self.rubbing.push(rubbing);
        }
        for gone in before {
            if self.rubbing.iter().all(|r| r.key != gone.key) {
                self.send(Command::Rub(Rubbing { load: 0.0, ..gone }));
            }
        }
    }

    /// Something heavy hits a surface: both ring, each in its own way.
    pub fn impact(&mut self, hit: &Impact) {
        let Impact {
            pos,
            thing,
            surface,
            speed,
        } = *hit;
        if let Thing::Piece(piece) = thing {
            return self.clatter(pos, piece, surface, speed);
        }
        // What a fall from a bit less than two metres does counts as one.
        let force = (speed / 6.0).clamp(0.03, 1.8);
        let size = self.range(0.92, 1.08);
        let mut ring = |what: Sounding, gain: f32, contacts: u8, size: f32, delay: f32| {
            self.strike(Blow {
                gain: gain * force,
                contacts,
                size,
                delay,
                contact: contact_time(what, surface, speed),
                ..Blow::on(what, pos)
            });
        };
        let weight = match thing {
            Thing::Shield => {
                ring(Sounding::Shield, 1.0, 5, 1.0, 0.0);
                ring(Sounding::Ground, 0.7, 1, 1.0, 0.0);
                1.0
            }
            Thing::Trooper => {
                ring(Sounding::Flesh, 1.0, 2, size, 0.0);
                ring(Sounding::Armour, 0.65, 3, size, 0.004);
                // Belt, holster, shoulder: smaller plates that follow.
                ring(Sounding::Armour, 0.35, 4, size * 0.62, 0.035);
                0.5
            }
            Thing::Guardian => {
                ring(Sounding::Statue, 1.0, 3, size, 0.0);
                ring(Sounding::Ground, 0.45, 1, 0.8, 0.0);
                0.8
            }
            Thing::Warden => {
                ring(Sounding::Colossus, 1.5, 4, 1.0, 0.0);
                ring(Sounding::Ground, 1.5, 2, 1.1, 0.0);
                1.0
            }
            Thing::Drone => {
                ring(Sounding::Hull, 1.0, 5, size, 0.0);
                ring(Sounding::Armour, 0.45, 4, size * 0.7, 0.05);
                0.6
            }
            Thing::Blade => {
                let gain = (speed / 14.0).clamp(0.2, 1.1);
                return self.cut(pos, surface, gain);
            }
            Thing::Piece(_) => unreachable!("handled above"),
        };
        let answer = match surface {
            SurfaceKind::Stone => Sounding::Slab,
            SurfaceKind::Metal => Sounding::Panel,
            SurfaceKind::Crystal => Sounding::Crystal,
            // These do not ring, they give way.
            SurfaceKind::Grass | SurfaceKind::Dirt => {
                let gain = (1.8 * weight * force).min(3.0);
                return self.play(at(Sfx::ImpactSoft, pos).gain(gain).pitch(0.75));
            }
            SurfaceKind::Water => {
                return self.play(at(Sfx::SplashSmall, pos).gain((weight * force).min(1.5)));
            }
        };
        ring(answer, 0.8 * weight, 2, 1.15, 0.0);
    }

    /// Something loose bouncing about. The smaller it is, the higher it sounds.
    fn clatter(&mut self, pos: Vec3, piece: Piece, surface: SurfaceKind, speed: f32) {
        let force = (speed / 4.0).clamp(0.02, 1.4);
        let (what, gain, contacts, size) = match piece {
            Piece::Panel => (Sounding::Sheet, 0.9, 3, 1.0),
            Piece::Beam => (Sounding::Beam, 0.8, 2, 1.0),
            Piece::Rubble(k) => {
                let size = [0.32, 0.6, 1.0, 1.5][k as usize];
                (Sounding::Rock, 0.30 + 0.22 * size, 2, size)
            }
            Piece::Casing => (Sounding::Casing, 1.4, 1, 1.0),
        };
        // Hertz contact time scales with length for geometrically similar stones.
        // A full-size blow would filter out the high resonances of small chips.
        let contact = contact_time(what, surface, speed) * size;
        let size = size * self.range(0.88, 1.12);
        // Soil and grass hold on to what falls on them.
        let held = matches!(surface, SurfaceKind::Grass | SurfaceKind::Dirt);
        if surface == SurfaceKind::Water {
            let gain = (gain * force * 0.7).min(0.8);
            return self.play(at(Sfx::SplashSmall, pos).gain(gain));
        }
        if held {
            if piece == Piece::Casing {
                // Soft ground catches the brass with a light tap and stops its ring.
                return self.play(at(Sfx::ImpactSoft, pos).gain(0.10 * force).pitch(1.8));
            }
            let gain = (gain * force * 0.8).min(0.9);
            self.play(
                at(Sfx::ImpactSoft, pos)
                    .gain(gain)
                    .pitch(1.15 / size.sqrt()),
            );
        }
        self.strike(Blow {
            gain: gain * force * if held { 0.4 } else { 1.0 },
            contacts,
            size,
            contact,
            ..Blow::on(what, pos)
        });
    }

    /// A crate bursting: its sides let go one after the other.
    fn shatter(&mut self, pos: Vec3) {
        for (k, (what, gain)) in [
            (Sounding::Panel, 1.3),
            (Sounding::Sheet, 1.2),
            (Sounding::Beam, 0.9),
            (Sounding::Sheet, 0.7),
        ]
        .into_iter()
        .enumerate()
        {
            let size = self.range(0.85, 1.15);
            self.strike(Blow {
                gain,
                contacts: 4,
                size,
                delay: k as f32 * 0.022,
                contact: contact_time(what, SurfaceKind::Metal, 8.0),
                ..Blow::on(what, pos)
            });
        }
    }

    /// Her blade against something: both ring for as long as they are let.
    fn cut(&mut self, pos: Vec3, surface: SurfaceKind, gain: f32) {
        const BLADE_SPEED: f32 = 14.0;
        let contact = contact_time(Sounding::Blade, surface, BLADE_SPEED);
        let (blade, body) = match surface {
            SurfaceKind::Stone => (0.7, Sounding::Statue),
            SurfaceKind::Metal => (1.0, Sounding::Armour),
            SurfaceKind::Crystal => (0.8, Sounding::Crystal),
            SurfaceKind::Grass | SurfaceKind::Dirt | SurfaceKind::Water => (0.4, Sounding::Flesh),
        };
        self.strike(Blow {
            gain: gain * blade,
            contact,
            contacts: 2,
            ..Blow::on(Sounding::Blade, pos)
        });
        let size = self.range(0.85, 1.1);
        self.strike(Blow {
            gain,
            size,
            contact,
            ..Blow::on(body, pos)
        });
    }

    /// Hits it somewhere else every time.
    fn strike(&mut self, blow: Blow) {
        self.unit();
        let seed = self.rng;
        self.send(Command::Strike(Blow { seed, ..blow }));
    }

    fn death(&mut self, pos: Vec3, kind: ActorKind) {
        match kind {
            ActorKind::Guardian => self.play(at(Sfx::DeathStone, pos)),
            ActorKind::Warden => {
                self.play(at(Sfx::DeathWarden, pos).exact());
                self.send(Command::Cue(Cue::WardenFalls));
            }
            ActorKind::Trooper | ActorKind::Soren => self.play(at(Sfx::DeathTrooper, pos)),
            ActorKind::Drone => self.play(at(Sfx::DeathDrone, pos)),
            ActorKind::Resident(_) | ActorKind::Passerby(_) => {},
            ActorKind::Echo => self.play(at(Sfx::EchoFulfilled, pos)),
            ActorKind::Silver => self.play(inside(Sfx::Down).exact()),
        }
    }

    fn prop(&mut self, pos: Vec3, sound: PropSound) {
        let sfx = match sound {
            PropSound::PodOpen => Sfx::PodOpen,
            PropSound::AltarRelease => Sfx::AltarRelease,
            PropSound::GateGrind => Sfx::GateGrind,
            PropSound::GateThud => Sfx::GateThud,
            PropSound::StatueAwaken => Sfx::StatueAwaken,
            PropSound::BarrierUp => Sfx::BarrierUp,
            PropSound::BarrierDown => Sfx::BarrierDown,
            PropSound::MechanismClick => Sfx::Mechanism,
            PropSound::CoreHum => Sfx::CoreSurge,
            PropSound::ChargeBeep => Sfx::ChargeBeep,
            PropSound::ChargeExplosion => Sfx::ChargeBlast,
        };
        let ask = at(sfx, pos);
        self.play(if sound == PropSound::ChargeBeep {
            ask.exact()
        } else {
            ask
        });
        if sound == PropSound::ChargeExplosion {
            self.send(Command::Duck {
                depth: 0.35,
                secs: 0.9,
            });
        }
    }

    /// Drips in the ruins, birds in the garden. Returns the seconds until the next one.
    fn live(&mut self) -> f32 {
        let luck = self.unit();
        let (sfx, pause) = match self.state.area {
            MusicArea::Ruins if luck < 0.12 => (Sfx::Creak, (4.0, 9.0)),
            MusicArea::Ruins => (Sfx::Drip, (1.6, 6.0)),
            MusicArea::Temple if luck < 0.4 => (Sfx::Creak, (9.0, 20.0)),
            MusicArea::Temple => (Sfx::Drip, (5.0, 12.0)),
            MusicArea::Garden | MusicArea::Resolution => (Sfx::Bird, (2.0, 8.0)),
            MusicArea::Title | MusicArea::Escape => return 2.0,
        };
        // Birds fall silent near a fight, and nothing drips under water.
        let calm = self.state.threat < 0.2 || sfx != Sfx::Bird;
        if calm && self.state.underwater < 0.3 {
            let turn = self.range(0.0, std::f32::consts::TAU);
            let away = self.range(6.0, 16.0);
            let up = self.range(2.0, 7.0);
            let pos = self.state.listener_pos + Vec3::new(turn.cos() * away, up, turn.sin() * away);
            let gain = self.range(0.5, 1.1);
            self.play(at(sfx, pos).gain(gain));
        }
        self.range(pause.0, pause.1)
    }

    fn play(&mut self, ask: Ask) {
        let spec = ask.sfx.spec();
        let last = self.last[ask.sfx as usize];
        let mut variant = (self.unit() * spec.variants as f32) as u8;
        if variant == last {
            variant += 1;
        }
        variant %= spec.variants;
        self.last[ask.sfx as usize] = variant;
        let pitch = ask.pitch * 2f32.powf(self.range(-1.0, 1.0) * 0.07 * ask.loose);
        let gain = ask.gain * 10f32.powf(self.range(-1.0, 1.0) * 1.5 * ask.loose / 20.0);
        self.send(Command::Play(Shot {
            sfx: ask.sfx,
            variant,
            gain,
            pitch,
            place: ask.place,
            delay: ask.delay,
            hold: ask.hold,
        }));
    }

    fn send(&mut self, command: Command) {
        if !self.outbox.send(command.encode()) {
            log::debug!("audio queue is full, dropped {command:?}");
        }
    }

    /// Uniform in `0.0..1.0`.
    fn unit(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }

    fn chance(&mut self, probability: f32) -> bool {
        self.unit() < probability
    }
}

fn heel_on(surface: SurfaceKind) -> Sfx {
    match surface {
        SurfaceKind::Stone => Sfx::HeelStone,
        SurfaceKind::Grass => Sfx::HeelGrass,
        SurfaceKind::Dirt => Sfx::HeelDirt,
        SurfaceKind::Water => Sfx::HeelWater,
        SurfaceKind::Metal => Sfx::HeelMetal,
        SurfaceKind::Crystal => Sfx::HeelCrystal,
    }
}

fn sole_on(surface: SurfaceKind) -> Sfx {
    match surface {
        SurfaceKind::Stone => Sfx::SoleStone,
        SurfaceKind::Grass => Sfx::SoleGrass,
        SurfaceKind::Dirt => Sfx::SoleDirt,
        SurfaceKind::Water => Sfx::SoleWater,
        SurfaceKind::Metal => Sfx::SoleMetal,
        SurfaceKind::Crystal => Sfx::SoleCrystal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring::Receiver;
    use crate::sfx::Bus;

    fn listen() -> (AudioControl, Receiver) {
        let settings = AudioSettings::default();
        let shared = Arc::new(Shared::new(&settings));
        let (outbox, inbox) = crate::ring::channel(64);
        let loader = Loader {
            thread: None,
            abandon: Arc::default(),
        };
        (AudioControl::new(shared, outbox, loader, &settings), inbox)
    }

    fn takes(inbox: &mut Receiver) -> Vec<Shot> {
        std::iter::from_fn(|| inbox.receive())
            .filter_map(|m| match Command::decode(&m) {
                Some(Command::Play(shot)) if shot.sfx.spec().bus == Bus::Voice => Some(shot),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_plunge_has_one_cry_and_damage_can_interrupt_it() {
        let (mut control, mut inbox) = listen();
        let state = AudioState {
            area: MusicArea::Garden,
            ..Default::default()
        };
        let pos = Vec3::ZERO;
        let frame = 1.0 / 60.0;
        let hit = GameEvent::PlayerHurt { pos, amount: 0.24 };
        control.event(&GameEvent::Land {
            pos,
            surface: SurfaceKind::Stone,
            impact: 0.75,
        });
        control.event(&GameEvent::SwordSwing {
            pos,
            dir: Vec3::NEG_Y,
            combo: 3,
            heavy: true,
        });
        control.update(&state, frame);
        let heard = takes(&mut inbox);
        assert_eq!(heard.len(), 1);
        assert_eq!(heard[0].sfx, Sfx::SilverCry);

        control.event(&hit);
        control.event(&GameEvent::CatchBreath);
        control.update(&state, frame);
        let heard = takes(&mut inbox);
        assert_eq!(heard.len(), 1);
        assert_eq!(heard[0].sfx, Sfx::SilverHurt);
        control.event(&hit);
        control.event(&GameEvent::MeleeSwing { combo: 0 });
        control.update(&state, frame);
        assert!(takes(&mut inbox).is_empty());
    }

    #[test]
    fn finishers_leave_room_between_cries() {
        let (mut control, mut inbox) = listen();
        let state = AudioState {
            area: MusicArea::Temple,
            ..Default::default()
        };
        let mut finish = |dt| {
            control.event(&GameEvent::MeleeSwing { combo: 2 });
            control.update(&state, dt);
            takes(&mut inbox).first().map(|shot| shot.sfx)
        };
        assert_eq!(finish(0.01), Some(Sfx::SilverCry));
        assert_eq!(finish(0.3), None);
        assert_eq!(finish(1.0), Some(Sfx::SilverEffort));
        assert_eq!(finish(3.1), Some(Sfx::SilverCry));
    }

    #[test]
    fn jumps_vary_and_breaths_wait_for_air() {
        let (mut control, mut inbox) = listen();
        let mut state = AudioState {
            area: MusicArea::Ruins,
            ..Default::default()
        };
        let jump = GameEvent::Jump {
            pos: Vec3::ZERO,
            surface: SurfaceKind::Stone,
        };
        let mut previous = None;
        for _ in 0..8 {
            control.event(&jump);
            control.update(&state, 1.6);
            let heard = takes(&mut inbox);
            assert_eq!(heard.len(), 1);
            assert_eq!(heard[0].sfx, Sfx::SilverEffort);
            assert_ne!(previous, Some(heard[0].variant));
            previous = Some(heard[0].variant);
        }
        state.paused = true;
        control.update(&state, 5.0);
        state.paused = false;
        control.event(&jump);
        control.update(&state, 0.1);
        assert!(
            takes(&mut inbox).is_empty(),
            "pause must not exhaust the cooldown"
        );
        state.stealth = 1.0;
        control.event(&GameEvent::CatchBreath);
        control.update(&state, 2.0);
        assert!(takes(&mut inbox).is_empty());
        state.stealth = 0.0;
        control.event(&GameEvent::CatchBreath);
        control.update(&state, 0.1);
        assert_eq!(takes(&mut inbox)[0].sfx, Sfx::SilverBreath);
        control.event(&GameEvent::Submerge);
        control.event(&GameEvent::PlayerHurt {
            pos: Vec3::ZERO,
            amount: 0.15,
        });
        control.update(&state, 2.0);
        assert!(takes(&mut inbox).is_empty());
        control.event(&GameEvent::Surface);
        control.update(&state, 0.1);
        assert_eq!(takes(&mut inbox)[0].sfx, Sfx::SilverGasp);
    }

    #[test]
    fn volume_previews_are_separate_and_rate_limited() {
        let (mut control, mut inbox) = listen();
        let mut settings = AudioSettings {
            music: 0.2,
            ..Default::default()
        };
        assert!(!control.set_settings(&settings));
        settings.effects = 0.3;
        assert!(control.set_settings(&settings) && !control.set_settings(&settings));

        let mut heard = || std::iter::from_fn(|| inbox.receive()).count();
        control.sample_effects();
        control.sample_effects();
        assert_eq!(heard(), 2, "one cut, not one for every step of the slider");
        control.update(&AudioState::default(), 1.0);
        for voice in [0.65, 0.55, 0.4] {
            settings.voice = voice;
            assert!(!control.set_settings(&settings));
        }
        let preview = takes(&mut inbox);
        assert_eq!(preview.len(), 1);
        assert_eq!(preview[0].sfx, Sfx::SilverEffort);
    }
}
