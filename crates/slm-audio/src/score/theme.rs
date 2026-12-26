//! Silver's theme.
//!
//! Eight bars, a *call* and its *answer*. The head motif is `D E A | B`: a step, a rising fourth
//! and one more step up to the sixth. It has no third, so the melody can stay at the same pitch
//! while the harmony under it changes its meaning:
//!
//! * D Dorian (title, ruins, escape): the natural sixth `B` is the hopeful note in a minor world;
//! * F Lydian (garden): the same `B` becomes the raised fourth, open sky;
//! * D minor with `Bb` (temple, Warden): the hope is taken away, only one note lower;
//! * D major (resolution): `F` finally opens to `F#`.
//!
//! Because every area is built from the same tonal centre, stingers made of `D E A B` fit
//! everywhere and no transition ever needs to modulate.

pub const CALL: &str = "D4:6 E4:2 A4:8 | B4:6 A4:2 G4:4 A4:4 | C5:8 A4:4 F4:4 | G4:12 E4:4 |";
pub const ANSWER: &str = "D4:6 E4:2 A4:8 | B4:6 C5:2 D5:8 | E5:6 D5:2 C5:4 A4:4 | B4:6 G4:2 A4:8 |";

/// Tenor line under call and answer; moves where the melody holds.
pub const COUNTER: &str = "F3:8 G3:4 F3:4 | G3:8 B3:8 | A3:8 C4:8 | E3:4 G3:4 C4:8 | \
     A3:8 F3:8 | G3:8 B3:4 A3:4 | C4:6 B3:2 A3:8 | G3:8 D3:8 |";

/// The Warden's version: the sixth is lowered and the climax leans on the leading tone.
pub const DARK: &str = "D4:6 E4:2 A4:8 | Bb4:6 A4:2 G4:4 A4:4 | C5:8 A4:4 F4:4 | G4:12 E4:4 | \
     D4:6 E4:2 A4:8 | Bb4:6 C5:2 D5:8 | E5:6 D5:2 C#5:4 A4:4 | Bb4:6 G4:2 A4:8 |";

/// Major version, first ending (open) and second ending (home).
pub const BRIGHT: &str = "D4:6 E4:2 A4:8 | B4:6 A4:2 G4:4 A4:4 | C5:8 A4:4 F#4:4 | G4:12 E4:4 | \
     D4:6 E4:2 A4:8 | B4:6 C#5:2 D5:8 | E5:6 D5:2 C#5:4 A4:4 |";
pub const BRIGHT_OPEN: &str = "B4:6 G4:2 A4:8 |";
pub const BRIGHT_HOME: &str = "B4:6 C#5:2 D5:8 |";
