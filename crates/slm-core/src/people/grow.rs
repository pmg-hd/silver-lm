//! Growing a resident from a seed.
//!
//! Every decision draws from its own stream, and pieces are chosen by a race in which each of them
//! rolls for itself. A new piece in the wardrobe therefore only changes those who end up wearing it.

use super::palette::{self, Harmony};
use super::{Catalogue, FaceShape, Folk, Look, Paint, Piece, Worn};
use crate::math::{Rng, smoothstep};

/// Outfits tried before giving up on the optional pieces.
const TRIES: u32 = 12;

fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

fn stream(seed: u64, topic: &str) -> Rng {
    let mixed = Rng::new(seed).next_u64() ^ hash(topic);
    Rng::new(Rng::new(mixed).next_u64())
}

fn chance(rng: &mut Rng, p: f32) -> bool {
    rng.unit() < p
}

/// Two decimals keep the written recipes short.
fn round(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

/// Around zero, mostly small, never beyond one.
fn bell(rng: &mut Rng) -> f32 {
    (rng.unit() + rng.unit() + rng.unit()) / 1.5 - 1.0
}

fn weighted<'a, T>(rng: &mut Rng, items: &'a [T], weight: impl Fn(&T) -> f32) -> &'a T {
    let total: f32 = items.iter().map(&weight).sum();
    let mut left = rng.unit() * total;
    for item in items {
        left -= weight(item);
        if left < 0.0 {
            return item;
        }
    }
    &items[items.len() - 1]
}

fn liking(likes: &[(String, f32)], is: impl Fn(&str) -> bool) -> f32 {
    likes
        .iter()
        .filter(|(name, _)| is(name))
        .map(|(_, factor)| factor.max(0.0))
        .product()
}

impl Look {
    /// The same seed, folk and catalogue always give the same resident.
    pub fn grow(seed: u64, folk: &Folk, catalogue: &Catalogue) -> Self {
        let mut rng = stream(seed, "body");
        let man = chance(&mut rng, folk.men);
        let age = age(&mut rng, folk);
        let old = smoothstep(50.0, 78.0, age);
        let mut look = Look {
            male: round(if man {
                rng.range(0.86, 1.0)
            } else {
                rng.range(0.0, 0.08)
            }),
            height: round(1.0 + bell(&mut rng) * 0.055 - old * 0.025),
            elder: round(old),
            ..Look::default()
        };
        build(&mut rng, folk, &mut look, age);
        look.face = features(&mut stream(seed, "face"), man, age);
        let (light, dark) = folk.skin;
        let (tone, natural) = colours(
            &mut stream(seed, "colours"),
            folk,
            &mut look,
            age,
            (light, dark),
        );

        let picker = Picker {
            seed,
            folk,
            catalogue,
            male: look.male,
            age,
            natural,
        };
        let outfit = (0..TRIES)
            .find_map(|n| picker.outfit(n))
            .unwrap_or_default();
        for piece in &outfit {
            let short = || {
                piece
                    .name
                    .split_once(':')
                    .map_or("", |(_, name)| name)
                    .to_owned()
            };
            match piece.kind() {
                "hair" => look.hair = short(),
                "brows" => look.brows = short(),
                "beard" => look.beard = short(),
                _ => {}
            }
        }
        look.worn = dye(&mut stream(seed, "cloth"), folk, &outfit, tone);
        look
    }
}

/// Triangular distribution between the youngest and the oldest.
fn age(rng: &mut Rng, folk: &Folk) -> f32 {
    let (young, usual, old) = folk.age;
    let span = (old - young).max(0.01);
    let (u, turn) = (rng.unit(), ((usual - young) / span).clamp(0.0, 1.0));
    if u < turn {
        young + span * (u * turn).sqrt()
    } else {
        old - span * ((1.0 - u) * (1.0 - turn)).sqrt()
    }
}

