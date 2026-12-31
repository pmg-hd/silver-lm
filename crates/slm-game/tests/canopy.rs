mod common;
use glam::Vec3;
use slm_core::{
    input::{Buttons, InputFrame},
    view::CombatStyle,
};
use slm_game::{
    combat::shots::Bullet,
    enemies::{Encounter, Status},
    sim::Sim,
};
use slm_level::{CheckpointId, canopy::*};

const GROUP: Encounter = Encounter::Canopy;

// Exercise the damage, reload and encounter logic without depending on
// a particular player's dodge timing. The traversal tests cover the gaps.
#[test]
fn every_court_can_be_won_with_weapon_inputs() {
    let mut pad = common::Pad::new(start());
    pad.sim.debug.immortal = true;
    for (room, spawn) in REST.iter().enumerate().take(6).skip(1) {
        go(&mut pad.sim, *spawn);
        assert_eq!(pad.sim.sanctuary.room, room);
        if room == 4 {
            continue;
        }
        let mut saw_salvo = false;
        for tick in 0..120 * 95 {
            if pad.sim.enemies.status(GROUP) == Status::Defeated {
                break;
            }
            pad.look_at_enemies();
            let mut held = Buttons::FIRE | Buttons::AIM;
            if tick == 0 && pad.sim.player.style != CombatStyle::Pistols {
                held |= Buttons::PISTOLS;
            }
            pad.step(held, glam::Vec2::ZERO);
            saw_salvo |= pad
                .sim
                .combat
                .bullets
                .iter()
                .any(|b| b.hostile && b.velocity.y < -14.);
            pad.sim.events.clear();
        }
        assert_eq!(
            pad.sim.enemies.status(GROUP),
            Status::Defeated,
            "court {room}"
        );
        if room == 5 {
            assert!(saw_salvo);
        }
        if room == 1 {
            for bell in [BELLS[0], BELLS[2]] {
                for tick in 0..82 {
                    use slm_core::math::{flat, wrap_angle, yaw_of};
                    let view = pad.sim.camera.direction();
                    let to = bell - view.eye;
                    pad.sim.camera.look(
                        -wrap_angle(yaw_of(to) - view.yaw),
                        (to.y / flat(to).length()).atan() - view.pitch,
                    );
                    pad.step(
                        if tick > 40 && tick <= 56 {
                            Buttons::AIM | Buttons::FIRE
                        } else {
                            Buttons::AIM
                        },
                        glam::Vec2::ZERO,
                    );
                }
            }
            assert!(pad.sim.level.rain_hooks[0]);
        }
        if room == 3 {
            for i in SONG {
                go(&mut pad.sim, ALTARS[i] + Vec3::Z * 1.4);
                use_here(&mut pad.sim);
            }
        }
    }
}

#[test]
fn terrace_jumps_at_running_speed() {
    let mut s = start();
    for index in [0, 1, 2, 6, 7] {
        let (p, r) = PADS[index];
        let (goal, _) = PADS[index + 1];
        let dir = slm_core::math::flat(goal - p).normalize();
        s.place(p - dir * 0.65, slm_core::math::yaw_of(dir));
        step(&mut s, Buttons::empty(), 9);
        let mut jumped = false;
        for _ in 0..280 {
            let mut held = Buttons::SPRINT;
            if !jumped && (s.player.pos - p).dot(dir) > r - 0.54 {
                held |= Buttons::JUMP;
                jumped = true;
            }
            s.controls.frame(&InputFrame {
                held,
                move_axis: glam::Vec2::Y,
                ..Default::default()
            });
            s.step();
            if s.player.grounded() && (s.player.pos.y - goal.y).abs() < 0.08 {
                break;
            }
        }
        assert!(
            jumped && s.player.grounded() && (s.player.pos.y - goal.y).abs() < 0.08,
            "terrace {index} at {:?} to {goal:?}",
            s.player.pos
        );
    }
}

