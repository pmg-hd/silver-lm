//! Vector glyphs of physical controls: key caps, mouse, Xbox and PlayStation pads.

use glam::Vec2;
use slm_core::input::{Buttons, InputDevice};
use slm_core::settings::{Physical, binding};
use slm_core::view::CombatStyle;

use crate::draw::{Align, Canvas, Color, Rect, Shape};
use crate::text::{Family, Style};
use crate::theme::*;

/// Anything that can be drawn in place of the words "press this".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glyph {
    Physical(Physical),
    /// Four movement keys or the left stick.
    Move,
    /// Mouse or right stick.
    Look,
    /// Direct selection on the keyboard, cycling on the horizontal D-pad.
    Styles(Option<CombatStyle>, u8),
    /// The pad's pause button, which `Physical` has no name for.
    PadMenu,
}

const STYLE_KEYS: [(CombatStyle, Buttons, &str); 3] = [
    (CombatStyle::Unarmed, Buttons::UNARMED, "1"),
    (CombatStyle::Sword, Buttons::SWORD, "2"),
    (CombatStyle::Pistols, Buttons::PISTOLS, "3"),
];
const STYLE_GAP: f32 = 8.0;

pub fn for_button(button: Buttons, device: InputDevice) -> Glyph {
    if let Some((_, _, key)) = STYLE_KEYS.into_iter().find(|&(_, b, _)| b == button) {
        return if device == InputDevice::KeyboardMouse {
            Glyph::Physical(Physical::Key(key))
        } else {
            Glyph::Styles(None, 3)
        };
    }
    if button.intersects(Buttons::STYLE_PREV | Buttons::STYLE_NEXT) {
        return Glyph::Styles(None, 3);
    }
    let (keyboard, pad) = binding(button);
    match (device, button) {
        (InputDevice::KeyboardMouse, _) => Glyph::Physical(keyboard),
        (_, Buttons::PAUSE) => Glyph::PadMenu,
        _ => Glyph::Physical(pad),
    }
}

/// Menu confirmation and cancellation, which have no gameplay binding.
pub fn accept(device: InputDevice) -> Glyph {
    Glyph::Physical(match device {
        InputDevice::KeyboardMouse => Physical::Key("Enter"),
        _ => Physical::PadSouth,
    })
}

pub fn back(device: InputDevice) -> Glyph {
    Glyph::Physical(match device {
        InputDevice::KeyboardMouse => Physical::Key("Esc"),
        _ => Physical::PadEast,
    })
}

const FACE: Color = Color::hex(0x0D182A);

fn key_style(h: f32) -> Style {
    Style::new(Family::Strong, h * 0.46)
}

/// Text on the key cap of this keyboard.
fn printed(canvas: &Canvas, key: &'static str) -> String {
    canvas
        .key_names
        .get(key)
        .cloned()
        .unwrap_or_else(|| key.into())
}

fn key_width(canvas: &mut Canvas, key: &'static str, h: f32) -> f32 {
    let label = &printed(canvas, key);
    (canvas.measure(label, key_style(h)) + h * 0.62).max(h)
}

/// Width of `glyph` when drawn `h` units tall.
pub fn width(canvas: &mut Canvas, glyph: Glyph, device: InputDevice, h: f32) -> f32 {
    use Physical::*;
    let keyboard = device == InputDevice::KeyboardMouse;
    match glyph {
        Glyph::Physical(Key(label)) => key_width(canvas, label, h),
        Glyph::Physical(MouseMove) => h * 1.5,
        Glyph::Look if keyboard => h * 1.5,
        Glyph::Physical(MouseLeft | MouseRight | MouseMiddle) => h * 0.72,
        Glyph::Move if keyboard => h * 0.78 * 3.0 + h * 0.16,
        Glyph::Styles(_, count) if keyboard => {
            STYLE_KEYS
                .into_iter()
                .take(count as usize)
                .map(|(_, _, key)| key_width(canvas, key, h))
                .sum::<f32>()
                + count.saturating_sub(1) as f32 * STYLE_GAP
        }
        Glyph::Physical(PadL1 | PadR1 | PadL2 | PadR2) => h * 1.24,
        Glyph::PadMenu if device == InputDevice::PlayStationPad => h * 0.62,
        _ => h,
    }
}

