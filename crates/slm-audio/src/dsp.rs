//! Small real-time building blocks. Everything is allocated up front and safe to run on the audio
//! thread.

use std::f32::consts::{PI, TAU};

/// Frames mixed at a time. Control values move in a straight line across a block.
pub const BLOCK: usize = 64;

pub type Block = [f32; BLOCK];

pub type Stereo = [Block; 2];

/// Interpolates between `p1` and `p2` at `t` through four neighbouring samples.
#[inline(always)]
pub fn cubic(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let a = 0.5 * (p3 - p0) + 1.5 * (p1 - p2);
    let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
    let c = 0.5 * (p2 - p0);
    ((a * t + b) * t + c) * t + p1
}

/// Part of the way to a target covered in `secs` seconds by an exponential glide of time
/// constant `tau`.
pub fn approach(secs: f32, tau: f32) -> f32 {
    1.0 - (-secs / tau.max(1e-4)).exp()
}

/// A control value that glides instead of jumping, read once per block.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    now: f32,
    pub target: f32,
}

impl Glide {
    pub fn new(value: f32) -> Self {
        Self {
            now: value,
            target: value,
        }
    }

    pub fn value(&self) -> f32 {
        self.now
    }

    pub fn jump(&mut self, value: f32) {
        self.now = value;
        self.target = value;
    }

    /// Moves `amount` (see [`approach`]) of the way. Returns the value before and after.
    pub fn step(&mut self, amount: f32) -> (f32, f32) {
        let from = self.now;
        self.now += (self.target - self.now) * amount;
        if (self.now - self.target).abs() < 1e-5 {
            self.now = self.target;
        }
        (from, self.now)
    }
}

/// Coefficient of a one-pole low-pass.
pub fn pole(cutoff: f32, rate: f32) -> f32 {
    1.0 - (-TAU * cutoff.clamp(10.0, rate * 0.49) / rate).exp()
}

/// Two-pole state variable low-pass for a stereo pair; stays stable while its cutoff moves.
#[derive(Clone, Copy, Default)]
pub struct StereoLowpass {
    s: [[f32; 2]; 2],
}

impl StereoLowpass {
    pub fn run(&mut self, pair: &mut Stereo, n: usize, cutoff: f32, rate: f32) {
        let g = (PI * cutoff.min(rate * 0.45) / rate).tan();
        let k = 1.25;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let (a2, a3) = (g * a1, g * g * a1);
        for (state, plane) in self.s.iter_mut().zip(pair) {
            let [mut s1, mut s2] = *state;
            for x in &mut plane[..n] {
                let v3 = *x - s2;
                let v1 = a1 * s1 + a2 * v3;
                let v2 = s2 + a2 * s1 + a3 * v3;
                s1 = 2.0 * v1 - s1;
                s2 = 2.0 * v2 - s2;
                *x = v2;
            }
            *state = [flush(s1), flush(s2)];
        }
    }
}

/// Decaying filters must not wander into denormal numbers, which are very slow to compute with.
#[inline(always)]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-18 { 0.0 } else { x }
}

struct Line {
    data: Box<[f32]>,
    mask: usize,
}

impl Line {
    fn new(frames: usize) -> Self {
        let size = (frames + BLOCK + 8).next_power_of_two();
        Self {
            data: vec![0.0; size].into(),
            mask: size - 1,
        }
    }

    #[inline(always)]
    fn read(&self, at: usize) -> f32 {
        self.data[at & self.mask]
    }

    #[inline(always)]
    fn write(&mut self, at: usize, x: f32) {
        self.data[at & self.mask] = x;
    }
}

struct Diffuser {
    line: Line,
    delay: usize,
}

impl Diffuser {
    #[inline(always)]
    fn run(&mut self, at: usize, x: f32) -> f32 {
        const G: f32 = 0.62;
        let held = self.line.read(at.wrapping_sub(self.delay));
        let fed = x - G * held;
        self.line.write(at, fed);
        held + G * fed
    }
}

