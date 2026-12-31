//! Plays the prologue, or a drill of the arena, without a window: the bot drives, frames go to PNG files or to ffmpeg.
//!
//! Used to verify the whole game on machines without a GPU and to record captures.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use anyhow::{Context, Result, bail};
use slm_core::i18n::Localizer;
use slm_core::input::{InputDevice, InputFrame, Pointer};
use slm_core::settings::Settings;
use slm_game::Game;
use slm_game::bot::{Bot, Showcase};
use slm_game::scenario::Scenario;
use slm_render::Renderer;
use slm_ui::{Screen, Ui, UiPaint, UiUpdate};

use crate::{audio, preferences};
use crate::stage::{self, Content, Stage};

#[derive(Clone, Debug)]
pub struct Options {
    pub size: (u32, u32),
    pub fps: u32,
    /// Seconds of the game in one second of the film: 0.5 is slow motion.
    pub speed: f32,
    /// Seconds of the game simulated (not rendered) before capturing.
    pub skip: f32,
    /// Seconds of the game captured.
    pub seconds: f32,
    /// Write one PNG every `every` frames; 0 writes none.
    pub every: u32,
    pub out: PathBuf,
    /// Encode everything to this file with ffmpeg.
    pub video: Option<PathBuf>,
    pub checkpoint: Option<String>,
    /// Stay on the title screen instead of starting the game.
    pub title: bool,
    pub seed: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            size: (1280, 720),
            fps: 30,
            speed: 1.0,
            skip: 0.0,
            seconds: 10.0,
            every: 30,
            out: PathBuf::from("captures"),
            video: None,
            checkpoint: None,
            title: false,
            seed: 1,
        }
    }
}

/// Whoever holds the pad.
enum Driver {
    Echo(f32),
    Gallery(f32),
    Cable(f32),
    Bot(Box<Bot>),
    Road(Box<slm_game::bot::Road>),
    Arrival(Box<slm_game::bot::Arrival>),
    Showcase(Box<Showcase>),
}

impl Driver {
    fn input(&mut self, game: &Game, dt: f32) -> InputFrame {
        match self {
            Self::Echo(elapsed) => {
                use slm_core::input::Buttons;
                let now = *elapsed;
                *elapsed += dt;
                // Summon, channel frost, then roll clear and fire.
                let mut input = InputFrame::default();
                for (at, button) in [
                    (0.3, Buttons::SPECIAL_A),
                    (1.52, Buttons::SPECIAL_B),
                    (3.19, Buttons::DODGE),
                    (4.1, Buttons::PISTOLS),
                ] {
                    if now <= at && *elapsed > at {
                        input.held |= button;
                    }
                }
                if (3.1..3.75).contains(&now) {
                    input.move_axis = glam::Vec2::X;
                }
                if (4.8..6.4).contains(&now) {
                    input.held |= Buttons::FIRE | Buttons::AIM;
                }
                input
            }
            Self::Gallery(elapsed) => {
                use slm_core::input::Buttons;
                let t = *elapsed;
                *elapsed += dt;
                let mut input = InputFrame::default();
                if t < 0. {
                    return input;
                }
                let view = game.sim().camera.direction();
                let pan = ((t - 0.76) / 1.82).clamp(0., 1.) * std::f32::consts::PI;
                let yaw = pan.sin().powi(2) * 1.33;
                let pitch = if t < 0.39 { 0. }
                    else if t < 0.72 { ((t - 0.39) * 3.6).min(0.58) }
                    else { (0.58 - 1.7 * (t - 0.72)).max(-0.14) };
                input.look = glam::Vec2::new(view.yaw - yaw, pitch - view.pitch);
                input.move_axis = glam::Vec2::new(yaw.sin(), yaw.cos());
                input.held = if t < 0.4 {
                    Buttons::SPRINT
                } else if t < 0.58 {
                    Buttons::JUMP
                } else if t < 1.7 {
                    Buttons::GRAPPLE
                } else {
                    Buttons::empty()
                };
                input
            }
            Self::Cable(delay) => {
                let mut input = InputFrame::default();
                if *delay > 0. && *delay <= dt {
                    input.pressed = slm_core::input::Buttons::INTERACT;
                }
                // Pan across the valley and the hair silhouette like a right
                // stick. The live camera remains entirely player controlled.
                if let Some(t) = game.sim().sanctuary.riding {
                    let sweep = |s: f32| {
                        let u = ((s - 0.62) / 3.25).clamp(0., 1.);
                        (u * std::f32::consts::PI).sin().powi(2)
                    };
                    input.look.x = 1.68 * (sweep(t + dt) - sweep(t));
                }
                *delay -= dt;
                input
            }
            Self::Arrival(arrival) => arrival.input(game,dt),
            Self::Road(road) => road.input(game, dt),
            Self::Bot(bot) => bot.input(game, dt),
            Self::Showcase(showcase) => showcase.input(game, dt),
        }
    }

