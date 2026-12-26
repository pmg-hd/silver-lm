//! Arrangement of every area.
//!
//! Three grids are in use, all with a whole number of frames per sixteenth at 32 kHz so loops
//! never drift: 72 bpm (title, ruins, temple; the Warden plays it in double time at 144), 96 bpm
//! (garden) and 160 bpm (escape). The resolution breathes at 80.

use super::notation::{Phrase, arpeggio, drums, line};
use super::patch::{Part, Patch::*, part};
use super::theme::*;
use super::{Role, ScoreSet, Stem};

const T72: u32 = 6_666;
const T144: u32 = 3_333;
const T96: u32 = 5_000;
const T160: u32 = 3_000;
const T80: u32 = 6_000;

pub const TITLE: ScoreSet = ScoreSet {
    step: T72,
    bars: 16,
    stems: &[("title_pad", Role::Bed), ("title_harp", Role::Calm)],
};

pub const RUINS: ScoreSet = ScoreSet {
    step: T72,
    bars: 16,
    stems: &[
        ("ruins_bed", Role::Bed),
        ("ruins_drips", Role::Calm),
        ("ruins_whistle", Role::Tune { turn: 0, of: 2 }),
        ("stealth_72", Role::Stealth),
        (
            "fight_72_drums",
            Role::Threat {
                from: 0.08,
                full: 0.35,
            },
        ),
        (
            "fight_72_strings",
            Role::Threat {
                from: 0.25,
                full: 0.6,
            },
        ),
        (
            "fight_72_stabs",
            Role::Threat {
                from: 0.6,
                full: 0.95,
            },
        ),
    ],
};

pub const GARDEN: ScoreSet = ScoreSet {
    step: T96,
    bars: 16,
    stems: &[
        ("garden_air", Role::Bed),
        ("garden_harp", Role::Calm),
        ("garden_flute", Role::Tune { turn: 0, of: 2 }),
        ("stealth_96", Role::Stealth),
        (
            "fight_96_drums",
            Role::Threat {
                from: 0.08,
                full: 0.35,
            },
        ),
        (
            "fight_96_strings",
            Role::Threat {
                from: 0.25,
                full: 0.6,
            },
        ),
        (
            "fight_96_horns",
            Role::Threat {
                from: 0.55,
                full: 0.9,
            },
        ),
    ],
};

pub const TEMPLE: ScoreSet = ScoreSet {
    step: T72,
    bars: 8,
    stems: &[
        ("temple_choir", Role::Bed),
        ("temple_cello", Role::Tune { turn: 0, of: 2 }),
        ("stealth_72", Role::Stealth),
        (
            "fight_72_drums",
            Role::Threat {
                from: 0.08,
                full: 0.35,
            },
        ),
        (
            "fight_72_strings",
            Role::Threat {
                from: 0.25,
                full: 0.6,
            },
        ),
        (
            "fight_72_stabs",
            Role::Threat {
                from: 0.6,
                full: 0.95,
            },
        ),
        ("warden_brass", Role::Boss { phase: 2 }),
        ("warden_fury", Role::Boss { phase: 3 }),
    ],
};

pub const ESCAPE: ScoreSet = ScoreSet {
    step: T160,
    bars: 16,
    stems: &[
        ("escape_drums", Role::Build { bar: 0 }),
        ("escape_strings", Role::Build { bar: 0 }),
        // A clean run over the bridge takes ten seconds: the theme cannot wait for its turn.
        ("escape_theme", Role::Build { bar: 0 }),
        ("escape_sky", Role::Build { bar: 4 }),
    ],
};

pub const RESOLUTION: ScoreSet = ScoreSet {
    step: T80,
    bars: 16,
    stems: &[
        ("home_bed", Role::Bed),
        ("home_harp", Role::Calm),
        ("home_theme", Role::Tune { turn: 0, of: 2 }),
    ],
};

/// Every stem in the order it is needed by someone who starts a new game.
pub const STEM_ORDER: &[&str] = &[
    "title_pad",
    "title_harp",
    "ruins_bed",
    "ruins_drips",
    "ruins_whistle",
    "garden_air",
    "garden_harp",
    "garden_flute",
    "fight_96_drums",
    "fight_96_strings",
    "fight_96_horns",
    "stealth_96",
    "temple_choir",
    "temple_cello",
    "fight_72_drums",
    "fight_72_strings",
    "fight_72_stabs",
    "stealth_72",
    "warden_brass",
    "warden_fury",
    "escape_drums",
    "escape_strings",
    "escape_theme",
    "escape_sky",
    "home_bed",
    "home_harp",
    "home_theme",
];

