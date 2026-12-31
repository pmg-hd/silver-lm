//! Side trip from the east quay. Progress within a visit survives falls;
//! taking the Seed is a permanent journal fact.
use crate::{
    combat::shots::Bullet,
    enemies::{Encounter, Status},
    sim::Sim,
};
use glam::{Mat4, Quat, Vec3};
use slm_core::{
    events::{GameEvent, PropSound},
    input::Buttons,
    ui_model::{Contact, ContactIcon, HudModel},
    view::{PropKind, PropView},
};
use slm_level::canopy::*;

#[derive(Default)]
pub struct Sanctuary {
    pub active: bool,
    pub room: usize,
    bells: [bool; 3],
    recoil: [f32; 3],
    notes: usize,
    pub riding: Option<f32>,
    won: bool,
    seed: bool,
    volley: f32,
    aim: Option<Vec3>,
}
const RIDE: f32 = 4.2;
enum Interaction {
    Return,
    Collect,
    Slide,
}
impl Interaction {
    fn label(self) -> &'static str {
        match self {
            Self::Return => "rain.home",
            Self::Collect => "rain.seed",
            Self::Slide => "rain.ride",
        }
    }
}
const GROUP: Encounter = Encounter::Canopy;

impl Sanctuary {
    pub fn shot(&mut self, from: Vec3, to: Vec3, events: &mut Vec<GameEvent>) -> bool {
        if !self.active || self.room != 1 || self.bells == [true; 3] {
            return false;
        }
        let line = to - from;
        for (i, center) in BELLS.into_iter().enumerate() {
            let part =
                ((center - from).dot(line) / line.length_squared().max(0.00001)).clamp(0., 1.);
            if center.distance(from + line * part) < 1.02 {
                // The middle bell couples to both sides. Suppress the
                // second pistol during recoil so a burst is one action.
                if self.recoil[i] > 0. {
                    return true;
                }
                self.recoil[i] = 0.44;
                for (j, lit) in self.bells.iter_mut().enumerate() {
                    if i.abs_diff(j) <= 1 {
                        *lit = !*lit;
                    }
                }
                events.push(GameEvent::Prop {
                    pos: center,
                    sound: PropSound::MechanismClick,
                });
                return true;
            }
        }
        false
    }

    fn contact(&self, p: Vec3) -> Option<(Vec3, Interaction)> {
        if p.distance(DOCK) < 3. || p.distance(LAND) < 3. {
            return Some((
                if p.distance(DOCK) < 3. { DOCK } else { LAND },
                Interaction::Return,
            ));
        }
        if self.room == 5 && self.won {
            if !self.seed && p.distance(RELIC) < 2.45 {
                return Some((RELIC, Interaction::Collect));
            }
            if self.seed && p.distance(EXIT) < 2.6 {
                return Some((EXIT, Interaction::Slide));
            }
        }
        None
    }

    pub fn present(&self, sim: &Sim, hud: &mut HudModel, props: &mut Vec<(u64, PropView)>) {
        let runner = if self.riding.is_some() {
            sim.player.pos
        } else if self.room == 6 {
            LAND
        } else {
            EXIT
        };
        props.push((
            u64::MAX - 150,
            PropView {
                kind: PropKind::CableRunner,
                transform: Mat4::from_translation(runner + Vec3::Y * CABLE_HEIGHT),
                state: 1.,
                fx: Default::default(),
            },
        ));
        if self.riding.is_some() {
            return;
        }
        let p = sim.player.pos;
        if let Some((at, label)) = self.contact(p) {
            hud.contacts.push(Contact {
                at: at + Vec3::Y * 1.7,
                label: label.label(),
                icon: ContactIcon::Item,
                nearby: sim.player.grounded(),
            });
        }
        let mut put = |id, kind, pos, scale| {
            props.push((
                u64::MAX - 100 - id,
                PropView {
                    kind,
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::splat(scale),
                        Quat::from_rotation_y(sim.time as f32),
                        pos,
                    ),
                    state: 1.,
                    fx: Default::default(),
                },
            ));
        };
        for (i, at) in BELLS.into_iter().enumerate() {
            if self.bells[i] {
                put(i as u64, PropKind::Relic, at + Vec3::Y * 1.56, 1.72);
            }
        }
        for i in 0..self.notes {
            put(
                10 + i as u64,
                PropKind::Relic,
                ALTARS[SONG[i]] + Vec3::Y * 2.1,
                0.92,
            );
        }
        if self.room == 5 && self.won && !self.seed {
            put(20, PropKind::Relic, RELIC + Vec3::Y * 1.16, 1.8);
        }
        if let Some(aim) = self.aim {
            for (i, offset) in [-1., 0., 1.].into_iter().enumerate() {
                put(
                    25 + i as u64,
                    PropKind::Charge,
                    aim + Vec3::X * offset + Vec3::Y * 0.09,
                    0.9,
                );
            }
        }
    }
}

impl Sim {
    pub(crate) fn visit_sanctuary(&mut self, seed: bool) {
        self.sanctuary = Sanctuary {
            active: true,
            seed,
            bells: [false, true, false],
            ..Default::default()
        };
        self.level.rain_hooks = [false; 3];
        self.combat.clear();
        self.place(DOCK, 0.);
    }

    pub(crate) fn retry_sanctuary(&mut self) {
        self.combat.clear();
        self.sanctuary.riding = None;
        self.sanctuary.aim = None;
        self.sanctuary.volley = 0.;
        let room = self.sanctuary.room;
        if !self.sanctuary.won && room != 0 {
            self.enemies.rain_guard(room, &mut self.physics);
        }
        if room == 5 {
            self.enemies.wake(GROUP, &mut self.events);
        }
        self.player.health = 1.;
        self.place(
            REST[room],
            if room == 4 { std::f32::consts::PI } else { 0. },
        );
    }

