//! Shared pieces of the menus.

use glam::Vec2;
use slm_core::audio::UiSound;
use slm_core::i18n::Localizer;
use slm_core::input::{Buttons, InputDevice};

use crate::UiCommand;
use crate::anim::{Feel, Springs, lerp, stagger};
use crate::draw::{Align, Canvas, Color, Ink, Rect, Shape};
use crate::glyphs::{self, Glyph};
use crate::nav::Intent;
use crate::text::Style;
use crate::theme::*;

/// Everything a screen needs for one frame.
pub struct Cx<'a> {
    pub canvas: &'a mut Canvas,
    pub text: &'a Localizer,
    pub springs: &'a mut Springs,
    pub out: &'a mut Vec<UiCommand>,
    /// Empty while the screen is not accepting input.
    pub intent: Intent,
    pub device: InputDevice,
    /// Last pad family seen, for tables that show pad glyphs while the keyboard is in use.
    pub pad: InputDevice,
    /// Seconds since this screen opened.
    pub age: f32,
    pub time: f32,
    pub dt: f32,
    /// -1..1, follows pointer and right stick with a delay.
    pub parallax: Vec2,
    pub logo_aspect: f32,
}

impl Cx<'_> {
    pub fn sound(&mut self, sound: UiSound) {
        self.out.push(UiCommand::Sound(sound));
    }

    /// The pointer is over `rect`; only the mouse can hover.
    pub fn hover(&self, rect: Rect) -> bool {
        self.device == InputDevice::KeyboardMouse
            && self.canvas.visible(rect).contains(self.intent.cursor)
    }

    pub fn spring(&mut self, id: (&'static str, u32), target: bool, feel: Feel) -> f32 {
        self.springs
            .step(id, f32::from(u8::from(target)), feel, self.dt)
    }
}

/// Blurred scene over the whole screen, tinted to keep pearl text readable on any background.
pub fn veil(canvas: &mut Canvas, tint: f32) {
    let screen = canvas.screen().grow(2.0);
    canvas.add(
        Shape::rect(screen)
            .gradient(GLASS.fade(tint), INK.fade(tint + 0.12), Vec2::Y)
            .frost(),
    );
}

/// Golden needle with a sparkle in the middle, taken from the logo.
pub fn ornament(canvas: &mut Canvas, center: Vec2, half_width: f32, open: f32) {
    let gap = 16.0 * open;
    for side in [-1.0, 1.0] {
        let reach = (half_width - gap) * open.max(0.0);
        let middle = center + Vec2::new(side * (gap + reach * 0.5), 0.0);
        canvas.add(Shape::diamond(middle, Vec2::new(reach * 0.5, 1.7)).fill(GOLD));
    }
    canvas.add(Shape::star(center, Vec2::splat(9.0 * open)).fill(PEARL));
}

pub fn heading(cx: &mut Cx<'_>, key: &str, at: Vec2, width: f32) {
    let open = stagger(cx.age, 0);
    let slide = Vec2::new(lerp(-24.0, 0.0, open), 0.0);
    let saved = cx.canvas.push(slide, open);
    let title = cx.text.get(key);
    cx.canvas
        .text(title, HEADING, at, Align::Left, Ink::from(PEARL).to(SILVER));
    let y = at.y + 44.0;
    cx.canvas.hairline(
        Vec2::new(at.x + 26.0, y),
        width * open,
        1.0,
        GOLD,
        GOLD.fade(0.0),
    );
    cx.canvas
        .add(Shape::star(Vec2::new(at.x + 9.0, y + 0.5), Vec2::splat(8.0)).fill(PEARL));
    cx.canvas.pop(saved);
}

/// Width of the longest entry of a menu.
pub fn widest(cx: &mut Cx<'_>, keys: &[&str]) -> f32 {
    keys.iter()
        .map(|key| cx.canvas.measure(cx.text.get(key), MENU))
        .fold(0.0, f32::max)
}

#[derive(Clone, Copy, PartialEq)]
pub enum MenuLook {
    /// Under the logo: centred, sparkles on both sides of the focused entry.
    Centered,
    /// In a side panel: aligned to the left with a sliding marker.
    Side,
}

/// Vertical list of actions.
pub struct Menu {
    id: &'static str,
    pub focus: usize,
    look: MenuLook,
}

impl Menu {
    pub const fn new(id: &'static str, look: MenuLook) -> Self {
        Self { id, focus: 0, look }
    }

