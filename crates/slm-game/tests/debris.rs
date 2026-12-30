//! Loose pieces: they obey physics, can be heard, and never get in anybody's way.

mod common;

use common::{Pad, clear_field, sim_with};
use glam::{Vec2, Vec3};
use slm_core::events::{GameEvent, SurfaceKind, Thing};
use slm_core::input::Buttons;
use slm_core::math::flat;
use slm_core::view::Piece;
use slm_game::level::{Crate, Place};
use slm_game::sim::Sim;

fn crates(sim: &mut Sim) -> Vec<Vec3> {
    let mut all: Vec<Vec3> = sim
        .world
        .query_mut::<(&Place, &Crate)>()
        .into_iter()
        .map(|(place, _)| place.position)
        .collect();
    all.sort_by(|a, b| a.x.total_cmp(&b.x));
    all
}

/// In front of the crate that stands alone, looking at it.
fn before_a_crate(distance: f32) -> Pad {
    let mut sim = clear_field();
    let crate_ = crates(&mut sim).into_iter()
        .find(|p| slm_level::terrain::inside(p.x, p.z))
        .expect("the isolated crate in the garden");
    let feet = slm_level::terrain::point(crate_.x, crate_.z + distance);
    Pad::new(sim_with(feet, 0.0, &[]))
}

fn cut_it_down(pad: &mut Pad) {
    pad.tap(Buttons::SWORD);
    let before = crates(&mut pad.sim).len();
    for _ in 0..4 {
        pad.tap(Buttons::LIGHT);
        pad.wait(0.45);
    }
    assert_eq!(crates(&mut pad.sim).len(), before - 1, "the crate stands");
}

#[test]
fn the_sword_takes_a_crate_apart() {
    let mut pad = before_a_crate(1.5);
    cut_it_down(&mut pad);
    assert_eq!(pad.count(|e| matches!(e, GameEvent::CrateBreak { .. })), 1);
    assert!(pad.sim.debris.len() >= 12, "{}", pad.sim.debris.len());
    pad.wait(4.0);
    let heard = pad.count(|e| {
        matches!(e, GameEvent::Impact { hit, .. }
            if matches!(hit.thing, Thing::Piece(_)) && hit.surface != SurfaceKind::Water)
    });
    assert!((4..120).contains(&heard), "{heard} impacts");
    // Everything has come to rest on the ground, none of it under it.
    for (piece, at, velocity) in pad.sim.debris.iter(&pad.sim.physics) {
        let floor = slm_level::terrain::height(at.x, at.z);
        assert!(at.y > floor - 0.05, "{piece:?} fell through at {at}");
        assert!(at.y < floor + 1.0, "{piece:?} floats at {at}");
        assert!(velocity.length() < 0.2, "{piece:?} still moves: {velocity}");
    }
}

#[test]
fn quarry_cargo_breaks_on_the_cutting_floor() {
    let mut sim = clear_field();
    let cargo = crates(&mut sim).into_iter().find(|p| p.z < slm_level::road::SLUICE).unwrap();
    let feet = slm_level::road::point(cargo.x, cargo.z + 1.5);
    let mut pad = Pad::new(sim_with(feet, 0., &[]));
    cut_it_down(&mut pad);
    assert_eq!(pad.count(|e| matches!(e, GameEvent::CrateBreak { .. })), 1);
}

#[test]
fn bullets_wear_a_crate_down() {
    let mut pad = before_a_crate(5.0);
    pad.tap(Buttons::PISTOLS);
    let standing = crates(&mut pad.sim).len();
    pad.hold(Buttons::AIM | Buttons::FIRE, 0.2);
    for _ in 0..30 {
        pad.step(Buttons::AIM | Buttons::FIRE, Vec2::ZERO);
        pad.hold(Buttons::AIM, 0.15);
    }
    assert_eq!(crates(&mut pad.sim).len(), standing - 1);
}

