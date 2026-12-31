//! Interactive front end: SDL3 window, main loop and screen flow.

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use sdl3::event::{Event, WindowEvent};
use sdl3::GamepadSubsystem;
use sdl3::joystick::JoystickId;
use sdl3::video::Window;
use slm_audio::{AudioControl, AudioRenderer};
use slm_core::events::GameEvent;
use slm_core::i18n::Localizer;
use slm_core::input::{Buttons, InputFrame};
use slm_core::scene::SceneFrame;
use slm_core::settings::Settings;
use slm_core::ui_model::HudModel;
use slm_game::Game;
use slm_game::scenario::Scenario;
use slm_render::Renderer;
use slm_ui::{Screen, Ui, UiCommand, UiPaint, UiUpdate};

use crate::access_keys::AccessKeys;
use crate::failure::Failure;
use crate::input::{self, InputMapper};
use crate::screenshot::ScreenshotWriter;
use crate::stage::{self, Content, Stage};
use crate::{audio, preferences};

/// Longest step the simulation accepts after a stall.
const MAX_FRAME: f32 = 0.1;
/// Settings are written once they have been left alone this long, not on every step of a slider.
const SETTLE: Duration = Duration::from_millis(800);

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

/// Largest 16:9 window, up to 1600x900, that fits the desktop with room for the frame.
fn opening_size(video: &sdl3::VideoSubsystem) -> (u32, u32) {
    let usable = video.get_primary_display().and_then(|d| d.get_usable_bounds());
    let room = usable.map_or(1600, |area| {
        let inner = (area.width() * 95 / 100, area.height() * 92 / 100);
        inner.0.min(inner.1 * 16 / 9)
    });
    let width = room.clamp(960, 1600);
    (width, width * 9 / 16)
}

/// Settings that changed and are not on disk yet.
#[derive(Default)]
struct Unsaved(Option<Instant>);

impl Unsaved {
    fn save_after(&mut self, wait: Duration, settings: &Settings) {
        if self.0.take_if(|changed| changed.elapsed() >= wait).is_some() {
            preferences::save(settings);
        }
    }
}

fn pause_if_playing(ui: &mut Ui) {
    if ui.screen() == Screen::Playing {
        ui.show(Screen::Pause);
    }
}

/// A small software version of the loading crystal, independent of fonts, assets,
/// adapter selection and pipeline compilation. Coordinates follow the UI's 1080p canvas.
fn first_paint(window: &Window, events: &sdl3::EventPump) -> Result<()> {
    use sdl3::{pixels::Color, rect::Rect};
    let mut surface = window.surface(events)?;
    let (w, h) = (surface.width() as i32, surface.height() as i32);
    let scale = (h as f32 / 1080.0).min(w as f32 / 1920.0);
    let px = |v: f32| (v * scale).round() as i32;
    let (x, y) = (w / 2, h / 2 - px(30.0));
    surface.fill_rect(None, Color::RGB(12, 22, 39))?;
    for radius in [62.0, 74.0] {
        for i in 0..720 {
            let a = i as f32 * std::f32::consts::TAU / 720.0;
            let color = if i % 360 < 160 { Color::RGB(171, 208, 236) } else { Color::RGB(44, 64, 84) };
            let size = px(1.5).max(1) as u32;
            surface.fill_rect(Rect::new(x + px(radius * a.cos()), y + px(radius * a.sin()), size, size), color)?;
        }
    }
    let tip = px(31.0).max(1);
    for row in -tip..=tip {
        let half = px(17.0 * (1.0 - row.abs() as f32 / tip as f32)).max(1) as u32;
        surface.fill_rect(Rect::new(x - half as i32, y + row, half, 1), Color::RGB(182, 232, 255))?;
        surface.fill_rect(Rect::new(x, y + row, half, 1), Color::RGB(79, 195, 247))?;
    }
    surface.finish()?;
    Ok(())
}

