//! Hooks for combat and the smaller systems of the level, driven straight on the simulation.

mod common;

use common::sim_with;
use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputFrame};
use slm_core::view::{ActorId, Motion};
use slm_game::STEP;
use slm_game::enemies::Encounter;
use slm_game::sim::Sim;
use slm_level::{DynamicId, terrain};

fn sim_at(feet: Vec3, yaw: f32) -> Sim {
    sim_with(feet, yaw, &[])
}

fn run(sim: &mut Sim, seconds: f32, held: Buttons, stick: Vec2) {
    for i in 0..(seconds / STEP).round() as u32 {
        sim.controls.frame(&InputFrame {
            held,
            pressed: if i == 0 { held } else { Buttons::empty() },
            move_axis: stick,
            ..Default::default()
        });
        sim.step();
    }
}

fn motion(sim: &Sim) -> Motion {
    sim.player.view(Vec3::NEG_Z).body.motion
}

/// Silver in front of a guardian that is awake, `distance` metres away.
fn guardian_at(distance: f32) -> (Sim, ActorId) {
    let spot = terrain::point(0.0, -134.0);
    let mut sim = sim_with(spot, 0.0, &[Encounter::Guardian]);
    sim.enemies.wake(Encounter::Guardian, &mut sim.events);
    let id = Encounter::Guardian.first_id();
    sim.enemies.get_mut(id).unwrap().pos = terrain::point(0.0, spot.z - distance);
    run(&mut sim, 1.8, Buttons::empty(), Vec2::ZERO);
    (sim, id)
}

#[test]
fn she_can_be_reeled_to_a_moving_enemy() {
    let (mut sim, id) = guardian_at(13.0);
    run(&mut sim, 0.1, Buttons::GRAPPLE, Vec2::ZERO);
    let from = sim.enemies.get(id).unwrap().pos;
    let mut zipped = false;
    for _ in 0..180 {
        run(&mut sim, STEP, Buttons::empty(), Vec2::ZERO);
        zipped |= motion(&sim) == Motion::Zip;
        if zipped && motion(&sim) != Motion::Zip {
            break;
        }
    }
    let enemy = sim.enemies.get(id).unwrap().pos;
    let gap = sim.player.pos.distance(enemy);
    assert!(zipped && enemy.distance(from) > 0.3, "{enemy} {from}");
    assert!(
        (0.9..3.0).contains(&gap),
        "ends within reach of the sword, not inside: {gap}"
    );
}

#[test]
fn a_target_that_dies_lets_go() {
    for before in [0.04, 0.2, 0.5] {
        let (mut sim, _) = guardian_at(13.0);
        run(&mut sim, before, Buttons::GRAPPLE, Vec2::ZERO);
        assert!(!sim.player.grapple.is_idle(), "the beam was thrown");
        sim.enemies.remove(Encounter::Guardian, &mut sim.physics);
        run(&mut sim, 1.5, Buttons::empty(), Vec2::ZERO);
        assert!(sim.player.grapple.is_idle() && sim.player.grounded());
        assert_eq!(motion(&sim), Motion::Ground);
        assert!(
            sim.player.grapple.results.is_empty(),
            "no hit on a target that is gone"
        );
    }
}

/// From below, from the sides and almost straight under it, the last hook never drags her through
/// the balcony or its columns.
#[test]
fn zips_go_around_things() {
    let hook = slm_level::layout().grapples[3].position;
    let mut zips = 0;
    for x in [-14.0, -9.0, -4.0, 0.0, 3.0, 10.0, 15.0] {
        for (y, z) in [(4.5, -314.0), (-2.0, -322.0), (0.0, -327.0), (8.0, -330.0)] {
            let feet = Vec3::new(x, y, z);
            let to = hook - feet;
            let mut sim = sim_at(feet, (-to.x).atan2(-to.z));
            sim.place(feet, (-to.x).atan2(-to.z));
            sim.camera.look(0.0, 0.7);
            run(&mut sim, 0.12, Buttons::GRAPPLE, Vec2::ZERO);
            for _ in 0..240 {
                sim.step();
                if motion(&sim) == Motion::Zip {
                    zips += 1;
                    let center = sim.player.pos + Vec3::Y * 0.63;
                    let body = rapier3d::prelude::Ball::new(0.2);
                    let solid = slm_game::physics::group::WALKABLE;
                    assert!(
                        !sim.physics.overlaps(&body, center, solid),
                        "from {feet} at {}",
                        sim.player.pos
                    );
                }
            }
        }
    }
    assert!(zips > 1000, "{zips}");
}