pub fn stem(name: &str) -> Stem {
    let (step, bars, lufs, hall, parts) = match name {
        "title_pad" => (T72, 8, -24.0, 0.50, title_pad()),
        "title_harp" => (T72, 16, -21.5, 0.55, title_harp()),
        "ruins_bed" => (T72, 8, -24.5, 0.60, ruins_bed()),
        "ruins_drips" => (T72, 8, -31.0, 0.90, ruins_drips()),
        "ruins_whistle" => (T72, 16, -24.5, 0.85, ruins_whistle()),
        "garden_air" => (T96, 16, -25.5, 0.45, garden_air()),
        "garden_harp" => (T96, 16, -23.0, 0.40, garden_harp()),
        "garden_flute" => (T96, 16, -22.5, 0.50, garden_flute()),
        "temple_choir" => (T72, 8, -23.5, 0.70, temple_choir()),
        "temple_cello" => (T72, 8, -23.0, 0.60, temple_cello()),
        "stealth_72" => (T72, 4, -24.0, 0.35, stealth(T72)),
        "stealth_96" => (T96, 4, -24.0, 0.30, stealth(T96)),
        "fight_72_drums" => (T144, 8, -21.0, 0.30, fight_72_drums()),
        "fight_72_strings" => (T144, 16, -21.0, 0.25, fight_72_strings()),
        "fight_72_stabs" => (T144, 16, -22.5, 0.40, fight_72_stabs()),
        "warden_brass" => (T144, 16, -19.5, 0.40, warden_brass()),
        "warden_fury" => (T144, 16, -20.5, 0.40, warden_fury()),
        "fight_96_drums" => (T96, 4, -21.5, 0.28, fight_96_drums()),
        "fight_96_strings" => (T96, 16, -21.0, 0.25, fight_96_strings()),
        "fight_96_horns" => (T96, 16, -20.5, 0.45, fight_96_horns()),
        "escape_drums" => (T160, 8, -21.0, 0.25, escape_drums()),
        "escape_strings" => (T160, 16, -21.5, 0.25, escape_strings()),
        "escape_theme" => (T160, 16, -18.5, 0.40, escape_theme()),
        "escape_sky" => (T160, 16, -21.5, 0.45, escape_sky()),
        "home_bed" => (T80, 16, -23.0, 0.45, home_bed()),
        "home_harp" => (T80, 16, -25.0, 0.45, home_harp()),
        "home_theme" => (T80, 16, -20.0, 0.50, home_theme()),
        _ => panic!("unknown stem `{name}`"),
    };
    Stem {
        name: stem_name(name),
        step,
        bars,
        lufs,
        hall,
        parts,
    }
}

fn stem_name(name: &str) -> &'static str {
    STEM_ORDER
        .iter()
        .copied()
        .find(|n| *n == name)
        .expect("stem listed in STEM_ORDER")
}

fn theme() -> Vec<super::notation::Ev> {
    line(&format!("{CALL} {ANSWER}"))
}

// --- Title: harp, bell and a held breath ---

fn title_pad() -> Vec<Part> {
    let chords = line(
        "D3+A3+E4:16 | D3+G3+B3:16 | F3+A3+C4:16 | E3+G3+D4:16 | \
         D3+A3+F4:16 | D3+B3+G4:16 | C3+G3+E4:16 | D3+G3+B3:8 D3+A3+E4:8",
    );
    vec![
        part(Pad, 0.8, chords),
        part(
            Sub,
            0.42,
            line("D2:16 | G2:16 | F2:16 | C2:16 | D2:16 | G2:16 | A2:16 | G2:8 D2:8"),
        ),
        part(
            ChoirOo,
            0.34,
            line("A4:16 | G4:16 | A4:16 | G4:16 | A4:16 | B4:16 | C5:16 | B4:8 A4:8"),
        )
        .ride(&[(0.0, 0.2), (3.5, 0.5), (5.0, 1.0), (6.5, 0.9), (8.0, 0.2)]),
    ]
}

fn title_harp() -> Vec<Part> {
    let echo = "D4:6 E4:2 A4:8 | -:16 | B4:6 A4:2 G4:8 | -:16 | \
         D4:6 E4:2 A4:8 | B4:6 C5:2 D5:8 | -:8 C5:4 A4:4 | B4:6 G4:2 E4:8";
    let tune = line(&format!("{CALL} {ANSWER} {echo}")).transpose(12);
    let chords = [
        "D3+A3+D4+E4",
        "G2+D3+B3+D4",
        "F2+C3+A3+C4",
        "C3+G3+D4+E4",
        "D3+A3+D4+F4",
        "G2+D3+B3+D4",
        "A2+E3+C4+G4",
        "G2+D3+B3+D4",
    ];
    let broken = arpeggio(&chords, "0..1..2...3...2.", 14, 0.42)
        .and(arpeggio(&chords, "0.....1...2.....", 16, 0.38).shift(8 * 16));
    let halo = line(
        "-:16 | -:16 | -:8 E6:8 | -:16 | -:16 | -:8 D6:8 | -:16 | -:8 A6:8 | \
         -:16 | -:4 D6:4 G6:8 | -:16 | -:4 C6:4 E6:8 | -:16 | -:16 | -:16 | -:16",
    );
    vec![
        part(Harp, 0.95, tune.clone().vel(0.95)),
        part(Glass, 0.34, tune.vel(0.6)),
        part(Harp, 0.75, broken).pan(-0.25),
        part(Glass, 0.22, halo.vel(0.7)).pan(0.2),
    ]
}

// --- Ruins: the theme half remembered, over a pedal ---

fn ruins_bed() -> Vec<Part> {
    vec![
        part(
            Pad,
            0.75,
            line("D3+A3+E4+F4:32 | D3+G3+B3+F4:32 | D3+A3+C4+E4:32 | D3+G3+B3+E4:32"),
        )
        .ride(&[
            (0.0, 0.75),
            (1.2, 1.0),
            (2.0, 0.75),
            (3.3, 1.0),
            (4.0, 0.7),
            (5.4, 1.0),
            (6.0, 0.75),
            (7.2, 0.95),
            (8.0, 0.75),
        ]),
        part(Air, 0.32, line("-:16 | A5:32 | E5:16 | C5+E5:32 | B4:32")),
        part(Sub, 0.55, line("D2:64 | D2:64")).ride(&[
            (0.0, 0.8),
            (2.0, 1.0),
            (4.0, 0.7),
            (6.0, 1.0),
            (8.0, 0.8),
        ]),
        part(ChoirOo, 0.24, line("-:32 | D4:32 | -:32 | B3:32")).ride(&[
            (0.0, 0.2),
            (2.0, 0.2),
            (3.0, 1.0),
            (4.0, 0.3),
            (6.0, 0.2),
            (7.0, 1.0),
            (8.0, 0.2),
        ]),
    ]
}

