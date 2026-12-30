//! Drives both halves together, the way the game and the audio device do.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use glam::Vec3;
use slm_audio::{AudioControl, AudioRenderer};
use slm_core::audio::{AudioState, MusicArea, UiSound};
use slm_core::events::{Footfall, GameEvent, Impact, PropSound, Rub, Slider, SurfaceKind, Thing};
use slm_core::settings::AudioSettings;
use slm_core::ui_model::Speaker;
use slm_core::view::{ActorKind, Piece};

const RATE: u32 = 48_000;
/// A request of the size audio devices usually make; deliberately not a multiple of the mixer's.
const REQUEST: usize = 500;

/// Counts heap traffic of the current thread while it plays audio.
struct Watchful;

thread_local! {
    static PLAYING: Cell<bool> = const { Cell::new(false) };
    static TOUCHED: Cell<usize> = const { Cell::new(0) };
}

fn note() {
    if PLAYING.get() {
        TOUCHED.set(TOUCHED.get() + 1);
    }
}

unsafe impl GlobalAlloc for Watchful {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        note();
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static HEAP: Watchful = Watchful;

struct Stage {
    control: AudioControl,
    renderer: AudioRenderer,
    state: AudioState,
    /// Decibels of the last second played, one value per request.
    levels: Vec<f32>,
}

impl Stage {
    fn new(settings: &AudioSettings) -> Self {
        let (control, renderer) = slm_audio::create(RATE, settings);
        let state = AudioState {
            area: MusicArea::Title,
            wind: 0.0,
            ..AudioState::default()
        };
        Self {
            control,
            renderer,
            state,
            levels: Vec::new(),
        }
    }

    /// Plays `secs` and returns their loudness in decibels, holding the promises that must
    /// never be broken: finite, below the ceiling, no heap traffic.
    fn play(&mut self, secs: f32) -> f32 {
        let mut out = [0.0f32; REQUEST * 2];
        self.levels.clear();
        let mut total = 0.0;
        let requests = (secs * RATE as f32 / REQUEST as f32).ceil() as usize;
        for _ in 0..requests {
            self.control
                .update(&self.state, REQUEST as f32 / RATE as f32);
            PLAYING.set(true);
            self.renderer.fill(&mut out);
            PLAYING.set(false);
            assert_eq!(TOUCHED.get(), 0, "the audio thread used the heap");
            assert!(
                out.iter().all(|x| x.abs() <= 0.8401),
                "too loud, or not a number"
            );
            let energy = out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32;
            total += energy;
            self.levels.push(10.0 * energy.max(1e-12).log10());
        }
        10.0 * (total / requests as f32).max(1e-12).log10()
    }

