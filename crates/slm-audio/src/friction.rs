//! Things that slide, scrape and roll, computed while they do. Two surfaces that rub trip over each
//! other's bumps: the faster they go and the finer the bumps, the higher the noise. That push is
//! heard directly, and it makes whatever is solid on either side ring.

use glam::Vec3;
use slm_core::events::SurfaceKind;

use crate::dsp::{BLOCK, Block, Stereo, approach, pole};
use crate::physical::{Bank, Bodies, Chance, Resonator, Sounding};
use crate::sfx::{db, peak_level};
use crate::voices::{Ears, Listener, Spatializer};

/// Things rubbing at once.
const SLOTS: usize = 14;
/// Seconds without news after which something is taken to have stopped.
const FORGET: f32 = 0.25;

macro_rules! rubbers {
    ($($(#[$doc:meta])* $name:ident = $nature:expr;)*) => {
        /// What moves over a surface.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Rubber { $($(#[$doc])* $name),* }

        impl Rubber {
            pub const ALL: &'static [Rubber] = &[$(Rubber::$name),*];

            fn nature(self) -> Nature {
                match self { $(Rubber::$name => $nature),* }
            }
        }
    };
}

struct Nature {
    /// What rings along, and how much of the sound that is, 0 to 1.
    body: Sounding,
    ring: f32,
    /// Loudest 50 ms in dB below full scale at `pace` metres per second over stone.
    level: f32,
    pace: f32,
    /// Size of its edge: 1 is a boot. Smaller ones follow finer bumps and sound higher.
    edge: f32,
    reach: f32,
    send: f32,
}

fn nature(
    (body, ring): (Sounding, f32),
    (level, pace): (f32, f32),
    edge: f32,
    (reach, send): (f32, f32),
) -> Nature {
    Nature {
        body,
        ring,
        level,
        pace,
        edge,
        reach,
        send,
    }
}

rubbers! {
    /// Silver sliding: soles, greaves and a hand.
    Boots = nature((Sounding::Armour, 0.10), (-28.0, 7.0), 1.0, (6.0, 0.20));
    /// Her glove along a wall.
    Hand = nature((Sounding::Flesh, 0.0), (-36.0, 7.0), 1.5, (6.0, 0.25));
    Blade = nature((Sounding::Blade, 0.55), (-26.0, 10.0), 0.45, (9.0, 0.35));
    Shield = nature((Sounding::Shield, 0.60), (-20.0, 2.5), 1.3, (16.0, 0.45));
    Sheet = nature((Sounding::Sheet, 0.60), (-29.0, 2.0), 0.7, (9.0, 0.30));
    Beam = nature((Sounding::Beam, 0.55), (-30.0, 2.0), 0.6, (9.0, 0.30));
    Rock = nature((Sounding::Rock, 0.40), (-31.0, 2.0), 1.2, (9.0, 0.28));
    Casing = nature((Sounding::Casing, 0.75), (-39.0, 1.0), 0.3, (5.0, 0.30));
}

/// How a surface feels to whatever slides over it.
struct Ground {
    /// Distance between bumps in metres.
    grain: f32,
    /// Loose grit and joints met per metre, and how much they stand out.
    grit: f32,
    crackle: f32,
    /// What rings under it.
    body: Option<Sounding>,
    /// Decibels compared with stone.
    level: f32,
}

fn ground(surface: SurfaceKind) -> Ground {
    let ground = |grain, (grit, crackle), body, level| Ground {
        grain,
        grit,
        crackle,
        body,
        level,
    };
    match surface {
        SurfaceKind::Stone => ground(0.0040, (70.0, 9.0), Some(Sounding::Slab), 0.0),
        SurfaceKind::Metal => ground(0.0026, (24.0, 8.0), Some(Sounding::Panel), 0.0),
        SurfaceKind::Crystal => ground(0.0020, (16.0, 7.0), Some(Sounding::Crystal), -1.0),
        SurfaceKind::Dirt => ground(0.0075, (150.0, 6.0), None, -1.0),
        SurfaceKind::Grass => ground(0.0019, (90.0, 4.0), None, -4.0),
        SurfaceKind::Water => ground(0.0034, (60.0, 5.0), None, -2.0),
    }
}

const SURFACES: [SurfaceKind; 6] = [
    SurfaceKind::Stone,
    SurfaceKind::Grass,
    SurfaceKind::Dirt,
    SurfaceKind::Water,
    SurfaceKind::Metal,
    SurfaceKind::Crystal,
];

/// The share of the ringing that belongs to the ground.
const GROUND_RING: f32 = 0.35;

/// What one contact is doing right now. Sent again every frame while it lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rubbing {
    /// Tells one contact from the others.
    pub key: u32,
    pub what: Rubber,
    pub on: SurfaceKind,
    pub pos: Vec3,
    /// Metres per second.
    pub speed: f32,
    /// 1 slides, 0 rolls without slipping.
    pub slip: f32,
    /// How firmly it presses; 0 lets go.
    pub load: f32,
    /// Size of this very thing, see [`crate::physical::Blow::size`].
    pub size: f32,
}

impl Rubbing {
    pub fn surface(index: u32) -> Option<SurfaceKind> {
        SURFACES.get(index as usize).copied()
    }

    pub fn surface_index(self) -> u32 {
        SURFACES.iter().position(|&s| s == self.on).unwrap_or(0) as u32
    }
}

/// Gains that bring every pair of things to the level it is meant to have.
pub struct Levels(Vec<Gains>);

#[derive(Clone, Copy, Default)]
struct Gains {
    noise: f32,
    body: f32,
    ground: f32,
}

impl Levels {
    pub fn new(banks: &[Bank], rate: u32) -> Self {
        let mut all = Vec::new();
        for &what in Rubber::ALL {
            for on in SURFACES {
                all.push(measure(banks, what, on, rate));
            }
        }
        Self(all)
    }

    fn of(&self, what: Rubber, on: SurfaceKind) -> Gains {
        let on = SURFACES.iter().position(|&s| s == on).unwrap_or(0);
        self.0[what as usize * SURFACES.len() + on]
    }
}

/// Listens to every part of the sound by itself and works out how loud it has to be.
fn measure(banks: &[Bank], what: Rubber, on: SurfaceKind, rate: u32) -> Gains {
    let nature = what.nature();
    let target = db(nature.level + ground(on).level);
    let rubbing = Rubbing {
        key: 0,
        what,
        on,
        pos: Vec3::ZERO,
        speed: nature.pace,
        slip: 1.0,
        load: 1.0,
        size: 1.0,
    };
    let mut contact = Contact::new(&rubbing);
    contact.gain = 1.0;
    let frames = (rate as usize * 2 / 5).next_multiple_of(BLOCK);
    let mut parts = [vec![0.0f32; frames], vec![0.0; frames], vec![0.0; frames]];
    for at in (0..frames).step_by(BLOCK) {
        let heard = contact.parts(banks, rate as f32, 1.0, BLOCK);
        for (part, block) in parts.iter_mut().zip(&heard) {
            part[at..at + BLOCK].copy_from_slice(block);
        }
    }
    // Skips the first moments, before everything rings.
    let gain = |part: &[f32], share: f32| {
        let level = peak_level(&part[frames / 4..], rate);
        if level > 1e-9 {
            target * share / level
        } else {
            0.0
        }
    };
    let below = if ground(on).body.is_some() {
        GROUND_RING
    } else {
        0.0
    };
    // Soft ground hardly lets anything ring.
    let ring = nature.ring * if below > 0.0 { 1.0 } else { 0.25 };
    // The parts have nothing to do with each other, so their powers add up.
    let noise = (1.0 - ring).max(0.0);
    let total = (noise * noise + ring * ring + below * below).sqrt();
    Gains {
        noise: gain(&parts[0], noise / total),
        body: gain(&parts[1], ring / total),
        ground: gain(&parts[2], below / total),
    }
}

#[derive(Clone, Copy)]
struct Contact {
    now: Rubbing,
    /// Glides towards what `now` asks for.
    speed: f32,
    slip: f32,
    gain: f32,
    chance: Chance,
    low: [f32; 2],
    high: f32,
    body: Resonator,
    ground: Resonator,
    ears: Spatializer,
    /// Seconds since the last news.
    age: f32,
    /// Another contact took over its key.
    left: bool,
}

impl Contact {
    fn new(rubbing: &Rubbing) -> Self {
        Self {
            now: *rubbing,
            speed: rubbing.speed,
            slip: rubbing.slip,
            gain: 0.0,
            chance: Chance::new(rubbing.key ^ 0x3C6E_F372),
            low: [0.0; 2],
            high: 0.0,
            body: Resonator::default(),
            ground: Resonator::default(),
            ears: Spatializer::default(),
            age: 0.0,
            left: false,
        }
    }

    /// The bumps themselves, the body ringing and the ground ringing, all at their raw level.
    fn parts(&mut self, banks: &[Bank], rate: f32, slow: f32, n: usize) -> [Block; 3] {
        let nature = self.now.what.nature();
        let ground = ground(self.now.on);
        let mut parts = [[0.0f32; BLOCK]; 3];

        // Bumps per second. A tiny edge falls into every one of them, a wide one skips the finest.
        let pace = self.speed * slow;
        let bumps = (pace / (ground.grain * nature.edge.sqrt())).clamp(90.0, 11_000.0);
        let low = pole(bumps, rate);
        let high = pole(bumps * 0.3, rate);
        // Rolling only meets what sticks out.
        let slip = self.slip.clamp(0.0, 1.0);
        let hiss = 0.08 + 0.92 * slip;
        let often = pace * ground.grit * (0.35 + 0.65 * slip) / rate;
        let crackle = ground.crackle * (1.6 - 0.6 * slip);
        let force = &mut parts[0];
        for x in &mut force[..n] {
            let mut push = (self.chance.unit() * 2.0 - 1.0) * hiss;
            if self.chance.unit() < often {
                let size = self.chance.unit();
                push += crackle * size * size * if self.chance.unit() < 0.5 { 1.0 } else { -1.0 };
            }
            self.low[0] += (push - self.low[0]) * low;
            self.low[1] += (self.low[0] - self.low[1]) * low;
            self.high += (self.low[1] - self.high) * high;
            *x = self.low[1] - self.high;
        }
        let force = parts[0];
        if nature.ring > 0.0 {
            let bank = &banks[nature.body as usize];
            self.body.wander(bank, &mut self.chance, 0.10);
            self.body.tune(bank, self.now.size, rate, slow);
            self.body.resonate(&force[..n], &mut parts[1][..n]);
            self.body.settle();
        }
        if let Some(what) = ground.body {
            let bank = &banks[what as usize];
            // It moves on over the ground, so that rings elsewhere all the time.
            self.ground.wander(bank, &mut self.chance, 0.25);
            self.ground.tune(bank, 1.0, rate, slow);
            self.ground.resonate(&force[..n], &mut parts[2][..n]);
            self.ground.settle();
        }
        parts
    }

    /// Writes `n` frames. Returns false once it has died away.
    fn mix(
        &mut self,
        bodies: &Bodies,
        listener: &Listener,
        (rate, slow): (f32, f32),
        n: usize,
        out: &mut Stereo,
        room: &mut Stereo,
    ) -> bool {
        let secs = n as f32 / rate;
        let nature = self.now.what.nature();
        self.age += secs;
        let gone = self.left || self.age > FORGET || self.now.load <= 0.0;
        let glide = approach(secs, 0.018);
        self.speed += (self.now.speed - self.speed) * glide;
        self.slip += (self.now.slip - self.slip) * glide;
        let drive = (self.speed * slow / nature.pace).max(0.0).powf(0.85);
        let target = if gone {
            0.0
        } else {
            (drive * self.now.load).min(1.7)
        };
        let from = self.gain;
        // Takes hold at once and lets go a little slower.
        self.gain += (target - from) * approach(secs, if target > from { 0.010 } else { 0.035 });

        let gains = bodies.levels.of(self.now.what, self.now.on);
        let [noise, body, ground] = self.parts(&bodies.banks, rate, slow, n);
        let mut mono = [0.0f32; BLOCK];
        let step = (self.gain - from) / n as f32;
        for i in 0..n {
            let level = from + step * (i + 1) as f32;
            mono[i] =
                level * (noise[i] * gains.noise + body[i] * gains.body + ground[i] * gains.ground);
        }
        let ears = Ears::place(listener, self.now.pos, nature.reach, rate);
        self.ears.run(&mono, n, &ears, 1.0, nature.send, out, room);
        !(gone && self.gain < 1e-3)
    }
}

/// Everything rubbing at the moment. Lives on the audio thread.
pub struct Friction {
    rate: f32,
    slots: [Option<Contact>; SLOTS],
}

impl Friction {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate as f32,
            slots: [None; SLOTS],
        }
    }

    pub fn active(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    pub fn rub(&mut self, rubbing: &Rubbing) {
        // Whatever arrives here ends up in filters that remember.
        let sane = Rubbing {
            speed: if rubbing.speed.is_finite() {
                rubbing.speed.clamp(0.0, 40.0)
            } else {
                0.0
            },
            slip: if rubbing.slip.is_finite() {
                rubbing.slip
            } else {
                1.0
            },
            load: if rubbing.load.is_finite() {
                rubbing.load.clamp(0.0, 2.0)
            } else {
                0.0
            },
            size: if rubbing.size.is_finite() {
                rubbing.size.clamp(0.25, 4.0)
            } else {
                1.0
            },
            ..*rubbing
        };
        let known = (self.slots.iter_mut().flatten()).find(|c| c.now.key == sane.key && !c.left);
        if let Some(contact) = known {
            let same = |a: &Rubbing| (a.what, a.on, a.size) == (sane.what, sane.on, sane.size);
            if same(&contact.now) || sane.load <= 0.0 {
                contact.now = sane;
                contact.age = 0.0;
                return;
            }
            // Other materials ring differently: the old contact fades out under the new one.
            contact.left = true;
        }
        if sane.load > 0.0
            && let Some(slot) = self.slots.iter_mut().find(|s| s.is_none())
        {
            *slot = Some(Contact::new(&sane));
        }
    }

    /// Adds `n` frames of everything that rubs; `slow` is the playback speed of the world.
    pub fn mix(
        &mut self,
        bodies: &Bodies,
        listener: &Listener,
        slow: f32,
        n: usize,
        out: &mut Stereo,
        room: &mut Stereo,
    ) {
        for slot in &mut self.slots {
            if let Some(contact) = slot
                && !contact.mix(bodies, listener, (self.rate, slow), n, out, room)
            {
                *slot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RATE: u32 = 48_000;

    fn rubbing(what: Rubber, on: SurfaceKind, speed: f32) -> Rubbing {
        Rubbing {
            key: 7,
            what,
            on,
            pos: Vec3::NEG_Z * 2.0,
            speed,
            slip: 1.0,
            load: 1.0,
            size: 1.0,
        }
    }

    /// Half a second of it: level in dB and brightness in hertz.
    fn hear(bodies: &Bodies, rubbing: &Rubbing, slow: f32) -> (f32, f32) {
        let listener = Listener::new(Vec3::ZERO, Vec3::X);
        let mut friction = Friction::new(RATE);
        let mut all = Vec::new();
        for _ in 0..RATE as usize * 3 / 4 / BLOCK {
            friction.rub(rubbing);
            let (mut out, mut room) = ([[0.0; BLOCK]; 2], [[0.0; BLOCK]; 2]);
            friction.mix(bodies, &listener, slow, BLOCK, &mut out, &mut room);
            all.extend_from_slice(&out[0]);
        }
        let all = &all[RATE as usize / 4..];
        assert!(all.iter().all(|x| x.is_finite() && x.abs() < 1.5));
        let energy: f32 = all.iter().map(|x| x * x).sum();
        let slope: f32 = all.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
        let level = 10.0 * (energy / all.len() as f32 + 1e-12).log10();
        (
            level,
            (slope / energy.max(1e-12)).sqrt() * RATE as f32 / TAU,
        )
    }

    #[test]
    fn speed_and_ground_can_be_heard() {
        let bodies = Bodies::new(RATE);
        for &what in Rubber::ALL {
            let pace = what.nature().pace;
            for on in SURFACES {
                let (slow, dull) = hear(&bodies, &rubbing(what, on, pace * 0.3), 1.0);
                let (fast, bright) = hear(&bodies, &rubbing(what, on, pace), 1.0);
                println!(
                    "{what:?} on {on:?}: {slow:.0} dB {dull:.0} Hz, {fast:.0} dB {bright:.0} Hz"
                );
                assert!(fast > slow + 5.0, "{what:?} on {on:?} ignores the speed");
                assert!(bright > dull, "{what:?} on {on:?} keeps its pitch");
            }
        }
        let boots = |on| hear(&bodies, &rubbing(Rubber::Boots, on, 7.0), 1.0).1;
        assert!(boots(SurfaceKind::Grass) > boots(SurfaceKind::Stone) * 1.2);
        assert!(boots(SurfaceKind::Dirt) < boots(SurfaceKind::Stone) * 0.9);
        let stone = rubbing(Rubber::Boots, SurfaceKind::Stone, 7.0);
        let (_, slowed) = hear(&bodies, &stone, 0.5);
        assert!(slowed < boots(SurfaceKind::Stone) * 0.8);
        // Rolling is quieter than being dragged.
        let rock = rubbing(Rubber::Rock, SurfaceKind::Stone, 2.0);
        let rolled = Rubbing { slip: 0.0, ..rock };
        assert!(hear(&bodies, &rolled, 1.0).0 < hear(&bodies, &rock, 1.0).0 - 3.0);
    }

    #[test]
    fn it_stops_when_told_to_or_forgotten() {
        let bodies = Bodies::new(RATE);
        let listener = Listener::new(Vec3::ZERO, Vec3::X);
        let blade = rubbing(Rubber::Blade, SurfaceKind::Stone, 12.0);
        for told in [true, false] {
            let mut friction = Friction::new(RATE);
            for key in 0..40 {
                friction.rub(&Rubbing { key, ..blade });
            }
            assert_eq!(friction.active(), SLOTS);
            let (mut before, mut last) = (0.0f32, 0.0f32);
            for i in 0..RATE as usize / BLOCK {
                if told && i == 50 {
                    (0..40).for_each(|key| {
                        friction.rub(&Rubbing {
                            key,
                            load: 0.0,
                            ..blade
                        })
                    });
                }
                let (mut out, mut room) = ([[0.0; BLOCK]; 2], [[0.0; BLOCK]; 2]);
                friction.mix(&bodies, &listener, 1.0, BLOCK, &mut out, &mut room);
                let peak = out[0].iter().fold(0.0f32, |m, x| m.max(x.abs()));
                if i < 50 {
                    before = before.max(peak);
                }
                last = peak;
            }
            assert!(before > 0.01 && last == 0.0, "{before} {last}");
            assert_eq!(friction.active(), 0);
        }
        // Nonsense does not get in.
        let mut friction = Friction::new(RATE);
        friction.rub(&Rubbing {
            speed: f32::NAN,
            slip: f32::NAN,
            ..blade
        });
        let (mut out, mut room) = ([[0.0; BLOCK]; 2], [[0.0; BLOCK]; 2]);
        friction.mix(&bodies, &listener, 1.0, BLOCK, &mut out, &mut room);
        assert!(out.iter().flatten().all(|x| x.is_finite()));
    }
}
