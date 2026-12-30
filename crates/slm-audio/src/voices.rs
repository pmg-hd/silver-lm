//! One-shot and held effects: a fixed pool of voices placed around the listener.

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4};

use glam::Vec3;

use crate::clip::Clip;
use crate::dsp::{BLOCK, Block, Stereo, cubic, pole};
use crate::friction::{Rubber, Rubbing};
use crate::physical::{Blow, Sounding};
use crate::ring::{Message, WORDS};
use crate::score::stingers::Cue;
use crate::sfx::{Bus, Sfx, SfxBank};

/// Sounds heard at once. A few more slots let stolen voices fade out instead of being cut.
const AUDIBLE: usize = 44;
const SLOTS: usize = 56;
/// Longest delay between both ears, in frames.
const EAR: usize = 48;
const EAR_SECS: f32 = 0.000_62;
const STEAL_SECS: f32 = 0.005;

/// A sound the game asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub sfx: Sfx,
    pub variant: u8,
    pub gain: f32,
    pub pitch: f32,
    pub place: Place,
    /// Seconds until it starts.
    pub delay: f32,
    /// Held sounds only: seconds until they let go by themselves.
    pub hold: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Inside the listener's head.
    Nowhere,
    At(Vec3),
    /// Starts at a point and then keeps its offset to the listener.
    With(Vec3),
}

/// Everything the game thread can tell the mixer besides its continuous state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Play(Shot),
    Strike(Blow),
    /// What something that slides or rolls is doing in this frame.
    Rub(Rubbing),
    /// Fade out a held sound or an interrupted vocal take.
    Release(Sfx),
    Cue(Cue),
    /// The score steps back to `depth` for a moment.
    Duck {
        depth: f32,
        secs: f32,
    },
}

impl Command {
    pub fn encode(self) -> Message {
        let mut m = [0u32; WORDS];
        match self {
            Command::Play(shot) => {
                let (tag, p) = match shot.place {
                    Place::Nowhere => (0, Vec3::ZERO),
                    Place::At(p) => (1, p),
                    Place::With(p) => (2, p),
                };
                m[0] = (shot.variant as u32) << 8 | tag << 16;
                m[1] = shot.sfx as u32;
                m[2] = shot.gain.to_bits();
                m[3] = shot.pitch.to_bits();
                m[4] = p.x.to_bits();
                m[5] = p.y.to_bits();
                m[6] = p.z.to_bits();
                m[7] = shot.delay.to_bits();
                m[8] = shot.hold.to_bits();
            }
            Command::Release(sfx) => {
                m[0] = 1;
                m[1] = sfx as u32;
            }
            Command::Cue(cue) => {
                m[0] = 2;
                m[1] = cue as u32;
            }
            Command::Duck { depth, secs } => {
                m[0] = 3;
                m[2] = depth.to_bits();
                m[3] = secs.to_bits();
            }
            Command::Strike(blow) => {
                m[0] = 4 | (blow.what as u32) << 8 | (blow.contacts as u32) << 16;
                m[1] = blow.seed;
                m[2] = blow.gain.to_bits();
                m[3] = blow.size.to_bits();
                m[4] = blow.pos.x.to_bits();
                m[5] = blow.pos.y.to_bits();
                m[6] = blow.pos.z.to_bits();
                m[7] = blow.delay.to_bits();
                m[8] = blow.contact.to_bits();
            }
            Command::Rub(rub) => {
                m[0] = 5 | (rub.what as u32) << 8 | rub.surface_index() << 16;
                m[1] = rub.key;
                m[2] = rub.speed.to_bits();
                m[3] = rub.slip.to_bits();
                m[4] = rub.pos.x.to_bits();
                m[5] = rub.pos.y.to_bits();
                m[6] = rub.pos.z.to_bits();
                m[7] = rub.load.to_bits();
                m[8] = rub.size.to_bits();
            }
        }
        m
    }