#[test]
fn grapple_crossings_use_real_motion() {
    let mut s = start();
    go(&mut s, REST[1]);
    clear(&mut s);
    for bell in [BELLS[0], BELLS[2]] {
        assert!(
            s.sanctuary
                .shot(bell - Vec3::Z * 2., bell + Vec3::Z * 2., &mut s.events)
        );
    }
    go(&mut s, COURT);
    s.camera.look(0., 0.46);
    step(&mut s, Buttons::empty(), 16);
    step(&mut s, Buttons::GRAPPLE, 200);
    assert_eq!(
        s.sanctuary.room, 2,
        "first pull {:?} {:?}",
        s.player.pos, s.player.state
    );
    clear(&mut s);
    go(&mut s, NEST);
    let mut swung = false;
    for i in 0..520 {
        let b = if i < 49 {
            Buttons::SPRINT
        } else if i < 70 {
            Buttons::JUMP
        } else {
            Buttons::GRAPPLE
        };
        if i == 60 {
            s.camera.look(0., 0.58);
        }
        s.controls.frame(&InputFrame {
            held: b,
            move_axis: glam::Vec2::Y,
            ..Default::default()
        });
        s.step();
        swung |= matches!(s.player.state, slm_game::player::State::Swing(_));
        if s.sanctuary.room == 3 {
            break;
        }
    }
    assert!(
        swung && s.sanctuary.room == 3,
        "swing {swung} {:?} {:?}",
        s.player.pos,
        s.player.state
    );
    clear(&mut s);
    for i in SONG {
        go(&mut s, ALTARS[i] + Vec3::Z * 1.4);
        use_here(&mut s);
    }
    s.place(WELL + Vec3::X * 5., -std::f32::consts::FRAC_PI_2);
    s.camera.look(0., 0.53);
    step(&mut s, Buttons::empty(), 16);
    step(&mut s, Buttons::GRAPPLE, 220);
    assert_eq!(
        s.sanctuary.room, 4,
        "second pull {:?} {:?}",
        s.player.pos, s.player.state
    );
}
fn step(s: &mut Sim, b: Buttons, n: usize) {
    s.controls.frame(&InputFrame {
        pressed: b,
        held: b,
        ..Default::default()
    });
    for _ in 0..n {
        s.step();
        s.events.clear();
    }
}
fn use_here(s: &mut Sim) {
    step(s, Buttons::INTERACT, 1);
    step(s, Buttons::empty(), 8);
}
fn go(s: &mut Sim, p: Vec3) {
    s.place(p, 0.);
    step(s, Buttons::empty(), 9);
    assert!(s.player.grounded(), "{:?} instead of {p:?}", s.player.pos);
}
fn start() -> Sim {
    let mut s = Sim::new(Default::default(), Default::default());
    s.teleport(CheckpointId::Aurelia);
    go(&mut s, FERRY + Vec3::Z);
    use_here(&mut s);
    assert!(s.sanctuary.active);
    assert!(s.player.pos.distance(DOCK) < 0.2);
    s
}
fn clear(s: &mut Sim) {
    assert!(s.enemies.alive(GROUP) > 0);
    s.enemies.skip(GROUP, &mut s.physics);
    step(s, Buttons::empty(), 4);
}
#[test]
fn crossing_locks_relic_and_cable() {
    let mut s = start();
    go(&mut s, REST[1]);
    assert_eq!(s.enemies.alive(GROUP), 5);
    clear(&mut s);
    assert_eq!(s.level.rain_hooks, [false; 3]);
    for bell in [BELLS[0], BELLS[2]] {
        let from = s.player.center();
        s.combat
            .bullets
            .push(Bullet::from_silver(from, (bell - from).normalize(), None));
        step(&mut s, Buttons::empty(), 55);
    }
    assert_eq!(s.level.rain_hooks, [true, false, false]);
    go(&mut s, REST[2]);
    clear(&mut s);
    assert_eq!(s.level.rain_hooks, [true, true, false]);
    go(&mut s, REST[3]);
    clear(&mut s);
    for i in [0, 1, 2, 0, 1] {
        assert!(!s.level.rain_hooks[2]);
        go(&mut s, ALTARS[i] + Vec3::Z * 1.4);
        use_here(&mut s);
    }
    assert!(s.level.rain_hooks[2]);
    go(&mut s, REST[4]);
    go(&mut s, REST[5]);
    assert_eq!(s.enemies.status(GROUP), Status::Fighting);
    s.restart_checkpoint();
    step(&mut s, Buttons::empty(), 10);
    assert_eq!(s.enemies.status(GROUP), Status::Fighting);
    clear(&mut s);
    go(&mut s, RELIC);
    use_here(&mut s);
    assert!(s.journey.progress.rain_seed);
    go(&mut s, EXIT);
    use_here(&mut s);
    step(&mut s, Buttons::empty(), 240);
    assert!(s.sanctuary.riding.is_some() && s.player.vel.z > 9.);
    for _ in 0..290 {
        step(&mut s, Buttons::empty(), 1);
        assert_eq!(s.rescue.fade(), 0., "rescue during the cable descent");
    }
    assert!(s.player.pos.distance(LAND) < 0.2, "{:?}", s.player.pos);
    use_here(&mut s);
    assert!(!s.sanctuary.active && s.player.pos.distance(FERRY) < 2.);
    assert!(s.journey.progress.rain_seed);
}

