//! Style choices through actual button edges, including when both hands are busy.

mod common;

use common::{Pad, clear_field, sim_with};
use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::view::{CombatStyle, Motion, SwitchAttack};
use slm_game::combat::PlayerActs;
use slm_game::enemies::Encounter;
use slm_game::scenario::Drill;

#[test]
fn each_button_draws_or_stows_and_swaps_in_one_press() {
    let mut pad = Pad::new(clear_field());
    assert_eq!(pad.sim.player.style, CombatStyle::Unarmed);
    pad.sim.enter_arena(Drill::Waves);
    pad.wait(0.05);
    assert_eq!(pad.sim.player.style, CombatStyle::Unarmed);
    for (button, style) in [
        (Buttons::SWORD, CombatStyle::Sword),
        (Buttons::PISTOLS, CombatStyle::Pistols),
        (Buttons::SWORD, CombatStyle::Sword),
        (Buttons::SWORD, CombatStyle::Unarmed),
        (Buttons::PISTOLS, CombatStyle::Pistols),
        (Buttons::PISTOLS, CombatStyle::Unarmed),
    ] {
        for _ in 0..(0.45 / slm_game::STEP) as usize {
            pad.step(button, Vec2::ZERO);
            let load = pad.sim.player.view(Vec3::NEG_Z).loadout;
            assert!(load.pistols_out == 0.0 || load.sword_out == 0.0);
            assert_eq!(pad.sim.player.style, style);
        }
        let load = pad.sim.player.view(Vec3::NEG_Z).loadout;
        assert_eq!(load.sword_out == 1.0, style == CombatStyle::Sword);
        assert_eq!(load.pistols_out == 1.0, style == CombatStyle::Pistols);
        pad.wait(0.02);
    }
}

#[test]
fn neither_toggle_can_draw_a_missing_weapon() {
    let mut pad = Pad::new(clear_field());
    pad.sim.place(Vec3::new(0., 3., -120.6), 0.);
    pad.sim.player.arms.pistols = false;
    pad.sim.player.arms.sword = false;
    for button in [Buttons::PISTOLS, Buttons::SWORD] {
        pad.tap(button);
        assert_eq!(pad.sim.player.style, CombatStyle::Unarmed);
    }
    pad.sim.player.arms.sword = true;
    pad.tap(Buttons::SWORD);
    pad.tap(Buttons::PISTOLS);
    assert_eq!(pad.sim.player.style, CombatStyle::Sword);
    pad.tap(Buttons::SWORD);
    assert_eq!(pad.sim.player.style, CombatStyle::Unarmed);
}

#[test]
fn two_punches_and_a_kick_loop_without_drawing_any_weapon() {
    let mut pad = Pad::new(clear_field());
    for (step, delay) in [(0, 0.22), (1, 0.25), (2, 0.36), (0, 0.31)] {
        pad.tap(Buttons::LIGHT);
        pad.wait(delay);
        assert_eq!(pad.motion(), Motion::Melee { step });
        assert_eq!(pad.sim.player.view(Vec3::NEG_Z).loadout.sword_out, 0.0);
    }
    assert!(pad.acts.contains(PlayerActs::COMBO));
    assert_eq!(pad.count(|e| matches!(e, GameEvent::MeleeSwing { .. })), 4);
    pad.wait(0.8);
    pad.hold(Buttons::HEAVY | Buttons::AIM | Buttons::FIRE, 0.5);
    assert!(
        !pad.acts
            .intersects(PlayerActs::LAUNCHER | PlayerActs::SHOOT | PlayerActs::AIM)
    );
    assert_eq!(pad.count(|e| matches!(e, GameEvent::SwordSwing { .. })), 0);
    pad.tap(Buttons::SWORD);
    pad.tap(Buttons::HEAVY);
    assert_eq!(pad.motion(), Motion::Launcher);
}

