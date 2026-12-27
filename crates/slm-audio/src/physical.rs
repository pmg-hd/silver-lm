//! Impacts computed while they happen. A solid body is a bank of resonances that follow from its
//! material and dimensions; every contact pushes them for as long as the two things touch, at the
//! place where they touch. No two blows sound the same, and none has to be recorded.
//!
//! Only what rings belongs here. Grass, water, cloth and dust are noise, and stay recipes.

use std::f32::consts::{PI, TAU};

use glam::Vec3;
use slm_core::events::SurfaceKind;

use crate::dsp::{BLOCK, Stereo};
use crate::friction::Levels;
use crate::sfx::{db, peak_level};
use crate::voices::{Ears, Listener, Spatializer};

/// Resonances per body. A multiple of [`LANES`].
const MODES: usize = 24;
const LANES: usize = 8;
/// Bodies ringing at once, and slots that let the ones beyond that fade out.
const RINGING: usize = 16;
const SLOTS: usize = 24;
const LEAVE_SECS: f32 = 0.008;
/// A flat thing lands on a few of its corners, not on one point.
const MAX_CONTACTS: usize = 6;

#[derive(Clone, Copy, Debug)]
struct Material {
    /// Stiffness in pascal.
    young: f32,
    density: f32,
    poisson: f32,
    /// Part of its energy a vibration loses per radian.
    loss: f32,
}

const STEEL: Material = Material {
    young: 2.0e11,
    density: 7_800.0,
    poisson: 0.29,
    loss: 9e-4,
};
const BRONZE: Material = Material {
    young: 1.05e11,
    density: 8_700.0,
    poisson: 0.34,
    loss: 1.4e-3,
};
const BRASS: Material = Material {
    young: 1.0e11,
    density: 8_500.0,
    poisson: 0.34,
    loss: 1.1e-3,
};
const STONE: Material = Material {
    young: 3.5e10,
    density: 2_500.0,
    poisson: 0.22,
    loss: 6e-3,
};
const CRYSTAL: Material = Material {
    young: 7.0e10,
    density: 2_500.0,
    poisson: 0.21,
    loss: 1.4e-3,
};

