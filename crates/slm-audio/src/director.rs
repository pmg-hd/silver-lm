//! Plays the score: which area is heard, which layers, and when they may change.
//!
//! All layers of an area read from one shared position, so whatever fades in is already in time.
//! Decisions are taken on beats and areas change on bars, which makes every reaction musical.

use slm_core::audio::{AudioState, MusicArea};

use crate::clip::{Clip, ScoreBank};
use crate::dsp::{Glide, Stereo, approach, cubic};
use crate::score::areas::{ESCAPE, GARDEN, RESOLUTION, RUINS, TEMPLE, TITLE};
use crate::score::notation::BAR;
use crate::score::stingers::{Cue, stinger};
use crate::score::{MUSIC_RATE, Role, ScoreSet};

const LAYERS: usize = 8;
const DECKS: usize = 3;
const PLAYERS: usize = 4;
const BEATS_PER_BAR: u64 = BAR as u64 / 4;

fn set_of(area: MusicArea) -> &'static ScoreSet {
    match area {
        MusicArea::Title => &TITLE,
        MusicArea::Ruins => &RUINS,
        MusicArea::Garden => &GARDEN,
        MusicArea::Temple => &TEMPLE,
        MusicArea::Escape => &ESCAPE,
        MusicArea::Resolution => &RESOLUTION,
    }
}

/// The parts of the game state the score listens to, already smoothed where it matters.
#[derive(Clone, Copy, Debug)]
pub struct Mood {
    /// 0 calm .. 1 full combat. Falls slowly, so a short pause does not end the fight music.
    pub threat: f32,
    pub stealth: f32,
    pub health: f32,
    pub boss_phase: u8,
}

fn ramp(x: f32, from: f32, to: f32) -> f32 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

/// Gain of a layer. `bar` counts from the start of the area; `turn` is the current pass through
/// the longest loop.
fn wanted(role: Role, mood: &Mood, bar: u64, turn: u64) -> f32 {
    let threat = if mood.boss_phase > 0 {
        1.0
    } else {
        mood.threat
    };
    let heat = ramp(threat, 0.08, 0.45);
    // Close to death the music holds its breath: colour goes, the pulse stays.
    let faint = 1.0 - ramp(mood.health, 0.12, 0.34);
    let pulse = |x: f32| x.clamp(0.0, 1.0);
    match role {
        Role::Bed => 1.0 - 0.5 * heat,
        Role::Calm => (1.0 - heat) * (1.0 - 0.45 * mood.stealth) * (1.0 - 0.8 * faint),
        Role::Tune { turn: own, of } => {
            let on = turn % of as u64 == own as u64;
            on as u8 as f32 * (1.0 - heat) * (1.0 - 0.85 * mood.stealth) * (1.0 - 0.8 * faint)
        }
        Role::Stealth => mood.stealth * (1.0 - heat),
        Role::Threat { from, full } => {
            let colour = if from >= 0.5 {
                1.0 - 0.75 * faint
            } else {
                1.0 - 0.15 * faint
            };
            pulse(ramp(threat, from, full)) * colour
        }
        Role::Boss { phase } => (mood.boss_phase >= phase) as u8 as f32 * (1.0 - 0.6 * faint),
        Role::Build { bar: from } => (bar >= from as u64) as u8 as f32,
    }
}

/// Seconds a layer takes to reach its new gain (time constant).
fn glide_time(role: Role, rising: bool, on_loop_start: bool) -> f32 {
    match (role, rising) {
        (Role::Threat { .. } | Role::Boss { .. } | Role::Build { .. }, true) => 0.05,
        (Role::Threat { .. } | Role::Boss { .. }, false) => 0.9,
        (Role::Tune { .. }, true) if on_loop_start => 0.03,
        (Role::Bed, _) => 0.9,
        (Role::Calm | Role::Tune { .. }, false) => 0.35,
        _ => 0.7,
    }
}

