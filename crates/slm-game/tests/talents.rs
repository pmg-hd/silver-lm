mod common;

use common::{Pad, clear_field, sim_with};
use glam::{Vec2, Vec3};
use slm_core::{
    input::Buttons as B,
    talents::{Action::*, Talent::*},
};
use slm_game::{Game, STEP, enemies::Encounter, sim::Sim};
use slm_level::{CheckpointId, aurelia, terrain};

#[test]
fn legacy_progress_and_shop_survive_continue() {
    let mut g = Game::new(Default::default(), Default::default());
    g.continue_from(CheckpointId::Aurelia, Default::default(), 1);
    assert_eq!(g.view().hud.talents.book.points(), 3);
    let mut progress = g.sim().journey.progress;
    progress.rain_seed = true;
    progress.talents.coins = 132;
    progress.talents.mana = 9;
    g.continue_from(CheckpointId::Aurelia, progress, 1);
    for _ in 0..16 {
        g.update(&Default::default(), STEP);
    }
    assert_eq!(g.view().hud.talents.book.points(), 5);
    assert!(g.talent_action(Buy(2)), "{:?}", g.view().hud.talents);
    assert!(g.talent_action(Buy(1)));
    assert!(g.talent_action(Buy(0)));
    assert!(!g.talent_action(Buy(0)));
    assert!(g.talent_action(Potion(true)));
    assert!(!g.talent_action(Learn(Winter)));
    for t in [Echo, Bond, Frost, Winter, Volley, Barrage] {
        assert!(g.talent_action(Learn(t)));
    }
    assert!(!g.talent_action(Learn(Edge)));
    assert!(!g.talent_action(Slot(1, Winter)));
    assert!(g.talent_action(Slot(1, Echo)));
    assert!(g.talent_action(Slot(0, Volley)));
    let saved = g.sim().journey.progress;
    assert_eq!(saved.talents.slots, [Some(Volley), Some(Echo)]);
    assert_eq!(saved.talents.coins, 4);
    assert_eq!(g.view().hud.talents.vials, 2);
    g.continue_from(CheckpointId::Aurelia, saved, 2);
    for _ in 0..16 {
        g.update(&Default::default(), STEP);
    }
    assert_eq!(g.view().hud.talents.book, saved.talents);
    assert!(g.talent_action(Rest));
    assert!(g.talent_action(Reset));
    assert_eq!(g.view().hud.talents.book.points(), 6);
    assert_eq!(g.view().hud.talents.book.mana, 100);
}

fn prepare(sim: &mut Sim) {
    let b = &mut sim.journey.progress.talents;
    b.dawn = true;
    assert!(b.learn(Echo) && b.learn(Frost));
}

#[test]
fn windup_movement_mana_stealth_and_expiry() {
    let mut p = Pad::new(clear_field());
    prepare(&mut p.sim);
    p.tap(B::SPECIAL_A);
    p.wait(0.5);
    p.step(B::empty(), Vec2::Y);
    p.wait(0.8);
    assert_eq!(p.sim.journey.progress.talents.mana, 100);
    p.tap(B::SPECIAL_B);
    p.wait(1.6);
    assert_eq!(p.sim.journey.progress.talents.mana, 100);
    p.tap(B::SPECIAL_A);
    p.wait(1.1);
    assert_eq!(p.sim.journey.progress.talents.mana, 55);
    p.hold(B::CROUCH, 1.);
    p.wait(0.3);
    p.tap(B::SPECIAL_A);
    p.wait(1.2);
    assert!((56..61).contains(&p.sim.journey.progress.talents.mana));
    p.wait(10.);
    p.tap(B::SPECIAL_A);
    p.wait(1.1);
    assert!((25..36).contains(&p.sim.journey.progress.talents.mana));
}

#[test]
fn ice_reaches_an_engaged_guard() {
    let mut p = Pad::new(sim_with(
        terrain::point(0., -134.),
        0.,
        &[Encounter::Guardian],
    ));
    prepare(&mut p.sim);
    assert!(p.sim.journey.progress.talents.learn(Winter));
    p.sim.enemies.wake(Encounter::Guardian, &mut p.sim.events);
    let id = Encounter::Guardian.first_id();
    p.wait(1.8);
    p.sim.combat.lock = Some(id);
    p.tap(B::SPECIAL_B);
    p.wait(2.1);
    let e = p.sim.enemies.get(id).unwrap();
    assert!(
        e.chill > 6.,
        "mana {}, chill {}, player {:?}, guard {:?}",
        p.sim.journey.progress.talents.mana,
        e.chill,
        p.sim.player.pos,
        e.pos
    );
}

#[test]
fn v_uses_only_the_chosen_potion() {
    let mut p = Pad::new(clear_field());
    p.sim.player.health = 0.3;
    p.sim.player.vials = 2;
    p.sim.journey.progress.talents.flasks = 1;
    p.sim.journey.progress.talents.mana = 10;
    assert!(p.sim.talent_action(Potion(true)));
    p.tap(B::HEAL);
    p.wait(1.4);
    let b = p.sim.journey.progress.talents;
    assert_eq!(b.flasks, 0);
    assert!((60..64).contains(&b.mana));
    assert_eq!(p.sim.player.vials, 2);
    p.tap(B::HEAL);
    p.wait(1.);
    assert_eq!(p.sim.player.vials, 2);
    assert!(p.sim.talent_action(Potion(false)));
    p.tap(B::HEAL);
    p.wait(1.4);
    assert_eq!(p.sim.player.vials, 1);
    assert!(p.sim.player.health >= 0.85);
}

