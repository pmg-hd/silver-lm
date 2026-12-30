//! Audio-thread half: turns commands and state into sound. Nothing here allocates, locks or waits.

use std::f32::consts::TAU;
use std::sync::Arc;

use slm_core::audio::{AudioState, MusicArea};

use crate::clip::ScoreBank;
use crate::director::{Bus, Director};
use crate::dsp::{BLOCK, Glide, Limiter, Reverb, Room, Stereo, StereoLowpass, approach};
use crate::friction::Friction;
use crate::physical::Physical;
use crate::ring::Receiver;
use crate::sfx::{Ambience, Sfx, SfxBank};
use crate::shared::Shared;
use crate::voices::{Command, Cursor, Ears, Listener, Outputs, Place, Shot, Spatializer, Voices};

const SILENCE: Stereo = [[0.0; BLOCK]; 2];
const OPEN: f32 = 20_000.0;

/// Final trims that put the score at its place below the effects.
const MUSIC_TRIM: f32 = 0.85;
const EFFECTS_TRIM: f32 = 2.0;
const INTERFACE_TRIM: f32 = 1.8;
/// -1.5 dBFS: the converter's curve between two samples stays below -1 dB.
const CEILING: f32 = 0.84;

/// How a place answers to sound, and how much of the answer is heard.
fn room_of(area: MusicArea) -> (Room, f32) {
    let (decay, damping, low_cut, level) = match area {
        MusicArea::Title => (3.0, 5_000.0, 180.0, 0.7),
        MusicArea::Ruins => (4.2, 4_600.0, 170.0, 1.0),
        MusicArea::Garden => (1.3, 5_500.0, 260.0, 0.35),
        MusicArea::Temple => (5.0, 5_200.0, 160.0, 0.95),
        MusicArea::Escape => (2.0, 4_500.0, 240.0, 0.45),
        MusicArea::Resolution => (2.4, 5_000.0, 240.0, 0.45),
    };
    (
        Room {
            decay,
            damping,
            low_cut,
        },
        level,
    )
}

/// Dark and close: water carries lows far and swallows highs.
const DEEP: Room = Room {
    decay: 2.6,
    damping: 700.0,
    low_cut: 70.0,
};
const HALL: Room = Room {
    decay: 2.7,
    damping: 5_200.0,
    low_cut: 190.0,
};

/// An endless spatial sound with a fixed source.
struct Beacon {
    bed: Ambience,
    reach: f32,
    cursor: Cursor,
    ears: Spatializer,
}

impl Beacon {
    fn new(bed: Ambience, reach: f32) -> Self {
        Self {
            bed,
            reach,
            cursor: Cursor::default(),
            ears: Spatializer::default(),
        }
    }
}

/// An endless stereo bed.
#[derive(Default)]
struct Bed {
    frame: usize,
    part: f32,
}

impl Bed {
    /// Adds the clip with a gain ramp.
    fn mix(
        &mut self,
        clip: &crate::clip::Clip,
        step: f32,
        gain: (f32, f32),
        n: usize,
        out: &mut Stereo,
    ) {
        let (data, frames) = (clip.data(), clip.frames());
        let slope = (gain.1 - gain.0) / n as f32;
        let mut level = gain.0;
        for i in 0..n {
            if self.frame >= frames {
                self.frame %= frames;
            }
            // A bed is noise or a low drone: a straight line between samples is enough.
            let p = &data[self.frame * 2 + 2..self.frame * 2 + 6];
            level += slope;
            let k = level * clip.scale;
            out[0][i] += (p[0] as f32 + (p[2] as f32 - p[0] as f32) * self.part) * k;
            out[1][i] += (p[1] as f32 + (p[3] as f32 - p[1] as f32) * self.part) * k;
            self.part += step;
            let whole = self.part as usize;
            self.frame += whole;
            self.part -= whole as f32;
        }
    }
}