#[derive(Clone, Copy)]
struct Layer {
    stem: usize,
    role: Role,
    gain: Glide,
    tau: f32,
}

struct Deck {
    area: MusicArea,
    set: &'static ScoreSet,
    layers: [Option<Layer>; LAYERS],
    /// Position in frames of the score since the area began.
    at: u64,
    part: f32,
    /// Beats already decided on.
    beats: u64,
    fade: Glide,
    fade_tau: f32,
}

impl Deck {
    fn new(area: MusicArea, stems: &[usize]) -> Self {
        let set = set_of(area);
        let mut layers = [None; LAYERS];
        for (slot, (&stem, (_, role))) in layers.iter_mut().zip(stems.iter().zip(set.stems)) {
            *slot = Some(Layer {
                stem,
                role: *role,
                gain: Glide::new(0.0),
                tau: 0.5,
            });
        }
        let mut fade = Glide::new(0.0);
        fade.target = 1.0;
        let fade_tau = if area == MusicArea::Escape {
            0.02
        } else {
            0.35
        };
        Self {
            area,
            set,
            layers,
            at: 0,
            part: 0.0,
            beats: 0,
            fade,
            fade_tau,
        }
    }

    fn leaving(&self) -> bool {
        self.fade.target == 0.0
    }

    fn silent(&self) -> bool {
        self.leaving() && self.fade.value() < 0.000_5
    }

    fn leave(&mut self, tau: f32) {
        self.fade.target = 0.0;
        self.fade_tau = tau;
    }

    /// Called once per beat of the score.
    fn decide(&mut self, bank: &ScoreBank, mood: &Mood) {
        let beat = self.at / self.set.beat_frames() as u64;
        let bar = beat / BEATS_PER_BAR;
        let turn = bar / self.set.bars as u64;
        let on_loop_start = beat.is_multiple_of(self.set.bars as u64 * BEATS_PER_BAR);
        for layer in self.layers.iter_mut().flatten() {
            let ready = bank.stem(layer.stem).is_some();
            let target = if ready {
                wanted(layer.role, mood, bar, turn)
            } else {
                0.0
            };
            if beat == 0 {
                // The area starts with its layers in place; `fade` alone shapes the entrance.
                layer.gain.jump(target);
                continue;
            }
            if target != layer.gain.target {
                layer.tau = glide_time(layer.role, target > layer.gain.target, on_loop_start);
                layer.gain.target = target;
            }
        }
        self.beats = beat + 1;
    }

    fn mix(&mut self, bank: &ScoreBank, step: f32, secs: f32, n: usize, out: &mut Bus) {
        let (fade_from, fade_to) = self.fade.step(approach(secs, self.fade_tau));
        for layer in self.layers.iter_mut().flatten() {
            let (from, to) = layer.gain.step(approach(secs, layer.tau));
            if from.max(to) < 1e-4 {
                continue;
            }
            let Some(clip) = bank.stem(layer.stem) else {
                continue;
            };
            let start = (self.at % clip.frames() as u64) as usize;
            let gains = (from * fade_from, to * fade_to);
            read_stereo(
                clip,
                true,
                start,
                self.part,
                step,
                gains,
                bank.hall(layer.stem),
                n,
                out,
            );
        }
        let moved = self.part + step * n as f32;
        let whole = moved as u64;
        self.at += whole;
        self.part = moved - whole as f32;
    }
}

/// Dry score and what it sends to the concert hall.
pub struct Bus {
    pub dry: Stereo,
    pub hall: Stereo,
}

