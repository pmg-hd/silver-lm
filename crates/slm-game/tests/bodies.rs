//! What a thrown body does to whatever it meets, and what that does to him: the table of section 5
//! of docs/COMBAT.md, row by row.

mod common;

use common::{Pad, sim_with};
use glam::{Vec2, Vec3};
use slm_core::events::{GameEvent, SurfaceKind, Thing};
use slm_core::input::Buttons;
use slm_core::math::{Rng, flat, yaw_forward};
use slm_core::view::{ActorId, Motion};
use slm_game::combat::{PlayerActs, tuning as t};
use slm_game::enemies::{Act, Encounter, Enemy, Lift, Source, Wound};
use slm_game::level::Crate;
use slm_game::scenario::Drill;
use slm_level::terrain;

const FIRST: ActorId = 100;

/// The hall with the soldiers of the drill, Silver out of the way at its entry.
fn hall() -> Pad {
    let mut sim = sim_with(slm_level::layout().arena_center, 0.0, &[]);
    sim.enter_arena(Drill::Throw);
    sim.debug.immortal = true;
    sim.step();
    sim.events.clear();
    Pad::new(sim)
}

fn center() -> Vec3 {
    slm_level::layout().arena_center
}

/// Puts somebody somewhere, on his feet.
fn stand(pad: &mut Pad, id: ActorId, at: Vec3) {
    let foe = pad.sim.enemies.get_mut(id).unwrap();
    foe.post(at, 0.0);
    foe.vel = Vec3::ZERO;
    // Off balance, so that he does not walk away.
    foe.act = Act::Reel { seconds: 9.0 };
}

/// Leaves only the first `n` soldiers in the hall, the rest are far from everything.
fn keep(pad: &mut Pad, n: u32) {
    for i in n..4 {
        let aside = center() + Vec3::new(-6.0 + 2.0 * i as f32, 0.0, 14.5);
        stand(pad, FIRST + i, aside);
    }
}

fn foe(pad: &Pad, id: ActorId) -> &Enemy {
    pad.sim.enemies.get(id).unwrap()
}

fn lost(pad: &Pad, id: ActorId) -> f32 {
    let foe = foe(pad, id);
    foe.max_health() - foe.health
}

fn impacts(pad: &Pad, on: SurfaceKind) -> usize {
    pad.count(|e| {
        matches!(e, GameEvent::Impact { hit, .. }
            if hit.thing == Thing::Trooper && hit.surface == on)
    })
}

fn hurl(pad: &mut Pad, id: ActorId, velocity: Vec3) {
    pad.sim.enemies.get_mut(id).unwrap().hurl(velocity, 7);
}

/// Steps until nobody flies any more.
fn settle(pad: &mut Pad) {
    pad.until(3.5, "everybody to come down", |sim| {
        !sim.enemies
            .iter()
            .any(|e| matches!(e.act, Act::Thrown { .. }))
    });
}

#[test]
fn a_light_foe_is_bowled_over_and_pays_as_much_as_the_thrown_one() {
    let mut pad = hall();
    keep(&mut pad, 2);
    let from = center();
    stand(&mut pad, FIRST, from);
    stand(&mut pad, FIRST + 1, from + Vec3::X * 3.0);
    hurl(&mut pad, FIRST, Vec3::new(11.0, 3.0, 0.0));
    pad.until(1.0, "the second to be hit", |sim| {
        matches!(
            sim.enemies.get(FIRST + 1).unwrap().act,
            Act::Thrown { depth: 1, .. }
        )
    });
    assert_eq!(lost(&pad, FIRST), t::BODY_ON_BODY);
    assert_eq!(lost(&pad, FIRST + 1), t::BODY_ON_BODY);
    let speed = flat(foe(&pad, FIRST).vel).length();
    assert!((4.4..5.2).contains(&speed), "{speed}");
    assert!(pad.acts.contains(PlayerActs::THROW_HIT));
    assert_eq!(impacts(&pad, SurfaceKind::Metal), 1);
    settle(&mut pad);
    for id in [FIRST, FIRST + 1] {
        assert!(
            matches!(foe(&pad, id).act, Act::Floored { seconds } if seconds == t::ENEMY_FLOORED)
        );
        assert_eq!(lost(&pad, id), t::BODY_ON_BODY + t::BODY_ON_FLOOR);
    }
    // And up again.
    pad.wait(t::ENEMY_FLOORED + 0.1);
    assert!(matches!(foe(&pad, FIRST).act, Act::Free | Act::Swing(_)));
}

