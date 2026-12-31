//! Side panel over the frozen scene.

use glam::Vec2;

use crate::anim::{lerp, stagger};
use crate::draw::{Rect, Shape};
use crate::theme::*;
use crate::widgets::{Cx, Hint, Menu, MenuLook, heading, hints, widest};

pub struct Pause {
    menu: Menu,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Resume,
    Talents,
    Restart,
    Options,
    Title,
    Quit,
}

const ENTRIES: [(&str, Choice); 6] = [
    ("pause.resume", Choice::Resume),
    ("tal.title", Choice::Talents),
    ("pause.restart", Choice::Restart),
    ("title.options", Choice::Options),
    ("pause.title_screen", Choice::Title),
    ("title.quit", Choice::Quit),
];

impl Default for Pause {
    fn default() -> Self {
        Self {
            menu: Menu::new("pause", MenuLook::Side),
        }
    }
}

impl Pause {
    pub fn enter(&mut self) {
        self.menu.focus = 0;
    }

    pub fn run(&mut self, cx: &mut Cx<'_>) -> Option<Choice> {
        let size = cx.canvas.size;
        let screen = cx.canvas.screen();
        let left = 112.0;
        let keys = ENTRIES.map(|(key, _)| key);
        // Some languages need longer words than others.
        let panel_width = (left + 30.0 + widest(cx, &keys) + 100.0).max(600.0);
        cx.canvas
            .add(Shape::vignette(screen.grow(2.0), 0.35, 1.35).fill(INK.fade(0.55)));
        let open = stagger(cx.age, 0);
        let slide = Vec2::new(lerp(-90.0, 0.0, open), 0.0) + cx.parallax * Vec2::new(-5.0, 0.0);
        let saved = cx.canvas.push(slide, 1.0);
        let panel = Rect::new(-120.0, -4.0, panel_width + 120.0, size.y + 8.0);
        cx.canvas.add(
            Shape::rect(panel)
                .gradient(GLASS.fade(0.7), INK.fade(0.8), Vec2::Y)
                .frost(),
        );
        // Bright edge that fades towards both ends.
        for (from, to, y) in [(0.0, 0.7, 0.0), (0.7, 0.0, size.y * 0.5)] {
            let edge = Rect::new(panel_width - 1.0, y, 1.5, size.y * 0.5);
            cx.canvas
                .add(Shape::rect(edge).gradient(SILVER.fade(from), SILVER.fade(to), Vec2::Y));
        }
        let mark = Vec2::new(panel_width, size.y * 0.5);
        cx.canvas
            .add(Shape::star(mark, Vec2::new(11.0, 22.0) * open.max(0.0)).fill(PEARL));

        heading(cx, "pause.title", Vec2::new(left, size.y * 0.27), 330.0);
        let chosen = self
            .menu
            .run(cx, &keys, Vec2::new(left + 30.0, size.y * 0.36), 1);
        let hinted = hints(
            cx,
            Vec2::new(panel_width - 60.0, size.y - 62.0),
            &[Hint::Select, Hint::Back],
        );
        cx.canvas.pop(saved);
        if cx.intent.back || (hinted == Some(Hint::Back) && cx.intent.click) {
            return Some(Choice::Resume);
        }
        chosen.map(|i| ENTRIES[i].1)
    }
}
