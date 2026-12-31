//! Characters share facts about the delivery. Only Mara heard the conversation
//! on the bridge. Other residents form their impressions from their own evidence.
use super::{
    Progress, Stage,
    dialogue::{Action, Page},
};
use glam::Vec3;
use slm_core::view::Resident;
use slm_level::{aurelia::*, road::KEEPER};

pub(super) const PEOPLE: [Resident; 5] = [
    Resident::Iria,
    Resident::Mara,
    Resident::Teo,
    Resident::Alba,
    Resident::Ines,
];

pub(super) fn person(r: Resident) -> (Vec3, &'static str, &'static str) {
    match r {
        Resident::Iria => (KEEPER, "iria.name", "iria.role"),
        Resident::Mara => (LIGHTER, "mara.name", "mara.role"),
        Resident::Teo => (WRIGHT, "teo.name", "teo.role"),
        Resident::Alba => (HOST, "alba.name", "alba.role"),
        Resident::Ines => (CLERK, "ines.name", "ines.role"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    Bridge,
    Explanation,
    Request,
    Brief,
    Flame,
    Workshop,
    River,
    Delivered,
    Inn,
    Rumour,
    Kite,
    Repaired,
    Supper,
    Registry,
    Ledger,
    Signed,
}

impl Scene {
    pub fn speaker(self) -> Resident {
        use Scene::*;
        match self {
            Bridge | Explanation | Request | Brief | Flame => Resident::Mara,
            Workshop | Delivered | River => Resident::Teo,
            Inn | Rumour | Kite | Repaired | Supper => Resident::Alba,
            Registry | Signed | Ledger => Resident::Ines,
        }
    }
    pub fn line(self, p: Progress) -> &'static str {
        use Scene::*;
        match self {
            Bridge if p.mail == Stage::Paid => "mara.thanks",
            Bridge if p.satchel && !p.mill_clear => "mail.unsafe",
            Bridge if p.mail == Stage::Active => "mara.wait",
            Bridge if p.corrected || p.lit => "mara.again",
            Bridge => "mara.first",
            Explanation => "mara.sorry",
            Request | Brief if p.mill_clear => "mara.clear",
            Request | Brief => "mara.request",
            Flame => "mara.flame",
            Workshop if p.mail == Stage::Paid => "teo.after",
            Workshop if p.satchel && p.mill_clear => "teo.ready",
            Workshop if p.satchel => "mail.unsafe",
            Workshop if p.mail == Stage::Active => "teo.wait",
            Workshop => "teo.first",
            River => "teo.river",
            Delivered => "teo.paid",
            Kite => "kite.story",
            Repaired => "kite.repaired",
            Supper => "alba.supper",
            Inn if p.kite_ready() => "kite.ready",
            Inn if p.kite == Stage::Paid => "kite.after",
            Inn if p.mail == Stage::Paid => "alba.after",
            Inn if p.lit => "alba.light",
            Inn => "alba.first",
            Rumour => "alba.rumour",
            Registry if p.registered => "ines.after",
            Registry if p.mail == Stage::Paid => "ines.ready",
            Registry => "ines.first",
            Ledger => "ines.ledger",
            Signed => "ines.signed",
        }
    }
    pub fn choices(self, p: Progress) -> Vec<(&'static str, Action)> {
        use Scene::*;
        let mut choices = vec![];
        let go = |scene| Action::Open(Page::Town(scene));
        match self {
            Bridge | Explanation | Flame => {
                if self == Bridge && !p.corrected && !p.lit && p.mail == Stage::Available {
                    choices.push(("mara.correct", Action::Correct));
                }
                if p.mail == Stage::Available {
                    choices.push(("mara.ask", go(Request)));
                    choices.push(("mara.offer", Action::Offer));
                }
                if !p.lit {
                    choices.push(("mara.shield", Action::Shelter));
                }
            }
            Request => choices.push(("mara.accept", Action::Volunteer)),
            Workshop => {
                if p.satchel && p.mill_clear && p.mail == Stage::Active {
                    choices.push(("teo.deliver", Action::Deliver));
                }
                choices.push(("teo.ask", go(River)));
            }
            Inn => {
                if p.kite_ready() {
                    choices.push(("kite.give", Action::ReturnKite));
                }
                if p.kite == Stage::Available {
                    choices.push(("kite.ask", go(Kite)));
                }
                choices.push(("alba.ask", go(Rumour)));
                choices.push(("alba.eat", Action::Supper));
                choices.push(("tal.shop", Action::Shop));
            }
            Kite => choices.push(("kite.accept", Action::Mend)),
            Registry => {
                if !p.registered && p.mail == Stage::Paid {
                    choices.push(("ines.sign", Action::Register));
                }
                choices.push(("ines.ask", go(Ledger)));
            }
            _ => {}
        }
        choices.push(("town.leave", Action::Close));
        choices
    }
}