#[test]
fn a_row_falls_at_most_three_deep_and_nobody_twice() {
    let mut pad = hall();
    for i in 0..4 {
        stand(
            &mut pad,
            FIRST + i,
            center() + Vec3::X * (-4.0 + 1.6 * i as f32),
        );
    }
    hurl(&mut pad, FIRST, Vec3::new(13.0, 2.5, 0.0));
    let mut deepest = 0;
    for _ in 0..240 {
        pad.wait(slm_game::STEP);
        for e in pad.sim.enemies.iter() {
            if let Act::Thrown { depth, .. } = e.act {
                deepest = deepest.max(depth);
            }
        }
    }
    assert!((2..=t::DOMINO).contains(&deepest), "{deepest}");
    for i in 0..4 {
        // Once hit, once hitting per victim and the floor: nobody is hit again by the same throw.
        assert!(lost(&pad, FIRST + i) < 48.0);
    }
}

#[test]
fn heavy_ones_only_reel_and_he_falls_at_their_feet() {
    let guardian = Encounter::Guardian;
    let feet = terrain::point(0.0, -134.0);
    let mut pad = Pad::new(sim_with(feet, 0.0, &[guardian, Encounter::Camp]));
    pad.sim.enemies.wake(guardian, &mut Vec::new());
    pad.wait(2.0);
    let big = guardian.first_id();
    let man = Encounter::Camp.first_id();
    let at = foe(&pad, big).pos;
    let from = terrain::point(at.x + 3.0, at.z);
    pad.sim.enemies.get_mut(man).unwrap().post(from, 0.0);
    let before = foe(&pad, big).stagger;
    let health = foe(&pad, man).health;
    hurl(&mut pad, man, Vec3::new(-11.0, 3.0, 0.0));
    pad.until(1.0, "the statue to reel", |sim| {
        matches!(sim.enemies.get(big).unwrap().act, Act::Reel { seconds } if seconds == t::RAMMED_TIME)
    });
    assert!((foe(&pad, big).stagger - before - t::RAMMED_STAGGER).abs() < 0.02);
    assert_eq!(foe(&pad, big).health, foe(&pad, big).max_health());
    assert_eq!(impacts(&pad, SurfaceKind::Stone), 1);
    settle(&mut pad);
    assert!(matches!(foe(&pad, man).act, Act::Floored { .. }));
    assert_eq!(health - foe(&pad, man).health, t::BODY_ON_HEAVY);
}

#[test]
fn crates_break_and_he_goes_on() {
    let mut pad = hall();
    keep(&mut pad, 1);
    let crates = |pad: &Pad| pad.sim.world.query::<&Crate>().iter().count();
    let before = crates(&pad);
    let at = pad
        .sim
        .world
        .query::<(&slm_game::level::Place, &Crate)>()
        .iter()
        .map(|(place, _)| place.position)
        .filter(|p| p.distance(center()) < 17.0)
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .expect("the arena has crates");
    let dir = flat(at - center()).normalize();
    stand(&mut pad, FIRST, (at - dir * 2.2).with_y(4.0));
    hurl(&mut pad, FIRST, dir * 11.0 + Vec3::Y * 2.5);
    pad.until(1.0, "the crate to break", |sim| {
        sim.events
            .iter()
            .any(|e| matches!(e, GameEvent::CrateBreak { .. }))
    });
    assert_eq!(crates(&pad), before - 1);
    assert_eq!(lost(&pad, FIRST), t::BODY_ON_CRATE);
    let speed = flat(foe(&pad, FIRST).vel).dot(dir);
    assert!((speed - 11.0 * t::CRATE_SLOWED).abs() < 0.2, "{speed}");
    assert!(matches!(foe(&pad, FIRST).act, Act::Thrown { .. }));
}

/// The first one breaks it, and the second meets a crate that is no longer there.
#[test]
fn two_men_through_one_crate_in_the_same_step() {
    let mut pad = hall();
    keep(&mut pad, 2);
    let at = pad
        .sim
        .world
        .query::<(&slm_game::level::Place, &Crate)>()
        .iter()
        .map(|(place, _)| place.position)
        .filter(|p| p.distance(center()) < 17.0)
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .expect("the arena has crates");
    let dir = flat(at - center()).normalize();
    for (id, side) in [(FIRST, dir), (FIRST + 1, -dir)] {
        stand(&mut pad, id, (at - side * 2.0).with_y(4.0));
        hurl(&mut pad, id, side * 11.0 + Vec3::Y * 2.5);
    }
    let mut broken = 0;
    for _ in 0..60 {
        pad.step(Buttons::empty(), Vec2::ZERO);
        broken += pad.count(|e| matches!(e, GameEvent::CrateBreak { .. }));
        pad.sim.events.clear();
    }
    assert_eq!(broken, 1);
}

