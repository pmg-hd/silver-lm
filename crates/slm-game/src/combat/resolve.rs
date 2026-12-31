//! Contact: blades, beams and bullets meeting bodies.

use glam::Vec3;
use slm_core::events::{GameEvent, SurfaceKind};
use slm_core::math::flat;
use slm_core::talents::Talent;
use slm_core::view::{ActorId, ActorKind, CombatStyle, Quarter};

use super::shots::{Bullet, End};
use super::tuning as t;
use super::{PlayerActs, Strike, StrikeKind, bodies};
use crate::enemies::{Blow, Effect, Enemy, Lift, Source, Wound};
use crate::grapple::HookAction;
use crate::level::{Crate, Place};
use crate::player::{Answer, Grip, Incoming, State};
use crate::sim::Sim;

/// Extra reach around a dodging Silver in which a bullet counts as a near miss.
const NEAR_MISS: f32 = 0.55;
/// Damage to crates.
const CRATE_CUT: f32 = 0.5;
const CRATE_SHOT: f32 = 0.2;

pub(super) fn surface(kind: ActorKind) -> SurfaceKind {
    match kind {
        ActorKind::Guardian | ActorKind::Warden => SurfaceKind::Stone,
        _ => SurfaceKind::Metal,
    }
}

// --- Silver against enemies ---------------------------------------------------------------------

fn impact(sim: &mut Sim, pos: Vec3, dir: Vec3, surface: SurfaceKind, heavy: bool) {
    let hit = if !sim.player.using_sword() {
        GameEvent::MeleeHit { pos, dir, heavy }
    } else {
        GameEvent::SwordHit {
            pos,
            dir,
            surface,
            heavy,
        }
    };
    sim.events.push(hit);
}

/// The cut of this step, if the blade is dangerous right now.
pub fn strike(sim: &mut Sim) {
    let Some(strike) = sim.player.strike.take() else {
        return;
    };
    if sim.combat.struck.0 != strike.serial {
        sim.combat.struck = (strike.serial, Vec::new());
    }
    let already = &sim.combat.struck.1;
    let touched: Vec<ActorId> = sim
        .enemies
        .iter()
        .filter(|e| !already.contains(&e.id) && touches(&strike, e))
        .map(|e| e.id)
        .collect();
    for id in touched {
        sim.combat.struck.1.push(id);
        cut(sim, &strike, id);
    }
    if !matches!(
        strike.kind,
        StrikeKind::Takedown(_) | StrikeKind::Counter(_)
    ) {
        cut_crates(sim, &strike);
    }
}

/// Crates in the way of the blade. One swing cuts each of them once.
fn cut_crates(sim: &mut Sim, strike: &Strike) {
    let already = &sim.combat.struck_crates;
    let mut struck = Vec::new();
    for (entity, place, crate_) in sim.world.query_mut::<(hecs::Entity, &Place, &Crate)>() {
        let local = crate_.turn.inverse() * (strike.feet + Vec3::Y * 0.9 - place.position);
        let inside = local.clamp(-crate_.half, crate_.half);
        let point = place.position + crate_.turn * inside;
        let to = flat(point - strike.feet);
        let gap = to.length();
        let ahead = gap < 0.35 || to.angle_between(strike.dir) < strike.cut.half_arc;
        let level = (point.y - strike.feet.y - 0.9).abs() < 1.2;
        if gap < strike.cut.reach && ahead && level && already.get(&entity) != Some(&strike.serial)
        {
            struck.push((entity, point));
        }
    }
    let heavy = strike.cut.hitstop >= 0.08;
    for (entity, point) in struck {
        sim.combat.struck_crates.insert(entity, strike.serial);
        impact(sim, point, strike.dir, SurfaceKind::Metal, heavy);
        sim.combat.tempo.hit(strike.cut.hitstop * 0.6);
        sim.camera.shake(if heavy { 0.24 } else { 0.12 });
        dent(sim, entity, if heavy { 1.0 } else { CRATE_CUT }, strike.dir);
    }
}

