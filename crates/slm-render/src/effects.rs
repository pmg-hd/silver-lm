//! Particle simulation: turns [`FxBurst`]s into particles and moves them.
//!
//! Every effect is a small recipe in [`Effects::spawn`]. Looks live in `particle_shapes.wgsl`; a
//! particle only carries its shape, colours and motion.

use std::f32::consts::TAU;

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};
use slm_core::math::Rng;
use slm_core::scene::{FxBurst, FxKind, SceneFrame, WaterBody, Waterfall};
use slm_core::settings::{GraphicsSettings, Preset};

/// Mirrors the SHAPE_ constants in `particle_shapes.wgsl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum Shape {
    Glow = 0,
    Spark = 1,
    Smoke = 2,
    Chip = 3,
    Star = 4,
    Ring = 5,
    Blade = 6,
    Drop = 7,
    Bubble = 8,
    Foam = 9,
    Burst = 10,
    Mote = 11,
    Fire = 12,
    Streak = 13,
    Mist = 14,
}

/// How the quad is oriented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum Facing {
    Camera = 0,
    /// Long side along `axis`, turned towards the camera.
    Along = 1,
    /// Flat, perpendicular to `axis`.
    Plane = 2,
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    shape: Shape,
    facing: Facing,
    position: Vec3,
    velocity: Vec3,
    /// Used by `Along` and `Plane` when the velocity does not decide.
    axis: Vec3,
    age: f32,
    life: f32,
    size: [f32; 2],
    /// Above 1 the growth happens early and then slows down.
    ease: f32,
    stretch: f32,
    rotation: f32,
    spin: f32,
    color: Vec4,
    fade_to: Vec4,
    gravity: f32,
    drag: f32,
    wind: f32,
    /// Sideways wobble in m/s, for bubbles and motes.
    wobble: f32,
    /// Height at which it bounces.
    floor: f32,
    /// Moves the quad towards the camera so bodies do not swallow it.
    pull: f32,
    seed: f32,
}

/// Mirrors `struct Particle` in `particles.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GpuParticle {
    position: Vec3,
    size: f32,
    axis: Vec3,
    stretch: f32,
    color: Vec4,
    /// Shape + 32 * facing, progress, rotation, seed.
    params: Vec4,
}

pub struct Effects {
    particles: Vec<Particle>,
    rng: Rng,
    mist: Vec<(Vec3, f32)>,
    mist_debt: f32,
    sorted: Vec<(f32, u32)>,
}

const NO_FLOOR: f32 = f32::MIN;
const AETHER: Vec3 = Vec3::new(0.16, 0.72, 1.55);
const DUST: Vec3 = Vec3::new(0.66, 0.57, 0.44);
const STONE: Vec3 = Vec3::new(0.56, 0.50, 0.41);
/// Falls further away than this get no spray.
const MIST_RANGE: f32 = 60.0;

fn budget(settings: &GraphicsSettings) -> usize {
    match settings.preset {
        Preset::Low => 700,
        Preset::Medium => 1600,
        Preset::High | Preset::Custom => 3500,
        Preset::Ultra => 6000,
    }
}

impl Particle {
    fn new(shape: Shape, position: Vec3, life: f32) -> Self {
        Self {
            shape,
            facing: Facing::Camera,
            position,
            velocity: Vec3::ZERO,
            axis: Vec3::Y,
            age: 0.0,
            life,
            size: [0.1, 0.1],
            ease: 1.0,
            stretch: 1.0,
            rotation: 0.0,
            spin: 0.0,
            color: Vec4::ONE,
            fade_to: Vec4::ONE,
            gravity: 0.0,
            drag: 0.0,
            wind: 0.0,
            wobble: 0.0,
            floor: NO_FLOOR,
            pull: 0.0,
            seed: 0.0,
        }
    }

    /// Light instead of matter: alpha 0.
    fn glowing(mut self, color: Vec3) -> Self {
        self.color = color.extend(0.0);
        self.fade_to = self.color;
        self
    }

    fn solid(mut self, color: Vec3, alpha: f32) -> Self {
        self.color = color.extend(alpha);
        self.fade_to = self.color;
        self
    }

    fn sized(mut self, from: f32, to: f32) -> Self {
        self.size = [from, to];
        self
    }

    fn moving(mut self, velocity: Vec3, drag: f32, gravity: f32) -> Self {
        (self.velocity, self.drag, self.gravity) = (velocity, drag, gravity);
        self
    }