/// Adds `n` frames of a stereo clip. Returns false once a one-shot has ended.
#[allow(clippy::too_many_arguments)]
fn read_stereo(
    clip: &Clip,
    looped: bool,
    start: usize,
    part: f32,
    step: f32,
    gains: (f32, f32),
    hall: f32,
    n: usize,
    out: &mut Bus,
) -> bool {
    let (data, frames) = (clip.data(), clip.frames());
    let slope = (gains.1 - gains.0) / n as f32 * clip.scale;
    let mut gain = gains.0 * clip.scale;
    let [dry_l, dry_r] = &mut out.dry;
    let [hall_l, hall_r] = &mut out.hall;
    let (mut frame, mut t) = (start, part);
    for i in 0..n {
        if frame >= frames {
            if !looped {
                return false;
            }
            frame -= frames;
        }
        let p = &data[frame * 2..frame * 2 + 8];
        gain += slope;
        let l = cubic(p[0] as f32, p[2] as f32, p[4] as f32, p[6] as f32, t) * gain;
        let r = cubic(p[1] as f32, p[3] as f32, p[5] as f32, p[7] as f32, t) * gain;
        dry_l[i] += l;
        dry_r[i] += r;
        hall_l[i] += l * hall;
        hall_r[i] += r * hall;
        t += step;
        let whole = t as usize;
        frame += whole;
        t -= whole as f32;
    }
    true
}

#[derive(Clone, Copy)]
struct Player {
    cue: Cue,
    waiting: bool,
    frame: u64,
    part: f32,
}

pub struct Director {
    rate: f32,
    decks: [Option<Deck>; DECKS],
    /// Stem indices of every area, looked up once.
    stems: Vec<(MusicArea, Vec<usize>)>,
    players: [Option<Player>; PLAYERS],
    /// Frames during which every cue holds the score back.
    cue_body: [u64; Cue::ALL.len()],
    mood: Mood,
    calm_for: f32,
    duck: Glide,
    /// Requested by the game: spoken lines and heavy impacts.
    dip: (f32, f32),
}

impl Director {
    pub fn new(rate: u32) -> Self {
        let areas = [
            MusicArea::Title,
            MusicArea::Ruins,
            MusicArea::Garden,
            MusicArea::Temple,
            MusicArea::Escape,
            MusicArea::Resolution,
        ];
        let stems = areas.map(|area| {
            let set = set_of(area);
            assert!(set.stems.len() <= LAYERS);
            (
                area,
                set.stems
                    .iter()
                    .map(|(name, _)| ScoreBank::index(name))
                    .collect(),
            )
        });
        Self {
            rate: rate as f32,
            decks: [const { None }; DECKS],
            stems: stems.into(),
            players: [None; PLAYERS],
            cue_body: Cue::ALL.map(|cue| stinger(cue).frames() as u64),
            mood: Mood {
                threat: 0.0,
                stealth: 0.0,
                health: 1.0,
                boss_phase: 0,
            },
            calm_for: 0.0,
            duck: Glide::new(1.0),
            dip: (1.0, 0.0),
        }
    }

    pub fn cue(&mut self, cue: Cue) {
        // Announcing the same thing twice at once would only sound louder.
        if self
            .players
            .iter()
            .flatten()
            .any(|p| p.cue == cue && p.frame < 16_000)
        {
            return;
        }
        if cue == Cue::FightStart {
            // One fight ran into the next: there was no peace to announce.
            for slot in &mut self.players {
                *slot = slot.filter(|p| p.cue != Cue::FightEnd || !p.waiting);
            }
        }
        let on_beat = cue.on_beat() && self.decks.iter().flatten().any(|d| !d.leaving());
        let player = Player {
            cue,
            waiting: on_beat,
            frame: 0,
            part: 0.0,
        };
        let slot = self
            .players
            .iter()
            .position(|p| p.is_none())
            .unwrap_or_else(|| {
                let oldest = self.players.iter().enumerate();
                oldest
                    .max_by_key(|(_, p)| p.map_or(0, |p| p.frame))
                    .map_or(0, |(i, _)| i)
            });
        self.players[slot] = Some(player);
    }