fn build(rng: &mut Rng, folk: &Folk, look: &mut Look, age: f32) {
    let roll = rng.unit();
    let amount = rng.range(0.35, 1.0);
    let trace = rng.range(0.0, 0.3);
    let (heavy, slim) = (folk.heavy, folk.heavy + folk.slim);
    if roll < heavy {
        look.heavy = amount;
        look.strong = trace;
    } else if roll < slim {
        look.slim = amount;
    } else if roll < slim + folk.strong {
        look.strong = amount * (1.0 - 0.5 * look.elder);
        look.heavy = trace * 0.6;
    } else if chance(rng, 0.5 + smoothstep(30.0, 60.0, age) * 0.3) {
        look.heavy = trace;
    } else {
        look.slim = trace;
    }
    for amount in [&mut look.heavy, &mut look.slim, &mut look.strong] {
        *amount = round(*amount);
    }
}

/// A type of face: features that belong together, so that people differ at a glance.
struct Type {
    /// How often women and men have it.
    women: f32,
    men: f32,
    face: FaceShape,
}

/// Every feature at rest, for the types below.
const EVEN: FaceShape = FaceShape {
    face_round: 0.0,
    face_long: 0.0,
    face_square: 0.0,
    face_sharp: 0.0,
    cheeks: 0.0,
    jaw: 0.0,
    eyes_big: 0.0,
    eyes_narrow: 0.0,
    eyes_up: 0.0,
    eyes_down: 0.0,
    eyes_apart: 0.0,
    nose_big: 0.0,
    nose_long: 0.0,
    lips_full: 0.0,
    mouth_wide: 0.0,
    brow_low: 0.0,
};

const TYPES: [Type; 8] = [
    // Sweet: round and wide awake, with a small mouth.
    Type {
        women: 1.2,
        men: 0.4,
        face: FaceShape {
            face_round: 0.40,
            eyes_big: 0.90,
            eyes_down: 0.25,
            eyes_apart: 0.40,
            nose_long: -0.40,
            mouth_wide: -0.45,
            brow_low: -0.40,
            ..EVEN
        },
    },
    // Cool: a pointed chin and narrow, rising eyes.
    Type {
        women: 1.1,
        men: 1.2,
        face: FaceShape {
            face_sharp: 0.75,
            eyes_narrow: 0.65,
            eyes_up: 0.90,
            nose_long: 0.45,
            brow_low: 0.55,
            lips_full: -0.20,
            ..EVEN
        },
    },
    // Gentle: long and soft, the eyes fall towards the temples.
    Type {
        women: 1.0,
        men: 0.9,
        face: FaceShape {
            face_long: 0.70,
            eyes_down: 0.90,
            eyes_big: 0.25,
            lips_full: 0.55,
            brow_low: -0.30,
            ..EVEN
        },
    },
    // Lively: big cat eyes and a broad smile.
    Type {
        women: 1.1,
        men: 0.7,
        face: FaceShape {
            face_sharp: 0.40,
            cheeks: 0.35,
            eyes_big: 0.75,
            eyes_up: 0.70,
            nose_long: -0.30,
            mouth_wide: 0.80,
            ..EVEN
        },
    },
    // Rugged: jaw, nose and heavy brows.
    Type {
        women: 0.1,
        men: 1.2,
        face: FaceShape {
            face_square: 0.60,
            jaw: 0.75,
            eyes_narrow: 0.45,
            nose_big: 0.80,
            mouth_wide: 0.55,
            brow_low: 0.90,
            ..EVEN
        },
    },
    // Homely: full cheeks and lips, a round nose.
    Type {
        women: 0.8,
        men: 0.7,
        face: FaceShape {
            face_round: 0.30,
            cheeks: 0.75,
            eyes_apart: 0.75,
            nose_big: 0.65,
            lips_full: 0.85,
            mouth_wide: 0.35,
            ..EVEN
        },
    },
    // Noble: long, with a straight nose and calm eyes close together.
    Type {
        women: 0.8,
        men: 0.9,
        face: FaceShape {
            face_long: 0.80,
            face_sharp: 0.25,
            eyes_narrow: 0.35,
            eyes_apart: -0.45,
            nose_long: 0.90,
            mouth_wide: -0.20,
            ..EVEN
        },
    },
    Type {
        women: 0.9,
        men: 0.8,
        face: EVEN,
    },
];

