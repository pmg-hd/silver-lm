//! Springs. Everything that moves in the interface goes through here.

use std::collections::HashMap;

use glam::Vec2;

/// Oscillation frequency in Hz and damping ratio (1 = no overshoot).
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    pub frequency: f32,
    pub damping: f32,
}

impl Feel {
    /// Focus changes, toggles.
    pub const SNAP: Feel = Feel {
        frequency: 4.6,
        damping: 0.78,
    };
    /// Panels and rows entering the screen.
    pub const ENTER: Feel = Feel {
        frequency: 2.4,
        damping: 0.82,
    };
    /// Fades and slow drifts: never overshoots.
    pub const CALM: Feel = Feel {
        frequency: 1.6,
        damping: 1.0,
    };
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
}

impl Spring {
    pub const fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }

    /// Implicit step: stable for any `dt`, so a long frame can never make the interface explode.
    pub fn step(&mut self, target: f32, feel: Feel, dt: f32) -> f32 {
        let omega = feel.frequency * std::f32::consts::TAU;
        let f = 1.0 + 2.0 * dt * feel.damping * omega;
        let stiffness = dt * omega * omega;
        let inverse = 1.0 / (f + dt * stiffness);
        let value = (f * self.value + dt * self.velocity + dt * stiffness * target) * inverse;
        self.velocity = (self.velocity + stiffness * (target - self.value)) * inverse;
        self.value = value;
        value
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring2 {
    x: Spring,
    y: Spring,
}

impl Spring2 {
    pub fn at(value: Vec2) -> Self {
        Self {
            x: Spring::at(value.x),
            y: Spring::at(value.y),
        }
    }

    pub fn step(&mut self, target: Vec2, feel: Feel, dt: f32) -> Vec2 {
        Vec2::new(
            self.x.step(target.x, feel, dt),
            self.y.step(target.y, feel, dt),
        )
    }

    pub fn value(&self) -> Vec2 {
        Vec2::new(self.x.value, self.y.value)
    }
}

/// Springs addressed by widget, created at their first target so nothing animates on arrival.
#[derive(Default)]
pub struct Springs(HashMap<(&'static str, u32), Spring>);

impl Springs {
    pub fn step(&mut self, id: (&'static str, u32), target: f32, feel: Feel, dt: f32) -> f32 {
        self.0
            .entry(id)
            .or_insert(Spring::at(target))
            .step(target, feel, dt)
    }
}

/// Position of a spring released from 0 towards 1, `t` seconds ago. Used for staggered entrances,
/// which only depend on the age of the screen and need no stored state.
pub fn settle(t: f32, feel: Feel) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    let omega = feel.frequency * std::f32::consts::TAU;
    let zeta = feel.damping;
    let decay = (-zeta * omega * t).exp();
    if zeta >= 0.999 {
        return 1.0 - decay * (1.0 + omega * t);
    }
    let root = (1.0 - zeta * zeta).sqrt();
    let damped = omega * root;
    1.0 - decay * ((damped * t).cos() + zeta / root * (damped * t).sin())
}

/// Entrance of the `index`-th element of a staggered group.
pub fn stagger(age: f32, index: usize) -> f32 {
    settle(age - 0.035 * index as f32, Feel::ENTER)
}

pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn springs_settle_at_any_frame_rate() {
        for fps in [5.0, 30.0, 144.0, 1000.0f32] {
            let mut spring = Spring::default();
            let mut highest = 0.0f32;
            for _ in 0..(fps * 3.0) as i32 {
                highest = highest.max(spring.step(1.0, Feel::SNAP, 1.0 / fps));
            }
            assert!((spring.value - 1.0).abs() < 1e-2, "{fps}: {}", spring.value);
            assert!(highest < 1.2, "{fps}: overshoot {highest}");
        }
    }

    #[test]
    fn settle_goes_from_zero_to_one() {
        for feel in [Feel::SNAP, Feel::ENTER, Feel::CALM] {
            assert_eq!(settle(-1.0, feel), 0.0);
            assert!(settle(0.01, feel) < 0.1);
            assert!((settle(3.0, feel) - 1.0).abs() < 1e-3);
        }
    }
}
