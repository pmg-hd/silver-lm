//! Fire real hostile projectiles through the fixed-step simulation.

mod common;

use common::{Pad, clear_field, sim_with};
use glam::Vec3;
use slm_core::events::{GameEvent, SurfaceKind};
use slm_core::input::Buttons;
use slm_game::combat::PlayerActs;
use slm_game::combat::shots::Bullet;
use slm_game::combat::tuning as t;
use slm_game::enemies::Encounter;
use slm_game::player::State;
use slm_level::terrain;

const DAMAGE: f32 = 0.1;

fn fire(pad: &mut Pad, from: Vec3) {
    let dir = from.normalize();
    let muzzle = pad.sim.player.center() + dir * 1.5;
    pad.sim
        .combat
        .bullets
        .push(Bullet::from_enemy(123, muzzle, -dir, DAMAGE));
}

fn sparks(pad: &Pad) -> usize {
    pad.count(|e| {
        matches!(
            e,
            GameEvent::BulletImpact {
                surface: SurfaceKind::Metal,
                ..
            }
        )
    })
}

#[test]
fn sustained_guard_sheds_frontal_rounds_without_reflecting_them() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::SWORD);
    pad.hold(Buttons::PARRY, 0.8);
    let front = pad.sim.player.facing();
    for from in [front, front + Vec3::X, front - Vec3::X] {
        fire(&mut pad, from);
        pad.hold(Buttons::PARRY, 0.1);
    }
    assert_eq!(pad.sim.player.health, 1.0);
    assert_eq!(sparks(&pad), 3);
    assert!(pad.sim.combat.bullets.is_empty());
    assert!(
        !pad.acts
            .intersects(PlayerActs::PARRY_PERFECT | PlayerActs::PARRY_OK)
    );
    pad.wait(0.1);
    fire(&mut pad, front);
    pad.wait(0.1);
    assert_eq!(pad.sim.player.health, 1.0 - DAMAGE);
}

#[test]
fn a_rear_shot_or_another_style_still_costs_health() {
    for (style, behind) in [
        (Buttons::SWORD, true),
        (Buttons::empty(), false),
        (Buttons::PISTOLS, false),
    ] {
        let mut pad = Pad::new(clear_field());
        pad.tap(style);
        pad.hold(Buttons::PARRY, 0.8);
        let front = pad.sim.player.facing();
        fire(&mut pad, if behind { -front } else { front });
        pad.hold(Buttons::PARRY, 0.1);
        assert_eq!(sparks(&pad), 0);
        assert_eq!(pad.sim.player.health, 1.0 - DAMAGE * t::BLOCK_LEAK);
        assert!(!pad.acts.contains(PlayerActs::PARRY_PERFECT));
    }
}

#[test]
fn holding_through_a_perfect_parry_resumes_guard_without_rearming_it() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::SWORD);
    let front = pad.sim.player.facing();
    fire(&mut pad, front);
    pad.hold(Buttons::PARRY, 0.2);
    assert!(pad.acts.contains(PlayerActs::PARRY_PERFECT));
    assert!(pad.sim.combat.bullets.iter().any(|b| b.reflected));
    for _ in 0..10 {
        fire(&mut pad, front);
        pad.hold(Buttons::PARRY, 0.1);
    }
    assert_eq!(pad.sim.player.health, 1.0);
    assert_eq!(sparks(&pad), 10);
    assert_eq!(
        pad.count(|e| matches!(e, GameEvent::Parry { perfect: true, .. })),
        1
    );
    assert!(matches!(
        pad.sim.player.state,
        State::Guard { fresh: false, .. }
    ));
    pad.wait(0.05);
    assert!(matches!(pad.sim.player.state, State::Ground));
}

#[test]
fn guard_follows_a_locked_rifleman_beyond_melee_range() {
    let mut sim = sim_with(terrain::point(0.0, -134.0), 0.0, &[Encounter::Camp]);
    let id = Encounter::Camp.first_id();
    sim.enemies.keep_only(Encounter::Camp, id, &mut sim.physics);
    sim.enemies.wake(Encounter::Camp, &mut sim.events);
    sim.enemies.get_mut(id).unwrap().pos = terrain::point(0.0, -146.0);
    let mut pad = Pad::new(sim);
    pad.tap(Buttons::SWORD);
    pad.tap(Buttons::LOCK_ON);
    assert_eq!(pad.sim.combat.lock, Some(id));
    pad.sim.enemies.get_mut(id).unwrap().pos = terrain::point(6.0, -146.0);
    pad.hold(Buttons::PARRY, 0.5);
    let to_foe = pad.sim.enemies.get(id).unwrap().pos - pad.sim.player.pos;
    assert!(pad.sim.player.facing().dot(to_foe.normalize()) > 0.97);
    pad.hold(Buttons::PARRY, 4.0);
    assert!(sparks(&pad) >= 2);
    assert!(!pad.acts.contains(PlayerActs::PARRY_PERFECT));
    assert_eq!(pad.sim.player.health, 1.0);
}

#[test]
fn keyboard_parry_stays_available_without_the_sword_and_never_aims() {
    for (style, guarded) in [
        (Buttons::SWORD, false),
        (Buttons::PISTOLS, true),
        (Buttons::empty(), true),
    ] {
        let mut pad = Pad::new(clear_field());
        pad.hold(style | Buttons::ALT_PARRY, 0.6);
        assert_eq!(matches!(pad.sim.player.state, State::Guard { .. }), guarded);
        assert_eq!(pad.acts.contains(PlayerActs::GUARD), guarded);
        assert!(!pad.sim.player.guns.aiming);
    }
}

#[test]
fn right_mouse_reflects_then_covers_and_switches_to_pistol_aim() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::SWORD);
    let front = pad.sim.player.facing();
    fire(&mut pad, front);
    pad.hold(Buttons::AIM, 0.6);
    assert!(pad.acts.contains(PlayerActs::PARRY_PERFECT));
    fire(&mut pad, front);
    pad.hold(Buttons::AIM, 0.12);
    assert_eq!(sparks(&pad), 1);
    assert_eq!(pad.sim.player.health, 1.0);
    pad.hold(Buttons::AIM | Buttons::PISTOLS, 0.4);
    assert!(pad.sim.player.guns.aiming);
    pad.hold(Buttons::AIM | Buttons::SWORD, 0.3);
    assert!(matches!(
        pad.sim.player.state,
        State::Guard { fresh: false, .. }
    ));
    pad.wait(0.1);
    assert!(matches!(pad.sim.player.state, State::Ground));
}