#[test]
fn switching_weapons_does_not_rewrite_a_punch_in_flight() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::LIGHT);
    pad.tap(Buttons::SWORD);
    pad.wait(0.1);
    assert_eq!(pad.motion(), Motion::Melee { step: 0 });
    assert_eq!(pad.sim.player.view(Vec3::NEG_Z).loadout.sword_out, 0.0);
    pad.wait(0.11);
    pad.tap(Buttons::LIGHT);
    assert_eq!(pad.motion(), Motion::Light { step: 1 });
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

fn locked_duel() -> Pad {
    let mut sim = sim_with(
        slm_level::terrain::point(0.0, -138.5),
        0.0,
        &[Encounter::Guardian],
    );
    sim.enemies.wake(Encounter::Guardian, &mut sim.events);
    let mut pad = Pad::new(sim);
    pad.tap(Buttons::LOCK_ON);
    pad.until(2.0, "guardian ready for combat", |sim| {
        !matches!(
            sim.enemies.get(Encounter::Guardian.first_id()).unwrap().act,
            slm_game::enemies::Act::Rising
        )
    });
    assert_eq!(pad.sim.combat.lock, Some(Encounter::Guardian.first_id()));
    pad
}

#[test]
fn attacking_during_a_switch_uses_the_follow_up_and_keeps_the_lock() {
    for (start, toggle, action) in [
        (Buttons::empty(), Buttons::SWORD, SwitchAttack::RisingSlash),
        (Buttons::SWORD, Buttons::SWORD, SwitchAttack::SpinKick),
        (Buttons::PISTOLS, Buttons::SWORD, SwitchAttack::LungeSlash),
        (Buttons::empty(), Buttons::PISTOLS, SwitchAttack::Backflip),
    ] {
        let mut pad = locked_duel();
        pad.tap(start);
        pad.wait(0.25);
        let from = pad.sim.player.pos;
        pad.tap(toggle);
        pad.wait(0.05);
        assert_eq!(pad.sim.player.view(Vec3::NEG_Z).body.switch_attack, None);
        pad.tap(Buttons::LIGHT);
        assert_eq!(
            pad.sim.player.view(Vec3::NEG_Z).body.switch_attack,
            Some(action)
        );
        assert_eq!(pad.sim.combat.lock, Some(Encounter::Guardian.first_id()));
        if action == SwitchAttack::Backflip {
            pad.wait(0.25);
            assert!(pad.sim.player.pos.y > from.y + 0.6 && pad.sim.player.pos.z > from.z + 0.5);
            pad.wait(0.42);
            assert_eq!(pad.count(|e| matches!(e, GameEvent::PistolShot { .. })), 1);
            assert!(pad.sim.player.grounded());
        } else {
            pad.wait(0.3);
            assert!(
                pad.count(|e| matches!(e, GameEvent::MeleeHit { .. } | GameEvent::SwordHit { .. }))
                    >= 1,
                "{action:?}"
            );
        }
    }
}

#[test]
fn aiming_or_an_obstacle_behind_silver_keeps_the_shot_grounded() {
    use rapier3d::{math::Pose, prelude::ColliderBuilder};
    use slm_game::physics::{ColliderInfo, ColliderKind, group};
    for aim in [false, true] {
        let mut pad = locked_duel();
        let mut input = Buttons::PISTOLS | Buttons::LIGHT;
        if aim {
            input |= Buttons::AIM;
        } else {
            let center = pad.sim.player.pos + Vec3::Y - pad.sim.player.facing() * 1.5;
            pad.sim.physics.add(
                ColliderBuilder::cuboid(1.0, 1.0, 0.2).position(Pose::from_translation(center)),
                group::BARRIER,
                ColliderInfo {
                    kind: ColliderKind::Entity,
                    surface: slm_core::events::SurfaceKind::Stone,
                    runnable: false,
                },
            );
            pad.sim.physics.step();
        }
        pad.tap(input);
        pad.wait(0.18);
        assert!(pad.sim.player.grounded());
        assert_eq!(pad.count(|e| matches!(e, GameEvent::PistolShot { .. })), 1);
    }
}

