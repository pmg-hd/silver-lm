//! Spell wind-up, resources and short-lived allies share the fixed simulation clock.
//! Only the book is serialized. A checkpoint cannot resurrect a projectile.
use crate::{
    enemies::{Act, Effect, Enemy, Lift, Source, Wound},
    physics::group,
    player::State,
    sim::Sim,
};
use glam::{Mat4, Quat, Vec3};
use slm_core::{
    events::{GameEvent, PropSound, SurfaceKind},
    input::Buttons,
    math::{flat, yaw_of},
    talents::{
        Action, CAP, PRICES, Palette, TRADE,
        Talent::{self, *},
    },
    view::{ActorId, ActorKind, ActorView, BodyState, Fx, Loadout, Motion, PropKind, PropView},
};
use slm_level::{aurelia, canopy};

// First two are unique memory fragments. The other caches restore mana.
const CACHES: [Vec3; 5] = [
    Vec3::new(-32., aurelia::heights::TOP, -835.9),
    canopy::at(31., 14., -87.),
    Vec3::new(33., aurelia::heights::TOP, -818.),
    canopy::at(6.4, 3., -28.),
    canopy::at(-8.5, 7., -84.),
];
const ECHO_ID: ActorId = 91_300;
const MAGIC_ID: u64 = 0xF000_0000_0000_0000;

struct Casting {
    spell: Talent,
    time: f32,
    hp: f32,
    target: Option<ActorId>,
}
struct Spirit {
    feet: Vec3,
    velocity: Vec3,
    yaw: f32,
    left: f32,
    age: f32,
    strike: f32,
    victim: Option<ActorId>,
    combo: u8,
    quiet: bool,
}
struct Bolt {
    target: ActorId,
    pos: Vec3,
    life: f32,
    delay: f32,
    ice: bool,
    key: u64,
}

