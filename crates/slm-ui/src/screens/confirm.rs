//! Question before something that loses progress.

use glam::Vec2;
use slm_core::audio::UiSound;

use crate::UiCommand;
use crate::anim::{Feel, lerp, settle};
use crate::draw::{Align, Ink, Rect, Shape};
use crate::theme::*;
use crate::widgets::Cx;

pub struct Confirm {
    pub command: UiCommand,
    /// Localisation key of the question.
    pub question: &'static str,
    age: f32,
    /// 0 = stay, the harmless answer, focused first.
    focus: usize,
}

pub enum Answer {
    Pending,
    Stay,
    Go(UiCommand),
}

impl Confirm {
    pub fn new(question: &'static str, command: UiCommand) -> Self {
        Self {
            command,
            question,
            age: 0.0,
            focus: 0,
        }
    }

    pub fn run(&mut self, cx: &mut Cx<'_>) -> Answer {
        let open = settle(self.age, Feel::ENTER);
        let first = self.age == 0.0;
        self.age += cx.dt;
        let screen = cx.canvas.screen();
        cx.canvas
            .add(Shape::rect(screen.grow(2.0)).fill(INK.fade(0.55 * open)));
        let saved = cx.canvas.push(Vec2::new(0.0, lerp(24.0, 0.0, open)), open);
        let card = Rect::centered(screen.center(), Vec2::new(760.0, 330.0));
        cx.canvas.add(
            Shape::rect(card.grow(6.0))
                .soft(46.0)
                .fill(BLACK.fade(0.45)),
        );
        cx.canvas.add(
            Shape::cut(card, 34.0, [1.0, 0.0, 1.0, 0.0])
                .gradient(GLASS.fade(0.72), INK.fade(0.8), Vec2::Y)
                .frost()
                .border(1.5, SILVER.fade(0.55)),
        );
        // First line: the question. The rest: what it costs.
        let text = cx.text.get(self.question);
        let (question, cost) = text.split_once('\n').unwrap_or((text, ""));
        let at = Vec2::new(card.center().x, card.min.y + 74.0);
        cx.canvas.text_fit(
            question,
            MENU,
            at,
            Align::Center,
            Ink::from(PEARL).to(SILVER),
            640.0,
        );
        cx.canvas.paragraph(
            cost,
            TEXT,
            at + Vec2::new(0.0, 38.0),
            600.0,
            Align::Center,
            SILVER,
        );

        let mut chosen = (cx.intent.accept && !first).then_some(self.focus);
        if cx.intent.left || cx.intent.right || cx.intent.up || cx.intent.down {
            self.focus = 1 - self.focus;
            cx.sound(UiSound::Move);
        }
        for (i, key) in ["ui.no", "ui.yes"].into_iter().enumerate() {
            let x = card.center().x + if i == 0 { -160.0 } else { 160.0 };
            let button = Rect::centered(Vec2::new(x, card.max.y - 78.0), Vec2::new(280.0, 62.0));
            if cx.hover(button) && !first {
                if cx.intent.moved && self.focus != i {
                    self.focus = i;
                    cx.sound(UiSound::Move);
                }
                if cx.intent.click {
                    chosen = Some(i);
                }
            }
            let on = cx.spring(("confirm", i as u32), self.focus == i, Feel::SNAP);
            let edge = SILVER.fade(0.35).mix(AETHER_PALE, on);
            cx.canvas.add(
                Shape::cut(button, 14.0, [1.0, 0.0, 1.0, 0.0])
                    .fill(AETHER.fade(0.05 + 0.2 * on.max(0.0)))
                    .border(1.5, edge),
            );
            let label = cx.text.get(key);
            let ink = Ink::from(SILVER.mix(PEARL, on));
            cx.canvas
                .text_fit(label, VALUE, button.center(), Align::Center, ink, 250.0);
        }
        cx.canvas.pop(saved);
        if cx.intent.back && !first {
            chosen = Some(0);
        }
        match chosen {
            Some(0) => {
                cx.sound(UiSound::Back);
                Answer::Stay
            }
            Some(_) => {
                cx.sound(UiSound::Accept);
                Answer::Go(self.command)
            }
            None => Answer::Pending,
        }
    }
}