#[test]
fn defence_can_interrupt_a_draw_on_the_same_tick() {
    for button in [Buttons::DODGE, Buttons::PARRY] {
        let mut pad = locked_duel();
        pad.tap(Buttons::PISTOLS | Buttons::LIGHT | button);
        assert!(matches!(
            pad.motion(),
            Motion::Dodge { .. } | Motion::ParryStance
        ));
        assert_eq!(pad.sim.player.view(Vec3::NEG_Z).body.switch_attack, None);
        pad.wait(0.5);
        assert_eq!(pad.count(|e| matches!(e, GameEvent::PistolShot { .. })), 0);
    }
}

#[test]
fn drawing_does_not_stop_a_run_or_leave_both_weapons_out() {
    let mut pad = Pad::new(clear_field());
    for _ in 0..60 {
        pad.step(Buttons::SPRINT, Vec2::X);
    }
    let speed = pad.sim.player.speed();
    assert!(speed > 5.);
    for key in [
        Buttons::SWORD,
        Buttons::PISTOLS,
        Buttons::SWORD,
        Buttons::SWORD,
    ] {
        for i in 0..16 {
            let toggle = if i == 0 { key } else { Buttons::empty() };
            pad.step(Buttons::SPRINT | toggle, Vec2::X);
            assert!(pad.sim.player.speed() > speed * 0.95);
            let load = pad.sim.player.view(Vec3::NEG_Z).loadout;
            assert!(load.sword_out == 0.0 || load.pistols_out == 0.0);
        }
    }
}

#[test]
fn a_weapon_can_be_buffered_during_a_cut_without_losing_the_next_hit() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::SWORD | Buttons::LIGHT);
    pad.wait(0.05);
    pad.tap(Buttons::PISTOLS | Buttons::LIGHT);
    assert_eq!(pad.motion(), Motion::Light { step: 0 });
    pad.wait(0.36);
    assert_eq!(pad.count(|e| matches!(e, GameEvent::PistolShot { .. })), 1);
    pad.tap(Buttons::SWORD | Buttons::LIGHT);
    assert_eq!(pad.motion(), Motion::Light { step: 1 });
}

#[test]
fn the_longest_sword_finisher_preserves_a_single_buffered_follow_up() {
    for button in [Buttons::SWORD, Buttons::PISTOLS] {
        let mut pad = Pad::new(clear_field());
        pad.tap(Buttons::SWORD);
        for delay in [0.27, 0.27, 0.35] {
            pad.tap(Buttons::LIGHT);
            pad.wait(delay);
        }
        pad.tap(Buttons::LIGHT);
        assert_eq!(pad.motion(), Motion::Light { step: 3 });
        pad.tap(button | Buttons::LIGHT);
        pad.wait(0.6);
        assert_eq!(pad.count(|e| matches!(e, GameEvent::SwordSwing { .. })), 4);
        let shots = pad.count(|e| matches!(e, GameEvent::PistolShot { .. }));
        let punches = pad.count(|e| matches!(e, GameEvent::MeleeSwing { .. }));
        assert_eq!(shots, usize::from(button == Buttons::PISTOLS));
        assert_eq!(punches, usize::from(button == Buttons::SWORD));
    }
}

#[test]
fn six_shots_per_hand_then_an_automatic_reload_even_with_the_trigger_down() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::PISTOLS);
    pad.hold(Buttons::FIRE, 1.65);
    for left in [false, true] {
        assert_eq!(
            pad.count(|e| matches!(e, GameEvent::PistolShot {left_hand, ..} if *left_hand == left)),
            6
        );
    }
    assert_eq!(pad.sim.player.guns.rounds, 0);
    assert!(pad.sim.player.guns.reload().is_some());
    pad.hold(Buttons::FIRE, 0.65);
    assert_eq!(pad.count(|e| matches!(e, GameEvent::PistolShot { .. })), 12);
    pad.hold(Buttons::FIRE, 0.55);
    assert!(pad.count(|e| matches!(e, GameEvent::PistolShot { .. })) > 12);
}

