//! GPU vector UI: SDF shapes and text, spring animations, menus, HUD and subtitles.
//!
//! The application calls [`Ui::update`] once per frame and [`Ui::paint`] with the finished
//! picture. Navigation between menus happens inside: opening the pause menu, options and credits
//! only shows up outside as a change of [`Ui::screen`] and in the returned commands.

mod anim;
mod draw;
mod glyphs;
mod gpu;
mod hud;
mod nav;
mod screens;
mod text;
mod theme;
mod widgets;

use std::collections::BTreeSet;

use anyhow::Result;
use glam::{Mat4, Vec2};
use slm_core::audio::UiSound;
use slm_core::i18n::Localizer;
use slm_core::input::{Buttons, InputDevice, InputFrame, Pointer};
use slm_core::settings::Settings;
use slm_core::ui_model::HudModel;

use anim::{Feel, Spring, Spring2, Springs, smooth};
use draw::Canvas;
use gpu::Gpu;
use hud::{Hud, HudCx, View};
use nav::{Intent, Nav};
use screens::confirm::{Answer, Confirm};
use screens::{credits, loading, options, pause, title};
use text::{Family, FontSet};
use widgets::Cx;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Loading indicator; `Ui::set_loading` moves its progress.
    Loading,
    /// Logo over the live scene, then the main menu.
    Title,
    /// Gameplay: HUD only.
    Playing,
    Talents,
    Pause,
    Options,
    Credits,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UiCommand {
    Talent(slm_core::talents::Action),
    ShopOpened,
    /// Start the prologue.
    NewGame,
    /// Go on from the saved checkpoint.
    Continue,
    Resume,
    RestartCheckpoint,
    BackToTitle,
    Quit,
    /// `settings` passed to `update` was modified.
    SettingsChanged,
    Sound(UiSound),
}

pub struct UiUpdate<'a> {
    pub input: &'a InputFrame,
    pub pointer: Pointer,
    /// Any key or button went down, even one without a use.
    pub any_key: bool,
    pub device: InputDevice,
    pub settings: &'a mut Settings,
    pub hud: &'a HudModel,
    /// World to clip transform of the current camera, for world anchored elements.
    pub view_proj: Mat4,
    /// Output size in physical pixels.
    pub size: (u32, u32),
    pub dt: f32,
}

pub struct UiPaint<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub target: &'a wgpu::TextureView,
    pub backdrop: &'a wgpu::TextureView,
    pub size: (u32, u32),
}

/// A screen that is fading out below or above the new one.
struct Leaving {
    screen: Screen,
    age: f32,
    /// Seconds since it was left.
    time: f32,
}

pub struct Ui {
    gpu: Gpu,
    canvas: Canvas,
    text: Localizer,
    screen: Screen,
    /// Where options and credits go back to.
    origin: Screen,
    leaving: Option<Leaving>,
    age: f32,
    time: f32,
    nav: Nav,
    springs: Springs,
    parallax: Spring2,
    pad: InputDevice,
    loading: loading::Loading,
    title: title::Title,
    pause: pause::Pause,
    talents: screens::talents::Panel,
    palette: slm_core::talents::Palette,
    options: options::Options,
    credits: credits::Credits,
    confirm: Option<Confirm>,
    hud: Hud,
    hud_shown: Spring,
}