#[test]
fn a_wall_hurts_most_and_only_once() {
    let mut pad = hall();
    keep(&mut pad, 1);
    // Between two columns, at the wall of the hall.
    let from = center() + Vec3::X * 12.5;
    stand(&mut pad, FIRST, from);
    hurl(&mut pad, FIRST, Vec3::new(13.0, 4.5, 0.0));
    settle(&mut pad);
    let man = foe(&pad, FIRST);
    assert_eq!(lost(&pad, FIRST), t::BODY_ON_WALL);
    assert!(matches!(man.act, Act::Floored { .. }));
    // The wall, and the floor when he has slid down.
    assert_eq!(impacts(&pad, SurfaceKind::Stone), 2);
    assert!(flat(man.pos - center()).length() < 17.0);

    // Slower than that he only bumps into it.
    let mut pad = hall();
    keep(&mut pad, 1);
    stand(&mut pad, FIRST, center() + Vec3::X * 15.6);
    hurl(&mut pad, FIRST, Vec3::new(4.0, 2.0, 0.0));
    settle(&mut pad);
    assert_eq!(lost(&pad, FIRST), t::BODY_ON_FLOOR);
}

#[test]
fn the_floor_is_cheap_and_he_slides_to_a_stop() {
    let mut pad = hall();
    keep(&mut pad, 1);
    stand(&mut pad, FIRST, center() - Vec3::X * 6.0);
    hurl(&mut pad, FIRST, Vec3::new(8.0, 3.0, 0.0));
    settle(&mut pad);
    let landed = foe(&pad, FIRST).pos;
    assert_eq!(lost(&pad, FIRST), t::BODY_ON_FLOOR);
    pad.wait(0.8);
    let slid = foe(&pad, FIRST).pos.distance(landed);
    assert!((0.2..1.2).contains(&slid), "{slid}");
}

#[test]
fn the_void_and_the_lake_kill_within_three_seconds() {
    let man = Encounter::Camp.first_id();
    let feet = terrain::point(0.0, -134.0);
    // Beside the bridge, and into the middle of the lake.
    for (from, velocity) in [
        (Vec3::new(9.0, 0.5, -38.0), Vec3::new(9.0, 2.0, 0.0)),
        (
            Vec3::new(
                terrain::LAKE_CENTER.x,
                terrain::LAKE_LEVEL + 1.0,
                terrain::LAKE_CENTER.y,
            ),
            Vec3::new(1.0, 2.0, 0.0),
        ),
    ] {
        let mut pad = Pad::new(sim_with(feet, 0.0, &[Encounter::Camp]));
        pad.sim.enemies.get_mut(man).unwrap().post(from, 0.0);
        hurl(&mut pad, man, velocity);
        pad.wait(3.0);
        let man = foe(&pad, man);
        assert!(!man.alive(), "{} {:?}", man.pos, man.act);
    }
}

#[test]
fn bodies_stay_in_the_hall_whatever_the_throw() {
    let mut pad = hall();
    let mut rng = Rng::new(3);
    let layout = slm_level::layout();
    for round in 0..60u32 {
        let id = FIRST + round % 4;
        let Some(e) = pad.sim.enemies.get_mut(id).filter(|e| e.alive()) else {
            continue;
        };
        e.health = e.max_health();
        let turn = rng.range(0.0, std::f32::consts::TAU);
        let dir = yaw_forward(turn);
        e.hurl(
            dir * rng.range(6.0, 14.0) + Vec3::Y * rng.range(1.0, 5.0),
            100 + round,
        );
        settle(&mut pad);
        for e in pad.sim.enemies.iter() {
            let out = flat(e.pos - layout.arena_center).length();
            assert!(out < layout.arena_radius && e.pos.y > 3.5, "{}", e.pos);
        }
    }
}

#[test]
fn whoever_flies_is_no_target_and_no_obstacle() {
    let mut pad = hall();
    keep(&mut pad, 1);
    stand(&mut pad, FIRST, center());
    hurl(&mut pad, FIRST, Vec3::new(0.0, 6.0, 0.0));
    pad.wait(0.1);
    assert!(foe(&pad, FIRST).hook().is_none());
    let foes = slm_game::combat::aim::foes(&pad.sim.enemies, None);
    assert!(foes.iter().all(|f| f.id != FIRST));
    let man = foe(&pad, FIRST);
    let solid = pad.sim.physics.overlaps(
        &man.stance().capsule(),
        man.pos + man.stance().center(),
        slm_game::physics::group::BODY,
    );
    assert!(!solid);
    let wound = cut(10.0, Vec3::X);
    let man = pad.sim.enemies.get_mut(FIRST).unwrap();
    assert_eq!(
        man.take(&wound, &mut Vec::new()),
        slm_game::enemies::Effect::None
    );
}

