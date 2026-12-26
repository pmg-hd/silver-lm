//! Interactive front end: SDL3 window, main loop and screen flow.

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use sdl3::event::{Event, WindowEvent};
use sdl3::GamepadSubsystem;
use sdl3::joystick::JoystickId;
use sdl3::video::Window;
use slm_audio::{AudioControl, AudioRenderer};
use slm_core::i18n::Localizer;
use slm_core::input::{Buttons, InputFrame};
use slm_core::scene::SceneFrame;
use slm_core::settings::Settings;
use slm_core::ui_model::HudModel;
use slm_game::Game;
use slm_render::Renderer;
use slm_ui::{Screen, Ui, UiCommand, UiPaint, UiUpdate};

use crate::input::InputMapper;
use crate::stage::{self, Content, Stage};
use crate::{audio, preferences};

/// Longest step the simulation accepts after a stall.
const MAX_FRAME: f32 = 0.1;

struct Loaded {
    content: Content,
    audio: (AudioControl, AudioRenderer),
}

/// Everything available once loading has finished.
struct Session {
    stage: Stage,
    game: Game,
    audio: AudioControl,
}

pub fn run(mut settings: Settings) -> Result<()> {
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let pads = sdl.gamepad()?;
    // The title is the product name, identical in every language.
    let mut window = video
        .window("Silver and the Last Meridian", 1600, 900)
        .position_centered()
        .resizable()
        .high_pixel_density()
        .build()
        .context("creating the window")?;
    window.set_minimum_size(960, 540)?;
    if let Err(e) = set_icon(&mut window) {
        log::warn!("window icon: {e:#}");
    }
    window.set_fullscreen(settings.graphics.fullscreen)?;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let handles = window.as_window_handles().map_err(|e| anyhow::anyhow!("window handle: {e}"))?;
    // SAFETY: `renderer` (which owns the surface) is dropped before `window`: it is declared later.
    let surface = unsafe {
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(handles.display_handle()?.as_raw()),
            raw_window_handle: handles.window_handle()?.as_raw(),
        })?
    };
    drop(handles);
    let mut renderer = Renderer::windowed(&instance, surface, window.size_in_pixels(), &settings.graphics)?;
    log::info!("rendering on {}", renderer.adapter_name());
    let text = Localizer::load(settings.language)?;
    let mut ui = Ui::new(renderer.device(), renderer.queue(), renderer.output_format(), text)?;
    ui.show(Screen::Loading);

    let loading = load_in_background(settings);
    let mut session: Option<Session> = None;
    let mut _playback = None;
    let mut input = InputMapper::new();
    let mut events = sdl.event_pump()?;
    let started = Instant::now();
    let mut last = started;
    let mut fullscreen = settings.graphics.fullscreen;
    let idle_hud = HudModel::default();

    loop {
        for event in events.poll_iter() {
            input.handle(&event);
            match event {
                Event::Quit { .. } => return Ok(()),
                Event::GamepadAdded { which, .. } => connect(&pads, which, &mut input),
                Event::Window { win_event: WindowEvent::PixelSizeChanged(w, h), .. } => {
                    renderer.resize((w.max(1) as u32, h.max(1) as u32));
                }
                Event::Window { win_event: WindowEvent::FocusLost, .. } => {
                    input.release_all();
                    if ui.screen() == Screen::Playing {
                        ui.show(Screen::Pause);
                    }
                }
                _ => {}
            }
        }
        input.pixel_density = window.size_in_pixels().0 as f32 / window.size().0.max(1) as f32;

        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(MAX_FRAME);
        last = now;
        let time = (now - started).as_secs_f32();

        if session.is_none() {
            match loading.try_recv() {
                Ok(loaded) => {
                    let Loaded { content, audio: (control, playback) } = loaded?;
                    let stage = Stage::new(content, &mut renderer)?;
                    match audio::play(&sdl, playback) {
                        Ok(stream) => _playback = Some(stream),
                        // The game is fully playable without a sound card.
                        Err(e) => log::warn!("running without sound: {e:#}"),
                    }
                    session = Some(Session { stage, game: Game::new(settings.gameplay, settings.controls), audio: control });
                    ui.show(Screen::Title);
                    // Uploading took a while: do not let the title animation jump.
                    last = Instant::now();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    // Perceived progress: approaches 1 without claiming a precision we do not have.
                    ui.set_loading(1.0 - (-time / 4.0).exp());
                }
                Err(e) => return Err(e).context("the loading thread stopped"),
            }
        }

        let (frame_input, pointer) = input.frame(&settings.controls, dt);
        let playing = ui.screen() == Screen::Playing;
        sdl.mouse().set_relative_mouse_mode(&window, playing);

        let size = window.size_in_pixels();
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        if playing && frame_input.pressed(Buttons::PAUSE) {
            ui.show(Screen::Pause);
        }
        if let Some(s) = &mut session {
            // The title screen keeps the world alive; menus opened during play freeze it.
            let running = playing || ui.screen() == Screen::Title || s.game.finished();
            let step = if running { dt } else { 0.0 };
            let game_input = if playing {
                frame_input
            } else {
                InputFrame { device: frame_input.device, ..InputFrame::default() }
            };
            s.game.update(&game_input, step);
            let view = s.game.view();
            for event in &view.events {
                s.audio.event(event);
            }
            let mut state = view.audio;
            state.paused = !running;
            s.audio.update(&state, dt);
            for r in s.stage.update(&s.game, time, step, settings.graphics.hair_physics) {
                if settings.controls.rumble {
                    input.rumble(r.low, r.high, r.seconds);
                }
            }
            if playing && s.game.finished() {
                ui.show(Screen::Credits);
            }
        }
        let empty = SceneFrame { time, dt, ..SceneFrame::default() };
        let (scene, hud) = match &session {
            Some(s) => (s.stage.frame(), &s.game.view().hud),
            None => (&empty, &idle_hud),
        };
        let commands = ui.update(UiUpdate {
            input: &frame_input,
            pointer,
            device: frame_input.device,
            settings: &mut settings,
            hud,
            view_proj: stage::view_projection(&scene.camera, aspect),
            size,
            dt,
        });

        if size.0 > 0 && size.1 > 0 {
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
        } else {
            std::thread::sleep(Duration::from_millis(30));
        }

        for command in commands {
            match command {
                UiCommand::Quit => {
                    preferences::save(&settings);
                    return Ok(());
                }
                UiCommand::SettingsChanged => {
                    renderer.apply_settings(&settings.graphics);
                    if fullscreen != settings.graphics.fullscreen {
                        fullscreen = settings.graphics.fullscreen;
                        window.set_fullscreen(fullscreen)?;
                    }
                    if let Some(s) = &mut session {
                        s.audio.set_settings(&settings.audio);
                        s.game.set_settings(settings.gameplay, settings.controls);
                    }
                    preferences::save(&settings);
                }
                UiCommand::Sound(sound) => {
                    if let Some(s) = &mut session {
                        s.audio.ui(sound);
                    }
                }
                UiCommand::NewGame => {
                    if let Some(s) = &mut session {
                        s.game.begin();
                    }
                    ui.show(Screen::Playing);
                }
                UiCommand::Resume => ui.show(Screen::Playing),
                UiCommand::RestartCheckpoint => {
                    if let Some(s) = &mut session {
                        s.game.restart_checkpoint();
                    }
                    ui.show(Screen::Playing);
                }
                UiCommand::BackToTitle => {
                    if let Some(s) = &mut session {
                        s.game = Game::new(settings.gameplay, settings.controls);
                        s.stage.reset();
                    }
                    ui.show(Screen::Title);
                }
            }
        }
    }
}

fn load_in_background(settings: Settings) -> Receiver<Result<Loaded>> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        let audio = std::thread::spawn(move || slm_audio::create(audio::SAMPLE_RATE, &settings.audio));
        let loaded = Content::load().and_then(|content| {
            let audio = audio.join().map_err(|_| anyhow::anyhow!("audio preparation panicked"))?;
            Ok(Loaded { content, audio })
        });
        // The receiver only disappears when the player quits while loading.
        let _ = send.send(loaded);
    });
    receive
}

fn connect(pads: &GamepadSubsystem, id: JoystickId, input: &mut InputMapper) {
    match pads.open(id) {
        Ok(pad) => input.connect(pad),
        Err(e) => log::warn!("gamepad: {e}"),
    }
}

fn set_icon(window: &mut Window) -> Result<()> {
    let mut icon = stage::icon()?;
    let pitch = icon.width * 4;
    let format = sdl3::pixels::PixelFormat::RGBA32;
    let surface = sdl3::surface::Surface::from_data(&mut icon.rgba, icon.width, icon.height, pitch, format)?;
    window.set_icon(surface);
    Ok(())
}
