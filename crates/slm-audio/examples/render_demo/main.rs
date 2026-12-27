//! Plays the audio of the game without the game: renders WAV files, spectrograms and
//! measurements for every area, a tour through the prologue and all effects.
//!
//! ```text
//! cargo run -p slm-audio --example render_demo -- <folder> [areas] [tour] [effects] [steps] [impacts] [rubs]
//! ```

mod report;

use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;
use glam::Vec3;
use report::Take;
use slm_audio::sfx::Sfx;
use slm_audio::{AudioControl, AudioRenderer};
use slm_core::audio::{AudioState, MusicArea, UiSound};
use slm_core::events::{Footfall, GameEvent, Impact, PropSound, Rub, Slider, SurfaceKind, Thing};
use slm_core::settings::AudioSettings;
use slm_core::ui_model::Speaker;
use slm_core::view::{ActorKind, Piece};

const RATE: u32 = 48_000;
const FPS: usize = 60;
const FRAME: usize = RATE as usize / FPS;

/// Runs both halves in lockstep, one game frame at a time.
struct Stage {
    control: AudioControl,
    renderer: AudioRenderer,
    state: AudioState,
    buffer: Vec<f32>,
    busy: f32,
}

impl Stage {
    fn new() -> Self {
        let started = Instant::now();
        let (mut control, renderer) = slm_audio::create(RATE, &AudioSettings::default());
        control.wait_until_ready();
        println!("ready after {:.1} s", started.elapsed().as_secs_f32());
        let state = AudioState {
            waterfall_pos: Vec3::new(40.0, -5.0, -60.0),
            core_pos: Vec3::new(0.0, 3.0, -300.0),
            ..AudioState::default()
        };
        Self {
            control,
            renderer,
            state,
            buffer: Vec::new(),
            busy: 0.0,
        }
    }

    /// Plays `secs`, calling `each` before every game frame with the time since the start.
    fn run(&mut self, secs: f32, mut each: impl FnMut(&mut Self, f32)) {
        let frames = (secs * FPS as f32) as usize;
        for i in 0..frames {
            each(self, i as f32 / FPS as f32);
            self.control.update(&self.state, 1.0 / FPS as f32);
            let start = self.buffer.len();
            self.buffer.resize(start + FRAME * 2, 0.0);
            let clock = Instant::now();
            self.renderer.fill(&mut self.buffer[start..]);
            self.busy += clock.elapsed().as_secs_f32();
        }
    }

    fn take(&mut self) -> Take {
        let samples = std::mem::take(&mut self.buffer);
        let take = Take {
            rate: RATE,
            left: samples.iter().step_by(2).copied().collect(),
            right: samples.iter().skip(1).step_by(2).copied().collect(),
        };
        println!(
            "    cpu {:.2} % of real time",
            100.0 * self.busy / take.secs().max(0.01)
        );
        self.busy = 0.0;
        take
    }

    /// Lets the previous scene fade so that takes do not overlap.
    fn rest(&mut self, area: MusicArea) {
        let base = AudioState {
            area,
            wind: 0.0,
            ..AudioState::default()
        };
        self.state = AudioState {
            waterfall_pos: self.state.waterfall_pos,
            core_pos: self.state.core_pos,
            ..base
        };
        self.run(24.0, |_, _| {});
        self.buffer.clear();
        self.busy = 0.0;
    }
}

/// Crossing `at` during the frame that starts at `t`.
fn now(t: f32, at: f32) -> bool {
    (at..at + 1.0 / FPS as f32 - 1e-4).contains(&t)
}

fn show(take: &Take, folder: &std::path::Path, name: &str, slice: f32) -> Result<()> {
    println!("{}", take.summary(name));
    println!("{}", take.contour(slice));
    for (at, ratio) in take.clicks().into_iter().take(12) {
        println!("    possible click at {at:.3} s ({ratio:.0}x)");
    }
    take.save(folder, name)
}

