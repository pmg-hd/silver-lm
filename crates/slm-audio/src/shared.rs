//! Continuous state published by the game thread and sampled by the audio thread.
//!
//! Every value is an independent atomic. A block may see one value of this frame and another of
//! the last one, which is inaudible because the mixer smooths all of them.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use glam::Vec3;
use slm_core::audio::{AudioState, MusicArea};
use slm_core::settings::AudioSettings;

const AREAS: [MusicArea; 6] = [
    MusicArea::Title,
    MusicArea::Ruins,
    MusicArea::Garden,
    MusicArea::Temple,
    MusicArea::Escape,
    MusicArea::Resolution,
];

#[derive(Default)]
struct Float(AtomicU32);

impl Float {
    fn set(&self, x: f32) {
        // A NaN from the game must not silence the mixer for good.
        self.0
            .store(if x.is_finite() { x } else { 0.0 }.to_bits(), Relaxed);
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
}

#[derive(Default)]
struct Point([Float; 3]);

impl Point {
    fn set(&self, v: Vec3) {
        self.0
            .iter()
            .zip(v.to_array())
            .for_each(|(slot, x)| slot.set(x));
    }

    fn get(&self) -> Vec3 {
        Vec3::new(self.0[0].get(), self.0[1].get(), self.0[2].get())
    }
}

/// Linear gain of every volume slider.
#[derive(Clone, Copy, Debug)]
pub struct Volumes {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub voice: f32,
    pub interface: f32,
}

impl Volumes {
    /// Sliders follow a square law, closer to perceived loudness than a straight line. The mix is
    /// calibrated at the default settings, where every gain is exactly 1.
    pub fn from_settings(settings: &AudioSettings) -> Self {
        let taper = |value: f32, default: f32| (value.clamp(0.0, 1.0) / default).powi(2);
        let default = AudioSettings::default();
        Self {
            master: taper(settings.master, default.master),
            music: taper(settings.music, default.music),
            effects: taper(settings.effects, default.effects),
            voice: taper(settings.voice, default.voice),
            interface: taper(settings.interface, default.interface),
        }
    }
}

#[derive(Default)]
pub struct Shared {
    area: AtomicU32,
    boss_phase: AtomicU32,
    paused: AtomicU32,
    threat: Float,
    stealth: Float,
    underwater: Float,
    health: Float,
    time_scale: Float,
    wind: Float,
    waterfall: Point,
    core: Point,
    listener: Point,
    right: Point,
    master: Float,
    music: Float,
    effects: Float,
    voice: Float,
    interface: Float,
}

impl Shared {
    pub fn new(settings: &AudioSettings) -> Self {
        let shared = Self::default();
        shared.publish(&AudioState::default());
        shared.publish_volumes(settings);
        shared
    }

    pub fn publish(&self, s: &AudioState) {
        let area = AREAS.iter().position(|a| *a == s.area).unwrap_or(0);
        self.area.store(area as u32, Relaxed);
        self.boss_phase.store(s.boss_phase as u32, Relaxed);
        self.paused.store(s.paused as u32, Relaxed);
        self.threat.set(s.threat.clamp(0.0, 1.0));
        self.stealth.set(s.stealth.clamp(0.0, 1.0));
        self.underwater.set(s.underwater.clamp(0.0, 1.0));
        self.health.set(s.health.clamp(0.0, 1.0));
        self.time_scale.set(s.time_scale.clamp(0.0, 2.0));
        self.wind.set(s.wind.clamp(0.0, 1.0));
        self.waterfall.set(s.waterfall_pos);
        self.core.set(s.core_pos);
        self.listener.set(s.listener_pos);
        self.right
            .set(s.listener_right.try_normalize().unwrap_or(Vec3::X));
    }

    pub fn publish_volumes(&self, settings: &AudioSettings) {
        let volumes = Volumes::from_settings(settings);
        self.master.set(volumes.master);
        self.music.set(volumes.music);
        self.effects.set(volumes.effects);
        self.voice.set(volumes.voice);
        self.interface.set(volumes.interface);
    }

    pub fn state(&self) -> AudioState {
        AudioState {
            area: AREAS[self.area.load(Relaxed) as usize % AREAS.len()],
            threat: self.threat.get(),
            stealth: self.stealth.get(),
            underwater: self.underwater.get(),
            health: self.health.get(),
            boss_phase: self.boss_phase.load(Relaxed) as u8,
            time_scale: self.time_scale.get(),
            wind: self.wind.get(),
            waterfall_pos: self.waterfall.get(),
            core_pos: self.core.get(),
            listener_pos: self.listener.get(),
            listener_right: self.right.get(),
            paused: self.paused.load(Relaxed) != 0,
        }
    }

    pub fn volumes(&self) -> Volumes {
        Volumes {
            master: self.master.get(),
            music: self.music.get(),
            effects: self.effects.get(),
            voice: self.voice.get(),
            interface: self.interface.get(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_survives_the_trip() {
        let state = AudioState {
            area: MusicArea::Escape,
            threat: 0.7,
            stealth: 0.2,
            underwater: 1.0,
            health: 0.4,
            boss_phase: 3,
            time_scale: 0.35,
            wind: 0.9,
            waterfall_pos: Vec3::new(1.0, 2.0, 3.0),
            core_pos: Vec3::new(-4.0, 5.0, 6.5),
            listener_pos: Vec3::new(10.0, -2.0, 0.5),
            listener_right: Vec3::NEG_Z,
            paused: true,
        };
        let shared = Shared::new(&AudioSettings::default());
        shared.publish(&state);
        assert_eq!(shared.state(), state);
    }

    #[test]
    fn broken_input_becomes_harmless() {
        let shared = Shared::new(&AudioSettings::default());
        shared.publish(&AudioState {
            threat: f32::NAN,
            listener_pos: Vec3::splat(f32::INFINITY),
            listener_right: Vec3::ZERO,
            ..AudioState::default()
        });
        let state = shared.state();
        assert_eq!((state.threat, state.listener_pos), (0.0, Vec3::ZERO));
        assert_eq!(state.listener_right, Vec3::X);
    }

    #[test]
    fn default_settings_are_unity_gain() {
        let v = Volumes::from_settings(&AudioSettings::default());
        assert_eq!(
            (v.master, v.music, v.effects, v.voice, v.interface),
            (1.0, 1.0, 1.0, 1.0, 1.0)
        );
        let muted = AudioSettings {
            master: 0.0,
            ..AudioSettings::default()
        };
        assert_eq!(Volumes::from_settings(&muted).master, 0.0);
    }
}