    /// Draws the entries from `top` down and returns the one the player chose.
    pub fn run(
        &mut self,
        cx: &mut Cx<'_>,
        keys: &[&str],
        top: Vec2,
        delay: usize,
    ) -> Option<usize> {
        const ROW: f32 = 62.0;
        let count = keys.len();
        let before = self.focus;
        if cx.intent.up {
            self.focus = (self.focus + count - 1) % count;
        }
        if cx.intent.down {
            self.focus = (self.focus + 1) % count;
        }
        let mut chosen = cx.intent.accept.then_some(self.focus);
        let bar = (widest(cx, keys) + 90.0).max(420.0);
        for (i, key) in keys.iter().enumerate() {
            let open = stagger(cx.age, delay + i);
            let label = cx.text.get(key);
            let width = cx.canvas.measure(label, MENU);
            let middle = top + Vec2::new(0.0, ROW * (i as f32 + 0.5));
            let hit = match self.look {
                MenuLook::Centered => {
                    Rect::centered(middle, Vec2::new(width.max(200.0) + 120.0, ROW))
                }
                MenuLook::Side => Rect::new(middle.x - 30.0, middle.y - ROW * 0.5, bar, ROW),
            };
            if cx.hover(hit) {
                if cx.intent.moved {
                    self.focus = i;
                }
                if cx.intent.click {
                    self.focus = i;
                    chosen = Some(i);
                }
            }
            let on = cx.spring((self.id, i as u32), self.focus == i, Feel::SNAP);
            let ink = Ink::from(SILVER.fade(0.82).mix(PEARL, on))
                .to(SILVER.fade(0.82).mix(AETHER_PALE, on));
            let slide = lerp(26.0, 0.0, open);
            match self.look {
                MenuLook::Centered => {
                    let saved = cx.canvas.push(Vec2::new(0.0, slide), open);
                    let style = Style {
                        size: MENU.size * (1.0 + 0.06 * on),
                        ..MENU
                    };
                    cx.canvas
                        .text(label, style, middle, Align::Center, ink.halo(0.9));
                    marker(cx.canvas, middle, width * 0.53 + 40.0, on);
                    cx.canvas.pop(saved);
                }
                MenuLook::Side => {
                    let saved = cx.canvas.push(Vec2::new(-slide, 0.0), open);
                    let bar = Rect::new(middle.x - 30.0, middle.y - 25.0, bar, 50.0);
                    cx.canvas.add(Shape::rect(bar).gradient(
                        AETHER.fade(0.24 * on),
                        AETHER.fade(0.0),
                        Vec2::X,
                    ));
                    let mark = Vec2::new(middle.x - 30.0, middle.y);
                    cx.canvas
                        .add(Shape::diamond(mark, Vec2::new(5.0, 13.0) * on.max(0.0)).fill(PEARL));
                    let at = middle + Vec2::new(12.0 * on, 0.0);
                    cx.canvas.text(label, MENU, at, Align::Left, ink);
                    cx.canvas.pop(saved);
                }
            }
        }
        if self.focus != before {
            cx.sound(UiSound::Move);
        }
        chosen
    }
}

/// Sparkles that open on both sides of a centred entry.
fn marker(canvas: &mut Canvas, middle: Vec2, reach: f32, on: f32) {
    let on = on.max(0.0);
    for side in [-1.0, 1.0] {
        let at = middle + Vec2::new(side * lerp(reach * 0.72, reach, on), 0.0);
        canvas.add(Shape::star(at, Vec2::new(13.0, 13.0) * on).fill(PEARL));
        let needle = at + Vec2::new(side * 44.0 * on, 0.0);
        canvas.add(Shape::diamond(needle, Vec2::new(28.0 * on, 1.5)).fill(GOLD.fade(on)));
    }
}

/// What the footer hints stand for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hint {
    Select,
    Back,
    Adjust,
    /// Must be held; carries the progress 0..1.
    Defaults(f32),
}

impl Hint {
    fn key(self) -> &'static str {
        match self {
            Hint::Select => "ui.hint.select",
            Hint::Back => "ui.hint.back",
            Hint::Adjust => "ui.hint.adjust",
            Hint::Defaults(_) => "ui.hint.defaults",
        }
    }

    fn glyphs(self, device: InputDevice) -> Vec<Glyph> {
        use slm_core::settings::Physical::*;
        let keyboard = device == InputDevice::KeyboardMouse;
        match self {
            Hint::Select => vec![glyphs::accept(device)],
            Hint::Back => vec![glyphs::back(device)],
            Hint::Adjust if keyboard => vec![Glyph::Physical(Key("←")), Glyph::Physical(Key("→"))],
            Hint::Adjust => vec![Glyph::Physical(PadStickLeft)],
            Hint::Defaults(_) => vec![glyphs::for_button(Buttons::HEAVY, device)],
        }
    }
}

