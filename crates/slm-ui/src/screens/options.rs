//! Options: tabs, one list of rows and a panel that explains the focused one.

use glam::Vec2;
use slm_core::audio::UiSound;
use slm_core::i18n::Language;
use slm_core::input::{Buttons, InputDevice};
use slm_core::settings::{
    AntiAliasing, AudioSettings, ControlSettings, GameplaySettings, GraphicsSettings, HintMode,
    PhysicsRate, Preset, Quality, Settings, SubtitleSize,
};

use crate::UiCommand;
use crate::anim::{Feel, lerp, stagger};
use crate::draw::{Align, Rect, Shape};
use crate::glyphs::{self, Glyph};
use crate::theme::*;
use crate::widgets::{Cx, Hint, Scroll, heading, hints, scrollbar, tab_glyphs, veil};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Graphics,
    Audio,
    Controls,
    Gameplay,
    Language,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Graphics,
        Tab::Audio,
        Tab::Controls,
        Tab::Gameplay,
        Tab::Language,
    ];

    fn key(self) -> &'static str {
        match self {
            Tab::Graphics => "options.tab.graphics",
            Tab::Audio => "options.tab.audio",
            Tab::Controls => "options.tab.controls",
            Tab::Gameplay => "options.tab.gameplay",
            Tab::Language => "options.tab.language",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opt {
    Preset,
    Fullscreen,
    Vsync,
    RenderScale,
    AntiAliasing,
    Reflections,
    Water,
    Shadows,
    GrassDensity,
    GrassDistance,
    GrassInteraction,
    HairPhysics,
    Wetness,
    AmbientOcclusion,
    Bloom,
    GodRays,
    Outlines,
    HeroLight,
    Master,
    Music,
    Effects,
    Voice,
    Interface,
    MouseSensitivity,
    StickSensitivity,
    InvertY,
    Rumble,
    ToggleSprint,
    ToggleCrouch,
    Hints,
    Subtitles,
    SubtitleSize,
    SubtitleBackground,
    TimingAssist,
    CameraShake,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Bound {
    Move,
    Look,
    Button(Buttons),
    Special(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Section(&'static str),
    Option(Opt, &'static str),
    Language(Language, &'static str),
    /// Column titles of the bindings table.
    BindingHeader,
    Binding(Bound, &'static str),
}

const GRAPHICS: &[Row] = &[
    Row::Section("options.section.display"),
    Row::Option(Opt::Preset, "options.preset"),
    Row::Option(Opt::Fullscreen, "options.fullscreen"),
    Row::Option(Opt::Vsync, "options.vsync"),
    Row::Option(Opt::RenderScale, "options.render_scale"),
    Row::Option(Opt::AntiAliasing, "options.anti_aliasing"),
    Row::Section("options.section.quality"),
    Row::Option(Opt::Reflections, "options.reflections"),
    Row::Option(Opt::Water, "options.water"),
    Row::Option(Opt::Shadows, "options.shadows"),
    Row::Option(Opt::HairPhysics, "options.hair_physics"),
    Row::Option(Opt::Wetness, "options.wetness"),
    Row::Section("options.section.grass"),
    Row::Option(Opt::GrassDensity, "options.grass_density"),
    Row::Option(Opt::GrassDistance, "options.grass_distance"),
    Row::Option(Opt::GrassInteraction, "options.grass_interaction"),
    Row::Section("options.section.effects"),
    Row::Option(Opt::AmbientOcclusion, "options.ambient_occlusion"),
    Row::Option(Opt::Bloom, "options.bloom"),
    Row::Option(Opt::GodRays, "options.god_rays"),
    Row::Option(Opt::Outlines, "options.outlines"),
    Row::Option(Opt::HeroLight, "options.hero_light"),
];

const AUDIO: &[Row] = &[
    Row::Section("options.section.volume"),
    Row::Option(Opt::Master, "options.master"),
    Row::Option(Opt::Music, "options.music"),
    Row::Option(Opt::Effects, "options.effects"),
    Row::Option(Opt::Voice, "options.voice"),
    Row::Option(Opt::Interface, "options.interface"),
];

const CONTROLS: &[Row] = &[
    Row::Section("options.section.camera"),
    Row::Option(Opt::MouseSensitivity, "options.mouse_sensitivity"),
    Row::Option(Opt::StickSensitivity, "options.stick_sensitivity"),
    Row::Option(Opt::InvertY, "options.invert_y"),
    Row::Section("options.section.input"),
    Row::Option(Opt::Rumble, "options.rumble"),
    Row::Option(Opt::ToggleSprint, "options.toggle_sprint"),
    Row::Option(Opt::ToggleCrouch, "options.toggle_crouch"),
    Row::BindingHeader,
    Row::Binding(Bound::Move, "bind.move"),
    Row::Binding(Bound::Look, "bind.look"),
    Row::Binding(Bound::Button(Buttons::JUMP), "bind.jump"),
    Row::Binding(Bound::Button(Buttons::SPRINT), "bind.sprint"),
    Row::Binding(Bound::Button(Buttons::DODGE), "bind.dodge"),
    Row::Binding(Bound::Button(Buttons::CROUCH), "bind.crouch"),
    Row::Binding(Bound::Button(Buttons::SWORD), "bind.sword"),
    Row::Binding(Bound::Button(Buttons::PISTOLS), "bind.pistols"),
    Row::Binding(Bound::Button(Buttons::LIGHT), "bind.light"),
    Row::Binding(Bound::Button(Buttons::HEAVY), "bind.heavy"),
    Row::Binding(Bound::Button(Buttons::PARRY), "bind.parry"),
    Row::Binding(Bound::Button(Buttons::ALT_PARRY), "bind.parry_pistols"),
    Row::Binding(Bound::Button(Buttons::AIM), "bind.aim"),
    Row::Binding(Bound::Button(Buttons::FIRE), "bind.fire"),
    Row::Binding(Bound::Button(Buttons::GRAPPLE), "bind.grapple"),
    Row::Binding(Bound::Button(Buttons::INTERACT), "bind.interact"),
    Row::Binding(Bound::Button(Buttons::HEAL), "bind.heal"),
    Row::Binding(Bound::Special(0), "bind.technique_a"),
    Row::Binding(Bound::Special(1), "bind.technique_b"),
    Row::Binding(Bound::Button(Buttons::LOCK_ON), "bind.lock_on"),
    Row::Binding(Bound::Button(Buttons::PAUSE), "bind.pause"),
];

const GAMEPLAY: &[Row] = &[
    Row::Section("options.section.help"),
    Row::Option(Opt::Hints, "options.hints"),
    Row::Option(Opt::TimingAssist, "options.timing_assist"),
    Row::Section("options.section.presentation"),
    Row::Option(Opt::Subtitles, "options.subtitles"),
    Row::Option(Opt::SubtitleSize, "options.subtitle_size"),
    Row::Option(Opt::SubtitleBackground, "options.subtitle_background"),
    Row::Option(Opt::CameraShake, "options.camera_shake"),
];

const LANGUAGE: &[Row] = &[
    Row::Section("options.section.language"),
    Row::Language(Language::English, "options.language.en"),
    Row::Language(Language::Spanish, "options.language.es"),
    Row::Language(Language::Japanese, "options.language.ja"),
];

fn rows(tab: Tab) -> &'static [Row] {
    match tab {
        Tab::Graphics => GRAPHICS,
        Tab::Audio => AUDIO,
        Tab::Controls => CONTROLS,
        Tab::Gameplay => GAMEPLAY,
        Tab::Language => LANGUAGE,
    }
}

const PRESETS: [Preset; 4] = [Preset::Low, Preset::Medium, Preset::High, Preset::Ultra];
const PRESET_KEYS: &[&str] = &[
    "quality.low",
    "quality.medium",
    "quality.high",
    "quality.ultra",
    "quality.custom",
];
const QUALITY_KEYS: &[&str] = &[
    "quality.low",
    "quality.medium",
    "quality.high",
    "quality.ultra",
];
const AA: [AntiAliasing; 3] = [AntiAliasing::Off, AntiAliasing::Fxaa, AntiAliasing::Taa];
const AA_KEYS: &[&str] = &[
    "ui.off",
    "options.anti_aliasing.fxaa",
    "options.anti_aliasing.taa",
];
const RATES: [PhysicsRate; 3] = [
    PhysicsRate::Simplified,
    PhysicsRate::Half,
    PhysicsRate::Full,
];
const RATE_KEYS: &[&str] = &[
    "options.hair_physics.simplified",
    "options.hair_physics.half",
    "options.hair_physics.full",
];
const HINTS: [HintMode; 3] = [HintMode::Adaptive, HintMode::EchoesOnly, HintMode::Off];
const HINT_KEYS: &[&str] = &[
    "options.hints.adaptive",
    "options.hints.echoes",
    "options.hints.off",
];
const SUBTITLE_SIZE_KEYS: &[&str] = &[
    "ui.normal",
    "options.subtitle_size.large",
    "options.subtitle_size.extra",
];
const REFLECTION_HELP: &[&str] = &[
    "options.reflections.low",
    "options.reflections.medium",
    "options.reflections.high",
    "options.reflections.ultra",
];
const HINT_HELP: &[&str] = &[
    "options.hints.adaptive.help",
    "options.hints.echoes.help",
    "options.hints.off.help",
];

#[derive(Clone, Copy)]
enum Unit {
    Percent,
    Metres,
    /// 1.0 is written as "normal", the rest as the extra percentage.
    Extra,
    Factor,
}

/// Uniform access to one setting.
enum Field<'a> {
    Toggle(&'a mut bool),
    Slider {
        value: &'a mut f32,
        from: f32,
        to: f32,
        step: f32,
        unit: Unit,
    },
    Choice {
        index: usize,
        keys: &'static [&'static str],
        set: Box<dyn FnOnce(usize) + 'a>,
    },
}

fn position<T: PartialEq>(all: &[T], value: &T) -> usize {
    all.iter().position(|v| v == value).unwrap_or_default()
}

fn quality(value: &mut Quality) -> Field<'_> {
    Field::Choice {
        index: position(&Quality::ALL, value),
        keys: QUALITY_KEYS,
        set: Box::new(|i| *value = Quality::ALL[i]),
    }
}

fn percent(value: &mut f32, from: f32) -> Field<'_> {
    Field::Slider {
        value,
        from,
        to: 1.0,
        step: 0.05,
        unit: Unit::Percent,
    }
}

fn field(settings: &mut Settings, opt: Opt) -> Field<'_> {
    let Settings {
        graphics: g,
        audio: a,
        gameplay: p,
        controls: c,
        ..
    } = settings;
    match opt {
        Opt::Preset => Field::Choice {
            index: PRESETS
                .iter()
                .position(|v| *v == g.preset)
                .unwrap_or(PRESETS.len()),
            keys: PRESET_KEYS,
            set: Box::new(|i| {
                if let Some(preset) = PRESETS.get(i) {
                    g.apply_preset(*preset);
                }
            }),
        },
        Opt::Fullscreen => Field::Toggle(&mut g.fullscreen),
        Opt::Vsync => Field::Toggle(&mut g.vsync),
        Opt::RenderScale => percent(&mut g.render_scale, 0.5),
        Opt::AntiAliasing => Field::Choice {
            index: position(&AA, &g.anti_aliasing),
            keys: AA_KEYS,
            set: Box::new(|i| g.anti_aliasing = AA[i]),
        },
        Opt::Reflections => quality(&mut g.reflections),
        Opt::Water => quality(&mut g.water),
        Opt::Shadows => quality(&mut g.shadows),
        Opt::GrassDensity => percent(&mut g.grass_density, 0.0),
        Opt::GrassDistance => Field::Slider {
            value: &mut g.grass_distance,
            from: 20.0,
            to: 120.0,
            step: 5.0,
            unit: Unit::Metres,
        },
        Opt::GrassInteraction => Field::Toggle(&mut g.grass_interaction),
        Opt::HairPhysics => Field::Choice {
            index: position(&RATES, &g.hair_physics),
            keys: RATE_KEYS,
            set: Box::new(|i| g.hair_physics = RATES[i]),
        },
        Opt::Wetness => Field::Toggle(&mut g.full_wetness),
        Opt::AmbientOcclusion => Field::Toggle(&mut g.ambient_occlusion),
        Opt::Bloom => Field::Toggle(&mut g.bloom),
        Opt::GodRays => Field::Toggle(&mut g.god_rays),
        Opt::Outlines => Field::Toggle(&mut g.outlines),
        Opt::HeroLight => percent(&mut g.hero_light, 0.0),
        Opt::Master => percent(&mut a.master, 0.0),
        Opt::Music => percent(&mut a.music, 0.0),
        Opt::Effects => percent(&mut a.effects, 0.0),
        Opt::Voice => percent(&mut a.voice, 0.0),
        Opt::Interface => percent(&mut a.interface, 0.0),
        Opt::MouseSensitivity | Opt::StickSensitivity => Field::Slider {
            value: if opt == Opt::MouseSensitivity {
                &mut c.mouse_sensitivity
            } else {
                &mut c.stick_sensitivity
            },
            from: 0.1,
            to: 3.0,
            step: 0.1,
            unit: Unit::Factor,
        },
        Opt::InvertY => Field::Toggle(&mut c.invert_y),
        Opt::Rumble => Field::Toggle(&mut c.rumble),
        Opt::ToggleSprint => Field::Choice {
            index: usize::from(c.toggle_sprint),
            keys: &["options.hold", "options.toggle"],
            set: Box::new(|i| c.toggle_sprint = i == 1),
        },
        Opt::ToggleCrouch => Field::Toggle(&mut c.toggle_crouch),
        Opt::Hints => Field::Choice {
            index: position(&HINTS, &p.hints),
            keys: HINT_KEYS,
            set: Box::new(|i| p.hints = HINTS[i]),
        },
        Opt::Subtitles => Field::Toggle(&mut p.subtitles),
        Opt::SubtitleSize => Field::Choice {
            index: position(&SubtitleSize::ALL, &p.subtitle_size),
            keys: SUBTITLE_SIZE_KEYS,
            set: Box::new(|i| p.subtitle_size = SubtitleSize::ALL[i]),
        },
        Opt::SubtitleBackground => Field::Toggle(&mut p.subtitle_background),
        Opt::TimingAssist => Field::Slider {
            value: &mut p.timing_assist,
            from: 1.0,
            to: 2.0,
            step: 0.1,
            unit: Unit::Extra,
        },
        Opt::CameraShake => percent(&mut p.camera_shake, 0.0),
    }
}

/// Names the current combination of details: one of the presets if it matches, else custom.
fn relabel(g: &mut GraphicsSettings) {
    g.preset = PRESETS
        .into_iter()
        .find(|&preset| {
            let mut candidate = *g;
            candidate.apply_preset(preset);
            candidate == GraphicsSettings { preset, ..*g }
        })
        .unwrap_or(Preset::Custom);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    /// One step to the left or right; stops at the ends.
    Step(i32),
    /// Confirm button: flips or goes round.
    Cycle,
    /// Absolute slider position 0..1.
    Fraction(f32),
}

/// Applies a change and tells whether anything is different.
fn change(settings: &mut Settings, opt: Opt, change: Change) -> bool {
    let before = *settings;
    match field(settings, opt) {
        Field::Toggle(value) => {
            *value = match change {
                Change::Step(direction) => direction > 0,
                Change::Cycle => !*value,
                Change::Fraction(t) => t > 0.5,
            }
        }
        Field::Slider {
            value,
            from,
            to,
            step,
            ..
        } => {
            let target = match change {
                Change::Step(direction) => *value + step * direction as f32,
                Change::Cycle => *value,
                Change::Fraction(t) => lerp(from, to, t),
            };
            // Snap to the grid of steps so values stay round.
            *value = (from + ((target - from) / step).round() * step).clamp(from, to);
        }
        Field::Choice { index, keys, set } => {
            // "Custom" is a result, not something to choose.
            let count = if opt == Opt::Preset {
                PRESETS.len()
            } else {
                keys.len()
            };
            let next = match change {
                Change::Step(d) => (index as i32 + d).clamp(0, count as i32 - 1) as usize,
                Change::Cycle => (index + 1) % count.max(1),
                Change::Fraction(_) => index,
            };
            if next != index {
                set(next.min(count - 1));
            }
        }
    }
    let display = [Opt::Preset, Opt::Fullscreen, Opt::Vsync].contains(&opt);
    if settings.graphics != before.graphics && !display {
        relabel(&mut settings.graphics);
    }
    *settings != before
}

fn restore_defaults(settings: &mut Settings, tab: Tab) -> bool {
    let before = *settings;
    match tab {
        // Fullscreen stays: a window jumping around is never what "defaults" is asked for.
        Tab::Graphics => {
            settings.graphics = GraphicsSettings {
                fullscreen: before.graphics.fullscreen,
                ..Default::default()
            }
        }
        Tab::Audio => settings.audio = AudioSettings::default(),
        Tab::Controls => settings.controls = ControlSettings::default(),
        Tab::Gameplay => settings.gameplay = GameplaySettings::default(),
        Tab::Language => {}
    }
    *settings != before
}

const ROW: f32 = 58.0;
const SECTION_ROW: f32 = 62.0;
const LIST: f32 = 940.0;
const HELP: f32 = 450.0;
const HOLD: f32 = 0.7;

fn height(row: Row) -> f32 {
    match row {
        Row::Section(_) => SECTION_ROW,
        Row::BindingHeader => 76.0,
        _ => ROW,
    }
}

pub struct Options {
    pub tab: Tab,
    /// Index into the rows of the tab; `None` while the tab bar itself is focused.
    focus: Option<usize>,
    scroll: Scroll,
    /// Seconds since the tab was opened and the side it came from.
    tab_age: f32,
    side: f32,
    dragging: Option<Opt>,
    hold: f32,
    hold_spent: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            tab: Tab::Graphics,
            focus: first(Tab::Graphics),
            scroll: Scroll::default(),
            tab_age: 0.0,
            side: 0.0,
            dragging: None,
            hold: 0.0,
            hold_spent: false,
        }
    }
}