    fn area(&self) -> Option<MusicArea> {
        self.renderer.score_position().map(|(area, _)| area)
    }
}

fn every_event() -> Vec<GameEvent> {
    use GameEvent::*;
    let (pos, dir) = (Vec3::new(1.0, 0.0, -3.0), Vec3::X);
    let mut all = vec![
        SlideStart { pos },
        SlideEnd { pos },
        WallRunStart { pos },
        LedgeGrab { pos },
        Climb { pos },
        GrappleFire { from: pos, to: pos },
        GrappleAttach { pos },
        GrappleRelease { pos },
        WaterEnter { pos, speed: 1.0 },
        WaterEnter { pos, speed: 9.0 },
        WaterExit { pos },
        Submerge,
        Surface,
        SwimStroke { pos },
        GrassRustle {
            pos,
            intensity: 0.5,
        },
        SwordDraw { pos },
        SwordSwing {
            pos,
            dir,
            combo: 0,
            heavy: false,
        },
        SwordSwing {
            pos,
            dir,
            combo: 3,
            heavy: true,
        },
        PistolDraw { pos },
        PistolShot {
            muzzle: pos,
            dir,
            left_hand: true,
        },
        EnemyShot { muzzle: pos, dir },
        EnemyTelegraph {
            pos,
            unblockable: false,
        },
        EnemyTelegraph {
            pos,
            unblockable: true,
        },
        Parry {
            pos,
            dir,
            perfect: false,
            turned: false,
        },
        Parry {
            pos,
            dir,
            perfect: true,
            turned: false,
        },
        Dodge { pos, perfect: true },
        PlayerHurt { pos, amount: 0.3 },
        PlayerDown { pos },
        PlayerRespawn { pos },
        Heal { pos },
        EnemyAlert { pos },
        EnemyStagger { pos },
        ShieldTorn { pos },
        Takedown { pos },
        CombatStart,
        CombatEnd,
        Checkpoint,
        PickupVial { pos },
        PickupRelic { pos },
        Quake {
            strength: 1.0,
            seconds: 1.0,
        },
        Collapse { pos, size: 1.0 },
        Collapse { pos, size: 6.0 },
        EchoFulfilled { pos },
        PrologueComplete,
    ];
    for surface in [
        SurfaceKind::Stone,
        SurfaceKind::Grass,
        SurfaceKind::Dirt,
        SurfaceKind::Water,
        SurfaceKind::Metal,
        SurfaceKind::Crystal,
    ] {
        all.push(Jump { pos, surface });
        all.push(Land {
            pos,
            surface,
            impact: 0.9,
        });
        all.push(SwordHit {
            pos,
            dir,
            surface,
            heavy: true,
        });
        for thing in [
            Thing::Shield,
            Thing::Trooper,
            Thing::Guardian,
            Thing::Warden,
            Thing::Drone,
        ]
        .into_iter()
        .chain(slm_core::view::Piece::all().map(Thing::Piece))
        {
            let hit = slm_core::events::Impact {
                pos,
                thing,
                surface,
                speed: 5.0,
            };
            all.push(GameEvent::Impact { hit, noise: 0.0 });
        }
        all.push(BulletImpact {
            pos,
            normal: dir,
            surface,
        });
    }
    for speaker in [
        Speaker::Silver,
        Speaker::Soren,
        Speaker::Echo,
        Speaker::Trooper,
    ] {
        all.push(Line { key: "", speaker });
    }
    for kind in [
        ActorKind::Guardian,
        ActorKind::Warden,
        ActorKind::Trooper,
        ActorKind::Drone,
    ] {
        all.push(EnemyDeath { pos, kind });
    }
    for sound in [
        PropSound::PodOpen,
        PropSound::AltarRelease,
        PropSound::GateGrind,
        PropSound::GateThud,
        PropSound::StatueAwaken,
        PropSound::BarrierUp,
        PropSound::BarrierDown,
        PropSound::MechanismClick,
        PropSound::CoreHum,
        PropSound::ChargeBeep,
        PropSound::ChargeExplosion,
    ] {
        all.push(Prop { pos, sound });
    }
    all
}

/// The game may start before a single sound exists.
#[test]
fn plays_while_everything_is_still_being_rendered() {
    let mut stage = Stage::new(&AudioSettings::default());
    for area in [MusicArea::Title, MusicArea::Ruins, MusicArea::Escape] {
        stage.state.area = area;
        for event in every_event() {
            stage.control.event(&event);
        }
        stage.control.ui(UiSound::Accept);
        stage.play(1.0);
    }
}

/// Peak level in decibels and the balance of highs against everything, of one step on `surface`.
fn step(stage: &mut Stage, surface: SurfaceKind, force: f32) -> (f32, f32) {
    let (mut level, mut bright) = (-120.0f32, 0.0);
    const TRIES: usize = 24;
    for _ in 0..TRIES {
        stage.play(0.5);
        stage.control.footfall(&Footfall {
            kind: ActorKind::Silver,
            pos: Vec3::new(0.0, 0.0, -3.0),
            surface,
            force,
            roll: 0.0,
        });
        let mut out = vec![0.0f32; RATE as usize / 4 * 2];
        stage.renderer.fill(&mut out);
        let mono: Vec<f32> = out.chunks(2).map(|c| c[0] + c[1]).collect();
        let energy: f32 = mono.iter().map(|x| x * x).sum();
        let slope: f32 = mono.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
        level = level.max(10.0 * (energy / mono.len() as f32).max(1e-12).log10());
        bright += (slope / energy.max(1e-12)).sqrt() * RATE as f32 / std::f32::consts::TAU;
    }
    (level, bright / TRIES as f32)
}

/// A stage without music on which every effect can be heard.
fn quiet_stage() -> Stage {
    let stage = Stage::new(&AudioSettings {
        music: 0.0,
        ..AudioSettings::default()
    });
    let started = std::time::Instant::now();
    while !stage.renderer.effects_ready() {
        assert!(
            started.elapsed().as_secs() < 300,
            "effects are not rendered"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    stage
}

#[test]
fn the_voice_slider_mutes_the_recordings_without_muting_the_blade() {
    let mut stage = quiet_stage();
    stage.state.area = MusicArea::Garden;
    stage.state.waterfall_pos = Vec3::splat(10_000.0);
    stage.state.core_pos = Vec3::splat(10_000.0);
    stage.control.event(&GameEvent::CatchBreath);
    assert!(stage.play(0.6) > -48.0);
    stage.control.set_settings(&AudioSettings {
        voice: 0.0,
        music: 0.0,
        ..AudioSettings::default()
    });
    stage.play(1.0);
    stage.control.event(&GameEvent::MeleeSwing { combo: 2 });
    assert!(stage.play(0.4) < -65.0);
    stage.control.event(&GameEvent::SwordSwing {
        pos: Vec3::NEG_Z,
        dir: Vec3::X,
        combo: 0,
        heavy: false,
    });
    assert!(stage.play(0.4) > -45.0);
}

#[test]
fn falls_tell_how_hard_they_were() {
    let mut stage = quiet_stage();
    let mut loudest = |thing, surface, speed| {
        stage.play(1.5);
        stage.control.impact(&Impact {
            pos: Vec3::new(0.0, 0.0, -4.0),
            thing,
            surface,
            speed,
        });
        stage.play(0.4);
        stage.levels.iter().copied().fold(-120.0f32, f32::max)
    };
    for thing in [Thing::Shield, Thing::Trooper, Thing::Drone, Thing::Warden] {
        for surface in [SurfaceKind::Stone, SurfaceKind::Dirt] {
            let (soft, hard) = (loudest(thing, surface, 2.0), loudest(thing, surface, 9.0));
            assert!(soft > -52.0, "{thing:?} is lost at {soft:.0} dB");
            assert!(
                hard > soft + 5.0,
                "{thing:?} on {surface:?}: {soft:.0} dB, {hard:.0} dB"
            );
        }
    }
    for (piece, surface) in [
        (Piece::Rubble(0), SurfaceKind::Stone),
        (Piece::Casing, SurfaceKind::Dirt),
        (Piece::Casing, SurfaceKind::Grass),
    ] {
        let level = loudest(Thing::Piece(piece), surface, 5.0);
        assert!(level > -52.0, "{piece:?} on {surface:?} is lost at {level:.0} dB");
    }
    // A pause holds what is ringing, and it goes on afterwards.
    let shield = Impact {
        pos: Vec3::new(0.0, 0.0, -4.0),
        thing: Thing::Shield,
        surface: SurfaceKind::Stone,
        speed: 8.0,
    };
    stage.control.impact(&shield);
    stage.play(0.1);
    stage.state.paused = true;
    stage.play(0.6);
    assert!(stage.play(1.0) < -75.0);
    stage.state.paused = false;
    assert!(stage.play(0.3) > -60.0);
}

#[test]
fn steps_tell_the_ground_and_the_effort() {
    let mut stage = quiet_stage();
    let mut heard = Vec::new();
    for surface in [
        SurfaceKind::Stone,
        SurfaceKind::Grass,
        SurfaceKind::Dirt,
        SurfaceKind::Water,
        SurfaceKind::Metal,
        SurfaceKind::Crystal,
    ] {
        let (soft, _) = step(&mut stage, surface, 0.2);
        let (hard, bright) = step(&mut stage, surface, 0.9);
        assert!(soft > -70.0, "{surface:?} cannot be heard: {soft:.0} dB");
        assert!(hard > soft + 3.0, "{surface:?} ignores the effort");
        heard.push(bright);
    }
    let [stone, grass, _, water, metal, crystal] = heard[..] else {
        unreachable!()
    };
    assert!(
        grass > stone * 1.3 && water > stone * 1.3 && crystal > metal * 1.2,
        "{heard:?}"
    );
}

#[test]
#[ignore = "renders the whole score, which takes about a minute"]
fn score_and_effects_follow_the_prologue() {
    let mut stage = Stage::new(&AudioSettings::default());
    stage.control.wait_until_ready();

    // Every sound is audible by itself. The title has no world around it.
    stage.control.set_settings(&AudioSettings {
        music: 0.0,
        ..AudioSettings::default()
    });
    for event in every_event() {
        use GameEvent::*;
        stage.play(0.05);
        stage.control.event(&event);
        let ends_something = matches!(event, SlideEnd { .. } | GrappleRelease { .. });
        let cue = matches!(
            event,
            CombatStart | CombatEnd | Checkpoint | PrologueComplete
        );
        stage.play(0.4);
        let loudest = stage.levels.iter().copied().fold(-120.0, f32::max);
        assert!(
            cue || ends_something || loudest > -52.0,
            "{event:?} is lost at {loudest:.0} dB"
        );
    }
    stage.play(8.0);
    let sounds = [
        UiSound::Move,
        UiSound::Accept,
        UiSound::Back,
        UiSound::Toggle,
        UiSound::Slider,
        UiSound::StartGame,
    ];
    for sound in sounds {
        stage.play(1.6);
        let rest = stage.levels.last().copied().unwrap_or_default();
        assert!(
            rest < -75.0,
            "something keeps ringing before {sound:?}: {rest:.0} dB"
        );
        stage.control.ui(sound);
        stage.play(0.3);
        let loudest = stage.levels.iter().copied().fold(-120.0, f32::max);
        assert!(loudest > -48.0, "{sound:?} is lost at {loudest:.0} dB");
    }

    // From here on, only the score.
    let score_only = AudioSettings {
        effects: 0.0,
        interface: 0.0,
        ..AudioSettings::default()
    };
    stage.control.set_settings(&score_only);
    let bars = [
        (MusicArea::Title, 3.333),
        (MusicArea::Ruins, 3.333),
        (MusicArea::Garden, 2.5),
        (MusicArea::Temple, 3.333),
        (MusicArea::Escape, 1.5),
        (MusicArea::Resolution, 3.0),
    ];
    stage.play(1.0);
    for pair in bars.windows(2) {
        let ((area, bar), (next, _)) = (pair[0], pair[1]);
        stage.play(4.3);
        assert_eq!(stage.area(), Some(area));
        stage.state.area = next;
        let mut left_at = 0.0;
        for _ in 0..500 {
            match stage.renderer.score_position() {
                Some((now, at)) if now == area => left_at = at,
                _ => break,
            }
            stage.play(0.01);
            assert!(
                stage.levels[0] > -60.0,
                "a hole between {area:?} and {next:?}"
            );
        }
        assert_eq!(stage.area(), Some(next));
        // The catastrophe interrupts on a beat, everything else waits for the bar.
        let grid = if next == MusicArea::Escape {
            bar / 4.0
        } else {
            bar
        };
        let off = (left_at / grid - (left_at / grid).round()).abs() * grid;
        assert!(off < 0.03, "{area:?} was left {off:.3} s off the grid");
    }

    // A fight is louder than the calm around it, and the calm returns.
    stage.state.area = MusicArea::Garden;
    stage.play(14.0);
    let calm = stage.play(10.0);
    stage.state.threat = 1.0;
    stage.play(2.0);
    let fight = stage.play(10.0);
    stage.state.threat = 0.0;
    stage.play(14.0);
    let after = stage.play(10.0);
    assert!(fight > calm + 1.5, "calm {calm:.1} dB, fight {fight:.1} dB");
    // The flute rests every other time, which makes the calm itself vary by a few decibels.
    assert!(
        after < fight - 1.5 && after > calm - 5.0,
        "calm {calm:.1} dB, then {after:.1} dB"
    );

    // Lines are read over a quieter score.
    let before = stage.play(3.0);
    stage.control.event(&GameEvent::Line {
        key: "",
        speaker: Speaker::Silver,
    });
    stage.play(0.3);
    let under = stage.play(2.4);
    assert!(
        under < before - 1.5,
        "{before:.1} dB before the line, {under:.1} dB under it"
    );
}

#[test]
fn sliding_lasts_as_long_as_it_does() {
    let mut stage = quiet_stage();
    stage.play(1.0);
    let silence = stage.play(0.5);
    let mut slide = |speed: f32| {
        let rub = Rub {
            key: 7,
            what: Slider::Boots,
            surface: SurfaceKind::Stone,
            pos: Vec3::new(0.0, 0.0, -3.0),
            velocity: Vec3::X * speed,
            slip: 1.0,
        };
        let mut level = 0.0;
        for _ in 0..20 {
            stage.control.rub(&[rub]);
            level = stage.play(0.05);
        }
        level
    };
    let (slow, fast) = (slide(1.5), slide(9.0));
    assert!(fast > slow + 5.0, "{slow:.0} dB, {fast:.0} dB");
    assert!(slow > silence, "{silence:.0} dB, {slow:.0} dB");
    stage.control.rub(&[]);
    stage.play(0.6);
    let after = stage.play(0.5);
    assert!(after < fast - 15.0, "{after:.0} dB after {fast:.0} dB");
}