/// Every control of the mix that glides.
struct Desk {
    master: Glide,
    music: Glide,
    effects: Glide,
    voice: Glide,
    interface: Glide,
    /// 1 while playing, 0 while a menu is open.
    awake: Glide,
    depth: Glide,
    wind: Glide,
    abyss: Glide,
    room: Glide,
    slow: Glide,
    faint: Glide,
    /// Room the score leaves for what is happening right now.
    space: Glide,
}

/// Mixes the game. Lives on the audio thread.
pub struct AudioRenderer {
    rate: f32,
    shared: Arc<Shared>,
    sounds: Arc<SfxBank>,
    score: Arc<ScoreBank>,
    inbox: Receiver,
    voices: Voices,
    physical: Physical,
    friction: Friction,
    director: Director,
    desk: Desk,
    hall: Reverb,
    world_room: Reverb,
    room: Room,
    score_filter: [StereoLowpass; 2],
    world_filter: StereoLowpass,
    limiter: Limiter,
    beacons: [Beacon; 2],
    wind: Bed,
    underwater: Bed,
    abyss: Bed,
    gusts: f32,
    next_beat: f32,
    beat_variant: u8,
}

impl AudioRenderer {
    /// Whether every effect can be heard already. The score takes longer.
    pub fn effects_ready(&self) -> bool {
        self.sounds.complete()
    }

    pub(crate) fn new(
        rate: u32,
        shared: Arc<Shared>,
        sounds: Arc<SfxBank>,
        score: Arc<ScoreBank>,
        inbox: Receiver,
    ) -> Self {
        let volumes = shared.volumes();
        let (room, level) = room_of(shared.state().area);
        Self {
            rate: rate as f32,
            shared,
            sounds,
            score,
            inbox,
            voices: Voices::new(rate),
            physical: Physical::new(rate),
            friction: Friction::new(rate),
            director: Director::new(rate),
            desk: Desk {
                master: Glide::new(volumes.master),
                music: Glide::new(volumes.music),
                effects: Glide::new(volumes.effects),
                voice: Glide::new(volumes.voice),
                interface: Glide::new(volumes.interface),
                awake: Glide::new(1.0),
                depth: Glide::new(0.0),
                wind: Glide::new(0.0),
                abyss: Glide::new(0.0),
                room: Glide::new(level),
                slow: Glide::new(1.0),
                faint: Glide::new(0.0),
                space: Glide::new(1.0),
            },
            hall: Reverb::new(rate, 0.024, 1.0, HALL),
            world_room: Reverb::new(rate, 0.012, 0.86, room),
            room,
            score_filter: Default::default(),
            world_filter: StereoLowpass::default(),
            limiter: Limiter::new(rate, CEILING),
            beacons: [
                Beacon::new(Ambience::Waterfall, 9.0),
                Beacon::new(Ambience::Core, 7.0),
            ],
            wind: Bed::default(),
            underwater: Bed::default(),
            abyss: Bed::default(),
            gusts: 0.0,
            next_beat: 0.0,
            beat_variant: 0,
        }
    }

    /// Fills interleaved stereo frames.
    pub fn fill(&mut self, out: &mut [f32]) {
        for chunk in out.chunks_mut(BLOCK * 2) {
            let n = chunk.len() / 2;
            if n == 0 {
                chunk.fill(0.0);
                return;
            }
            let [left, right] = self.block(n);
            for (frame, (l, r)) in chunk
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(left.iter().zip(&right))
            {
                *frame = [*l, *r];
            }
        }
    }

    /// Sounds currently playing, for diagnostics.
    pub fn active_voices(&self) -> usize {
        self.voices.active() + self.physical.active() + self.friction.active()
    }

    /// Area the score is in and seconds since it entered, for diagnostics.
    pub fn score_position(&self) -> Option<(MusicArea, f32)> {
        let rate = crate::score::MUSIC_RATE as f32;
        self.director
            .position()
            .map(|(area, at)| (area, at as f32 / rate))
    }

