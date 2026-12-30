//! Subtitles and large cards.

use crate::glyphs::{self, Glyph};
use glam::Vec2;
use slm_core::input::{Buttons, InputDevice};
use slm_core::ui_model::{Card, Speaker, Subtitle};
use slm_core::view::CombatStyle;

use super::HudCx;
use crate::anim::{Feel, lerp, settle, smooth};
use crate::draw::{Align, Color, Ink, Rect, Shape};
use crate::text::{Family, Style};
use crate::theme::*;
use crate::widgets::ornament;

/// The card that shows the logo instead of text.
const FINAL: &str = "card.final";

pub fn is_final(card: Card) -> bool {
    card.title_key == FINAL
}

#[derive(Default)]
pub struct Story;

impl Story {
    pub fn run(&mut self, cx: &mut HudCx<'_>) {
        if let Some(card) = cx.model.card {
            draw_card(cx, card);
        }
        if let Some(subtitle) = cx.model.subtitle.filter(|_| cx.subtitles) {
            draw_subtitle(cx, subtitle);
        }
    }
}

fn speaker_color(speaker: Speaker) -> Color {
    match speaker {
        Speaker::Silver => Color::hex(0x8FDBFF),
        Speaker::Soren => Color::hex(0xFFA487),
        Speaker::Echo => LAVENDER,
        Speaker::Trooper => Color::hex(0xE2C48F),
    }
}

/// Opacity of something shown for `duration` seconds.
fn envelope(time: f32, duration: f32, fade_in: f32, fade_out: f32) -> f32 {
    smooth(0.0, fade_in, time) * smooth(0.0, fade_out, duration - time)
}

fn draw_subtitle(cx: &mut HudCx<'_>, subtitle: Subtitle) {
    let alpha = envelope(subtitle.time, subtitle.duration, 0.16, 0.28);
    if alpha <= 0.0 {
        return;
    }
    let size = cx.canvas.size;
    let width = (size.x - 860.0).clamp(640.0, 1120.0);
    let scale = cx.canvas.scale;
    let [words, speaker] = [SUBTITLE, SPEAKER].map(|s| legible(s, scale, cx.subtitle_size));
    let block = cx.canvas.layout(cx.text.get(subtitle.key), words, width);
    // Large text and its panel would reach the health bar, so they go above it.
    let raised = cx.subtitle_size > 1.0 || cx.subtitle_background;
    let floor = if raised { 134.0 } else { 86.0 };
    let bottom = size.y - (super::bar_height(cx) + 32.0).max(floor);
    let top = bottom - block.height;
    let center = size.x * 0.5;
    let saved = cx.canvas.push(Vec2::ZERO, alpha);
    let color = speaker_color(subtitle.speaker);
    let name = cx.text.get(subtitle.speaker.name_key());
    if cx.subtitle_background {
        let half = block.width.max(cx.canvas.measure(name, speaker)) * 0.5 + 26.0;
        let panel = Rect {
            min: Vec2::new(center - half, top - speaker.size * 1.65),
            max: Vec2::new(center + half, bottom + 14.0),
        };
        cx.canvas
            .add(Shape::round(panel, 14.0).fill(BLACK.fade(0.86)));
    } else {
        let shade = Rect {
            min: Vec2::new(center - block.width * 0.5 - 26.0, top - 30.0),
            max: Vec2::new(center + block.width * 0.5 + 26.0, bottom + 4.0),
        };
        cx.canvas
            .add(Shape::round(shade, 40.0).soft(46.0).fill(BLACK.fade(0.48)));
    }
    let at = Vec2::new(center, top - speaker.size * 0.83);
    cx.canvas
        .text(name, speaker, at, Align::Center, Ink::from(color).halo(1.0));
    // Echoes are memories: their words keep a trace of their colour.
    let ink = if subtitle.speaker == Speaker::Echo {
        PEARL.mix(LAVENDER, 0.35)
    } else {
        PEARL
    };
    cx.canvas.block(
        &block,
        Vec2::new(center, top),
        Align::Center,
        Ink::from(ink).halo(1.0),
        |_| (Vec2::ZERO, 1.0),
    );
    cx.canvas.pop(saved);
}