/// Damages a crate and takes it apart when it has had enough.
pub(super) fn dent(sim: &mut Sim, entity: hecs::Entity, damage: f32, dir: Vec3) {
    let Ok((place, crate_)) = sim.world.query_one_mut::<(&Place, &mut Crate)>(entity) else {
        return;
    };
    crate_.life -= damage;
    if crate_.life > 1e-3 {
        return;
    }
    let (center, crate_) = (place.position, *crate_);
    sim.world
        .despawn(entity)
        .expect("the entity was just found");
    sim.physics.remove(crate_.collider);
    sim.debris
        .shatter(&mut sim.physics, center, crate_.turn, crate_.half.x, dir);
    sim.events.push(GameEvent::CrateBreak { pos: center });
}

fn touches(strike: &Strike, enemy: &Enemy) -> bool {
    if let StrikeKind::Takedown(id) | StrikeKind::Counter(id) = strike.kind {
        return enemy.id == id;
    }
    let body = enemy.hull();
    let to = flat(enemy.pos - strike.feet);
    let gap = to.length() - body.radius;
    let below = strike.feet.y - (body.feet.y + body.height);
    let above = body.feet.y - (strike.feet.y + 2.3);
    let ahead = gap < 0.35 || to.angle_between(strike.dir) < strike.cut.half_arc;
    gap < strike.cut.reach && ahead && below < 0.35 && above < 0.35
}

fn cut(sim: &mut Sim, strike: &Strike, id: ActorId) {
    let Some(enemy) = sim.enemies.get_mut(id) else {
        return;
    };
    if matches!(strike.kind, StrikeKind::Takedown(_))
        && matches!(sim.player.state,State::Takedown(t) if t.knockout)
        && enemy.alive()
    {
        enemy.knock_out();
        sim.combat.acts |= PlayerActs::HIT | PlayerActs::TAKEDOWN;
        sim.events.push(GameEvent::Takedown {
            pos: enemy.center(),
        });
        sim.camera.shake(0.13);
        return;
    }
    let (source, lift) = match strike.kind {
        StrikeKind::Launcher => (Source::Launcher, Lift::Up(t::LAUNCH_SPEED)),
        StrikeKind::Air(2) => (Source::Blade, Lift::Slam),
        StrikeKind::Air(_) | StrikeKind::Light(_) | StrikeKind::Leap => {
            (Source::Blade, Lift::Hold(t::JUGGLE_CUT_LIFT))
        }
        StrikeKind::Plunge => (Source::Plunge, Lift::Up(t::LAUNCH_SPEED * 0.5)),
        StrikeKind::Takedown(_) => (Source::Takedown, Lift::None),
        StrikeKind::Counter(_) => (Source::Counter, Lift::None),
    };
    let away = flat(enemy.pos - strike.feet).normalize_or(strike.dir);
    let chest = enemy.center();
    let point = chest - away * enemy.stance().radius * 0.8;
    let unaware = enemy.unaware();
    // She drives through one opponent. The sides of the spinning kick
    // can catch others but carry only part of its force.
    let graze = enemy.is_brawler()
        && matches!(strike.kind, StrikeKind::Light(2))
        && matches!(sim.player.state, State::Attack(a) if a.unarmed && a.target != Some(id));
    let armored = matches!(enemy.kind, ActorKind::Guardian | ActorKind::Warden);
    let fist = matches!(sim.player.state, State::Attack(a) if a.unarmed);
    let force = if graze || armored && fist { 0.5 } else { 1.0 };
    let sweep = matches!(sim.player.state, State::Attack(a) if a.launches(id))
        && enemy.is_brawler()
        && !enemy.is_floored()
        && !enemy.is_juggled()
        && !enemy.in_her_hands();
    let edge = !fist && sim.player.style == CombatStyle::Sword
        && sim.journey.progress.talents.has(Talent::Edge);
    let wound = Wound {
        source,
        damage: strike.cut.damage * strike.bonus * force * if edge { 1.15 } else { 1.0 },
        stagger: strike.cut.stagger * strike.bonus * force,
        dir: away,
        push: strike.cut.push * force,
        lift,
        point,
    };
    let kind = enemy.kind;
    let effect = enemy.take(&wound, &mut sim.events);
    let flying = enemy.is_juggled();
    if effect == Effect::None {
        return;
    }
    if effect == Effect::ShieldHit
        && enemy.kind == ActorKind::Guardian
        && matches!(sim.player.state, State::Attack(a) if a.charge >= t::SWORD_CHARGE)
    {
        enemy.tear_shield(&mut sim.events);
    }
    let metal = matches!(effect, Effect::ShieldHit | Effect::Guarded);
    // A committed blow that survived the cut must still land.
    let sweep = sweep && enemy.blow_in().is_none();
    if sweep {
        launch(sim, strike, id, away);
    }
    let heavy = (sweep || strike.cut.hitstop >= 0.08) && effect != Effect::Guarded;
    let material = if metal {
        SurfaceKind::Metal
    } else {
        surface(kind)
    };
    impact(sim, point, strike.dir, material, heavy);
    let last_blow = matches!(effect, Effect::Killed | Effect::Broken);
    let weight = match effect {
        _ if last_blow => 1.5,
        Effect::Guarded => 0.6,
        _ => 1.0,
    };
    sim.combat.tempo.hit(strike.cut.hitstop * weight);
    sim.camera
        .shake(if heavy || last_blow { 0.34 } else { 0.16 });
    let mut acts = PlayerActs::HIT;
    if effect == Effect::Killed {
        acts |= PlayerActs::KILL;
    }
    match strike.kind {
        StrikeKind::Launcher if flying => {
            acts |= PlayerActs::LAUNCH_OK;
            sim.player.launched();
        }
        StrikeKind::Air(_) => acts |= PlayerActs::AIR_COMBO,
        StrikeKind::Takedown(_) => {
            acts |= PlayerActs::TAKEDOWN;
            if unaware {
                acts |= PlayerActs::STEALTH_KILL;
            }
            sim.events.push(GameEvent::Takedown { pos: point });
            finish_takedown(sim, id, effect);
        }
        _ => {}
    }
    sim.combat.acts |= acts;
}