    fn receive(&mut self, listener: &Listener) {
        while let Some(message) = self.inbox.receive() {
            match Command::decode(&message) {
                Some(Command::Play(shot)) => self.voices.start(&shot, listener),
                Some(Command::Strike(blow)) => {
                    if let Some(bodies) = self.sounds.bodies() {
                        self.physical.strike(bodies, &blow, listener);
                    }
                }
                Some(Command::Rub(rub)) => self.friction.rub(&rub),
                Some(Command::Release(sfx)) => self.voices.release(sfx),
                Some(Command::Cue(cue)) => self.director.cue(cue),
                Some(Command::Duck { depth, secs }) => self.director.dip(depth, secs),
                None => {}
            }
        }
    }

    /// The heart speeds up as health runs out, and stops with it.
    fn heartbeat(&mut self, state: &AudioState, secs: f32, listener: &Listener) {
        const FEAR: f32 = 0.3;
        if state.health <= 0.0 || state.health >= FEAR || state.paused {
            self.next_beat = 0.25;
            return;
        }
        self.next_beat -= secs;
        if self.next_beat <= 0.0 {
            let near_end = 1.0 - state.health / FEAR;
            self.next_beat += 0.98 - 0.36 * near_end;
            self.beat_variant ^= 1;
            let shot = Shot {
                sfx: Sfx::Heartbeat,
                variant: self.beat_variant,
                gain: 0.6 + 0.4 * near_end,
                pitch: 1.0,
                place: Place::Nowhere,
                delay: 0.0,
                hold: 0.0,
            };
            self.voices.start(&shot, listener);
        }
    }