pub fn run(mut settings: Settings, scenario: Scenario) -> Result<()> {
    let assets = slm_core::assets::root();
    ensure!(assets.join("locales").is_dir(), anyhow::anyhow!("no assets in {}", assets.display()).context(Failure::Files));
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    // Use the native framebuffer for the first paint, before wgpu owns the window.
    sdl3::hint::set("SDL_FRAMEBUFFER_ACCELERATION", "0");
    let mut events = sdl.event_pump()?;
    // The title is the product name, identical in every language.
    let (width, height) = opening_size(&video);
    let mut window = video
        .window("Silver and the Last Meridian", width, height)
        .hidden()
        .position_centered()
        .resizable()
        .high_pixel_density()
        .build()
        .context("creating the window")?;
    window.set_minimum_size(width.min(960), height.min(540))?;
    if let Err(e) = set_icon(&mut window) {
        log::warn!("window icon: {e:#}");
    }
    window.set_fullscreen(settings.graphics.fullscreen)?;

    window.show();
    events.pump_events();
    if let Err(e) = first_paint(&window, &events) {
        log::warn!("initial loading frame: {e}");
    }
    // SAFETY: first_paint has dropped its only surface borrow. Do not mix SDL
    // software presentation with the graphics backend on the same window.
    unsafe { sdl3::sys::video::SDL_DestroyWindowSurface(window.raw()) };
    let pads = sdl.gamepad()?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    // SAFETY: `renderer` (which owns the surface) is dropped before `window`: it is declared later.
    let surface = unsafe {
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        let handles = window.as_window_handles().map_err(|e| anyhow::anyhow!("window handle: {e}"))?;
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(handles.display_handle()?.as_raw()),
            raw_window_handle: handles.window_handle()?.as_raw(),
        })?
    };
    let mut renderer = Renderer::windowed(&instance, surface, window.size_in_pixels(), &settings.graphics)
        .context(Failure::Graphics)?;
    log::info!("rendering on {}", renderer.adapter_name());
    let text = Localizer::load(settings.language).context(Failure::Files)?;
    let mut ui =
        Ui::new(renderer.device(), renderer.queue(), renderer.output_format(), text).context(Failure::Files)?;
    ui.set_key_names(input::key_names());
    // The arena neither continues a journey nor leaves a trace of itself.
    let mut progress = if scenario.is_arena() { None } else { preferences::load_progress() };
    ui.offer_continue(progress.is_some());
    ui.show(Screen::Loading);

    let loading = load_in_background(settings);
    let mut session: Option<Session> = None;
    let mut _playback = None;
    let mut input = InputMapper::new();
    let mut screenshots = ScreenshotWriter::default();
    let started = Instant::now();
    let mut last = started;
    let mut fullscreen = settings.graphics.fullscreen;
    let idle_hud = HudModel::default();
    let mut unsaved = Unsaved::default();
    let mut was_playing = false;
    let mut access_keys = AccessKeys::default();
    access_keys.focus(true);

    loop {
        for event in events.poll_iter() {
            input.handle(&event);
            match event {
                Event::Quit { .. } => {
                    unsaved.save_after(Duration::ZERO, &settings);
                    return Ok(());
                }
                Event::GamepadAdded { which, .. } => connect(&pads, which, &mut input),
                // The pad ran out of battery: wait for its player.
                Event::GamepadRemoved { which, .. } if input.disconnect(which) => {
                    input.release_all();
                    pause_if_playing(&mut ui);
                }
                Event::Unknown { type_, .. } if type_ == sdl3::sys::events::SDL_EVENT_KEYMAP_CHANGED.0 => {
                    ui.set_key_names(input::key_names());
                }
                Event::Window { win_event: WindowEvent::PixelSizeChanged(w, h), .. } => {
                    renderer.resize((w.max(1) as u32, h.max(1) as u32));
                }
                Event::Window { win_event: WindowEvent::FocusLost, .. } => {
                    access_keys.focus(false);
                    input.release_all();
                    pause_if_playing(&mut ui);
                }
                Event::Window { win_event: WindowEvent::FocusGained, .. } => access_keys.focus(true),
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
                    session = Some(Session { stage, game: Game::with_scenario(settings.gameplay, settings.controls, scenario), audio: control });
                    ui.show(if scenario.is_arena() { Screen::Playing } else { Screen::Title });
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

        let playing = ui.screen() == Screen::Playing;
        if playing != was_playing {
            input.menu(!playing);
        }
        was_playing = playing;
        let (frame_input, pointer) = input.frame(&settings.controls, dt);
        sdl.mouse().set_relative_mouse_mode(&window, playing);

        let size = window.size_in_pixels();
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        if playing && frame_input.pressed(Buttons::PAUSE)
            && !(frame_input.pressed(Buttons::UI_BACK) && session.as_ref().is_some_and(|s| s.game.sim().journey.open()))
        {
            ui.show(Screen::Pause);
        }
        if let Some(s) = &mut session {
            // The title screen keeps the world alive; menus opened during play freeze it.
            let running = playing || ui.screen() == Screen::Title;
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
            let sim = s.game.sim();
            let bank = view.events.contains(&GameEvent::CombatEnd)
                && sim.level.checkpoint.on_road()
                && sim.player.health > 0.;
            if !scenario.is_arena() && (bank || view.events.contains(&GameEvent::Checkpoint)) {
                let reached = (sim.level.checkpoint, sim.journey.progress, sim.player.vials);
                progress = Some(reached);
                preferences::save_progress(reached);
                ui.offer_continue(true);
            }
            let mut state = view.audio;
            state.paused = !running && !ui.adjusting_audio();
            s.audio.update(&state, dt);
            for r in s.stage.update(&s.game, time, step, settings.graphics.hair_physics) {
                if settings.controls.rumble {
                    input.rumble(r.low, r.high, r.seconds);
                }
            }
            for step in s.stage.footfalls() {
                s.audio.footfall(step);
            }
            for hit in s.stage.crashes() {
                s.audio.impact(hit);
            }
            // Nothing slides while the world stands still, not even when the audio menu can be heard.
            s.audio.rub(if running { s.stage.rubs() } else { &[] });
        }
        let empty = SceneFrame { time, dt, ..SceneFrame::default() };
        let (scene, hud) = match &session {
            Some(s) => (s.stage.frame(), &s.game.view().hud),
            None => (&empty, &idle_hud),
        };
        let commands = ui.update(UiUpdate {
            input: &frame_input,
            pointer,
            any_key: input.take_any(),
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
            // Read back the same output the swap chain received, before a settings change
            // can recreate the render targets. An occluded window can skip presentation.
            if renderer.stats().presented && input.take_screenshot() {
                screenshots.capture(&mut renderer);
            }
        } else {
            std::thread::sleep(Duration::from_millis(30));
        }

        for command in commands {
            match command {
                UiCommand::ShopOpened => {
                    if let Some(s) = &mut session {
                        s.game.acknowledge_shop();
                    }
                }
                UiCommand::Talent(action) => {
                    if let Some(s) = &mut session
                        && !scenario.is_arena()
                        && s.game.talent_action(action)
                    {
                        let sim = s.game.sim();
                        let reached =
                            (sim.level.checkpoint, sim.journey.progress, sim.player.vials);
                        preferences::save_progress(reached);
                        progress = Some(reached);
                        ui.offer_continue(true);
                        s.audio.ui(slm_core::audio::UiSound::Accept);
                    }
                }
                UiCommand::Quit => {
                    unsaved.save_after(Duration::ZERO, &settings);
                    return Ok(());
                }
                UiCommand::SettingsChanged => {
                    renderer.apply_settings(&settings.graphics);
                    if fullscreen != settings.graphics.fullscreen {
                        fullscreen = settings.graphics.fullscreen;
                        window.set_fullscreen(fullscreen)?;
                    }
                    if let Some(s) = &mut session {
                        if s.audio.set_settings(&settings.audio) {
                            s.audio.sample_effects();
                        }
                        s.game.set_settings(settings.gameplay, settings.controls);
                    }
                    unsaved = Unsaved(Some(Instant::now()));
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
                UiCommand::Continue => {
                    if let (Some(s), Some((checkpoint, quests, vials))) = (&mut session, progress) {
                        s.game.continue_from(checkpoint, quests, vials);
                        s.stage.reset();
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
                        s.game = Game::with_scenario(settings.gameplay, settings.controls, scenario);
                        s.stage.reset();
                    }
                    // The arena has no title: leaving it starts it again.
                    ui.show(if scenario.is_arena() { Screen::Playing } else { Screen::Title });
                }
            }
        }
        unsaved.save_after(SETTLE, &settings);
    }
}

fn load_in_background(settings: Settings) -> Receiver<Result<Loaded>> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        let audio = std::thread::spawn(move || slm_audio::create(audio::SAMPLE_RATE, &settings.audio));
        let loaded = Content::load().context(Failure::Files).and_then(|content| {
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