/// Walking through a broken crate is as quick as walking over the empty lawn.
#[test]
fn pieces_never_stop_silver() {
    let run = |break_it: bool| {
        let mut pad = before_a_crate(1.5);
        cut_it_down(&mut pad);
        if !break_it {
            pad.sim.debris.clear(&mut pad.sim.physics);
        }
        pad.wait(1.0);
        let from = pad.sim.player.pos;
        for _ in 0..120 {
            pad.step(Buttons::empty(), Vec2::Y);
        }
        flat(pad.sim.player.pos - from).length()
    };
    let (through, free) = (run(true), run(false));
    assert!((through - free).abs() < 1e-3, "{through} instead of {free}");
    assert!(free > 3.0);
}

#[test]
fn casings_land_beside_her_and_disappear() {
    let mut pad = Pad::new(sim_with(
        slm_level::layout().arena_center + Vec3::Z * 8.0,
        0.0,
        &[],
    ));
    pad.tap(Buttons::PISTOLS);
    for _ in 0..6 {
        pad.step(Buttons::AIM | Buttons::FIRE, Vec2::ZERO);
        pad.hold(Buttons::AIM, 0.25);
    }
    let casings = |pad: &Pad| {
        pad.sim
            .debris
            .iter(&pad.sim.physics)
            .filter(|(p, ..)| *p == Piece::Casing)
            .map(|(_, at, _)| at)
            .collect::<Vec<_>>()
    };
    pad.wait(1.5);
    let lying = casings(&pad);
    assert!(lying.len() >= 4, "{}", lying.len());
    for at in lying {
        assert!((at.y - 4.0).abs() < 0.06, "not on the floor: {at}");
        assert!(at.distance(pad.sim.player.pos) < 5.0, "{at}");
    }
    let clinks = pad.count(
        |e| matches!(e, GameEvent::Impact { hit, .. } if hit.thing == Thing::Piece(Piece::Casing)),
    );
    assert!(clinks >= 4, "{clinks}");
    pad.wait(22.0);
    assert!(casings(&pad).is_empty());
}

/// However much falls down, the number of bodies stays small and nothing lasts under the world.
#[test]
fn there_is_an_end_to_it() {
    let mut sim = clear_field();
    let pos = sim.player.pos + Vec3::Y * 3.0;
    for _ in 0..80 {
        sim.debris
            .react(&mut sim.physics, &[GameEvent::Collapse { pos, size: 5.0 }]);
        sim.step();
    }
    assert!(sim.debris.len() >= 100, "{}", sim.debris.len());
    for _ in 0..600 {
        sim.step();
    }
    assert!(sim.debris.len() <= 130, "{}", sim.debris.len());
    // At rest they cost nothing.
    let awake = sim.physics.world.active_bodies().count();
    assert!(awake < 20, "{awake} bodies never come to rest");
    for _ in 0..1500 {
        sim.step();
    }
    assert!(sim.debris.is_empty(), "{} are left", sim.debris.len());
}

/// Pieces of a crate scrape over the ground while they settle, and are silent afterwards.
#[test]
fn pieces_are_heard_until_they_rest() {
    let mut pad = before_a_crate(1.5);
    pad.tap(Buttons::SWORD);
    let mut heard = 0;
    let rubs = |pad: &Pad| {
        let mut out = Vec::new();
        pad.sim.debris.rubs(&pad.sim.physics, &mut out);
        out
    };
    for i in 0..600 {
        let cut = i < 240 && i % 54 < 4;
        let held = if cut {
            Buttons::LIGHT
        } else {
            Buttons::empty()
        };
        pad.step(held, Vec2::ZERO);
        let now = rubs(&pad);
        assert!(now.len() <= 4);
        for rub in &now {
            assert!(rub.velocity.length() > 0.2 && (0.0..=1.0).contains(&rub.slip));
            assert!(rub.pos.is_finite());
        }
        heard += usize::from(!now.is_empty());
    }
    println!("heard in {heard} steps");
    assert!(heard > 5, "heard in {heard} steps");
    assert!(rubs(&pad).is_empty());
}