fn ruins_drips() -> Vec<Part> {
    let drips = line(
        "-:6 A5:10'70 | -:3 E6:13'45 | -:11 D6:5'60 | B5:16'35 | -:9 E6:7'55 | -:2 A5:14'40 | -:13 G5:3'50 | -:7 D6:9'60",
    );
    vec![
        part(Glass, 0.8, drips.clone()),
        part(Glass, 0.4, drips.shift(3).vel(0.45)).pan(0.45),
        part(
            Harp,
            0.55,
            line("D3:16'50 | -:16 | -:8 A2:8'40 | -:16 | D3:16'45 | -:16 | -:16 | -:8 G2:8'40"),
        ),
        part(
            Bell,
            0.42,
            line("-:16 | -:16 | -:16 | -:12 D4:4'55 | -:16 | -:16 | -:16 | -:16"),
        )
        .pan(-0.3),
    ]
}

fn ruins_whistle() -> Vec<Part> {
    let whistle = line(
        "D5:6'70 E5:2'65 A5:24'80 | -:16 | B5:6'75 A5:2'65 G5:8'70 | C6:12'80 A5:4'65 | E5:16'65 | -:16 | \
         G5:6'65 E5:2'55 D5:8'60 | D5:6'70 E5:2'65 A5:24'80 | B5:6'80 C6:2'75 D6:24'85 | -:8 C6:4'70 A5:4'65 | \
         E5:12'65 G5:4'60 | B5:6'75 G5:2'60 A5:24'70",
    );
    let answer = line(
        "-:32 | A3:6'55 D4:26'60 | -:32 | -:8 B3:8'50 E4:16'55 | -:32 | -:32 | -:16 | A3:6'50 C4:10'55 | -:32",
    );
    vec![
        part(Ocarina, 0.9, whistle),
        part(Cello, 0.35, answer).pan(-0.3),
    ]
}

// --- Garden: F Lydian, plucked strings and flute ---

const GARDEN_CHORDS: [&str; 16] = [
    "F3+C4+E4+A4",
    "F3+B3+D4+G4",
    "D3+C4+F4+A4",
    "E3+B3+D4+G4",
    "F3+C4+E4+A4",
    "G3+B3+D4+G4",
    "A3+C4+E4+G4",
    "G3+B3+D4+A4",
    "A3+C4+E4+G4",
    "E3+G3+B3+E4",
    "F3+C4+E4+A4",
    "E3+G3+C4+G4",
    "D3+A3+C4+F4",
    "E3+G3+B3+D4",
    "F3+A3+C4",
    "G3+B3+D4+F4",
];

fn garden_air() -> Vec<Part> {
    let chords: String = GARDEN_CHORDS.iter().map(|c| format!("{c}:16 | ")).collect();
    vec![
        part(Air, 0.75, line(
            "C5+E5+G5:16 | D5+G5+B5:16 | C5+F5+A5:16 | B4+D5+G5:16 | C5+E5+G5:16 | B4+D5+G5:16 | C5+E5+G5:16 | B4+D5+A5:16 | \
             C5+E5+G5:16 | B4+E5+G5:16 | C5+E5+G5:16 | C5+G5:16 | A4+D5+E5:16 | B4+D5+G5:16 | A4+C5+E5:16 | B4+D5+G5:16",
        ).vel(0.8)),
        part(Pad, 0.45, line(&chords)),
        part(
            Sub,
            0.34,
            line("F2:32 | D2:16 | E2:16 | F2:16 | G2:16 | A2:16 | G2:16 | A2:16 | E2:16 | F2:16 | E2:16 | D2:16 | E2:16 | F2:16 | G2:16"),
        ),
    ]
}

fn garden_harp() -> Vec<Part> {
    let chords = [
        "F3+C4+A4+E5",
        "F3+D4+B4+G5",
        "D3+A3+F4+C5",
        "E3+B3+G4+D5",
        "F3+C4+A4+E5",
        "G3+D4+B4+G5",
        "A3+E4+C5+G5",
        "G3+D4+B4+D5",
        "A3+E4+C5+G5",
        "E3+B3+G4+D5",
        "F3+C4+A4+E5",
        "C3+G3+E4+C5",
        "D3+A3+F4+C5",
        "E3+B3+G4+D5",
        "F3+C4+A4+C5",
        "G3+D4+B4+F5",
    ];
    let flowing = arpeggio(&chords, "0.1.2.3.2.1.3.2.", 8, 0.62);
    let answer: Vec<_> = arpeggio(&chords, "......5...4.6...", 8, 0.42)
        .into_iter()
        .filter(|e| (e.step / 16) % 2 == 1)
        .collect();
    vec![
        part(Harp, 0.85, flowing).pan(-0.1),
        part(Glass, 0.20, answer).pan(0.3),
        part(
            Pizzicato,
            0.38,
            arpeggio(&GARDEN_CHORDS, "....1.....2.1...", 3, 0.6),
        )
        .pan(0.3),
        part(Shaker, 0.12, drums("5.2.3.2. 5.2.3.23").repeat(1, 16)),
        part(
            FrameDrum,
            0.13,
            drums("5....... 3..2.... 5.....2. 3.......").repeat(2, 8),
        ),
    ]
}

/// Second half of the garden tune: the flute answers the theme with its own inversion.
const GARDEN_REPLY: &str = "-:4 E5:4 C5:6 B4:2 | G4:8 B4:8 | A4:6 C5:2 E5:8 | D5:4 C5:4 G4:8 | \
     F4:4 A4:4 E5:8 | D5:6 B4:2 G4:8 | A4:6 B4:2 C5:4 E5:4 | D5:12 B4:4 |";