/// Draws `glyph` centred at `at`, `h` units tall.
pub fn draw(canvas: &mut Canvas, glyph: Glyph, device: InputDevice, at: Vec2, h: f32) {
    use Physical::*;
    let keyboard = device == InputDevice::KeyboardMouse;
    let sony = device == InputDevice::PlayStationPad;
    match glyph {
        Glyph::Move if keyboard => {
            let key = h * 0.78;
            let step = key + h * 0.08;
            draw_key(canvas, "W", at + Vec2::new(0.0, -step * 0.5), key);
            for (label, i) in [("A", -1.0), ("S", 0.0), ("D", 1.0)] {
                draw_key(canvas, label, at + Vec2::new(step * i, step * 0.5), key);
            }
        }
        Glyph::Move => draw_stick(canvas, at, h, "L", true),
        Glyph::Look if keyboard => draw_mouse(canvas, MouseMove, at, h),
        Glyph::Look => draw_stick(canvas, at, h, "R", true),
        Glyph::Styles(selected, count) if keyboard => {
            let mut x = at.x - width(canvas, glyph, device, h) * 0.5;
            for (style, _, key) in STYLE_KEYS.into_iter().take(count as usize) {
                let w = key_width(canvas, key, h);
                let center = Vec2::new(x + w * 0.5, at.y);
                if selected == Some(style) {
                    let rim = Rect::centered(center, Vec2::new(w, h)).grow(2.0);
                    canvas.add(Shape::round(rim, 10.0).fill(AETHER));
                }
                let active = selected.is_none_or(|s| s == style);
                let saved = canvas.push(Vec2::ZERO, if active { 1.0 } else { 0.6 });
                draw_key(canvas, key, center, h);
                canvas.pop(saved);
                x += w + STYLE_GAP;
            }
        }
        Glyph::Styles(..) => draw_dpad(canvas, at, h, &[Vec2::NEG_X, Vec2::X]),
        Glyph::PadMenu => draw_menu(canvas, at, h, sony),
        Glyph::Physical(physical) => match physical {
            Key(label) => draw_key(canvas, label, at, h),
            MouseLeft | MouseRight | MouseMiddle | MouseMove => draw_mouse(canvas, physical, at, h),
            PadSouth | PadEast | PadWest | PadNorth => draw_face(canvas, physical, at, h, sony),
            PadL1 => draw_shoulder(canvas, if sony { "L1" } else { "LB" }, at, h, false, false),
            PadR1 => draw_shoulder(canvas, if sony { "R1" } else { "RB" }, at, h, true, false),
            PadL2 => draw_shoulder(canvas, if sony { "L2" } else { "LT" }, at, h, false, true),
            PadR2 => draw_shoulder(canvas, if sony { "R2" } else { "RT" }, at, h, true, true),
            PadL3 => draw_stick(canvas, at, h, if sony { "L3" } else { "LS" }, false),
            PadR3 => draw_stick(canvas, at, h, if sony { "R3" } else { "RS" }, false),
            PadStickLeft => draw_stick(canvas, at, h, "L", true),
            PadStickRight => draw_stick(canvas, at, h, "R", true),
            PadUp => draw_dpad(canvas, at, h, &[Vec2::NEG_Y]),
            PadDown => draw_dpad(canvas, at, h, &[Vec2::Y]),
        },
    }
}

fn line(h: f32) -> f32 {
    (h * 0.045).max(1.5)
}

fn draw_key(canvas: &mut Canvas, key: &'static str, at: Vec2, h: f32) {
    let w = key_width(canvas, key, h);
    let outer = Rect::centered(at, Vec2::new(w, h));
    let radius = h * 0.22;
    // The lip below the cap is what makes it read as a key and not as a box.
    canvas.add(Shape::round(outer, radius).fill(SILVER.mix(FACE, 0.45)));
    let mut cap = outer;
    cap.max.y -= h * 0.11;
    canvas.add(
        Shape::round(cap, radius)
            .gradient(FACE.mix(SILVER, 0.16), FACE, Vec2::Y)
            .border(line(h), PEARL.fade(0.92)),
    );
    let label = &printed(canvas, key);
    canvas.text(label, key_style(h), cap.center(), Align::Center, PEARL);
}