    fn step(&mut self, dt: f32, wind: Vec3, time: f32) {
        self.age += dt;
        // A negative age is a delay.
        if self.age < 0.0 {
            return;
        }
        self.velocity.y -= self.gravity * dt;
        let air = wind * self.wind;
        let k = (-self.drag * dt).exp();
        self.velocity = air + (self.velocity - air) * k;
        if self.wobble > 0.0 {
            let phase = time * (3.0 + 2.0 * self.seed) + self.seed * 50.0;
            self.position +=
                Vec3::new(phase.sin(), 0.0, (phase * 0.83 + 1.0).cos()) * self.wobble * dt;
        }
        self.position += self.velocity * dt;
        self.rotation += self.spin * dt;
        if self.position.y < self.floor {
            self.position.y = self.floor;
            self.velocity = Vec3::new(
                self.velocity.x * 0.55,
                -self.velocity.y * 0.34,
                self.velocity.z * 0.55,
            );
            self.spin *= 0.5;
            if self.velocity.y < 0.25 {
                (self.velocity, self.spin, self.gravity) = (Vec3::ZERO, 0.0, 0.0);
            }
        }
    }

    fn gpu(&self) -> GpuParticle {
        let t = (self.age / self.life).clamp(0.0, 1.0);
        let grown = 1.0 - (1.0 - t).powf(self.ease);
        let moving = self.facing == Facing::Along && self.velocity.length_squared() > 1e-4;
        let speed = self.velocity.length();
        GpuParticle {
            position: self.position,
            size: self.size[0] + (self.size[1] - self.size[0]) * grown,
            axis: if moving {
                self.velocity / speed
            } else {
                self.axis
            },
            stretch: self.stretch,
            color: self.color.lerp(self.fade_to, t),
            params: Vec4::new(
                (self.shape as u32 + 32 * self.facing as u32) as f32,
                t,
                self.rotation,
                // The fractional part is the seed, the whole part the pull in centimetres.
                (self.pull * 100.0).round() + self.seed.fract() * 0.999,
            ),
        }
    }
}

impl Effects {
    pub fn new() -> Self {
        Self {
            particles: Vec::new(),
            rng: Rng::new(0xFA11),
            mist: Vec::new(),
            mist_debt: 0.0,
            sorted: Vec::new(),
        }
    }

    pub fn load(&mut self, falls: &[Waterfall], water: &[WaterBody]) {
        self.particles.clear();
        self.mist = falls
            .iter()
            .filter(|f| water.iter().any(|w| crate::frame::contains(w, f.bottom)))
            .map(|f| (f.bottom, f.width))
            .collect();
    }

    /// Moves everything, spawns this frame's bursts and returns instances sorted back to front.
    pub fn update(
        &mut self,
        frame: &SceneFrame,
        water: Option<&WaterBody>,
        settings: &GraphicsSettings,
        out: &mut Vec<GpuParticle>,
    ) {
        out.clear();
        let dt = (frame.dt * frame.atmosphere.time_scale).clamp(0.0, 0.1);
        let wind = frame.atmosphere.wind;
        for p in &mut self.particles {
            p.step(dt, wind, frame.time);
            if p.shape == Shape::Bubble && water.is_some_and(|w| p.position.y > w.level - 0.04) {
                p.age = p.life;
            }
        }
        self.particles.retain(|p| p.age < p.life);

        let budget = budget(settings);
        let density = match settings.preset {
            Preset::Low => 0.45,
            Preset::Medium => 0.75,
            Preset::High | Preset::Custom => 1.0,
            Preset::Ultra => 1.3,
        };
        for burst in &frame.bursts {
            if burst.position.is_finite() && burst.position.distance(frame.camera.position) < 140.0
            {
                // The closest feet tell how high the ground is; nothing else here knows it.
                let floor = frame
                    .displacers
                    .iter()
                    .filter(|d| d.position.distance(burst.position) < 4.0)
                    .map(|d| d.position.y)
                    .fold(NO_FLOOR, f32::max);
                self.spawn(burst, floor.min(burst.position.y), density, water);
            }
        }
        self.spawn_mist(frame, dt, density);
        if self.particles.len() > budget {
            // Oldest first: they are the most faded ones.
            self.particles.drain(..self.particles.len() - budget);
        }

        self.sorted.clear();
        let eye = frame.camera.position;
        self.sorted.extend(
            self.particles
                .iter()
                .enumerate()
                .filter(|(_, p)| p.age >= 0.0)
                .map(|(i, p)| (p.position.distance_squared(eye), i as u32)),
        );
        self.sorted.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        out.extend(
            self.sorted
                .iter()
                .map(|&(_, i)| self.particles[i as usize].gpu()),
        );
    }