fn focusable(row: Row) -> bool {
    !matches!(row, Row::Section(_) | Row::BindingHeader)
}

fn first(tab: Tab) -> Option<usize> {
    rows(tab).iter().position(|r| focusable(*r))
}

/// Next focusable row in a direction; `None` past the ends.
fn neighbour(tab: Tab, from: usize, step: i32) -> Option<usize> {
    let rows = rows(tab);
    let mut at = from as i32 + step;
    while let Some(row) = usize::try_from(at).ok().and_then(|i| rows.get(i)) {
        if focusable(*row) {
            return Some(at as usize);
        }
        at += step;
    }
    None
}

impl Options {
    pub fn enter(&mut self) {
        *self = Self::default();
    }

    pub fn open_tab(&mut self, tab: Tab) {
        let index = |t: Tab| position(&Tab::ALL, &t) as f32;
        self.side = (index(tab) - index(self.tab)).signum();
        self.tab = tab;
        self.focus = first(tab);
        self.scroll.reset();
        self.tab_age = 0.0;
        self.dragging = None;
    }

    fn switch(&mut self, cx: &mut Cx<'_>, step: i32) {
        let count = Tab::ALL.len() as i32;
        let index = (position(&Tab::ALL, &self.tab) as i32 + step).rem_euclid(count);
        let bar = self.focus.is_none();
        self.open_tab(Tab::ALL[index as usize]);
        self.side = step as f32;
        if bar {
            self.focus = None;
        }
        cx.sound(UiSound::Move);
    }

