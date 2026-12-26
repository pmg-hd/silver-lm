//! Immediate mode canvas: vector shapes and text in resolution independent units.

use glam::Vec2;

use crate::gpu::Instance;
use crate::text::layout::{self, CAP_HEIGHT};
use crate::text::{Atlas, Block, FontSet, Style, sdf};

/// sRGB colour with straight alpha.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const CLEAR: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    pub const fn hex(rgb: u32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
            g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
            b: (rgb & 0xFF) as f32 / 255.0,
            a: 1.0,
        }
    }

    /// Same colour, `alpha` times as opaque.
    pub fn fade(self, alpha: f32) -> Self {
        Self {
            a: self.a * alpha.clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let f = |a: f32, b: f32| a + (b - a) * t;
        Self {
            r: f(self.r, other.r),
            g: f(self.g, other.g),
            b: f(self.b, other.b),
            a: f(self.a, other.a),
        }
    }

    fn pack(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            min: Vec2::new(x, y),
            max: Vec2::new(x + width, y + height),
        }
    }

    pub fn centered(center: Vec2, size: Vec2) -> Self {
        Self {
            min: center - size * 0.5,
            max: center + size * 0.5,
        }
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn grow(&self, by: f32) -> Self {
        Self {
            min: self.min - by,
            max: self.max + by,
        }
    }

    pub fn contains(&self, p: Vec2) -> bool {
        p.cmpge(self.min).all() && p.cmplt(self.max).all()
    }

    pub fn intersect(&self, other: Rect) -> Self {
        Self {
            min: self.min.max(other.min),
            max: self.max.min(other.max),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
#[repr(u32)]
enum Kind {
    Round,
    Cut,
    Diamond,
    Star,
    Arc,
    Triangle,
    Eye,
    Text,
    Logo,
    Vignette,
}

/// A filled and / or outlined distance field shape.
#[derive(Clone, Copy)]
pub struct Shape {
    kind: Kind,
    center: Vec2,
    half: Vec2,
    corner: f32,
    rotation: f32,
    soft: f32,
    border_width: f32,
    /// Lengths inside `args` that must be scaled to pixels.
    args_in_units: bool,
    args: [f32; 4],
    gradient: [f32; 3],
    fill_a: Color,
    fill_b: Color,
    border: Color,
    additive: f32,
    frost: f32,
}

impl Shape {
    fn new(kind: Kind, center: Vec2, half: Vec2) -> Self {
        Self {
            kind,
            center,
            half,
            corner: 0.0,
            rotation: 0.0,
            soft: 0.0,
            border_width: 0.0,
            args_in_units: false,
            args: [0.0; 4],
            gradient: [0.0; 3],
            fill_a: Color::CLEAR,
            fill_b: Color::CLEAR,
            border: Color::CLEAR,
            additive: 0.0,
            frost: 0.0,
        }
    }

    pub fn rect(rect: Rect) -> Self {
        Self::new(Kind::Round, rect.center(), rect.size() * 0.5)
    }

    pub fn round(rect: Rect, radius: f32) -> Self {
        Self {
            corner: radius,
            ..Self::rect(rect)
        }
    }

    /// Panel with cut corners; `corners` scales the cut of top-left, top-right, bottom-right and
    /// bottom-left.
    pub fn cut(rect: Rect, cut: f32, corners: [f32; 4]) -> Self {
        let shape = Self::new(Kind::Cut, rect.center(), rect.size() * 0.5);
        Self {
            corner: cut,
            args: corners,
            ..shape
        }
    }

    pub fn diamond(center: Vec2, half: Vec2) -> Self {
        Self::new(Kind::Diamond, center, half)
    }

    /// Four-pointed sparkle.
    pub fn star(center: Vec2, half: Vec2) -> Self {
        Self {
            args: [0.13, 0.0, 0.0, 0.0],
            ..Self::new(Kind::Star, center, half)
        }
    }

    pub fn circle(center: Vec2, radius: f32) -> Self {
        Self {
            corner: radius,
            ..Self::new(Kind::Round, center, Vec2::splat(radius))
        }
    }

    /// Ring segment of outer `radius`, clockwise from `start` (0 = up) over `sweep` radians.
    pub fn arc(center: Vec2, radius: f32, thickness: f32, start: f32, sweep: f32) -> Self {
        Self {
            args: [thickness, start, sweep, 0.0],
            args_in_units: true,
            ..Self::new(Kind::Arc, center, Vec2::splat(radius))
        }
    }

    pub fn ring(center: Vec2, radius: f32, thickness: f32) -> Self {
        Self::arc(center, radius, thickness, 0.0, std::f32::consts::TAU + 1.0)
    }

    pub fn line(a: Vec2, b: Vec2, width: f32) -> Self {
        let along = b - a;
        let half = Vec2::new(along.length() + width, width) * 0.5;
        let shape = Self::new(Kind::Round, (a + b) * 0.5, half);
        Self {
            corner: width * 0.5,
            rotation: along.y.atan2(along.x),
            ..shape
        }
    }

    /// Isosceles triangle, tip up.
    pub fn triangle(center: Vec2, half: Vec2) -> Self {
        Self::new(Kind::Triangle, center, half)
    }

    pub fn eye(center: Vec2, half: Vec2) -> Self {
        Self::new(Kind::Eye, center, half)
    }

    /// Screen edge tint that starts at `inner` and is complete at `outer` (1 = middle of an edge).
    pub fn vignette(rect: Rect, inner: f32, outer: f32) -> Self {
        let shape = Self::new(Kind::Vignette, rect.center(), rect.size() * 0.5);
        Self {
            args: [inner, outer, 0.0, 0.0],
            ..shape
        }
    }

    pub fn fill(self, color: Color) -> Self {
        Self {
            fill_a: color,
            fill_b: color,
            ..self
        }
    }

    /// `direction` points from `from` to `to`; the gradient spans the whole shape.
    pub fn gradient(self, from: Color, to: Color, direction: Vec2) -> Self {
        Self {
            fill_a: from,
            fill_b: to,
            gradient: [direction.x, direction.y, 0.0],
            ..self
        }
    }

    pub fn border(self, width: f32, color: Color) -> Self {
        Self {
            border_width: width,
            border: color,
            ..self
        }
    }

    /// Blurs the edge over `soft` units on both sides: shadows and light pools.
    pub fn soft(self, soft: f32) -> Self {
        Self { soft, ..self }
    }

    pub fn rotate(self, radians: f32) -> Self {
        Self {
            rotation: self.rotation + radians,
            ..self
        }
    }

    /// Adds light instead of covering.
    pub fn glow(self) -> Self {
        Self {
            additive: 1.0,
            ..self
        }
    }

    /// Fills with the blurred scene; the fill colour becomes the tint and its alpha the strength.
    pub fn frost(self) -> Self {
        Self { frost: 1.0, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// How text is painted.
#[derive(Clone, Copy)]
pub struct Ink {
    pub color: Color,
    /// Colour at the bottom of the letters.
    pub to: Option<Color>,
    /// Extra stroke weight in em.
    pub weight: f32,
    /// Shadow colour, blur in em (up to 0.12) and downward offset in em.
    pub shadow: Option<(Color, f32, f32)>,
}

impl From<Color> for Ink {
    fn from(color: Color) -> Self {
        Self {
            color,
            to: None,
            weight: 0.0,
            shadow: None,
        }
    }
}

impl Ink {
    pub fn to(self, color: Color) -> Self {
        Self {
            to: Some(color),
            ..self
        }
    }

    /// Dark halo for text drawn straight on the scene.
    pub fn halo(self, strength: f32) -> Self {
        let color = Color::hex(0x050A14).fade(strength * self.color.a);
        Self {
            shadow: Some((color, 0.12, 0.02)),
            ..self
        }
    }
}

/// Inherited drawing state, see [`Canvas::push`].
#[derive(Clone, Copy)]
pub struct Saved {
    offset: Vec2,
    alpha: f32,
    clip: Rect,
    feather: f32,
}

pub struct Canvas {
    pub fonts: FontSet,
    pub atlas: Atlas,
    pub instances: Vec<Instance>,
    /// Screen size in units. The height is 1080 on every screen at least as wide as 3:2.
    pub size: Vec2,
    /// Physical pixels per unit.
    pub scale: f32,
    /// Aligns text baselines to pixels. Off for things that follow the moving world.
    pub snap: bool,
    /// What the player's keyboard has printed on a key, where it differs from the usual name.
    pub key_names: std::collections::BTreeMap<&'static str, String>,
    state: Saved,
}

impl Canvas {
    pub fn new(fonts: FontSet) -> Self {
        Self {
            fonts,
            atlas: Atlas::default(),
            instances: Vec::new(),
            size: Vec2::new(1920.0, 1080.0),
            scale: 1.0,
            snap: true,
            key_names: Default::default(),
            state: Saved {
                offset: Vec2::ZERO,
                alpha: 1.0,
                clip: Rect::default(),
                feather: 0.0,
            },
        }
    }

    pub fn begin(&mut self, pixels: (u32, u32)) {
        let pixels = Vec2::new(pixels.0.max(1) as f32, pixels.1.max(1) as f32);
        self.scale = (pixels.y / 1080.0).min(pixels.x / 1600.0);
        self.size = pixels / self.scale;
        self.snap = true;
        self.instances.clear();
        self.state = Saved {
            offset: Vec2::ZERO,
            alpha: 1.0,
            clip: Rect {
                min: Vec2::splat(-1e6),
                max: Vec2::splat(1e6),
            },
            feather: 0.0,
        };
        self.atlas.collect();
    }

    pub fn screen(&self) -> Rect {
        Rect {
            min: Vec2::ZERO,
            max: self.size,
        }
    }

    /// Moves and fades everything drawn until [`Canvas::pop`].
    #[must_use]
    pub fn push(&mut self, offset: Vec2, alpha: f32) -> Saved {
        let saved = self.state;
        self.state.offset += offset;
        self.state.alpha *= alpha.clamp(0.0, 1.0);
        saved
    }

    /// Clips to `rect`, fading over `feather` units inside its edges.
    #[must_use]
    pub fn push_clip(&mut self, rect: Rect, feather: f32) -> Saved {
        let saved = self.state;
        let o = self.state.offset;
        let moved = Rect {
            min: rect.min + o,
            max: rect.max + o,
        };
        self.state.clip = moved.intersect(self.state.clip);
        self.state.feather = feather;
        saved
    }

    pub fn pop(&mut self, saved: Saved) {
        self.state = saved;
    }

    /// Where `rect` ends up on screen, and only its visible part: for hit testing.
    pub fn visible(&self, rect: Rect) -> Rect {
        let o = self.state.offset;
        Rect {
            min: rect.min + o,
            max: rect.max + o,
        }
        .intersect(self.state.clip)
    }

    pub fn add(&mut self, shape: Shape) {
        let alpha = self.state.alpha;
        // Shapes that shrink to nothing would still leave an antialiased speck.
        if alpha <= 0.002 || shape.half.min_element() < 0.05 {
            return;
        }
        let s = self.scale;
        let center = (shape.center + self.state.offset) * s;
        let mut args = shape.args;
        if shape.args_in_units {
            args[0] *= s;
        }
        self.instances.push(Instance {
            rect: [center.x, center.y, shape.half.x * s, shape.half.y * s],
            shape: [
                shape.corner * s,
                shape.rotation,
                shape.soft * s,
                shape.border_width * s,
            ],
            args,
            clip: self.clip_pixels(),
            uv: [shape.gradient[0], shape.gradient[1], shape.gradient[2], 0.0],
            fill_a: shape.fill_a.pack(),
            fill_b: shape.fill_b.pack(),
            border: shape.border.pack(),
            mix: self.mix(shape.additive, shape.frost),
            kind: [shape.kind as u32, 0],
        });
    }

    /// Line that is exactly one physical pixel (or `width` units if thicker) and never blurred.
    pub fn hairline(&mut self, from: Vec2, length: f32, width: f32, color: Color, to: Color) {
        let s = self.scale;
        let thickness = (width * s).round().max(1.0) / s;
        let o = self.state.offset.y;
        let y = ((from.y + o) * s).round() / s - o;
        let rect = Rect::new(from.x, y, length, thickness);
        self.add(Shape::rect(rect).gradient(color, to, Vec2::X));
    }

    /// The logo, `width` units wide. `reveal` uncovers it from the crystal outwards, `glint`
    /// moves a reflection across it (0..1), `flash` brightens it.
    pub fn logo(
        &mut self,
        center: Vec2,
        width: f32,
        aspect: f32,
        reveal: f32,
        glint: f32,
        flash: f32,
    ) {
        let mut shape = Shape::new(Kind::Logo, center, Vec2::new(width, width / aspect) * 0.5);
        shape.args = [reveal, glint, flash, 0.0];
        self.add(shape.fill(Color::hex(0xFFFFFF)));
    }

    pub fn measure(&mut self, text: &str, style: Style) -> f32 {
        layout::measure(&mut self.fonts, text, style)
    }

    pub fn layout(&mut self, text: &str, style: Style, max_width: f32) -> Block {
        layout::layout(&mut self.fonts, text, style, max_width)
    }

    /// Single line; `at.y` is the middle of its capitals. Returns its width.
    pub fn text(
        &mut self,
        text: &str,
        style: Style,
        at: Vec2,
        align: Align,
        ink: impl Into<Ink>,
    ) -> f32 {
        let block = self.layout(text, style, f32::INFINITY);
        let top = at - Vec2::new(0.0, block.line_height * 0.5);
        self.block(&block, top, align, ink.into(), |_| (Vec2::ZERO, 1.0));
        block.width
    }

    /// Like [`Canvas::text`], shrunk if needed so it never exceeds `max_width`.
    pub fn text_fit(
        &mut self,
        text: &str,
        style: Style,
        at: Vec2,
        align: Align,
        ink: impl Into<Ink>,
        max_width: f32,
    ) -> f32 {
        let width = self.measure(text, style);
        let size = style.size * (max_width / width.max(1.0)).min(1.0);
        self.text(text, Style { size, ..style }, at, align, ink)
    }

    /// Wrapped text from its top edge. Returns its height.
    pub fn paragraph(
        &mut self,
        text: &str,
        style: Style,
        top: Vec2,
        width: f32,
        align: Align,
        ink: impl Into<Ink>,
    ) -> f32 {
        let block = self.layout(text, style, width);
        self.block(&block, top, align, ink.into(), |_| (Vec2::ZERO, 1.0));
        block.height
    }

    /// Draws laid out text. `effect` gives the offset and opacity of each character.
    pub fn block(
        &mut self,
        block: &Block,
        top: Vec2,
        align: Align,
        ink: Ink,
        effect: impl Fn(usize) -> (Vec2, f32),
    ) {
        if ink.shadow.is_some() {
            self.glyphs(block, top, align, ink, &effect, true);
        }
        self.glyphs(block, top, align, ink, &effect, false);
    }

    fn glyphs(
        &mut self,
        block: &Block,
        top: Vec2,
        align: Align,
        ink: Ink,
        effect: &impl Fn(usize) -> (Vec2, f32),
        shadow: bool,
    ) {
        let s = self.scale;
        let clip = self.clip_pixels();
        for (i, line) in block.lines.iter().enumerate() {
            let left = match align {
                Align::Left => 0.0,
                Align::Center => -line.width * 0.5,
                Align::Right => -line.width,
            };
            let start =
                (top + self.state.offset + Vec2::new(left, i as f32 * block.line_height)) * s;
            for glyph in &line.glyphs {
                let Some(slot) = self.atlas.slot(&self.fonts, glyph.font, glyph.id) else {
                    continue;
                };
                let (shift, fade) = effect(glyph.index);
                let em = glyph.size * s;
                // The first glyph's size decides the baseline so mixed scripts share it.
                let cap = line.glyphs[0].size * CAP_HEIGHT * 0.5;
                let mut pen = start + Vec2::new(glyph.x, block.line_height * 0.5 + cap) * s;
                if self.snap {
                    pen.y = pen.y.round();
                }
                pen += shift * s + Vec2::new(0.0, glyph.shift * em);
                let mut color = ink.color;
                let mut to = ink.to.unwrap_or(ink.color);
                let mut soft = 0.0;
                if let (true, Some((dark, blur, drop))) = (shadow, ink.shadow) {
                    (color, to) = (dark, dark);
                    pen.y += drop * em;
                    // The field ends at RANGE / 2 texels, a wider blur would show its border.
                    soft = (blur * em).min(sdf::RANGE * 0.46 / sdf::EM * em).max(0.75);
                }
                let min = pen + Vec2::from(slot.min) * em;
                let max = pen + Vec2::from(slot.max) * em;
                let (center, half) = ((min + max) * 0.5, (max - min) * 0.5);
                let cap_top = pen.y - CAP_HEIGHT * em;
                let mut mix = self.mix(0.0, 0.0);
                mix[3] = (f32::from(mix[3]) * fade.clamp(0.0, 1.0)) as u8;
                if mix[3] == 0 {
                    continue;
                }
                self.instances.push(Instance {
                    rect: [center.x, center.y, half.x, half.y],
                    shape: [0.0, 0.0, soft, 0.0],
                    args: [
                        sdf::RANGE / sdf::EM * em,
                        (glyph.weight + ink.weight) * em,
                        cap_top,
                        pen.y,
                    ],
                    clip,
                    uv: slot.texels,
                    fill_a: color.pack(),
                    fill_b: to.pack(),
                    border: [0; 4],
                    mix,
                    kind: [Kind::Text as u32, slot.page],
                });
            }
        }
    }

    fn mix(&self, additive: f32, frost: f32) -> [u8; 4] {
        let feather = (self.state.feather * self.scale / 255.0).min(1.0);
        [additive, frost, feather, self.state.alpha].map(|v| (v * 255.0).round() as u8)
    }

    fn clip_pixels(&self) -> [f32; 4] {
        let Rect { min, max } = self.state.clip;
        [min.x, min.y, max.x, max.y].map(|v| v * self.scale)
    }
}
