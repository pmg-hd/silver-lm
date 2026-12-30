//! Aurelia's canal is a continuous route, with a way back to the street in each reach.
use glam::{Vec2, Vec3};
use slm_core::input::{Buttons, InputFrame};
use slm_core::math::yaw_forward;
use slm_game::{STEP, player::State, sim::Sim};
use slm_level::{
    CheckpointId,
    aurelia::{CANAL, CANAL_BED, GATE, LANDINGS, Y},
};

fn town() -> Sim {
    let mut sim = Sim::new(Default::default(), Default::default());
    sim.teleport(CheckpointId::Aurelia);
    sim
}

fn steer(sim: &mut Sim, dir: Vec3, held: Buttons) {
    let forward = yaw_forward(sim.camera.direction().yaw);
    let right = forward.cross(Vec3::Y);
    sim.controls.frame(&InputFrame {
        move_axis: Vec2::new(dir.dot(right), dir.dot(forward)),
        held,
        ..Default::default()
    });
    sim.step();
    assert!(
        !sim.rescue.active(),
        "unexpected rescue at {:?}",
        sim.player.pos
    );
}

#[test]
fn all_three_water_stairs_allow_entry_and_exit_without_jumping() {
    let mut s = town();
    for (bank, z) in LANDINGS {
        let toward = (CANAL.center.x - bank).signum();
        let walk = Vec3::X * toward * 0.55;
        s.place(Vec3::new(bank - toward * 0.65, Y, z), 0.);
        for _ in 0..(3.0 / STEP) as usize {
            steer(&mut s, walk, Buttons::empty());
            if matches!(s.player.state, State::Swim) {
                break;
            }
        }
        assert!(
            matches!(s.player.state, State::Swim),
            "entry at z={z}: {:?}",
            s.player.pos
        );
        for _ in 0..(4.0 / STEP) as usize {
            steer(&mut s, -walk, Buttons::empty());
            if (s.player.pos.x - bank) * toward < -0.5 {
                break;
            }
        }
        assert!(
            (s.player.pos.x - bank) * toward < -0.5,
            "exit at z={z}: {:?}",
            s.player.pos
        );
        assert!(s.player.grounded() && (s.player.pos.y - Y).abs() < 0.06);
    }
}

#[test]
fn swim_under_both_bridges_and_dive_back_to_the_closed_lock() {
    let mut s = town();
    s.place(Vec3::new(CANAL.center.x, CANAL.level - 1.42, -700.), 0.);
    for _ in 0..(12. / STEP) as usize {
        steer(&mut s, Vec3::NEG_Z, Buttons::empty());
        assert!(
            matches!(s.player.state, State::Swim),
            "surface crossing at {:?}",
            s.player.pos
        );
        // The following camera must fit above the water as well as her head.
        if s.player.pos.z < -704. {
            assert!(
                s.camera.eye().y > CANAL.level,
                "camera dipped at {:?}",
                s.player.pos
            );
        }
        if s.player.pos.z < -729. {
            break;
        }
    }
    assert!(s.player.pos.z < -729., "blocked at {:?}", s.player.pos);
    for _ in 0..(15. / STEP) as usize {
        steer(&mut s, Vec3::Z, Buttons::CROUCH);
        assert!(matches!(s.player.state, State::Dive { .. }));
        assert!(s.player.pos.y >= CANAL_BED - s.player.stance.lift - 0.01);
        if s.player.pos.z > GATE - 0.8 {
            break;
        }
    }
    for _ in 0..60 {
        steer(&mut s, Vec3::Z, Buttons::CROUCH);
    }
    assert!(
        (GATE - 0.8..GATE).contains(&s.player.pos.z),
        "sluice at {:?}",
        s.player.pos
    );
    let clearance = s.player.pos.y + s.player.stance.lift - CANAL_BED;
    assert!(
        (0.0..0.06).contains(&clearance),
        "dive should stop at the bed"
    );
}

#[test]
fn both_cross_streets_stay_walkable() {
    let mut s = town();
    for z in [-708., -723.] {
        s.place(Vec3::new(-14., Y, z), 0.);
        for _ in 0..(2. / STEP) as usize {
            steer(&mut s, Vec3::X, Buttons::empty());
            assert!((s.player.pos.y - Y).abs() < 0.05);
            if s.player.pos.x > -6. {
                break;
            }
        }
        assert!(
            s.player.pos.x > -6.,
            "foot route blocked at {:?}",
            s.player.pos
        );
    }
}