#[test]
fn lock_on_keeps_the_target_in_the_picture() {
    let (mut sim, id) = guardian_at(9.0);
    run(&mut sim, STEP, Buttons::LOCK_ON, Vec2::ZERO);
    assert_eq!(sim.combat.lock, Some(id));
    // Circling around it does not lose it.
    for _ in 0..240 {
        run(&mut sim, STEP, Buttons::empty(), Vec2::X);
        if !matches!(motion(&sim), Motion::Ground) {
            break;
        }
        let view = sim.camera.view(&sim.physics, 1.0);
        let target = sim.enemies.get(id).unwrap().center();
        let toward = (target - view.position).normalize();
        assert!((view.rotation * Vec3::NEG_Z).dot(toward) > 0.9);
    }
    run(&mut sim, STEP, Buttons::LOCK_ON, Vec2::ZERO);
    assert_eq!(sim.combat.lock, None);
}

#[test]
fn tall_grass_hides_only_who_crouches() {
    let patch = slm_level::layout().tall_grass[0];
    let (x, z) = (patch.center.x, patch.center.y);
    let mut sim = sim_at(Vec3::new(x, slm_level::terrain::height(x, z), z), 0.0);
    run(&mut sim, 0.5, Buttons::empty(), Vec2::Y);
    assert_eq!(sim.player.cover, 0.0);
    assert!(
        sim.events
            .iter()
            .any(|e| matches!(e, GameEvent::GrassRustle { .. }))
    );
    run(&mut sim, 0.6, Buttons::CROUCH, Vec2::ZERO);
    assert!(sim.player.cover > 0.9 && sim.atmosphere.grass_hidden > 0.8);
}

#[test]
fn the_waterfall_soaks_and_the_wind_dries() {
    let fall = slm_level::layout().waterfall;
    let mut sim = sim_at(fall.bottom + Vec3::Y * 0.2, 0.0);
    run(&mut sim, 1.5, Buttons::empty(), Vec2::ZERO);
    assert!(sim.player.wetness > 0.8, "{}", sim.player.wetness);
    sim.place(Vec3::new(0.0, 4.0, -212.0), 0.0);
    let soaked = sim.player.wetness;
    run(&mut sim, 10.0, Buttons::empty(), Vec2::ZERO);
    let later = sim.player.wetness;
    assert!(later < soaked - 0.1 && later > 0.4, "{soaked} -> {later}");
}

#[test]
fn shaking_follows_the_setting() {
    let shake = |scale: f32| {
        let settings = slm_core::settings::GameplaySettings {
            camera_shake: scale,
            ..Default::default()
        };
        let mut sim = Sim::new(settings, Default::default());
        sim.place(Vec3::new(0.0, 4.0, -212.0), 0.0);
        run(&mut sim, 1.0, Buttons::empty(), Vec2::ZERO);
        let calm = sim.camera.view(&sim.physics, 1.0).rotation;
        sim.camera.on_event(&GameEvent::Quake {
            strength: 0.8,
            seconds: 0.6,
        });
        let mut most = 0.0f32;
        for _ in 0..60 {
            sim.step();
            most = most.max(
                sim.camera
                    .view(&sim.physics, 1.0)
                    .rotation
                    .angle_between(calm),
            );
        }
        most
    };
    assert!(shake(0.0) < 1e-3, "{}", shake(0.0));
    assert!(shake(1.0) > 0.004);
}

#[test]
fn barriers_block_until_they_are_lowered() {
    let mut sim = sim_at(Vec3::new(0.0, 4.0, -224.0), 0.0);
    assert!(sim.level.barrier_is_up(DynamicId::ArenaExit));
    run(&mut sim, 2.0, Buttons::empty(), Vec2::Y);
    assert!(sim.player.pos.z > -229.2, "stopped at {}", sim.player.pos.z);
    sim.level
        .set_barrier(DynamicId::ArenaExit, false, &mut sim.events);
    run(&mut sim, 1.5, Buttons::empty(), Vec2::Y);
    assert!(sim.player.pos.z < -231.0, "walked to {}", sim.player.pos.z);
}

#[test]
fn slabs_warn_before_they_fall() {
    // Stepped on during the escape: about 0.9 s of shaking, then it is gone from under her.
    let mut sim = sim_at(Vec3::new(0.0, 4.0, -246.0), 0.0);
    run(&mut sim, 1.0, Buttons::empty(), Vec2::ZERO);
    assert!(sim.level.slab_is_firm(1), "nothing falls before the escape");
    sim.level.start_escape(&mut sim.events);
    run(&mut sim, 0.8, Buttons::empty(), Vec2::ZERO);
    assert!(sim.player.grounded() && !sim.level.slab_is_firm(1));
    run(&mut sim, 0.6, Buttons::empty(), Vec2::ZERO);
    assert!(!sim.player.grounded());
    // The director can drop any other one.
    assert!(sim.level.slab_is_firm(6));
    sim.level.loosen_slab(6, 0.3);
    run(&mut sim, 0.4, Buttons::empty(), Vec2::ZERO);
    assert!(
        sim.events
            .iter()
            .any(|e| matches!(e, GameEvent::Collapse { pos, .. } if pos.z < -279.0))
    );
}