/// The first lesson only knows the two stances available at the shrine.
/// Keep the centre free for movement and the bottom edge free for subtitles.
fn draw_stances(cx: &mut HudCx<'_>, card: Card) {
    use CombatStyle::{Pistols, Sword, Unarmed};
    let rows: &[_] = if card.title_key == "card.stances" {
        &[
            (
                Unarmed,
                Buttons::UNARMED,
                "combat.unarmed",
                "combat.unarmed.use",
            ),
            (Sword, Buttons::SWORD, "combat.sword", "combat.sword.use"),
        ]
    } else {
        &[(
            Pistols,
            Buttons::PISTOLS,
            "combat.pistols",
            "combat.pistols.use",
        )]
    };
    let progress = smooth(0.0, 0.38, card.time);
    let alpha = envelope(card.time, card.duration, 0.3, 0.7);
    let width = (cx.canvas.size.x * 0.46).min(660.0);
    let height = 122.0 + rows.len() as f32 * 79.0;
    let at = Vec2::new(58.0 - 30.0 * (1.0 - progress), 68.0);
    let saved = cx.canvas.push(at, alpha);
    let panel = Rect::new(0.0, 0.0, width, height);
    cx.canvas.add(
        Shape::cut(panel, 16.0, [0.0, 1.0, 0.0, 1.0])
            .gradient(INK.fade(0.94), GLASS.fade(0.81), Vec2::X)
            .border(1.2, AETHER_PALE.fade(0.45)),
    );
    cx.canvas
        .add(Shape::diamond(Vec2::new(31.0, 33.0), Vec2::new(7.0, 11.0)).fill(GOLD));
    cx.canvas.text_fit(
        cx.text.get(card.title_key),
        MENU,
        Vec2::new(54.0, 33.0),
        Align::Left,
        GOLD,
        width - 78.0,
    );
    let keyboard = cx.device == InputDevice::KeyboardMouse;
    for (i, &(style, button, name, description)) in rows.iter().enumerate() {
        let y = 86.0 + 79.0 * i as f32;
        let active = cx.model.style == Some(style);
        let tint = if active { AETHER_PALE } else { PEARL };
        if keyboard {
            glyphs::draw(
                cx.canvas,
                glyphs::for_button(button, cx.device),
                cx.device,
                Vec2::new(45.0, y + 12.0),
                38.0,
            );
        } else {
            cx.canvas.add(
                Shape::diamond(Vec2::new(39.0, y + 12.0), Vec2::new(8.0, 11.0))
                    .fill(if active { AETHER } else { GLASS })
                    .border(1.5, tint),
            );
        }
        let x = if keyboard { 83.0 } else { 66.0 };
        cx.canvas.text_fit(
            cx.text.get(name),
            SPEAKER,
            Vec2::new(x, y),
            Align::Left,
            tint,
            width - x - 20.0,
        );
        cx.canvas.text_fit(
            cx.text.get(description),
            LABEL,
            Vec2::new(x, y + 30.0),
            Align::Left,
            PEARL,
            width - x - 22.0,
        );
    }
    cx.canvas.hairline(
        Vec2::new(24.0, height - 55.0),
        width - 48.0,
        1.0,
        AETHER_PALE.fade(0.5),
        AETHER_PALE.fade(0.1),
    );
    let y = height - 29.0;
    let (x, hint) = if keyboard {
        (27.0, card.subtitle_key.unwrap_or_default())
    } else {
        glyphs::draw(
            cx.canvas,
            Glyph::Styles(None, cx.model.styles_unlocked),
            cx.device,
            Vec2::new(43.0, y),
            39.0,
        );
        (76.0, "combat.switch_pad")
    };
    cx.canvas.text_fit(
        cx.text.get(hint),
        VALUE,
        Vec2::new(x, y),
        Align::Left,
        AETHER_PALE,
        width - x - 22.0,
    );
    cx.canvas.pop(saved);
}

