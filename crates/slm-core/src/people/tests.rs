use std::collections::HashMap;

use super::*;

fn piece(name: &str, tags: &[&str], forbids: &[&str]) -> Piece {
    let list = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect();
    Piece {
        name: name.to_owned(),
        tags: list(tags),
        forbids: list(forbids),
    }
}

fn catalogue() -> Catalogue {
    Catalogue {
        pieces: vec![
            piece("brows:soft", &[], &[]),
            piece("brows:thick", &["m"], &[]),
            piece("beard:full", &[], &[]),
            piece("beard:moustache", &[], &["hat:hood"]),
            piece("hair:bob", &["f", "flat_hair"], &[]),
            piece("hair:tails", &["f"], &["over:cape"]),
            piece("hair:short", &["m", "flat_hair"], &[]),
            piece("hair:bun", &["elder"], &["hat"]),
            piece("hair:messy", &[], &[]),
            piece("top:shirt", &["plain"], &[]),
            piece("top:blouse", &["f", "fine"], &["bottom:trousers"]),
            piece("top:vest", &["sleeveless", "work"], &[]),
            piece("bottom:trousers", &[], &[]),
            piece("bottom:skirt", &["f", "long"], &["over:coat"]),
            piece("dress:gown", &["f", "long"], &["extra:belt"]),
            piece("dress:robe", &["fine", "long"], &[]),
            piece("shoes:boots", &[], &[]),
            piece("shoes:sandals", &["f"], &["over:coat"]),
            piece("over:coat", &["long"], &[]),
            piece("over:cape", &[], &[]),
            piece("over:apron", &["work"], &["dress"]),
            piece("hat:straw", &["needs_flat_hair"], &[]),
            piece("hat:hood", &[], &["over:cape", "hair:bob"]),
            piece("extra:bag", &[], &[]),
            piece("extra:belt", &[], &[]),
            piece("extra:glasses", &["elder"], &[]),
        ],
    }
}

fn everyone() -> impl Iterator<Item = (u64, Folk)> {
    let folks = Folk::NAMES.map(|name| Folk::named(name).unwrap());
    folks
        .into_iter()
        .flat_map(|folk| (0..300).map(move |seed| (seed, folk.clone())))
}

#[test]
fn growing_is_deterministic_and_always_wearable() {
    let catalogue = catalogue();
    for (seed, folk) in everyone() {
        let look = Look::grow(seed, &folk, &catalogue);
        assert_eq!(look, Look::grow(seed, &folk, &catalogue));
        let problems = catalogue.problems(&look);
        assert!(problems.is_empty(), "{} {seed}: {problems:?}", folk.name);
        let kinds: Vec<&str> = look.worn.iter().map(|w| kind_of(&w.piece)).collect();
        let has = |k: &str| kinds.contains(&k);
        assert!(
            has("shoes") && (has("dress") || has("top") && has("bottom")),
            "{kinds:?}"
        );
        assert!(!look.hair.is_empty() && !look.brows.is_empty());
        for (name, amount) in look.shapes() {
            assert!((-0.5..=1.0).contains(&amount), "{name} is {amount}");
        }
        assert!((0.9..1.1).contains(&look.height));
    }
}

#[test]
fn five_hundred_residents_are_all_different() {
    let (folk, catalogue) = (Folk::default(), catalogue());
    let looks: Vec<Look> = (0..500)
        .map(|seed| Look::grow(seed, &folk, &catalogue))
        .collect();
    for (i, a) in looks.iter().enumerate() {
        for b in &looks[i + 1..] {
            assert_ne!(a, b);
            assert!(a.face != b.face || a.hair != b.hair || a.worn != b.worn);
        }
    }
}