fn garden_flute() -> Vec<Part> {
    let tune = theme().transpose(12).and(line(GARDEN_REPLY).shift(8 * 16));
    let thirds = line(
        "-:16 | -:16 | -:16 | -:16 | -:16 | -:16 | C5:6 B4:2 A4:4 E4:4 | G4:6 D4:2 E4:8 | \
         -:16 | -:16 | -:16 | -:16 | -:16 | -:16 | F4:6 G4:2 A4:4 C5:4 | B4:8 A4:4 G4:4",
    );
    vec![
        part(Flute, 0.95, tune.clone()).pan(0.1),
        part(Harp, 0.30, tune.vel(0.6)).pan(-0.2),
        part(Violins, 0.22, thirds.vel(0.8)).pan(-0.2),
    ]
}

// --- Stealth: a held breath with a pulse in it ---

fn stealth(step: u32) -> Vec<Part> {
    let pulse = line(
        "D2:2'80 -:2 D2:2'45 -:4 D2:2'60 -:4 | D2:2'80 -:2 D2:2'45 -:4 F2:2'60 -:2 E2:2'45 | \
         D2:2'80 -:2 D2:2'45 -:4 D2:2'60 -:4 | D2:2'80 -:2 D2:2'45 -:2 C2:2'55 -:2 D2:2'60 -:2",
    );
    // The slower grid leaves room for a second, quieter hand.
    let ticks = if step == T72 {
        "..3...2...3...21"
    } else {
        "..3.....2.3....."
    };
    vec![
        part(Mute, 0.9, pulse.clone()),
        part(Mute, 0.35, pulse.transpose(12).vel(0.6)).pan(0.3),
        part(Ticks, 0.16, drums(ticks).repeat(1, 4)),
        part(
            FrameDrum,
            0.35,
            drums("6.........3..... 6............... 6.........3..... 6.....2...3.2..."),
        ),
    ]
}

// --- Fight at 144: shared by ruins, temple and the Warden ---

/// One chord per two bars at 144 (one bar of the 72 grid), matching `DARK`.
const FIGHT_CHORDS: [&str; 16] = [
    "D2+A2+D3+F3",
    "D2+A2+D3+F3",
    "D2+Bb2+D3+G3",
    "G2+Bb2+D3+G3",
    "C2+A2+C3+F3",
    "F2+A2+C3+F3",
    "C2+G2+C3+E3",
    "E2+G2+C3+E3",
    "D2+A2+D3+F3",
    "D2+A2+D3+F3",
    "Bb1+F2+Bb2+D3",
    "Bb1+F2+D3+F3",
    "A1+E2+A2+C#3",
    "A1+E2+C#3+G3",
    "Eb2+Bb2+Eb3+G3",
    "A1+E2+A2+C#3",
];

fn fight_72_drums() -> Vec<Part> {
    let low = "9.....6. 7.....5. 9.....6. 7..5..5. 9.....6. 7.....5. 9..6..6. 7.5.6.7.";
    let high = ".......3 8......3 ......34 8.....34 .......3 8......3 ..3...34 8.6.5678";
    vec![
        part(Taiko, 0.95, drums(low).repeat(4, 2)),
        part(TaikoHigh, 0.60, drums(high).repeat(4, 2)),
        part(FrameDrum, 0.35, drums("..4...4...4...4.").repeat(1, 8)),
        part(Shaker, 0.13, drums("5.3.4.3.5.3.4.33").repeat(1, 8)),
        part(Cymbal, 0.10, drums("7...............")),
    ]
}

fn fight_72_strings() -> Vec<Part> {
    vec![
        part(
            Spiccato,
            0.95,
            arpeggio(&FIGHT_CHORDS, "0.0.1.0.2.0.3.23", 2, 0.92),
        ),
        part(
            Spiccato,
            0.45,
            arpeggio(&FIGHT_CHORDS, "2..32..3..2.3.2.", 2, 0.75).transpose(12),
        )
        .pan(0.2),
        part(
            Bass,
            0.50,
            arpeggio(&FIGHT_CHORDS, "0.....0...0.....", 5, 0.85),
        ),
    ]
}

fn fight_72_stabs() -> Vec<Part> {
    let stabs = "D3+A3+D4:3'90 -:3 D3+A3+D4:2'70 -:8 | -:12 A3+D4+F4:2'75 -:2 | \
         D3+Bb3+D4:3'90 -:3 D3+G3+D4:2'70 -:8 | -:12 G3+Bb3+D4:2'75 -:2 | \
         C3+A3+C4:3'90 -:3 F3+A3+C4:2'70 -:8 | -:12 F3+A3+C4:2'75 -:2 | \
         C3+G3+E4:3'90 -:3 C3+G3+C4:2'70 -:8 | -:8 E3+G3+C4:2'70 -:2 G3+C4+E4:2'80 -:2 | \
         D3+A3+D4:3'95 -:3 D3+A3+D4:2'75 -:8 | -:12 A3+D4+F4:2'80 -:2 | \
         Bb2+F3+D4:3'95 -:3 Bb2+F3+D4:2'75 -:8 | -:12 D3+F3+Bb3:2'80 -:2 | \
         A2+E3+C#4:3'95 -:3 A2+E3+C#4:2'75 -:8 | -:8 C#3+E3+A3:2'80 -:2 E3+G3+C#4:2'85 -:2 | \
         Eb3+Bb3+G4:3'99 -:3 Eb3+Bb3+G4:2'80 -:8 | A2+E3+C#4:3'99 -:1 A2+E3+C#4:3'85 -:1 E3+A3+E4:3'90 -:1 A3+C#4+G4:3'99 -:1";
    vec![
        part(Stab, 0.9, line(stabs)),
        part(
            Timpani,
            0.55,
            line(
                "D2:16'80 | -:16 | D2:16'70 | -:16 | A2:16'70 | -:16 | -:16 | -:12 A2:4'60 | \
             D2:16'80 | -:16 | D2:16'70 | -:16 | A2:16'80 | -:16 | -:16 | A2:4'70 A2:4'75 A2:4'85 A2:4'95",
            ),
        ),
    ]
}

