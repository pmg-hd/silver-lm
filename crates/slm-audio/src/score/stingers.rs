//! Short musical answers to story beats, played by the same orchestra as the score.
//!
//! They are built from `D E A B`, the head of the theme, so they fit over every area.

use super::Stem;
use super::notation::{drums, line};
use super::patch::{Patch::*, part};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    FightStart,
    FightEnd,
    BossPhase,
    WardenFalls,
    Checkpoint,
    Discovery,
    Relic,
    Finale,
}

impl Cue {
    pub const ALL: [Cue; 8] = [
        Cue::FightStart,
        Cue::FightEnd,
        Cue::BossPhase,
        Cue::WardenFalls,
        Cue::Checkpoint,
        Cue::Discovery,
        Cue::Relic,
        Cue::Finale,
    ];

    pub fn from_index(index: u32) -> Option<Cue> {
        Self::ALL.get(index as usize).copied()
    }

    /// Cues that announce something wait for the beat; answers to an action are immediate.
    pub fn on_beat(self) -> bool {
        matches!(
            self,
            Cue::BossPhase | Cue::Checkpoint | Cue::FightEnd | Cue::Discovery | Cue::Finale
        )
    }

    /// How far the score steps back while the cue plays.
    pub fn duck(self) -> f32 {
        match self {
            Cue::Checkpoint | Cue::FightEnd => 0.85,
            Cue::FightStart | Cue::BossPhase => 0.75,
            Cue::Discovery | Cue::Relic => 0.6,
            Cue::WardenFalls | Cue::Finale => 0.3,
        }
    }
}

/// Seconds of silence-to-be after the last written bar, where the notes ring out.
pub const RING_OUT: f32 = 2.6;

