//! Notices when a body that goes down hits the floor in the finished pose. Deaths are animated, not
//! simulated, so only the picture knows when the hips and the back arrive and how fast.

use glam::Vec3;

/// A part of a falling body stopped by the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thud {
    pub position: Vec3,
    /// How fast it came down, in metres per second.
    pub speed: f32,
}

/// Slower arrivals make no sound worth hearing.
const GENTLE: f32 = 1.5;
/// Joints of a body that lies are at most this high, in units of the reference leg. Above, the body
/// is only buckling.
pub const LYING: f32 = 0.2;
/// A part has arrived once it has lost this much of its speed.
const STOPPED: f32 = 0.4;

/// Watches one part of the body.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tumble {
    height: f32,
    /// Fastest descent since it last stopped.
    fall: f32,
    watching: bool,
}

impl Tumble {
    /// Returns the speed of the part, now at `height`, if it was stopped during the last `dt`
    /// seconds.
    pub fn watch(&mut self, height: f32, dt: f32) -> Option<f32> {
        if dt <= 0.0 {
            return None;
        }
        let last = std::mem::replace(&mut self.height, height);
        if !std::mem::replace(&mut self.watching, true) {
            return None;
        }
        let down = (last - height) / dt;
        self.fall = self.fall.max(down);
        if down > self.fall * STOPPED {
            return None;
        }
        let fall = std::mem::take(&mut self.fall);
        (fall > GENTLE).then_some(fall)
    }

    /// The body is doing something else.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_part_is_heard_once_at_any_frame_rate() {
        for rate in [30.0, 60.0, 144.0, 240.0] {
            let dt = 1.0 / rate;
            let mut tumble = Tumble::default();
            let mut heard = Vec::new();
            for i in 0..(2.0 * rate) as i32 {
                let t = i as f32 * dt;
                let height = (1.0 - 4.9 * t * t).max(0.1);
                heard.extend(tumble.watch(height, dt).map(|speed| (t, speed)));
            }
            let [(at, speed)] = heard[..] else {
                panic!("{heard:?} at {rate} fps");
            };
            assert!((at - 0.43).abs() < 1.5 * dt + 0.01 && (3.4..4.4).contains(&speed));
        }
    }
}
