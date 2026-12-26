//! A crystal, an orbit and a line: nothing to read while waiting.

use std::f32::consts::TAU;

use glam::Vec2;

use crate::anim::{Feel, Spring, smooth};
use crate::draw::{Align, Rect, Shape};
use crate::theme::*;
use crate::widgets::Cx;

#[derive(Default)]
pub struct Loading {
    pub progress: f32,
    shown: Spring,
}

impl Loading {
    pub fn run(&mut self, cx: &mut Cx<'_>) {
        let shown = self
            .shown
            .step(self.progress, Feel::CALM, cx.dt)
            .clamp(0.0, 1.0);
        let canvas = &mut *cx.canvas;
        let screen = canvas.screen();
        canvas.add(Shape::rect(screen.grow(2.0)).gradient(GLASS.mix(INK, 0.35), INK, Vec2::Y));
        let center = screen.center() - Vec2::new(0.0, 30.0);
        let glow = Rect::centered(center, Vec2::splat(120.0));
        canvas.add(Shape::round(glow, 60.0).soft(150.0).fill(AETHER.fade(0.16)));

        let appear = smooth(0.0, 0.7, cx.age);
        let saved = canvas.push(Vec2::ZERO, appear);
        // Orbits turn at different speeds, like the armillary rings behind the logo.
        for (radius, speed, sweep, alpha) in [(74.0, 0.55, 0.30, 0.8), (62.0, -0.38, 0.22, 0.5)] {
            canvas.add(Shape::ring(center, radius, 1.2).fill(SILVER.fade(0.14)));
            let start = cx.time * speed * TAU * 0.5;
            for turn in [0.0, 0.5] {
                let arc = Shape::arc(center, radius, 1.8, start + turn * TAU, sweep * TAU);
                canvas.add(arc.fill(SILVER.fade(alpha)));
            }
        }
        let pulse = 0.5 + 0.5 * (cx.time * 2.2).sin();
        let half = Vec2::new(17.0, 31.0);
        canvas.add(Shape::diamond(center, half).gradient(AETHER_PALE, AETHER, Vec2::Y));
        let facet = half * Vec2::new(0.5, 0.62);
        canvas.add(Shape::diamond(center, facet).fill(PEARL.fade(0.35 + 0.35 * pulse)));
        canvas.add(
            Shape::star(center, Vec2::new(26.0, 40.0) * (0.8 + 0.2 * pulse))
                .fill(PEARL.fade(0.6))
                .glow(),
        );

        let line = Vec2::new(center.x - 170.0, center.y + 150.0);
        canvas.add(
            Shape::diamond(line + Vec2::new(170.0, 0.0), Vec2::new(190.0, 1.4))
                .fill(SILVER.fade(0.3)),
        );
        canvas.hairline(line, 340.0 * shown, 2.0, AETHER.fade(0.3), AETHER_PALE);
        let head = line + Vec2::new(340.0 * shown, 1.0);
        canvas.add(Shape::star(head, Vec2::splat(8.0)).fill(PEARL));
        let label = cx.text.get("ui.loading");
        canvas.text(
            label,
            SMALL.tracking(0.22),
            line + Vec2::new(170.0, 46.0),
            Align::Center,
            MUTED,
        );
        canvas.pop(saved);
    }
}
