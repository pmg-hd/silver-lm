//! Road encounters, resident interactions and quest presentation.
mod dialogue;
mod quests;
mod stroll;
mod town;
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
    view::{ActorKind, ActorView, BodyState, Motion, PropKind, PropView, Resident},
};
use slm_level::{
    aurelia,
    road::{BOARD, LENS, PRISM, Region},
};
use town::{PEOPLE, Scene, person};

#[derive(Default)]
pub struct Journey {
    pub progress: Progress,
    page: Option<Page>,
    selected: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Site {
    Ferry,
    Board,
    Local(Resident),
    Satchel,
    Kite,
    Thread,
    Lens,
    Prism,
}

impl Site {
    fn pickup(self) -> Option<(u64, PropKind)> {
        Some(match self {
            Self::Lens => (1, PropKind::Relic),
            Self::Prism => (2, PropKind::Relic),
            Self::Satchel => (3, PropKind::Mailbag),
            Self::Kite => (5, PropKind::Kite),
            Self::Thread => (6, PropKind::Spool),
            _ => return None,
        })
    }
    fn info(self) -> (Vec3, &'static str, f32) {
        match self {
            Self::Ferry => (slm_level::canopy::FERRY, "rain.ferry", 2.55),
            Self::Board => (BOARD, "job.board", 2.65),
            Self::Local(r) => {
                let (p, name, _) = person(r);
                (p, name, 2.22)
            }
            Self::Kite => (aurelia::heights::KITE, "kite.item", 1.6),
            Self::Thread => (aurelia::heights::THREAD, "kite.spool", 1.5),
            Self::Satchel => (aurelia::BAG, "mail.bag", 1.4),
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
        [
            Site::Ferry,
            Site::Board,
            Site::Lens,
            Site::Prism,
            Site::Satchel,
            Site::Kite,
            Site::Thread,
        ]
        .into_iter()
        .chain(PEOPLE.map(Site::Local))
        .filter(move |site| match site {
            Site::Kite => p.kite == Stage::Active && !p.fabric,
            Site::Thread => p.kite == Stage::Active && !p.thread,
            Site::Satchel => p.mail == Stage::Active && !p.satchel,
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
            if matches!(
                action,
                Action::PayLight | Action::PayPatrol | Action::Deliver | Action::ReturnKite
            ) {
                self.progress.talents.coins = self.progress.talents.coins.saturating_add(35);
                sim.magic.notify("tal.pay");
                sim.events.push(GameEvent::PickupVial {
                    pos: sim.player.pos,
                });
            }
            match action {
                Action::Open(next) => self.page = Some(next),
                Action::Close => {}
                Action::Correct => {
                    self.progress.corrected = true;
                    self.page = Some(Page::Town(Scene::Explanation));
                }
                Action::Shelter => {
                    self.progress.lit = true;
                    self.page = Some(Page::Town(Scene::Flame));
                }
                Action::Offer => {
                    self.progress.mail = Stage::Active;
                    self.page = Some(Page::Town(Scene::Brief));
                }
                Action::Volunteer => self.progress.mail = Stage::Active,
                Action::Deliver => {
                    self.progress.mail = Stage::Paid;
                    sim.player.vials = sim.player.vials.saturating_add(2);
                    self.page = Some(Page::Town(Scene::Delivered));
                }
                Action::Mend => self.progress.kite = Stage::Active,
                Action::ReturnKite => {
                    self.progress.kite = Stage::Paid;
                    sim.player.vials = sim.player.vials.saturating_add(1);
                    self.page = Some(Page::Town(Scene::Repaired));
                }
                Action::Shop => sim.magic.open_shop = true,
                Action::Supper => {
                    self.progress.talents.mana = slm_core::talents::CAP;
                    sim.player.health = 1.;
                    self.page = Some(Page::Town(Scene::Supper));
                }
                Action::Register => {
                    self.progress.registered = true;
                    self.page = Some(Page::Town(Scene::Signed));
                }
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
        } else if Region::at(feet) == Region::Mill && sim.enemies.status(group) != Status::Absent {
            sim.enemies.remove(group, &mut sim.physics);
        } else if !before.cleared && Region::at(feet) == Region::Quarry {
            sim.enemies.quarry_patrol(&mut sim.physics, feet);
        }
        // The patrol has a bounded district. Neither the bridge nor the quarry inherits it.
        let mill = Encounter::Mill;
        match sim.enemies.status(mill) {
            Status::Defeated => self.progress.mill_clear = true,
            Status::Absent if !before.mill_clear && (-633.0..=-555.0).contains(&feet.z) => {
                sim.enemies.spawn(mill, &mut sim.physics);
            }
            Status::Fighting | Status::Unaware if !(-643.0..=-549.0).contains(&feet.z) => {
                sim.enemies.remove(mill, &mut sim.physics);
            }
            _ => {}
        }
        if let Some(page) = self.page {
            self.choose(sim, page);
            sim.controls.consume_menu();
        } else if sim.controls.pressed(Buttons::INTERACT)
            && sim.player.health > 0.
            && let Some(site) = self.nearby(sim)
        {
            if site.pickup().is_some() {
                sim.events
                    .push(GameEvent::PickupRelic { pos: site.info().0 });
            }
            match site {
                Site::Ferry => sim.visit_sanctuary(self.progress.rain_seed),
                Site::Kite => self.progress.fabric = true,
                Site::Thread => self.progress.thread = true,
                Site::Satchel => self.progress.satchel = true,
                Site::Lens => self.progress.lens = true,
                Site::Prism => self.progress.prism = true,
                Site::Board => self.page = Some(Page::Board),
                Site::Local(r) => {
                    self.page = Some(match r {
                        Resident::Iria => Page::Iria,
                        Resident::Mara => Page::Town(Scene::Bridge),
                        Resident::Teo => Page::Town(Scene::Workshop),
                        Resident::Alba => Page::Town(Scene::Inn),
                        Resident::Ines => Page::Town(Scene::Registry),
                    });
                    let (position, _, _) = person(r);
                    sim.camera.play_shot(Shot {
                        eye: position + Vec3::new(1.50, 1.53, 0.93),
                        // Leave space on the left for the hanging lantern.
                        target: position + if r == Resident::Mara {
                            Vec3::new(0.33, 1.34, -0.35)
                        } else {
                            Vec3::new(0.40, 1.34, -0.44)
                        },
                        fov_y: if r == Resident::Mara { 1.01 } else { 0.77 },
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
        let speaker = match self.page {
            Some(Page::Town(scene)) => Some(scene.speaker()),
            Some(page) if !page.notice() => Some(Resident::Iria),
            _ => None,
        };
        let time = sim.time as f32;
        for (i, r) in PEOPLE.into_iter().enumerate() {
            let (position, _, _) = person(r);
            let talking = speaker == Some(r);
            let delta = sim.player.pos - position;
            if delta.length() > 85. {
                continue;
            }
            let facing = if talking {
                Vec3::new(1.85, 0., 1.17)
            } else {
                delta
            };
            actors.push(ActorView {
                id: 5000 + i as u32,
                kind: ActorKind::Resident(r),
                position,
                // Turn a shoulder into the shot while looking back at Silver.
                rotation: Quat::from_rotation_y(slm_core::math::yaw_of(facing)
                    + match (r, talking) {
                        (Resident::Teo, true) => -0.56,
                        (Resident::Ines, true) => 0.23,
                        (Resident::Mara, true) => -0.19,
                        _ => 0.0,
                    }),
                body: BodyState {
                    motion: if talking {
                        Motion::Talk
                    } else {
                        Motion::Ground
                    },
                    time,
                    grounded: true,
                    face: slm_core::view::Expression {
                        smile: match self.page.filter(|_| talking) {
                            Some(Page::History) => 0.26,
                            Some(Page::PaidLight | Page::PaidPatrol) => 0.86,
                            _ => match (r, talking) {
                                (Resident::Alba, true) => 0.94,
                                (Resident::Alba, false) => 0.78,
                                (Resident::Ines, true) => 0.46,
                                (Resident::Ines, false) => 0.24,
                                (Resident::Teo, true) => 0.77,
                                (Resident::Mara, false) => 0.58,
                                (Resident::Mara, true) => 0.84,
                                (_, true) => 0.63,
                                (_, false) => 0.37,
                            },
                        },
                        mouth_open: if talking {
                            let syllable = (time * 13.0).sin() * 0.5 + 0.5;
                            (0.10 + 0.34 * syllable) * (time * 2.9).cos().max(0.0)
                        } else {
                            0.0
                        },
                        ..Default::default()
                    },
                    look_at: Some(position + facing.with_y(0.) + Vec3::Y * 1.5),
                    ..Default::default()
                },
                loadout: Default::default(),
                fx: Default::default(),
            });
        }
        stroll::present(time, sim.player.pos, actors);
        if p.lit {
            props.push((
                u64::MAX - 4,
                PropView {
                    kind: PropKind::Wick,
                    transform: Mat4::from_translation(aurelia::FIRST_LAMP),
                    state: 1.,
                    fx: Default::default(),
                },
            ));
        }
        if p.kite == Stage::Paid {
            props.push((
                u64::MAX - 5,
                PropView {
                    kind: PropKind::Kite,
                    transform: Mat4::from_translation(
                        aurelia::heights::INN + Vec3::new(1.88, 2.25, -2.78),
                    ),
                    state: 1.,
                    fx: Default::default(),
                },
            ));
        }
        hud.conversation = self.page.map(|page| page.view(p, self.selected));
        hud.quests = p.tracks(sim.enemies.quarry_losses(), sim.player.pos);
        let near = self.nearby(sim);
        for site in self.sites() {
            let (pos, label, h) = site.info();
            if let Some((id, kind)) = site.pickup() {
                let xf = Mat4::from_translation(pos + Vec3::Y * (0.68 + 0.08 * (2. * time).sin()))
                    * Mat4::from_rotation_y(time);
                props.push((
                    u64::MAX - id,
                    PropView {
                        kind,
                        transform: xf,
                        state: 0.,
                        fx: Default::default(),
                    },
                ));
            }
            let icon = match site {
                _ if site.pickup().is_some() => ContactIcon::Item,
                Site::Local(Resident::Alba) if p.kite_ready() => ContactIcon::Report,
                Site::Ferry => ContactIcon::Offer,
                Site::Local(Resident::Alba) if p.kite == Stage::Available => ContactIcon::Offer,
                Site::Local(Resident::Iria)
                    if p.bounty_ready() || p.lamp_ready() || p.lamp == Stage::Referred =>
                {
                    ContactIcon::Report
                }
                Site::Local(Resident::Mara) if p.mail == Stage::Available => ContactIcon::Offer,
                Site::Local(Resident::Teo)
                    if p.mail == Stage::Active && p.satchel && p.mill_clear =>
                {
                    ContactIcon::Report
                }
                Site::Local(Resident::Ines) if p.mail == Stage::Paid && !p.registered => {
                    ContactIcon::Report
                }
                Site::Board if p.bounty == Stage::Available || p.lamp == Stage::Available => {
                    ContactIcon::Offer
                }
                Site::Local(Resident::Iria) if p.lamp == Stage::Available => ContactIcon::Offer,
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