#[derive(Default)]
pub struct Magic {
    casting: Option<Casting>,
    spirit: Option<Spirit>,
    bolts: Vec<Bolt>,
    fraction: f32,
    notice: Option<(&'static str, f32)>,
    next: u64,
    pub open_shop: bool,
}

impl Sim {
    fn in_town(&self) -> bool {
        self.level.checkpoint.on_road()
            && !self.sanctuary.active
            && self.player.pos.z <= aurelia::BRIDGE
    }
    fn at_rest(&self) -> bool {
        let p = self.player.pos;
        if self.sanctuary.active {
            p.distance(canopy::REST[self.sanctuary.room]) < 3.
        } else {
            p.distance(self.checkpoint_spot().feet) < 4. || p.distance(aurelia::HOST) < 5.
        }
    }
    pub(crate) fn palette(&self) -> Palette {
        let m = &self.magic;
        let safe = self.has_begun()
            && !self.combat.fighting
            && self.player.health > 0.
            && self.player.grounded()
            && self.player.drinking.is_none()
            && !self.journey.open()
            && !self.rescue.active()
            && m.casting.is_none()
            && !self.scenario.is_arena()
            && self.finale.is_none()
            && !self
                .enemies
                .iter()
                .any(|e| e.hostile() && e.pos.distance(self.player.pos) < 24.);
        Palette {
            book: self.journey.progress.talents,
            safe,
            rest: safe && self.at_rest(),
            market: self.in_town(),
            open_shop: m.open_shop,
            vials: self.player.vials,
            channel: m
                .casting
                .as_ref()
                .map(|c| (c.spell, c.time / c.spell.seconds())),
            companion: m.spirit.as_ref().map_or(0., |e| e.left),
            notice: m.notice.map(|n| n.0),
        }
    }
    pub fn talent_action(&mut self, action: Action) -> bool {
        let p = self.palette();
        let b = &mut self.journey.progress.talents;
        match action {
            Action::Learn(t) if p.safe => b.learn(t),
            Action::Slot(i, t) if p.safe => b.assign(i, t),
            Action::Potion(mana)
                if !self.scenario.is_arena()
                    && self.player.drinking.is_none()
                    && self.player.health > 0.
                    && b.mana_key != mana =>
            {
                b.mana_key = mana;
                true
            }
            Action::Reset if p.rest && b.points() < b.earned() => {
                b.reset();
                self.magic.spirit = None;
                self.magic.bolts.clear();
                true
            }
            Action::Rest if p.rest && b.mana < CAP => {
                b.mana = CAP;
                true
            }
            Action::Buy(i) if p.safe && p.market && i < PRICES.len() && b.coins >= PRICES[i] => {
                match i {
                    0 if self.player.vials < u8::MAX => self.player.vials += 1,
                    1 if b.flasks < u8::MAX => b.flasks += 1,
                    2 if !b.bought => b.bought = true,
                    _ => return false,
                }
                b.coins -= PRICES[i];
                true
            }
            _ => false,
        }
    }
    pub(crate) fn prepare_magic(&mut self) {
        let book = self.journey.progress.talents;
        self.player.endurance = book.has(Breath);
        self.player.mana_drink = book.mana_key.then_some(book.flasks > 0 && book.mana < CAP);
        if self.magic.casting.is_some()
            || self.scenario.is_arena()
            || self.journey.open()
            || self.in_town()
            || self.finale.is_some()
        {
            return;
        }
        let Some(i) = [Buttons::SPECIAL_A, Buttons::SPECIAL_B]
            .iter()
            .position(|&k| self.controls.pressed(k))
        else {
            return;
        };
        let Some(spell) = book.slots[i] else {
            return self.magic.notify("tal.empty_hint");
        };
        if spell == Echo && self.magic.spirit.is_some() {
            return self.magic.notify("tal.active");
        }
        if book.mana < spell.cost() {
            return self.magic.notify("tal.low");
        }
        if !self.still() {
            return self.magic.notify("tal.still");
        }
        let target = if spell == Echo {
            None
        } else {
            let Some(id) = target(self, self.player.center(), false) else {
                return self.magic.notify("tal.no_target");
            };
            Some(id)
        };
        self.magic.casting = Some(Casting {
            spell,
            target,
            time: 0.,
            hp: self.player.health,
        });
        self.events.push(GameEvent::Prop {
            pos: self.player.center(),
            sound: PropSound::CoreHum,
        });
    }
    fn still(&self) -> bool {
        matches!(self.player.state, State::Ground)
            && self.player.grounded()
            && self.player.health > 0.
            && self.controls.wish.length() < 0.12
            && flat(self.player.vel).length() < 0.45
            && !self.controls.held(
                Buttons::LIGHT | Buttons::HEAVY | Buttons::AIM | Buttons::GRAPPLE | Buttons::FIRE,
            )
            && self.player.drinking.is_none()
            && !self.rescue.active()
            && !self.journey.open()
            && self.sanctuary.riding.is_none()
    }