enum Shape {
    /// Thin and bending: length, width, thickness.
    Plate(f32, f32, f32),
    /// Long and bending: length, width, thickness.
    Bar(f32, f32, f32),
    /// Too soft or too heavy to ring: `(frequency, -60 dB time, level)`.
    Heavy(&'static [(f32, f32, f32)]),
}

struct Build {
    material: Material,
    shape: Shape,
    /// What holds or fills the body takes this much of its vibration per second.
    damping: f32,
    /// Loudest 50 ms of a plain blow in dB below full scale, frequency weighted, like the levels
    /// of the effects.
    level: f32,
    /// Distance in metres up to which it is at full level.
    reach: f32,
    /// How much of it excites the room.
    send: f32,
}

macro_rules! bodies {
    ($($(#[$doc:meta])* $name:ident = $build:expr;)*) => {
        /// Something that can ring.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Sounding { $($(#[$doc])* $name),* }

        impl Sounding {
            pub const ALL: &'static [Sounding] = &[$(Sounding::$name),*];

            fn build(self) -> Build {
                match self { $(Sounding::$name => $build),* }
            }
        }
    };
}

fn build(
    material: Material,
    shape: Shape,
    damping: f32,
    (level, reach, send): (f32, f32, f32),
) -> Build {
    Build {
        material,
        shape,
        damping,
        level,
        reach,
        send,
    }
}

use Shape::{Bar, Heavy, Plate};

bodies! {
    /// Silver's sword, held in one hand.
    Blade = build(STEEL, Bar(0.95, 0.045, 0.006), 7.0, (-24.0, 9.0, 0.35));
    /// Tower shield of the Warden.
    Shield = build(BRONZE, Plate(1.80, 0.85, 0.022), 5.0, (-17.0, 16.0, 0.45));
    /// Curved plates strapped to a soldier.
    Armour = build(STEEL, Plate(0.34, 0.27, 0.003), 26.0, (-21.0, 9.0, 0.30));
    /// Shell of a drone.
    Hull = build(STEEL, Plate(0.46, 0.36, 0.004), 11.0, (-20.0, 11.0, 0.40));
    /// Hollow stone of a guardian.
    Statue = build(STONE, Plate(1.25, 0.80, 0.045), 14.0, (-20.0, 10.0, 0.30));
    /// The same at the size of the Warden.
    Colossus = build(STONE, Plate(2.30, 1.30, 0.085), 9.0, (-18.0, 18.0, 0.45));
    /// Part of a floor or wall, held on all sides.
    Slab = build(STONE, Plate(1.10, 0.80, 0.095), 42.0, (-23.0, 9.0, 0.32));
    /// Sheet metal of a wall or a machine.
    Panel = build(STEEL, Plate(0.80, 0.55, 0.006), 16.0, (-22.0, 9.0, 0.38));
    /// Side of a crate, free to ring.
    Sheet = build(STEEL, Plate(0.88, 0.88, 0.004), 13.0, (-23.0, 9.0, 0.35));
    /// Edge of a crate.
    Beam = build(STEEL, Bar(0.98, 0.10, 0.012), 9.0, (-24.0, 9.0, 0.38));
    /// Broken stone.
    Rock = build(STONE, Plate(0.34, 0.26, 0.09), 60.0, (-22.0, 9.0, 0.30));
    /// Spent casing, a thin tube.
    Casing = build(BRASS, Plate(0.040, 0.022, 0.0013), 24.0, (-31.0, 5.0, 0.35));
    Crystal = build(CRYSTAL, Plate(0.42, 0.21, 0.020), 7.0, (-25.0, 9.0, 0.55));
    /// A body in cloth and leather.
    Flesh = build(STONE, Heavy(&[
        (66.0, 0.20, 1.0),
        (104.0, 0.15, 0.9),
        (168.0, 0.10, 0.6),
        (290.0, 0.06, 0.35),
        (520.0, 0.04, 0.18),
    ]), 0.0, (-18.5, 10.0, 0.18));
    /// The ground giving way under something very heavy.
    Ground = build(STONE, Heavy(&[
        (41.0, 0.42, 1.0),
        (58.0, 0.34, 0.9),
        (87.0, 0.24, 0.7),
        (131.0, 0.16, 0.45),
        (214.0, 0.10, 0.25),
    ]), 0.0, (-19.0, 18.0, 0.35));
}

/// Stiffness and density of what something falls on.
fn ground(surface: SurfaceKind) -> f32 {
    match surface {
        SurfaceKind::Stone => STONE.young,
        SurfaceKind::Metal => STEEL.young,
        SurfaceKind::Crystal => CRYSTAL.young,
        SurfaceKind::Dirt => 5.0e6,
        SurfaceKind::Grass => 2.0e6,
        SurfaceKind::Water => 1.0e6,
    }
}

/// Seconds two things touch (Hertz): shorter the stiffer and the faster they are. A short contact
/// reaches the high resonances, a long one only the low ones, which is why mud sounds dull.
pub fn contact_time(what: Sounding, on: SurfaceKind, speed: f32) -> f32 {
    /// Only the part of a body near the contact is stopped by it, in kilograms.
    const MASS: f32 = 0.25;
    /// Edges and corners are about this round, in metres.
    const RADIUS: f32 = 0.01;
    let material = what.build().material;
    let give = |young: f32, poisson: f32| (1.0 - poisson * poisson) / young;
    let stiffness = 1.0 / (give(material.young, material.poisson) + give(ground(on), 0.25));
    // In steps, because the square of the stiffness is close to the end of the range of f32.
    let k = MASS / stiffness / RADIUS.sqrt() / speed.max(0.05).sqrt();
    (2.87 * k.powf(0.4)).clamp(3e-5, 0.012)
}

/// The resonances of one kind of body.
pub struct Bank {
    /// Radians and nepers per second.
    turn: [f32; MODES],
    decay: [f32; MODES],
    /// How well a resonance moves the air, at the level the body is meant to have.
    air: [f32; MODES],
    /// Half waves along and across the body.
    waves: [[f32; 2]; MODES],
    reach: f32,
    send: f32,
}

impl Bank {
    fn new(what: Sounding, rate: u32) -> Self {
        let Build {
            material,
            shape,
            damping,
            level,
            reach,
            send,
        } = what.build();
        let Material {
            young,
            density,
            poisson,
            loss,
        } = material;
        let mut bank = Self {
            turn: [0.0; MODES],
            decay: [1_000.0; MODES],
            air: [0.0; MODES],
            waves: [[0.0; 2]; MODES],
            reach,
            send,
        };
        // Frequency and shape of every resonance there is, lowest first.
        let mut modes: Vec<(f32, [f32; 2])> = Vec::new();
        let mut size = 0.3;
        match shape {
            Plate(length, width, thickness) => {
                let stiff = PI / 2.0
                    * thickness
                    * (young / (12.0 * density * (1.0 - poisson * poisson))).sqrt();
                size = (length * width).sqrt();
                for i in 0..30 {
                    for j in 0..30 {
                        let (x, y) = (i as f32, j as f32);
                        if i + j > 1 {
                            modes.push((
                                stiff * ((x / length).powi(2) + (y / width).powi(2)),
                                [x, y],
                            ));
                        }
                    }
                }
            }
            Bar(length, width, thickness) => {
                let stiff = thickness / (length * length) * (young / (12.0 * density)).sqrt() / TAU;
                size = (length * width).sqrt();
                for i in 1..40 {
                    // Free at both ends: the bends sit a little closer than half waves.
                    let bend = (i as f32 + 0.5) * PI;
                    modes.push((stiff * bend * bend, [i as f32 + 1.0, 0.0]));
                }
                let shear = (young / (2.0 * (1.0 + poisson)) / density).sqrt();
                for i in 1..8 {
                    let twist = i as f32 / (2.0 * length) * shear * 2.0 * thickness / width;
                    modes.push((twist, [i as f32, 1.0]));
                }
            }
            Heavy(table) => {
                for (k, &(hz, t60, gain)) in table.iter().enumerate() {
                    bank.turn[k] = TAU * hz;
                    bank.decay[k] = 6.9 / t60;
                    bank.air[k] = gain;
                }
            }
        }
        modes.retain(|(hz, _)| (55.0..14_000.0).contains(hz));
        modes.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (k, &(hz, waves)) in thinned(&modes).iter().enumerate() {
            // Real things are neither perfectly even nor perfectly straight.
            let uneven = 1.0 + 0.012 * (k as f32 * 2.4).sin();
            bank.turn[k] = TAU * hz * uneven;
            bank.decay[k] = PI * hz * loss + damping;
            // Something much smaller than the wave it makes hardly moves the air.
            let k_a = TAU * hz / 343.0 * size * 0.5;
            bank.air[k] = k_a / (1.0 + k_a * k_a).sqrt();
            bank.waves[k] = waves;
        }
        let gain = db(level) / bank.loudness(what, rate);
        bank.air.iter_mut().for_each(|x| *x *= gain);
        bank
    }

    /// Of a plain blow on stone, averaged over a few places.
    fn loudness(&self, what: Sounding, rate: u32) -> f32 {
        const PLACES: u32 = 6;
        let mut total = 0.0;
        for seed in 0..PLACES {
            let blow = Blow {
                contact: contact_time(what, SurfaceKind::Stone, 4.0),
                ..Blow::on(what, Vec3::ZERO)
            };
            let mut ringing = Ringing::new(&Blow { seed, ..blow }, self, rate as f32);
            let mut samples = vec![0.0; (rate as usize / 8).next_multiple_of(BLOCK)];
            for block in samples.as_chunks_mut::<BLOCK>().0 {
                ringing.ring(self, rate as f32, 1.0, BLOCK, block);
            }
            total += peak_level(&samples, rate);
        }
        total / PLACES as f32
    }

    /// How much a push at a point (0..1 along and across) moves every resonance.
    fn push(&self, at: [f32; 2]) -> [f32; MODES] {
        std::array::from_fn(|k| {
            let [x, y] = self.waves[k];
            self.air[k] * (PI * x * at[0]).cos() * (PI * y * at[1]).cos()
        })
    }
}

/// Keeps the low resonances, which tell the size, and spreads the rest over the others.
fn thinned(modes: &[(f32, [f32; 2])]) -> Vec<(f32, [f32; 2])> {
    const LOW: usize = 10;
    if modes.len() <= MODES {
        return modes.to_vec();
    }
    let span = (modes.len() - 1) as f32 / LOW as f32;
    let mut last = 0;
    (0..MODES)
        .map(|k| {
            if k >= LOW {
                let along = (k + 1 - LOW) as f32 / (MODES - LOW) as f32;
                last = ((LOW as f32 * span.powf(along)) as usize).clamp(last + 1, modes.len() - 1);
            } else {
                last = k;
            }
            modes[last]
        })
        .collect()
}

/// The resonances of everything that can ring.
pub struct Bodies {
    pub banks: Vec<Bank>,
    pub levels: Levels,
}

impl Bodies {
    pub fn new(rate: u32) -> Self {
        let banks: Vec<Bank> = Sounding::ALL.iter().map(|&b| Bank::new(b, rate)).collect();
        let levels = Levels::new(&banks, rate);
        Self { banks, levels }
    }
}

/// One thing being hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub what: Sounding,
    pub pos: Vec3,
    /// 1 is a plain blow.
    pub gain: f32,
    /// Size of this very thing; 1 is what its kind usually measures.
    pub size: f32,
    /// Seconds the first contact lasts, see [`contact_time`].
    pub contact: f32,
    /// How many times it touches before it lies still, 1 to 6.
    pub contacts: u8,
    /// Decides where it is hit.
    pub seed: u32,
    /// Seconds until it happens.
    pub delay: f32,
}

impl Blow {
    pub fn on(what: Sounding, pos: Vec3) -> Self {
        Self {
            what,
            pos,
            gain: 1.0,
            size: 1.0,
            contact: 1e-4,
            contacts: 1,
            seed: 0,
            delay: 0.0,
        }
    }
}

/// Small and good enough for where a blow falls.
#[derive(Clone, Copy)]
pub struct Chance(u32);

impl Chance {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(0x915F_77F5).wrapping_add(0x9E37_79B9);
        let x = self.0 ^ (self.0 >> 15);
        (x.wrapping_mul(0x2C1B_3C6D) >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[derive(Clone, Copy, Default)]
struct Contact {
    /// Frames from the start of the blow.
    at: f32,
    /// Frames it lasts.
    long: f32,
    force: f32,
    place: [f32; 2],
}

/// The vibration of one body.
#[derive(Clone, Copy)]
pub struct Resonator {
    /// How much a force moves every resonance.
    push: [f32; MODES],
    re: [f32; MODES],
    im: [f32; MODES],
    /// Rotation of every resonance per frame, for the speed it was computed for.
    cos: [f32; MODES],
    sin: [f32; MODES],
    speed: f32,
    energy: f32,
}

impl Default for Resonator {
    fn default() -> Self {
        Self {
            push: [0.0; MODES],
            re: [0.0; MODES],
            im: [0.0; MODES],
            cos: [0.0; MODES],
            sin: [0.0; MODES],
            speed: 0.0,
            energy: f32::INFINITY,
        }
    }
}

impl Resonator {
    /// `speed` is how fast time passes: slow motion lowers and lengthens the ring.
    pub fn tune(&mut self, bank: &Bank, size: f32, rate: f32, speed: f32) {
        if (self.speed - speed).abs() < 1e-3 {
            return;
        }
        self.speed = speed;
        let step = speed / size / rate;
        for k in 0..MODES {
            let turn = bank.turn[k] * step;
            // Nothing above what the device can play, nor right below it.
            if turn > 0.85 * PI {
                (self.cos[k], self.sin[k]) = (0.0, 0.0);
                continue;
            }
            let keep = (-bank.decay[k] * step).exp();
            (self.sin[k], self.cos[k]) = (keep * turn.sin(), keep * turn.cos());
        }
    }

    /// Lets every resonance answer to a force.
    pub fn resonate(&mut self, force: &[f32], out: &mut [f32]) {
        out.fill(0.0);
        let groups = (self.re.as_chunks_mut::<LANES>().0.iter_mut())
            .zip(self.im.as_chunks_mut::<LANES>().0)
            .zip(self.cos.as_chunks::<LANES>().0)
            .zip(self.sin.as_chunks::<LANES>().0)
            .zip(self.push.as_chunks::<LANES>().0);
        for ((((re_out, im_out), cos), sin), push) in groups {
            if *push == [0.0; LANES] && *im_out == [0.0; LANES] && *re_out == [0.0; LANES] {
                continue;
            }
            // Local copies stay in registers.
            let (mut re, mut im) = (*re_out, *im_out);
            let (cos, sin, push) = (*cos, *sin, *push);
            for (x, &force) in out.iter_mut().zip(force) {
                let mut next = [0.0f32; LANES];
                for i in 0..LANES {
                    next[i] = re[i] * cos[i] - im[i] * sin[i] + push[i] * force;
                }
                for i in 0..LANES {
                    im[i] = re[i] * sin[i] + im[i] * cos[i];
                }
                re = next;
                let half: [f32; 4] = std::array::from_fn(|i| im[i] + im[i + 4]);
                *x += (half[0] + half[2]) + (half[1] + half[3]);
            }
            (*re_out, *im_out) = (re, im);
        }
    }

    /// Call after every block: keeps the numbers healthy and measures what is left.
    pub fn settle(&mut self) {
        self.energy = 0.0;
        for (re, im) in self.re.iter_mut().zip(&mut self.im) {
            // Denormal numbers are very slow to compute with.
            if re.abs() + im.abs() < 1e-9 {
                (*re, *im) = (0.0, 0.0);
            }
            self.energy += *re * *re + *im * *im;
        }
    }

    /// Moves the place that is being pushed part of the way to another one.
    pub fn wander(&mut self, bank: &Bank, chance: &mut Chance, amount: f32) {
        let to = bank.push([chance.unit(), chance.unit()]);
        for (push, to) in self.push.iter_mut().zip(to) {
            *push += (to - *push) * amount;
        }
    }
}

/// A body that is ringing.
#[derive(Clone, Copy)]
struct Ringing {
    what: Sounding,
    pos: Vec3,
    gain: f32,
    size: f32,
    delay: u32,
    contacts: [Contact; MAX_CONTACTS],
    /// Contacts that have begun.
    begun: usize,
    count: usize,
    /// Frames since the blow, in its own time.
    clock: f32,
    body: Resonator,
    ears: Spatializer,
    /// Falls to 0 once another body needs its place.
    stay: f32,
    leaving: bool,
}

impl Ringing {
    fn new(blow: &Blow, bank: &Bank, rate: f32) -> Self {
        let mut chance = Chance(blow.seed ^ 0x5A17_3B29);
        let count = (blow.contacts as usize).clamp(1, MAX_CONTACTS);
        let mut at = 0.0;
        let contacts = std::array::from_fn(|i| {
            let first = i == 0;
            if !first {
                // It rattles faster and faster until it lies.
                at += (0.004 + 0.022 * chance.unit()) / (1.0 + 0.35 * i as f32) * rate;
            }
            // Things meet at their edges more often than in the middle.
            let edge = |x: f32| 0.5 - 0.5 * (PI * x).cos();
            Contact {
                at,
                long: (blow.contact * (0.8 + 0.45 * chance.unit()) * rate).max(2.0),
                force: if first {
                    1.0
                } else {
                    (0.25 + 0.45 * chance.unit()) * 0.8f32.powi(i as i32)
                },
                place: [edge(chance.unit()), edge(chance.unit())],
            }
        });
        Self {
            what: blow.what,
            pos: blow.pos,
            gain: blow.gain.clamp(0.0, 4.0),
            size: blow.size.clamp(0.25, 4.0),
            delay: (blow.delay.clamp(0.0, 5.0) * rate) as u32,
            body: Resonator {
                push: bank.push(contacts[0].place),
                ..Resonator::default()
            },
            contacts,
            begun: 1,
            count,
            clock: 0.0,
            ears: Spatializer::default(),
            stay: 1.0,
            leaving: false,
        }
    }

    /// Writes `n` frames and advances.
    fn ring(&mut self, bank: &Bank, rate: f32, speed: f32, n: usize, out: &mut [f32]) {
        self.body.tune(bank, self.size, rate, speed);
        let mut done = 0;
        while done < n {
            if self.begun < self.count && self.clock >= self.contacts[self.begun].at {
                self.body.push = bank.push(self.contacts[self.begun].place);
                self.begun += 1;
            }
            // Up to the next contact everything is pushed at the same place.
            let mut until = n;
            if self.begun < self.count {
                let wait = (self.contacts[self.begun].at - self.clock) / speed;
                until = done + (wait.ceil() as usize).clamp(1, n - done);
            }
            let touch = self.contacts[self.begun - 1];
            let mut force = [0.0f32; BLOCK];
            let force = &mut force[..until - done];
            for x in force.iter_mut() {
                let along = (self.clock - touch.at + 0.5 * speed) / touch.long;
                if along < 1.0 {
                    // The same impulse however long it takes.
                    let share = touch.force * PI / 2.0 / touch.long * speed;
                    *x = share * (PI * along.max(0.0)).sin();
                }
                self.clock += speed;
            }
            self.body.resonate(force, &mut out[done..until]);
            done = until;
        }
        self.body.settle();
    }

    fn over(&self) -> bool {
        let last = self.contacts[self.count - 1];
        self.begun == self.count
            && self.clock > last.at + last.long
            && self.body.energy * self.gain * self.gain < 1e-9
    }
}

/// Everything ringing at the moment. Lives on the audio thread.
pub struct Physical {
    rate: f32,
    slots: [Option<Ringing>; SLOTS],
}

impl Physical {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate as f32,
            slots: [None; SLOTS],
        }
    }

    pub fn active(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    pub fn strike(&mut self, bodies: &Bodies, blow: &Blow, listener: &Listener) {
        let bank = &bodies.banks[blow.what as usize];
        if blow.gain <= 0.0 || blow.pos.distance(listener.pos) > 45.0 * bank.reach {
            return;
        }
        let staying = |r: &&mut Ringing| !r.leaving;
        if self.slots.iter_mut().flatten().filter(staying).count() >= RINGING {
            let loudness = |r: &Ringing| {
                let near = bank.reach / r.pos.distance(listener.pos).max(bank.reach);
                r.body.energy.min(1e6) * (r.gain * near).powi(2)
            };
            let quietest = self
                .slots
                .iter_mut()
                .flatten()
                .filter(staying)
                .min_by(|a, b| loudness(a).total_cmp(&loudness(b)));
            if let Some(ringing) = quietest {
                ringing.leaving = true;
            }
        }
        if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
            *slot = Some(Ringing::new(blow, bank, self.rate));
        }
    }

    /// Adds `n` frames of everything that rings; `slow` is the playback speed of the world.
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
            let Some(ringing) = slot else { continue };
            if ringing.delay >= n as u32 {
                ringing.delay -= n as u32;
                continue;
            }
            let start = std::mem::take(&mut ringing.delay) as usize;
            let bank = &bodies.banks[ringing.what as usize];
            let mut mono = [0.0f32; BLOCK];
            ringing.ring(bank, self.rate, slow, n - start, &mut mono[start..n]);
            if ringing.leaving {
                // Cut any quicker it would click.
                let fall = 1.0 / (LEAVE_SECS * self.rate);
                for x in &mut mono[..n] {
                    ringing.stay = (ringing.stay - fall).max(0.0);
                    *x *= ringing.stay;
                }
            }
            let ears = Ears::place(listener, ringing.pos, bank.reach, self.rate);
            ringing
                .ears
                .run(&mono, n, &ears, ringing.gain, bank.send, out, room);
            if ringing.stay <= 0.0 || ringing.over() {
                *slot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// One blow: samples, brightness in hertz and seconds until it has lost 40 dB.
    fn hear(bodies: &Bodies, blow: Blow, speed: f32) -> (Vec<f32>, f32, f32) {
        let bank = &bodies.banks[blow.what as usize];
        let mut ringing = Ringing::new(&blow, bank, RATE as f32);
        let mut out = vec![0.0; 4 * RATE as usize / BLOCK * BLOCK];
        for block in out.as_chunks_mut::<BLOCK>().0 {
            ringing.ring(bank, RATE as f32, speed, BLOCK, block);
        }
        assert!(out.iter().all(|x| x.is_finite() && x.abs() < 4.0));
        assert!(ringing.over(), "{:?} never stops", blow.what);
        let energy: f32 = out.iter().map(|x| x * x).sum();
        let slope: f32 = out.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
        let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let last = out.iter().rposition(|x| x.abs() > peak * 0.01).unwrap_or(0);
        let bright = (slope / energy).sqrt() * RATE as f32 / TAU;
        (out, bright, last as f32 / RATE as f32)
    }

    fn blow(what: Sounding, on: SurfaceKind, speed: f32, seed: u32) -> Blow {
        Blow {
            contact: contact_time(what, on, speed),
            seed,
            ..Blow::on(what, Vec3::ZERO)
        }
    }

    /// Average brightness and length over several places.
    fn typical(bodies: &Bodies, what: Sounding, on: SurfaceKind, speed: f32) -> (f32, f32) {
        let all = (0..12).map(|seed| hear(bodies, blow(what, on, speed, seed), 1.0));
        let sum = all.fold((0.0, 0.0), |s, (_, b, l)| (s.0 + b, s.1 + l));
        (sum.0 / 12.0, sum.1 / 12.0)
    }

    #[test]
    fn material_size_and_speed_can_be_told_apart() {
        let bodies = Bodies::new(RATE);
        let stone = SurfaceKind::Stone;
        for &what in Sounding::ALL {
            let (bright, long) = typical(&bodies, what, stone, 4.0);
            println!("{what:?}: {bright:.0} Hz, {long:.2} s");
        }
        let (slab, slab_long) = typical(&bodies, Sounding::Slab, stone, 4.0);
        let (crystal, crystal_long) = typical(&bodies, Sounding::Crystal, stone, 4.0);
        assert!(crystal > slab * 1.3 && crystal_long > slab_long * 2.0);
        // Big things are lower than small ones, and ring longer.
        let (statue, short) = typical(&bodies, Sounding::Statue, stone, 4.0);
        let (colossus, long) = typical(&bodies, Sounding::Colossus, stone, 4.0);
        assert!(colossus < statue && long > short);
        // Faster is brighter, and mud is dull.
        let (slow, _) = typical(&bodies, Sounding::Shield, stone, 0.5);
        let (fast, _) = typical(&bodies, Sounding::Shield, stone, 12.0);
        let (mud, _) = typical(&bodies, Sounding::Shield, SurfaceKind::Dirt, 4.0);
        assert!(slow < fast && mud < slow * 0.7, "{mud} {slow} {fast}");
    }

    #[test]
    fn no_two_blows_are_the_same_and_slow_motion_lowers_them() {
        let bodies = Bodies::new(RATE);
        let one = |seed| blow(Sounding::Armour, SurfaceKind::Stone, 5.0, seed);
        let (first, bright, long) = hear(&bodies, one(1), 1.0);
        let (again, ..) = hear(&bodies, one(1), 1.0);
        let (other, ..) = hear(&bodies, one(2), 1.0);
        assert_eq!(first, again);
        let apart: f32 = first.iter().zip(&other).map(|(a, b)| (a - b).powi(2)).sum();
        let energy: f32 = first.iter().map(|x| x * x).sum();
        assert!(apart > energy * 0.2);
        let (_, low, longer) = hear(&bodies, one(1), 0.5);
        assert!((low / bright - 0.5).abs() < 0.08 && longer > long * 1.7);
    }

    #[test]
    fn a_crowd_of_blows_stays_within_its_slots() {
        let bodies = Bodies::new(RATE);
        let listener = Listener::new(Vec3::ZERO, Vec3::X);
        let mut physical = Physical::new(RATE);
        let started = std::time::Instant::now();
        let mut played = 0;
        for round in 0..400u32 {
            for i in 0..3 {
                let what = Sounding::ALL[((round * 3 + i) as usize) % Sounding::ALL.len()];
                let pos = Vec3::new(i as f32, 0.0, -2.0);
                let blow = Blow {
                    pos,
                    contacts: 5,
                    ..blow(what, SurfaceKind::Stone, 6.0, round + i)
                };
                physical.strike(&bodies, &blow, &listener);
            }
            for _ in 0..4 {
                let (mut out, mut room) = ([[0.0; BLOCK]; 2], [[0.0; BLOCK]; 2]);
                physical.mix(&bodies, &listener, 1.0, BLOCK, &mut out, &mut room);
                played += BLOCK;
                assert!(out.iter().flatten().all(|x| x.is_finite()));
                assert!(physical.active() <= SLOTS);
            }
        }
        let share = started.elapsed().as_secs_f32() / (played as f32 / RATE as f32);
        println!(
            "{} bodies ringing, {:.2} % of one core",
            physical.active(),
            share * 100.0
        );
        for _ in 0..8 * RATE as usize / BLOCK {
            let (mut out, mut room) = ([[0.0; BLOCK]; 2], [[0.0; BLOCK]; 2]);
            physical.mix(&bodies, &listener, 1.0, BLOCK, &mut out, &mut room);
        }
        assert_eq!(physical.active(), 0, "everything comes to rest");
    }
}