    /// Steps back to `depth` for `secs` seconds.
    pub fn dip(&mut self, depth: f32, secs: f32) {
        let current = if self.dip.1 > 0.0 { self.dip.0 } else { 1.0 };
        self.dip = (
            depth.clamp(0.0, 1.0).min(current),
            self.dip.1.max(secs.clamp(0.0, 20.0)),
        );
    }

    /// Position of the leading area: `(area, frames since it began)`.
    pub fn position(&self) -> Option<(MusicArea, u64)> {
        self.decks
            .iter()
            .flatten()
            .find(|d| !d.leaving())
            .map(|d| (d.area, d.at))
    }

    fn feel(&mut self, state: &AudioState, secs: f32) {
        let mood = &mut self.mood;
        if state.threat >= mood.threat - 0.02 {
            mood.threat = mood.threat.max(state.threat);
            self.calm_for = 0.0;
        } else {
            self.calm_for += secs;
            if self.calm_for > 2.5 {
                mood.threat += (state.threat - mood.threat) * approach(secs, 1.6);
            }
        }
        mood.stealth += (state.stealth - mood.stealth) * approach(secs, 0.8);
        mood.health = state.health;
        if state.boss_phase > mood.boss_phase {
            self.cue(Cue::BossPhase);
        }
        self.mood.boss_phase = state.boss_phase;
    }