    pub(crate) fn step_magic(&mut self, first: usize, dt: f32) {
        if self.scenario.is_arena() {
            return;
        }
        let mut m = std::mem::take(&mut self.magic);
        if let Some((msg, left)) = m.notice {
            m.notice = (left > dt).then_some((msg, left - dt));
        }
        let b = &mut self.journey.progress.talents;
        if std::mem::take(&mut self.player.used_mana_drink) && b.flasks > 0 && b.mana < CAP {
            b.flasks -= 1;
            b.mana = (b.mana + TRADE).min(CAP);
            self.events.push(GameEvent::Checkpoint);
        } else if self.level.checkpoint.on_road()
            && !self.combat.fighting
            && self.combat.acts.contains(crate::combat::PlayerActs::HEAL)
        {
            self.events.push(GameEvent::Checkpoint);
        }
        if self.player.health <= 0. || self.rescue.active() || self.finale.is_some() {
            m.spirit = None;
            m.casting = None;
            m.bolts.clear();
        } else {
            if b.mana < CAP && m.casting.is_none() {
                m.fraction += dt * if self.combat.fighting { 0.65 } else { 1.5 };
                if m.fraction >= 1. {
                    b.mana += 1;
                    m.fraction -= 1.;
                }
            }
            m.tick(self, dt);
        }
        m.rewards(self, first);
        self.magic = m;
    }
}

fn visible(sim: &Sim, from: Vec3, e: &Enemy) -> bool {
    e.hostile()
        && !matches!(e.act, Act::Rising | Act::Thrown { .. } | Act::Seized)
        && !e.in_her_hands()
        && sim.physics.clear(from, e.center(), group::WALKABLE)
}

fn target(sim: &Sim, from: Vec3, melee: bool) -> Option<ActorId> {
    let look = sim.camera.direction().forward;
    sim.enemies
        .iter()
        .filter(|e| {
            let delta = e.center() - from;
            let d = delta.length();
            d < if melee { 12. } else { 27. }
                && (!melee || (delta.y.abs() < 1.4 && e.pos.distance(sim.player.pos) < 12.))
                && (melee
                    || d < 3.
                    || Some(e.id) == sim.combat.lock
                    || delta.normalize_or_zero().dot(look) > 0.48)
                && visible(sim, from, e)
        })
        .min_by(|a, b| {
            let score = |e: &Enemy| {
                let delta = e.center() - from;
                let priority = if sim.combat.lock == Some(e.id) {
                    -24.
                } else {
                    0.
                };
                let aim = if melee {
                    0.
                } else {
                    (1. - delta.normalize_or_zero().dot(look)) * 16.
                };
                priority + delta.length() + aim
            };
            score(a).total_cmp(&score(b))
        })
        .map(|e| e.id)
}
fn hit(sim: &mut Sim, id: ActorId, from: Vec3, damage: f32, ice: bool, punch: bool) {
    let Some(e) = sim.enemies.get_mut(id) else {
        return;
    };
    if !e.hostile() || e.in_her_hands() {
        return;
    }
    let pos = e.center();
    let dir = flat(pos - from).normalize_or(Vec3::NEG_Z);
    let effect = e.take(
        &Wound {
            source: Source::Blade,
            damage,
            stagger: if punch { 0.08 } else { 0.14 },
            dir,
            push: 0.45,
            lift: Lift::None,
            point: pos,
        },
        &mut sim.events,
    );
    if effect == Effect::None {
        return;
    }
    if ice {
        e.chill = if sim.journey.progress.talents.has(Winter) {
            7.
        } else {
            4.
        };
    }
    sim.events.push(if punch {
        GameEvent::MeleeHit {
            pos,
            dir,
            heavy: false,
        }
    } else {
        GameEvent::BulletImpact {
            pos,
            normal: -dir,
            surface: SurfaceKind::Crystal,
        }
    });
}

impl Magic {
    pub(crate) fn notify(&mut self, text: &'static str) {
        self.notice = Some((text, 3.));
    }

    fn rewards(&mut self, sim: &mut Sim, first: usize) {
        let b = &mut sim.journey.progress.talents;
        let mut save = false;
        for ev in &sim.events[first..] {
            if let GameEvent::EnemyDeath { kind, .. } = ev {
                let coins = match kind {
                    ActorKind::Warden if !b.dawn => {
                        b.dawn = true;
                        self.notify("tal.dawn");
                        save = true;
                        50
                    }
                    ActorKind::Guardian
                        if sim.sanctuary.active && sim.sanctuary.room == 5 && !b.monsoon =>
                    {
                        b.monsoon = true;
                        self.notify("tal.monsoon");
                        save = true;
                        35
                    }
                    ActorKind::Warden | ActorKind::Guardian => 12,
                    ActorKind::Drone => 6,
                    ActorKind::Trooper => 4,
                    _ => 0,
                };
                b.coins = b.coins.saturating_add(coins);
            }
        }
        if sim.level.checkpoint.on_road() && sim.player.health > 0. {
            for (i, p) in CACHES.into_iter().enumerate() {
                if b.springs & (1 << i) == 0
                    && sim.player.pos.distance(p) < 1.05
                    && (i < 2 || b.mana < CAP)
                {
                    b.springs |= 1 << i;
                    sim.events.push(GameEvent::PickupRelic { pos: p });
                    if i < 2 {
                        self.notify("tal.found")
                    } else {
                        b.mana = (b.mana + TRADE).min(CAP);
                        self.notify("tal.spring")
                    }
                    save = true;
                }
            }
        }
        if save {
            sim.events.push(GameEvent::Checkpoint);
        }
    }