fn cut(damage: f32, dir: Vec3) -> Wound {
    Wound {
        source: Source::Blade,
        damage,
        stagger: 0.1,
        dir,
        push: 1.6,
        lift: Lift::None,
        point: Vec3::ZERO,
    }
}

#[test]
fn a_cut_leaves_him_on_the_floor_and_catches_him_on_the_beam() {
    let mut pad = hall();
    keep(&mut pad, 1);
    stand(&mut pad, FIRST, center());
    let man = pad.sim.enemies.get_mut(FIRST).unwrap();
    man.act = Act::Floored { seconds: 1.5 };
    man.take(&cut(10.0, Vec3::X), &mut Vec::new());
    assert!(man.is_floored());
    assert!((man.max_health() - man.health - 7.0).abs() < 1e-3);

    man.act = Act::Free;
    man.haul(center() + Vec3::X * 5.0, &mut Vec::new());
    pad.wait(0.12);
    let man = pad.sim.enemies.get_mut(FIRST).unwrap();
    assert!(matches!(man.act, Act::Hauled { .. }));
    man.take(&cut(10.0, Vec3::X), &mut Vec::new());
    assert!(man.is_juggled());
}

#[test]
fn whoever_dies_in_flight_flies_on_and_never_stands_up_to_fall() {
    let mut pad = hall();
    keep(&mut pad, 2);
    stand(&mut pad, FIRST, center());
    stand(&mut pad, FIRST + 1, center() + Vec3::X * 2.5);
    pad.sim.enemies.get_mut(FIRST + 1).unwrap().health = 5.0;
    hurl(&mut pad, FIRST, Vec3::new(12.0, 3.0, 0.0));
    pad.until(1.0, "the weak one to die", |sim| {
        !sim.enemies.get(FIRST + 1).unwrap().alive()
    });
    assert!(pad.acts.contains(PlayerActs::KILL | PlayerActs::THROW_HIT));
    let (from, speed) = {
        let man = foe(&pad, FIRST + 1);
        (man.pos, flat(man.vel).length())
    };
    assert!(speed > 3.5, "{speed}");
    assert_eq!(foe(&pad, FIRST + 1).view().body.motion, Motion::Thrown);
    pad.wait(1.0);
    let man = foe(&pad, FIRST + 1);
    assert!(man.pos.distance(from) > 1.0);
    assert_eq!(man.view().body.motion, Motion::Knockdown);
}

#[test]
fn a_counter_takes_him_from_where_he_is_and_throws_him_down() {
    use slm_core::duet::{DuetId, DuetRole, Mark, duet};
    let mut pad = hall();
    keep(&mut pad, 1);
    stand(&mut pad, FIRST, center());
    let counter = duet(DuetId::CounterBack);
    let (contact, answer) = (counter.mark(Mark::Contact), counter.mark(Mark::Answer));
    let man = pad.sim.enemies.get_mut(FIRST).unwrap();
    man.countered(slm_core::view::Quarter::Back, &mut Vec::new());
    assert!(!man.is_open(), "he is off balance, not beaten");
    // The written place is a step away from where his lunge ended.
    let anchor = center() + Vec3::new(0.5, 0.0, 1.2);
    let mut clock = contact;
    let mut last = man.pos;
    while clock < answer {
        let man = pad.sim.enemies.get_mut(FIRST).unwrap();
        man.hold(DuetId::CounterBack, anchor, 0.0, clock);
        assert!(man.pos.distance(last) < 0.09, "{}", man.pos.distance(last));
        last = man.pos;
        clock += slm_game::STEP;
        pad.wait(slm_game::STEP);
    }
    let (place, _) = counter.place(DuetRole::Partner, clock - slm_game::STEP, anchor, 0.0);
    assert!(last.distance(place) < 0.01);
    let man = pad.sim.enemies.get_mut(FIRST).unwrap();
    let mut wound = cut(t::COUNTER.damage, Vec3::NEG_Z);
    wound.source = Source::Counter;
    wound.push = t::COUNTER.push;
    man.take(&wound, &mut Vec::new());
    assert!(man.is_floored());
    pad.wait(0.6);
    assert!(foe(&pad, FIRST).pos.distance(last) > 0.5);
}
