//! Notices when the soles reach the floor in the finished pose, whatever motion moved them, so that
//! sounds and dust happen exactly when a foot is seen coming down.

use glam::Vec3;

/// A foot coming down, for sounds and dust that match the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footfall {
    pub position: Vec3,
    /// Seconds until the ball of the foot follows the heel; 0 when it lands flat or toes first.
    pub roll: f32,
    /// Only shifting her weight or finding her balance, not walking.
    pub settling: bool,
}

/// Height of the two ends of a sole over the floor under it, in units of the reference leg.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clearance {
    pub heel: f32,
    pub ball: f32,
    /// Whether the foot is on its way somewhere: soles may skim the floor then without landing.
    pub swinging: bool,
}

impl Clearance {
    fn lowest(self) -> f32 {
        self.heel.min(self.ball)
    }
}

/// A foot has to rise this high to be able to come down again.
const LIFTED: f32 = 0.05;
/// Soles closer to the floor than this look planted.
const TOUCHING: f32 = 0.022;
/// Landings are announced this many seconds early, about what a sound needs to leave the speakers.
const HEAD_START: f32 = 0.015;
/// A landing has a sound of its own, for both feet: what they do right after it is part of it.
const LANDING: f32 = 0.12;

/// Even the quickest feet take longer than this between two landings.
const SHORTEST_STEP: f32 = 0.15;

/// Watches one foot.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tread {
    lifted: bool,
    last: Clearance,
    /// Seconds during which the foot still belongs to the air.
    aloft: f32,
    /// Seconds since it came down.
    since: f32,
}

impl Tread {
    /// Returns the roll of the foot if it came down during the last `dt` seconds.
    pub fn watch(&mut self, now: Clearance, grounded: bool, dt: f32) -> Option<f32> {
        let last = std::mem::replace(&mut self.last, now);
        self.aloft = if grounded {
            (self.aloft - dt).max(0.0)
        } else {
            LANDING
        };
        if self.aloft > 0.0 {
            self.lifted = false;
            return None;
        }
        if dt <= 0.0 {
            return None;
        }
        let falling = (last.lowest() - now.lowest()).max(0.0) / dt;
        if self.lifted && !now.swinging && now.lowest() - falling * HEAD_START < TOUCHING {
            (self.lifted, self.since) = (false, 0.0);
            let ahead = now.ball - now.heel;
            let falling = (last.ball - now.ball) / dt;
            return Some(if ahead > 0.02 && falling > 0.05 {
                (ahead / falling).min(0.14)
            } else {
                0.0
            });
        }
        self.since += dt;
        self.lifted |= self.since > SHORTEST_STEP && now.lowest() > LIFTED;
        None
    }

    /// Something else has already told that this foot is down.
    pub fn rest(&mut self) {
        self.lifted = false;
    }
}
