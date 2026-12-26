//! Compact text notation for melodies, chords and drum patterns.
//!
//! * Lines: `"D4:6 E4:2 A4:8 | F3+A3+D4:16'60 | -:16"`. A token is pitch, length in sixteenths and
//!   an optional velocity in percent; `+` stacks a chord, `-` rests, `|` is a bar line that must
//!   fall on a multiple of sixteen.
//! * Drums: `"9..5 7..."`, one character per sixteenth, `1`..`9` is the velocity, spaces ignored.
//!
//! Scores are constants of this crate, so malformed text is a programming error and panics; the
//! tests parse every score.

pub const BAR: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ev {
    pub step: u32,
    pub len: u32,
    pub midi: i32,
    pub vel: f32,
}

pub fn pitch(name: &str) -> i32 {
    let mut chars = name.chars().peekable();
    let mut semis = match chars.next() {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        Some('B') => 11,
        _ => panic!("bad pitch `{name}`"),
    };
    while let Some(accidental) = chars.next_if(|c| matches!(c, '#' | 'b')) {
        semis += if accidental == '#' { 1 } else { -1 };
    }
    let octave: i32 = chars
        .collect::<String>()
        .parse()
        .expect("octave in pitch name");
    (octave + 1) * 12 + semis
}

pub fn line(text: &str) -> Vec<Ev> {
    let mut out = Vec::new();
    let mut step = 0;
    for token in text.split_whitespace() {
        if token == "|" {
            assert_eq!(step % BAR, 0, "bar line at step {step} in `{text}`");
            continue;
        }
        let (body, vel) = match token.split_once('\'') {
            Some((body, vel)) => (body, vel.parse::<f32>().expect("velocity") / 100.0),
            None => (token, 0.8),
        };
        let (names, len) = body.split_once(':').expect("pitch:length");
        let len: u32 = len.parse().expect("length");
        if names != "-" {
            out.extend(names.split('+').map(|n| Ev {
                step,
                len,
                midi: pitch(n),
                vel,
            }));
        }
        step += len;
    }
    assert_eq!(step % BAR, 0, "`{text}` ends inside a bar");
    out
}

/// Drum pattern to hits of one sixteenth on an arbitrary pitch.
pub fn drums(pattern: &str) -> Vec<Ev> {
    let cells: Vec<char> = pattern.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(
        cells.len() % BAR as usize,
        0,
        "`{pattern}` is not whole bars"
    );
    cells
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let vel = c.to_digit(10)?;
            Some(Ev {
                step: i as u32,
                len: 1,
                midi: 60,
                vel: vel as f32 / 9.0,
            })
        })
        .collect()
}

/// Edits applied to whole phrases.
pub trait Phrase {
    fn shift(self, steps: u32) -> Self;
    fn transpose(self, semitones: i32) -> Self;
    fn vel(self, scale: f32) -> Self;
    /// Same music on a grid `factor` times finer (a 72 bpm phrase written on a 144 bpm grid).
    fn stretch(self, factor: u32) -> Self;
    fn repeat(self, bars: u32, times: u32) -> Self;
    fn and(self, other: Self) -> Self;
    /// Scales note lengths (articulation).
    fn gate(self, factor: f32) -> Self;
}

impl Phrase for Vec<Ev> {
    fn shift(mut self, steps: u32) -> Self {
        self.iter_mut().for_each(|e| e.step += steps);
        self
    }

    fn transpose(mut self, semitones: i32) -> Self {
        self.iter_mut().for_each(|e| e.midi += semitones);
        self
    }

    fn vel(mut self, scale: f32) -> Self {
        self.iter_mut()
            .for_each(|e| e.vel = (e.vel * scale).min(1.0));
        self
    }

    fn stretch(mut self, factor: u32) -> Self {
        for e in &mut self {
            e.step *= factor;
            e.len *= factor;
        }
        self
    }

    fn repeat(self, bars: u32, times: u32) -> Self {
        (0..times)
            .flat_map(|i| {
                self.iter().map(move |e| Ev {
                    step: e.step + i * bars * BAR,
                    ..*e
                })
            })
            .collect()
    }

    fn and(mut self, other: Self) -> Self {
        self.extend(other);
        self
    }

    fn gate(mut self, factor: f32) -> Self {
        self.iter_mut()
            .for_each(|e| e.len = ((e.len as f32 * factor).round() as u32).max(1));
        self
    }
}

/// Repeats a one bar rhythm over a list of chords, one per bar. Each rhythm cell picks a chord
/// tone: `0`..`9` index into the chord (wrapping up an octave), `.` rests.
pub fn arpeggio(chords: &[&str], cells: &str, len: u32, vel: f32) -> Vec<Ev> {
    let cells: Vec<char> = cells.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(cells.len(), BAR as usize, "arpeggio pattern is one bar");
    let mut out = Vec::new();
    for (bar, chord) in chords.iter().enumerate() {
        let tones: Vec<i32> = chord.split('+').map(pitch).collect();
        for (i, c) in cells.iter().enumerate() {
            let Some(index) = c.to_digit(10) else {
                continue;
            };
            let index = index as usize;
            let midi = tones[index % tones.len()] + 12 * (index / tones.len()) as i32;
            // Downbeats lean in slightly, as a player would.
            let accent = if i % 8 == 0 {
                1.0
            } else if i % 4 == 0 {
                0.88
            } else {
                0.76
            };
            out.push(Ev {
                step: bar as u32 * BAR + i as u32,
                len,
                midi,
                vel: vel * accent,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pitches_chords_and_rests() {
        assert_eq!(pitch("A4"), 69);
        assert_eq!(pitch("Bb3"), 58);
        assert_eq!(pitch("C#5"), 73);
        let notes = line("D4+A4:6'50 -:2 E4:8 | -:16");
        assert_eq!(notes.len(), 3);
        assert_eq!(
            notes[1],
            Ev {
                step: 0,
                len: 6,
                midi: 69,
                vel: 0.5
            }
        );
        assert_eq!(notes[2].step, 8);
    }

    #[test]
    fn drum_cells_carry_velocity() {
        let hits = drums("9... 3... .... ....");
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[1].step, hits[0].vel), (4, 1.0));
    }

    #[test]
    fn arpeggio_wraps_to_the_next_octave() {
        let notes = arpeggio(&["D3+A3"], "0.1. 2... .... ....", 2, 1.0);
        assert_eq!(
            notes.iter().map(|e| e.midi).collect::<Vec<_>>(),
            [50, 57, 62]
        );
    }
}