#[test]
fn a_mana_drink_does_not_turn_into_a_health_vial_on_retry() {
    let mut p = Pad::new(sim_with(
        terrain::point(0., -134.),
        0.,
        &[Encounter::Guardian],
    ));
    p.sim.enemies.wake(Encounter::Guardian, &mut p.sim.events);
    p.sim.player.vials = 1;
    p.sim.journey.progress.talents.flasks = 1;
    p.sim.journey.progress.talents.mana = 10;
    assert!(p.sim.talent_action(Potion(true)));
    p.tap(B::HEAL);
    p.wait(0.7);
    assert!(p.sim.combat.fighting);
    assert_eq!(p.sim.journey.progress.talents.flasks, 0);
    p.sim.restart_checkpoint();
    assert_eq!(p.sim.player.vials, 1);
}

#[test]
fn hidden_memory_is_on_walkable_floor_and_claimed_once() {
    let mut s = Sim::new(Default::default(), Default::default());
    s.teleport(CheckpointId::Aurelia);
    let pos = Vec3::new(-32., aurelia::heights::TOP, -835.9);
    for _ in 0..2 {
        s.place(pos, 0.);
        for _ in 0..60 {
            s.step();
        }
        assert!(
            s.player.grounded() && s.player.pos.distance(pos) < 1.,
            "{:?}",
            s.player.pos
        );
        assert_eq!(s.journey.progress.talents.points(), 4);
    }
    s.journey.progress.talents.coins = 210;
    assert!(s.talent_action(Buy(2)));
    assert!(!s.talent_action(Buy(2)));
    assert_eq!(s.journey.progress.talents.coins, 110);
    assert!(!s.talent_action(Rest));
}

#[test]
fn the_three_springs_and_the_temple_fragment_are_reachable_and_finite() {
    use slm_level::canopy::{FERRY, at};
    let mut s = Sim::new(Default::default(), Default::default());
    s.teleport(CheckpointId::Aurelia);
    let mut pad = Pad::new(s);
    for (i, location) in [
        Vec3::new(33., aurelia::heights::TOP, -818.),
        at(6.4, 3., -28.),
        at(-8.5, 7., -84.),
        at(31., 14., -87.),
    ]
    .into_iter()
    .enumerate()
    {
        if i == 1 {
            pad.sim.place(FERRY + Vec3::Z, 0.);
            pad.wait(0.15);
            pad.tap(B::INTERACT);
            assert!(pad.sim.sanctuary.active);
        }
        pad.sim.journey.progress.talents.mana = 100;
        pad.sim.place(location, 0.);
        pad.wait(0.4);
        let pos = pad.sim.player.pos;
        assert!(
            pad.sim.player.grounded() && pos.distance(location) < 1.,
            "{location:?} -> {pos:?}"
        );
        if i == 3 {
            assert_eq!(pad.sim.journey.progress.talents.points(), 4);
        } else {
            pad.sim.journey.progress.talents.mana = 10;
            pad.wait(0.1);
            assert_eq!(pad.sim.journey.progress.talents.mana, 60);
            pad.sim.journey.progress.talents.mana = 10;
            pad.wait(0.1);
            assert_eq!(pad.sim.journey.progress.talents.mana, 10);
        }
    }
}

#[test]
fn bond_extends_the_echo_and_barrage_adds_two_projectiles() {
    use slm_core::view::ActorKind;
    let mut g = Game::new(Default::default(), Default::default());
    let mut progress = slm_game::journey::Progress::default();
    let b = &mut progress.talents;
    b.dawn = true;
    b.monsoon = true;
    for t in [Echo, Bond, Volley, Barrage] {
        assert!(b.learn(t));
    }
    g.continue_from(CheckpointId::Shrine, progress, 0);
    g.debug_place(terrain::point(0., -134.), 0.);
    let tick = |g: &mut Game, pressed| {
        g.update(
            &slm_core::input::InputFrame {
                pressed,
                held: pressed,
                ..Default::default()
            },
            STEP,
        );
    };
    for _ in 0..15 {
        tick(&mut g, B::empty());
    }
    tick(&mut g, B::SPECIAL_A);
    for _ in 0..133 {
        tick(&mut g, B::empty());
    }
    assert!(g.view().hud.talents.companion > 19.);
    assert!(g.view().actors.iter().any(|a| a.kind == ActorKind::Echo));
    // A rising guardian cannot be hurt. Don't waste a volley on its entrance.
    let mut p = Pad::new(sim_with(
        terrain::point(0., -134.),
        0.,
        &[Encounter::Guardian],
    ));
    p.sim.journey.progress = progress;
    p.sim.enemies.wake(Encounter::Guardian, &mut p.sim.events);
    p.tap(B::SPECIAL_B);
    p.wait(1.8);
    assert_eq!(p.sim.journey.progress.talents.mana, 100);
    p.sim.combat.lock = Some(Encounter::Guardian.first_id());
    p.tap(B::SPECIAL_B);
    p.wait(1.7);
    let impacts = p
        .sim
        .events
        .iter()
        .filter(|e| {
            matches!(
                e,
                slm_core::events::GameEvent::BulletImpact {
                    surface: slm_core::events::SurfaceKind::Crystal,
                    ..
                }
            )
        })
        .count();
    assert_eq!(impacts, 5);
}