    fn block(&mut self, n: usize) -> Stereo {
        let state = self.shared.state();
        let volumes = self.shared.volumes();
        let listener = Listener::new(state.listener_pos, state.listener_right);
        let secs = n as f32 / self.rate;
        self.receive(&listener);
        self.heartbeat(&state, secs, &listener);

        let desk = &mut self.desk;
        let quick = approach(secs, 0.02);
        let soft = approach(secs, 0.12);
        let lazy = approach(secs, 0.6);
        desk.master.target = volumes.master;
        desk.music.target = volumes.music;
        desk.effects.target = volumes.effects;
        desk.voice.target = volumes.voice;
        desk.interface.target = volumes.interface;
        desk.awake.target = if state.paused { 0.0 } else { 1.0 };
        desk.depth.target = state.underwater;
        desk.slow.target = state.time_scale.clamp(0.05, 1.5);
        desk.faint.target = if state.health <= 0.0 {
            1.0
        } else {
            1.0 - ((state.health - 0.08) / 0.24).clamp(0.0, 1.0)
        };
        let master = desk.master.step(quick);
        let effects = desk.effects.step(quick);
        let interface = desk.interface.step(quick);
        let awake = desk.awake.step(approach(secs, 0.05));
        let (_, depth) = desk.depth.step(soft);
        let (_, slow) = desk.slow.step(approach(secs, 0.05));
        let (_, faint) = desk.faint.step(lazy);
        let bent = (1.0 - slow).clamp(0.0, 1.0);

        // --- World ---
        let frozen = state.paused && awake.1 < 0.001;
        let mut world = SILENCE;
        let mut excited = SILENCE;
        let mut mind = SILENCE;
        let mut menu = SILENCE;
        // Slow motion lowers the world by up to an octave, far less than it slows it down.
        let world_speed = slow.max(0.1).powf(0.45);
        let mut outputs = Outputs {
            voice_gain: desk.voice.step(quick).1,
            world: &mut world,
            world_room: &mut excited,
            mind: &mut mind,
            interface: &mut menu,
        };
        self.voices.mix(
            &self.sounds,
            &listener,
            world_speed,
            frozen,
            n,
            &mut outputs,
        );
        if let Some(bodies) = self.sounds.bodies().filter(|_| !frozen) {
            let physical = &mut self.physical;
            physical.mix(bodies, &listener, world_speed, n, &mut world, &mut excited);
            let friction = &mut self.friction;
            friction.mix(bodies, &listener, world_speed, n, &mut world, &mut excited);
        }
        let space = self.make_space(&world, &mind, secs, n);
        self.ambience(
            &state,
            &listener,
            world_speed,
            secs,
            n,
            &mut world,
            &mut excited,
        );

        let muffle = open_to(420.0, depth) * open_to(1_500.0, bent * 0.85) / OPEN;
        self.world_filter.run(&mut world, n, muffle, self.rate);

        let (target, level) = room_of(state.area);
        let mix = |a: f32, b: f32| a + (b - a) * depth;
        self.room = Room {
            decay: mix(target.decay, DEEP.decay),
            damping: mix(target.damping, DEEP.damping),
            low_cut: mix(target.low_cut, DEEP.low_cut),
        };
        self.world_room.morph(self.room, lazy);
        self.desk.room.target = mix(level, 0.8);
        let (_, room_level) = self.desk.room.step(lazy);
        for plane in &mut excited {
            for x in &mut plane[..n] {
                *x *= room_level;
            }
        }
        let [excited_l, excited_r] = &excited;
        let [world_l, world_r] = &mut world;
        self.world_room
            .run([excited_l, excited_r], [world_l, world_r], n);

        // --- Score ---
        let mut bus = Bus {
            dry: SILENCE,
            hall: SILENCE,
        };
        let score_speed = 1.0 - 0.16 * bent;
        self.director
            .mix(&self.score, &state, score_speed, n, &mut bus);
        let veil = open_to(650.0, depth)
            .min(open_to(1_300.0, bent * 0.8))
            .min(open_to(2_200.0, faint * 0.8))
            .min(open_to(3_500.0, 1.0 - awake.1));
        self.score_filter[0].run(&mut bus.dry, n, veil, self.rate);
        self.score_filter[1].run(&mut bus.hall, n, veil, self.rate);
        let [dry_l, dry_r] = &mut bus.dry;
        let [hall_l, hall_r] = &bus.hall;
        self.hall.run([hall_l, hall_r], [dry_l, dry_r], n);

        let desk = &mut self.desk;
        let music = desk.music.step(quick);
        desk.abyss.target = depth;
        let abyss = desk.abyss.step(lazy);
        let deep = self
            .sounds
            .ambience(Ambience::Abyss)
            .filter(|_| abyss.1 > 1e-4);
        if let Some(clip) = deep {
            let step = self.sounds.rate as f32 / self.rate * score_speed;
            self.abyss.mix(clip, step, abyss, n, &mut bus.dry);
        }
        let duck = self.director.duck(secs);
        let rest = |awake: f32| 0.45 + 0.55 * awake;
        let score_gain = (
            music.0 * duck.0 * space.0 * rest(awake.0) * MUSIC_TRIM,
            music.1 * duck.1 * space.1 * rest(awake.1) * MUSIC_TRIM,
        );
        let world_gain = (
            effects.0 * awake.0 * EFFECTS_TRIM,
            effects.1 * awake.1 * EFFECTS_TRIM,
        );

        // --- Sum ---
        let mut out = SILENCE;
        let ramp =
            |(from, to): (f32, f32), i: usize| from + (to - from) * (i + 1) as f32 / n as f32;
        for i in 0..n {
            let (score, world_level) = (ramp(score_gain, i), ramp(world_gain, i));
            let (menu_level, master) = (ramp(interface, i) * INTERFACE_TRIM, ramp(master, i));
            for side in 0..2 {
                let x = bus.dry[side][i] * score
                    + saturate((world[side][i] + mind[side][i]) * world_level)
                    + menu[side][i] * menu_level;
                out[side][i] = x * master;
            }
        }
        let [left, right] = &mut out;
        self.limiter.run(left, right, n);
        out
    }

