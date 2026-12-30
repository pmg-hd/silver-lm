//! What the interface shows, gathered from every system.

use glam::Vec3;
use slm_core::ui_model::{GrappleMarker, HudModel};

use crate::combat::aim;
use crate::player::{FAct, f_act};
use crate::sim::Sim;

/// Where the bracer would act. The answer is the one the button gets, so what is shown is what
/// happens.
fn hand(sim: &Sim) -> Option<GrappleMarker> {
    let player = &sim.player;
    let marker = player.grapple.marker;
    let foes = aim::foes(&sim.enemies, sim.combat.lock);
    match f_act(player, &foes, marker.as_ref(), sim.camera.direction()) {
        FAct::Release => None,
        FAct::Grab(id) | FAct::Spring(id) => {
            foes.iter().find(|f| f.id == id).map(|f| GrappleMarker {
                position: f.center,
                ready: 1.0,
            })
        }
        // The shield, a ring, or something still out of reach.
        FAct::PullShield(_) | FAct::Hook(_) | FAct::Nothing => marker.map(|m| GrappleMarker {
            position: m.hook.position,
            ready: m.ready,
        }),
    }
}

pub fn model(sim: &Sim) -> HudModel {
    let player = &sim.player;
    let diving = player.oxygen < 0.995;
    let grapple =
        hand(sim).filter(|_| sim.finale.is_none() && player.grapple.is_idle() && sim.has_begun());
    HudModel {
        style: (player.arms.sword || player.arms.fists).then_some(player.style),
        styles_unlocked: if player.arms.pistols {
            3
        } else if player.arms.sword {
            2
        } else {
            1
        },
        health: player.health,
        rounds: player.guns.rounds,
        reload: player.guns.reload(),
        aether: player.yank_ready(),
        stamina: (player.stamina < 1.0).then_some(player.stamina),
        vials: player.vials,
        oxygen: diving.then_some(player.oxygen),
        player_anchor: player.drawn_feet() + Vec3::Y * 0.95,
        prompts: sim.director.prompts(player.style),
        subtitle: sim.story.subtitle(),
        grapple,
        card: sim.story.card(),
        letterbox: sim.story.letterbox(),
        ..HudModel::default()
    }
}