/// The room around the sound. Changing it while it rings is free of clicks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// Seconds until the tail has fallen 60 dB.
    pub decay: f32,
    /// Everything above this frequency dies faster.
    pub damping: f32,
    /// Lows below this frequency are kept out of the tail, which would turn muddy.
    pub low_cut: f32,
}

const LINES: usize = 8;

/// Feedback delay network with eight damped lines, two of them slowly modulated so that long
/// tails do not ring at fixed frequencies.
pub struct Reverb {
    rate: f32,
    at: usize,
    before: [Line; 2],
    before_delay: usize,
    diffusers: [[Diffuser; 3]; 2],
    lines: [Line; LINES],
    delays: [usize; LINES],
    damp: [f32; LINES],
    low: [f32; 2],
    sway: f32,
    room: Room,
}

impl Reverb {
    pub fn new(rate: u32, predelay: f32, size: f32, room: Room) -> Self {
        const MILLIS: [f32; LINES] = [41.3, 47.9, 53.7, 59.9, 67.3, 73.1, 81.7, 89.9];
        const SMEAR: [[f32; 3]; 2] = [[4.7, 9.1, 13.7], [5.3, 8.3, 14.9]];
        let rate = rate as f32;
        let frames = |ms: f32| ((ms * 0.001 * rate) as usize).max(BLOCK + 16);
        let short = |ms: f32| ((ms * 0.001 * rate) as usize).max(1);
        let delays = MILLIS.map(|ms| frames(ms * size) | 1);
        Self {
            rate,
            at: 0,
            before: std::array::from_fn(|_| Line::new(short(predelay * 1000.0))),
            before_delay: short(predelay * 1000.0),
            diffusers: SMEAR.map(|side| {
                side.map(|ms| Diffuser {
                    line: Line::new(short(ms)),
                    delay: short(ms),
                })
            }),
            lines: delays.map(|d| Line::new(d + 32)),
            delays,
            damp: [0.0; LINES],
            low: [0.0; 2],
            sway: 0.0,
            room,
        }
    }

    /// Glides towards another room; call once per block.
    pub fn morph(&mut self, to: Room, amount: f32) {
        let mix = |a: f32, b: f32| a + (b - a) * amount;
        self.room = Room {
            decay: mix(self.room.decay, to.decay),
            damping: mix(self.room.damping, to.damping),
            low_cut: mix(self.room.low_cut, to.low_cut),
        };
    }

    /// Adds the tail of `input` to `out`.
    pub fn run(&mut self, input: [&Block; 2], out: [&mut Block; 2], n: usize) {
        let mut gains = [0.0; LINES];
        for (gain, delay) in gains.iter_mut().zip(self.delays) {
            *gain = 10f32.powf(-3.0 * delay as f32 / (self.rate * self.room.decay.max(0.1)));
        }
        let damping = pole(self.room.damping, self.rate);
        let low_cut = pole(self.room.low_cut, self.rate);

        // The modulated reads move by a few samples along a slow circle.
        let turn = TAU * 0.31 * n as f32 / self.rate;
        let bend = |phase: f32| 9.0 + 8.0 * phase.sin();
        let (from_a, from_b) = (bend(self.sway), bend(self.sway + 1.9));
        self.sway = (self.sway + turn) % TAU;
        let step_a = (bend(self.sway) - from_a) / n as f32;
        let step_b = (bend(self.sway + 1.9) - from_b) / n as f32;

        let [out_l, out_r] = out;
        for i in 0..n {
            let at = self.at.wrapping_add(i);
            let mut feed = [0.0f32; 2];
            for side in 0..2 {
                let dry = input[side][i];
                self.before[side].write(at, dry);
                let late = self.before[side].read(at.wrapping_sub(self.before_delay));
                self.low[side] += (late - self.low[side]) * low_cut;
                let mut x = late - self.low[side];
                for diffuser in &mut self.diffusers[side] {
                    x = diffuser.run(at, x);
                }
                feed[side] = x;
            }

            let mut taps = [0.0f32; LINES];
            for k in 0..LINES {
                taps[k] = self.lines[k].read(at.wrapping_sub(self.delays[k]));
            }
            taps[1] = self.swayed(1, at, from_a + step_a * i as f32);
            taps[6] = self.swayed(6, at, from_b + step_b * i as f32);

            let mut sum = 0.0;
            for k in 0..LINES {
                let damped = self.damp[k] + (taps[k] - self.damp[k]) * damping;
                self.damp[k] = damped;
                taps[k] = damped * gains[k];
                sum += taps[k];
            }
            // Householder mixing: every line feeds every other one and no energy is lost.
            let shared = sum * (2.0 / LINES as f32);
            for k in 0..LINES {
                self.lines[k].write(at, taps[k] - shared + feed[k & 1] * 0.5 + 1e-20);
            }
            out_l[i] += 0.5 * (taps[0] - taps[2] + taps[4] + taps[6]);
            out_r[i] += 0.5 * (taps[1] + taps[3] - taps[5] + taps[7]);
        }
        self.at = self.at.wrapping_add(n);
    }