    pub fn decode(m: &Message) -> Option<Command> {
        let float = |i: usize| f32::from_bits(m[i]);
        let sfx = || Sfx::ALL.get(m[1] as usize).copied();
        Some(match m[0] & 0xFF {
            0 => {
                let p = Vec3::new(float(4), float(5), float(6));
                Command::Play(Shot {
                    sfx: sfx()?,
                    variant: (m[0] >> 8) as u8,
                    gain: float(2),
                    pitch: float(3),
                    place: match m[0] >> 16 {
                        0 => Place::Nowhere,
                        1 => Place::At(p),
                        _ => Place::With(p),
                    },
                    delay: float(7),
                    hold: float(8),
                })
            }
            1 => Command::Release(sfx()?),
            2 => Command::Cue(Cue::from_index(m[1])?),
            3 => Command::Duck {
                depth: float(2),
                secs: float(3),
            },
            4 => Command::Strike(Blow {
                what: *Sounding::ALL.get((m[0] >> 8 & 0xFF) as usize)?,
                contacts: (m[0] >> 16) as u8,
                seed: m[1],
                gain: float(2),
                size: float(3),
                pos: Vec3::new(float(4), float(5), float(6)),
                delay: float(7),
                contact: float(8),
            }),
            5 => Command::Rub(Rubbing {
                what: *Rubber::ALL.get((m[0] >> 8 & 0xFF) as usize)?,
                on: Rubbing::surface(m[0] >> 16)?,
                key: m[1],
                speed: float(2),
                slip: float(3),
                pos: Vec3::new(float(4), float(5), float(6)),
                load: float(7),
                size: float(8),
            }),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy)]
pub struct Listener {
    pub pos: Vec3,
    pub right: Vec3,
    pub forward: Vec3,
}

impl Listener {
    pub fn new(pos: Vec3, right: Vec3) -> Self {
        Self {
            pos,
            right,
            forward: Vec3::Y.cross(right).normalize_or(Vec3::NEG_Z),
        }
    }
}

/// How a sound arrives at the ears.
#[derive(Clone, Copy, Default)]
pub struct Ears {
    pub gain: [f32; 2],
    /// Low-pass coefficient per ear.
    pole: [f32; 2],
    /// Frames of delay per ear.
    delay: [usize; 2],
    /// Reverberation relative to the direct sound.
    pub wet: f32,
}

impl Ears {
    pub fn inside() -> Self {
        Self {
            gain: [FRAC_1_SQRT_2; 2],
            pole: [1.0; 2],
            delay: [0; 2],
            wet: 1.0,
        }
    }

    pub fn place(listener: &Listener, pos: Vec3, reach: f32, rate: f32) -> Self {
        let to = pos - listener.pos;
        let distance = to.length().min(1_000.0);
        let direction = to.normalize_or_zero();
        let level = reach / (reach + (distance - reach).max(0.0) * 1.15);
        // Close sounds surround the head: they lose direction instead of jumping between ears.
        let side = direction.dot(listener.right) * distance / (distance + 1.4);
        let angle = (side + 1.0) * FRAC_PI_4;
        let behind = (-direction.dot(listener.forward)).max(0.0);
        let air = (19_000.0 * (-distance / 60.0).exp()).max(700.0) * (1.0 - 0.45 * behind);
        let lag = (side.abs() * EAR_SECS * rate) as usize;
        Self {
            gain: [level * angle.cos(), level * angle.sin()],
            pole: [
                pole(air * (1.0 - 0.55 * side.max(0.0)), rate),
                pole(air * (1.0 - 0.55 * (-side).max(0.0)), rate),
            ],
            delay: if side > 0.0 {
                [lag.min(EAR), 0]
            } else {
                [0, lag.min(EAR)]
            },
            wet: level.powf(-0.45).min(2.5),
        }
    }
}

/// Reads a clip at any speed.
#[derive(Clone, Copy, Default)]
pub struct Cursor {
    frame: usize,
    part: f32,
}

impl Cursor {
    /// Fills `out[..n]` and advances. Returns the frames written; fewer than `n` means the end.
    pub fn read_mono(&mut self, clip: &Clip, looped: bool, step: f32, out: &mut [f32]) -> usize {
        let (data, frames) = (clip.data(), clip.frames());
        let scale = clip.scale;
        for (i, x) in out.iter_mut().enumerate() {
            if self.frame >= frames {
                if !looped {
                    return i;
                }
                self.frame %= frames;
            }
            // Guard frames make `frame + 3` valid for every frame of the clip.
            let near = &data[self.frame..self.frame + 4];
            *x = scale
                * cubic(
                    near[0] as f32,
                    near[1] as f32,
                    near[2] as f32,
                    near[3] as f32,
                    self.part,
                );
            self.part += step;
            let whole = self.part as usize;
            self.frame += whole;
            self.part -= whole as f32;
        }
        out.len()
    }
}

/// Applies the ears to a mono block. Held in a struct because filters and ear delay remember.
#[derive(Clone, Copy)]
pub struct Spatializer {
    past: [f32; EAR],
    low: [f32; 2],
    /// Gains at the end of the last block; `None` before the first one.
    gain: Option<[f32; 2]>,
}

impl Default for Spatializer {
    fn default() -> Self {
        Self {
            past: [0.0; EAR],
            low: [0.0; 2],
            gain: None,
        }
    }
}

impl Spatializer {
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        input: &Block,
        n: usize,
        ears: &Ears,
        gain: f32,
        send: f32,
        out: &mut Stereo,
        room: &mut Stereo,
    ) {
        let target = [ears.gain[0] * gain, ears.gain[1] * gain];
        let from = self.gain.unwrap_or(target);
        let mut line = [0.0f32; EAR + BLOCK];
        line[..EAR].copy_from_slice(&self.past);
        line[EAR..EAR + n].copy_from_slice(&input[..n]);
        let wet = send * ears.wet;
        for side in 0..2 {
            let source = &line[EAR - ears.delay[side]..][..n];
            let step = (target[side] - from[side]) / n as f32;
            let (mut level, mut low) = (from[side], self.low[side]);
            let pole = ears.pole[side];
            let (dry, tail) = (&mut out[side][..n], &mut room[side][..n]);
            for i in 0..n {
                low += (source[i] - low) * pole;
                level += step;
                let x = low * level;
                dry[i] += x;
                tail[i] += x * wet;
            }
            self.low[side] = low;
        }
        self.past.copy_from_slice(&line[n..n + EAR]);
        self.gain = Some(target);
    }
}

#[derive(Clone, Copy)]
struct Voice {
    sfx: Sfx,
    variant: u8,
    bus: Bus,
    priority: u8,
    looped: bool,
    cursor: Cursor,
    pitch: f32,
    gain: f32,
    place: Place,
    /// Frames until the first one is heard.
    delay: u32,
    /// Seconds a held sound has left.
    hold: f32,
    /// Held sounds rise and fall; stolen voices only fall.
    level: f32,
    /// Change of `level` per second. Negative once the voice is leaving.
    slope: f32,
    ears: Spatializer,
    /// Loudness at the ears during the last block, to choose victims.
    heard: f32,
    age: u32,
}

pub struct Voices {
    rate: f32,
    slots: [Option<Voice>; SLOTS],
    started: u32,
}

/// Buses the voices are mixed into.
pub struct Outputs<'a> {
    pub voice_gain: f32,
    pub world: &'a mut Stereo,
    pub world_room: &'a mut Stereo,
    pub mind: &'a mut Stereo,
    pub interface: &'a mut Stereo,
}