fn draw_mouse(canvas: &mut Canvas, part: Physical, at: Vec2, h: f32) {
    let size = Vec2::new(h * 0.64, h * 0.96);
    let body = Rect::centered(at, size);
    let radius = size.x * 0.48;
    let split = body.min.y + size.y * 0.42;
    canvas.add(Shape::round(body, radius).gradient(FACE.mix(SILVER, 0.16), FACE, Vec2::Y));
    let half = match part {
        Physical::MouseLeft => Some((body.min.x, at.x)),
        Physical::MouseRight => Some((at.x, body.max.x)),
        _ => None,
    };
    if let Some((from, to)) = half {
        let area = Rect {
            min: Vec2::new(from, body.min.y),
            max: Vec2::new(to, split),
        };
        let saved = canvas.push_clip(area, 0.0);
        canvas.add(Shape::round(body, radius).gradient(AETHER_PALE, AETHER, Vec2::Y));
        canvas.pop(saved);
    }
    canvas.add(Shape::round(body, radius).border(line(h), PEARL.fade(0.92)));
    let w = line(h) * 0.8;
    canvas.add(
        Shape::line(
            Vec2::new(body.min.x, split),
            Vec2::new(body.max.x, split),
            w,
        )
        .fill(PEARL.fade(0.7)),
    );
    canvas.add(
        Shape::line(Vec2::new(at.x, body.min.y), Vec2::new(at.x, split), w).fill(PEARL.fade(0.7)),
    );
    let wheel = Rect::centered(
        Vec2::new(at.x, body.min.y + size.y * 0.23),
        Vec2::new(h * 0.13, h * 0.24),
    );
    let pressed = part == Physical::MouseMiddle;
    let tone = if pressed { AETHER } else { FACE };
    canvas.add(
        Shape::round(wheel.grow(if pressed { h * 0.02 } else { 0.0 }), h * 0.08)
            .fill(tone)
            .border(line(h) * 0.8, PEARL.fade(0.92)),
    );
    if part == Physical::MouseMove {
        for side in [-1.0, 1.0] {
            chevron(
                canvas,
                at + Vec2::new(side * h * 0.58, 0.0),
                Vec2::new(side, 0.0),
                h * 0.13,
                line(h) * 1.2,
                PEARL,
            );
        }
    }
}

/// Open arrow head pointing along the unit vector `towards`.
pub fn chevron(canvas: &mut Canvas, at: Vec2, towards: Vec2, size: f32, width: f32, color: Color) {
    let side = towards.perp();
    let tip = at + towards * size * 0.5;
    for s in [-1.0, 1.0] {
        canvas.add(Shape::line(tip - towards * size + side * size * s, tip, width).fill(color));
    }
}

fn disc(canvas: &mut Canvas, at: Vec2, h: f32, rim: Color) {
    canvas.add(
        Shape::circle(at, h * 0.48)
            .gradient(FACE.mix(SILVER, 0.16), FACE, Vec2::Y)
            .border(line(h), rim),
    );
}

fn draw_face(canvas: &mut Canvas, physical: Physical, at: Vec2, h: f32, sony: bool) {
    use Physical::*;
    if sony {
        disc(canvas, at, h, PEARL.fade(0.55));
        let r = h * 0.19;
        let w = h * 0.065;
        match physical {
            PadSouth => {
                let color = Color::hex(0x9CBEF5);
                canvas.add(Shape::line(at - r, at + r, w).fill(color));
                canvas
                    .add(Shape::line(at + Vec2::new(r, -r), at + Vec2::new(-r, r), w).fill(color));
            }
            PadEast => canvas.add(Shape::ring(at, r * 1.28, w).fill(Color::hex(0xFF8287))),
            PadWest => canvas.add(
                Shape::round(Rect::centered(at, Vec2::splat(r * 2.0)), w * 0.3)
                    .border(w, Color::hex(0xEBA3D0)),
            ),
            _ => canvas.add(
                Shape::triangle(at - Vec2::new(0.0, r * 0.18), Vec2::new(r * 1.22, r * 1.06))
                    .border(w, Color::hex(0x79DDBF)),
            ),
        }
        return;
    }
    let (label, color) = match physical {
        PadSouth => ("A", Color::hex(0x8EDB6B)),
        PadEast => ("B", Color::hex(0xFF7A70)),
        PadWest => ("X", Color::hex(0x66BDFF)),
        _ => ("Y", Color::hex(0xFFD35C)),
    };
    disc(canvas, at, h, color);
    canvas.text(
        label,
        Style::new(Family::Strong, h * 0.54),
        at,
        Align::Center,
        color,
    );
}

fn draw_shoulder(canvas: &mut Canvas, label: &str, at: Vec2, h: f32, right: bool, trigger: bool) {
    // Bumpers are flat and wide, triggers tall with a steep outer edge.
    let size = Vec2::new(h * 1.2, h * if trigger { 0.92 } else { 0.68 });
    let rect = Rect::centered(at, size);
    let cut = if trigger { h * 0.42 } else { h * 0.28 };
    let corners = if right {
        [0.12, 1.0, 0.12, 0.12]
    } else {
        [1.0, 0.12, 0.12, 0.12]
    };
    canvas.add(
        Shape::cut(rect, cut, corners)
            .gradient(FACE.mix(SILVER, 0.16), FACE, Vec2::Y)
            .border(line(h), PEARL.fade(0.92)),
    );
    let nudge = if right { -0.03 } else { 0.03 };
    let at = at + Vec2::new(h * nudge, if trigger { h * 0.08 } else { 0.0 });
    canvas.text(label, key_style(h * 0.94), at, Align::Center, PEARL);
}

