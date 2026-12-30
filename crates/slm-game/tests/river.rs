//! Follow the water from the aqueduct to Aurelia using normal movement.
mod common;

use common::Pad;
use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{yaw_forward, yaw_of};
use slm_game::STEP;
use slm_game::player::{State, depth_at};
use slm_game::sim::Sim;
use slm_level::{CheckpointId, river};

fn start(at: Vec3, dir: Vec3) -> Pad {
    let mut sim = Sim::new(Default::default(), Default::default());
    sim.teleport(CheckpointId::Aqueduct);
    sim.place(at, yaw_of(dir));
    sim.events.clear();
    Pad::new(sim)
}

fn travel(pad: &mut Pad, dir: Vec3, seconds: f32) {
    for _ in 0..(seconds / STEP).round() as usize {
        let yaw = pad.sim.camera.direction().yaw;
        let forward = yaw_forward(yaw);
        let right = yaw_forward(yaw - std::f32::consts::FRAC_PI_2);
        pad.step(
            Buttons::empty(),
            Vec2::new(right.dot(dir), forward.dot(dir)),
        );
        assert!(
            !pad.sim.rescue.active(),
            "rescued at {}",
            pad.sim.player.pos
        );
    }
}

#[test]
fn the_aqueduct_has_a_swimmable_channel_between_its_piers() {
    // A real fall into deep water should surface again without a checkpoint warp.
    let mut pad = start(Vec3::new(-7., -8., -397.), Vec3::X);
    pad.wait(3.0);
    assert!(
        pad.sim
            .events
            .iter()
            .any(|e| matches!(e, GameEvent::WaterEnter { .. }))
    );
    assert!(
        !pad.sim
            .events
            .iter()
            .any(|e| matches!(e, GameEvent::PlayerRespawn { .. }))
    );
    assert!(
        matches!(pad.sim.player.state, State::Swim),
        "{:?}",
        pad.sim.player.state
    );
    travel(&mut pad, Vec3::X, 5.);
    assert!(pad.sim.player.pos.x > 6., "{}", pad.sim.player.pos);
    let mut pier = start(Vec3::new(-7., -28.4, -404.), Vec3::X);
    travel(&mut pier, Vec3::X, 3.);
    assert!(pier.sim.player.pos.x < -3.2);
}

#[test]
fn both_banks_have_walkable_exits() {
    for z in [-454., -530., -578., -634.] {
        for side in [-1., 1.] {
            let inland = Vec3::X * -side;
            let mut pad = start(Vec3::new(36. * side, -28.4, z), inland);
            travel(&mut pad, inland, 5.);
            let p = pad.sim.player.pos;
            assert!(
                p.x.abs() < 24. && p.y > river::RIVER.level && pad.sim.player.grounded(),
                "shore at {z}, side {side}, {p}, {:?}",
                pad.sim.player.state
            );
        }
    }
}

#[test]
fn swim_under_the_south_bridge_and_walk_up_to_the_road() {
    let mut pad = start(Vec3::new(0., -28.4, -693.), Vec3::Z);
    travel(&mut pad, Vec3::Z, 9.);
    assert!(pad.sim.player.pos.z > -666., "{}", pad.sim.player.pos);
    travel(&mut pad, Vec3::X, 4.);
    travel(&mut pad, Vec3::Z, 5.);
    let p = pad.sim.player.pos;
    assert!(p.y > river::RIVER.level && pad.sim.player.grounded(), "{p}");
}

#[test]
fn diving_stops_on_the_bed_and_the_gorge_stops_a_swimmer() {
    let mut pad = start(Vec3::new(38., -28.4, -540.), Vec3::X);
    pad.wait(0.4);
    pad.hold(Buttons::CROUCH, 1.3);
    assert!(pad.sim.player.submerged && pad.sim.player.oxygen < 1.);
    assert!(pad.sim.player.pos.y > river::BED - 1.);
    pad.hold(Buttons::JUMP, 1.);
    travel(&mut pad, Vec3::X, 4.);
    assert!(pad.sim.player.pos.x < river::HALF);
    assert!(depth_at(Vec3::new(0., -28., -365.)) < 0.);
}
