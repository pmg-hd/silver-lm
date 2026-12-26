//! Palette and type scale, in units of a 1080 line screen.

use crate::draw::Color;
use crate::text::{Family, Style};

pub const PEARL: Color = Color::hex(0xF5F8FC);
pub const SILVER: Color = Color::hex(0xC6D1DF);
pub const MUTED: Color = Color::hex(0x9DAEC4);
pub const INK: Color = Color::hex(0x0A1220);
pub const GLASS: Color = Color::hex(0x101D33);
pub const AETHER: Color = Color::hex(0x4FC3F7);
pub const AETHER_PALE: Color = Color::hex(0xB6E8FF);
pub const GOLD: Color = Color::hex(0xE6C680);
pub const CORAL: Color = Color::hex(0xFF7D66);
pub const LAVENDER: Color = Color::hex(0xCDBDFF);
pub const BLACK: Color = Color::hex(0x000000);

pub const HEADING: Style = Style::new(Family::Display, 46.0)
    .tracking(0.06)
    .leading(1.2);
pub const MENU: Style = Style::new(Family::Display, 34.0)
    .tracking(0.05)
    .leading(1.2);
pub const LABEL: Style = Style::new(Family::Body, 24.0);
pub const VALUE: Style = Style::new(Family::Strong, 22.0).tracking(0.01);
pub const TEXT: Style = Style::new(Family::Body, 22.0).leading(1.5);
pub const TAB: Style = Style::new(Family::Strong, 22.0).tracking(0.04);
pub const SECTION: Style = Style::new(Family::Strong, 17.0).tracking(0.16);
pub const SMALL: Style = Style::new(Family::Body, 19.0).tracking(0.02);
pub const SUBTITLE: Style = Style::new(Family::Body, 34.0).leading(1.32);
pub const SPEAKER: Style = Style::new(Family::Strong, 24.0).tracking(0.06);

/// Enlarges text read while playing on small screens and windows, where the type scale alone
/// would leave it too small. `scale` is the number of pixels per unit, `wish` the size the player
/// asked for in the options.
pub fn legible(style: Style, scale: f32, wish: f32) -> Style {
    /// Smallest comfortable subtitle, in pixels.
    const PIXELS: f32 = 28.0;
    let factor = (PIXELS / (SUBTITLE.size * scale.max(1e-3))).clamp(1.0, 1.35);
    Style {
        size: style.size * factor * wish,
        ..style
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitles_grow_only_on_small_screens() {
        assert_eq!(legible(SUBTITLE, 1.0, 1.0).size, SUBTITLE.size);
        assert_eq!(legible(SUBTITLE, 2.0, 1.0).size, SUBTITLE.size);
        assert!((legible(SUBTITLE, 720.0 / 1080.0, 1.0).size * 720.0 / 1080.0 - 28.0).abs() < 0.01);
        assert!(legible(SUBTITLE, 0.1, 1.0).size < SUBTITLE.size * 1.4);
        assert_eq!(legible(SUBTITLE, 1.0, 1.5).size, SUBTITLE.size * 1.5);
    }
}