#[test]
fn a_town_has_all_sorts_of_people() {
    let (folk, catalogue) = (Folk::default(), catalogue());
    let looks: Vec<Look> = (0..2000)
        .map(|seed| Look::grow(seed, &folk, &catalogue))
        .collect();
    let share = |f: &dyn Fn(&Look) -> bool| {
        looks.iter().filter(|l| f(l)).count() as f32 / looks.len() as f32
    };
    assert!((0.43..0.53).contains(&share(&|l| l.male > 0.5)));
    assert!((0.02..0.3).contains(&share(&|l| l.elder > 0.5)));
    assert!(share(&|l| l.skin.luma() < 0.55) > 0.05);
    assert!(share(&|l| l.skin.luma() > 0.85) > 0.2);
    let mut used: HashMap<&str, usize> = HashMap::new();
    for worn in looks.iter().flat_map(|l| &l.worn) {
        *used.entry(&worn.piece).or_default() += 1;
    }
    for piece in &catalogue.pieces {
        if !["brows", "beard", "hair"].contains(&piece.kind()) {
            assert!(
                used.get(piece.name.as_str()).is_some_and(|&n| n > 5),
                "{}",
                piece.name
            );
        }
    }
    let young = Folk {
        age: (18.0, 22.0, 30.0),
        ..Folk::default()
    };
    for seed in 0..300 {
        let look = Look::grow(seed, &young, &catalogue);
        assert!(look.elder == 0.0 && look.hair != "bun");
    }
}

#[test]
fn a_new_piece_only_changes_those_who_wear_it() {
    let (folk, old) = (Folk::default(), catalogue());
    let mut new = old.clone();
    new.pieces.insert(3, piece("extra:scarf", &[], &[]));
    for seed in 0..300 {
        let (a, b) = (Look::grow(seed, &folk, &old), Look::grow(seed, &folk, &new));
        if b.worn.iter().all(|w| w.piece != "extra:scarf") {
            assert_eq!(a, b);
        }
    }
}

#[test]
fn an_impossible_or_empty_wardrobe_does_not_hang() {
    let look = Look::grow(1, &Folk::default(), &Catalogue::default());
    assert!(look.worn.is_empty() && look.hair.is_empty());
    let clash = Catalogue {
        pieces: vec![
            piece("top:a", &[], &["bottom"]),
            piece("bottom:b", &[], &[]),
        ],
    };
    for seed in 0..50 {
        let look = Look::grow(seed, &Folk::default(), &clash);
        assert!(clash.problems(&look).is_empty());
    }
}

#[test]
fn recipes_read_well_and_survive_a_round_trip() {
    let short: Look = ron::from_str(
        r##"(male: 1, strong: 0.5, face: (jaw: 0.4), skin: "#e3ab84", hair: "short",
            worn: [(piece: "top:shirt", main: "#7aa9cf"), (piece: "shoes:boots")])"##,
    )
    .unwrap();
    assert_eq!(short.height, 1.0);
    assert_eq!(short.pieces(), ["hair:short", "top:shirt", "shoes:boots"]);
    assert!(ron::from_str::<Look>(r##"(skin: "peach")"##).is_err());
    assert!(ron::from_str::<Look>("(hihgt: 1.0)").is_err());

    assert_eq!(read_looks("(male: 1)").unwrap().len(), 1);
    assert!(
        read_looks("[(), (mael: 1)]")
            .unwrap_err()
            .to_string()
            .contains("mael")
    );

    let catalogue = catalogue();
    let looks: Vec<Look> = (0..9)
        .map(|s| Look::grow(s, &Folk::market(), &catalogue))
        .collect();
    assert_eq!(read_looks(&write_looks(&looks).unwrap()).unwrap(), looks);
    for (seed, folk) in everyone().step_by(7) {
        let look = Look::grow(seed, &folk, &catalogue);
        let text = ron::ser::to_string_pretty(&look, ron::ser::PrettyConfig::default()).unwrap();
        assert_eq!(ron::from_str::<Look>(&text).unwrap(), look, "{text}");
        let text = ron::to_string(&folk).unwrap();
        assert_eq!(ron::from_str::<Folk>(&text).unwrap(), folk);
    }
}