    fn spawn_mist(&mut self, frame: &SceneFrame, dt: f32, density: f32) {
        self.mist_debt = (self.mist_debt + dt * 26.0 * density).min(8.0);
        while self.mist_debt >= 1.0 {
            self.mist_debt -= 1.0;
            for i in 0..self.mist.len() {
                let (foot, width) = self.mist[i];
                if foot.distance(frame.camera.position) > MIST_RANGE {
                    continue;
                }
                let r = &mut self.rng;
                let side = r.range(-0.55, 0.55) * width;
                let at = foot + Vec3::new(r.range(-0.8, 0.6), r.range(-0.1, 0.5), side);
                let up = Vec3::new(r.range(-1.2, 0.4), r.range(0.5, 1.9), r.range(-0.5, 0.5));
                let mut p = Particle::new(Shape::Mist, at, r.range(1.8, 3.4))
                    .solid(Vec3::splat(0.95), r.range(0.20, 0.38))
                    .sized(0.7, r.range(2.0, 3.4))
                    .moving(up, 0.9, 0.05);
                (p.wind, p.seed, p.rotation, p.spin) =
                    (0.35, r.unit(), r.range(0.0, TAU), r.range(-0.3, 0.3));
                self.particles.push(p);
                if r.unit() < 0.5 {
                    let jump = Vec3::new(r.range(-2.2, 0.8), r.range(1.6, 3.8), r.range(-1.5, 1.5));
                    let mut p = Particle::new(Shape::Drop, at, r.range(0.4, 0.8))
                        .solid(Vec3::new(0.85, 0.95, 1.0), 0.8)
                        .sized(0.035, 0.02)
                        .moving(jump, 0.4, 9.8);
                    (p.facing, p.stretch, p.seed) = (Facing::Along, 2.6, r.unit());
                    self.particles.push(p);
                }
            }
        }
    }

