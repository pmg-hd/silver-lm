//! Glyph atlas: shelf packing, background generation and pending uploads.

use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::{Receiver, Sender, channel};

use rayon::prelude::*;
use ttf_parser::{Face, GlyphId};

use super::font::{Family, FontId, FontSet};
use super::sdf::{self, Bitmap};

pub const PAGE: u32 = 2048;

/// Where a glyph lives in the atlas and where it goes relative to the pen, in em.
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub page: u32,
    /// Texels: min.x, min.y, max.x, max.y.
    pub texels: [f32; 4],
    pub min: [f32; 2],
    pub max: [f32; 2],
}

pub struct Upload {
    pub page: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

type Key = (FontId, GlyphId);

pub struct Atlas {
    slots: HashMap<Key, Option<Slot>>,
    page: u32,
    cursor: (u32, u32),
    shelf: u32,
    uploads: Vec<Upload>,
    finished: Receiver<(Key, Option<Bitmap>)>,
    background: Sender<(Key, Option<Bitmap>)>,
}

impl Default for Atlas {
    fn default() -> Self {
        let (background, finished) = channel();
        Self {
            slots: HashMap::new(),
            page: 0,
            cursor: (0, 0),
            shelf: 0,
            uploads: Vec::new(),
            finished,
            background,
        }
    }
}

impl Atlas {
    pub fn pages(&self) -> u32 {
        self.page + 1
    }

    /// Starts generating `chars` on the thread pool. Anything needed before it is ready is
    /// generated on the spot by [`Atlas::slot`], so text is never missing.
    pub fn prewarm(&self, fonts: &mut FontSet, chars: &BTreeSet<char>) {
        let mut jobs: Vec<Key> = [Family::Body, Family::Strong, Family::Display]
            .into_iter()
            .flat_map(|family| chars.iter().map(move |c| (family, *c)))
            .filter_map(|(family, c)| fonts.resolve(family, c))
            .map(|(link, glyph, _)| (link.font, glyph))
            .collect();
        jobs.sort_unstable();
        jobs.dedup();
        for group in jobs.chunk_by(|a, b| a.0 == b.0) {
            let data = fonts.font(group[0].0).data();
            let group = group.to_vec();
            let sender = self.background.clone();
            rayon::spawn(move || {
                let face = Face::parse(&data, 0).expect("validated when the font was loaded");
                group.par_iter().for_each_with(sender, |sender, key| {
                    // The receiver only goes away when the whole UI does.
                    let _ = sender.send((*key, sdf::rasterize(&face, key.1)));
                });
            });
        }
    }

    /// Stores what the background jobs have finished since the last call.
    pub fn collect(&mut self) {
        while let Ok((key, bitmap)) = self.finished.try_recv() {
            if !self.slots.contains_key(&key) {
                self.insert(key, bitmap);
            }
        }
    }

    pub fn slot(&mut self, fonts: &FontSet, font: FontId, glyph: GlyphId) -> Option<Slot> {
        let key = (font, glyph);
        match self.slots.get(&key) {
            Some(slot) => *slot,
            None => self.insert(key, sdf::rasterize(&fonts.font(font).face(), glyph)),
        }
    }

    pub fn take_uploads(&mut self) -> Vec<Upload> {
        std::mem::take(&mut self.uploads)
    }

    fn insert(&mut self, key: Key, bitmap: Option<Bitmap>) -> Option<Slot> {
        let slot = bitmap.map(|bitmap| {
            let (x, y) = self.allocate(bitmap.width, bitmap.height);
            let texels = [x, y, x + bitmap.width, y + bitmap.height].map(|v| v as f32);
            let [left, top] = bitmap.origin;
            let slot = Slot {
                page: self.page,
                texels,
                min: [left, top],
                max: [
                    left + bitmap.width as f32 / sdf::EM,
                    top + bitmap.height as f32 / sdf::EM,
                ],
            };
            let Bitmap {
                width,
                height,
                pixels,
                ..
            } = bitmap;
            self.uploads.push(Upload {
                page: self.page,
                x,
                y,
                width,
                height,
                pixels,
            });
            slot
        });
        self.slots.insert(key, slot);
        slot
    }

    fn allocate(&mut self, width: u32, height: u32) -> (u32, u32) {
        if self.cursor.0 + width > PAGE {
            self.cursor = (0, self.cursor.1 + self.shelf);
            self.shelf = 0;
        }
        if self.cursor.1 + height > PAGE {
            self.page += 1;
            self.cursor = (0, 0);
            self.shelf = 0;
        }
        let place = self.cursor;
        self.cursor.0 += width;
        self.shelf = self.shelf.max(height);
        place
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocations_do_not_overlap() {
        let mut atlas = Atlas::default();
        let mut used = Vec::new();
        for i in 0..4000u32 {
            let (w, h) = (20 + i * 7 % 50, 20 + i * 13 % 55);
            let (x, y) = atlas.allocate(w, h);
            assert!(x + w <= PAGE && y + h <= PAGE);
            used.push((atlas.page, x, y, w, h));
        }
        for (i, a) in used.iter().enumerate() {
            for b in &used[i + 1..] {
                let apart = a.0 != b.0
                    || a.1 + a.3 <= b.1
                    || b.1 + b.3 <= a.1
                    || a.2 + a.4 <= b.2
                    || b.2 + b.4 <= a.2;
                assert!(apart, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn background_and_direct_generation_agree() {
        let mut fonts = FontSet::load().unwrap();
        let mut atlas = Atlas::default();
        atlas.prewarm(&mut fonts, &"Silver 銀".chars().collect());
        let (link, glyph, _) = fonts.resolve(Family::Body, 'S').unwrap();
        let direct = atlas.slot(&fonts, link.font, glyph).unwrap();
        // Six letters and a space in three Latin fonts plus one kanji in two Japanese ones.
        for _ in 0..200 {
            atlas.collect();
            if atlas.slots.len() == 7 * 3 + 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let after = atlas.slot(&fonts, link.font, glyph).unwrap();
        assert_eq!(direct.texels, after.texels);
        assert_eq!(atlas.take_uploads().len(), 20);
    }
}