// --- The Warden, second and third phase ---

fn warden_brass() -> Vec<Part> {
    let dark = line(DARK).stretch(2);
    vec![
        part(Brass, 0.80, dark.clone().transpose(-12).vel(1.1)),
        part(Horns, 0.75, dark),
        part(
            Snare,
            0.22,
            drums("....7..3....7.33 ....7..3..3.7345").repeat(2, 8),
        ),
        part(
            Timpani,
            0.35,
            line(
                "D2:8'90 -:4 D2:4'60 | -:16 | D2:8'80 -:8 | -:16 | A2:8'80 -:8 | -:16 | -:16 | -:16 | \
             D2:8'90 -:4 D2:4'60 | -:16 | D2:8'80 -:8 | -:16 | A2:8'90 -:4 A2:4'60 | -:16 | -:16 | A2:8'95 A2:8'80",
            ),
        ),
    ]
}

fn warden_fury() -> Vec<Part> {
    let high = [
        "D4+F4+A4+D5",
        "D4+F4+A4+D5",
        "D4+G4+Bb4+D5",
        "D4+G4+Bb4+D5",
        "C4+F4+A4+C5",
        "C4+F4+A4+C5",
        "C4+E4+G4+C5",
        "C4+E4+G4+C5",
        "D4+F4+A4+D5",
        "D4+F4+A4+D5",
        "D4+F4+Bb4+D5",
        "D4+F4+Bb4+D5",
        "C#4+E4+A4+C#5",
        "C#4+E4+A4+C#5",
        "Eb4+G4+Bb4+Eb5",
        "C#4+E4+G4+A4",
    ];
    let choir = "D4+F4+A4:32 | D4+G4+D5:32 | C4+F4+A4:32 | C4+E4+G4:32 | \
         D4+A4+D5:32 | D4+F4+Bb4:32 | E4+A4+C#5:32 | Eb4+G4+Bb4:16 | E4+G4+A4:16";
    vec![
        part(Tremolo, 0.62, arpeggio(&high, "0123210123432123", 1, 0.8)),
        part(ChoirAh, 0.85, line(choir)),
        part(
            Anvil,
            0.16,
            drums("........7....... ........7...4...").repeat(2, 8),
        ),
        part(
            TaikoHigh,
            0.40,
            drums("5.3353.35.3353.3 5.3353.35.335456").repeat(2, 8),
        ),
        part(
            Cymbal,
            0.17,
            drums("9...............").and(drums("8...............").shift(8 * 16)),
        ),
    ]
}

// --- Temple outside the fight ---

fn temple_choir() -> Vec<Part> {
    let chords = "D3+A3+F4:16 | D3+Bb3+F4:16 | D3+G3+Bb3:16 | E3+A3+D4:8 E3+A3+C#4:8 | \
         D3+A3+F4:16 | F3+Bb3+D4:16 | E3+G3+C4:16 | D3+A3+E4:16";
    vec![
        part(Pad, 0.62, line(chords)),
        part(ChoirOo, 0.62, line(chords).transpose(12).vel(0.75)),
        part(
            Sub,
            0.50,
            line("D2:16 | Bb1:16 | G2:16 | A1:16 | D2:16 | Bb1:16 | C2:16 | D2:16"),
        ),
        part(
            Timpani,
            0.16,
            line("D2:16'50 | -:16 | -:16 | -:12 A2:4'30 | D2:16'50 | -:16 | -:16 | -:16"),
        ),
    ]
}

fn temple_cello() -> Vec<Part> {
    vec![
        part(
            Cello,
            1.0,
            line(
                "D3:6 E3:2 A3:8 | Bb3:6 A3:2 F3:8 | G3:4 Bb3:4 D4:8 | E4:6 D4:2 C#4:8 | \
             D4:12 A3:4 | Bb3:6 C4:2 D4:8 | E4:4 C4:4 G3:8 | A3:16",
            ),
        ),
        part(
            Bell,
            0.22,
            line("-:16 | -:16 | -:16 | -:8 A4:8'50 | -:16 | -:16 | -:16 | -:8 D5:8'50"),
        ),
    ]
}

// --- Fight at 96: the garden ---

const FIGHT_96_CHORDS: [&str; 16] = [
    "F2+C3+F3+A3",
    "F2+B2+D3+G3",
    "D2+A2+D3+F3",
    "E2+B2+E3+G3",
    "F2+C3+F3+A3",
    "G2+B2+D3+G3",
    "A2+C3+E3+A3",
    "G2+B2+D3+G3",
    "A2+C3+E3+A3",
    "E2+B2+E3+G3",
    "F2+C3+F3+A3",
    "C2+G2+C3+E3",
    "D2+A2+D3+F3",
    "E2+B2+E3+G3",
    "F2+C3+F3+A3",
    "G2+B2+D3+G3",
];

fn fight_96_drums() -> Vec<Part> {
    vec![
        part(
            Taiko,
            0.95,
            drums("9..6..5.9....5.. 9..6..5.9..5..5. 9..6..5.9....5.. 9..6..5.8.6.7.8."),
        ),
        part(
            TaikoHigh,
            0.55,
            drums("....6.23....7..3 ....6.23....7.34 ....6.23....7..3 ....6.23.5.67788"),
        ),
        part(FrameDrum, 0.30, drums("..5...4...5...4.").repeat(1, 4)),
        part(Shaker, 0.15, drums("5343534353435343").repeat(1, 4)),
        part(Cymbal, 0.09, drums("7...............")),
    ]
}

