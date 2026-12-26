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
