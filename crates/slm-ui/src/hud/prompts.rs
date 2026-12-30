//! Small input glyphs that live in the world.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use glam::Vec2;
use slm_core::input::{Buttons, InputDevice};
use slm_core::ui_model::{Prompt, PromptAnchor, PromptGlyph};

use super::HudCx;
use crate::anim::{Feel, Spring, Spring2, lerp};
use crate::draw::{Align, Ink, Rect, Shape};
use crate::glyphs::{self, Glyph};
use crate::text::{Family, Style};
use crate::theme::*;

struct Live {
    prompt: Prompt,
    grow: Spring,
    label: Spring,
    /// Smoothed place for prompts beside Silver, which would otherwise shake with her steps.
    place: Option<Spring2>,
    present: bool,
}

#[derive(Default)]
pub struct Prompts {
    live: BTreeMap<u32, Live>,
}

const SIZE: f32 = 46.0;

impl Prompts {
    pub fn run(&mut self, cx: &mut HudCx<'_>) {
        // The simulation only sends a defence button when pressing it works.
        // Give it the whole window and never leave it on screen after contact.
        for prompt in &cx.model.prompts {
            if let PromptGlyph::Press(Buttons::PARRY | Buttons::DODGE) = prompt.glyph {
                self.live.clear();
                let (at, towards) = match prompt.anchor {
                    PromptAnchor::World(world) => cx
                        .view
                        .clamp(cx.view.project(world), Vec2::new(130.0, 110.0)),
                    PromptAnchor::BesidePlayer => (beside(cx, 0.0), Vec2::ZERO),
                };
                draw(cx, *prompt, at, towards, 1.0, 1.0);
                return;
            }
        }
        for live in self.live.values_mut() {
            live.present = false;
        }
        for prompt in &cx.model.prompts {
            let live = self.live.entry(prompt.id).or_insert_with(|| Live {
                prompt: *prompt,
                grow: Spring::at(0.0),
                label: Spring::at(0.0),
                place: None,
                present: true,
            });
            live.present = true;
            // Keep the label while it fades out.
            let label = prompt.label.or(live.prompt.label);
            live.prompt = Prompt { label, ..*prompt };
        }
        let mut stack = 0.0;
        for live in self.live.values_mut() {
            let wanted = if live.present {
                live.prompt.alpha.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let feel = if live.present {
                Feel::ENTER
            } else {
                Feel::SNAP
            };
            let grow = live.grow.step(wanted, feel, cx.dt).max(0.0);
            let shown = cx
                .model
                .prompts
                .iter()
                .any(|p| p.id == live.prompt.id && p.label.is_some());
            let label = live
                .label
                .step(f32::from(u8::from(shown)), Feel::ENTER, cx.dt)
                .max(0.0);
            if grow < 0.01 {
                continue;
            }
            let (at, towards) = match live.prompt.anchor {
                PromptAnchor::World(world) => cx
                    .view
                    .clamp(cx.view.project(world), Vec2::new(130.0, 110.0)),
                PromptAnchor::BesidePlayer => {
                    let target = beside(cx, stack);
                    stack += SIZE + 26.0;
                    let place = live.place.get_or_insert(Spring2::at(target));
                    place.step(
                        target,
                        Feel {
                            frequency: 2.6,
                            damping: 1.0,
                        },
                        cx.dt,
                    );
                    (place.value(), Vec2::ZERO)
                }
            };
            draw(cx, live.prompt, at, towards, grow, label);
        }
        self.live
            .retain(|_, live| live.present || live.grow.value > 0.01);
    }
}

fn beside(cx: &HudCx<'_>, stack: f32) -> Vec2 {
    let anchor = cx
        .view
        .project(cx.model.player_anchor + glam::Vec3::Y * 0.55);
    cx.view.clamp(anchor, Vec2::new(260.0, 200.0)).0 + Vec2::new(150.0, -40.0 + stack)
}

fn draw(cx: &mut HudCx<'_>, prompt: Prompt, at: Vec2, towards: Vec2, grow: f32, label: f32) {
    let device = cx.device;
    let accent = match prompt.glyph {
        PromptGlyph::Press(Buttons::PARRY) => Some(super::combat::PARRY),
        PromptGlyph::Press(Buttons::DODGE) => Some(CORAL),
        _ => None,
    };
    let h = if accent.is_some() {
        56.0
    } else {
        SIZE * lerp(0.55, 1.0, grow)
    };
    let parts: Vec<Glyph> = match prompt.glyph {
        PromptGlyph::Move => vec![Glyph::Move],
        PromptGlyph::Look => vec![Glyph::Look],
        PromptGlyph::Press(Buttons::PARRY)
            if cx.model.style == Some(slm_core::view::CombatStyle::Pistols) =>
        {
            vec![glyphs::for_button(Buttons::ALT_PARRY, device)]
        }
        PromptGlyph::Press(b) | PromptGlyph::Hold(b) => vec![glyphs::for_button(b, device)],
        PromptGlyph::Combo(a, b) => {
            vec![glyphs::for_button(a, device), glyphs::for_button(b, device)]
        }
    };
    let widths: Vec<f32> = parts
        .iter()
        .map(|g| glyphs::width(cx.canvas, *g, device, h))
        .collect();
    let gap = h * 0.62;
    let total = widths.iter().sum::<f32>() + gap * (parts.len() - 1) as f32;
    let text = prompt
        .label
        .filter(|_| label > 0.01)
        .map(|key| cx.text.get(key));
    let style = legible(
        Style::new(Family::Strong, 24.0).tracking(0.02),
        cx.canvas.scale,
        cx.subtitle_size,
    );

    // Breathes a little so it is noticed at the edge of the eye, never enough to nag.
    let float = if accent.is_some() {
        Vec2::ZERO
    } else {
        Vec2::new(0.0, (cx.time * 2.4).sin() * 2.5)
    };
    let saved = cx.canvas.push(at + float, grow);
    if let Some(color) = accent {
        let badge = Rect::centered(Vec2::ZERO, Vec2::new(total, h)).grow(5.0);
        cx.canvas.add(
            Shape::round(badge.grow(4.0), 18.0)
                .soft(15.0)
                .fill(color.fade(0.65))
                .glow(),
        );
        cx.canvas
            .add(Shape::round(badge, 15.0).fill(INK).border(3.5, color));
    } else if parts[0] == Glyph::Move && device == InputDevice::KeyboardMouse {
        // The keys form a pyramid; a box behind them would show in the empty corners.
        let key = h * 0.86;
        for (y, width) in [(-0.5, key), (0.5, total)] {
            let pool = Rect::centered(Vec2::new(0.0, y * key), Vec2::new(width, key));
            cx.canvas
                .add(Shape::round(pool, h * 0.3).soft(14.0).fill(INK.fade(0.4)));
        }
    } else {
        let pool = Rect::centered(Vec2::ZERO, Vec2::new(total + 6.0, h));
        cx.canvas
            .add(Shape::round(pool, h * 0.4).soft(20.0).fill(INK.fade(0.5)));
    }

    let base = total.max(h) * 0.5 + 9.0;
    if let (PromptGlyph::Hold(_), Some(ring)) = (prompt.glyph, prompt.ring) {
        let ring = ring.clamp(0.0, 1.0);
        cx.canvas
            .add(Shape::ring(Vec2::ZERO, base + 3.0, 3.6).fill(INK.fade(0.45)));
        cx.canvas
            .add(Shape::arc(Vec2::ZERO, base + 3.0, 3.6, 0.0, TAU * ring).fill(AETHER_PALE));
    }

    let mut x = -total * 0.5;
    for (i, (glyph, width)) in parts.iter().zip(&widths).enumerate() {
        if i > 0 {
            let plus = Vec2::new(x + gap * 0.5, 0.0);
            let arm = h * 0.1;
            for axis in [Vec2::X, Vec2::Y] {
                cx.canvas
                    .add(Shape::line(plus - axis * arm, plus + axis * arm, 2.4).fill(PEARL));
            }
            x += gap;
        }
        glyphs::draw(
            cx.canvas,
            *glyph,
            device,
            Vec2::new(x + width * 0.5, 0.0),
            h,
        );
        x += width;
    }
    if let Some(text) = text {
        // The label opens towards the middle of the screen so it never leaves it.
        let side = if at.x > cx.canvas.size.x * 0.72 {
            -1.0
        } else {
            1.0
        };
        let edge = if prompt.ring.is_some() {
            base + 4.0
        } else {
            total * 0.5
        };
        let align = if side > 0.0 {
            Align::Left
        } else {
            Align::Right
        };
        let place = Vec2::new(side * (edge + 16.0 + 10.0 * (1.0 - label)), 0.0);
        let inner = cx.canvas.push(Vec2::ZERO, label);
        let width = cx.canvas.measure(text, style);
        let mut shade = Rect::centered(
            place + Vec2::new(side * width * 0.5, 0.0),
            Vec2::new(width, 26.0),
        );
        shade.min.x -= 4.0;
        cx.canvas
            .add(Shape::round(shade, 13.0).soft(18.0).fill(INK.fade(0.45)));
        cx.canvas
            .text(text, style, place, align, Ink::from(PEARL).halo(0.85));
        cx.canvas.pop(inner);
    }
    if towards != Vec2::ZERO {
        let tip = towards * (total.max(h) * 0.5 + 24.0);
        glyphs::chevron(cx.canvas, tip, towards, 9.0, 3.0, PEARL);
    }
    cx.canvas.pop(saved);
}