/// Every area calm, tense and in full fight, music only.
fn areas(stage: &mut Stage, folder: &std::path::Path) -> Result<()> {
    let scenes = [
        (MusicArea::Title, "area_title", 40.0),
        (MusicArea::Ruins, "area_ruins", 90.0),
        (MusicArea::Garden, "area_garden", 90.0),
        (MusicArea::Temple, "area_temple", 120.0),
        (MusicArea::Escape, "area_escape", 60.0),
        (MusicArea::Resolution, "area_resolution", 60.0),
    ];
    for (area, name, secs) in scenes {
        stage.rest(if area == MusicArea::Title {
            MusicArea::Ruins
        } else {
            MusicArea::Title
        });
        stage.state.area = area;
        stage.run(secs, |s, t| match area {
            MusicArea::Ruins | MusicArea::Garden => {
                s.state.stealth = if (20.0..34.0).contains(&t) { 1.0 } else { 0.0 };
                s.state.threat = match t {
                    t if t < 36.0 => 0.0,
                    t if t < 50.0 => 0.35,
                    t if t < 76.0 => 1.0,
                    _ => 0.0,
                };
            }
            MusicArea::Temple => {
                s.state.boss_phase = match t {
                    t if t < 24.0 => 0,
                    t if t < 50.0 => 1,
                    t if t < 76.0 => 2,
                    t if t < 104.0 => 3,
                    _ => 0,
                };
            }
            _ => {}
        });
        show(&stage.take(), folder, name, 4.0)?;
    }
    Ok(())
}

/// The prologue in two and a half minutes, with its sounds.
fn tour(stage: &mut Stage, folder: &std::path::Path) -> Result<()> {
    let full = AudioSettings::default();
    for (name, settings) in [
        ("tour", full),
        (
            "tour_score",
            AudioSettings {
                effects: 0.0,
                interface: 0.0,
                ..full
            },
        ),
        ("tour_effects", AudioSettings { music: 0.0, ..full }),
    ] {
        stage.control.set_settings(&settings);
        play_prologue(stage);
        show(&stage.take(), folder, name, 4.0)?;
    }
    stage.control.set_settings(&full);
    Ok(())
}

fn play_prologue(stage: &mut Stage) {
    stage.rest(MusicArea::Title);
    let ahead = |z: f32| Vec3::new(0.0, 0.0, -z);
    stage.run(150.0, |s, t| {
        s.state.area = match t {
            t if t < 10.0 => MusicArea::Title,
            t if t < 34.0 => MusicArea::Ruins,
            t if t < 78.0 => MusicArea::Garden,
            t if t < 112.0 => MusicArea::Temple,
            t if t < 134.0 => MusicArea::Escape,
            _ => MusicArea::Resolution,
        };
        s.state.wind = if (34.0..78.0).contains(&t) || t > 112.0 {
            0.6
        } else {
            0.08
        };
        s.state.underwater = if (40.0..46.0).contains(&t) { 1.0 } else { 0.0 };
        s.state.stealth = if (48.0..56.0).contains(&t) { 1.0 } else { 0.0 };
        s.state.threat = if (56.0..74.0).contains(&t) { 1.0 } else { 0.0 };
        s.state.health = if (66.0..73.0).contains(&t) { 0.2 } else { 1.0 };
        s.state.boss_phase = match t {
            t if (82.0..90.0).contains(&t) => 1,
            t if (90.0..98.0).contains(&t) => 2,
            t if (98.0..106.0).contains(&t) => 3,
            _ => 0,
        };
        s.state.time_scale = if (62.0..63.4).contains(&t) { 0.3 } else { 1.0 };

        let on_foot = (12.0..40.0).contains(&t) || (47.0..56.0).contains(&t) || t > 113.0;
        if on_foot && (t * FPS as f32).round() as i32 % 21 == 0 {
            let surface = if (34.0..56.0).contains(&t) {
                SurfaceKind::Grass
            } else {
                SurfaceKind::Stone
            };
            s.control.footfall(&Footfall {
                kind: ActorKind::Silver,
                pos: ahead(4.0),
                surface,
                force: 0.7,
                roll: 0.0,
            });
        }
        for (at, event) in script(ahead(4.0)) {
            if now(t, at) {
                s.control.event(&event);
            }
        }
        if now(t, 9.0) {
            s.control.ui(UiSound::StartGame);
        }
    });
}

