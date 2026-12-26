//! Font files, metrics and kerning.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use ttf_parser::{Face, GlyphId, Tag, gpos::PairAdjustment, gpos::PositioningSubtable};

/// Typographic role. Each one is a chain of fonts: Latin first, Japanese as fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// Inscriptional capitals that match the logo: titles, menu entries, area cards.
    Display,
    /// Running text.
    Body,
    /// Emphasis: speaker names, key caps, table headers.
    Strong,
}

pub type FontId = u8;

/// One link of a fallback chain.
#[derive(Clone, Copy)]
pub struct Link {
    pub font: FontId,
    /// Size correction so both scripts look equally large side by side.
    pub scale: f32,
    /// Extra stroke weight in em, compensates for the lighter Japanese cuts.
    pub weight: f32,
    /// Baseline correction in em, positive moves down.
    pub shift: f32,
}

const FILES: [&str; 5] = [
    "fonts/Cinzel-Medium.ttf",
    "fonts/Figtree-Medium.ttf",
    "fonts/Figtree-SemiBold.ttf",
    "fonts/NotoSerifJP-Regular.otf",
    "fonts/NotoSansJP-Regular.otf",
];

const fn link(font: FontId, scale: f32, weight: f32, shift: f32) -> Link {
    Link {
        font,
        scale,
        weight,
        shift,
    }
}

impl Family {
    pub fn chain(self) -> [Link; 2] {
        match self {
            Family::Display => [link(0, 1.0, 0.0, 0.0), link(3, 0.94, 0.010, 0.02)],
            Family::Body => [link(1, 1.0, 0.0, 0.0), link(4, 0.94, 0.010, 0.02)],
            Family::Strong => [link(2, 1.0, 0.0, 0.0), link(4, 0.94, 0.024, 0.02)],
        }
    }
}

pub struct Font {
    data: Arc<[u8]>,
    units: f32,
    glyphs: HashMap<char, Option<(GlyphId, f32)>>,
    kerning: HashMap<(GlyphId, GlyphId), f32>,
    has_kerning: bool,
}

impl Font {
    fn new(data: Vec<u8>) -> Result<Self> {
        let face = Face::parse(&data, 0)?;
        let units = f32::from(face.units_per_em());
        let has_kerning = face.tables().gpos.is_some();
        Ok(Self {
            units,
            has_kerning,
            glyphs: HashMap::new(),
            kerning: HashMap::new(),
            data: data.into(),
        })
    }

    /// Parsing only reads the table directory, so faces are created on demand instead of stored.
    pub fn face(&self) -> Face<'_> {
        Face::parse(&self.data, 0).expect("validated when the font was loaded")
    }

    /// Shared file contents, for rasterising on other threads.
    pub fn data(&self) -> Arc<[u8]> {
        self.data.clone()
    }

    /// Glyph and advance in em.
    pub fn glyph(&mut self, c: char) -> Option<(GlyphId, f32)> {
        if let Some(found) = self.glyphs.get(&c) {
            return *found;
        }
        let face = self.face();
        let found = face.glyph_index(c).map(|id| {
            (
                id,
                f32::from(face.glyph_hor_advance(id).unwrap_or_default()) / self.units,
            )
        });
        self.glyphs.insert(c, found);
        found
    }

    /// Pair adjustment in em.
    pub fn kern(&mut self, left: GlyphId, right: GlyphId) -> f32 {
        if !self.has_kerning {
            return 0.0;
        }
        if let Some(k) = self.kerning.get(&(left, right)) {
            return *k;
        }
        let k = f32::from(pair_adjustment(&self.face(), left, right)) / self.units;
        self.kerning.insert((left, right), k);
        k
    }
}

fn pair_adjustment(face: &Face<'_>, left: GlyphId, right: GlyphId) -> i16 {
    let Some(gpos) = face.tables().gpos else {
        return 0;
    };
    let kern = Tag::from_bytes(b"kern");
    let lookups = gpos
        .features
        .into_iter()
        .filter(|f| f.tag == kern)
        .flat_map(|f| f.lookup_indices);
    let mut seen = Vec::new();
    for index in lookups {
        // The same lookup is listed once per script and language.
        if seen.contains(&index) {
            continue;
        }
        seen.push(index);
        let Some(lookup) = gpos.lookups.get(index) else {
            continue;
        };
        for subtable in lookup.subtables.into_iter::<PositioningSubtable<'_>>() {
            let PositioningSubtable::Pair(pair) = subtable else {
                continue;
            };
            let Some(coverage) = pair.coverage().get(left) else {
                continue;
            };
            let value = match pair {
                PairAdjustment::Format1 { sets, .. } => sets
                    .get(coverage)
                    .and_then(|set| set.get(right))
                    .map(|(first, _)| first),
                PairAdjustment::Format2 {
                    classes, matrix, ..
                } => matrix
                    .get((classes.0.get(left), classes.1.get(right)))
                    .map(|(first, _)| first),
            };
            if let Some(value) = value {
                return value.x_advance;
            }
        }
    }
    0
}

pub struct FontSet {
    fonts: Vec<Font>,
}

impl FontSet {
    pub fn load() -> Result<Self> {
        let fonts = FILES
            .iter()
            .map(|file| {
                Font::new(slm_core::assets::read_bytes(file)?).with_context(|| (*file).to_owned())
            })
            .collect::<Result<_>>()?;
        Ok(Self { fonts })
    }

    pub fn font(&self, id: FontId) -> &Font {
        &self.fonts[usize::from(id)]
    }

    pub fn font_mut(&mut self, id: FontId) -> &mut Font {
        &mut self.fonts[usize::from(id)]
    }

    /// First font of the chain that has `c`; `None` if no font does.
    pub fn resolve(&mut self, family: Family, c: char) -> Option<(Link, GlyphId, f32)> {
        family.chain().into_iter().find_map(|link| {
            let (glyph, advance) = self.font_mut(link.font).glyph(c)?;
            Some((link, glyph, advance * link.scale))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kerning_pairs_are_read_from_gpos() {
        let mut fonts = FontSet::load().unwrap();
        for id in [0, 1, 2] {
            let font = fonts.font_mut(id);
            let (a, _) = font.glyph('A').unwrap();
            let (v, _) = font.glyph('V').unwrap();
            let (h, _) = font.glyph('H').unwrap();
            assert!(font.kern(a, v) < -0.01, "font {id} should tighten AV");
            assert!(font.kern(h, h).abs() < 0.01, "font {id} should not kern HH");
        }
    }

    #[test]
    fn japanese_falls_back_and_latin_does_not() {
        let mut fonts = FontSet::load().unwrap();
        assert_eq!(fonts.resolve(Family::Display, 'S').unwrap().0.font, 0);
        assert_eq!(fonts.resolve(Family::Display, '銀').unwrap().0.font, 3);
        assert_eq!(fonts.resolve(Family::Body, '銀').unwrap().0.font, 4);
        assert!(fonts.resolve(Family::Body, '\u{10FFFF}').is_none());
    }
}