    fn tick(&mut self, sim: &mut Sim, dt: f32) {
        if let Some(mut cast) = self.casting.take() {
            cast.time += dt;
            if !sim.still() || sim.player.health < cast.hp {
                self.notify("tal.cancel")
            } else if cast.time < cast.spell.seconds() {
                self.casting = Some(cast)
            } else if cast.target.is_some_and(|id| {
                !sim.enemies
                    .get(id)
                    .is_some_and(|e| visible(sim, sim.player.center(), e))
            }) {
                self.notify("tal.no_target");
            } else {
                let b = &mut sim.journey.progress.talents;
                b.mana -= cast.spell.cost();
                let pos = sim.player.center();
                sim.events.push(GameEvent::Prop {
                    pos,
                    sound: PropSound::AltarRelease,
                });
                if let Some(id) = cast.target {
                    let ice = cast.spell == Frost;
                    let count = if ice {
                        1
                    } else if b.has(Barrage) {
                        5
                    } else {
                        3
                    };
                    for j in 0..count {
                        self.next += 1;
                        self.bolts.push(Bolt {
                            target: id,
                            pos,
                            delay: j as f32 * 0.115,
                            life: 1.6,
                            key: MAGIC_ID + 100 + self.next,
                            ice,
                        });
                    }
                } else {
                    self.spirit = Some(Spirit {
                        feet: sim.player.pos,
                        yaw: sim.player.yaw,
                        velocity: Vec3::ZERO,
                        age: 0.,
                        left: if b.has(Bond) { 20. } else { 12. },
                        strike: 0.,
                        victim: None,
                        combo: 0,
                        quiet: false,
                    });
                }
            }
        }
        if let Some(e) = &mut self.spirit {
            e.step(sim, dt);
            if e.left <= 0. {
                self.spirit = None
            }
        }
        self.bolts.retain_mut(|b| b.step(sim, dt));
    }