fn draw_card(cx: &mut HudCx<'_>, card: Card) {
    if matches!(card.title_key, "card.stances" | "card.pistols") {
        return draw_stances(cx, card);
    }
    if is_final(card) {
        return draw_final(cx, card);
    }
    let alpha = envelope(card.time, card.duration, 0.5, 0.9);
    if alpha <= 0.0 {
        return;
    }
    let size = cx.canvas.size;
    let center = Vec2::new(size.x * 0.5, size.y * 0.27);
    let title = cx.text.get(card.title_key);
    let style = Style::new(Family::Display, 74.0)
        .tracking(0.1)
        .leading(1.15);
    let block = cx.canvas.layout(title, style, size.x - 360.0);
    let count = title.chars().count().max(1) as f32;
    let saved = cx.canvas.push(Vec2::ZERO, alpha);
    let shade = Rect::centered(
        center + Vec2::new(0.0, 28.0),
        Vec2::new(block.width * 0.9, 90.0),
    );
    cx.canvas
        .add(Shape::round(shade, 45.0).soft(110.0).fill(INK.fade(0.46)));
    // Letters settle one after another, from the first to the last.
    let time = card.time;
    let effect = |i: usize| {
        let t = settle(time - 0.10 - 0.55 * i as f32 / count, Feel::ENTER);
        (Vec2::new(0.0, lerp(20.0, 0.0, t)), smooth(0.0, 0.8, t))
    };
    let top = center - Vec2::new(0.0, block.height * 0.5);
    cx.canvas.block(
        &block,
        top,
        Align::Center,
        Ink::from(PEARL).to(SILVER).halo(0.75),
        effect,
    );
    let open = settle(
        time - 0.45,
        Feel {
            frequency: 1.1,
            damping: 1.0,
        },
    );
    let line = Vec2::new(center.x, center.y + block.height * 0.5 + 16.0);
    ornament(cx.canvas, line, lerp(60.0, 330.0, open), open);
    if let Some(key) = card.subtitle_key {
        let t = smooth(0.8, 1.6, time);
        let at = line + Vec2::new(0.0, 40.0);
        let ink = Ink::from(PEARL.fade(0.95 * t)).halo(0.9);
        let style = Style::new(Family::Strong, 26.0).tracking(0.08);
        cx.canvas
            .text(cx.text.get(key), style, at, Align::Center, ink);
    }
    cx.canvas.pop(saved);
}

fn draw_final(cx: &mut HudCx<'_>, card: Card) {
    let alpha = envelope(card.time, card.duration, 0.4, 1.2);
    if alpha <= 0.0 {
        return;
    }
    let size = cx.canvas.size;
    let saved = cx.canvas.push(Vec2::ZERO, alpha);
    let center = Vec2::new(size.x * 0.5, size.y * 0.42);
    let width = lerp(
        960.0,
        1010.0,
        (card.time / card.duration.max(0.1)).clamp(0.0, 1.0),
    );
    let shade = Rect::centered(center, Vec2::new(width * 0.8, width * 0.34));
    cx.canvas.add(
        Shape::round(shade, 160.0)
            .soft(210.0)
            .fill(INK.fade(0.46 * smooth(0.0, 1.5, card.time))),
    );
    let reveal = smooth(0.0, 2.8, card.time);
    let glint = ((card.time - 3.2) / 1.6).clamp(0.0, 1.0);
    cx.canvas
        .logo(center, width, cx.logo_aspect, reveal, glint, 0.0);
    if let Some(key) = card.subtitle_key {
        let t = smooth(2.4, 3.6, card.time);
        let at = Vec2::new(center.x, center.y + width / cx.logo_aspect * 0.5 + 34.0);
        let ink = Ink::from(PEARL.fade(t)).halo(0.9);
        cx.canvas.text(
            cx.text.get(key),
            TEXT.tracking(0.12),
            at,
            Align::Center,
            ink,
        );
    }
    cx.canvas.pop(saved);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelopes_open_and_close() {
        assert_eq!(envelope(0.0, 3.0, 0.2, 0.3), 0.0);
        assert_eq!(envelope(1.5, 3.0, 0.2, 0.3), 1.0);
        assert_eq!(envelope(3.0, 3.0, 0.2, 0.3), 0.0);
        assert!(envelope(2.9, 3.0, 0.2, 0.3) < 0.5);
    }
}