impl Voices {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate as f32,
            slots: [None; SLOTS],
            started: 0,
        }
    }

    pub fn active(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    pub fn start(&mut self, shot: &Shot, listener: &Listener) {
        let spec = shot.sfx.spec();
        let place = match shot.place {
            Place::With(p) => Place::With(p - listener.pos),
            other => other,
        };
        let voice = Voice {
            sfx: shot.sfx,
            variant: shot.variant,
            bus: spec.bus,
            priority: spec.priority,
            looped: spec.looped,
            cursor: Cursor::default(),
            pitch: shot.pitch.clamp(0.1, 8.0),
            gain: shot.gain.clamp(0.0, 4.0),
            place,
            delay: (shot.delay.clamp(0.0, 30.0) * self.rate) as u32,
            hold: if spec.looped {
                shot.hold
            } else {
                f32::INFINITY
            },
            level: if spec.looped { 0.0 } else { 1.0 },
            slope: if spec.looped { 1.0 / 0.05 } else { 0.0 },
            ears: Spatializer::default(),
            heard: 1.0,
            age: self.started,
        };
        let far = match place {
            Place::At(p) => p.distance(listener.pos) > 45.0 * spec.reach.max(4.0),
            _ => false,
        };
        if far || voice.gain <= 0.0 {
            return;
        }

        // A hit can interrupt an exhalation. Fade the old take across the onset of the new one.
        let same = |v: &Voice| {
            (v.sfx == shot.sfx || (spec.bus == Bus::Voice && v.bus == Bus::Voice)) && v.slope >= 0.0
        };
        if spec.looped
            && let Some(held) = self.slots.iter_mut().flatten().find(|v| same(v))
        {
            // Tremors in quick succession are one long tremor that follows the latest strength.
            held.hold = held.hold.max(voice.hold);
            let settled = held.gain + (voice.gain - held.gain) * 0.3;
            held.gain = voice.gain.max(settled);
            return;
        }
        if self.slots.iter().flatten().filter(|v| same(v)).count() >= spec.max as usize {
            self.steal(|v| same(v).then_some((0, v.age as f32)));
        }
        if self
            .slots
            .iter()
            .flatten()
            .filter(|v| v.slope >= 0.0)
            .count()
            >= AUDIBLE
        {
            let own = spec.priority;
            self.steal(|v| {
                (v.slope >= 0.0 && v.priority <= own).then_some((v.priority as u32, v.heard))
            });
        }
        let audible = self
            .slots
            .iter()
            .flatten()
            .filter(|v| v.slope >= 0.0)
            .count()
            < AUDIBLE;
        if let (true, Some(slot)) = (audible, self.slots.iter_mut().find(|s| s.is_none())) {
            *slot = Some(voice);
            self.started = self.started.wrapping_add(1);
        }
    }

    /// Lets the voice with the lowest score fade out quickly.
    fn steal(&mut self, score: impl Fn(&Voice) -> Option<(u32, f32)>) {
        let victim = self
            .slots
            .iter_mut()
            .flatten()
            .filter_map(|v| score(v).map(|s| (s, v)))
            .min_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        if let Some((_, voice)) = victim {
            voice.slope = -1.0 / STEAL_SECS;
        }
    }

    pub fn release(&mut self, sfx: Sfx) {
        for voice in self.slots.iter_mut().flatten() {
            if voice.sfx == sfx && (voice.looped || voice.bus == Bus::Voice) {
                voice.slope = -1.0 / 0.12;
            }
        }
    }

    /// `slow` is the playback speed of the world. While `frozen`, world voices wait.
    pub fn mix(
        &mut self,
        bank: &SfxBank,
        listener: &Listener,
        slow: f32,
        frozen: bool,
        n: usize,
        out: &mut Outputs,
    ) {
        let secs = n as f32 / self.rate;
        let base = bank.rate as f32 / self.rate;
        for slot in &mut self.slots {
            let Some(voice) = slot else { continue };
            if frozen && voice.bus != Bus::Interface {
                continue;
            }
            if voice.delay >= n as u32 {
                voice.delay -= n as u32;
                continue;
            }
            let Some(clip) = bank.clip(voice.sfx, voice.variant) else {
                *slot = None;
                continue;
            };
            let speed = if voice.bus == Bus::World { slow } else { 1.0 };
            let step = (base * voice.pitch * speed).max(1e-3);
            let mut mono = [0.0f32; BLOCK];
            let start = std::mem::take(&mut voice.delay) as usize;
            let wanted = n - start;
            let got = voice
                .cursor
                .read_mono(clip, voice.looped, step, &mut mono[start..n]);

            if voice.looped {
                voice.hold -= secs;
                if voice.hold <= 0.0 && voice.slope >= 0.0 {
                    voice.slope = -1.0 / 0.25;
                }
            }
            let mut gone = got < wanted;
            if voice.slope != 0.0 {
                let from = voice.level;
                voice.level = (from + voice.slope * secs).clamp(0.0, 1.0);
                let ramp = (voice.level - from) / n as f32;
                for (i, x) in mono[..n].iter_mut().enumerate() {
                    *x *= from + ramp * (i + 1) as f32;
                }
                gone |= voice.slope < 0.0 && voice.level <= 0.0;
            }

            let spec = voice.sfx.spec();
            let ears = match voice.place {
                Place::Nowhere => Ears::inside(),
                Place::At(p) => Ears::place(listener, p, spec.reach, self.rate),
                Place::With(offset) => {
                    Ears::place(listener, listener.pos + offset, spec.reach, self.rate)
                }
            };
            let gain = if voice.bus == Bus::Voice {
                voice.gain * out.voice_gain
            } else {
                voice.gain
            };
            voice.heard = gain * voice.level * ears.gain[0].max(ears.gain[1]);
            let bus = match voice.bus {
                Bus::World => &mut *out.world,
                Bus::Mind | Bus::Voice => &mut *out.mind,
                Bus::Interface => &mut *out.interface,
            };
            voice
                .ears
                .run(&mono, n, &ears, gain, spec.send, bus, out.world_room);
            if gone {
                *slot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slm_core::events::SurfaceKind;

    #[test]
    fn commands_survive_encoding() {
        let shot = Shot {
            sfx: Sfx::GateThud,
            variant: 1,
            gain: 0.7,
            pitch: 1.2,
            place: Place::With(Vec3::new(1.0, -2.0, 3.5)),
            delay: 0.25,
            hold: 2.0,
        };
        for command in [
            Command::Play(shot),
            Command::Play(Shot {
                place: Place::Nowhere,
                ..shot
            }),
            Command::Release(Sfx::Quake),
            Command::Strike(Blow {
                contacts: 3,
                seed: 77,
                delay: 0.1,
                ..Blow::on(Sounding::Slab, Vec3::new(1.0, 2.0, -3.0))
            }),
            Command::Rub(Rubbing {
                key: 9,
                what: Rubber::Shield,
                on: SurfaceKind::Crystal,
                pos: Vec3::new(4.0, 0.5, -1.0),
                speed: 3.0,
                slip: 0.4,
                load: 0.8,
                size: 1.2,
            }),
            Command::Cue(Cue::Relic),
            Command::Duck {
                depth: 0.5,
                secs: 2.0,
            },
        ] {
            assert_eq!(Command::decode(&command.encode()), Some(command));
        }
        assert_eq!(Command::decode(&[0xFF; WORDS]), None);
    }

    #[test]
    fn ears_know_left_from_right_and_near_from_far() {
        let listener = Listener::new(Vec3::ZERO, Vec3::X);
        assert!((listener.forward - Vec3::NEG_Z).length() < 1e-6);
        let ears = |p: Vec3| Ears::place(&listener, p, 6.0, 48_000.0);
        let right = ears(Vec3::new(8.0, 0.0, 0.0));
        assert!(right.gain[1] > right.gain[0] * 3.0);
        assert!(right.delay[0] > 15 && right.delay[1] == 0);
        assert!(right.pole[0] < right.pole[1]);
        let (near, far) = (
            ears(Vec3::new(0.0, 0.0, -3.0)),
            ears(Vec3::new(0.0, 0.0, -60.0)),
        );
        assert!(near.gain[0] > far.gain[0] * 6.0 && near.pole[0] > far.pole[0]);
        let behind = ears(Vec3::new(0.0, 0.0, 3.0));
        assert!(behind.pole[0] < near.pole[0]);
    }
}