/// The features of a type, more or less marked, and one or two of their own.
fn features(rng: &mut Rng, man: bool, age: f32) -> FaceShape {
    let mut f = weighted(rng, &TYPES, |t| if man { t.men } else { t.women })
        .face
        .clone();
    let marked = rng.range(0.6, 1.0);
    let young = 1.0 - smoothstep(20.0, 45.0, age);
    if !man {
        f.eyes_big += 0.12 + 0.13 * young;
    }
    let amounts = [
        &mut f.face_round,
        &mut f.face_long,
        &mut f.face_square,
        &mut f.face_sharp,
        &mut f.cheeks,
        &mut f.jaw,
        &mut f.eyes_big,
        &mut f.eyes_narrow,
        &mut f.eyes_up,
        &mut f.eyes_down,
        &mut f.eyes_apart,
        &mut f.nose_big,
        &mut f.nose_long,
        &mut f.lips_full,
        &mut f.mouth_wide,
        &mut f.brow_low,
    ];
    let own = [0; 2].map(|_| rng.range(4.0, amounts.len() as f32 - 0.01) as usize);
    for (i, amount) in amounts.into_iter().enumerate() {
        let reach = if own.contains(&i) { 0.45 } else { 0.12 };
        let shift = rng.range(-0.4, 1.0) * reach;
        // Only what has an opposite goes below zero.
        let least = if i >= 10 && i != 11 { -0.5 } else { 0.0 };
        *amount = round((*amount * marked + shift).clamp(least, 1.0));
    }
    // Wide and narrow, up and down cancel each other.
    for (a, b) in [
        (&mut f.eyes_big, &mut f.eyes_narrow),
        (&mut f.eyes_up, &mut f.eyes_down),
    ] {
        let both = a.min(*b);
        (*a, *b) = (round(*a - both), round(*b - both));
    }
    f
}

/// Skin, hair, eyes, leather and metal. Returns the skin tone, 0 fair .. 1 dark, and whether the hair
/// has a natural colour.
fn colours(
    rng: &mut Rng,
    folk: &Folk,
    look: &mut Look,
    age: f32,
    range: (f32, f32),
) -> (f32, bool) {
    // Fair to olive tones are the most common; the whole range is always there.
    let tone = range.0 + (range.1 - range.0) * rng.unit().powi(2);
    let place = tone.clamp(0.0, 1.0) * (palette::SKIN.len() - 1) as f32;
    let step = (place as usize).min(palette::SKIN.len() - 2);
    look.skin = palette::SKIN[step].mix(palette::SKIN[step + 1], place - step as f32);

    let natural = chance(rng, folk.natural_hair);
    let hairs: &[palette::Hair] = if natural {
        &palette::NATURAL_HAIR
    } else {
        &palette::ANIME_HAIR
    };
    let hair = weighted(rng, hairs, |h| {
        h.weight * (1.0 + (h.dark_skin - 1.0) * smoothstep(0.35, 0.75, tone))
    });
    let (mut root, mut tip) = (hair.root, hair.tip);
    match rng.unit() {
        // Plain, with only the light of the sun at the ends.
        v if v < 0.30 => tip = root.mix(tip, 0.45),
        // Dyed ends.
        v if v < 0.36 && !natural => {
            tip = weighted(rng, &palette::ANIME_HAIR, |h| h.weight).tip;
        }
        _ => {}
    }
    let shade = bell(rng) * 0.16;
    let toward = if shade < 0.0 {
        Paint::hex(0x1c1820)
    } else {
        Paint::WHITE
    };
    (root, tip) = (
        root.mix(toward, shade.abs()),
        tip.mix(toward, shade.abs() * 0.7),
    );
    let turning = rng.range(36.0, 66.0);
    let grey = smoothstep(turning, turning + 18.0, age);
    if grey > 0.0 {
        let i = rng.range(0.0, 2.99) as usize;
        root = root.mix(palette::GREY[i], grey);
        tip = tip.mix(palette::GREY[i + 1], grey);
    }
    (look.hair_root, look.hair_tip) = (root, tip);

    let iris = if chance(rng, if natural { 0.78 } else { 0.30 }) {
        weighted(rng, &palette::NATURAL_IRIS, |i| i.1).0
    } else {
        weighted(rng, &palette::ANIME_IRIS, |i| i.1).0
    };
    let shade = bell(rng) * 0.18;
    let toward = if shade < 0.0 {
        Paint::hex(0x20202c)
    } else {
        Paint::WHITE
    };
    look.iris = iris.mix(toward, shade.abs());

    let brown = rng.range(0.0, palette::LEATHER.len() as f32) as usize;
    let next = palette::LEATHER[(brown + 1) % palette::LEATHER.len()];
    look.leather = palette::LEATHER[brown].mix(next, rng.range(0.0, 0.5));
    look.metal = *weighted(rng, &palette::METAL, |m| {
        if *m == palette::METAL[3] { 0.4 } else { 1.0 }
    });
    (tone, natural)
}