    /// Returns true when the player leaves.
    pub fn run(&mut self, cx: &mut Cx<'_>, settings: &mut Settings) -> bool {
        if self.tab == Tab::Language && self.tab_age == 0.0 && self.focus.is_some() {
            let current = |r: &Row| matches!(r, Row::Language(l, _) if *l == settings.language);
            self.focus = rows(self.tab).iter().position(current);
        }
        let size = cx.canvas.size;
        let open = stagger(cx.age, 0);
        let saved = cx.canvas.push(Vec2::ZERO, open);
        veil(cx.canvas, 0.66);
        cx.canvas.pop(saved);

        let content = (LIST + 60.0 + HELP).min(size.x - 160.0);
        let left = (size.x - content) * 0.5;
        let shift = cx.parallax * Vec2::new(-4.0, -3.0);
        let saved = cx.canvas.push(shift, 1.0);
        heading(cx, "title.options", Vec2::new(left, 104.0), 460.0);
        self.tabs(cx, Vec2::new(left, 206.0));

        let view = Rect::new(left - 20.0, 250.0, LIST + 40.0, size.y - 250.0 - 116.0);
        self.navigate(cx, settings, view.size().y);
        self.list(cx, settings, view);
        self.help(
            cx,
            settings,
            Rect::new(left + content - HELP, 270.0, HELP, 420.0),
        );
        let back = self.footer(cx, settings, Vec2::new(left + content, size.y - 58.0));
        cx.canvas.pop(saved);
        self.tab_age += cx.dt;
        back
    }