    fn spawn(&mut self, burst: &FxBurst, floor: f32, density: f32, water: Option<&WaterBody>) {
        let FxBurst {
            kind,
            position: at,
            scale,
            ..
        } = *burst;
        let hostile = scale < 0.0;
        let s = scale.abs().clamp(0.05, 4.0);
        let dir = burst.direction.normalize_or_zero();
        let list = &mut self.particles;
        let r = &mut self.rng;
        let many = |n: f32| ((n * density * s.clamp(0.4, 1.8)).round() as usize).max(1);
        let few = |n: f32| ((n * density).round() as usize).max(2);
        // Random direction in the half space of `axis`, or anywhere without one.
        let scatter = |r: &mut Rng, axis: Vec3, spread: f32| {
            (axis + r.in_sphere() * spread).normalize_or(Vec3::Y)
        };

        let puff = |at: Vec3, velocity: Vec3, size: f32, life: f32, alpha: f32, r: &mut Rng| {
            let mut p = Particle::new(Shape::Smoke, at, life * r.range(0.75, 1.25))
                .solid(DUST * r.range(0.86, 1.12), alpha)
                .sized(size * 0.35, size * r.range(0.85, 1.25))
                .moving(velocity, 3.2, -0.25);
            (p.ease, p.wind, p.seed) = (2.4, 0.5, r.unit());
            (p.rotation, p.spin) = (r.range(0.0, TAU), r.range(-0.7, 0.7));
            p
        };
        let chip = |at: Vec3, velocity: Vec3, size: f32, color: Vec3, life: f32, r: &mut Rng| {
            let mut p = Particle::new(Shape::Chip, at, life * r.range(0.8, 1.3))
                .solid(color * r.range(0.8, 1.2), 1.0)
                .sized(size, size * 0.9)
                .moving(velocity, 0.25, 11.0);
            (p.floor, p.seed) = (
                if floor == NO_FLOOR {
                    NO_FLOOR
                } else {
                    floor + size * 0.4
                },
                r.unit(),
            );
            (p.rotation, p.spin) = (r.range(0.0, TAU), r.range(-14.0, 14.0));
            p
        };
        let spark = |at: Vec3, velocity: Vec3, size: f32, color: Vec3, life: f32, r: &mut Rng| {
            let mut p = Particle::new(Shape::Spark, at, life * r.range(0.6, 1.3))
                .glowing(color * r.range(0.7, 1.4))
                .sized(size, size * 0.25)
                .moving(velocity, 2.2, 7.0);
            (p.facing, p.stretch, p.floor, p.seed) = (Facing::Along, 9.0, floor, r.unit());
            p
        };
        let mote = |at: Vec3, velocity: Vec3, size: f32, color: Vec3, life: f32, r: &mut Rng| {
            let mut p = Particle::new(Shape::Mote, at, life * r.range(0.6, 1.4))
                .glowing(color * r.range(0.7, 1.3))
                .sized(size * r.range(0.7, 1.4), size * 0.25)
                .moving(velocity, 2.4, -0.7);
            (p.wobble, p.seed, p.spin) = (0.35, r.unit(), r.range(-3.0, 3.0));
            p
        };
        let glow = |at: Vec3, size: f32, color: Vec3, life: f32| {
            let mut p = Particle::new(Shape::Glow, at, life)
                .glowing(color)
                .sized(size, size * 1.15);
            p.pull = 0.25;
            p
        };
        let ring = |at: Vec3, axis: Option<Vec3>, from: f32, to: f32, color: Vec3, life: f32| {
            let mut p = Particle::new(Shape::Ring, at, life)
                .glowing(color)
                .sized(from, to);
            p.ease = 3.0;
            if let Some(axis) = axis {
                (p.facing, p.axis) = (Facing::Plane, axis);
            } else {
                p.pull = 0.3;
            }
            p
        };
        let drop = |at: Vec3, velocity: Vec3, size: f32, life: f32, r: &mut Rng| {
            let mut p = Particle::new(Shape::Drop, at, life * r.range(0.8, 1.2))
                .solid(Vec3::new(0.80, 0.94, 1.0), 0.85)
                .sized(size, size * 0.6)
                .moving(velocity, 0.35, 10.5);
            (p.facing, p.stretch, p.seed) = (Facing::Along, 2.4, r.unit());
            p
        };
        let foam_ring = |at: Vec3, from: f32, to: f32, life: f32, alpha: f32| {
            let mut p = Particle::new(Shape::Foam, at, life)
                .solid(Vec3::ONE, alpha)
                .sized(from, to);
            (p.facing, p.axis, p.ease, p.pull) = (Facing::Plane, Vec3::Y, 2.0, 0.22);
            p
        };

        match kind {
            FxKind::FootDust => {
                for _ in 0..many(5.0) {
                    let v =
                        scatter(r, dir * 0.4, 1.0).with_y(r.range(0.15, 0.7)) * r.range(0.4, 1.2);
                    list.push(puff(
                        at + r.in_sphere().with_y(0.03) * 0.10,
                        v,
                        0.30 * s.sqrt(),
                        0.6,
                        0.42,
                        r,
                    ));
                }
            }
            FxKind::LandDust => {
                let n = many(15.0);
                for i in 0..n {
                    let a = (i as f32 + r.unit()) / n as f32 * TAU;
                    let out = Vec3::new(a.cos(), r.range(0.05, 0.28), a.sin());
                    let speed = r.range(2.2, 3.8) * s.sqrt();
                    list.push(puff(
                        at + out * 0.18,
                        out * speed,
                        0.56 * s.sqrt(),
                        0.95,
                        0.75,
                        r,
                    ));
                }
                for _ in 0..many(4.0) {
                    let v = scatter(r, Vec3::Y, 0.9) * r.range(1.2, 2.8);
                    list.push(chip(at, v, 0.025, STONE, 0.7, r));
                }
            }
            FxKind::SlideDust => {
                for _ in 0..many(12.0) {
                    let v = scatter(r, Vec3::Y * 0.5, 1.0) * r.range(0.5, 2.0);
                    list.push(puff(
                        at + r.in_sphere().with_y(0.05) * 0.35,
                        v,
                        0.55,
                        0.9,
                        0.7,
                        r,
                    ));
                }
                for _ in 0..many(6.0) {
                    let v = scatter(r, Vec3::Y, 1.0) * r.range(1.0, 2.6);
                    list.push(chip(at, v, 0.02, STONE, 0.6, r));
                }
            }
            FxKind::GrassClippings => {
                for _ in 0..many(20.0) {
                    let green =
                        Vec3::new(0.20, 0.40, 0.06).lerp(Vec3::new(0.52, 0.62, 0.16), r.unit());
                    let v = scatter(r, dir + Vec3::Y * 0.6, 0.9) * r.range(1.0, 3.6);
                    let mut p =
                        Particle::new(Shape::Blade, at + r.in_sphere() * 0.15, r.range(0.8, 1.6))
                            .solid(green, 1.0)
                            .sized(r.range(0.035, 0.075), 0.03)
                            .moving(v, 2.6, 4.2);
                    (p.wind, p.wobble, p.seed) = (0.8, 0.5, r.unit());
                    (p.rotation, p.spin) = (r.range(0.0, TAU), r.range(-9.0, 9.0));
                    list.push(p);
                }
            }
            FxKind::WaterSplash => {
                let level = water.map_or(at.y, |w| {
                    if (w.level - at.y).abs() < 1.0 {
                        w.level
                    } else {
                        at.y
                    }
                });
                let at = at.with_y(level + 0.02);
                let n = many(34.0);
                for i in 0..n {
                    let a = (i as f32 + r.unit()) / n as f32 * TAU;
                    // A crown: the rim leans outwards, the middle shoots up.
                    let lean = r.range(0.15, 0.75);
                    let v = Vec3::new(a.cos() * lean, 1.0, a.sin() * lean)
                        * r.range(1.6, 4.4)
                        * s.sqrt();
                    list.push(drop(
                        at + Vec3::new(a.cos(), 0.0, a.sin()) * 0.16 * s,
                        v,
                        0.045 * s.sqrt(),
                        0.9,
                        r,
                    ));
                }
                for _ in 0..many(9.0) {
                    let v = scatter(r, Vec3::Y, 0.55) * r.range(1.0, 2.6) * s.sqrt();
                    let mut p = Particle::new(Shape::Mist, at, r.range(0.35, 0.7))
                        .solid(Vec3::ONE, 0.55)
                        .sized(0.12 * s, 0.62 * s)
                        .moving(v, 2.8, 4.0);
                    (p.seed, p.rotation, p.ease) = (r.unit(), r.range(0.0, TAU), 2.0);
                    list.push(p);
                }
                list.push(foam_ring(at, 0.15 * s, 1.25 * s, 1.1, 0.8));
            }
            FxKind::WaterRing => {
                let level = water.map_or(at.y, |w| {
                    if (w.level - at.y).abs() < 1.2 {
                        w.level
                    } else {
                        at.y
                    }
                });
                let at = at.with_y(level + 0.03);
                list.push(foam_ring(at, 0.18 * s, 1.5 * s, 1.5, 0.65));
                let mut second = foam_ring(at, 0.05 * s, 0.9 * s, 1.7, 0.5);
                second.age = -0.18;
                list.push(second);
            }
            FxKind::Drips => {
                for _ in 0..many(14.0) {
                    let from = at + r.in_sphere() * Vec3::new(0.28, 0.6, 0.28);
                    let v = r.in_sphere() * 0.5;
                    let mut p = drop(from, v, 0.022, 0.8, r);
                    p.floor = floor;
                    list.push(p);
                }
            }
            FxKind::Bubbles => {
                for _ in 0..few(9.0) {
                    let mut p =
                        Particle::new(Shape::Bubble, at + r.in_sphere() * 0.07, r.range(1.6, 3.4))
                            .solid(Vec3::new(0.75, 0.97, 1.0), 0.9)
                            .sized(r.range(0.012, 0.05), r.range(0.02, 0.06))
                            .moving(Vec3::Y * r.range(0.4, 0.9) + r.in_sphere() * 0.3, 1.6, -1.5);
                    (p.wobble, p.seed) = (0.30, r.unit());
                    list.push(p);
                }
            }
            FxKind::StoneChips => {
                for _ in 0..many(13.0) {
                    let v = scatter(r, dir + Vec3::Y * 0.4, 0.8) * r.range(1.5, 5.0);
                    let size = r.range(0.018, 0.055) * s.sqrt();
                    list.push(chip(at, v, size, STONE, 1.0, r));
                }
                for _ in 0..many(4.0) {
                    let v = scatter(r, dir, 0.6) * r.range(0.6, 1.8);
                    list.push(puff(at, v, 0.38 * s.sqrt(), 0.7, 0.5, r));
                }
            }
            FxKind::MetalSparks => {
                for i in 0..many(26.0) {
                    let v = scatter(r, dir * 0.9 + Vec3::Y * 0.2, 0.85) * r.range(2.5, 10.5);
                    let hot = if i % 4 == 0 {
                        Vec3::new(7.0, 5.6, 3.8)
                    } else {
                        Vec3::new(5.5, 2.5, 0.65)
                    };
                    list.push(spark(at, v, 0.017, hot, 0.42, r));
                }
                list.push(glow(at, 0.22 * s, Vec3::new(3.6, 2.0, 0.8), 0.09));
            }
            FxKind::AetherBurst => {
                for _ in 0..many(20.0) {
                    let v = scatter(r, dir * 0.5, 1.0) * r.range(0.6, 3.4) * s.sqrt();
                    list.push(mote(
                        at + r.in_sphere() * 0.12 * s,
                        v,
                        0.050,
                        AETHER * 2.2,
                        0.8,
                        r,
                    ));
                }
                for _ in 0..many(9.0) {
                    let v = scatter(r, dir * 0.8, 0.8) * r.range(3.0, 7.5);
                    let mut p = spark(at, v, 0.012, AETHER * 3.0, 0.28, r);
                    p.gravity = 0.0;
                    list.push(p);
                }
                list.push(glow(at, 0.40 * s, AETHER * 1.6, 0.18));
                list.push(ring(at, None, 0.08 * s, 0.55 * s, AETHER * 1.4, 0.28));
            }
            FxKind::ParryFlash => {
                let white = Vec3::new(1.0, 1.35, 1.75);
                // Blinding for two frames only: the next attack must stay readable.
                let mut core = Particle::new(Shape::Burst, at, 0.13)
                    .glowing(white * 5.0)
                    .sized(0.40, 0.75);
                (core.pull, core.seed, core.rotation) = (0.45, r.unit(), r.range(0.0, TAU));
                list.push(core);
                let mut star = Particle::new(Shape::Star, at, 0.26)
                    .glowing(white * 3.6)
                    .sized(1.05, 0.45);
                (star.pull, star.stretch) = (0.5, 1.6);
                list.push(star);
                list.push(ring(at, None, 0.15, 1.20, white * 1.8, 0.30));
                let mut late = ring(at, None, 0.08, 0.85, AETHER * 2.0, 0.40);
                late.age = -0.045;
                list.push(late);
                if dir != Vec3::ZERO {
                    list.push(ring(at, Some(dir), 0.15, 1.65, AETHER * 1.6, 0.36));
                }
                for i in 0..few(46.0) {
                    // Sparks leave in the plane of the clash, so the enemy behind stays visible.
                    let any = r.in_sphere();
                    let flat = (any - dir * any.dot(dir) * 0.8).normalize_or(Vec3::Y);
                    let tint = if i % 3 == 0 {
                        Vec3::new(6.0, 4.2, 2.0)
                    } else {
                        Vec3::new(2.4, 4.6, 7.0)
                    };
                    let speed = r.range(5.0, 15.0);
                    let mut p = spark(at + flat * 0.12, flat * speed, 0.018, tint, 0.36, r);
                    (p.drag, p.gravity) = (4.2, 3.0);
                    list.push(p);
                }
                for _ in 0..few(14.0) {
                    let v = scatter(r, Vec3::Y * 0.3, 1.0) * r.range(0.6, 2.4);
                    list.push(mote(at, v, 0.045, AETHER * 2.0, 0.9, r));
                }
            }
            FxKind::DodgeAfterimage => {
                let perfect = s > 1.0;
                for _ in 0..few(if perfect { 26.0 } else { 9.0 }) {
                    let offset = r.in_circle(0.34);
                    let from = at + Vec3::new(offset.x, r.range(-0.8, 0.8), offset.y);
                    let mut p = Particle::new(Shape::Streak, from, r.range(0.22, 0.5))
                        .glowing(AETHER * r.range(0.8, 1.9))
                        .sized(r.range(0.006, 0.013), 0.002);
                    let along = if dir == Vec3::ZERO { Vec3::Y } else { dir };
                    (p.facing, p.stretch, p.velocity) =
                        (Facing::Along, 22.0, along * r.range(0.6, 1.8));
                    list.push(p);
                }
                for _ in 0..few(if perfect { 22.0 } else { 6.0 }) {
                    let from = at + r.in_sphere() * Vec3::new(0.35, 0.8, 0.35);
                    let v = r.in_sphere() * 0.8;
                    list.push(mote(from, v, 0.035, AETHER * 1.8, 0.8, r));
                }
                if perfect {
                    list.push(ring(
                        at - Vec3::Y * 0.92,
                        Some(Vec3::Y),
                        0.2,
                        1.7,
                        AETHER * 1.7,
                        0.5,
                    ));
                    list.push(ring(at, None, 0.35, 1.15, AETHER * 1.2, 0.36));
                }
            }
            FxKind::TelegraphGlint => {
                let color = if hostile {
                    Vec3::new(6.0, 0.32, 0.20)
                } else {
                    Vec3::new(4.2, 3.3, 1.7)
                };
                // A brief flash at the opening of the parry window. It must
                // clear before the hit so there is no second timing signal.
                let mut star = Particle::new(Shape::Star, at, 0.23)
                    .glowing(color)
                    .sized(0.55, 0.55);
                // Shape::Star swells and shrinks by itself; a quarter turn sells the twinkle.
                (star.pull, star.spin, star.stretch) = (0.6, 1.1, 1.0);
                list.push(star);
                let mut small = Particle::new(Shape::Star, at, 0.16)
                    .glowing(color * 0.7)
                    .sized(0.20, 0.20);
                (small.pull, small.rotation) = (0.6, std::f32::consts::FRAC_PI_4);
                list.push(small);
            }
            FxKind::MuzzleFlashBlue | FxKind::MuzzleFlashRed => {
                let blue = kind == FxKind::MuzzleFlashBlue;
                let color = if blue {
                    AETHER * 3.6
                } else {
                    Vec3::new(7.0, 1.3, 0.5)
                };
                let mut tongue = Particle::new(Shape::Spark, at + dir * 0.13, 0.07)
                    .glowing(color * 1.4)
                    .sized(0.055, 0.03);
                (tongue.facing, tongue.axis, tongue.stretch, tongue.pull) =
                    (Facing::Along, dir, 4.2, 0.05);
                list.push(tongue);
                let mut burst = Particle::new(Shape::Burst, at + dir * 0.03, 0.06)
                    .glowing(color)
                    .sized(0.17, 0.24);
                (burst.rotation, burst.seed, burst.pull) = (r.range(0.0, TAU), r.unit(), 0.08);
                list.push(burst);
                list.push(ring(
                    at + dir * 0.06,
                    Some(dir),
                    0.04,
                    0.26,
                    color * 0.35,
                    0.16,
                ));
                for _ in 0..few(6.0) {
                    let v = scatter(r, dir * 2.2, 0.8) * r.range(3.0, 7.0);
                    list.push(spark(at, v, 0.008, color, 0.18, r));
                }
                if !blue {
                    let mut p = puff(at + dir * 0.1, dir * 0.8, 0.22, 0.6, 0.22, r);
                    p.color = Vec4::new(0.30, 0.26, 0.26, 0.25);
                    p.fade_to = p.color;
                    list.push(p);
                }
            }
            FxKind::HealMotes => {
                let n = few(30.0);
                for i in 0..n {
                    let t = i as f32 / n as f32;
                    let a = t * TAU * 3.0;
                    let from = at + Vec3::new(a.cos() * 0.45, -0.95 + 1.1 * t, a.sin() * 0.45);
                    let around = Vec3::new(-a.sin(), 0.0, a.cos());
                    let color =
                        Vec3::new(0.35, 1.9, 1.25).lerp(Vec3::new(1.5, 1.9, 0.9), r.unit() * 0.6);
                    let mut p = mote(
                        from,
                        around * 0.9 + Vec3::Y * r.range(0.5, 1.1),
                        0.055 * s.sqrt(),
                        color * 1.5,
                        1.1,
                        r,
                    );
                    p.drag = 1.0;
                    p.age = -0.35 * t;
                    list.push(p);
                }
                list.push(glow(at, 0.7 * s.sqrt(), Vec3::new(0.18, 0.75, 0.50), 0.45));
                list.push(ring(
                    at - Vec3::Y * 0.93,
                    Some(Vec3::Y),
                    0.15,
                    1.1,
                    Vec3::new(0.3, 1.5, 1.0),
                    0.7,
                ));
            }
            FxKind::Explosion => {
                let big = s.sqrt();
                let mut core = Particle::new(Shape::Burst, at, 0.12)
                    .glowing(Vec3::new(14.0, 9.0, 4.5))
                    .sized(1.0 * s, 1.9 * s);
                (core.pull, core.seed) = (0.3, r.unit());
                list.push(core);
                list.push(ring(
                    at,
                    Some(Vec3::Y),
                    0.3 * s,
                    2.4 * s,
                    Vec3::new(2.6, 1.5, 0.8),
                    0.42,
                ));
                for _ in 0..few(17.0) {
                    let out = scatter(r, Vec3::Y * 0.35, 1.0);
                    let mut p = Particle::new(
                        Shape::Fire,
                        at + out * 0.18 * s,
                        r.range(0.7, 1.35) * big.max(0.7),
                    )
                    .solid(Vec3::new(0.20, 0.155, 0.15), 1.0)
                    .sized(0.35 * s, r.range(0.75, 1.15) * s)
                    .moving(out * r.range(1.5, 4.2) * big, 2.8, -0.9);
                    (p.ease, p.wind, p.seed) = (2.6, 0.35, r.unit());
                    (p.rotation, p.spin) = (r.range(0.0, TAU), r.range(-0.8, 0.8));
                    list.push(p);
                }
                for _ in 0..few(8.0) {
                    let v =
                        Vec3::new(r.range(-0.4, 0.4), r.range(0.8, 2.0), r.range(-0.4, 0.4)) * big;
                    let mut p = puff(at + r.in_sphere() * 0.3 * s, v, 1.25 * s, 2.0, 0.8, r);
                    p.color = Vec4::new(0.24, 0.21, 0.22, 0.85);
                    p.fade_to = Vec4::new(0.34, 0.31, 0.31, 0.75);
                    p.age = -r.range(0.05, 0.25);
                    list.push(p);
                }
                for _ in 0..few(30.0) {
                    let v = scatter(r, Vec3::Y * 0.6, 1.0) * r.range(4.0, 12.0) * big;
                    list.push(spark(at, v, 0.020, Vec3::new(6.5, 2.7, 0.6), 0.8, r));
                }
                for _ in 0..few(13.0) {
                    let v = scatter(r, Vec3::Y * 0.8, 0.9) * r.range(2.5, 7.0) * big;
                    let size = r.range(0.03, 0.085) * big;
                    list.push(chip(at, v, size, STONE * 0.75, 1.5, r));
                }
            }
            FxKind::Collapse => {
                let wide = 1.2 * s;
                for _ in 0..many(24.0) {
                    let from = at + r.in_sphere() * Vec3::new(wide, 0.4, wide);
                    let v = Vec3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.6), r.range(-1.0, 1.0));
                    let size = r.range(0.05, 0.22) * s.sqrt();
                    let mut p = chip(from, v, size, STONE, 2.2, r);
                    p.floor = NO_FLOOR;
                    p.spin *= 0.4;
                    list.push(p);
                }
                for _ in 0..many(16.0) {
                    let from = at + r.in_sphere() * Vec3::new(wide, 0.5, wide);
                    let v = Vec3::new(r.range(-0.8, 0.8), r.range(-1.6, 0.5), r.range(-0.8, 0.8));
                    let mut p = puff(from, v, 1.6 * s.sqrt(), 2.4, 0.82, r);
                    (p.drag, p.gravity) = (1.0, 0.6);
                    list.push(p);
                }
            }
            FxKind::GrappleSpark => {
                for _ in 0..many(16.0) {
                    let v = scatter(r, dir * 0.4, 1.0) * r.range(2.0, 6.5);
                    list.push(spark(at, v, 0.012, AETHER * 3.2, 0.32, r));
                }
                let mut star = Particle::new(Shape::Star, at, 0.22)
                    .glowing(AETHER * 2.6)
                    .sized(0.55 * s, 0.3 * s);
                star.pull = 0.3;
                list.push(star);
                list.push(ring(at, None, 0.06, 0.42 * s, AETHER * 1.6, 0.26));
                for _ in 0..many(6.0) {
                    let v = r.in_sphere() * 1.2;
                    list.push(mote(at, v, 0.035, AETHER * 2.0, 0.6, r));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [FxKind; 20] = [
        FxKind::FootDust,
        FxKind::LandDust,
        FxKind::SlideDust,
        FxKind::GrassClippings,
        FxKind::WaterSplash,
        FxKind::WaterRing,
        FxKind::Drips,
        FxKind::Bubbles,
        FxKind::StoneChips,
        FxKind::MetalSparks,
        FxKind::AetherBurst,
        FxKind::ParryFlash,
        FxKind::DodgeAfterimage,
        FxKind::TelegraphGlint,
        FxKind::MuzzleFlashBlue,
        FxKind::MuzzleFlashRed,
        FxKind::HealMotes,
        FxKind::Explosion,
        FxKind::Collapse,
        FxKind::GrappleSpark,
    ];

    fn frame(bursts: Vec<FxBurst>) -> SceneFrame {
        SceneFrame {
            bursts,
            dt: 1.0 / 60.0,
            ..Default::default()
        }
    }

    #[test]
    fn every_effect_appears_and_ends() {
        let settings = GraphicsSettings::default();
        for kind in KINDS {
            let mut effects = Effects::new();
            let mut out = Vec::new();
            for (scale, direction) in [(1.0, Vec3::Y), (-1.0, Vec3::ZERO)] {
                let burst = FxBurst {
                    kind,
                    position: Vec3::ZERO,
                    direction,
                    scale,
                };
                effects.update(&frame(vec![burst]), None, &settings, &mut out);
                assert!(!out.is_empty(), "{kind:?} draws nothing");
                let mut peak = 0;
                for _ in 0..400 {
                    effects.update(&frame(vec![]), None, &settings, &mut out);
                    peak = peak.max(out.len());
                    for p in &out {
                        assert!(
                            p.position.is_finite() && p.color.is_finite() && p.size.is_finite(),
                            "{kind:?}"
                        );
                    }
                }
                assert!(out.is_empty(), "{kind:?} never ends");
                assert!(peak < 160, "{kind:?} uses {peak} particles");
            }
        }
    }

    #[test]
    fn the_budget_holds_and_order_is_back_to_front() {
        let settings = GraphicsSettings::preset(Preset::Low);
        let mut effects = Effects::new();
        let mut out = Vec::new();
        let bursts = (0..60)
            .map(|i| FxBurst {
                kind: FxKind::Explosion,
                position: Vec3::new(i as f32, 0.0, -3.0),
                direction: Vec3::Y,
                scale: 1.0,
            })
            .collect();
        effects.update(&frame(bursts), None, &settings, &mut out);
        assert!(out.len() <= budget(&settings));
        let eye = frame(vec![]).camera.position;
        assert!(
            out.is_sorted_by(|a, b| a.position.distance(eye) >= b.position.distance(eye) - 1e-3)
        );
    }

    #[test]
    fn bubbles_stop_at_the_surface() {
        let water = WaterBody {
            center: glam::Vec2::ZERO,
            half_extent: glam::Vec2::splat(9.0),
            level: 1.0,
        };
        let mut effects = Effects::new();
        let mut out = Vec::new();
        let burst = FxBurst {
            kind: FxKind::Bubbles,
            position: Vec3::ZERO,
            direction: Vec3::Y,
            scale: 1.0,
        };
        effects.update(
            &frame(vec![burst]),
            Some(&water),
            &GraphicsSettings::default(),
            &mut out,
        );
        for _ in 0..300 {
            effects.update(
                &frame(vec![]),
                Some(&water),
                &GraphicsSettings::default(),
                &mut out,
            );
            assert!(out.iter().all(|p| p.position.y <= 1.0));
        }
    }
}