    fn start(&mut self, bank: &ScoreBank, area: MusicArea) {
        let Some((_, stems)) = self.stems.iter().find(|(a, _)| *a == area) else {
            return;
        };
        let mut deck = Deck::new(area, stems);
        deck.decide(bank, &self.mood);
        let slot = self
            .decks
            .iter()
            .position(|d| d.is_none())
            .unwrap_or_else(|| {
                // Three areas within a few seconds: the one fading longest makes room.
                let quiet = self
                    .decks
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| d.as_ref().is_some_and(Deck::leaving));
                quiet
                    .min_by(|(_, a), (_, b)| {
                        let level = |d: &Option<Deck>| d.as_ref().map_or(0.0, |d| d.fade.value());
                        level(a).total_cmp(&level(b))
                    })
                    .map_or(0, |(i, _)| i)
            });
        self.decks[slot] = Some(deck);
    }

    /// Adds `n` frames of music. `speed` bends the whole score during slow motion.
    pub fn mix(
        &mut self,
        bank: &ScoreBank,
        state: &AudioState,
        speed: f32,
        n: usize,
        out: &mut Bus,
    ) {
        let secs = n as f32 / self.rate;
        self.feel(state, secs);
        let step = MUSIC_RATE as f32 / self.rate * speed;

        let mut beat_passed = false;
        let mut depart = None;
        let mut playing = false;
        for deck in self.decks.iter_mut().flatten() {
            if deck.leaving() {
                continue;
            }
            playing = true;
            if deck.at / deck.set.beat_frames() as u64 >= deck.beats {
                deck.decide(bank, &self.mood);
                beat_passed = true;
                let on_bar = (deck.beats - 1) % BEATS_PER_BAR == 0;
                // Running for one's life does not wait for the end of the bar.
                let urgent = state.area == MusicArea::Escape;
                if state.area != deck.area && (on_bar || urgent) {
                    depart = Some(deck.area);
                }
            }
        }
        let ready = |area: MusicArea| {
            let set = set_of(area);
            bank.stem(ScoreBank::index(set.stems[0].0)).is_some()
        };
        if (!playing || depart.is_some()) && ready(state.area) {
            for deck in self.decks.iter_mut().flatten() {
                if !deck.leaving() {
                    deck.leave(if state.area == MusicArea::Escape {
                        0.18
                    } else {
                        0.9
                    });
                }
            }
            self.start(bank, state.area);
            if (depart, state.area) == (Some(MusicArea::Ruins), MusicArea::Garden) {
                self.cue(Cue::Discovery);
            }
        }

        for slot in &mut self.decks {
            if let Some(deck) = slot {
                deck.mix(bank, step, secs, n, out);
                if deck.silent() {
                    *slot = None;
                }
            }
        }

        let home = self
            .position()
            .is_some_and(|(area, _)| area == MusicArea::Resolution);
        let mut depth = 1.0f32;
        for slot in &mut self.players {
            let Some(player) = slot else { continue };
            if player.waiting {
                // The finale shares its bars with the music that carries on after it.
                player.waiting = !beat_passed || (player.cue == Cue::Finale && !home);
                if player.waiting {
                    continue;
                }
            }
            let Some(clip) = bank.cue(player.cue) else {
                *slot = None;
                continue;
            };
            let gains = (1.0, 1.0);
            let hall = bank.cue_hall(player.cue);
            let start = player.frame as usize;
            let more = read_stereo(clip, false, start, player.part, step, gains, hall, n, out);
            if player.frame < self.cue_body[player.cue as usize] {
                depth = depth.min(player.cue.duck());
            }
            let moved = player.part + step * n as f32;
            player.frame += moved as u64;
            player.part = moved.fract();
            if !more {
                *slot = None;
            }
        }
        self.dip.1 -= secs;
        self.duck.target = if self.dip.1 > 0.0 {
            depth.min(self.dip.0)
        } else {
            depth
        };
    }

    /// Gain of the score under lines, impacts and cues, before and after the block.
    pub fn duck(&mut self, secs: f32) -> (f32, f32) {
        let tau = if self.duck.target < self.duck.value() {
            0.05
        } else {
            0.45
        };
        self.duck.step(approach(secs, tau))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: Mood = Mood {
        threat: 0.0,
        stealth: 0.0,
        health: 1.0,
        boss_phase: 0,
    };

    fn heard(set: &ScoreSet, mood: Mood, bar: u64, turn: u64) -> Vec<&'static str> {
        let on = |(_, role): &&(&str, Role)| wanted(*role, &mood, bar, turn) > 0.3;
        set.stems.iter().filter(on).map(|(name, _)| *name).collect()
    }

    #[test]
    fn layers_answer_to_the_mood() {
        assert_eq!(
            heard(&GARDEN, CALM, 0, 0),
            ["garden_air", "garden_harp", "garden_flute"]
        );
        assert_eq!(heard(&GARDEN, CALM, 0, 1), ["garden_air", "garden_harp"]);
        let sneaking = Mood {
            stealth: 1.0,
            ..CALM
        };
        assert!(heard(&GARDEN, sneaking, 0, 0).contains(&"stealth_96"));
        let skirmish = Mood {
            threat: 0.35,
            ..CALM
        };
        assert!(heard(&GARDEN, skirmish, 0, 0).contains(&"fight_96_drums"));
        assert!(!heard(&GARDEN, skirmish, 0, 0).contains(&"fight_96_horns"));
        let battle = Mood {
            threat: 1.0,
            ..CALM
        };
        assert!(heard(&GARDEN, battle, 0, 0).contains(&"fight_96_horns"));
        assert!(!heard(&GARDEN, battle, 0, 0).contains(&"garden_flute"));
        let dying = Mood {
            health: 0.1,
            ..battle
        };
        assert!(!heard(&GARDEN, dying, 0, 0).contains(&"fight_96_horns"));
        assert!(heard(&GARDEN, dying, 0, 0).contains(&"fight_96_drums"));
    }

    #[test]
    fn every_boss_phase_adds_a_layer() {
        let count = |phase: u8| {
            heard(
                &TEMPLE,
                Mood {
                    boss_phase: phase,
                    ..CALM
                },
                0,
                1,
            )
            .len()
        };
        assert!(count(1) > count(0));
        assert_eq!(count(2), count(1) + 1);
        assert_eq!(count(3), count(2) + 1);
    }

    #[test]
    fn the_escape_builds_up() {
        let count = |bar: u64| heard(&ESCAPE, CALM, bar, 0).len();
        assert_eq!((count(0), count(3), count(4)), (3, 3, 4));
    }
}
