//! Build resident costumes once per session from a single wardrobe.
use anyhow::Result;
use slm_anim::{CharacterAsset, people::Wardrobe};
use slm_core::{
    people::Look,
    view::{ActorKind, Passerby, Resident},
};

pub fn load() -> Result<Vec<(ActorKind, CharacterAsset)>> {
    use Passerby::*;
    use Resident::*;
    let wardrobe = Wardrobe::load()?;
    let streets: [Look; 3] =
        slm_core::people::read_looks(include_str!("../../../assets/models/people/streets.ron"))?
            .try_into()
            .map_err(|_| anyhow::anyhow!("expected a shopper, porter and scholar"))?;
    [Iria, Mara, Teo, Alba, Ines]
        .into_iter()
        .map(|person| Ok((ActorKind::Resident(person), costume(person)?)))
        .chain(
            [Shopper, Porter, Scholar]
                .into_iter()
                .zip(streets)
                .map(|(role, look)| Ok((ActorKind::Passerby(role), look))),
        )
        .map(|entry: Result<_>| {
            let (kind, look) = entry?;
            Ok((kind, wardrobe.dress(&look)?))
        })
        .collect()
}

fn costume(person: Resident) -> Result<Look> {
    use Resident::*;
    let recipe = match person {
        Iria => include_str!("../../../assets/models/people/iria.ron"),
        Mara => include_str!("../../../assets/models/people/mara.ron"),
        Teo => include_str!("../../../assets/models/people/teo.ron"),
        Alba => include_str!("../../../assets/models/people/alba.ron"),
        Ines => include_str!("../../../assets/models/people/ines.ron"),
    };
    Ok(ron::from_str(recipe)?)
}