    pub(crate) fn sanctuary_input(&mut self) {
        let p = self.player.pos;
        if !self.player.grounded()
            || self.player.health <= 0.
            || !self.controls.pressed(Buttons::INTERACT)
        {
            return;
        }
        if let Some((_, key)) = self.sanctuary.contact(p) {
            match key {
                Interaction::Return => {
                    self.sanctuary = Sanctuary::default();
                    self.level.rain_hooks = [false; 3];
                    self.enemies.remove(GROUP, &mut self.physics);
                    self.combat.clear();
                    self.place(FERRY + Vec3::X * 1.5, 0.);
                }
                Interaction::Collect => {
                    self.sanctuary.seed = true;
                    self.journey.progress.rain_seed = true;
                    self.events.push(GameEvent::PickupRelic { pos: RELIC });
                    self.events.push(GameEvent::Checkpoint);
                }
                Interaction::Slide => {
                    self.player.stow_weapons();
                    self.player.place(EXIT, std::f32::consts::PI);
                    self.camera
                        .snap(&self.physics, EXIT, Some(std::f32::consts::PI));
                    self.sanctuary.riding = Some(0.);
                }
            }
            self.controls.consume_menu();
        } else if self.sanctuary.room == 3
            && self.sanctuary.won
            && self.sanctuary.notes < 3
            && let Some(index) = ALTARS.iter().position(|q| q.distance(p) < 2.35)
        {
            let n = &mut self.sanctuary.notes;
            let good = SONG[*n] == index;
            *n = if good {
                *n + 1
            } else {
                usize::from(index == SONG[0])
            };
            self.events.push(GameEvent::Prop {
                pos: ALTARS[index],
                sound: if good {
                    PropSound::MechanismClick
                } else {
                    PropSound::GateThud
                },
            });
            self.controls.consume_menu();
        }
    }

    pub(crate) fn cable_step(&mut self, dt: f32) {
        let elapsed = self.sanctuary.riding.unwrap() + dt;
        let t = (elapsed / RIDE).min(1.);
        let next = ride(t * t * (2. - t));
        self.player.vel = (next - self.player.pos) / dt;
        self.player.pos = next;
        self.player.time = elapsed;
        self.sanctuary.riding = Some(elapsed);
        if t >= 1. {
            self.sanctuary.riding = None;
            self.sanctuary.room = 6;
            self.level.rain_hooks = [false; 3];
            self.player.place(LAND, std::f32::consts::PI);
            self.events.push(GameEvent::Prop {
                pos: LAND,
                sound: PropSound::GateThud,
            });
        }
    }

    pub(crate) fn sanctuary_step(&mut self, dt: f32) {
        let p = self.player.pos;
        let s = &mut self.sanctuary;
        for cooldown in &mut s.recoil {
            *cooldown = (*cooldown - dt).max(0.);
        }
        if self.player.grounded() && self.player.health > 0. && s.room < 5 {
            let next = s.room + 1;
            let (center, r) = PADS[[0, 3, 4, 5, 6, 8][next]];
            let can_cross = match next {
                2 => self.level.rain_hooks[0],
                3 => self.level.rain_hooks[1],
                4 => self.level.rain_hooks[2],
                _ => true,
            };
            if can_cross && (p.y - center.y).abs() < 0.32 && p.distance(center) < r + 0.15 {
                s.room = next;
                s.won = next == 4;
                self.enemies.rain_guard(next, &mut self.physics);
                if next == 5 {
                    self.enemies.wake(GROUP, &mut self.events);
                }
            }
        }
        if s.room == 0 || s.room == 6 {
            return;
        }
        if self.enemies.status(GROUP) == Status::Defeated && !s.won {
            s.won = true;
            s.aim = None;
            self.events.push(GameEvent::Prop {
                pos: p,
                sound: PropSound::BarrierDown,
            });
        }
        let hooks = [
            s.room >= 2 || (s.room == 1 && s.won && s.bells == [true; 3]),
            s.room >= 3 || (s.room == 2 && s.won),
            s.room >= 4 || (s.room == 3 && s.won && s.notes == 3),
        ];
        if self.level.rain_hooks != hooks {
            self.events.push(GameEvent::Prop {
                pos: p,
                sound: PropSound::GateGrind,
            });
            self.level.rain_hooks = hooks;
        }
        // The crown focuses sunlight where Silver *was*. After the warning
        // the three darts cannot track her. A side roll clears the pattern.
        if s.room == 5
            && !s.won
            && let Some(boss) = self.enemies.of(GROUP).find(|e| e.alive())
        {
            s.volley += dt;
            let interval = if boss.health > boss.max_health() * 0.5 {
                5.4
            } else {
                3.3
            };
            if s.volley >= interval - 1.25 && s.aim.is_none() {
                s.volley = 0.;
                s.aim = Some(p.with_y(CROWN.y));
                self.events.push(GameEvent::EnemyTelegraph {
                    pos: p,
                    unblockable: true,
                });
            }
            if s.volley >= 1.25
                && let Some(target) = s.aim.take()
            {
                s.volley = 0.;
                let source = CROWN + Vec3::Y * 12.;
                for x in [-1., 0., 1.] {
                    let dir = (target + Vec3::X * x - source).normalize();
                    self.combat
                        .bullets
                        .push(Bullet::from_enemy(boss.id, source, dir, 0.13));
                }
                self.events.push(GameEvent::Quake {
                    strength: 0.16,
                    seconds: 0.26,
                });
            }
        }
    }
}