impl Ui {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        text: Localizer,
    ) -> Result<Self> {
        let mut canvas = Canvas::new(FontSet::load()?);
        let mut chars: BTreeSet<char> = text.charset();
        chars.extend((' '..='~').chain('\u{A1}'..='\u{FF}'));
        let missing: String = chars
            .iter()
            .filter(|c| **c != '\u{AD}' && !c.is_control() && canvas.fonts.resolve(Family::Body, **c).is_none())
            .collect();
        if !missing.trim().is_empty() {
            log::warn!("characters without a glyph, run tools/subset_fonts.py: {missing}");
        }
        canvas.atlas.prewarm(&mut canvas.fonts, &chars);
        Ok(Self {
            gpu: Gpu::new(device, queue, format)?,
            canvas,
            text,
            screen: Screen::Loading,
            origin: Screen::Title,
            leaving: None,
            age: 0.0,
            time: 0.0,
            nav: Nav::default(),
            springs: Springs::default(),
            parallax: Spring2::default(),
            pad: InputDevice::XboxPad,
            loading: Default::default(),
            title: Default::default(),
            pause: Default::default(),
            talents: Default::default(),
            palette: Default::default(),
            options: Default::default(),
            credits: credits::Credits::new(credits::load()?),
            confirm: None,
            hud: Hud::default(),
            hud_shown: Spring::default(),
        })
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Changes the screen from outside: loading to title, pause when the window loses focus,
    /// credits after the ending. Showing the current screen again does nothing.
    pub fn show(&mut self, screen: Screen) {
        if screen == self.screen {
            return;
        }
        let old = std::mem::replace(&mut self.screen, screen);
        self.leaving = Some(Leaving {
            screen: old,
            age: self.age,
            time: 0.0,
        });
        self.age = 0.0;
        self.confirm = None;
        self.nav.enter_screen();
        let returning = matches!(old, Screen::Options | Screen::Credits | Screen::Talents)
            && screen == self.origin;
        match screen {
            Screen::Title => self.title.enter(),
            Screen::Pause if !returning => self.pause.enter(),
            Screen::Talents => {
                self.origin = old;
                self.talents = screens::talents::Panel::new(old == Screen::Playing);
            }
            Screen::Options => {
                self.origin = old;
                self.options.enter();
            }
            Screen::Credits => {
                self.origin = old;
                self.credits.enter();
            }
            _ => {}
        }
    }

    /// Whether the title offers to continue a prologue left half way.
    pub fn offer_continue(&mut self, available: bool) {
        self.title.offer_continue(available);
    }

    /// Volumes are being adjusted: the mix should sound as it does during play.
    pub fn adjusting_audio(&self) -> bool {
        self.screen == Screen::Options && self.options.tab == options::Tab::Audio
    }

    /// Text printed on keys, by the name `slm_core::settings::binding` gives them. Names the
    /// fonts cannot write keep that one.
    pub fn set_key_names(&mut self, names: impl IntoIterator<Item = (&'static str, String)>) {
        self.canvas.key_names = names
            .into_iter()
            .filter(|(_, name)| {
                !name.trim().is_empty()
                    && name
                        .chars()
                        .all(|c| self.canvas.fonts.resolve(Family::Strong, c).is_some())
            })
            .collect();
    }

    pub fn set_loading(&mut self, progress: f32) {
        self.loading.progress = progress.clamp(0.0, 1.0);
    }

    /// Runs navigation and animation, builds the draw list and reports what the player chose.
    pub fn update(&mut self, ctx: UiUpdate<'_>) -> Vec<UiCommand> {
        let mut out = Vec::new();
        // A hitch must not skip an animation.
        let dt = ctx.dt.clamp(0.0, 0.1);
        self.text.language = ctx.settings.language;
        self.time += dt;
        if ctx.device != InputDevice::KeyboardMouse {
            self.pad = ctx.device;
        }
        self.canvas.begin(ctx.size);
        self.palette = ctx.hud.talents;
        if self.screen == Screen::Playing && self.palette.open_shop {
            self.show(Screen::Talents);
            out.push(UiCommand::ShopOpened);
        }
        let scale = self.canvas.scale;
        let mut intent = self.nav.read(ctx.input, ctx.pointer, ctx.device, scale, dt);
        intent.any |= ctx.any_key;
        // The press that opened a screen must not act on it as well.
        if self.age == 0.0 {
            let Intent { cursor, .. } = intent;
            intent = Intent {
                cursor,
                ..Intent::default()
            };
        } else if self.screen == Screen::Playing && ctx.input.pressed(Buttons::PAUSE) {
            out.push(UiCommand::Sound(UiSound::Accept));
            self.show(Screen::Pause);
            intent = Intent::default();
        }
        self.steer_parallax(&ctx, intent, dt);

        let playing = self.screen == Screen::Playing;
        if playing {
            self.hud.remember(ctx.hud);
        }
        self.draw_hud(&ctx, playing, dt);

        let leaving = self.leaving.take().and_then(|mut leaving| {
            leaving.time += dt;
            // Loading is an opaque curtain and deserves a slower exit.
            let length = if leaving.screen == Screen::Loading {
                0.9
            } else {
                0.24
            };
            let alpha = 1.0 - smooth(0.0, length, leaving.time);
            (alpha > 0.0).then_some((leaving, alpha))
        });
        let curtain = |s: Screen| s == Screen::Loading;
        if let Some((l, alpha)) = leaving.as_ref().filter(|(l, _)| !curtain(l.screen)) {
            self.draw_leaving(&ctx, l, *alpha, dt);
        }
        let screen = self.screen;
        let (age, intent) = (self.age, intent);
        self.run_screen(screen, &mut out, ctx.settings, ctx.device, intent, age, dt);
        if let Some((l, alpha)) = leaving.as_ref().filter(|(l, _)| curtain(l.screen)) {
            self.draw_leaving(&ctx, l, *alpha, dt);
        }
        // A screen change during this frame has already installed its own exit.
        if self.leaving.is_none() {
            self.leaving = leaving.map(|(l, _)| l);
        }
        // Only the first frame of a screen has age zero.
        if self.screen == screen {
            self.age += dt.max(1e-4);
        }
        out
    }

    pub fn paint(&mut self, ctx: UiPaint<'_>) {
        let frame = gpu::Frame {
            device: ctx.device,
            queue: ctx.queue,
            encoder: ctx.encoder,
            target: ctx.target,
            backdrop: ctx.backdrop,
            size: ctx.size,
        };
        self.gpu
            .paint(frame, &self.canvas.instances, &mut self.canvas.atlas);
    }

    fn steer_parallax(&mut self, ctx: &UiUpdate<'_>, intent: Intent, dt: f32) {
        let idle = Vec2::new((self.time * 0.31).sin(), (self.time * 0.23).cos()) * 0.25;
        let target = if ctx.device == InputDevice::KeyboardMouse {
            (intent.cursor / self.canvas.size * 2.0 - 1.0).clamp(Vec2::NEG_ONE, Vec2::ONE)
        } else {
            ctx.input.move_axis * Vec2::new(0.6, -0.6) + idle
        };
        self.parallax.step(
            target,
            Feel {
                frequency: 0.7,
                damping: 1.0,
            },
            dt,
        );
    }

    fn draw_hud(&mut self, ctx: &UiUpdate<'_>, playing: bool, dt: f32) {
        let feel = Feel {
            frequency: if playing { 1.2 } else { 3.0 },
            damping: 1.0,
        };
        let shown = self.hud_shown.step(f32::from(u8::from(playing)), feel, dt);
        if shown < 0.01 {
            return;
        }
        let model = self.hud.last();
        let saved = self.canvas.push(Vec2::ZERO, shown);
        let size = self.canvas.size;
        self.hud.run(&mut HudCx {
            canvas: &mut self.canvas,
            text: &self.text,
            model: &model,
            view: View {
                matrix: ctx.view_proj,
                size,
            },
            device: ctx.device,
            subtitles: ctx.settings.gameplay.subtitles,
            subtitle_size: ctx.settings.gameplay.subtitle_size.factor(),
            subtitle_background: ctx.settings.gameplay.subtitle_background,
            time: self.time,
            dt,
            logo_aspect: self.gpu.logo_aspect(),
        });
        self.canvas.pop(saved);
    }

    fn draw_leaving(&mut self, ctx: &UiUpdate<'_>, leaving: &Leaving, alpha: f32, dt: f32) {
        let saved = self.canvas.push(Vec2::ZERO, alpha);
        // Works on a copy: nothing a disappearing screen does may have consequences.
        let mut settings = *ctx.settings;
        let intent = Intent {
            cursor: Vec2::splat(-1e4),
            ..Intent::default()
        };
        let age = leaving.age + leaving.time;
        let screen = leaving.screen;
        self.run_screen(
            screen,
            &mut Vec::new(),
            &mut settings,
            ctx.device,
            intent,
            age,
            dt,
        );
        self.canvas.pop(saved);
    }

    #[allow(clippy::too_many_arguments)]
    fn run_screen(
        &mut self,
        screen: Screen,
        out: &mut Vec<UiCommand>,
        settings: &mut Settings,
        device: InputDevice,
        intent: Intent,
        age: f32,
        dt: f32,
    ) {
        let mut cx = Cx {
            canvas: &mut self.canvas,
            text: &self.text,
            springs: &mut self.springs,
            out,
            intent,
            device,
            pad: self.pad,
            age,
            time: self.time,
            dt,
            parallax: self.parallax.value(),
            logo_aspect: self.gpu.logo_aspect(),
        };
        let next = match screen {
            Screen::Loading => {
                self.loading.run(&mut cx);
                None
            }
            Screen::Playing => None,
            Screen::Talents => self.talents.run(&mut cx, self.palette).then(|| {
                cx.sound(UiSound::Back);
                self.origin
            }),
            Screen::Title => match self.title.run(&mut cx) {
                Some(title::Choice::Begin) => {
                    cx.sound(UiSound::StartGame);
                    cx.out.push(UiCommand::NewGame);
                    self.hud.reset();
                    Some(Screen::Playing)
                }
                Some(title::Choice::Continue) => {
                    cx.sound(UiSound::StartGame);
                    cx.out.push(UiCommand::Continue);
                    self.hud.reset();
                    Some(Screen::Playing)
                }
                Some(title::Choice::Options) => forward(&mut cx, Screen::Options),
                Some(title::Choice::Credits) => forward(&mut cx, Screen::Credits),
                Some(title::Choice::Quit) => {
                    cx.out.push(UiCommand::Quit);
                    None
                }
                None => None,
            },
            Screen::Pause => {
                if self.confirm.is_some() {
                    cx.intent = Intent {
                        cursor: Vec2::splat(-1e4),
                        ..Intent::default()
                    };
                }
                let choice = self.pause.run(&mut cx);
                cx.intent = intent;
                match choice {
                    Some(pause::Choice::Resume) => {
                        cx.sound(UiSound::Back);
                        cx.out.push(UiCommand::Resume);
                        Some(Screen::Playing)
                    }
                    Some(pause::Choice::Talents) => forward(&mut cx, Screen::Talents),
                    Some(pause::Choice::Restart) => {
                        cx.sound(UiSound::Accept);
                        self.confirm = Some(Confirm::new(
                            "confirm.restart",
                            UiCommand::RestartCheckpoint,
                        ));
                        None
                    }
                    Some(pause::Choice::Options) => forward(&mut cx, Screen::Options),
                    Some(pause::Choice::Title) => {
                        cx.sound(UiSound::Accept);
                        self.confirm = Some(Confirm::new("confirm.title", UiCommand::BackToTitle));
                        None
                    }
                    Some(pause::Choice::Quit) => {
                        cx.sound(UiSound::Accept);
                        self.confirm = Some(Confirm::new("confirm.quit", UiCommand::Quit));
                        None
                    }
                    None => match self.confirm.as_mut().map(|c| c.run(&mut cx)) {
                        Some(Answer::Stay) => {
                            self.confirm = None;
                            None
                        }
                        Some(Answer::Go(command)) => {
                            self.confirm = None;
                            cx.out.push(command);
                            match command {
                                UiCommand::BackToTitle => Some(Screen::Title),
                                UiCommand::RestartCheckpoint => {
                                    self.hud.reset();
                                    Some(Screen::Playing)
                                }
                                _ => None,
                            }
                        }
                        Some(Answer::Pending) | None => None,
                    },
                }
            }
            Screen::Options => self.options.run(&mut cx, settings).then(|| {
                cx.sound(UiSound::Back);
                self.origin
            }),
            Screen::Credits => self.credits.run(&mut cx).then(|| {
                cx.sound(UiSound::Back);
                if self.origin == Screen::Playing {
                    // Rolled after the ending: there is no game to go back to.
                    cx.out.push(UiCommand::BackToTitle);
                    Screen::Title
                } else {
                    self.origin
                }
            }),
        };
        if let Some(next) = next {
            self.show(next);
        }
    }
}

fn forward(cx: &mut Cx<'_>, screen: Screen) -> Option<Screen> {
    cx.sound(UiSound::Accept);
    Some(screen)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use slm_core::i18n::Language;

    use super::*;

    type Table = BTreeMap<String, String>;

    fn table(language: Language) -> Table {
        let name = format!("locales/{}/ui.json", language.code());
        serde_json::from_str(&slm_core::assets::read_text(&name).unwrap()).unwrap()
    }

    fn sources(dir: &Path, out: &mut String) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push_str(&std::fs::read_to_string(path).unwrap());
            }
        }
    }

    #[test]
    fn languages_have_the_same_keys_and_no_empty_text() {
        let english = table(Language::English);
        for language in Language::ALL {
            let table = table(language);
            assert!(
                table.keys().eq(english.keys()),
                "{language:?} differs from English"
            );
            for (key, text) in &table {
                assert!(!text.trim().is_empty(), "{language:?}: {key} is empty");
            }
        }
    }

    #[test]
    fn every_key_in_the_code_exists_and_every_key_is_used() {
        let mut code = String::new();
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        sources(&here.join("src"), &mut code);
        // The application words its own error messages.
        sources(&here.join("../silver/src"), &mut code);
        // Dialogue branches and objective labels come from the simulation.
        sources(&here.join("../slm-game/src/journey"), &mut code);
        code.push_str(&std::fs::read_to_string(here.join("../slm-core/src/talents.rs")).unwrap());
        for module in ["canopy", "combat/hud", "magic"] {
            let path = here.join(format!("../slm-game/src/{module}.rs"));
            code.push_str(&std::fs::read_to_string(path).unwrap());
        }
        let mut used: BTreeSet<String> = code
            .split('"')
            .filter(|s| {
                s.contains('.')
                    && s.chars()
                        .all(|c| c.is_ascii_lowercase() || "._0123456789".contains(c))
            })
            .map(String::from)
            .collect();
        let roll = credits::load().unwrap();
        used.extend(roll.closing);
        for section in roll.sections {
            used.insert(section.title);
            used.extend(section.entries.into_iter().filter_map(|e| e.role));
        }
        for speaker in ["silver", "soren", "echo", "trooper"] {
            used.insert(format!("speaker.{speaker}"));
        }
        used.remove("ui.wgsl");
        let table = table(Language::English);
        let prefixes: BTreeSet<&str> = table.keys().filter_map(|k| k.split('.').next()).collect();
        for key in &used {
            let prefix = key.split('.').next().unwrap_or_default();
            if prefixes.contains(prefix) {
                assert!(table.contains_key(key), "missing text for {key}");
            }
        }
        for key in table.keys() {
            let base = key.strip_suffix(".help").unwrap_or(key);
            assert!(
                used.contains(key) || used.contains(base),
                "{key} is never used"
            );
        }
    }

    #[test]
    fn fonts_cover_every_language() {
        let mut fonts = FontSet::load().unwrap();
        let text = Localizer::load(Language::English).unwrap();
        for family in [Family::Display, Family::Body, Family::Strong] {
            let missing: String = text
                .charset()
                .into_iter()
                .filter(|c| !c.is_control() && fonts.resolve(family, *c).is_none())
                .collect();
            assert!(
                missing.is_empty(),
                "{family:?} lacks {missing}: run tools/subset_fonts.py"
            );
        }
    }
}
