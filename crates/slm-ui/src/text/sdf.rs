//! Multi-channel distance fields from font outlines.
//!
//! RGB hold the MSDF (sharp corners at any size), alpha the plain distance (soft shadows, glow).

use fdsm::bezier::{Point, Segment, scanline::FillRule};
use fdsm::correct_error::{ErrorCorrectionConfig, correct_error_mtsdf};
use fdsm::generate::generate_mtsdf;
use fdsm::render::correct_sign_mtsdf;
use fdsm::shape::{Contour, Shape};
use image::Rgba32FImage;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// Texels per em.
pub const EM: f32 = 48.0;
/// Width of the encoded distance range in texels; half of it lies outside the outline.
pub const RANGE: f32 = 12.0;

pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    /// RGBA8, first row on top.
    pub pixels: Vec<u8>,
    /// Left and top edge relative to the pen on the baseline, in em (y down).
    pub origin: [f32; 2],
}

/// Returns `None` for glyphs without ink such as spaces.
pub fn rasterize(face: &Face<'_>, glyph: GlyphId) -> Option<Bitmap> {
    let scale = f64::from(EM) / f64::from(face.units_per_em());
    let mut outline = Outline::default();
    let bounds = face.outline_glyph(glyph, &mut outline)?;
    outline.finish();

    let pad = f64::from(RANGE) / 2.0 + 0.5;
    let left = (f64::from(bounds.x_min) * scale - pad).floor();
    let bottom = (f64::from(bounds.y_min) * scale - pad).floor();
    let width = ((f64::from(bounds.x_max) * scale + pad).ceil() - left) as u32;
    let height = ((f64::from(bounds.y_max) * scale + pad).ceil() - bottom) as u32;

    let place = |p: Point| Point::new(p.x * scale - left, p.y * scale - bottom);
    let shape = outline.into_shape(place)?;
    let colored = Shape::edge_coloring_simple(shape, 0.03, 69_441_337_420);
    let prepared = colored.prepare();
    let range = f64::from(RANGE);
    let mut field = Rgba32FImage::new(width, height);
    generate_mtsdf(&prepared, range, &mut field);
    correct_error_mtsdf(
        &mut field,
        &colored,
        &prepared,
        range,
        &ErrorCorrectionConfig::default(),
    );
    correct_sign_mtsdf(&mut field, &prepared, FillRule::Nonzero);

    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for row in field.rows().rev() {
        pixels.extend(
            row.flat_map(|p| p.0)
                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8),
        );
    }
    let origin = [left as f32 / EM, -(bottom as f32 + height as f32) / EM];
    Some(Bitmap {
        width,
        height,
        pixels,
        origin,
    })
}

#[derive(Clone, Copy)]
enum Curve {
    Line(Point, Point),
    Quad(Point, Point, Point),
    Cubic(Point, Point, Point, Point),
}

impl Curve {
    fn reversed(self) -> Self {
        match self {
            Curve::Line(a, b) => Curve::Line(b, a),
            Curve::Quad(a, b, c) => Curve::Quad(c, b, a),
            Curve::Cubic(a, b, c, d) => Curve::Cubic(d, c, b, a),
        }
    }

    fn ends(self) -> (Point, Point) {
        match self {
            Curve::Line(a, b) | Curve::Quad(a, _, b) | Curve::Cubic(a, _, _, b) => (a, b),
        }
    }

    fn segment(self, place: &impl Fn(Point) -> Point) -> Segment {
        match self {
            Curve::Line(a, b) => Segment::line(place(a), place(b)),
            Curve::Quad(a, b, c) => Segment::quad(place(a), place(b), place(c)),
            Curve::Cubic(a, b, c, d) => Segment::cubic(place(a), place(b), place(c), place(d)),
        }
    }
}

#[derive(Default)]
struct Outline {
    contours: Vec<Vec<Curve>>,
    current: Vec<Curve>,
    start: Point,
    pen: Point,
}

fn point(x: f32, y: f32) -> Point {
    Point::new(f64::from(x), f64::from(y))
}

impl Outline {
    fn push(&mut self, curve: Curve) {
        let (_, end) = curve.ends();
        // Zero length pieces have no direction and break corner detection.
        if (end - self.pen).norm() > 1e-6 || !matches!(curve, Curve::Line(..)) {
            self.current.push(curve);
        }
        self.pen = end;
    }

    fn finish(&mut self) {
        if !self.current.is_empty() {
            self.contours.push(std::mem::take(&mut self.current));
        }
    }

    /// CFF and TrueType wind their outer contours in opposite directions; the field expects one.
    fn into_shape(self, place: impl Fn(Point) -> Point) -> Option<Shape<Contour>> {
        let area: f64 = self
            .contours
            .iter()
            .flatten()
            .map(|c| c.ends())
            .map(|(a, b)| a.x * b.y - b.x * a.y)
            .sum();
        let contours: Vec<Contour> = self
            .contours
            .into_iter()
            .map(|mut contour| {
                if area > 0.0 {
                    contour.reverse();
                    contour.iter_mut().for_each(|c| *c = c.reversed());
                }
                Contour {
                    segments: contour.into_iter().map(|c| c.segment(&place)).collect(),
                }
            })
            .collect();
        (!contours.is_empty()).then_some(Shape { contours })
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.finish();
        self.start = point(x, y);
        self.pen = self.start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.push(Curve::Line(self.pen, point(x, y)));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.push(Curve::Quad(self.pen, point(x1, y1), point(x, y)));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.push(Curve::Cubic(
            self.pen,
            point(x1, y1),
            point(x2, y2),
            point(x, y),
        ));
    }

    fn close(&mut self) {
        self.push(Curve::Line(self.pen, self.start));
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::font::FontSet;

    fn coverage(bitmap: &Bitmap) -> f32 {
        let inside = bitmap.pixels.chunks(4).filter(|p| p[3] > 127).count();
        inside as f32 / (bitmap.width * bitmap.height) as f32
    }

    /// Both winding conventions must give ink inside the outline and nothing at the border.
    #[test]
    fn sign_is_right_for_truetype_and_cff() {
        let mut fonts = FontSet::load().unwrap();
        for (id, c) in [(0, 'O'), (1, 'g'), (2, '8'), (3, '銀'), (4, '回')] {
            let (glyph, _) = fonts.font_mut(id).glyph(c).unwrap();
            let bitmap = rasterize(&fonts.font(id).face(), glyph).unwrap();
            let ink = coverage(&bitmap);
            assert!((0.05..0.6).contains(&ink), "{c}: {ink}");
            assert!(bitmap.pixels[3] < 40, "{c}: corner should be outside");
            for px in bitmap.pixels.chunks(4) {
                let (r, g, b) = (px[0], px[1], px[2]);
                let median = r.max(g).min(r.min(g).max(b));
                // Away from the edge both fields must agree on what is inside.
                if px[3].abs_diff(127) > 24 {
                    assert_eq!(median > 127, px[3] > 127, "{c}");
                }
            }
        }
    }

    #[test]
    fn space_has_no_bitmap() {
        let mut fonts = FontSet::load().unwrap();
        let (glyph, _) = fonts.font_mut(1).glyph(' ').unwrap();
        assert!(rasterize(&fonts.font(1).face(), glyph).is_none());
    }
}