struct Picker<'a> {
    seed: u64,
    folk: &'a Folk,
    catalogue: &'a Catalogue,
    male: f32,
    age: f32,
    natural: bool,
}

/// A kind for which something exists, but nothing that suits what was chosen before.
struct Clash;

impl<'a> Picker<'a> {
    /// `None` when a piece that nobody goes without did not fit; the next try rolls again.
    fn outfit(&self, attempt: u32) -> Option<Vec<&'a Piece>> {
        let folk = self.folk;
        let mut rng = stream(self.seed, "outfit");
        let man = self.male >= 0.5;
        let dressed = chance(&mut rng, if man { folk.dress / 3.0 } else { folk.dress });
        let [over, hat, extra, beard] = [0; 4].map(|_| rng.unit());
        let bearded = folk.beard * smoothstep(19.0, 32.0, self.age) * (1.0 + 0.4 * self.old());
        // A pink or green beard reads as a costume.
        let bearded = if self.natural { bearded } else { 0.0 };

        // The later the try, the fewer the wishes.
        let patient = attempt < TRIES * 2 / 3;
        let mut worn: Vec<&Piece> = Vec::new();
        let mut wear = |kind: &str, wanted: bool, required: bool| -> Option<()> {
            if !wanted {
                return Some(());
            }
            match self.choose(kind, attempt, &worn) {
                Ok(Some(piece)) => worn.push(piece),
                Ok(None) => {}
                Err(Clash) if required && attempt + 1 < TRIES => return None,
                Err(Clash) => {}
            }
            Some(())
        };
        wear("hat", hat < folk.hat && patient, false)?;
        wear("hair", true, true)?;
        wear("brows", true, true)?;
        wear("beard", man && beard < bearded, false)?;
        let robes = |p: &Piece| p.kind() == "dress" && p.fits(self.male) && self.weight(p) > 0.0;
        let dressed = dressed && self.catalogue.pieces.iter().any(robes);
        wear("dress", dressed, true)?;
        wear("top", !dressed, true)?;
        wear("bottom", !dressed, true)?;
        wear("shoes", true, true)?;
        wear("over", over < folk.over && patient, false)?;
        wear("extra", extra < folk.extra && patient, false)?;
        wear("extra", extra < folk.extra * folk.extra && patient, false)?;
        Some(worn)
    }

    fn old(&self) -> f32 {
        smoothstep(50.0, 78.0, self.age)
    }

    fn choose(
        &self,
        kind: &str,
        attempt: u32,
        worn: &[&Piece],
    ) -> Result<Option<&'a Piece>, Clash> {
        let made = |p: &&Piece| p.fits(self.male) && self.weight(p) > 0.0;
        let all = || {
            self.catalogue
                .pieces
                .iter()
                .filter(|p| p.kind() == kind)
                .filter(made)
        };
        if all().next().is_none() {
            return Ok(None);
        }
        let roll = |p: &Piece| {
            let mut rng = stream(self.seed ^ ((attempt as u64) << 40), &p.name);
            // The smallest of exponential times wins as often as its rate says.
            -(1.0 - rng.unit()).ln() / self.weight(p)
        };
        all()
            .filter(|p| worn.iter().all(|w| p.suits(w)))
            .min_by(|a, b| roll(a).total_cmp(&roll(b)))
            .map(Some)
            .ok_or(Clash)
    }

    fn weight(&self, piece: &Piece) -> f32 {
        if piece.has("signature") {
            return 0.0;
        }
        let mut weight = liking(&self.folk.likes, |name| {
            piece.has(name) || piece.name == name
        });
        if piece.has("elder") {
            weight *= smoothstep(42.0, 65.0, self.age) * 2.0;
        }
        if piece.has("rare") {
            weight /= 3.0;
        }
        weight
    }
}

