//! The sluice is a safe hub. Only the quarry owns the patrol.
mod dialogue;
mod quests;
use crate::{
    camera::Shot,
    enemies::{Encounter, Status},
    sim::Sim,
};
use dialogue::{Action, Page};
use glam::{Mat4, Quat, Vec3};
pub use quests::{Progress, Stage};
use slm_core::{
    events::GameEvent,
    input::Buttons,
    ui_model::{Contact, ContactIcon, HudModel},
    view::{ActorKind, ActorView, BodyState, Motion, PropKind, PropView},
};
use slm_level::road::{BOARD, KEEPER, LENS, PRISM, Region};

#[derive(Default)]
pub struct Journey {
    pub progress: Progress,
    page: Option<Page>,
    selected: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Site {
    Board,
    Iria,
    Lens,
    Prism,
}

impl Site {
    fn info(self) -> (Vec3, &'static str, f32) {
        match self {
            Self::Board => (BOARD, "job.board", 2.65),
            Self::Iria => (KEEPER, "iria.name", 2.22),
            Self::Lens => (LENS, "job.lens", 1.4),
            Self::Prism => (PRISM, "job.prism", 1.4),
        }
    }
}

impl Journey {
    pub fn open(&self) -> bool {
        self.page.is_some()
    }
    pub fn close(&mut self) {
        self.page = None;
        self.selected = 0;
    }
    fn sites(&self) -> impl Iterator<Item = Site> {
        let p = self.progress;
        [Site::Board, Site::Iria, Site::Lens, Site::Prism]
            .into_iter()
            .filter(move |site| match site {
                Site::Lens => p.lamp == Stage::Active && !p.lens,
                Site::Prism => p.lamp == Stage::Active && !p.prism,
                _ => true,
            })
    }
    fn nearby(&self, sim: &Sim) -> Option<Site> {
        self.sites().find(|site| {
            sim.player.pos.distance(site.info().0) < 2.85 && sim.player.ground.is_some()
        })
    }
    fn choose(&mut self, sim: &mut Sim, page: Page) {
        let direction = sim.controls.menu_direction();
        let keys = &sim.controls;
        let options = page.choices(self.progress);
        let n = options.len();
        if keys.pressed(Buttons::UI_BACK) {
            self.close();
        } else if direction < 0 {
            self.selected = (self.selected + n - 1) % n;
        } else if direction > 0 {
            self.selected = (self.selected + 1) % n;
        } else if keys.pressed(Buttons::UI_ACCEPT | Buttons::INTERACT) {
            let (_, action) = options.into_iter().nth(self.selected).unwrap();
            self.close();
            if matches!(action, Action::PayLight | Action::PayPatrol) {
                sim.events.push(GameEvent::PickupVial {
                    pos: sim.player.pos,
                });
            }
            match action {
                Action::Open(next) => self.page = Some(next),
                Action::Close => {}
                Action::Accept => self.progress.bounty = Stage::Active,
                Action::Refer => self.progress.lamp = Stage::Referred,
                Action::Help => self.progress.lamp = Stage::Active,
                Action::PayPatrol => {
                    self.progress.bounty = Stage::Paid;
                    sim.player.vials = sim.player.vials.saturating_add(2);
                    self.page = Some(Page::PaidPatrol);
                }
                Action::PayLight => {
                    self.progress.lamp = Stage::Paid;
                    sim.player.vials = sim.player.vials.saturating_add(1);
                    self.page = Some(Page::PaidLight);
                }
            }
        }
        if !self.open() && !page.notice() {
            sim.camera.end_shot();
        }
    }