/// A kick, return or finishing cut knocks him backwards. A soldier in the
/// path can draw the flight a little to the side. Actual hits still require
/// contact during the flight, including if this first blow was lethal.
fn launch(sim: &mut Sim, strike: &Strike, id: ActorId, away: Vec3) {
    let Some(from) = sim.enemies.get(id).map(|e| e.pos) else {
        return;
    };
    let (speed, rise) = match strike.kind {
        StrikeKind::Light(2) => (9.0, 3.5),
        StrikeKind::Light(3) => (12.0, 4.3),
        _ => (10.5, 3.9),
    };
    let range = 2.0 * speed * rise / t::THROWN_GRAVITY;
    let dir = sim
        .enemies
        .iter()
        .filter(|e| e.id != id && e.hostile() && !e.in_her_hands() && !e.is_floored())
        .filter(|e| e.kind != ActorKind::Drone && (e.pos.y - from.y).abs() < 0.8)
        .filter_map(|e| {
            let to = flat(e.pos - from);
            let gap = to.length();
            let target = (to + flat(e.vel) * (gap / speed)).normalize_or_zero();
            let alignment = target.dot(away);
            (gap < range && alignment > 0.90).then_some((alignment - gap * 0.03, target))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(away, |(_, dir)| dir);
    if let Some(enemy) = sim.enemies.get_mut(id) {
        let velocity = dir * speed + Vec3::Y * rise;
        enemy.bowl_over(velocity, strike.serial, 0);
        sim.events.push(GameEvent::Throw {
            pos: from + Vec3::Y,
            velocity,
        });
    }
}

/// Whoever survives a takedown is thrown to the floor.
fn finish_takedown(sim: &mut Sim, id: ActorId, effect: Effect) {
    if effect != Effect::Killed
        && let Some(enemy) = sim.enemies.get_mut(id)
    {
        enemy.release();
    }
}

/// What the energy beam and a takedown in progress do to enemies.
pub fn beam(sim: &mut Sim) {
    if let Some(grip) = sim.player.grabbed.take() {
        let (Grip::Seize { id, .. } | Grip::Hold { id, .. } | Grip::Hurl { id, .. }) = grip;
        if let Some(enemy) = sim.enemies.get_mut(id).filter(|e| e.alive()) {
            match grip {
                Grip::Seize { facing, .. } => enemy.seize(facing),
                Grip::Hold {
                    duet,
                    anchor,
                    yaw,
                    clock,
                    ..
                } => enemy.hold(duet, anchor, yaw, clock),
                Grip::Hurl {
                    velocity, serial, ..
                } => bodies::release(sim, id, velocity, serial),
            }
        }
    }
    for result in std::mem::take(&mut sim.player.grapple.results) {
        let feet = sim.player.pos;
        let toward = sim.player.facing();
        let Some(enemy) = sim.enemies.get_mut(result.foe) else {
            continue;
        };
        if result.action == HookAction::ZipTo {
            sim.combat.acts |= PlayerActs::GRAPPLE_FOE;
            continue;
        }
        if enemy.shield && enemy.kind == ActorKind::Warden {
            if enemy.pull_shield(&mut sim.events).is_none() {
                sim.combat.acts |= PlayerActs::GRAPPLE_FOE;
                sim.combat.tempo.hit(0.06);
                sim.camera.shake(0.3);
                continue;
            }
            sim.combat.acts |= PlayerActs::SHIELD_TEAR;
        } else {
            let away = flat(enemy.pos - feet).normalize_or(toward);
            let lift = if enemy.kind == ActorKind::Drone {
                1.25
            } else {
                0.0
            };
            let to = feet + away * t::HAULED_TO + Vec3::Y * lift;
            enemy.haul(to, &mut sim.events);
            sim.combat.acts |= PlayerActs::GRAPPLE_FOE;
        }
    }
}

// --- Enemies against Silver ---------------------------------------------------------------------

pub fn blow(sim: &mut Sim, blow: &Blow) {
    let assist = sim.gameplay.timing_assist;
    let reaches = |feet: Vec3| {
        let to = flat(feet - blow.from);
        let level = feet.y - blow.from.y;
        let ahead = to.length() < 1.0 || to.angle_between(blow.dir) < blow.swing.half_arc;
        to.length() < blow.swing.reach && ahead && (-1.5..blow.height * 0.75).contains(&level)
    };
    // A dodge in time counts from where it began: getting out of reach is the point of it.
    let escaped = sim.player.dodge_origin(assist).is_some_and(reaches);
    if !reaches(sim.player.pos) && !escaped {
        return;
    }
    let hit = Incoming {
        damage: blow.swing.damage,
        dir: flat(sim.player.pos - blow.from).normalize_or(blow.dir),
        unblockable: blow.swing.unblockable,
        knocks: blow.swing.knocks,
        striker: Some(blow.owner),
    };
    let answer = meet(sim, &hit, blow.from + Vec3::Y * 1.2);
    let Some(enemy) = sim.enemies.get_mut(blow.owner) else {
        return;
    };
    match answer {
        Answer::Deflected => {
            enemy.parried(&mut sim.events);
        }
        Answer::Countered { quarter } => enemy.countered(quarter, &mut sim.events),
        Answer::Blocked => enemy.blocked(&mut sim.events),
        _ => {}
    }
}

/// Silver's answer to an attack and everything that follows from it on her side.
fn meet(sim: &mut Sim, hit: &Incoming, from: Vec3) -> Answer {
    let guarding = matches!(sim.player.state, State::Guard { .. });
    let quarter = Quarter::of(sim.player.yaw, -hit.dir);
    let mut answer = sim
        .player
        .receive(hit, sim.gameplay.timing_assist, sim.debug.immortal);
    // Only the original guard can pay for a counter. Incidental deflections
    // during grace or a duet never buy another attack.
    if guarding
        && answer == Answer::Deflected
        && sim.player.style == CombatStyle::Unarmed
        && sim.player.grounded()
        && sim.player.depth <= 0.5
        && quarter != Quarter::Back
        && let Some(id) = hit.striker
        && sim
            .enemies
            .get(id)
            .is_some_and(|e| e.is_brawler() && e.alive())
    {
        sim.player.answer_brawler(id);
        answer = Answer::Countered { quarter };
    }
    let chest = sim.player.center() + Vec3::Y * 0.3 - hit.dir * 0.45;
    match answer {
        Answer::Ignored => {}
        Answer::Evaded { perfect } => {
            sim.combat.acts |= PlayerActs::DODGE_OK;
            if perfect {
                sim.combat.acts |= PlayerActs::DODGE_PERFECT;
                sim.combat.tempo.start_focus();
                sim.events.push(GameEvent::Dodge {
                    pos: sim.player.center(),
                    perfect: true,
                });
            }
        }
        Answer::Deflected | Answer::Blocked => {
            let perfect = answer == Answer::Deflected;
            sim.combat.acts |= PlayerActs::PARRY_OK;
            if perfect {
                sim.combat.acts |= PlayerActs::PARRY_PERFECT;
            }
            sim.events.push(GameEvent::Parry {
                pos: chest,
                dir: -hit.dir,
                perfect,
                turned: false,
            });
            sim.combat.tempo.hit(if perfect { 0.12 } else { 0.05 });
            sim.camera.shake(if perfect { 0.3 } else { 0.22 });
        }
        Answer::Countered { quarter } => {
            // The director and the barks take it for the perfect parry it is.
            sim.combat.acts |=
                PlayerActs::PARRY_OK | PlayerActs::PARRY_PERFECT | PlayerActs::COUNTER;
            let turned = quarter == Quarter::Back;
            sim.events.push(GameEvent::Parry {
                // Where his weapon slides off her blade, over her shoulder.
                pos: if turned {
                    chest - hit.dir * 0.45 + Vec3::Y * 0.35
                } else {
                    chest
                },
                dir: -hit.dir,
                perfect: true,
                turned,
            });
            sim.combat.tempo.hit(t::COUNTER_HITSTOP);
            sim.camera.shake(0.24);
        }
        Answer::Hurt { amount } => {
            sim.combat.acts |= PlayerActs::HURT;
            if guarding {
                sim.combat.acts |= PlayerActs::GUARD_FAILED;
            }
            sim.events
                .push(GameEvent::PlayerHurt { pos: chest, amount });
            sim.combat.tempo.hit(0.07);
            sim.camera.shake(if hit.knocks { 0.6 } else { 0.4 });
            sim.combat.pains.push((from, 1.0));
        }
    }
    answer
}

pub fn bullets(sim: &mut Sim, dt: f32) {
    let mut bullets = std::mem::take(&mut sim.combat.bullets);
    bullets.retain_mut(|bullet| {
        let (next, end) = bullet.sweep(&sim.physics, dt);
        let flies_on = if bullet.hostile {
            fly_at_silver(sim, bullet, next)
        } else {
            fly_at_enemies(sim, bullet, next)
        };
        if flies_on
            && !bullet.hostile
            && !bullet.reflected
            && sim.sanctuary.shot(bullet.position, next, &mut sim.events)
        {
            return false;
        }
        if flies_on && let End::Wall(impact, collider) = end {
            sim.events.push(impact);
            let struck = sim
                .world
                .query_mut::<(hecs::Entity, &Crate)>()
                .into_iter()
                .find(|(_, c)| c.collider == collider)
                .map(|(entity, _)| entity);
            if let Some(entity) = struck {
                dent(sim, entity, CRATE_SHOT, flat(bullet.direction()));
            }
        }
        bullet.range -= next.distance(bullet.position);
        bullet.position = next;
        flies_on && matches!(end, End::Open)
    });
    sim.combat.bullets = bullets;
}

/// False when the bullet ends in her or on her blade.
fn fly_at_silver(sim: &mut Sim, bullet: &Bullet, next: Vec3) -> bool {
    let assist = sim.gameplay.timing_assist;
    let body = sim.player.hull();
    let dodging = sim.player.dodge_origin(assist).is_some();
    let margin = if dodging { NEAR_MISS } else { 0.0 };
    if body.crossed(bullet.position, next, margin).is_none() {
        return true;
    }
    let blade = |sim: &Sim| sim.player.center() + Vec3::Y * 0.35 + sim.player.facing() * 0.6;
    // Only the timed press sends a round back. A held sword sheds the rest
    // of a burst without restarting Deflect, hit stop or the riposte window.
    let passive = match sim.player.state {
        State::Guard { fresh, .. } => !fresh || sim.player.time > t::PARRY_WINDOW * assist,
        State::Deflect => true,
        _ => false,
    };
    if passive
        && sim.player.style == CombatStyle::Sword
        && sim.player.arms.sword
        && sim.player.holding_guard(&sim.controls)
        && sim.player.facing().dot(bullet.direction()) < 0.0
    {
        if let State::Guard { met, .. } = &mut sim.player.state {
            *met = true;
        }
        sim.events.push(GameEvent::BulletImpact {
            pos: blade(sim),
            normal: -bullet.direction(),
            surface: SurfaceKind::Metal,
        });
        return false;
    }
    let hit = Incoming {
        damage: bullet.damage,
        dir: flat(bullet.direction()).normalize_or(Vec3::Z),
        unblockable: false,
        knocks: false,
        striker: None,
    };
    let from = sim
        .enemies
        .get(bullet.owner)
        .map_or(bullet.position - bullet.direction() * 8.0, Enemy::center);
    match meet(sim, &hit, from) {
        Answer::Ignored | Answer::Evaded { .. } => true,
        Answer::Deflected => {
            let mut back = *bullet;
            back.reflect(blade(sim), from);
            sim.player.shots.push(back);
            false
        }
        // Only a melee blow can be countered.
        Answer::Countered { .. } | Answer::Blocked | Answer::Hurt { .. } => false,
    }
}

fn fly_at_enemies(sim: &mut Sim, bullet: &Bullet, next: Vec3) -> bool {
    let hit = sim
        .enemies
        .iter()
        .filter(|e| e.alive() && !e.in_her_hands() && !bullet.spares(e.id, e.unaware()))
        .filter_map(|e| {
            let k = e
                .hull()
                .crossed(bullet.position, next, t::SHOT_FORGIVENESS)?;
            Some((k, e.id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((k, id)) = hit else {
        return true;
    };
    let point = bullet.position.lerp(next, k);
    let Some(enemy) = sim.enemies.get_mut(id) else {
        return true;
    };
    let kind = enemy.kind;
    let (source, stagger) = if bullet.reflected {
        (Source::Reflected, t::REFLECTED_STAGGER)
    } else {
        (Source::Bullet, t::SHOT_STAGGER)
    };
    // The nearest point of the line of fire to the weak spot, not where the hull begins.
    let weak = enemy.weak_point().map(|w| {
        let dir = bullet.direction();
        bullet.position + dir * (w - bullet.position).dot(dir)
    });
    let focus = !bullet.reflected && sim.journey.progress.talents.has(Talent::Focus);
    let wound = Wound {
        source,
        damage: bullet.damage * if focus { 1.2 } else { 1.0 },
        stagger,
        dir: flat(bullet.direction()).normalize_or(Vec3::NEG_Z),
        push: if bullet.reflected { 3.0 } else { 0.35 },
        lift: Lift::Hold(t::JUGGLE_BULLET_LIFT),
        point: weak.unwrap_or(point),
    };
    let effect = enemy.take(&wound, &mut sim.events);
    sim.events.push(GameEvent::BulletImpact {
        pos: point,
        normal: -bullet.direction(),
        surface: if effect == Effect::ShieldHit {
            SurfaceKind::Metal
        } else {
            surface(kind)
        },
    });
    if effect == Effect::None {
        return false;
    }
    sim.combat.acts |= PlayerActs::SHOOT_HIT | PlayerActs::HIT;
    if effect == Effect::Killed {
        sim.combat.acts |= PlayerActs::KILL;
        sim.combat.tempo.hit(0.05);
    }
    if bullet.reflected {
        sim.combat.tempo.hit(0.05);
    }
    false
}
