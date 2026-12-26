//! Line breaking and glyph placement.

use ttf_parser::GlyphId;

use super::font::{Family, FontId, FontSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub family: Family,
    pub size: f32,
    /// Letter spacing in em.
    pub tracking: f32,
    /// Line height in em.
    pub leading: f32,
}

impl Style {
    pub const fn new(family: Family, size: f32) -> Self {
        Self {
            family,
            size,
            tracking: 0.0,
            leading: 1.35,
        }
    }

    pub const fn tracking(self, tracking: f32) -> Self {
        Self { tracking, ..self }
    }

    pub const fn leading(self, leading: f32) -> Self {
        Self { leading, ..self }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub font: FontId,
    pub id: GlyphId,
    /// Pen position on the baseline, relative to the start of its line.
    pub x: f32,
    pub size: f32,
    pub weight: f32,
    pub shift: f32,
    /// Position of the character in the text, for staggered reveals.
    pub index: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Line {
    pub glyphs: Vec<Glyph>,
    pub width: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Block {
    pub lines: Vec<Line>,
    pub width: f32,
    pub height: f32,
    pub line_height: f32,
}

/// Capitals of every shipped font are 0.70 em tall; text is centred on them, not on the em box.
pub const CAP_HEIGHT: f32 = 0.70;

struct Placed {
    c: char,
    glyph: Option<Glyph>,
    /// Pen before the character and right edge of its advance, on one endless line.
    start: f32,
    end: f32,
}

/// Breaks `text` into the fewest lines that fit `max_width`, then evens them out.
pub fn layout(fonts: &mut FontSet, text: &str, style: Style, max_width: f32) -> Block {
    let mut block = Block {
        line_height: style.size * style.leading,
        ..Block::default()
    };
    let mut first = 0;
    for paragraph in text.split('\n') {
        let placed = place(fonts, paragraph, style);
        for range in break_lines(&placed, max_width, style.size) {
            let origin = placed[range.clone()].first().map_or(0.0, |p| p.start);
            let mut line = Line::default();
            for item in &placed[range] {
                if !item.c.is_whitespace() {
                    line.width = item.end - origin;
                }
                line.glyphs.extend(item.glyph.map(|g| Glyph {
                    x: g.x - origin,
                    index: g.index + first,
                    ..g
                }));
            }
            block.width = block.width.max(line.width);
            block.lines.push(line);
        }
        first += paragraph.chars().count() + 1;
    }
    block.height = block.lines.len() as f32 * block.line_height;
    block
}

/// Width of a single line without building it.
pub fn measure(fonts: &mut FontSet, text: &str, style: Style) -> f32 {
    place(fonts, text, style)
        .iter()
        .rfind(|p| !p.c.is_whitespace())
        .map_or(0.0, |p| p.end)
}

fn place(fonts: &mut FontSet, text: &str, style: Style) -> Vec<Placed> {
    let mut pen = 0.0;
    let mut previous: Option<(FontId, GlyphId)> = None;
    let mut out = Vec::with_capacity(text.len());
    for (index, c) in text.chars().enumerate() {
        let found = fonts
            .resolve(style.family, c)
            .or_else(|| fonts.resolve(style.family, '?'));
        let Some((link, id, advance)) = found else {
            continue;
        };
        let size = style.size * link.scale;
        if let Some((font, left)) = previous
            && font == link.font
        {
            pen += fonts.font_mut(font).kern(left, id) * size;
        }
        let glyph = Glyph {
            font: link.font,
            id,
            x: pen,
            size,
            weight: link.weight,
            shift: link.shift,
            index,
        };
        let end = pen + advance * style.size;
        out.push(Placed {
            c,
            glyph: (!c.is_whitespace()).then_some(glyph),
            start: pen,
            end,
        });
        // Tracking belongs between letters, so it never counts towards the line width.
        pen = end + style.tracking * style.size;
        previous = Some((link.font, id));
    }
    out
}

/// Fewest lines first, then the most even split that avoids cutting phrases; returns the lines as
/// ranges of characters.
fn break_lines(placed: &[Placed], max_width: f32, size: f32) -> Vec<std::ops::Range<usize>> {
    let n = placed.len();
    let width = |from: usize, to: usize| {
        let last = placed[from..to].iter().rfind(|p| !p.c.is_whitespace());
        last.map_or(0.0, |last| last.end - placed[from].start)
    };
    if width(0, n) <= max_width {
        return std::iter::once(0..n).collect();
    }
    let mut stops: Vec<(usize, f32)> = vec![(0, 0.0)];
    stops.extend((1..n).filter_map(|i| {
        let (a, b) = (placed[i - 1].c, placed[i].c);
        // After a space, what matters is how the word before it ends.
        let ends = if a.is_whitespace() && i > 1 {
            placed[i - 2].c
        } else {
            a
        };
        let cost = break_cost(a, b)?;
        Some((
            i,
            if a.is_whitespace() {
                cost.min(pause_cost(ends))
            } else {
                cost
            },
        ))
    }));
    stops.push((n, 0.0));

    let tight = best_split(&stops, &width, max_width + size * 0.02, None);
    // One more line is better than cutting a word in half.
    let worst = |split: &[usize]| {
        split[1..split.len() - 1]
            .iter()
            .map(|&i| stops[i].1)
            .fold(0.0, f32::max)
    };
    let mut split = tight;
    if worst(&split) >= INSIDE_A_WORD {
        let loose = best_split(&stops, &width, max_width + size * 0.02, Some(split.len()));
        if loose.len() > split.len() && worst(&loose) < INSIDE_A_WORD {
            split = loose;
        }
    }
    split
        .windows(2)
        .map(|w| stops[w[0]].0..stops[w[1]].0)
        .collect()
}

/// Break costs from here on mean that the reader has to put a word together again.
const INSIDE_A_WORD: f32 = 1.2;

/// Shortest path from the first stop to the last: the most even split into exactly `lines` lines,
/// or into as few as possible. Returns indices into `stops`, both ends included.
fn best_split(
    stops: &[(usize, f32)],
    width: &dyn Fn(usize, usize) -> f32,
    max_width: f32,
    lines: Option<usize>,
) -> Vec<usize> {
    let last = stops.len() - 1;
    // rows[k][i]: cheapest way to reach stop i with k lines, and the stop before it.
    let mut rows: Vec<Vec<Option<(f32, usize)>>> = vec![vec![None; stops.len()]];
    rows[0][0] = Some((0.0, 0));
    loop {
        let previous = &rows[rows.len() - 1];
        let mut row = vec![None; stops.len()];
        for to in 1..stops.len() {
            for from in (0..to).rev() {
                let line = width(stops[from].0, stops[to].0);
                // A word wider than the column still gets a line of its own.
                if line > max_width && from + 1 != to {
                    break;
                }
                let Some((cost, _)) = previous[from] else {
                    continue;
                };
                let cost = cost + (line / max_width).powi(2) + stops[to].1 * 0.3;
                if row[to].is_none_or(|(c, _)| cost < c) {
                    row[to] = Some((cost, from));
                }
            }
        }
        let arrived = row[last].is_some();
        rows.push(row);
        let count = rows.len() - 1;
        if count >= last || arrived && lines.is_none_or(|wanted| count >= wanted) {
            break;
        }
    }
    let mut out = vec![last];
    for row in rows[1..].iter().rev() {
        // With an impossible number of lines there is no path; the caller keeps its own split.
        let Some((_, from)) = row[out[out.len() - 1]] else {
            return vec![0, last];
        };
        out.push(from);
    }
    out.reverse();
    out
}

/// Kinsoku: characters that may not begin a line.
const NOT_AT_START: &str = "、。，．・：；！？!?,.:;)]}」』）］｝〉》】〕’”゛゜ヽヾゝゞ々ー～…‥ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ%％";
/// Kinsoku: characters that may not end a line.
const NOT_AT_END: &str = "([{「『（［｛〈《【〔‘“¿¡";

#[derive(Clone, Copy, PartialEq)]
enum Script {
    Hiragana,
    Katakana,
    Kanji,
    /// Full width punctuation and symbols.
    Wide,
    Other,
}

fn script(c: char) -> Script {
    match c {
        '\u{3041}'..='\u{309F}' => Script::Hiragana,
        '\u{30A0}'..='\u{30FF}' => Script::Katakana,
        '々' | '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' => Script::Kanji,
        '\u{3000}'..='\u{303F}' | '\u{FF00}'..='\u{FFEF}' => Script::Wide,
        _ => Script::Other,
    }
}

/// Cost of ending a line after punctuation: the longer the pause, the better the place.
fn pause_cost(c: char) -> f32 {
    match c {
        '.' | '!' | '?' | '…' | '。' | '！' | '？' => 0.0,
        ',' | ';' | ':' | '、' | '，' | '：' => 0.15,
        _ => 0.35,
    }
}

/// `None` forbids a line break between `a` and `b`; otherwise 0 is a perfect place to break, 0.35
/// an ordinary one and more than 1 the inside of a word.
fn break_cost(a: char, b: char) -> Option<f32> {
    if b.is_whitespace() {
        return None;
    }
    if a.is_whitespace() {
        return Some(0.35);
    }
    if NOT_AT_START.contains(b) || NOT_AT_END.contains(a) {
        return None;
    }
    let (sa, sb) = (script(a), script(b));
    if sa == Script::Other && sb == Script::Other {
        return "-–—/…".contains(a).then_some(0.5);
    }
    Some(match (sa, sb) {
        // A closing bracket is usually followed by the particle that belongs to it.
        (Script::Wide, Script::Hiragana) if "」』）】〉》".contains(a) => 1.4,
        (Script::Wide, _) => pause_cost(a),
        (_, Script::Wide) => 0.3,
        // Particles and inflections end a phrase; what follows usually starts a new one.
        (Script::Hiragana, Script::Kanji | Script::Katakana | Script::Other) => 0.4,
        (Script::Hiragana, Script::Hiragana) if "はがをに".contains(a) => 0.8,
        (Script::Hiragana, Script::Hiragana) => 1.8,
        (Script::Katakana, Script::Katakana) => 3.0,
        (Script::Kanji | Script::Katakana, Script::Hiragana) => 2.5,
        (Script::Kanji, Script::Kanji) => 1.5,
        _ => 0.8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, width: f32) -> Vec<String> {
        let mut fonts = FontSet::load().unwrap();
        let style = Style::new(Family::Body, 20.0);
        let chars: Vec<char> = text.chars().collect();
        layout(&mut fonts, text, style, width)
            .lines
            .iter()
            .map(|line| {
                assert!(line.width <= width + 1.0, "{} > {width}", line.width);
                line.glyphs.iter().map(|g| chars[g.index]).collect()
            })
            .collect()
    }

    #[test]
    fn latin_breaks_at_spaces_and_balances() {
        let out = lines("one two three four five six seven", 180.0);
        assert_eq!(out.len(), 2);
        let (a, b) = (out[0].len() as i32, out[1].len() as i32);
        assert!((a - b).abs() <= 6, "{out:?}");
        assert_eq!(out.concat(), "onetwothreefourfivesixseven");
    }

    #[test]
    fn long_words_are_not_split() {
        let mut fonts = FontSet::load().unwrap();
        let style = Style::new(Family::Body, 20.0);
        let block = layout(&mut fonts, "a uninterruptible b", style, 60.0);
        assert_eq!(
            block
                .lines
                .iter()
                .map(|l| l.glyphs.len())
                .collect::<Vec<_>>(),
            [1, 15, 1]
        );
    }

    #[test]
    fn kinsoku_keeps_punctuation_in_place() {
        let text =
            "「銀の乙女よ、目を覚ませ。」と声がした。彼女はゆっくりと手を伸ばして、光に触れた。";
        for width in (90..400).step_by(7) {
            for line in lines(text, width as f32) {
                let first = line.chars().next().unwrap();
                let last = line.chars().last().unwrap();
                assert!(!NOT_AT_START.contains(first), "{width}: {line}");
                assert!(!NOT_AT_END.contains(last), "{width}: {line}");
            }
        }
    }

    #[test]
    fn japanese_prefers_phrase_boundaries() {
        assert_eq!(
            lines("古い機械が目を覚ます音がする", 170.0),
            ["古い機械が目を", "覚ます音がする"]
        );
        assert_eq!(
            lines("テンプルの奥で待っている", 160.0),
            ["テンプルの奥で", "待っている"]
        );
    }

    #[test]
    fn words_are_worth_an_extra_line() {
        let text = "残響が動きを見せます。それでも進めないときは、小さなボタンが現れます。";
        let out = lines(text, 360.0);
        assert_eq!(out.len(), 3, "{out:?}");
        assert_eq!(out[0], "残響が動きを見せます。");
        assert_eq!(out[1], "それでも進めないときは、");
    }

    #[test]
    fn sentences_are_kept_together() {
        let out = lines(
            "It never stops to explain. This decides how it helps you.",
            370.0,
        );
        assert_eq!(out[0], "Itneverstopstoexplain.");
        assert_eq!(
            lines("輪郭を滑らかにします。「高速」は軽めです。", 330.0)[0],
            "輪郭を滑らかにします。"
        );
    }

    #[test]
    fn explicit_newlines_are_kept() {
        assert_eq!(lines("a\nb", 100.0), ["a", "b"]);
        assert_eq!(lines("", 100.0), [""]);
    }

    #[test]
    fn measure_matches_layout() {
        let mut fonts = FontSet::load().unwrap();
        let style = Style::new(Family::Display, 40.0).tracking(0.1);
        let block = layout(&mut fonts, "AVATAR 銀", style, f32::INFINITY);
        assert!((measure(&mut fonts, "AVATAR 銀", style) - block.width).abs() < 1e-3);
    }
}