    /// The louder the action, the further the score steps back, by 5 dB at most. Returns its gain
    /// before and after the block.
    fn make_space(&mut self, world: &Stereo, mind: &Stereo, secs: f32, n: usize) -> (f32, f32) {
        let mut energy = 0.0;
        for side in 0..2 {
            for (a, b) in world[side][..n].iter().zip(&mind[side][..n]) {
                energy += (a + b) * (a + b);
            }
        }
        let loud = (energy / (2 * n) as f32).sqrt() * EFFECTS_TRIM * self.desk.effects.value();
        let space = &mut self.desk.space;
        space.target = 1.0 - 0.44 * ((loud - 0.02) / 0.16).clamp(0.0, 1.0);
        let tau = if space.target < space.value() {
            0.012
        } else {
            0.28
        };
        space.step(approach(secs, tau))
    }

    #[allow(clippy::too_many_arguments)]
    fn ambience(
        &mut self,
        state: &AudioState,
        listener: &Listener,
        speed: f32,
        secs: f32,
        n: usize,
        world: &mut Stereo,
        excited: &mut Stereo,
    ) {
        if state.paused && self.desk.awake.value() < 0.001 {
            return;
        }
        let dry = 1.0 - state.underwater;
        // Gusts: two slow waves that never line up the same way twice.
        self.gusts = (self.gusts + secs) % 10_000.0;
        let gust = 0.78
            + 0.14 * (TAU * 0.071 * self.gusts).sin()
            + 0.08 * (TAU * 0.173 * self.gusts).sin();
        self.desk.wind.target = state.wind * (0.35 + 0.65 * state.wind) * gust * dry;
        let wind = self.desk.wind.step(approach(secs, 0.35));
        let step = self.sounds.rate as f32 / self.rate * speed;
        let air = self
            .sounds
            .ambience(Ambience::Wind)
            .filter(|_| wind.1 > 1e-4);
        if let Some(clip) = air {
            let pitch = 0.86 + 0.30 * state.wind;
            self.wind.mix(clip, step * pitch, wind, n, world);
        }
        let depth = self.desk.depth.value();
        let water = self
            .sounds
            .ambience(Ambience::Underwater)
            .filter(|_| depth > 1e-4);
        if let Some(clip) = water {
            self.underwater.mix(clip, step, (depth, depth), n, world);
        }

        // The title screen has no world around it.
        let level = if state.area == MusicArea::Title {
            0.0
        } else {
            1.0
        };
        for (beacon, pos) in self
            .beacons
            .iter_mut()
            .zip([state.waterfall_pos, state.core_pos])
        {
            if level == 0.0 || pos.distance(listener.pos) > beacon.reach * 40.0 {
                continue;
            }
            let Some(clip) = self.sounds.ambience(beacon.bed) else {
                continue;
            };
            let mut mono = [0.0; BLOCK];
            beacon.cursor.read_mono(clip, true, step, &mut mono[..n]);
            let ears = Ears::place(listener, pos, beacon.reach, self.rate);
            beacon
                .ears
                .run(&mono, n, &ears, level, 0.06, world, excited);
        }
    }
}

/// Rounds off the first milliseconds of loud impacts, so that the limiter does not have to pull
/// the whole mix down for them.
#[inline(always)]
fn saturate(x: f32) -> f32 {
    const KNEE: f32 = 0.55;
    let size = x.abs();
    if size <= KNEE {
        return x;
    }
    let over = (size - KNEE) / (0.95 - KNEE);
    (KNEE + (0.95 - KNEE) * over / (1.0 + over)).copysign(x)
}

/// Cutoff between fully open and `closed`, equal steps for the ear.
fn open_to(closed: f32, amount: f32) -> f32 {
    OPEN * (closed / OPEN).powf(amount.clamp(0.0, 1.0))
}