    #[inline(always)]
    fn swayed(&self, line: usize, at: usize, bend: f32) -> f32 {
        let whole = bend as usize;
        let t = bend - whole as f32;
        let base = at.wrapping_sub(self.delays[line] - 20 + whole);
        self.lines[line].read(base) * (1.0 - t) + self.lines[line].read(base.wrapping_sub(1)) * t
    }
}

/// Look-ahead limiter. The output never exceeds the ceiling and gain changes are spread over the
/// look-ahead, so they cannot click.
pub struct Limiter {
    ceiling: f32,
    release: f32,
    reach: usize,
    at: usize,
    delay: [Box<[f32]>; 2],
    /// Gain each delayed frame needs.
    need: Box<[f32]>,
    held: f32,
    held_for: usize,
    /// Frames since the last one that was too loud.
    calm_for: usize,
    recent: Box<[f32]>,
    sum: f64,
}

impl Limiter {
    pub fn new(rate: u32, ceiling: f32) -> Self {
        let reach = (rate as f32 * 0.0018) as usize;
        Self {
            ceiling,
            release: approach(1.0 / rate as f32, 0.12),
            reach,
            at: 0,
            delay: [vec![0.0; reach].into(), vec![0.0; reach].into()],
            need: vec![1.0; reach].into(),
            held: 1.0,
            held_for: 0,
            calm_for: reach,
            recent: vec![1.0; reach].into(),
            sum: reach as f64,
        }
    }

