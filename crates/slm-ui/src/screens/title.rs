//! Logo over the live scene, then the main menu.

use glam::Vec2;
use slm_core::audio::UiSound;
use slm_core::input::InputDevice;

use crate::anim::{Feel, Spring, lerp, smooth};
use crate::draw::{Align, Ink, Rect, Shape};
use crate::theme::*;
use crate::widgets::{Cx, Menu, MenuLook, pool};

pub struct Title {
    /// Age of the screen when the menu opened; `None` while waiting for the first press.
    opened: Option<f32>,
    /// The slow reveal only plays once per session.
    revealed: bool,
    menu: Menu,
    lift: Spring,
    reveal: f32,
    /// A prologue left half way can be continued.
    resumable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Continue,
    Begin,
    Options,
    Credits,
    Quit,
}

/// The first one is only there when there is something to continue.
const ENTRIES: [(&str, Choice); 5] = [
    ("title.continue", Choice::Continue),
    ("title.begin", Choice::Begin),
    ("title.options", Choice::Options),
    ("title.credits", Choice::Credits),
    ("title.quit", Choice::Quit),
];

impl Default for Title {
    fn default() -> Self {
        Self {
            opened: None,
            revealed: false,
            menu: Menu::new("title", MenuLook::Centered),
            lift: Spring::default(),
            reveal: 0.0,
            resumable: false,
        }
    }
}

impl Title {
    pub fn offer_continue(&mut self, available: bool) {
        if self.resumable != available {
            self.resumable = available;
            self.menu.focus = 0;
        }
    }

    pub fn enter(&mut self) {
        // Coming back from another screen goes straight to the menu.
        if self.revealed {
            self.opened = Some(0.0);
            self.lift = Spring::at(1.0);
        } else {
            self.reveal = 0.0;
        }
    }

    pub fn run(&mut self, cx: &mut Cx<'_>) -> Option<Choice> {
        let opened = self.opened.is_some();
        if self.revealed {
            self.reveal = 1.0;
        } else {
            self.reveal = (self.reveal + cx.dt / 3.2).min(1.0);
            if self.reveal >= 1.0 {
                self.revealed = true;
            }
        }
        let mut click_used = false;
        if !opened && cx.intent.any {
            self.revealed = true;
            self.opened = Some(cx.age);
            cx.sound(UiSound::Accept);
            click_used = true;
        }
        let lift = self.lift.step(
            f32::from(u8::from(self.opened.is_some())),
            Feel::ENTER,
            cx.dt,
        );

        let size = cx.canvas.size;
        let center = size.x * 0.5;
        // Only the lower half darkens, the character behind the logo stays bright.
        let floor = Rect::new(-2.0, size.y * 0.52, size.x + 4.0, size.y * 0.48 + 2.0);
        cx.canvas
            .add(Shape::rect(floor).gradient(INK.fade(0.0), INK.fade(0.7), Vec2::Y));

        let drift = cx.parallax * Vec2::new(-9.0, -6.0);
        let width = lerp(980.0, 800.0, lift);
        let logo = Vec2::new(center, size.y * lerp(0.44, 0.335, lift)) + drift;
        let halo = Rect::centered(logo, Vec2::new(width * 0.8, width * 0.34));
        pool(cx.canvas, halo, 190.0, INK.fade(0.42 * self.reveal));
        let eased = smooth(0.0, 1.0, self.reveal);
        let period = (cx.time / 8.0).fract();
        let aspect = cx.logo_aspect;
        cx.canvas
            .logo(logo, width, aspect, eased, (period * 3.4).min(1.0), 0.0);

        if !opened {
            let shown = smooth(2.4, 3.6, cx.age);
            let breath = 0.62 + 0.38 * (cx.time * 2.1).cos();
            let key = match cx.device {
                InputDevice::KeyboardMouse => "title.press_key",
                _ => "title.press_button",
            };
            let at = Vec2::new(center, size.y * 0.86) + drift * 0.4;
            let saved = cx.canvas.push(Vec2::ZERO, shown);
            let style = TEXT.tracking(0.12);
            let label = cx.text.get(key);
            let width = cx.canvas.text(
                label,
                style,
                at,
                Align::Center,
                Ink::from(PEARL.fade(breath)).halo(0.7),
            );
            for side in [-1.0, 1.0] {
                let x = side * (width * 0.5 + 64.0);
                cx.canvas.add(
                    Shape::diamond(at + Vec2::new(x, 0.0), Vec2::new(38.0, 1.5))
                        .fill(GOLD.fade(0.9)),
                );
            }
            cx.canvas.pop(saved);
            return None;
        }

        let behind = Rect::centered(Vec2::new(center, size.y * 0.76), Vec2::new(260.0, 230.0));
        pool(cx.canvas, behind, 230.0, INK.fade(0.62 * lift));

        // The menu staggers in from the moment it opened, not from the start of the screen.
        let age = cx.age;
        cx.age -= self.opened.unwrap_or_default();
        if click_used {
            cx.intent = Default::default();
        }
        let entries = &ENTRIES[usize::from(!self.resumable)..];
        let keys: Vec<&str> = entries.iter().map(|(key, _)| *key).collect();
        // One more entry needs its room above the footer.
        let start = if self.resumable { 0.61 } else { 0.645 };
        let top = Vec2::new(center, size.y * start) + drift * 0.4;
        let chosen = self.menu.run(cx, &keys, top, 1);
        let footer = smooth(0.3, 1.0, cx.age);
        cx.age = age;
        let legal = cx.text.get("title.copyright");
        let at = Vec2::new(center, size.y - 48.0);
        cx.canvas.text(
            legal,
            SMALL,
            at,
            Align::Center,
            Ink::from(MUTED.fade(0.75 * footer)).halo(0.5),
        );
        chosen.map(|i| entries[i].1)
    }
}