    fn navigate(&mut self, cx: &mut Cx<'_>, settings: &mut Settings, view: f32) {
        if cx.intent.previous_tab {
            self.switch(cx, -1);
        } else if cx.intent.next_tab {
            self.switch(cx, 1);
        }
        let Some(focus) = self.focus else {
            if cx.intent.left || cx.intent.right {
                self.switch(cx, if cx.intent.left { -1 } else { 1 });
            }
            if cx.intent.down || cx.intent.accept {
                self.focus = first(self.tab);
                cx.sound(UiSound::Move);
            }
            return;
        };
        let moved = match (cx.intent.up, cx.intent.down) {
            (true, false) => Some(neighbour(self.tab, focus, -1)),
            (false, true) => neighbour(self.tab, focus, 1).map(Some),
            _ => None,
        };
        if let Some(target) = moved {
            self.focus = target;
            let at = target.unwrap_or_default();
            let top: f32 = rows(self.tab)[..at].iter().map(|r| height(*r)).sum();
            self.scroll.reveal(top, top + ROW, view, 74.0);
            cx.sound(UiSound::Move);
            return;
        }
        let request = if cx.intent.accept {
            Change::Cycle
        } else if cx.intent.left {
            Change::Step(-1)
        } else if cx.intent.right {
            Change::Step(1)
        } else {
            return;
        };
        self.apply(cx, settings, rows(self.tab)[focus], request);
    }

    fn apply(&mut self, cx: &mut Cx<'_>, settings: &mut Settings, row: Row, request: Change) {
        let (changed, sound) = match row {
            Row::Option(opt, _) => {
                let slider = matches!(field(settings, opt), Field::Slider { .. });
                let sound = if slider {
                    UiSound::Slider
                } else {
                    UiSound::Toggle
                };
                (change(settings, opt, request), sound)
            }
            Row::Language(language, _) if request == Change::Cycle => {
                let changed = settings.language != language;
                settings.language = language;
                (changed, UiSound::Accept)
            }
            _ => return,
        };
        if changed {
            cx.sound(sound);
            cx.out.push(UiCommand::SettingsChanged);
        }
    }

    fn tabs(&mut self, cx: &mut Cx<'_>, at: Vec2) {
        let open = stagger(cx.age, 1);
        let saved = cx.canvas.push(Vec2::new(0.0, lerp(14.0, 0.0, open)), open);
        let [previous, next] = tab_glyphs(cx.device);
        let mut x = at.x;
        let mut clicked = None;
        let w = glyphs::width(cx.canvas, previous, cx.device, 32.0);
        glyphs::draw(
            cx.canvas,
            previous,
            cx.device,
            Vec2::new(x + w * 0.5, at.y),
            32.0,
        );
        x += w + 34.0;
        for (i, tab) in Tab::ALL.into_iter().enumerate() {
            let label = cx.text.get(tab.key());
            let width = cx.canvas.measure(label, TAB);
            let middle = Vec2::new(x + width * 0.5, at.y);
            let hit = Rect::centered(middle, Vec2::new(width + 44.0, 56.0));
            let hovered = cx.hover(hit);
            if hovered && cx.intent.click && tab != self.tab {
                clicked = Some(tab);
            }
            let on = cx.spring(("tab", i as u32), self.tab == tab, Feel::SNAP);
            let glow = cx.spring(("tab hover", i as u32), hovered, Feel::SNAP);
            let ink = SILVER.fade(0.8).mix(PEARL, on.max(glow * 0.7));
            cx.canvas.text(label, TAB, middle, Align::Center, ink);
            let line = Vec2::new(middle.x, at.y + 25.0);
            let bar = self.focus.is_none() && self.tab == tab;
            let reach = Vec2::new(
                (width * 0.5 + 12.0) * on.max(0.0),
                if bar { 2.6 } else { 1.7 },
            );
            let color = if bar { AETHER_PALE } else { AETHER };
            cx.canvas.add(Shape::diamond(line, reach).fill(color));
            cx.canvas
                .add(Shape::diamond(line, Vec2::splat(5.0 * on.max(0.0))).fill(PEARL));
            x += width + 48.0;
        }
        x -= 14.0;
        let w = glyphs::width(cx.canvas, next, cx.device, 32.0);
        glyphs::draw(
            cx.canvas,
            next,
            cx.device,
            Vec2::new(x + w * 0.5, at.y),
            32.0,
        );
        cx.canvas.pop(saved);
        if let Some(tab) = clicked {
            self.open_tab(tab);
            cx.sound(UiSound::Move);
        }
    }

