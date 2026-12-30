//! Build resident costumes once per session from a single wardrobe.
use anyhow::Result;
use slm_anim::{CharacterAsset, people::Wardrobe};
use slm_core::{
    people::{Look, Paint, Worn},
    view::{ActorKind, Passerby, Resident},
};

pub fn load() -> Result<Vec<(ActorKind, CharacterAsset)>> {
    use Passerby::*;
    use Resident::*;
    let wardrobe = Wardrobe::load()?;
    [Iria, Mara, Teo, Alba, Ines]
        .into_iter()
        .map(|person| (ActorKind::Resident(person), costume(person)))
        .chain(
            [Shopper, Porter, Scholar]
                .into_iter()
                .map(|role| (ActorKind::Passerby(role), street_costume(role))),
        )
        .map(|(kind, look)| {
            let mut resident = wardrobe.dress(&look)?;
            // The moving lips and eyelids cross the ink hull at portrait range.
            for part in &mut resident.model.parts {
                if part.material.shading == slm_core::material::Shading::Face {
                    part.material.outline = 0.;
                }
            }
            Ok((kind, resident))
        })
        .collect()
}

fn costume(person: Resident) -> Look {
    use Resident::*;
    let (hair, hair_color, top, color) = match person {
        Iria => ("braid", 0x683a28, "top:work", 0x308782),
        Mara => ("bob", 0xac5026, "top:wrap", 0xb94228),
        Teo => ("crop", 0x382429, "top:sailor", 0x427191),
        Alba => ("bun", 0x4e3028, "dress:pinafore", 0x974355),
        Ines => ("half_up", 0x3a293a, "top:blouse", 0x415898),
    };
    let piece = |name, color| {
        Worn::new(
            name,
            Paint::hex(color),
            Paint::hex(0xf7e5bc),
            Paint::hex(0xeeba69),
        )
    };
    let mut worn = vec![piece(top, color), piece("shoes:ankle", 0x653928)];
    if person != Alba {
        worn.push(piece("bottom:work", 0x26364c));
    }
    if matches!(person, Iria | Teo) {
        worn.push(piece("extra:tool_belt", 0x783b21));
    }
    if person != Teo {
        worn.push(piece("extra:earrings", 0xefba64));
    }
    Look {
        hair: hair.into(),
        brows: "soft".into(),
        hair_root: Paint::hex(hair_color),
        hair_tip: Paint::hex(hair_color),
        male: if person == Teo { 1. } else { 0. },
        elder: if person == Alba { 0.42 } else { 0. },
        skin: Paint::hex(match person {
            Teo => 0xba7651,
            Mara => 0xe5a77e,
            Alba => 0xcd8757,
            _ => 0xf2b99a,
        }),
        worn,
        ..Look::default()
    }
}

fn street_costume(role: Passerby) -> Look {
    use Passerby::*;
    let (hair, hue, top, dye) = match role {
        Shopper => ("ponytail", 0x442818, "dress:midi", 0x258269),
        Porter => ("messy", 0x231c23, "top:linen", 0xdb8731),
        Scholar => ("curly", 0x987057, "dress:robe", 0x774168),
    };
    let piece = |name, color| {
        Worn::new(
            name,
            Paint::hex(color),
            Paint::hex(0xffecbc),
            Paint::hex(0xdb9844),
        )
    };
    let mut worn = vec![piece(top, dye), piece("shoes:ankle", 0x613524)];
    if role == Porter {
        worn.push(piece("bottom:work", 0x433536));
    }
    Look {
        hair: hair.into(),
        hair_root: Paint::hex(hue),
        hair_tip: Paint::hex(hue),
        brows: "soft".into(),
        male: if role == Porter { 1. } else { 0. },
        elder: if role == Scholar { 0.6 } else { 0. },
        worn,
        ..Look::default()
    }
}