/// Controls that move to the previous and next tab.
pub fn tab_glyphs(device: InputDevice) -> [Glyph; 2] {
    let next = if device == InputDevice::KeyboardMouse {
        Buttons::INTERACT
    } else {
        Buttons::GRAPPLE
    };
    [
        glyphs::for_button(Buttons::ALT_PARRY, device),
        glyphs::for_button(next, device),
    ]
}

/// Row of control hints from the right edge `right` leftwards. Returns the one under a pressed
/// mouse button, so the row doubles as buttons.
pub fn hints(cx: &mut Cx<'_>, right: Vec2, hints: &[Hint]) -> Option<Hint> {
    const SIZE: f32 = 34.0;
    let mut pressed = None;
    let mut x = right.x;
    let open = stagger(cx.age, 6);
    let saved = cx.canvas.push(Vec2::new(0.0, lerp(16.0, 0.0, open)), open);
    for (i, hint) in hints.iter().enumerate().rev() {
        let label = cx.text.get(hint.key());
        let end = x;
        x -= cx.canvas.measure(label, SMALL);
        let label_x = x;
        x -= 12.0;
        let mut places = Vec::new();
        for glyph in hint.glyphs(cx.device).into_iter().rev() {
            let w = glyphs::width(cx.canvas, glyph, cx.device, SIZE);
            x -= w * 0.5;
            places.push((glyph, x));
            x -= w * 0.5 + 6.0;
        }
        x += 6.0;
        let hit = Rect {
            min: Vec2::new(x - 8.0, right.y - 26.0),
            max: Vec2::new(end + 8.0, right.y + 26.0),
        };
        let hovered = cx.hover(hit);
        if hovered && cx.intent.down_button {
            pressed = Some(*hint);
        }
        let on = cx.spring(("hint", i as u32), hovered, Feel::SNAP);
        cx.canvas.text(
            label,
            SMALL,
            Vec2::new(label_x, right.y),
            Align::Left,
            SILVER.mix(PEARL, on),
        );
        for (glyph, x) in places {
            glyphs::draw(cx.canvas, glyph, cx.device, Vec2::new(x, right.y), SIZE);
        }
        if let Hint::Defaults(progress) = hint
            && *progress > 0.0
        {
            let bar = Rect::new(
                label_x,
                right.y + 17.0,
                (end - label_x) * progress.min(1.0),
                2.0,
            );
            cx.canvas.add(Shape::rect(bar).fill(AETHER));
        }
        x -= 34.0;
    }
    cx.canvas.pop(saved);
    pressed
}

/// Smoothly scrolled column.
#[derive(Default)]
pub struct Scroll {
    pub target: f32,
    spring: crate::anim::Spring,
}

impl Scroll {
    /// Clamps the target to `content` minus `view` and returns the animated offset.
    pub fn step(&mut self, content: f32, view: f32, dt: f32) -> f32 {
        self.target = self.target.clamp(0.0, (content - view).max(0.0));
        self.spring.step(
            self.target,
            Feel {
                frequency: 3.4,
                damping: 1.0,
            },
            dt,
        )
    }

    /// Moves the target just enough to show `from..to` inside `view`, keeping some context.
    pub fn reveal(&mut self, from: f32, to: f32, view: f32, margin: f32) {
        self.target = self.target.min(from - margin).max(to + margin - view);
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Thin position indicator beside a scrolled column.
pub fn scrollbar(canvas: &mut Canvas, track: Rect, offset: f32, content: f32) {
    let view = track.size().y;
    if content <= view + 1.0 {
        return;
    }
    let x = track.center().x;
    let color = SILVER.fade(0.22);
    canvas.add(Shape::line(track.min.with_x(x), track.max.with_x(x), 2.0).fill(color));
    let length = view * view / content;
    let from = track.min.y + (view - length) * (offset / (content - view)).clamp(0.0, 1.0);
    let thumb = Shape::line(Vec2::new(x, from), Vec2::new(x, from + length), 4.0);
    canvas.add(thumb.fill(SILVER.fade(0.85)));
}

/// Soft dark area that keeps text readable without looking like a box.
pub fn pool(canvas: &mut Canvas, rect: Rect, blur: f32, color: Color) {
    let radius = rect.size().min_element() * 0.5;
    canvas.add(Shape::round(rect, radius).soft(blur).fill(color));
}