    fn list(&mut self, cx: &mut Cx<'_>, settings: &mut Settings, view: Rect) {
        let rows = rows(self.tab);
        let content: f32 = rows.iter().map(|r| height(*r)).sum::<f32>() + 12.0;
        if cx.hover(view) {
            self.scroll.target -= cx.intent.wheel * ROW * 1.5;
        }
        let offset = self.scroll.step(content, view.size().y, cx.dt);
        let clip = cx.canvas.push_clip(view, 26.0);
        let left = view.min.x + 20.0;
        let mut y = view.min.y + 6.0 - offset;
        let mut act = None;
        for (i, row) in rows.iter().enumerate() {
            let h = height(*row);
            let area = Rect::new(left, y, LIST, h);
            y += h;
            if area.max.y < view.min.y || area.min.y > view.max.y {
                continue;
            }
            let age = self.tab_age.min((cx.age - 0.12).max(0.0));
            let enter = stagger(age, i.min(14));
            let from = if self.side == 0.0 {
                Vec2::new(0.0, 22.0)
            } else {
                Vec2::new(40.0 * self.side, 0.0)
            };
            let saved = cx.canvas.push(from * (1.0 - enter), enter);
            if focusable(*row) && self.dragging.is_none() && cx.hover(area) {
                if cx.intent.moved && self.focus != Some(i) {
                    self.focus = Some(i);
                    cx.sound(UiSound::Move);
                }
                if cx.intent.click {
                    self.focus = Some(i);
                    act = self.clicked(cx, settings, *row, area);
                }
            }
            let id = (self.tab as u32) << 8 | i as u32;
            let on = cx
                .spring(("row", id), self.focus == Some(i), Feel::SNAP)
                .max(0.0);
            draw_row(cx, settings, *row, area, on, id);
            cx.canvas.pop(saved);
        }
        cx.canvas.pop(clip);
        let bar = Rect::new(
            view.max.x - 4.0,
            view.min.y + 20.0,
            4.0,
            view.size().y - 40.0,
        );
        scrollbar(cx.canvas, bar, offset, content);

        if let Some((row, request)) = act {
            self.apply(cx, settings, row, request);
        }
        if let Some(opt) = self.dragging {
            let track = slider_track(Rect::new(left, 0.0, LIST, ROW));
            let t = (cx.intent.cursor.x - cx.parallax.x * -4.0 - track.min.x) / track.size().x;
            self.apply(
                cx,
                settings,
                Row::Option(opt, ""),
                Change::Fraction(t.clamp(0.0, 1.0)),
            );
            if !cx.intent.down_button {
                self.dragging = None;
            }
        }
    }

    /// What a click on `row` asks for.
    fn clicked(
        &mut self,
        cx: &Cx<'_>,
        settings: &mut Settings,
        row: Row,
        area: Rect,
    ) -> Option<(Row, Change)> {
        let Row::Option(opt, _) = row else {
            return Some((row, Change::Cycle));
        };
        let x = cx.intent.cursor.x - cx.canvas.visible(area).min.x + area.min.x;
        match field(settings, opt) {
            Field::Toggle(_) => Some((row, Change::Cycle)),
            Field::Slider { .. } => {
                if x > slider_track(area).min.x - 24.0 {
                    self.dragging = Some(opt);
                }
                None
            }
            Field::Choice { .. } => {
                let control = control_area(area);
                (x > control.min.x).then(|| {
                    (
                        row,
                        Change::Step(if x < control.center().x { -1 } else { 1 }),
                    )
                })
            }
        }
    }

    fn help(&mut self, cx: &mut Cx<'_>, settings: &mut Settings, area: Rect) {
        let Some(row) = self.focus.map(|i| rows(self.tab)[i]) else {
            return;
        };
        let (key, values) = match row {
            Row::Option(opt, key) => {
                let list: Option<&[&str]> = match opt {
                    Opt::Hints => Some(HINT_HELP),
                    Opt::Reflections => Some(REFLECTION_HELP),
                    _ => None,
                };
                let values = match (list, field(settings, opt)) {
                    (Some(help), Field::Choice { index, keys, .. }) => Some((keys, help, index)),
                    _ => None,
                };
                (key, values)
            }
            Row::Language(_, _) => ("options.language", None),
            Row::Binding(Bound::Button(Buttons::SWORD | Buttons::PISTOLS), _) => {
                ("bind.style", None)
            }
            Row::Binding(Bound::Button(Buttons::PARRY | Buttons::ALT_PARRY), key) => (key, None),
            Row::Binding(..) => ("options.bindings", None),
            _ => return,
        };
        let open = stagger(cx.age, 4);
        let saved = cx.canvas.push(Vec2::new(lerp(36.0, 0.0, open), 0.0), open);
        let inner = area.size().x - 72.0;
        let x = area.min.x + 36.0;
        let title = cx.canvas.layout(cx.text.get(key), MENU, inner);
        let help_key = format!("{key}.help");
        let body = cx.canvas.layout(cx.text.get(&help_key), TEXT, inner);

        // Measure first: the panel is only as tall as what it says.
        let mut blocks = Vec::new();
        let mut total = 40.0 + title.height + 34.0 + body.height + 36.0;
        if let Some((names, helps, _)) = values {
            total += 10.0;
            for (name, help) in names.iter().zip(helps) {
                let help = cx
                    .canvas
                    .layout(cx.text.get(help), SMALL.leading(1.45), inner - 26.0);
                total += 34.0 + help.height + 16.0;
                blocks.push((*name, help));
            }
        }
        let panel = cx
            .springs
            .step(("help height", 0), total, Feel::SNAP, cx.dt);
        let panel = Rect::new(area.min.x, area.min.y, area.size().x, panel);
        cx.canvas.add(
            Shape::cut(panel, 28.0, [0.0, 1.0, 0.0, 1.0])
                .fill(PEARL.fade(0.055))
                .border(1.2, SILVER.fade(0.28)),
        );
        let clip = cx.canvas.push_clip(panel, 0.0);
        let mut y = area.min.y + 40.0;
        cx.canvas
            .block(&title, Vec2::new(x, y), Align::Left, PEARL.into(), |_| {
                (Vec2::ZERO, 1.0)
            });
        y += title.height + 14.0;
        cx.canvas
            .hairline(Vec2::new(x, y), inner, 1.0, GOLD, GOLD.fade(0.0));
        y += 20.0;
        cx.canvas
            .block(&body, Vec2::new(x, y), Align::Left, SILVER.into(), |_| {
                (Vec2::ZERO, 1.0)
            });
        y += body.height + 18.0;
        let current = values.map(|(_, _, index)| index);
        for (i, (name, help)) in blocks.iter().enumerate() {
            let on = cx
                .spring(("help value", i as u32), current == Some(i), Feel::SNAP)
                .max(0.0);
            let mark = Vec2::new(x + 6.0, y + 17.0);
            cx.canvas.add(
                Shape::diamond(mark, Vec2::splat(5.0 + 2.0 * on))
                    .fill(AETHER.fade(on))
                    .border(1.2, SILVER.fade(0.6).mix(AETHER_PALE, on)),
            );
            let ink = SILVER.fade(0.85).mix(PEARL, on);
            let label = cx.text.get(name);
            cx.canvas.text(
                label,
                VALUE,
                Vec2::new(x + 26.0, y + 17.0),
                Align::Left,
                ink,
            );
            y += 34.0;
            let ink = MUTED.mix(SILVER, on);
            cx.canvas.block(
                help,
                Vec2::new(x + 26.0, y),
                Align::Left,
                ink.into(),
                |_| (Vec2::ZERO, 1.0),
            );
            y += help.height + 16.0;
        }
        cx.canvas.pop(clip);
        cx.canvas.pop(saved);
    }