fn script(pos: Vec3) -> Vec<(f32, GameEvent)> {
    use GameEvent::*;
    let dir = Vec3::NEG_Z;
    let prop = |sound| Prop { pos, sound };
    let swing = |combo, heavy| SwordSwing {
        pos,
        dir,
        combo,
        heavy,
    };
    let hit = |surface, heavy| SwordHit {
        pos,
        dir,
        surface,
        heavy,
    };
    let mut list = vec![
        (
            10.6,
            Quake {
                strength: 0.6,
                seconds: 2.0,
            },
        ),
        (11.4, prop(PropSound::PodOpen)),
        (
            17.0,
            Line {
                key: "",
                speaker: Speaker::Silver,
            },
        ),
        (
            20.0,
            Jump {
                pos,
                surface: SurfaceKind::Stone,
            },
        ),
        (
            20.6,
            Land {
                pos,
                surface: SurfaceKind::Stone,
                impact: 0.3,
            },
        ),
        (22.0, SlideStart { pos }),
        (22.8, SlideEnd { pos }),
        (24.0, WallRunStart { pos }),
        (
            26.0,
            GrappleFire {
                from: pos,
                to: pos + Vec3::Y * 10.0,
            },
        ),
        (
            26.2,
            GrappleAttach {
                pos: pos + Vec3::Y * 8.0,
            },
        ),
        (27.6, GrappleRelease { pos }),
        (
            28.4,
            Land {
                pos,
                surface: SurfaceKind::Stone,
                impact: 0.9,
            },
        ),
        (29.6, EchoFulfilled { pos }),
        (31.0, prop(PropSound::AltarRelease)),
        (31.8, SwordDraw { pos }),
        (39.9, WaterEnter { pos, speed: 7.0 }),
        (40.0, Submerge),
        (42.0, SwimStroke { pos }),
        (43.2, SwimStroke { pos }),
        (44.4, PickupRelic { pos }),
        (46.0, Surface),
        (46.8, WaterExit { pos }),
        (
            50.0,
            GrassRustle {
                pos,
                intensity: 0.7,
            },
        ),
        (52.5, Takedown { pos }),
        (
            55.6,
            EnemyAlert {
                pos: Vec3::new(8.0, 0.0, -10.0),
            },
        ),
        (56.0, CombatStart),
        (
            61.8,
            EnemyTelegraph {
                pos,
                unblockable: false,
            },
        ),
        (62.0, Dodge { pos, perfect: true }),
        (
            64.6,
            EnemyTelegraph {
                pos,
                unblockable: false,
            },
        ),
        (
            65.0,
            Parry {
                pos,
                dir,
                perfect: true,
                turned: false,
            },
        ),
        (66.0, PlayerHurt { pos, amount: 0.4 }),
        (73.0, Heal { pos }),
        (
            74.0,
            EnemyDeath {
                pos,
                kind: ActorKind::Trooper,
            },
        ),
        (74.6, CombatEnd),
        (76.0, Checkpoint),
        (79.0, prop(PropSound::GateGrind)),
        (82.0, prop(PropSound::StatueAwaken)),
        (97.6, ShieldTorn { pos }),
        (
            105.8,
            EnemyDeath {
                pos,
                kind: ActorKind::Warden,
            },
        ),
        (
            109.0,
            Line {
                key: "",
                speaker: Speaker::Soren,
            },
        ),
        (110.6, prop(PropSound::ChargeBeep)),
        (111.0, prop(PropSound::ChargeBeep)),
        (111.4, prop(PropSound::ChargeBeep)),
        (112.0, prop(PropSound::ChargeExplosion)),
        (
            112.2,
            Quake {
                strength: 1.0,
                seconds: 18.0,
            },
        ),
        (134.5, PrologueComplete),
    ];
    for i in 0..6 {
        let t = 57.0 + i as f32 * 0.42;
        list.push((t, swing(i % 4, false)));
        list.push((t + 0.12, hit(SurfaceKind::Dirt, i % 4 == 3)));
        list.push((
            67.0 + i as f32 * 0.22,
            PistolShot {
                muzzle: pos,
                dir,
                left_hand: i % 2 == 0,
            },
        ));
        list.push((
            67.1 + i as f32 * 0.31,
            EnemyShot {
                muzzle: Vec3::new(9.0, 1.0, -14.0),
                dir,
            },
        ));
        list.push((
            67.3 + i as f32 * 0.22,
            BulletImpact {
                pos,
                normal: dir,
                surface: SurfaceKind::Stone,
            },
        ));
        list.push((
            115.0 + i as f32 * 2.6,
            Collapse {
                pos: Vec3::new(3.0, 0.0, 6.0),
                size: 1.0 + i as f32,
            },
        ));
        for beat in 0..3 {
            let t = 84.0 + beat as f32 * 7.0 + i as f32 * 0.5;
            list.push((t, swing(i % 4, false)));
            list.push((t + 0.12, hit(SurfaceKind::Stone, i % 4 == 3)));
        }
    }
    for (i, t) in [95.0, 96.2, 97.2].into_iter().enumerate() {
        list.push((
            t - 0.4,
            EnemyTelegraph {
                pos,
                unblockable: i == 9,
            },
        ));
        list.push((
            t,
            Parry {
                pos,
                dir,
                perfect: true,
                turned: false,
            },
        ));
    }
    list
}

