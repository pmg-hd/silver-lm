//! What the interface needs to know about the fight.

use glam::Vec3;
use slm_core::math::{flat, yaw_forward};
use slm_core::ui_model::{BossBar, EnemyBar, HudModel, Reticle, Warning};
use slm_core::view::ActorKind;

use crate::enemies::{Act, Enemy};
use crate::player::ViewDir;
use crate::sim::Sim;

/// Bars are shown this far away.
const BAR_RANGE: f32 = 32.0;
/// Seconds before contact at which a blow from out of sight is announced.
const WARNING_LEAD: f32 = 0.8;

pub fn fill(sim: &Sim, hud: &mut HudModel) {
    let player = &sim.player;
    hud.in_combat = sim.combat.fighting;
    hud.enemies.extend(
        sim.enemies
            .iter()
            .filter(|e| e.kind != ActorKind::Warden && e.pos.distance(player.pos) < BAR_RANGE)
            .filter_map(|e| bar(sim, e)),
    );
    hud.boss = sim
        .enemies
        .iter()
        .find(|e| e.kind == ActorKind::Warden && e.hostile() && !matches!(e.act, Act::Rising))
        .map(|e| BossBar {
            name_key: "enemy.warden",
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
    hud.warnings.extend(warnings(sim));
}

/// Melee blows that are coming from where the player cannot see them.
fn warnings(sim: &Sim) -> impl Iterator<Item = Warning> {
    let view = ViewDir {
        eye: sim.camera.eye(),
        ..sim.camera.direction()
    };
    let feet = sim.player.pos;
    sim.enemies.iter().filter_map(move |e| {
        let Act::Swing(swing) = e.act else {
            return None;
        };
        let left = e.contact_in().filter(|left| *left <= WARNING_LEAD)?;
        let gap = flat(e.pos - feet).length();
        let hers = gap < swing.reach + swing.lunge + 1.0;
        // The crowd also counts whoever stands between the eye and her: he is only a dark back.
        let seen = in_sight(&view, e.center()) && !sim.enemies.unseen(e.id);
        (hers && !seen).then_some(Warning {
            pos: e.center(),
            left,
            unblockable: swing.unblockable,
        })
    })
}

/// Well inside a 16:9 picture. Half a body at the edge does not count as seen.
fn in_sight(view: &ViewDir, point: Vec3) -> bool {
    const HALF_WIDTH: f32 = 0.78;
    let right = yaw_forward(view.yaw - std::f32::consts::FRAC_PI_2);
    let to = point - view.eye;
    let deep = to.dot(view.forward);
    deep > 0.6 && to.dot(right).abs() < deep * HALF_WIDTH
}

fn bar(sim: &Sim, enemy: &Enemy) -> Option<EnemyBar> {
    let targeted = sim.combat.lock == Some(enemy.id)
        || sim.player.guns.target.is_some_and(|(id, _)| id == enemy.id);
    let awareness = (!enemy.alert).then_some(enemy.awareness);
    let asleep = matches!(enemy.act, Act::Dormant | Act::Rising);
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
        awareness,
    })
}