    /// Only a drill ends by itself; the prologue says so on its own.
    fn done(&self) -> bool {
        matches!(self, Self::Showcase(showcase) if showcase.done())
    }
}

pub fn run(mut settings: Settings, scenario: Scenario, options: &Options) -> Result<()> {
    if scenario.is_arena() && (options.title || options.checkpoint.is_some()) {
        bail!("the arena has no title screen and no checkpoints");
    }
    std::fs::create_dir_all(&options.out)?;
    let mut renderer = Renderer::headless(options.size, &settings.graphics)?;
    log::info!("rendering on {}", renderer.adapter_name());
    let mut ui = Ui::new(
        renderer.device(),
        renderer.queue(),
        renderer.output_format(),
        Localizer::load(settings.language)?,
    )?;
    let content = Content::load()?;
    let mut stage = Stage::new(content, &mut renderer)?;
    let mut game = Game::with_scenario(settings.gameplay, settings.controls, scenario);
    let mut driver = match scenario {
        Scenario::Prologue => Driver::Bot(Box::new(Bot::new(options.seed))),
        Scenario::Arena(drill) => Driver::Showcase(Box::new(Showcase::new(drill, options.seed))),
    };
    let mut sound = options.video.is_some().then(|| {
        let (mut control, playback) = slm_audio::create(audio::SAMPLE_RATE, &settings.audio);
        // Offline frames can outrun the loader and lose the opening sounds.
        control.wait_until_ready();
        (control, playback)
    });
    let mut samples = Vec::new();

    ui.show(if options.title { Screen::Title } else { Screen::Playing });
    if !options.title {
        game.begin();
    }
    if options.checkpoint.as_deref() == Some("RainEcho") {
        use slm_core::{input::Buttons, talents::Talent};
        use slm_level::canopy::{FERRY, REST};
        let mut progress = slm_game::journey::Progress::default();
        progress.talents.dawn = true;
        progress.talents.learn(Talent::Echo);
        progress.talents.learn(Talent::Frost);
        game.continue_from(slm_level::CheckpointId::Aurelia, progress, 2);
        game.debug_place(FERRY + glam::Vec3::Z, 0.);
        game.update(&InputFrame::default(), 0.08);
        game.update(&InputFrame { pressed: Buttons::INTERACT, ..Default::default() }, 0.05);
        game.debug_place(REST[1] + glam::Vec3::Z * 1.6, 0.);
        driver = Driver::Echo(0.);
    } else if options.checkpoint.as_deref() == Some("RainWall") {
        game.debug_gallery();
        driver = Driver::Gallery(-0.5);
    } else if options.checkpoint.as_deref() == Some("RainCable") {
        game.debug_cable();
        driver = Driver::Cable(0.8);
    } else if let Some(name) = &options.checkpoint {
        let Some(checkpoint) = preferences::checkpoint(name) else {
            let known: Vec<_> = slm_level::layout().checkpoints.iter().map(|c| format!("{:?}", c.id)).collect();
            bail!("unknown checkpoint {name}; known: {}", known.join(", "));
        };
        game.debug_teleport(checkpoint);
        if matches!(checkpoint, slm_level::CheckpointId::Mill | slm_level::CheckpointId::Aurelia) {
            driver=Driver::Arrival(Box::new(slm_game::bot::Arrival::new(options.seed)));
        } else if checkpoint.on_road() {
            driver = Driver::Road(Box::new(slm_game::bot::Road::new(options.seed, checkpoint == slm_level::CheckpointId::Quarry)));
        }
    }

    let started_after_prologue = game.finished();
    let frame = 1.0 / options.fps as f32;
    let dt = frame * options.speed;
    let aspect = options.size.0 as f32 / options.size.1 as f32;
    let skip = (options.skip / dt).round() as u32;
    let frames = (options.seconds / dt).round() as u32;
    // Temporal effects need a few frames of history before the first capture.
    let warm_up = 8.min(skip);
    let mut encoder = options.video.as_ref().map(|path| encoder(options, path)).transpose()?;

    // The bot decides as often as at full speed, so that slow motion shows the same fight.
    let slices = (1.0 / options.speed).round().max(1.0) as u32;
    let mut input = InputFrame::default();
    for i in 0..skip + frames {
        if i % slices == 0 && !options.title {
            input = driver.input(&game, dt * slices as f32);
            input.look /= slices as f32;
        }
        game.update(&input, dt);
        let time = i as f32 * dt;
        let view = game.view();
        stage.update(&game, time, dt, settings.graphics.hair_physics);
        if let Some((control, playback)) = &mut sound {
            for event in &view.events {
                control.event(event);
            }
            for step in stage.footfalls() {
                control.footfall(step);
            }
            for hit in stage.crashes() {
                control.impact(hit);
            }
            control.rub(stage.rubs());
            control.update(&view.audio, frame);
            let mut block = vec![0.0; (audio::SAMPLE_RATE / options.fps * 2) as usize];
            playback.fill(&mut block);
            if i >= skip {
                samples.extend_from_slice(&block);
            }
        }
        let scene = stage.frame();
        ui.update(UiUpdate {
            input: &InputFrame::default(),
            pointer: Pointer::default(),
            any_key: false,
            device: InputDevice::KeyboardMouse,
            settings: &mut settings,
            hud: &game.view().hud,
            view_proj: stage::view_projection(&scene.camera, aspect),
            size: options.size,
            dt,
        });
        if i + warm_up < skip {
            continue;
        }
        renderer.render(scene, &mut |pass| {
            ui.paint(UiPaint {
                device: pass.device,
                queue: pass.queue,
                encoder: pass.encoder,
                target: pass.target,
                backdrop: pass.backdrop,
                size: pass.size,
            });
        })?;
        if i < skip {
            continue;
        }
        let index = i - skip;
        let keep = options.every > 0 && index.is_multiple_of(options.every);
        if keep || encoder.is_some() {
            let image = renderer.capture()?;
            if keep {
                let path = options.out.join(format!("frame_{index:05}.png"));
                image.save(&path).with_context(|| format!("writing {}", path.display()))?;
                let silver = &game.view().actors[0];
                let stats = renderer.stats();
                println!(
                    "{} t={time:.2}s pos={:.1} motion={:?} draws={} tris={} cpu={:.1}ms",
                    path.display(),
                    silver.position,
                    silver.body.motion,
                    stats.draw_calls,
                    stats.triangles,
                    stats.cpu_ms
                );
            }
            if let Some(child) = &mut encoder {
                child.stdin.as_mut().context("ffmpeg closed its input")?.write_all(image.as_raw())?;
            }
        }
        // Capture the handoff as well as the flight. Once control returns the
        // bot has finished its route and the chapter card is still fading in.
        if !started_after_prologue && game.finished() && game.view().hud.card.is_none() {
            println!("prologue finished at t={time:.1}s");
            break;
        }
        if driver.done() {
            println!("drill finished at t={time:.1}s");
            break;
        }
    }

    if let (Some(child), Some(path)) = (encoder, &options.video) {
        finish_video(child, path, &samples)?;
        println!("{}", path.display());
    }
    Ok(())
}

fn encoder(options: &Options, path: &std::path::Path) -> Result<Child> {
    Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
        .args(["-s", &format!("{}x{}", options.size.0, options.size.1)])
        .args(["-r", &options.fps.to_string(), "-i", "-"])
        .args(["-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p"])
        .arg(path.with_extension("silent.mp4"))
        .stdin(Stdio::piped())
        .spawn()
        .context("starting ffmpeg")
}

/// Closes the video stream and muxes the soundtrack.
fn finish_video(mut child: Child, path: &std::path::Path, samples: &[f32]) -> Result<()> {
    drop(child.stdin.take());
    if !child.wait()?.success() {
        bail!("ffmpeg failed while encoding");
    }
    let silent = path.with_extension("silent.mp4");
    let wav = path.with_extension("wav");
    audio::write_wav(&wav, samples)?;
    let status = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(&silent)
        .arg("-i")
        .arg(&wav)
        .args(["-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-shortest", "-movflags", "+faststart"])
        .arg(path)
        .status()?;
    if !status.success() {
        bail!("ffmpeg failed while muxing");
    }
    std::fs::remove_file(silent)?;
    std::fs::remove_file(wav)?;
    Ok(())
}
