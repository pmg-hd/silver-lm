//! Small math helpers shared by gameplay, animation and UI.

use glam::{Quat, Vec2, Vec3};

/// Frame-rate independent exponential approach. `rate` is roughly `1 / time_constant`.
pub fn damp(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    target + (current - target) * (-rate * dt).exp()
}

pub fn damp_vec3(current: Vec3, target: Vec3, rate: f32, dt: f32) -> Vec3 {
    target + (current - target) * (-rate * dt).exp()
}

/// Moves `current` towards `target` by at most `max_delta`.
pub fn approach(current: f32, target: f32, max_delta: f32) -> f32 {
    if (target - current).abs() <= max_delta { target } else { current + (target - current).signum() * max_delta }
}

/// Wraps an angle to `(-PI, PI]`.
pub fn wrap_angle(angle: f32) -> f32 {
    let mut a = angle % std::f32::consts::TAU;
    if a <= -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    } else if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    a
}

/// [`damp`] along the shortest arc.
pub fn damp_angle(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    wrap_angle(current + wrap_angle(target - current) * (1.0 - (-rate * dt).exp()))
}

/// Forward vector of a yaw angle. Yaw 0 looks at -Z; positive yaw turns left (counter-clockwise
/// seen from above), matching `Quat::from_rotation_y`.
pub fn yaw_forward(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}

/// Yaw whose [`yaw_forward`] points along the horizontal part of `dir`.
pub fn yaw_of(dir: Vec3) -> f32 {
    (-dir.x).atan2(-dir.z)
}

/// Unit forward vector of a yaw/pitch pair; positive pitch looks up.
pub fn look_dir(yaw: f32, pitch: f32) -> Vec3 {
    Quat::from_euler(glam::EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z
}

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Drops the Y component.
pub fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

/// Critically damped-ish spring used by the camera and by every UI transition.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
}

impl Spring {
    pub fn at(value: f32) -> Self {
        Self { value, velocity: 0.0 }
    }

    /// Advances towards `target`. `frequency` in Hz; `damping` 1.0 = critical, < 1 overshoots.
    pub fn update(&mut self, target: f32, frequency: f32, damping: f32, dt: f32) -> f32 {
        let omega = frequency * std::f32::consts::TAU;
        // Semi-implicit integration that stays stable for large `omega * dt`.
        let f = 1.0 + 2.0 * dt * damping * omega;
        let oo = omega * omega;
        let hoo = dt * oo;
        let hhoo = dt * hoo;
        let det_inv = 1.0 / (f + hhoo);
        let det_x = f * self.value + dt * self.velocity + hhoo * target;
        let det_v = self.velocity + hoo * (target - self.value);
        self.value = det_x * det_inv;
        self.velocity = det_v * det_inv;
        self.value
    }
}

/// Tiny deterministic generator (SplitMix64) so gameplay, level art and tests are reproducible.
#[derive(Clone, Debug)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.unit()
    }

    pub fn in_circle(&mut self, radius: f32) -> Vec2 {
        let a = self.range(0.0, std::f32::consts::TAU);
        let r = radius * self.unit().sqrt();
        Vec2::new(a.cos() * r, a.sin() * r)
    }

    pub fn in_sphere(&mut self) -> Vec3 {
        loop {
            let v = Vec3::new(self.range(-1.0, 1.0), self.range(-1.0, 1.0), self.range(-1.0, 1.0));
            if v.length_squared() <= 1.0 {
                return v;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_round_trip() {
        for i in -30..30 {
            let yaw = i as f32 * 0.1;
            assert!(wrap_angle(yaw_of(yaw_forward(yaw)) - yaw).abs() < 1e-4);
            assert!((Quat::from_rotation_y(yaw) * Vec3::NEG_Z).distance(yaw_forward(yaw)) < 1e-5);
        }
    }

    #[test]
    fn spring_settles() {
        let mut s = Spring::at(0.0);
        for _ in 0..240 {
            s.update(1.0, 3.0, 1.0, 1.0 / 60.0);
        }
        assert!((s.value - 1.0).abs() < 1e-3);
    }

    #[test]
    fn rng_unit_range() {
        let mut r = Rng::new(7);
        assert!((0..10_000).map(|_| r.unit()).all(|v| (0.0..1.0).contains(&v)));
    }
}