fn fight_96_strings() -> Vec<Part> {
    vec![
        part(
            Spiccato,
            0.95,
            arpeggio(&FIGHT_96_CHORDS, "0.0010.02.0130.2", 2, 0.9),
        ),
        part(
            Spiccato,
            0.42,
            arpeggio(&FIGHT_96_CHORDS, "3.2.3..23.2.3.23", 2, 0.7).transpose(12),
        )
        .pan(0.25),
        part(
            Bass,
            0.50,
            arpeggio(&FIGHT_96_CHORDS, "0..0....0..0..0.", 3, 0.85),
        ),
    ]
}

fn fight_96_horns() -> Vec<Part> {
    let reply = "A3+E4:3'90 -:3 A3+E4:2'70 -:8 | G3+E4:3'85 -:3 G3+E4:2'70 -:8 | \
         F3+C4+A4:3'90 -:3 F3+C4+A4:2'75 -:8 | E3+C4+G4:3'90 -:5 G3+C4+G4:4'80 -:4 | \
         D3+A3+F4:3'90 -:3 D3+A3+F4:2'75 -:8 | E3+B3+G4:3'90 -:3 E3+B3+G4:2'75 -:8 | \
         F3+C4+A4:4'90 -:4 F3+C4+A4:4'90 -:4 | G3+D4+B4:4'95 -:4 G3+D4+B4:6'99 -:2";
    vec![
        part(Horns, 0.95, theme().vel(1.1)),
        part(Brass, 0.32, theme().transpose(-12)),
        part(Stab, 0.55, line(reply).shift(8 * 16)),
        part(
            Violins,
            0.30,
            line(GARDEN_REPLY).transpose(12).shift(8 * 16),
        ),
    ]
}

// --- Escape: the theme at last in the open ---

const ESCAPE_CHORDS: [&str; 16] = [
    "D2+A2+D3+F3",
    "C2+A2+D3+F3",
    "B1+G2+D3+G3",
    "G1+D2+B2+G3",
    "F2+C3+F3+A3",
    "A1+F2+C3+F3",
    "C2+G2+C3+E3",
    "E2+G2+C3+E3",
    "D2+A2+D3+F3",
    "C2+A2+C3+F3",
    "B1+G2+D3+G3",
    "G1+D2+B2+G3",
    "E2+G2+C3+E3",
    "A1+E2+A2+C3",
    "G1+D2+G2+B2",
    "A1+E2+A2+D3",
];

fn escape_drums() -> Vec<Part> {
    let low = "9..7..7.9..7..7. 9..7..7.9..7.77. 9..7..7.9..7..7. 9..7..7.9.7.7.8. \
         9..7..7.9..7..7. 9..7..7.9..7.77. 9..7..7.9..7..7. 9..7..7.98789789";
    let back = "....8.......8..3 ....8..3....8.33 ....8.......8..3 ....8..3..3.8345 \
         ....8.......8..3 ....8..3....8.33 ....8.......8..3 ....8..334567899";
    vec![
        part(Taiko, 0.95, drums(low)),
        part(Snare, 0.34, drums(back)),
        part(TaikoHigh, 0.40, drums("4.34.34.4.34.34.").repeat(1, 8)),
        part(Shaker, 0.18, drums("6344634463446344").repeat(1, 8)),
        part(Cymbal, 0.12, drums("9...............")),
    ]
}

fn escape_strings() -> Vec<Part> {
    vec![
        part(
            Spiccato,
            0.95,
            arpeggio(&ESCAPE_CHORDS, "0.12021032102321", 1, 0.88),
        ),
        part(
            Spiccato,
            0.45,
            arpeggio(&ESCAPE_CHORDS, "3..3..3.3..3..3.", 2, 0.8).transpose(12),
        )
        .pan(0.25),
        part(
            Bass,
            0.60,
            arpeggio(&ESCAPE_CHORDS, "0..0..0.0..0..0.", 2, 0.9),
        ),
        part(
            Strings,
            0.35,
            line(
                "D4+F4:32 | D4+G4:32 | C4+F4:32 | C4+E4:32 | D4+F4:32 | D4+G4:32 | C4+E4:32 | B3+D4:16 | D4+E4:8 C#4+E4:8",
            ),
        ),
    ]
}

fn escape_theme() -> Vec<Part> {
    let heroic = theme().stretch(2);
    vec![
        part(Horns, 1.0, heroic.clone().vel(1.15)),
        part(Violins, 0.62, heroic.clone().transpose(12)),
        part(Brass, 0.30, heroic.transpose(-12)),
        part(Cello, 0.40, line(COUNTER).stretch(2)),
    ]
}

fn escape_sky() -> Vec<Part> {
    let high = [
        "D4+F4+A4+D5",
        "D4+F4+A4+D5",
        "D4+G4+B4+D5",
        "D4+G4+B4+D5",
        "C4+F4+A4+C5",
        "C4+F4+A4+C5",
        "C4+E4+G4+C5",
        "C4+E4+G4+C5",
        "D4+F4+A4+D5",
        "C4+F4+A4+C5",
        "D4+G4+B4+D5",
        "D4+G4+B4+D5",
        "C4+E4+G4+C5",
        "C4+E4+A4+C5",
        "B3+D4+G4+B4",
        "C#4+E4+A4+C#5",
    ];
    let choir = "D4+A4:32 | D4+B4:32 | C4+A4:32 | C4+G4:32 | F4+A4+D5:32 | G4+B4+D5:32 | \
         G4+C5+E5:16 | E4+A4+C5:16 | D4+G4+B4:16 | E4+A4:16";
    vec![
        part(
            Tremolo,
            0.60,
            arpeggio(&high, "0123432101234321", 1, 0.8).transpose(12),
        ),
        part(ChoirAh, 0.80, line(choir)),
        part(
            Timpani,
            0.40,
            line(
                "D2:16'95 | -:16 | D2:16'80 | -:16 | -:16 | A2:16'60 | -:16 | -:8 A2:4'60 A2:4'80 | \
             D2:16'95 | -:16 | D2:16'80 | -:16 | -:16 | A2:16'80 | -:16 | A2:4'70 A2:4'80 A2:4'90 A2:4'99",
            ),
        ),
        part(
            Cymbal,
            0.15,
            drums("9...............").and(drums("8...............").shift(8 * 16)),
        ),
    ]
}