    fn footer(&mut self, cx: &mut Cx<'_>, settings: &mut Settings, right: Vec2) -> bool {
        let resettable = self.tab != Tab::Language;
        let mut list = vec![
            if resettable {
                Hint::Adjust
            } else {
                Hint::Select
            },
            Hint::Back,
        ];
        if resettable {
            list.insert(0, Hint::Defaults(self.hold / HOLD));
        }
        let pressed = hints(cx, right, &list);
        let holding = resettable && (cx.intent.hold || matches!(pressed, Some(Hint::Defaults(_))));
        if !holding {
            self.hold = 0.0;
            self.hold_spent = false;
        } else if !self.hold_spent {
            self.hold += cx.dt;
            if self.hold >= HOLD {
                self.hold = 0.0;
                self.hold_spent = true;
                cx.sound(UiSound::Accept);
                if restore_defaults(settings, self.tab) {
                    cx.out.push(UiCommand::SettingsChanged);
                }
            }
        }
        cx.intent.back || (pressed == Some(Hint::Back) && cx.intent.click)
    }
}

/// Right part of a row, where its value is drawn.
fn control_area(row: Rect) -> Rect {
    Rect {
        min: Vec2::new(row.max.x - 380.0, row.min.y),
        max: Vec2::new(row.max.x - 22.0, row.max.y),
    }
}

fn slider_track(row: Rect) -> Rect {
    let area = control_area(row);
    Rect {
        min: area.min + Vec2::new(12.0, 0.0),
        max: area.max - Vec2::new(112.0, 0.0),
    }
}

fn draw_row(cx: &mut Cx<'_>, settings: &mut Settings, row: Row, area: Rect, on: f32, id: u32) {
    let middle = area.center().y;
    let label_at = Vec2::new(area.min.x + 30.0 + 8.0 * on, middle);
    match row {
        Row::Section(key) => {
            let at = Vec2::new(area.min.x + 2.0, area.max.y - 20.0);
            let label = cx.text.get(key);
            let width = cx.canvas.text(label, SECTION, at, Align::Left, GOLD);
            let from = Vec2::new(at.x + width + 22.0, at.y);
            let length = area.max.x - from.x - 22.0;
            cx.canvas
                .hairline(from, length, 1.0, SILVER.fade(0.35), SILVER.fade(0.0));
            return;
        }
        Row::BindingHeader => {
            let at = Vec2::new(area.min.x + 2.0, area.max.y - 24.0);
            cx.canvas.text(
                cx.text.get("options.section.bindings"),
                SECTION,
                at,
                Align::Left,
                GOLD,
            );
            for (key, x) in binding_columns(area)
                .into_iter()
                .zip(["bind.keyboard", "bind.pad"])
                .map(|(x, k)| (k, x))
            {
                let label = cx.text.get(key);
                cx.canvas.text(
                    label,
                    SECTION.tracking(0.06),
                    Vec2::new(x, at.y),
                    Align::Center,
                    MUTED,
                );
            }
            cx.canvas.hairline(
                Vec2::new(area.min.x, area.max.y - 4.0),
                LIST,
                1.0,
                SILVER.fade(0.3),
                SILVER.fade(0.1),
            );
            return;
        }
        _ => {}
    }
    let bar = Rect {
        min: area.min + Vec2::new(0.0, 3.0),
        max: area.max - Vec2::new(0.0, 3.0),
    };
    if on > 0.01 {
        cx.canvas.add(
            Shape::cut(bar, 14.0, [1.0, 0.0, 1.0, 0.0])
                .gradient(AETHER.fade(0.26 * on), AETHER.fade(0.07 * on), Vec2::X)
                .border(1.2, AETHER_PALE.fade(0.45 * on)),
        );
    }
    let ink = SILVER.fade(0.92).mix(PEARL, on);
    match row {
        Row::Option(opt, key) => {
            cx.canvas
                .text(cx.text.get(key), LABEL, label_at, Align::Left, ink);
            draw_field(cx, field(settings, opt), area, ink, on, id);
        }
        Row::Language(language, key) => {
            let current = cx
                .spring(("language", id), settings.language == language, Feel::SNAP)
                .max(0.0);
            cx.canvas
                .text(cx.text.get(key), LABEL, label_at, Align::Left, ink);
            let mark = Vec2::new(area.max.x - 48.0, middle);
            cx.canvas.add(
                Shape::diamond(mark, Vec2::splat(11.0))
                    .border(1.6, SILVER.mix(AETHER_PALE, current)),
            );
            cx.canvas
                .add(Shape::diamond(mark, Vec2::splat(7.0 * current)).fill(AETHER));
        }
        Row::Binding(bound, key) => {
            cx.canvas
                .text(cx.text.get(key), LABEL, label_at, Align::Left, ink);
            for (x, device) in binding_columns(area)
                .into_iter()
                .zip([InputDevice::KeyboardMouse, cx.pad])
            {
                let (glyph, h) = match bound {
                    Bound::Move if device == InputDevice::KeyboardMouse => (Glyph::Move, 29.0),
                    Bound::Move => (Glyph::Move, 42.0),
                    Bound::Look => (Glyph::Look, 42.0),
                    Bound::Special(i) => {
                        let keys = super::talents::binding(device, i);
                        cx.canvas.text_fit(
                            keys,
                            VALUE,
                            Vec2::new(x, middle),
                            Align::Center,
                            ink,
                            198.0,
                        );
                        continue;
                    }
                    Bound::Button(button) => (glyphs::for_button(button, device), 38.0),
                };
                glyphs::draw(cx.canvas, glyph, device, Vec2::new(x, middle), h);
            }
        }
        Row::Section(_) | Row::BindingHeader => {}
    }
}