#[test]
fn fists_behind_an_unaware_guard_leave_a_body() {
    let mut s = start();
    go(&mut s, REST[1]);
    let id = GROUP.first_id() + 10;
    s.enemies.keep_only(GROUP, id, &mut s.physics);
    s.player.style = CombatStyle::Unarmed;
    let guard = s.enemies.get(id).unwrap();
    let p = guard.pos - guard.facing() * 1.15;
    go(&mut s, p);
    use_here(&mut s);
    step(&mut s, Buttons::empty(), 400);
    let guard = s.enemies.get(id).unwrap();
    assert!(
        guard.unconscious && !guard.alive() && guard.health > 0.,
        "{:?} {:?}",
        s.player.state,
        guard.act
    );
}

#[test]
fn a_patrol_can_find_and_revive_a_comrade_after_the_fact() {
    let mut s = start();
    go(&mut s, REST[1]);
    let id = GROUP.first_id() + 10;
    let p = s.enemies.get(id).unwrap().pos;
    for i in 1..5 {
        s.enemies.get_mut(id + i).unwrap().distracted = true;
    }
    s.player.style = CombatStyle::Unarmed;
    go(&mut s, p + Vec3::Z * 1.15);
    use_here(&mut s);
    step(&mut s, Buttons::empty(), 180);
    assert!(s.enemies.get(id).unwrap().unconscious);
    s.place(DOCK, 0.);
    let partner = s.enemies.get_mut(id + 1).unwrap();
    partner.pos = p + Vec3::Z * 1.45;
    partner.yaw = 0.;
    partner.distracted = false;
    step(&mut s, Buttons::empty(), 45);
    assert!(s.enemies.get(id + 1).unwrap().alert);
    step(&mut s, Buttons::empty(), 335);
    let guard = s.enemies.get(id).unwrap();
    assert!(!guard.unconscious && guard.alive() && guard.health < guard.max_health());
}

#[test]
fn a_guard_facing_silver_cannot_be_knocked_out() {
    let mut s = start();
    go(&mut s, REST[1]);
    let id = GROUP.first_id() + 10;
    s.enemies.keep_only(GROUP, id, &mut s.physics);
    let p = s.enemies.get(id).unwrap().pos;
    s.player.style = CombatStyle::Unarmed;
    s.place(p - Vec3::Z * 1.2, std::f32::consts::PI);
    step(&mut s, Buttons::empty(), 5);
    use_here(&mut s);
    step(&mut s, Buttons::empty(), 135);
    assert!(!s.enemies.get(id).unwrap().unconscious);
}