/// Every effect once, a second and a half apart, with silence as the only company.
fn effects(stage: &mut Stage, folder: &std::path::Path) -> Result<()> {
    let bank = slm_audio::sfx::SfxBank::new(RATE, RATE);
    bank.prepare_all(&|| false);
    let (mut left, mut at) = (Vec::new(), Vec::new());
    for &sfx in Sfx::ALL {
        at.push((left.len() as f32 / RATE as f32, sfx));
        for variant in 0..sfx.spec().variants.min(3) {
            let clip = bank.clip(sfx, variant).expect("every effect is rendered");
            left.extend(clip.data().iter().map(|x| *x as f32 * clip.scale));
            left.extend(std::iter::repeat_n(0.0, RATE as usize / 5));
        }
        left.extend(std::iter::repeat_n(0.0, RATE as usize / 3));
    }
    let take = Take {
        rate: RATE,
        right: left.clone(),
        left,
    };
    for pair in at.windows(2) {
        let ((from, sfx), (to, _)) = (pair[0], pair[1]);
        println!("  {from:7.2} s  {:6.1} LUFS  {sfx:?}", take.lufs(from, to));
    }
    stage.buffer.clear();
    show(&take, folder, "effects", 5.0)
}

/// Walking, running and sprinting over every kind of ground.
fn steps(stage: &mut Stage, folder: &std::path::Path) -> Result<()> {
    const PACES: [(f32, f32, f32); 3] = [(2.0, 0.39, 0.08), (5.4, 0.71, 0.0), (8.4, 1.0, 0.0)];
    let grounds = [
        SurfaceKind::Stone,
        SurfaceKind::Grass,
        SurfaceKind::Dirt,
        SurfaceKind::Water,
        SurfaceKind::Metal,
        SurfaceKind::Crystal,
    ];
    stage.state = AudioState {
        wind: 0.0,
        ..AudioState::default()
    };
    stage.control.set_settings(&AudioSettings {
        music: 0.0,
        ..AudioSettings::default()
    });
    let mut next = 0.5;
    stage.run(grounds.len() as f32 * 7.5, |s, t| {
        let ground = grounds[((t / 7.5) as usize).min(grounds.len() - 1)];
        let (speed, force, roll) = PACES[((t % 7.5) / 2.5) as usize];
        if t >= next {
            next = t + (0.30 + 0.29 * speed) / speed;
            s.control.footfall(&Footfall {
                kind: ActorKind::Silver,
                pos: Vec3::new(0.0, 0.0, -3.5),
                surface: ground,
                force,
                roll,
            });
        }
    });
    let take = stage.take();
    show(&take, folder, "steps", 2.5)
}

