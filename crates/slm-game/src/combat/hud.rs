//! What the interface needs to know about the fight.

use glam::Vec3;
use slm_core::math::{flat, yaw_forward};
use slm_core::ui_model::{BossBar, EnemyBar, HudModel, Reticle, Warning};
use slm_core::view::ActorKind;

use crate::enemies::{Act, Enemy};
use crate::player::{Cancel, ViewDir};
use crate::sim::Sim;

/// Bars are shown this far away.
const BAR_RANGE: f32 = 32.0;

pub fn fill(sim: &Sim, hud: &mut HudModel) {
    let player = &sim.player;
    let boss = |e: &Enemy| {
        e.kind == ActorKind::Warden
            || (e.kind == ActorKind::Guardian && e.encounter == crate::enemies::Encounter::Canopy)
    };
    if player.style == slm_core::view::CombatStyle::Unarmed
        && player.arms.fists
        && player.grounded()
        && player.cancels().contains(Cancel::ATTACK)
        && let Some(foe) = super::aim::foes(&sim.enemies, None).into_iter().find(|f| {
            f.can_knock_out(player.pos)
                && (f.gap(player.pos) < 0.8 || f.toward(player.pos).dot(player.facing()) > 0.37)
                && sim
                    .physics
                    .clear(player.center(), f.center, crate::physics::group::OPAQUE)
        })
    {
        hud.contacts.push(slm_core::ui_model::Contact {
            at: foe.center + Vec3::Y * 1.14,
            label: "action.knockout",
            icon: slm_core::ui_model::ContactIcon::Idle,
            nearby: true,
        });
    }
    hud.in_combat = sim.combat.fighting;
    let view = ViewDir {
        eye: sim.camera.eye(),
        ..sim.camera.direction()
    };
    for enemy in sim.enemies.iter() {
        let mut attack = None;
        if let Some(hit) = incoming(sim, enemy) {
            if sim.enemies.unseen(enemy.id) || !in_sight(&view, hit.pos) {
                hud.warnings.push(hit);
            } else if sim.combat.group.is_some() {
                attack = Some(hit);
            }
        }
        if (!boss(enemy) || matches!(enemy.act, Act::Rising) || enemy.alert_flash > 0.0)
            && enemy.pos.distance(player.pos) < BAR_RANGE
            && let Some(bar) = bar(sim, enemy, attack)
        {
            hud.enemies.push(bar);
        }
    }
    hud.boss = sim
        .enemies
        .iter()
        .find(|e| boss(e) && e.hostile() && !matches!(e.act, Act::Rising))
        .map(|e| BossBar {
            name_key: if e.kind == ActorKind::Guardian {
                "enemy.monsoon"
            } else {
                "enemy.warden"
            },
            health: e.health / e.max_health(),
            stagger: e.stagger,
        });
    hud.reticle = player.guns.aiming.then(|| Reticle {
        target: player.guns.point,
        on_enemy: player.guns.target.is_some(),
        spread: player.guns.spread,
    });
    hud.lock_on = sim
        .combat
        .lock
        .and_then(|id| sim.enemies.get(id))
        .map(Enemy::center);
    hud.threats.extend(sim.combat.pains.iter().copied());
    hud.flow = player.flow.links();
}

/// The tutorial and both HUD markers share the blade glint. A tap on the
/// first visible frame must already work, including during a combo.
pub(crate) fn incoming(sim: &Sim, e: &Enemy) -> Option<Warning> {
    let Act::Swing(swing) = e.act else {
        return None;
    };
    let left = e.contact_in().filter(|left| *left <= swing.warning)?;
    let player = &sim.player;
    let can_answer = if swing.unblockable {
        player.grounded() && player.cancels().contains(Cancel::DODGE)
    } else {
        player.can_parry()
    };
    let gap = flat(e.pos - player.pos).length();
    let level = player.pos.y - e.pos.y;
    (can_answer && gap < e.blow_range()? && (-1.5..e.stance().height * 0.75).contains(&level))
        .then_some(Warning {
            pos: e.center(),
            left,
            unblockable: swing.unblockable,
        })
}

/// Well inside a 16:9 picture. Half a body at the edge does not count as seen.
fn in_sight(view: &ViewDir, point: Vec3) -> bool {
    const HALF_WIDTH: f32 = 0.78;
    let right = yaw_forward(view.yaw - std::f32::consts::FRAC_PI_2);
    let to = point - view.eye;
    let deep = to.dot(view.forward);
    let up = right.cross(view.forward);
    deep > 0.6 && to.dot(right).abs() < deep * HALF_WIDTH && to.dot(up).abs() < deep * 0.45
}

fn bar(sim: &Sim, enemy: &Enemy, attack: Option<Warning>) -> Option<EnemyBar> {
    let targeted = sim.combat.lock == Some(enemy.id)
        || sim.player.guns.target.is_some_and(|(id, _)| id == enemy.id);
    let awareness = match enemy.act {
        Act::Rising => Some((enemy.time / crate::enemies::body::RISE_TIME).min(1.0)),
        _ => (!enemy.alert).then_some(enemy.awareness),
    };
    let asleep = matches!(enemy.act, Act::Dormant);
    // A calm patrol has nothing over the head until it starts to wonder.
    if !enemy.alive() || asleep || (awareness == Some(0.0) && !targeted) {
        return None;
    }
    let top = if enemy.kind == ActorKind::Drone {
        0.55
    } else {
        enemy.stance().height + 0.25
    };
    Some(EnemyBar {
        id: enemy.id,
        position: enemy.pos + Vec3::Y * top,
        health: enemy.health / enemy.max_health(),
        stagger: enemy.stagger,
        targeted,
        attack,
        awareness,
        alert_flash: enemy.alert_flash,
    })
}