pub fn stinger(cue: Cue) -> Stem {
    let (name, step, bars, lufs, hall, parts) = match cue {
        Cue::FightStart => (
            "cue_fight_start",
            3_333,
            1,
            -17.0,
            0.4,
            vec![
                part(Taiko, 0.95, drums("9.7.............")),
                part(Timpani, 0.5, line("D2:16'95")),
                part(Stab, 0.8, line("D3+A3+D4:5'99 -:11")),
                part(Brass, 0.6, line("-:2 D2+A2+E3:12'70 -:2")).ride(&[
                    (0.0, 1.0),
                    (0.3, 0.7),
                    (0.9, 0.0),
                ]),
                part(Cymbal, 0.10, drums("8...............")),
            ],
        ),
        Cue::FightEnd => (
            "cue_fight_end",
            6_000,
            1,
            -25.0,
            0.7,
            vec![
                part(Harp, 0.8, line("D4:2'60 A4:2'55 E5:4'65 B5:8'50")),
                part(Air, 0.5, line("D4+A4+E5:12'60 -:4")),
            ],
        ),
        Cue::BossPhase => (
            "cue_boss_phase",
            3_333,
            2,
            -16.0,
            0.5,
            vec![
                part(Taiko, 0.95, drums("9..9..9......... ................")),
                part(Anvil, 0.25, drums("9............... ................")),
                part(
                    Brass,
                    0.9,
                    line("D3+A3+Eb4:3'99 D3+A3+Eb4:3'99 D3+A3+D4:18'99 -:8"),
                )
                .ride(&[(0.0, 1.0), (0.6, 1.0), (1.5, 0.0)]),
                part(ChoirAh, 0.5, line("D4+A4+Eb5:6'80 D4+A4+D5:14'90 -:12")),
                part(Cymbal, 0.16, drums("9.....9......... ................")),
            ],
        ),
        Cue::WardenFalls => (
            "cue_warden_falls",
            4_500,
            3,
            -16.0,
            0.6,
            vec![
                part(
                    Taiko,
                    0.9,
                    drums("9......79....... 9............... ................"),
                ),
                part(Timpani, 0.5, line("D2:16'99 | D2:16'95 | -:16")),
                part(Horns, 1.0, line("D4:6'95 E4:2'90 A4:8'99 | B4:24'99 -:8")),
                part(Violins, 0.6, line("D5:6'90 E5:2'85 A5:8'95 | B5:24'95 -:8")),
                part(Brass, 0.55, line("D3+A3:16'90 | G2+D3+B3:24'95 -:8")),
                part(ChoirAh, 0.5, line("D4+A4:16 | D4+G4+B4:24 -:8")),
                part(
                    Cymbal,
                    0.14,
                    drums("9............... 9............... ................"),
                ),
            ],
        ),
        Cue::Checkpoint => (
            "cue_checkpoint",
            3_600,
            1,
            -25.0,
            0.7,
            vec![
                part(Harp, 0.8, line("D5:2'55 E5:2'60 A5:12'75")),
                part(Glass, 0.35, line("-:4 A5:4'50 E6:8'45")),
                part(Pad, 0.25, line("D4+A4:12'60 -:4")),
            ],
        ),
        Cue::Discovery => (
            "cue_discovery",
            4_500,
            3,
            -19.0,
            0.7,
            vec![
                part(
                    Harp,
                    0.75,
                    line(
                        "D4:1'45 E4:1'48 A4:1'52 B4:1'56 D5:1'60 E5:1'65 A5:1'70 B5:1'75 D6:8'85 | -:32",
                    ),
                ),
                part(Violins, 0.55, line("-:8 A5:8'70 | B5:24'80 -:8")).ride(&[
                    (0.3, 0.2),
                    (1.2, 1.0),
                    (2.5, 0.0),
                ]),
                part(ChoirAh, 0.5, line("-:8 D4+A4:8'70 | D4+G4+B4:24'80 -:8")),
                part(Horns, 0.5, line("D4:6'70 E4:2'65 A4:8'80 | B4:20'80 -:12")),
                part(Riser, 0.10, line("C4:8 -:8 | -:32")),
                part(
                    Cymbal,
                    0.10,
                    drums("........7....... ................ ................"),
                ),
            ],
        ),
        Cue::Relic => (
            "cue_relic",
            5_400,
            3,
            -21.0,
            0.9,
            vec![
                part(Bell, 0.7, line("D5:6'70 E5:2'60 A5:8'75 | B5:16'80 | -:16")),
                part(ChoirOo, 0.8, line("D4+A4:16'70 | D4+G4+B4:20'80 -:12")),
                part(
                    Glass,
                    0.3,
                    line("-:12 D6:4'50 | -:4 A5:4'45 E6:8'50 | -:16"),
                ),
                part(Sub, 0.35, line("D2:16 | G2:20 -:12")),
            ],
        ),
        Cue::Finale => (
            "cue_finale",
            6_000,
            4,
            -15.5,
            0.6,
            vec![
                part(Riser, 0.14, line("C4:8 -:8 | -:16 | -:32")),
                part(
                    Taiko,
                    0.7,
                    drums("........9....... 9............... 9............... ................"),
                ),
                part(
                    Timpani,
                    0.6,
                    line(
                        "A2:1'50 A2:1'55 A2:1'60 A2:1'65 A2:1'70 A2:1'78 A2:1'86 A2:1'95 D2:8'99 | A2:16'90 | D2:16'99 | -:16",
                    ),
                ),
                part(
                    Horns,
                    0.9,
                    line("-:8 D4:6'95 E4:2'90 | A4:8'99 B4:6'99 C#5:2'95 | D5:24'99 -:8"),
                ),
                part(
                    Violins,
                    0.7,
                    line("-:8 D5:6'90 E5:2'85 | A5:8'95 B5:6'95 C#6:2'90 | D6:24'95 -:8"),
                ),
                part(
                    Brass,
                    0.5,
                    line("-:8 D3+A3:8'90 | F#3+D4:8'90 G3+E4:8'90 | D3+A3+F#4:24'95 -:8"),
                ),
                part(
                    ChoirAh,
                    0.6,
                    line("-:8 D4+A4:8 | D4+A4:8 E4+B4:8 | F#4+A4+D5:24 -:8"),
                ),
                part(
                    Strings,
                    0.5,
                    line("-:8 D3+A3+F#4:8 | D3+A3+F#4:8 E3+B3+G4:8 | D3+A3+F#4:24 -:8"),
                ),
                part(
                    Harp,
                    0.5,
                    line("-:32 | D4:1 F#4:1 A4:1 D5:1 F#5:1 A5:1 D6:1 F#6:1 A6:8 | -:16"),
                ),
                part(
                    Cymbal,
                    0.15,
                    drums("........9....... ................ 9............... ................"),
                ),
            ],
        ),
    };
    Stem {
        name,
        step,
        bars,
        lufs,
        hall,
        parts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cue_is_valid() {
        for cue in Cue::ALL {
            let stem = stinger(cue);
            for i in 0..stem.parts.len() {
                stem.part_doc(i, 0)
                    .validate()
                    .unwrap_or_else(|e| panic!("{cue:?}: {e}"));
            }
            assert_eq!(Cue::from_index(cue as u32), Some(cue));
        }
    }
}