// --- Resolution: the same tune, finally in major ---

fn home_bed() -> Vec<Part> {
    let chords = "D3+A3+F#4:16 | D3+B3+G4:16 | F#3+A3+D4:16 | G3+B3+D4:8 E3+B3+D4:8 | \
         B2+F#3+A3+D4:16 | G3+B3+F#4:16 | C#3+A3+E4:16 | E3+G3+B3:8 E3+A3+D4:8 | \
         D3+A3+D4+F#4:16 | G3+B3+D4+G4:16 | F#3+A3+D4:16 | G3+B3+D4:8 E3+G3+B3:8 | \
         B2+F#3+A3+D4:16 | G3+B3+D4+F#4:16 | C#3+E3+A3+E4:16 | G3+B3+E4:8 D3+A3+F#4:8";
    // An octave above, minus the notes that would rub against the major sevenths.
    let high = "A4+D5:16 | B4+D5:16 | A4+D5:16 | B4+D5:16 | A4+D5:16 | B4+F#5:16 | A4+E5:16 | G4+B4:8 A4+D5:8 | \
         A4+F#5:16 | B4+D5:16 | A4+D5:16 | B4+D5:8 G4+B4:8 | A4+D5:16 | B4+F#5:16 | A4+E5:16 | B4+E5:8 A4+F#5:8";
    let roots = "D2:16 | G2:16 | F#2:16 | G2:8 E2:8 | B1:16 | G2:16 | A2:16 | E2:8 A2:8 | \
         D2:16 | G2:16 | F#2:16 | G2:8 E2:8 | B1:16 | G2:16 | A2:16 | G2:8 D2:8";
    let ride = [
        (0.0, 0.55),
        (4.0, 0.7),
        (7.0, 0.75),
        (8.5, 1.0),
        (14.0, 1.0),
        (16.0, 0.55),
    ];
    vec![
        part(Pad, 0.60, line(chords)).ride(&ride),
        part(Strings, 0.42, line(high).vel(0.8)).ride(&[
            (0.0, 0.0),
            (6.0, 0.25),
            (8.0, 0.9),
            (14.5, 1.0),
            (16.0, 0.0),
        ]),
        part(Sub, 0.45, line(roots)).ride(&ride),
        part(Bass, 0.30, line(roots)).ride(&[
            (0.0, 0.0),
            (7.5, 0.0),
            (8.0, 1.0),
            (15.0, 1.0),
            (16.0, 0.3),
        ]),
    ]
}

fn home_harp() -> Vec<Part> {
    let chords = [
        "D3+A3+D4+F#4",
        "G2+D3+B3+D4",
        "F#2+D3+A3+D4",
        "G2+D3+B3+D4",
        "B2+F#3+A3+D4",
        "G2+D3+B3+F#4",
        "A2+E3+C#4+E4",
        "A2+E3+B3+D4",
        "D3+A3+D4+F#4",
        "G2+D3+B3+D4",
        "F#2+D3+A3+D4",
        "G2+D3+B3+D4",
        "B2+F#3+A3+D4",
        "G2+D3+B3+F#4",
        "A2+E3+C#4+E4",
        "D3+A3+D4+F#4",
    ];
    let sparkle: Vec<_> = arpeggio(&chords, "....5.......6...", 8, 0.45)
        .into_iter()
        .map(|mut e| {
            e.midi += 12;
            e
        })
        .collect();
    vec![
        part(Harp, 0.9, arpeggio(&chords, "0.1.2.3.4.3.2.1.", 8, 0.6)),
        part(Glass, 0.22, sparkle),
    ]
}