    pub fn step(&mut self, sim: &mut Sim) {
        let before = self.progress;
        let feet = sim.player.pos;
        let group = Encounter::Quarry;
        if sim.enemies.status(group) == Status::Defeated {
            self.progress.cleared = true;
        } else if !before.cleared && Region::at(feet) == Region::Quarry {
            sim.enemies.quarry_patrol(&mut sim.physics, feet);
        }
        if let Some(page) = self.page {
            self.choose(sim, page);
            sim.controls.consume_menu();
        } else if sim.controls.pressed(Buttons::INTERACT)
            && sim.player.health > 0.
            && let Some(site) = self.nearby(sim)
        {
            if matches!(site, Site::Lens | Site::Prism) {
                sim.events
                    .push(GameEvent::PickupRelic { pos: site.info().0 });
            }
            match site {
                Site::Lens => self.progress.lens = true,
                Site::Prism => self.progress.prism = true,
                Site::Board => self.page = Some(Page::Board),
                Site::Iria => {
                    self.page = Some(Page::Iria);
                    sim.camera.play_shot(Shot {
                        eye: KEEPER + Vec3::new(1.50, 1.53, 0.93),
                        target: KEEPER + Vec3::new(0.40, 1.34, -0.44),
                        fov_y: 0.77,
                        blend_in: 0.36,
                        hold: 3600.,
                        blend_out: 0.32,
                    });
                }
            }
            sim.controls.consume_menu();
        }
        if self.progress != before {
            sim.events.push(GameEvent::Checkpoint);
        }
    }

    pub fn present(
        &self,
        sim: &Sim,
        hud: &mut HudModel,
        actors: &mut Vec<ActorView>,
        props: &mut Vec<(u64, PropView)>,
    ) {
        let p = self.progress;
        let talking = self.page.is_some_and(|page| !page.notice());
        let delta = sim.player.pos - KEEPER;
        let time = sim.time as f32;
        if delta.length() < 90. {
            let facing = if talking {
                Vec3::new(1.85, 0., 1.17)
            } else {
                delta
            };
            actors.push(ActorView {
                id: 5000,
                kind: ActorKind::Resident,
                position: KEEPER,
                rotation: Quat::from_rotation_y(slm_core::math::yaw_of(facing)),
                body: BodyState {
                    motion: if talking {
                        Motion::Talk
                    } else {
                        Motion::Ground
                    },
                    time,
                    grounded: true,
                    face: slm_core::view::Expression {
                        smile: match self.page {
                            Some(Page::History) => 0.26,
                            Some(Page::PaidLight | Page::PaidPatrol) => 0.86,
                            _ if talking => 0.63,
                            _ => 0.37,
                        },
                        mouth_open: if talking {
                            let syllable = (time * 13.0).sin() * 0.5 + 0.5;
                            (0.10 + 0.34 * syllable) * (time * 2.9).cos().max(0.0)
                        } else { 0.0 },
                        ..Default::default()
                    },
                    look_at: Some(KEEPER + facing + Vec3::Y * 1.5),
                    ..Default::default()
                },
                loadout: Default::default(),
                fx: Default::default(),
            });
        }
        hud.conversation = self.page.map(|page| page.view(p, self.selected));
        hud.quests = p.tracks(sim.enemies.quarry_losses(), sim.player.pos);
        let near = self.nearby(sim);
        for site in self.sites() {
            let (pos, label, h) = site.info();
            if matches!(site, Site::Lens | Site::Prism) {
                let xf = Mat4::from_translation(pos + Vec3::Y * (0.68 + 0.08 * (2. * time).sin()))
                    * Mat4::from_rotation_y(time);
                props.push((
                    u64::MAX - site as u64,
                    PropView {
                        kind: PropKind::Relic,
                        transform: xf,
                        state: 0.,
                        fx: Default::default(),
                    },
                ));
            }
            let icon = match site {
                Site::Lens | Site::Prism => ContactIcon::Item,
                Site::Iria if p.bounty_ready() || p.lamp_ready() || p.lamp == Stage::Referred => {
                    ContactIcon::Report
                }
                Site::Board if p.bounty == Stage::Available || p.lamp == Stage::Available => {
                    ContactIcon::Offer
                }
                Site::Iria if p.lamp == Stage::Available => ContactIcon::Offer,
                _ => ContactIcon::Idle,
            };
            let range = match icon {
                ContactIcon::Item => 18.,
                ContactIcon::Idle => 6.,
                _ => 23.,
            };
            if sim.player.pos.distance(pos) < range {
                hud.contacts.push(Contact {
                    at: pos + Vec3::Y * h,
                    label,
                    nearby: near == Some(site),
                    icon,
                });
            }
        }
    }
}
