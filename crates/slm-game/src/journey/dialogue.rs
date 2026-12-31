//! Pages share a single list of labelled actions between input and rendering.
use super::quests::{Progress, Stage};
use super::town::Scene;
use slm_core::ui_model::Conversation;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Board,
    Patrol,
    Light,
    Iria,
    History,
    Directions,
    PaidPatrol,
    PaidLight,
    Town(Scene),
}

pub enum Action {
    Shop,
    Open(Page),
    Accept,
    Refer,
    Help,
    PayPatrol,
    PayLight,
    Close,
    Correct,
    Shelter,
    Offer,
    Volunteer,
    Deliver,
    Register,
    Mend,
    ReturnKite,
    Supper,
}

impl Page {
    pub fn notice(self) -> bool {
        matches!(self, Self::Board | Self::Patrol | Self::Light)
    }
    pub fn choices(self, p: Progress) -> Vec<(&'static str, Action)> {
        use Action::*;
        use Page::*;
        let mut rows = vec![];
        match self {
            Town(scene) => return scene.choices(p),
            Board => {
                if p.bounty != Stage::Paid {
                    rows.push(("job.bounty", Open(Patrol)));
                }
                if p.lamp != Stage::Paid {
                    rows.push(("job.lamp", Open(Light)));
                }
            }
            Patrol | Light => {
                if self == Patrol && p.bounty == Stage::Available {
                    rows.push(("job.accept", Accept));
                }
                if self == Light && p.lamp == Stage::Available {
                    rows.push(("job.follow", Refer));
                }
                rows.push(("job.other", Open(Board)));
            }
            Iria => {
                if p.bounty_ready() {
                    rows.push(("iria.report", PayPatrol));
                }
                if p.lamp_ready() {
                    rows.push(("iria.give", PayLight));
                }
                if !p.lamp_ready() && p.lamp != Stage::Paid {
                    rows.push(("iria.ask", Open(Directions)));
                }
                rows.push(("iria.why", Open(History)));
            }
            Directions | History => {
                if self == Directions && matches!(p.lamp, Stage::Available | Stage::Referred) {
                    rows.push(("iria.help", Help));
                }
                rows.push(("iria.more", Open(Iria)));
            }
            PaidPatrol | PaidLight => rows.push(("iria.more", Open(Iria))),
        }
        rows.push((
            if self.notice() {
                "job.close"
            } else {
                "iria.leave"
            },
            Close,
        ));
        rows
    }
    pub fn view(self, p: Progress, selected: usize) -> Conversation {
        use Page::*;
        let role = match self {
            Town(scene) => super::town::person(scene.speaker()).2,
            _ if self.notice() => "job.guild",
            _ => "iria.role",
        };
        let title = match self {
            Town(scene) => super::town::person(scene.speaker()).1,
            Board => "job.board",
            Patrol => "job.bounty",
            Light => "job.lamp",
            _ => "iria.name",
        };
        let line = match self {
            Town(scene) => scene.line(p),
            Board if p.bounty == Stage::Paid && p.lamp == Stage::Paid => "job.empty",
            Board => "job.intro",
            Patrol => "job.patrol_note",
            Light => "job.lamp_note",
            Iria if p.bounty_ready() || p.lamp_ready() => "iria.back",
            Iria if p.lamp == Stage::Paid => "iria.lit",
            Iria => "iria.hello",
            History => "iria.history",
            Directions => "iria.directions",
            PaidPatrol => "iria.patrol_paid",
            PaidLight => "iria.lamp_paid",
        };
        Conversation {
            notice: self.notice(),
            role,
            title,
            line,
            selected,
            choices: self.choices(p).into_iter().map(|(key, _)| key).collect(),
        }
    }
}