    pub fn run(&mut self, left: &mut Block, right: &mut Block, n: usize) {
        for i in 0..n {
            let (l, r) = (left[i], right[i]);
            let peak = l.abs().max(r.abs());
            let need = if peak > self.ceiling {
                self.ceiling / peak
            } else {
                1.0
            };
            self.need[self.at] = need;
            self.calm_for = if need < 1.0 { 0 } else { self.calm_for + 1 };
            if need <= self.held {
                self.held = need;
                self.held_for = self.reach;
            } else if self.held_for > 0 {
                self.held_for -= 1;
            } else {
                // The deepest cut has left the window: recover, but never above what is coming.
                let next = self.held + (1.0 - self.held) * self.release;
                self.held = if self.calm_for >= self.reach {
                    if next > 0.9999 { 1.0 } else { next }
                } else {
                    self.need.iter().fold(next, |m, g| m.min(*g))
                };
            }
            self.sum += self.held as f64 - self.recent[self.at] as f64;
            self.recent[self.at] = self.held;
            let gain = (self.sum / self.reach as f64) as f32;

            left[i] = (std::mem::replace(&mut self.delay[0][self.at], l) * gain)
                .clamp(-self.ceiling, self.ceiling);
            right[i] = (std::mem::replace(&mut self.delay[1][self.at], r) * gain)
                .clamp(-self.ceiling, self.ceiling);
            self.at += 1;
            if self.at == self.reach {
                self.at = 0;
                // Restart the running sum before rounding errors can accumulate.
                self.sum = self.recent.iter().map(|g| *g as f64).sum();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_passes_through_its_samples() {
        assert_eq!(cubic(0.3, 0.5, -0.2, 0.9, 0.0), 0.5);
        assert!((cubic(0.3, 0.5, -0.2, 0.9, 1.0) + 0.2).abs() < 1e-6);
        assert!((cubic(1.0, 2.0, 3.0, 4.0, 0.25) - 2.25).abs() < 1e-6);
    }

    #[test]
    fn limiter_holds_the_ceiling_and_leaves_quiet_sound_alone() {
        let mut limiter = Limiter::new(48_000, 0.9);
        let mut phase = 0.0f32;
        let mut worst = 0.0f32;
        for block in 0..400 {
            let level = if block % 40 < 3 { 5.0 } else { 0.2 };
            let mut l: Block = std::array::from_fn(|_| {
                phase += 0.13;
                phase.sin() * level
            });
            let mut r = l;
            limiter.run(&mut l, &mut r, BLOCK);
            worst = l.iter().fold(worst, |m, x| m.max(x.abs()));
        }
        assert!(worst <= 0.9 && worst > 0.85, "peak {worst}");

        let mut calm = Limiter::new(48_000, 0.9);
        let latency = calm.reach;
        let source: Vec<f32> = (0..BLOCK * 8)
            .map(|i| (i as f32 * 0.05).sin() * 0.5)
            .collect();
        for (k, chunk) in source.chunks(BLOCK).enumerate() {
            let mut l: Block = chunk.try_into().unwrap();
            let mut r = l;
            calm.run(&mut l, &mut r, BLOCK);
            for (i, x) in l.iter().enumerate() {
                let at = k * BLOCK + i;
                let expected = if at < latency {
                    0.0
                } else {
                    source[at - latency]
                };
                assert!((x - expected).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn reverb_decays_as_asked() {
        let room = Room {
            decay: 2.0,
            damping: 18_000.0,
            low_cut: 20.0,
        };
        let mut reverb = Reverb::new(48_000, 0.01, 1.0, room);
        let mut energy = Vec::new();
        let blocks = 48_000 * 3 / BLOCK;
        for k in 0..blocks {
            let mut input = [0.0; BLOCK];
            if k == 0 {
                input[0] = 1.0;
            }
            let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
            reverb.run([&input, &input], [&mut l, &mut r], BLOCK);
            energy.push(l.iter().chain(&r).map(|x| x * x).sum::<f32>());
        }
        let level = |secs: f32| {
            let at = (secs * 48_000.0 / BLOCK as f32) as usize;
            10.0 * (energy[at..at + 60].iter().sum::<f32>()).log10()
        };
        let drop = level(0.3) - level(1.3);
        assert!((24.0..38.0).contains(&drop), "fell {drop} dB in one second");
    }

    #[test]
    fn lowpass_removes_highs_only() {
        let mut filter = StereoLowpass::default();
        let mut run = |freq: f32| {
            let mut peak = 0.0f32;
            for k in 0..60 {
                let tone: Block =
                    std::array::from_fn(|i| (TAU * freq * (k * BLOCK + i) as f32 / 48_000.0).sin());
                let mut pair = [tone; 2];
                filter.run(&mut pair, BLOCK, 800.0, 48_000.0);
                if k > 40 {
                    peak = pair[0].iter().fold(peak, |m, x| m.max(x.abs()));
                }
            }
            peak
        };
        assert!(run(80.0) > 0.95);
        assert!(run(8_000.0) < 0.02);
    }
}
