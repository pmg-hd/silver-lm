//! What kind of people live in a place.

use serde::{Deserialize, Serialize};

/// Distribution the residents of a place are drawn from. Chances go from 0 to 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Folk {
    pub name: String,
    /// Share of men.
    pub men: f32,
    /// Youngest, usual and oldest age in years.
    pub age: (f32, f32, f32),
    /// Chances of each build; the rest are average.
    pub heavy: f32,
    pub slim: f32,
    pub strong: f32,
    /// Range of skin tones, 0 very fair .. 1 very dark.
    pub skin: (f32, f32),
    /// Share of natural hair colours among those who have not gone grey.
    pub natural_hair: f32,
    /// Chance of a dress or robe instead of top and bottom, for women. Men wear a third of it.
    pub dress: f32,
    pub over: f32,
    pub hat: f32,
    /// Chance of the first bag, belt or jewel; the second one takes the square of it.
    pub extra: f32,
    /// Chance of a beard for a grown man.
    pub beard: f32,
    /// How many times likelier pieces with a tag or a full name are chosen.
    pub likes: Vec<(String, f32)>,
    /// How many times likelier the palettes of clothes with that name are chosen.
    pub colours: Vec<(String, f32)>,
}

impl Default for Folk {
    fn default() -> Self {
        Self {
            name: "townsfolk".to_owned(),
            men: 0.48,
            age: (18.0, 30.0, 78.0),
            heavy: 0.18,
            slim: 0.28,
            strong: 0.14,
            skin: (0.0, 1.0),
            natural_hair: 0.62,
            dress: 0.40,
            over: 0.42,
            hat: 0.16,
            extra: 0.45,
            beard: 0.32,
            likes: Vec::new(),
            colours: Vec::new(),
        }
    }
}

fn list(pairs: &[(&str, f32)]) -> Vec<(String, f32)> {
    pairs
        .iter()
        .map(|(name, factor)| ((*name).to_owned(), *factor))
        .collect()
}

impl Folk {
    pub const NAMES: [&str; 6] = [
        "townsfolk",
        "market",
        "harbour",
        "scholars",
        "guards_off_duty",
        "elders",
    ];

    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "townsfolk" => Self::default(),
            "market" => Self::market(),
            "harbour" => Self::harbour(),
            "scholars" => Self::scholars(),
            "guards_off_duty" => Self::guards_off_duty(),
            "elders" => Self::elders(),
            _ => return None,
        })
    }

    /// Traders and their customers: every age, bright clothes, aprons, hats and bags.
    pub fn market() -> Self {
        Self {
            name: "market".to_owned(),
            heavy: 0.24,
            over: 0.50,
            hat: 0.26,
            extra: 0.60,
            likes: list(&[("work", 1.8), ("fine", 0.6)]),
            colours: list(&[
                ("terracotta", 2.0),
                ("saffron", 2.0),
                ("olive", 1.6),
                ("canal", 1.4),
            ]),
            ..Self::default()
        }
    }

    /// Boatmen, porters and fishers: strong, weathered, blue and rope colours.
    pub fn harbour() -> Self {
        Self {
            name: "harbour".to_owned(),
            men: 0.60,
            age: (18.0, 34.0, 68.0),
            heavy: 0.16,
            slim: 0.18,
            strong: 0.38,
            skin: (0.15, 1.0),
            dress: 0.15,
            over: 0.30,
            hat: 0.30,
            extra: 0.45,
            beard: 0.46,
            likes: list(&[
                ("work", 3.0),
                ("plain", 1.6),
                ("sleeveless", 1.8),
                ("fine", 0.15),
            ]),
            colours: list(&[
                ("navy", 3.0),
                ("rope", 3.0),
                ("canal", 2.0),
                ("lagoon", 1.5),
            ]),
            ..Self::default()
        }
    }

    /// Students, teachers and scribes: slim, long and fine clothes, cool colours.
    pub fn scholars() -> Self {
        Self {
            name: "scholars".to_owned(),
            age: (19.0, 25.0, 76.0),
            heavy: 0.10,
            slim: 0.42,
            strong: 0.04,
            dress: 0.45,
            over: 0.68,
            hat: 0.12,
            extra: 0.65,
            beard: 0.26,
            likes: list(&[
                ("fine", 2.6),
                ("long", 1.8),
                ("work", 0.15),
                ("sleeveless", 0.4),
            ]),
            colours: list(&[
                ("plum", 2.4),
                ("navy", 2.0),
                ("marble", 2.0),
                ("lagoon", 1.6),
            ]),
            ..Self::default()
        }
    }

    /// Soldiers of the town on a free afternoon.
    pub fn guards_off_duty() -> Self {
        Self {
            name: "guards_off_duty".to_owned(),
            men: 0.55,
            age: (20.0, 28.0, 50.0),
            heavy: 0.05,
            slim: 0.10,
            strong: 0.75,
            dress: 0.10,
            over: 0.45,
            hat: 0.05,
            extra: 0.50,
            beard: 0.30,
            likes: list(&[("plain", 2.0), ("work", 1.3), ("long", 0.5)]),
            colours: list(&[
                ("canal", 2.5),
                ("navy", 2.5),
                ("marble", 1.6),
                ("wine", 1.4),
            ]),
            ..Self::default()
        }
    }

    /// Grandparents on the benches of a square.
    pub fn elders() -> Self {
        Self {
            name: "elders".to_owned(),
            men: 0.46,
            age: (60.0, 70.0, 86.0),
            heavy: 0.28,
            slim: 0.28,
            strong: 0.03,
            dress: 0.50,
            over: 0.70,
            hat: 0.28,
            extra: 0.45,
            beard: 0.55,
            likes: list(&[("elder", 2.0), ("long", 1.6), ("sleeveless", 0.1)]),
            colours: list(&[("plum", 1.8), ("olive", 1.8), ("rope", 1.6), ("wine", 1.6)]),
            ..Self::default()
        }
    }
}