/// Dyes an outfit with one harmony, so that whatever is worn together goes together.
fn dye(rng: &mut Rng, folk: &Folk, outfit: &[&Piece], tone: f32) -> Vec<Worn> {
    let h = weighted(rng, &palette::CLOTHES, |h: &Harmony| {
        liking(&folk.colours, |name| name == h.name)
    });
    let shade = bell(rng) * 0.10;
    let toward = if shade < 0.0 {
        Paint::hex(0x2a2433)
    } else {
        Paint::WHITE
    };
    let mut wash = |c: Paint| {
        c.mix(toward, shade.abs())
            .mix(Paint::hex(0xd8cdbb), rng.range(0.0, 0.08))
    };
    let [hero, mate, light, deep, trim] = [h.hero, h.mate, h.light, h.deep, h.trim].map(&mut wash);
    let covered = outfit.iter().any(|p| p.kind() == "over");
    let work = outfit.iter().any(|p| p.has("work"));

    // A strong colour carries the outfit; a coat takes it from the shirt underneath.
    let mut layouts = vec![
        (light, deep, hero, 2.0),
        (light, mate, hero, 1.2),
        (mate, light, hero, if covered { 1.0 } else { 0.3 }),
        (light, hero, mate, 1.2),
    ];
    if !covered {
        layouts.extend([
            (hero, deep, mate, 2.4),
            (hero, light, mate, 1.0),
            (mate, deep, hero, 1.0),
        ]);
    }
    if work {
        layouts.push((light.mix(hero, 0.35), deep, mate, 1.5));
    }
    // Pale cloth on very fair skin loses its edge.
    let washed = |c: Paint| c.luma() > 0.85 && tone < 0.12 && !covered;
    let &(top, bottom, over, _) =
        weighted(rng, &layouts, |l| if washed(l.0) { l.3 * 0.4 } else { l.3 });
    let gown = *weighted(rng, &[(hero, 2.0), (mate, 1.0), (light, 0.8)], |g| g.1);
    let bag = *weighted(rng, &[(mate, 1.0), (trim, 1.0), (deep, 0.7)], |b| b.1);
    // The second colour of a piece must be seen on the first.
    let on = |main: Paint, choices: [Paint; 3]| {
        choices
            .into_iter()
            .find(|c| (c.luma() - main.luma()).abs() > 0.16)
            .unwrap_or(choices[0])
    };
    let under = if outfit.iter().any(|p| p.kind() == "dress") {
        gown.0
    } else {
        top
    };
    let coat = if under == over { mate } else { over };
    let mut worn = Vec::new();
    for piece in outfit {
        let main = match piece.kind() {
            "top" => top,
            "bottom" => bottom,
            "dress" => gown.0,
            "over" => coat,
            "shoes" => deep,
            "hat" if covered => coat,
            "hat" => hero,
            "extra" => bag.0,
            _ => continue,
        };
        worn.push(Worn::new(
            &piece.name,
            main,
            on(main, [light, hero, deep]),
            on(main, [trim, mate, light]),
        ));
    }
    worn
}