/// Things of every kind falling on every ground, and blades and bullets on every material.
fn impacts(stage: &mut Stage, folder: &std::path::Path) -> Result<()> {
    use SurfaceKind::*;
    let pos = Vec3::new(0.5, 0.0, -4.0);
    let fall = |thing, surface, speed| GameEvent::Impact {
        hit: Impact {
            pos,
            thing,
            surface,
            speed,
        },
        noise: 0.0,
    };
    let mut list: Vec<(String, GameEvent)> = Vec::new();
    for surface in [Stone, Metal, Crystal, Dirt] {
        for heavy in [false, true] {
            let hit = GameEvent::SwordHit {
                pos,
                dir: Vec3::X,
                surface,
                heavy,
            };
            list.push((format!("blade on {surface:?}, heavy {heavy}"), hit));
        }
        let hit = GameEvent::BulletImpact {
            pos,
            normal: Vec3::Y,
            surface,
        };
        list.push((format!("bullet on {surface:?}"), hit));
    }
    for thing in [
        Thing::Shield,
        Thing::Trooper,
        Thing::Guardian,
        Thing::Warden,
        Thing::Drone,
    ] {
        for (surface, speed) in [(Stone, 2.0), (Stone, 7.0), (Dirt, 7.0)] {
            let name = format!("{thing:?} on {surface:?} at {speed} m/s");
            list.push((name, fall(thing, surface, speed)));
        }
    }
    list.push(("crate breaks".into(), GameEvent::CrateBreak { pos }));
    for piece in Piece::all() {
        for (surface, speed) in [(Stone, 1.0), (Stone, 4.0), (Dirt, 4.0)] {
            let name = format!("{piece:?} on {surface:?} at {speed} m/s");
            list.push((name, fall(Thing::Piece(piece), surface, speed)));
        }
    }
    stage.rest(MusicArea::Title);
    let settings = AudioSettings {
        music: 0.0,
        ..AudioSettings::default()
    };
    stage.control.set_settings(&settings);
    stage.state.area = MusicArea::Ruins;
    stage.run(3.0, |_, _| {});
    stage.buffer.clear();
    const EACH: f32 = 2.0;
    const TIMES: usize = 3;
    for (i, (name, _)) in list.iter().enumerate() {
        println!("{:6.1} s  {name}", i as f32 * EACH * TIMES as f32);
    }
    stage.run(list.len() as f32 * EACH * TIMES as f32, |s, t| {
        let frame = (t * FPS as f32).round() as usize;
        let each = (EACH * FPS as f32) as usize;
        if frame.is_multiple_of(each) {
            s.control.event(&list[frame / each / TIMES].1);
        }
    });
    let take = stage.take();
    show(&take, folder, "impacts", EACH * TIMES as f32)
}

/// Everything that slides, slowing down from its usual speed until it stops.
fn rubs(stage: &mut Stage, folder: &std::path::Path) -> Result<()> {
    use SurfaceKind::*;
    let mut list = Vec::new();
    for (what, speed, slip) in [
        (Slider::Boots, 9.0, 1.0),
        (Slider::Hand, 8.5, 1.0),
        (Slider::Blade, 14.0, 1.0),
        (Slider::Shield, 4.0, 1.0),
        (Slider::Piece(Piece::Panel), 3.0, 1.0),
        (Slider::Piece(Piece::Beam), 3.0, 1.0),
        (Slider::Piece(Piece::Rubble(2)), 3.0, 0.2),
        (Slider::Piece(Piece::Casing), 2.0, 0.2),
    ] {
        for surface in [Stone, Metal, Grass, Dirt, Water] {
            list.push((what, speed, slip, surface));
        }
    }
    stage.rest(MusicArea::Title);
    stage.control.set_settings(&AudioSettings {
        music: 0.0,
        ..AudioSettings::default()
    });
    stage.state.area = MusicArea::Ruins;
    stage.run(3.0, |_, _| {});
    stage.buffer.clear();
    const EACH: f32 = 2.0;
    for (i, (what, _, _, surface)) in list.iter().enumerate() {
        println!("{:6.1} s  {what:?} on {surface:?}", i as f32 * EACH);
    }
    stage.run(list.len() as f32 * EACH, |s, t| {
        let i = ((t + 1e-3) / EACH) as usize;
        let (what, speed, slip, surface) = list[i];
        let left = 1.0 - (t - i as f32 * EACH) / 1.4;
        let rub = Rub {
            key: i as u64 + 1,
            what,
            surface,
            pos: Vec3::new(0.5, 0.0, -4.0),
            velocity: Vec3::X * speed * left,
            slip,
        };
        s.control.rub(if left > 0.0 {
            std::slice::from_ref(&rub)
        } else {
            &[]
        });
    });
    let take = stage.take();
    show(&take, folder, "rubs", EACH * 5.0)
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().unwrap_or_else(|| "audio-demo".into()));
    let sections: Vec<String> = args.collect();
    let wants = |name: &str| sections.is_empty() || sections.iter().any(|s| s == name);
    std::fs::create_dir_all(&folder)?;

    let mut stage = Stage::new();
    if wants("areas") {
        areas(&mut stage, &folder)?;
    }
    if wants("tour") {
        tour(&mut stage, &folder)?;
    }
    if wants("effects") {
        effects(&mut stage, &folder)?;
    }
    if wants("impacts") {
        impacts(&mut stage, &folder)?;
    }
    if wants("rubs") {
        rubs(&mut stage, &folder)?;
    }
    if wants("steps") {
        steps(&mut stage, &folder)?;
    }
    Ok(())
}