fn home_theme() -> Vec<Part> {
    let first = line(&format!("{BRIGHT} {BRIGHT_OPEN}"));
    let second = line(&format!("{BRIGHT} {BRIGHT_HOME}")).shift(8 * 16);
    let counter = line(
        "F#3:8 E3:4 F#3:4 | G3:8 B3:8 | A3:8 D4:8 | B3:8 G3:8 | F#3:8 A3:8 | B3:8 A3:4 D4:4 | \
         A3:6 B3:2 C#4:8 | B3:8 A3:8",
    )
    .shift(8 * 16);
    vec![
        part(Flute, 0.80, first.clone().transpose(12).vel(0.9)).pan(0.1),
        part(Cello, 0.40, first.vel(0.8)).pan(-0.2),
        part(Violins, 0.95, second.clone().transpose(12)),
        part(Horns, 0.72, second),
        part(Strings, 0.42, counter),
        part(Timpani, 0.30, line("-:8 A2:2'30 A2:2'45 A2:2'60 A2:2'80 | D2:16'95 | -:16 | -:16 | -:16 | -:16 | -:16 | -:8 A2:4'60 A2:4'70 | -:8 D2:8'90").shift(7 * 16)),
        part(Riser, 0.10, line("-:32 | -:32 | -:32 | C4:32 | -:32 | -:32 | -:32 | -:32")),
        part(Cymbal, 0.12, drums("8...............").shift(8 * 16)),
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::notation::BAR;
    use super::*;

    const SETS: [(&str, &ScoreSet); 6] = [
        ("title", &TITLE),
        ("ruins", &RUINS),
        ("garden", &GARDEN),
        ("temple", &TEMPLE),
        ("escape", &ESCAPE),
        ("resolution", &RESOLUTION),
    ];

    fn unpitched(part: &Part) -> bool {
        matches!(
            part.patch,
            Taiko | TaikoHigh | FrameDrum | Shaker | Snare | Anvil | Cymbal | Riser | Ticks
        )
    }

    fn fades(part: &Part) -> bool {
        matches!(
            part.patch,
            Harp | Pizzicato | Bell | Glass | Spiccato | Mute | Stab | Timpani | Tremolo
        )
    }

    #[test]
    fn stem_loops_share_the_grid_of_their_set() {
        for (area, set) in SETS {
            for (name, _) in set.stems {
                let stem = stem(name);
                assert_eq!(
                    set.frames() as usize % stem.frames(),
                    0,
                    "{area}/{name} drifts"
                );
                assert_eq!(
                    stem.frames() % set.bar_frames() as usize,
                    0,
                    "{area}/{name} off the bar"
                );
                for part in &stem.parts {
                    let last = part.notes.iter().map(|e| e.step).max().unwrap_or(0);
                    assert!(
                        last < stem.bars * BAR,
                        "{name}: {:?} runs past the loop",
                        part.patch
                    );
                    assert!(!part.notes.is_empty(), "{name}: {:?} is empty", part.patch);
                }
            }
        }
    }

    #[test]
    fn every_listed_stem_is_used_and_valid() {
        let used: BTreeSet<&str> = SETS
            .iter()
            .flat_map(|(_, s)| s.stems.iter().map(|(n, _)| *n))
            .collect();
        assert_eq!(used, STEM_ORDER.iter().copied().collect());
        for name in STEM_ORDER {
            let stem = stem(name);
            for i in 0..stem.parts.len() {
                stem.part_doc(i, 0)
                    .validate()
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
            }
        }
    }

    /// Long notes of stems that play together never sit a semitone apart in the same register,
    /// except inside one instrument, where close voicings are written on purpose.
    #[test]
    fn layers_that_sound_together_agree() {
        let together: [&[&str]; 7] = [
            &["title_pad", "title_harp"],
            &["ruins_bed", "ruins_whistle"],
            &["garden_air", "garden_harp", "garden_flute"],
            &[
                "fight_72_strings",
                "fight_72_stabs",
                "warden_brass",
                "warden_fury",
            ],
            &["fight_96_strings", "fight_96_horns"],
            &["escape_strings", "escape_theme", "escape_sky"],
            &["home_bed", "home_harp", "home_theme"],
        ];
        let mut clashes = Vec::new();
        for group in together {
            let stems: Vec<Stem> = group.iter().map(|n| stem(n)).collect();
            let frames = stems.iter().map(Stem::frames).max().unwrap();
            let grid = stems.iter().map(|s| s.step).min().unwrap();
            for frame in (0..frames).step_by(grid as usize * 4) {
                let mut sounding: Vec<(String, i32)> = Vec::new();
                for stem in &stems {
                    let step = ((frame % stem.frames()) as u32) / stem.step;
                    for part in stem.parts.iter().filter(|p| !unpitched(p)) {
                        for e in &part.notes {
                            let held = e.len * stem.step >= 20_000;
                            // Plucked and struck notes have died away long before their release.
                            let bar_end = (e.step / BAR + 1) * BAR;
                            let end = if fades(part) {
                                bar_end.min(e.step + 4)
                            } else {
                                e.step + e.len
                            };
                            if held && e.step <= step && step < end {
                                sounding.push((format!("{}/{:?}", stem.name, part.patch), e.midi));
                            }
                        }
                    }
                }
                for (i, (who, a)) in sounding.iter().enumerate() {
                    for (other, b) in &sounding[i + 1..] {
                        if who != other && matches!((a - b).abs(), 1 | 13) {
                            let bar = frame / stems[0].step as usize / 16;
                            clashes.push(format!("bar {bar}: {who} {a} against {other} {b}"));
                        }
                    }
                }
            }
        }
        clashes.dedup();
        assert!(clashes.is_empty(), "{}", clashes.join("\n"));
    }

    #[test]
    fn areas_stay_in_their_mode() {
        let white = [0, 2, 4, 5, 7, 9, 11];
        let minor = [0, 1, 2, 3, 4, 5, 7, 9, 10];
        let major = [0, 1, 2, 4, 6, 7, 9, 11];
        for name in STEM_ORDER {
            let scale: &[i32] = match *name {
                n if n.starts_with("home") => &major,
                n if n.starts_with("temple")
                    || n.starts_with("warden")
                    || n.starts_with("fight_72") =>
                {
                    &minor
                }
                // The escape borrows the leading tone in its last bar.
                n if n.starts_with("escape") => &[0, 1, 2, 4, 5, 7, 9, 11],
                _ => &white,
            };
            for part in stem(name).parts.iter().filter(|p| !unpitched(p)) {
                for e in &part.notes {
                    let class = e.midi.rem_euclid(12);
                    assert!(
                        scale.contains(&class),
                        "{name}/{:?}: {class} is foreign",
                        part.patch
                    );
                }
            }
        }
    }

    #[test]
    fn the_theme_is_heard_in_every_area() {
        let carriers = [
            "title_harp",
            "ruins_whistle",
            "garden_flute",
            "fight_96_horns",
            "warden_brass",
            "temple_cello",
            "escape_theme",
            "home_theme",
        ];
        for name in carriers {
            let found = stem(name).parts.iter().any(|p| {
                p.notes.windows(3).any(|w| {
                    let steps = (w[1].midi - w[0].midi, w[2].midi - w[1].midi);
                    let rhythm = w[0].len == 3 * w[1].len && w[2].len >= 4 * w[1].len;
                    steps == (2, 5) && rhythm
                })
            });
            assert!(found, "{name} lost the head motif");
        }
    }
}