fn draw_stick(canvas: &mut Canvas, at: Vec2, h: f32, label: &str, tilt: bool) {
    if tilt {
        disc(canvas, at, h * 0.98, PEARL.fade(0.4));
        canvas.add(
            Shape::circle(at, h * 0.265)
                .gradient(PEARL, SILVER, Vec2::Y)
                .border(line(h) * 0.7, FACE),
        );
        canvas.text(
            label,
            Style::new(Family::Strong, h * 0.36),
            at,
            Align::Center,
            FACE,
        );
        for towards in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
            let angle = towards.x.atan2(-towards.y);
            let arrow = Shape::triangle(at + towards * h * 0.375, Vec2::new(h * 0.07, h * 0.045));
            canvas.add(arrow.rotate(angle).fill(PEARL));
        }
        return;
    }
    // Pressing a stick: cap seen from above with a ring closing on it.
    disc(canvas, at, h, PEARL.fade(0.92));
    canvas.add(Shape::ring(at, h * 0.39, line(h) * 0.8).fill(PEARL.fade(0.35)));
    canvas.text(
        label,
        Style::new(Family::Strong, h * 0.36),
        at,
        Align::Center,
        PEARL,
    );
}

fn draw_dpad(canvas: &mut Canvas, at: Vec2, h: f32, directions: &[Vec2]) {
    let long = h * 0.94;
    let short = h * 0.34;
    let radius = h * 0.08;
    let w = line(h);
    let arms = [Vec2::new(long, short), Vec2::new(short, long)];
    for size in arms {
        canvas.add(
            Shape::round(Rect::centered(at, size).grow(w * 0.5), radius).fill(PEARL.fade(0.92)),
        );
    }
    for size in arms {
        canvas.add(
            Shape::round(Rect::centered(at, size).grow(-w * 0.5), radius * 0.6)
                .fill(FACE.mix(SILVER, 0.08)),
        );
    }
    for &towards in directions {
        let size = towards.abs() * (long - short) * 0.5 + towards.perp().abs() * short;
        let arm = Rect::centered(at + towards * (long + short) * 0.25, size - w);
        canvas.add(Shape::round(arm, radius * 0.6).gradient(AETHER_PALE, AETHER, Vec2::Y));
    }
}

fn draw_menu(canvas: &mut Canvas, at: Vec2, h: f32, sony: bool) {
    if sony {
        let pill = Rect::centered(at, Vec2::new(h * 0.36, h * 0.72));
        canvas.add(
            Shape::round(pill, h * 0.18)
                .fill(FACE)
                .border(line(h), PEARL.fade(0.92)),
        );
    } else {
        disc(canvas, at, h, PEARL.fade(0.92));
    }
    let half = h * if sony { 0.07 } else { 0.17 };
    let gap = h * if sony { 0.1 } else { 0.13 };
    for i in [-1.0, 0.0, 1.0] {
        let y = Vec2::new(0.0, gap * i);
        canvas.add(
            Shape::line(at + y - Vec2::X * half, at + y + Vec2::X * half, line(h)).fill(PEARL),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::FontSet;

    #[test]
    fn styles_use_number_keys_and_the_horizontal_pad() {
        for (button, key) in [
            (Buttons::UNARMED, "1"),
            (Buttons::SWORD, "2"),
            (Buttons::PISTOLS, "3"),
        ] {
            assert_eq!(
                for_button(button, InputDevice::KeyboardMouse),
                Glyph::Physical(Physical::Key(key))
            );
        }
        for pad in [InputDevice::XboxPad, InputDevice::PlayStationPad] {
            for button in [Buttons::STYLE_PREV, Buttons::STYLE_NEXT] {
                assert_eq!(for_button(button, pad), Glyph::Styles(None, 3));
            }
        }
    }

    #[test]
    fn keys_show_what_is_printed_on_them() {
        let mut canvas = Canvas::new(FontSet::load().unwrap());
        assert_eq!(printed(&canvas, "Q"), "Q");
        canvas.key_names.insert("Q", "A".into());
        assert_eq!(printed(&canvas, "Q"), "A");
        assert_eq!(printed(&canvas, "Space"), "Space");
    }
}
