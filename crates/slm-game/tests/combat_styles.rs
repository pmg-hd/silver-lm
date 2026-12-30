//! Style choices through actual button edges, including when both hands are busy.

mod common;

use common::{Pad, clear_field};
use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::view::{CombatStyle, Motion};
use slm_game::combat::PlayerActs;
use slm_game::scenario::Drill;

#[test]
fn the_forecourt_default_never_overrides_a_choice() {
    let mut pad = Pad::new(clear_field());
    assert_eq!(pad.sim.player.style, CombatStyle::Sword);
    pad.sim.enter_arena(Drill::Waves);
    pad.wait(0.05);
    assert_eq!(pad.sim.player.style, CombatStyle::Unarmed);
    pad.hold(Buttons::STYLE_PREV, 0.12);
    assert_eq!(pad.sim.player.style, CombatStyle::Pistols);
    pad.tap(Buttons::STYLE_NEXT);
    assert_eq!(pad.sim.player.style, CombatStyle::Unarmed);
    pad.tap(Buttons::STYLE_NEXT);
    assert_eq!(pad.sim.player.style, CombatStyle::Sword);
    pad.wait(0.25);
    assert_eq!(pad.sim.player.style, CombatStyle::Sword);

    // Picking the current default is still an explicit request.
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::SWORD);
    pad.sim.enter_arena(Drill::Waves);
    pad.wait(0.05);
    assert_eq!(pad.sim.player.style, CombatStyle::Sword);
}

#[test]
fn neither_buttons_nor_cycling_can_draw_a_missing_weapon() {
    let mut pad = Pad::new(clear_field());
    pad.sim.place(Vec3::new(0., 3., -120.6), 0.);
    pad.sim.player.arms.pistols = false;
    pad.sim.player.arms.sword = false;
    for button in [
        Buttons::PISTOLS,
        Buttons::SWORD,
        Buttons::STYLE_NEXT,
        Buttons::STYLE_PREV,
    ] {
        pad.tap(button);
        assert_eq!(pad.sim.player.style, CombatStyle::Unarmed);
    }
    pad.sim.player.arms.sword = true;
    pad.tap(Buttons::SWORD);
    pad.tap(Buttons::PISTOLS);
    assert_eq!(pad.sim.player.style, CombatStyle::Sword);
    pad.tap(Buttons::STYLE_NEXT);
    assert_eq!(pad.sim.player.style, CombatStyle::Unarmed);
    pad.tap(Buttons::STYLE_PREV);
    assert_eq!(pad.sim.player.style, CombatStyle::Sword);
}

#[test]
fn two_punches_a_kick_then_the_blade() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::UNARMED);
    for (step, delay) in [(0, 0.22), (1, 0.25), (2, 0.36), (3, 0.31)] {
        pad.tap(Buttons::LIGHT);
        pad.wait(delay);
        let blade = pad.sim.player.view(Vec3::NEG_Z).loadout.sword_out;
        if step < 3 {
            assert_eq!(pad.motion(), Motion::Melee { step });
            assert_eq!(blade, 0.0);
            assert_eq!(
                pad.count(|e| matches!(e, GameEvent::MeleeSwing { combo } if *combo == step)),
                1
            );
        } else {
            assert_eq!(pad.motion(), Motion::Light { step });
            assert_eq!(blade, 1.0);
        }
    }
    assert_eq!(pad.count(|e| matches!(e, GameEvent::SwordSwing { .. })), 1);
    pad.wait(0.8);
    assert_eq!(pad.sim.player.view(Vec3::NEG_Z).loadout.sword_out, 0.0);
    pad.tap(Buttons::HEAVY);
    assert_eq!(pad.motion(), Motion::Launcher);
}

#[test]
fn switching_weapons_does_not_rewrite_a_punch_in_flight() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::UNARMED | Buttons::LIGHT);
    pad.tap(Buttons::SWORD);
    pad.wait(0.1);
    assert_eq!(pad.motion(), Motion::Melee { step: 0 });
    assert_eq!(pad.sim.player.view(Vec3::NEG_Z).loadout.sword_out, 0.0);
    pad.wait(0.11);
    pad.tap(Buttons::LIGHT);
    assert_eq!(pad.motion(), Motion::Light { step: 0 });
}

#[test]
fn a_single_primary_tap_survives_the_draw_and_fires_once() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::PISTOLS | Buttons::LIGHT);
    pad.wait(0.6);
    assert_eq!(pad.count(|e| matches!(e, GameEvent::PistolShot { .. })), 1);
    assert!(!pad.acts.contains(PlayerActs::LIGHT));
    pad.hold(Buttons::LIGHT, 0.5);
    assert!(pad.count(|e| matches!(e, GameEvent::PistolShot { .. })) >= 3);
    pad.wait(0.02);
    pad.tap(Buttons::SWORD | Buttons::LIGHT);
    assert_eq!(pad.motion(), Motion::Light { step: 0 });
}
