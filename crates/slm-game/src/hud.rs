//! What the interface shows, gathered from every system.

use glam::Vec3;
use slm_core::ui_model::{GrappleMarker, HudModel};

use crate::sim::Sim;

pub fn model(sim: &Sim) -> HudModel {
    let player = &sim.player;
    let diving = player.oxygen < 0.995;
    let grapple = player
        .grapple
        .marker
        .filter(|_| player.grapple.is_idle() && sim.has_begun())
        .map(|m| GrappleMarker {
            position: m.hook.position,
            ready: m.ready,
        });
    HudModel {
        health: player.health,
        aether: 1.0,
        vials: player.vials,
        oxygen: diving.then_some(player.oxygen),
        player_anchor: player.drawn_feet() + Vec3::Y * 0.95,
        prompts: sim.director.prompts(),
        subtitle: sim.story.subtitle(),
        grapple,
        card: sim.story.card(),
        letterbox: sim.story.letterbox(),
        ..HudModel::default()
    }
}