fn binding_columns(area: Rect) -> [f32; 2] {
    [area.max.x - 340.0, area.max.x - 118.0]
}

fn draw_field(
    cx: &mut Cx<'_>,
    field: Field<'_>,
    area: Rect,
    ink: crate::draw::Color,
    on: f32,
    id: u32,
) {
    let control = control_area(area);
    let middle = control.center();
    match field {
        Field::Toggle(value) => {
            let t = cx.spring(("toggle", id), *value, Feel::SNAP);
            let size = Vec2::new(58.0, 26.0);
            let pill = Rect::centered(Vec2::new(control.max.x - size.x * 0.5, middle.y), size);
            let glow = t.clamp(0.0, 1.0);
            cx.canvas.add(
                Shape::cut(pill, 9.0, [1.0, 0.0, 1.0, 0.0])
                    .fill(INK.fade(0.5).mix(AETHER.fade(0.55), glow))
                    .border(1.4, SILVER.fade(0.6).mix(AETHER_PALE, glow)),
            );
            let knob = Vec2::new(lerp(pill.min.x + 15.0, pill.max.x - 15.0, t), middle.y);
            cx.canvas
                .add(Shape::diamond(knob, Vec2::splat(9.0)).fill(SILVER.mix(PEARL, glow)));
            let label = cx.text.get(if *value { "ui.on" } else { "ui.off" });
            let at = Vec2::new(pill.min.x - 20.0, middle.y);
            let ink = if *value { ink } else { MUTED.mix(SILVER, on) };
            cx.canvas.text(label, VALUE, at, Align::Right, ink);
        }
        Field::Slider {
            value,
            from,
            to,
            unit,
            ..
        } => {
            let track = slider_track(area);
            let t = (*value - from) / (to - from);
            let t = cx
                .springs
                .step(("slider", id), t, Feel::SNAP, cx.dt)
                .clamp(0.0, 1.0);
            let start = Vec2::new(track.min.x, middle.y);
            let end = Vec2::new(track.max.x, middle.y);
            let knob = start.lerp(end, t);
            cx.canvas
                .add(Shape::line(start, end, 4.0).fill(SILVER.fade(0.24)));
            cx.canvas.add(Shape::line(start, knob, 4.0).gradient(
                AETHER.fade(0.75),
                AETHER_PALE,
                Vec2::X,
            ));
            let radius = 9.0 + 2.5 * on;
            cx.canvas.add(
                Shape::diamond(knob, Vec2::splat(radius))
                    .fill(PEARL)
                    .border(2.0, AETHER.fade(on)),
            );
            let number = match unit {
                Unit::Percent => format!("{:.0} %", *value * 100.0),
                Unit::Metres => format!("{value:.0} m"),
                Unit::Extra if *value < 1.001 => cx.text.get("ui.normal").to_owned(),
                Unit::Extra => format!("+{:.0} %", (*value - 1.0) * 100.0),
                Unit::Factor => format!("{value:.1}"),
            };
            cx.canvas.text(
                &number,
                VALUE,
                control.max.with_y(middle.y),
                Align::Right,
                ink,
            );
        }
        Field::Choice { index, keys, .. } => {
            let count = keys.len();
            let label = cx.text.get(keys[index]);
            let center = Vec2::new(middle.x, middle.y - 5.0);
            cx.canvas.text_fit(
                label,
                VALUE,
                center,
                Align::Center,
                ink,
                control.size().x - 74.0,
            );
            for (side, end) in [(-1.0, index == 0), (1.0, index + 1 >= count)] {
                let at = Vec2::new(middle.x + side * (control.size().x * 0.5 - 12.0), middle.y);
                let alpha = if end { 0.22 } else { 0.55 + 0.45 * on };
                glyphs::chevron(
                    cx.canvas,
                    at,
                    Vec2::new(side, 0.0),
                    8.0,
                    2.4,
                    PEARL.fade(alpha),
                );
            }
            let gap = 17.0;
            let slide = cx
                .springs
                .step(("choice", id), index as f32, Feel::SNAP, cx.dt);
            let origin = middle.x - gap * (count as f32 - 1.0) * 0.5;
            for i in 0..count {
                let near = (1.0 - (slide - i as f32).abs()).clamp(0.0, 1.0);
                let at = Vec2::new(origin + gap * i as f32, middle.y + 17.0);
                let size = Vec2::new(lerp(3.0, 7.0, near), lerp(3.0, 3.6, near));
                cx.canvas
                    .add(Shape::diamond(at, size).fill(SILVER.fade(0.4).mix(AETHER, near)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_a_detail_makes_the_preset_custom_and_back() {
        let mut settings = Settings::default();
        assert_eq!(settings.graphics.preset, Preset::High);
        assert!(change(&mut settings, Opt::Bloom, Change::Cycle));
        assert_eq!(settings.graphics.preset, Preset::Custom);
        assert!(change(&mut settings, Opt::Bloom, Change::Cycle));
        assert_eq!(settings.graphics.preset, Preset::High);
    }

    #[test]
    fn display_options_do_not_touch_the_preset() {
        let mut settings = Settings::default();
        assert!(change(&mut settings, Opt::Fullscreen, Change::Cycle));
        assert!(change(&mut settings, Opt::Vsync, Change::Cycle));
        assert_eq!(settings.graphics.preset, Preset::High);
        change(&mut settings, Opt::Shadows, Change::Step(1));
        assert_eq!(settings.graphics.preset, Preset::Custom);
        // The opposite direction too: display options survive choosing a preset.
        change(&mut settings, Opt::Preset, Change::Step(-1));
        assert_eq!(settings.graphics.preset, Preset::Ultra);
        assert!(settings.graphics.fullscreen && !settings.graphics.vsync);
    }

    #[test]
    fn steps_stop_at_the_ends_and_stay_on_the_grid() {
        let mut settings = Settings::default();
        for _ in 0..50 {
            change(&mut settings, Opt::RenderScale, Change::Step(-1));
        }
        assert!((settings.graphics.render_scale - 0.5).abs() < 1e-4);
        change(&mut settings, Opt::RenderScale, Change::Fraction(0.333));
        let steps = (settings.graphics.render_scale - 0.5) / 0.05;
        assert!((steps - steps.round()).abs() < 1e-3);
        for _ in 0..10 {
            change(&mut settings, Opt::Water, Change::Step(1));
        }
        assert_eq!(settings.graphics.water, Quality::Ultra);
        assert!(!change(&mut settings, Opt::Water, Change::Step(1)));
    }

    #[test]
    fn accept_goes_round_the_choices() {
        let mut settings = Settings::default();
        let start = settings.gameplay.hints;
        for _ in 0..3 {
            assert!(change(&mut settings, Opt::Hints, Change::Cycle));
        }
        assert_eq!(settings.gameplay.hints, start);
    }

    #[test]
    fn silvers_voice_can_be_muted_without_changing_other_effects() {
        let mut settings = Settings::default();
        let original = settings.audio;
        assert!(change(&mut settings, Opt::Voice, Change::Fraction(0.0)));
        assert_eq!(
            settings.audio,
            AudioSettings {
                voice: 0.0,
                ..original
            }
        );
        assert!(restore_defaults(&mut settings, Tab::Audio));
        assert_eq!(settings.audio, original);
    }

    #[test]
    fn defaults_only_touch_their_tab() {
        let mut settings = Settings::default();
        settings.audio.music = 0.1;
        settings.controls.invert_y = true;
        assert!(restore_defaults(&mut settings, Tab::Audio));
        assert_eq!(settings.audio, AudioSettings::default());
        assert!(settings.controls.invert_y);
    }

    #[test]
    fn every_option_is_explained() {
        let text = slm_core::i18n::Localizer::load(Language::English).unwrap();
        for row in Tab::ALL.into_iter().flat_map(rows) {
            if let Row::Option(_, key) = row {
                let help = format!("{key}.help");
                assert_ne!(text.get(&help), help, "missing text");
            }
        }
    }

    /// The screen without a window or a GPU.
    struct Bench {
        options: Options,
        settings: Settings,
        canvas: crate::draw::Canvas,
        springs: crate::anim::Springs,
        text: slm_core::i18n::Localizer,
        age: f32,
    }

    impl Bench {
        fn new(tab: Tab) -> Self {
            let mut options = Options::default();
            options.open_tab(tab);
            let fonts = crate::text::FontSet::load().unwrap();
            Self {
                options,
                settings: Settings::default(),
                canvas: crate::draw::Canvas::new(fonts),
                springs: Default::default(),
                text: slm_core::i18n::Localizer::load(Language::English).unwrap(),
                age: 1.0,
            }
        }

        fn frame(&mut self, intent: crate::nav::Intent) -> Vec<UiCommand> {
            let mut out = Vec::new();
            self.canvas.begin((1920, 1080));
            let mut cx = Cx {
                canvas: &mut self.canvas,
                text: &self.text,
                springs: &mut self.springs,
                out: &mut out,
                intent,
                device: InputDevice::KeyboardMouse,
                pad: InputDevice::XboxPad,
                age: self.age,
                time: self.age,
                dt: 1.0 / 60.0,
                parallax: Vec2::ZERO,
                logo_aspect: 1.5,
            };
            self.options.run(&mut cx, &mut self.settings);
            self.age += 1.0 / 60.0;
            out
        }
    }

    #[test]
    fn sliders_follow_the_mouse_until_it_is_released() {
        use crate::nav::Intent;
        let mut bench = Bench::new(Tab::Audio);
        let left = (1920.0 - (LIST + 60.0 + HELP)) * 0.5;
        let row = Rect::new(left, 250.0 + 6.0 + SECTION_ROW, LIST, ROW);
        let track = slider_track(row);
        let at = |t: f32| Vec2::new(track.min.x + track.size().x * t, row.center().y);
        for _ in 0..90 {
            bench.frame(Intent::default());
        }
        let press = Intent {
            cursor: at(0.5),
            moved: true,
            click: true,
            down_button: true,
            ..Default::default()
        };
        let out = bench.frame(press);
        assert!((bench.settings.audio.master - 0.5).abs() < 1e-3);
        assert!(out.contains(&UiCommand::SettingsChanged));
        // Leaving the row while dragging does not matter.
        let far = Vec2::new(at(1.0).x + 200.0, 900.0);
        bench.frame(Intent {
            cursor: far,
            moved: true,
            down_button: true,
            ..Default::default()
        });
        assert_eq!(bench.settings.audio.master, 1.0);
        bench.frame(Intent {
            cursor: far,
            ..Default::default()
        });
        bench.frame(Intent {
            cursor: at(0.2),
            moved: true,
            ..Default::default()
        });
        assert_eq!(bench.settings.audio.master, 1.0);
    }

    #[test]
    fn holding_the_button_restores_defaults_once() {
        use crate::nav::Intent;
        let mut bench = Bench::new(Tab::Audio);
        bench.settings.audio.music = 0.1;
        let hold = || Intent {
            hold: true,
            ..Default::default()
        };
        bench.frame(hold());
        assert_eq!(bench.settings.audio.music, 0.1);
        let changes = (0..180)
            .flat_map(|_| bench.frame(hold()))
            .filter(|c| *c == UiCommand::SettingsChanged)
            .count();
        assert_eq!(changes, 1);
        assert_eq!(bench.settings.audio, AudioSettings::default());
    }

    #[test]
    fn the_language_tab_opens_on_the_current_one() {
        let mut bench = Bench::new(Tab::Language);
        bench.settings.language = Language::Japanese;
        bench.frame(Default::default());
        bench.frame(crate::nav::Intent {
            up: true,
            ..Default::default()
        });
        bench.frame(crate::nav::Intent {
            accept: true,
            ..Default::default()
        });
        assert_eq!(bench.settings.language, Language::Spanish);
    }

    #[test]
    fn focus_skips_section_titles() {
        for tab in Tab::ALL {
            let mut at = first(tab);
            let mut visited = 0;
            while let Some(i) = at {
                assert!(focusable(rows(tab)[i]));
                visited += 1;
                at = neighbour(tab, i, 1);
            }
            assert_eq!(visited, rows(tab).iter().filter(|r| focusable(**r)).count());
        }
    }
}
