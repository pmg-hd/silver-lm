//! Slow roll of everyone behind the game, read from assets/ui/credits.json.

use anyhow::{Context, Result};
use glam::Vec2;
use serde::Deserialize;

use crate::anim::{Feel, Spring, smooth};
use crate::draw::{Align, Canvas, Ink, Rect};
use crate::theme::*;
use crate::widgets::{Cx, Hint, hints, ornament, veil};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roll {
    pub sections: Vec<Section>,
    /// Localisation keys of the closing lines.
    pub closing: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// Localisation key.
    pub title: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// Shown as is: names are never translated.
    pub name: String,
    /// Localisation key of what they did.
    #[serde(default)]
    pub role: Option<String>,
    /// Author of a library or asset.
    #[serde(default)]
    pub by: Option<String>,
    #[serde(default)]
    pub licence: Option<String>,
}

pub fn load() -> Result<Roll> {
    let text = slm_core::assets::read_text("ui/credits.json")?;
    serde_json::from_str(&text).context("ui/credits.json")
}

pub struct Credits {
    roll: Roll,
    position: f32,
    speed: Spring,
    /// Reached the end at least once.
    finished: bool,
}

/// Units per second.
const PACE: f32 = 58.0;

impl Credits {
    pub fn new(roll: Roll) -> Self {
        Self {
            roll,
            position: 0.0,
            speed: Spring::default(),
            finished: false,
        }
    }

    pub fn enter(&mut self) {
        self.position = 0.0;
        self.speed = Spring::at(PACE);
        self.finished = false;
    }

    /// Returns true when the player leaves.
    pub fn run(&mut self, cx: &mut Cx<'_>) -> bool {
        let size = cx.canvas.size;
        let shown = smooth(0.0, 0.5, cx.age);
        let saved = cx.canvas.push(Vec2::ZERO, shown);
        veil(cx.canvas, 0.7);
        cx.canvas.pop(saved);

        // Direction keys, stick and wheel take over from the slow drift.
        let steer = cx.intent.scroll;
        let target = if steer.abs() > 0.1 {
            steer * 900.0
        } else {
            PACE
        };
        let speed = self.speed.step(
            target,
            Feel {
                frequency: 1.4,
                damping: 1.0,
            },
            cx.dt,
        );
        self.position += speed * cx.dt - cx.intent.wheel * 90.0;

        let view = Rect::new(0.0, 60.0, size.x, size.y - 60.0 - 130.0);
        let saved = cx.canvas.push(Vec2::ZERO, shown);
        let clip = cx.canvas.push_clip(view, 110.0);
        let start = size.y * 0.52 - self.position;
        let end = self.draw(cx, Vec2::new(size.x * 0.5, start));
        cx.canvas.pop(clip);

        // The roll stops with the closing lines in the middle of the screen.
        let length = end - start;
        let limit = (length - 60.0).max(0.0);
        if self.position >= limit {
            self.position = limit;
            self.finished = true;
        }
        self.position = self.position.max(0.0);
        let list = [Hint::Back];
        let pressed = hints(cx, Vec2::new(size.x - 100.0, size.y - 58.0), &list);
        cx.canvas.pop(saved);
        cx.intent.back
            || (cx.intent.accept && self.finished)
            || (pressed.is_some() && cx.intent.click)
    }

    /// Lays out the roll from `top` and returns where it ends.
    fn draw(&self, cx: &mut Cx<'_>, top: Vec2) -> f32 {
        let mut y = top.y;
        let x = top.x;
        cx.canvas.logo(
            Vec2::new(x, y - 170.0),
            560.0,
            cx.logo_aspect,
            1.0,
            0.0,
            0.0,
        );
        y += 100.0;
        for section in &self.roll.sections {
            let title = cx.text.get(&section.title);
            cx.canvas.text(
                title,
                TAB.tracking(0.16),
                Vec2::new(x, y),
                Align::Center,
                Ink::from(GOLD),
            );
            ornament(cx.canvas, Vec2::new(x, y + 34.0), 190.0, 1.0);
            y += 98.0;
            // People get a line each; long lists of libraries and assets run in two columns.
            let columns = if section.entries.len() > 3 { 2 } else { 1 };
            for line in section.entries.chunks(columns) {
                let mut height = 0.0f32;
                for (i, entry) in line.iter().enumerate() {
                    let offset = if columns == 2 && line.len() == 2 {
                        i as f32 * 2.0 - 1.0
                    } else {
                        0.0
                    };
                    let at = Vec2::new(x + offset * 270.0, y);
                    height = height.max(draw_entry(cx.canvas, cx.text, entry, at, columns == 1));
                }
                y += height;
            }
            y += 86.0;
        }
        for (i, key) in self.roll.closing.iter().enumerate() {
            let style = if i == 0 { MENU } else { SMALL.tracking(0.06) };
            let ink = if i == 0 {
                Ink::from(PEARL).to(AETHER_PALE)
            } else {
                Ink::from(MUTED)
            };
            cx.canvas
                .text(cx.text.get(key), style, Vec2::new(x, y), Align::Center, ink);
            y += 58.0;
        }
        y
    }
}

fn draw_entry(
    canvas: &mut Canvas,
    text: &slm_core::i18n::Localizer,
    entry: &Entry,
    at: Vec2,
    large: bool,
) -> f32 {
    let mut y = at.y;
    if let Some(role) = &entry.role {
        canvas.text(
            text.get(role),
            SMALL.tracking(0.06),
            at.with_y(y),
            Align::Center,
            MUTED,
        );
        y += 38.0;
    }
    let style = if large { MENU } else { VALUE };
    canvas.text(&entry.name, style, at.with_y(y), Align::Center, PEARL);
    y += if large { 40.0 } else { 30.0 };
    let detail: Vec<&str> = [&entry.by, &entry.licence]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    if !detail.is_empty() {
        let line = detail.join(" · ");
        let width = if large { 1000.0 } else { 510.0 };
        canvas.text_fit(&line, SMALL, at.with_y(y), Align::Center, MUTED, width);
        y += 26.0;
    }
    y + if large { 44.0 } else { 30.0 } - at.y
}
