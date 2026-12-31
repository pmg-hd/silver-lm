//! Persistent facts are separate from the encounter's transient headcount.
use serde::{Deserialize, Serialize};
use slm_core::ui_model::{Goal, QuestView};
use slm_level::road::{KEEPER, LENS, POSTS, PRISM, YARD};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    #[default]
    Available,
    Referred,
    Active,
    Paid,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub talents: slm_core::talents::Talents,
    pub bounty: Stage,
    pub lamp: Stage,
    pub lens: bool,
    pub prism: bool,
    pub cleared: bool,
    pub mill_clear: bool,
    pub corrected: bool,
    pub lit: bool,
    pub mail: Stage,
    pub satchel: bool,
    pub registered: bool,
    pub kite: Stage,
    pub fabric: bool,
    pub thread: bool,
    pub rain_seed: bool,
}

impl Progress {
    pub fn kite_ready(self) -> bool {
        self.kite == Stage::Active && self.fabric && self.thread
    }
    pub fn bounty_ready(self) -> bool {
        self.bounty == Stage::Active && self.cleared
    }
    pub fn lamp_ready(self) -> bool {
        self.lamp == Stage::Active && self.lens && self.prism
    }
    pub fn tracks(self, losses: usize, feet: glam::Vec3) -> Vec<QuestView> {
        let mut list = vec![];
        let mut track = |title, goals, target| {
            list.push(QuestView {
                title,
                goals,
                target,
                distance: feet.distance(target),
            })
        };
        let return_to_iria = || Goal {
            label: "job.return",
            count: 0,
            total: 1,
        };
        if self.bounty == Stage::Active {
            let mut goals = vec![Goal {
                label: "job.guards",
                count: if self.cleared { POSTS.len() } else { losses },
                total: POSTS.len(),
            }];
            if self.cleared {
                goals.push(return_to_iria());
            }
            track(
                "job.bounty",
                goals,
                if self.cleared { KEEPER } else { YARD },
            );
        }
        if self.lamp == Stage::Referred {
            track(
                "job.lamp",
                vec![Goal {
                    label: "job.ask",
                    count: 0,
                    total: 1,
                }],
                KEEPER,
            );
        }
        if self.lamp == Stage::Active {
            let mut goals = vec![
                Goal {
                    label: "job.lens",
                    count: self.lens as usize,
                    total: 1,
                },
                Goal {
                    label: "job.prism",
                    count: self.prism as usize,
                    total: 1,
                },
            ];
            if self.lamp_ready() {
                goals.push(return_to_iria());
            }
            let target = match (self.lens, self.prism) {
                (true, true) => KEEPER,
                (true, false) => PRISM,
                (false, false) if feet.distance(PRISM) < feet.distance(LENS) => PRISM,
                _ => LENS,
            };
            track("job.lamp", goals, target);
        }
        use slm_level::aurelia::{BAG, CLERK, MILL, WRIGHT};
        if self.mail == Stage::Active {
            let mut goals = vec![
                Goal {
                    label: "mail.road",
                    count: self.mill_clear as usize,
                    total: 1,
                },
                Goal {
                    label: "mail.bag",
                    count: self.satchel as usize,
                    total: 1,
                },
            ];
            let target = if !self.mill_clear {
                MILL
            } else if !self.satchel {
                BAG
            } else {
                goals.push(Goal {
                    label: "mail.return",
                    count: 0,
                    total: 1,
                });
                WRIGHT
            };
            track("mail.title", goals, target);
        }
        if self.mail == Stage::Paid && !self.registered {
            track(
                "mail.ledger",
                vec![Goal {
                    label: "mail.sign",
                    count: 0,
                    total: 1,
                }],
                CLERK,
            );
        }
        if self.kite == Stage::Active {
            use slm_level::aurelia::{
                HOST,
                heights::{KITE, THREAD},
            };
            let mut goals = vec![
                Goal {
                    label: "kite.garden",
                    count: self.fabric as usize,
                    total: 1,
                },
                Goal {
                    label: "kite.workshop",
                    count: self.thread as usize,
                    total: 1,
                },
            ];
            let target = match (self.fabric, self.thread) {
                (true, true) => {
                    goals.push(Goal {
                        label: "kite.return",
                        count: 0,
                        total: 1,
                    });
                    HOST
                }
                (false, true) => KITE,
                (false, false) if feet.distance(KITE) < feet.distance(THREAD) => KITE,
                _ => THREAD,
            };
            track("kite.title", goals, target);
        }
        list
    }
}