    pub(crate) fn present(
        &self,
        sim: &Sim,
        actors: &mut Vec<ActorView>,
        props: &mut Vec<(u64, PropView)>,
    ) {
        let time = sim.time as f32;
        let mut crystal = |key, kind, pos: Vec3, size: f32| {
            props.push((
                key,
                PropView {
                    kind,
                    transform: Mat4::from_translation(pos)
                        * Mat4::from_rotation_y(time * 1.8)
                        * Mat4::from_scale(Vec3::splat(size)),
                    state: 0.,
                    fx: Fx {
                        glow: 2.4,
                        flash: [0., 0.12, 0.32],
                        ..Default::default()
                    },
                },
            ))
        };
        if sim.level.checkpoint.on_road() {
            for (i, p) in CACHES.into_iter().enumerate() {
                if sim.journey.progress.talents.springs & (1 << i) == 0
                    && p.distance(sim.player.pos) < 40.
                {
                    let (kind, size) = if i < 2 {
                        (PropKind::Relic, 0.84)
                    } else {
                        (PropKind::Core, 0.14)
                    };
                    crystal(
                        MAGIC_ID + i as u64,
                        kind,
                        p + Vec3::Y * (0.95 + 0.1 * (time * 2.).sin()),
                        size,
                    );
                }
            }
        }
        if let Some(c) = &self.casting {
            let a = &mut actors[0];
            let progress = c.time / c.spell.seconds();
            let palm = a.position + Vec3::Y * (1.28 + progress * 0.25) + sim.player.facing() * 0.57;
            a.body.reach = Some(palm);
            a.body.look_at = Some(palm + sim.player.facing() * 0.4);
            a.fx.flash = [0., 0.09 * progress, 0.24 * progress];
            crystal(
                MAGIC_ID + 10,
                PropKind::Core,
                palm,
                0.035 + 0.098 * progress,
            );
        }
        for b in &self.bolts {
            if b.delay <= 0. {
                crystal(
                    b.key,
                    PropKind::Core,
                    b.pos,
                    if b.ice { 0.15 } else { 0.062 },
                );
            }
        }
        if let Some(e) = &self.spirit
            && !e.quiet
        {
            let moving = e.strike > 0.43;
            let t = if moving {
                (0.96 - e.strike).max(0.)
            } else {
                e.age
            };
            actors.push(ActorView {
                id: ECHO_ID,
                kind: ActorKind::Echo,
                position: e.feet,
                rotation: Quat::from_rotation_y(e.yaw),
                loadout: Loadout {
                    unarmed: true,
                    ..Default::default()
                },
                body: BodyState {
                    motion: if moving {
                        Motion::Melee { step: e.combo }
                    } else {
                        Motion::Ground
                    },
                    grounded: true,
                    time: t,
                    velocity: e.velocity,
                    progress: if moving { (t / 0.53).min(1.) } else { 0. },
                    ..Default::default()
                },
                fx: Fx {
                    ghost: 1.,
                    dissolve: 1. - (e.age.min(e.left) / 0.35).clamp(0., 1.),
                    ..Default::default()
                },
            });
        }
    }
}

impl Bolt {
    fn step(&mut self, sim: &mut Sim, dt: f32) -> bool {
        self.delay -= dt;
        if self.delay > 0. {
            self.pos = sim.player.center();
            return true;
        }
        self.life -= dt;
        let Some(e) = sim.enemies.get(self.target) else {
            return false;
        };
        if !e.hostile() || self.life < 0. {
            return false;
        }
        let delta = e.center() - self.pos;
        let step = delta.clamp_length_max(dt * if self.ice { 17. } else { 30. });
        let next = self.pos + step;
        if !sim.physics.clear(self.pos, next, group::WALKABLE) {
            return false;
        }
        if delta.length() <= step.length() + 0.25 {
            hit(
                sim,
                self.target,
                self.pos,
                if self.ice { 26. } else { 12. },
                self.ice,
                false,
            );
            return false;
        }
        self.pos = next;
        true
    }
}

impl Spirit {
    fn step(&mut self, sim: &mut Sim, dt: f32) {
        self.left -= dt;
        self.age += dt;
        let s = &sim.player;
        let origin = self.feet + Vec3::Y;
        // No autonomous aggro, no damage on a sleeping patrol, no sound
        // from the companion while crouching or crossing a peaceful area.
        self.quiet = matches!(s.state, State::Crouch)
            || sim.controls.crouch()
            || sim.in_town()
            || s.cover > 0.1
            || sim.journey.open()
            || !s.grounded()
            || self.feet.distance(s.pos) > 15.;
        if self.quiet {
            self.strike = 0.;
            self.victim = None;
            self.feet = s.pos;
            self.age = 0.;
            return;
        }
        let goal = target(sim, origin, true);
        let enemy = goal.and_then(|id| sim.enemies.get(id));
        let point = enemy.map_or(
            s.pos - s.facing() * 1.25 + s.facing().cross(Vec3::Y) * 1.15,
            |e| e.pos,
        );
        let offset = flat(point - self.feet);
        let dir = offset.normalize_or_zero();
        let distance = offset.length();
        if distance > 0.03 {
            self.yaw = yaw_of(dir);
        }
        let gap = if enemy.is_some() { 1.12 } else { 0.2 };
        let next = self.feet + dir * (distance - gap).clamp(0., dt * 7.);
        self.velocity = Vec3::ZERO;
        if self.strike < 0.43
            && sim
                .physics
                .clear(origin, next + Vec3::Y + dir * 0.27, group::WALKABLE)
            && let Some(floor) =
                sim.physics
                    .ray(next + Vec3::Y * 0.48, Vec3::NEG_Y, 1.1, group::WALKABLE)
            && floor.normal.y > 0.64
        {
            self.velocity = flat(next - self.feet) / dt;
            self.feet = floor.point;
        }
        if self.strike <= 0. && goal.is_some() && distance < 1.65 {
            self.victim = goal;
            self.strike = 0.96;
            self.combo = (self.combo + 1) % 3;
        }
        self.strike = (self.strike - dt).max(0.);
        if self.strike <= 0.71
            && let Some(id) = self.victim.take()
            && let Some(e) = sim.enemies.get(id)
            && visible(sim, origin, e)
            && e.center().distance(origin) < 2.05
            && e.pos.distance(sim.player.pos) < 12.
        {
            hit(
                sim,
                id,
                origin,
                if self.combo == 2 { 10. } else { 7. },
                false,
                true,
            );
        }
    }
}