#[test]
fn reload_is_manual_too_and_switching_never_refills_the_pistols() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::PISTOLS);
    pad.wait(0.3);
    pad.tap(Buttons::HEAVY);
    assert_eq!(pad.sim.player.guns.reload(), None);
    pad.tap(Buttons::LIGHT);
    pad.wait(0.2);
    pad.tap(Buttons::HEAVY);
    assert!(pad.sim.player.guns.reload().is_some());
    pad.tap(Buttons::SWORD);
    pad.wait(1.2);
    pad.tap(Buttons::PISTOLS);
    pad.wait(0.4);
    assert_eq!(pad.sim.player.guns.rounds, 11);
    pad.tap(Buttons::HEAVY);
    pad.wait(1.1);
    assert_eq!(pad.sim.player.guns.rounds, 12);
    assert_eq!(pad.sim.player.guns.reload(), None);
}

#[test]
fn combat_c_evades_from_standstill_and_cancels_a_cut_without_losing_the_guardian() {
    let mut distances = vec![];
    for (weapon, motion) in [
        (Buttons::empty(), Motion::LandRoll),
        (Buttons::PISTOLS, Motion::LandRoll),
        (Buttons::SWORD, Motion::Slide),
    ] {
        let mut pad = locked_duel();
        pad.tap(weapon);
        if weapon == Buttons::SWORD {
            pad.tap(Buttons::LIGHT);
        }
        let start = pad.sim.player.pos;
        pad.step(Buttons::CROUCH, Vec2::ZERO);
        assert_eq!(pad.motion(), motion);
        assert!(pad.sim.player.is_invulnerable());
        pad.hold(Buttons::CROUCH, 0.32);
        distances.push((pad.sim.player.pos.x - start.x).abs());
        pad.hold(Buttons::CROUCH, 0.09);
        assert_ne!(pad.motion(), Motion::Crouch);
        assert_eq!(pad.sim.combat.lock, Some(Encounter::Guardian.first_id()));
    }
    assert!(
        distances[2] > 1.6
            && distances[2] + 0.4 < distances[0]
            && distances[2] + 0.4 < distances[1],
        "{distances:?}"
    );
}

#[test]
fn c_still_crouches_when_idle_or_walking_and_slides_at_speed() {
    for stick in [Vec2::ZERO, Vec2::X * 0.25, Vec2::X] {
        let mut pad = Pad::new(clear_field());
        for _ in 0..60 {
            pad.step(Buttons::empty(), stick);
        }
        pad.step(Buttons::CROUCH, stick);
        assert_eq!(
            pad.motion(),
            if stick == Vec2::X {
                Motion::Slide
            } else {
                Motion::Crouch
            }
        );
    }
}

#[test]
fn combat_c_obeys_the_stick_and_never_latches_crouch_when_combat_ends() {
    for toggle in [true, false] {
        let mut pad = Pad::new(clear_field());
        pad.sim.controls.settings.toggle_crouch = toggle;
        pad.sim.combat.fighting = true;
        pad.step(Buttons::CROUCH, -Vec2::X);
        assert_eq!(pad.motion(), Motion::LandRoll);
        assert!(pad.sim.player.vel.x < -8.0);
        pad.sim.combat.fighting = false;
        pad.hold(Buttons::CROUCH, 0.65);
        assert_ne!(pad.motion(), Motion::Crouch);
        pad.wait(0.05);
        pad.hold(Buttons::CROUCH, 0.1);
        assert_eq!(pad.motion(), Motion::Crouch);
    }
}
