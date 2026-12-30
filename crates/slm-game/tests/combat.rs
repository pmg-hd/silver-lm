//! The fight, driven straight on the simulation with the same input a player has.

mod common;

use common::{Pad, clear_field, sim_with};
use glam::{Vec2, Vec3};
use slm_core::events::{GameEvent, Thing};
use slm_core::input::Buttons;
use slm_core::view::{CombatStyle, Motion};
use slm_game::STEP;
use slm_game::combat::shots::Bullet;
use slm_game::combat::{PlayerActs, tuning as t};
use slm_game::enemies::{Act, Encounter, Status};
use slm_game::player::State;
use slm_game::scenario::Drill;
use slm_game::sim::Sim;
use slm_level::terrain;

/// Begin the sword drills with Athena selected, just as a player would.
fn with_sword(sim: Sim) -> Pad {
    let mut pad = Pad::new(sim);
    pad.tap(Buttons::SWORD);
    assert_eq!(pad.sim.player.style, CombatStyle::Sword);
    pad
}

/// Duel ring in front of the shrine.
fn duel(distance: f32) -> Pad {
    let guardian = slm_level::layout().guardian;
    let z = guardian.z + distance;
    with_sword(sim_with(
        terrain::point(0.0, z),
        0.0,
        &[Encounter::Guardian],
    ))
}

/// The same with a guardian that is awake and about to attack.
fn awake_duel(distance: f32) -> Pad {
    let mut pad = duel(distance);
    pad.sim
        .enemies
        .wake(Encounter::Guardian, &mut pad.sim.events);
    pad
}

fn guardian(sim: &Sim) -> &slm_game::enemies::Enemy {
    sim.enemies.get(Encounter::Guardian.first_id()).unwrap()
}

/// Waits for an attack that will connect in `lead` seconds.
fn wait_for_contact(pad: &mut Pad, lead: f32) {
    pad.until(20.0, "an attack", |sim| {
        sim.enemies
            .next_contact()
            .is_some_and(|(_, left)| left <= lead)
    });
}

// --- Sword --------------------------------------------------------------------------------------

#[test]
fn a_held_opener_breaks_a_knights_shield_and_can_be_cancelled() {
    let mut pad = awake_duel(1.8);
    pad.wait(1.65);
    let id = Encounter::Guardian.first_id();
    pad.sim.enemies.get_mut(id).unwrap().shield = true;
    let before = guardian(&pad.sim).health;
    pad.hold(Buttons::LIGHT, 0.50);
    assert_eq!(guardian(&pad.sim).health, before);
    assert!(pad.sim.player.view(Vec3::NEG_Z).loadout.blade_charge > 0.4);
    pad.hold(Buttons::LIGHT, 0.5);
    assert!(before - guardian(&pad.sim).health > t::LIGHT[3].damage);
    assert!(!guardian(&pad.sim).shield);

    for button in [Buttons::PARRY, Buttons::DODGE] {
        let mut pad = with_sword(clear_field());
        pad.hold(Buttons::LIGHT, 0.4);
        pad.tap(button);
        assert!(!matches!(pad.sim.player.state, State::Attack(_)));
        pad.wait(0.7);
        assert_eq!(
            pad.count(|e| matches!(e, GameEvent::SwordSwing { heavy: true, .. })),
            0
        );
    }
}

#[test]
fn a_shield_broken_mid_combo_does_not_leave_the_knight_suspended() {
    let mut pad = awake_duel(4.0);
    let id = Encounter::Guardian.first_id();
    let knight = pad.sim.enemies.get_mut(id).unwrap();
    let floor = knight.pos.y;
    knight.shield = true;
    knight.act = Act::Juggled;
    knight.pos.y += 2.8;
    knight.vel = Vec3::ZERO;
    assert!(knight.tear_shield(&mut pad.sim.events).is_some());
    assert!(knight.is_juggled());
    pad.until(1.0, "the knight to land", |sim| guardian(sim).is_floored());
    assert!((guardian(&pad.sim).pos.y - floor).abs() < 0.1);
    assert!(!guardian(&pad.sim).shield);
}

#[test]
fn mashing_gives_the_whole_combo() {
    let mut pad = with_sword(clear_field());
    let mut swings = Vec::new();
    for i in 0..240 {
        // Six presses per second, never in time with the moves.
        let held = if i % 20 < 8 {
            Buttons::LIGHT
        } else {
            Buttons::empty()
        };
        pad.step(held, Vec2::ZERO);
        for event in pad.sim.events.drain(..) {
            if let GameEvent::SwordSwing { combo, .. } = event {
                swings.push((i as f32 * STEP, combo));
            }
        }
    }
    let combos: Vec<u8> = swings.iter().map(|s| s.1).collect();
    assert!(combos.starts_with(&[0, 1, 2, 3, 0]), "{swings:?}");
    let first_four = swings[3].0 - swings[0].0;
    assert!((0.7..1.15).contains(&first_four), "{first_four}");
}

#[test]
fn any_moment_of_a_cut_turns_into_a_dodge_or_a_parry() {
    for moment in [0.02, 0.1, 0.2, 0.35] {
        for (button, wanted) in [
            (Buttons::DODGE, Motion::Dodge { dir: Vec3::Z }),
            (Buttons::PARRY, Motion::ParryStance),
        ] {
            let mut pad = with_sword(clear_field());
            pad.tap(Buttons::LIGHT);
            pad.wait(moment);
            pad.tap(button);
            pad.wait(0.02);
            let same = std::mem::discriminant(&pad.motion()) == std::mem::discriminant(&wanted);
            assert!(same, "{button:?} at {moment}: {:?}", pad.motion());
        }
    }
}

#[test]
fn a_finished_cut_turns_into_a_jump_or_pistols() {
    let mut pad = with_sword(clear_field());
    pad.tap(Buttons::LIGHT);
    pad.wait(0.12);
    pad.tap(Buttons::JUMP);
    pad.wait(0.1);
    assert!(!pad.sim.player.grounded(), "{:?}", pad.sim.player.state);

    let mut pad = with_sword(clear_field());
    pad.tap(Buttons::LIGHT);
    pad.hold(Buttons::PISTOLS | Buttons::AIM | Buttons::FIRE, 0.6);
    assert_eq!(pad.count(|e| matches!(e, GameEvent::SwordSwing { .. })), 1);
    let shots = pad.count(|e| matches!(e, GameEvent::PistolShot { .. }));
    assert!((2..=4).contains(&shots), "{shots}");
    let hands: Vec<bool> = pad
        .sim
        .events
        .iter()
        .filter_map(|e| match e {
            GameEvent::PistolShot { left_hand, .. } => Some(*left_hand),
            _ => None,
        })
        .collect();
    assert!(hands.windows(2).all(|w| w[0] != w[1]), "hands alternate");
}

#[test]
fn a_cut_closes_the_distance_and_connects() {
    for distance in [1.6, 3.0, 4.5, 5.5] {
        let mut pad = awake_duel(distance);
        pad.wait(1.75);
        // Looking a bit to the side: the sword finds the enemy, the camera stays where it is.
        let view = pad.sim.camera.direction().yaw;
        pad.tap(Buttons::LIGHT);
        pad.wait(0.3);
        assert!(
            pad.acts.contains(PlayerActs::HIT),
            "nothing hit from {distance} m, now {}",
            pad.sim.player.pos.distance(guardian(&pad.sim).pos)
        );
        let turned = (pad.sim.camera.direction().yaw - view).abs();
        assert!(turned < 0.02, "the camera was yanked by {turned}");
    }
}

#[test]
fn the_altar_only_grants_the_sword() {
    let mut sim = sim_with(Vec3::new(0.0, 3.0, -120.6), 0.0, &[]);
    sim.player.arms = Default::default();
    sim.level.sword_in_altar = true;
    let mut pad = Pad::new(sim);
    for button in [Buttons::HEAVY, Buttons::FIRE] {
        pad.hold(button, 0.2);
        assert_eq!(pad.motion(), Motion::Ground, "{button:?}");
    }
    // The fist guard is available here, before either weapon.
    pad.hold(Buttons::AIM | Buttons::FIRE, 0.2);
    assert_eq!(pad.motion(), Motion::ParryStance);
    assert!(!pad.sim.player.guns.aiming);
    assert!(pad.sim.combat.bullets.is_empty());
    pad.wait(t::GUARD_MIN);
    pad.tap(Buttons::INTERACT);
    pad.wait(0.1);
    assert_eq!(pad.motion(), Motion::TakeSword);
    pad.wait(2.3);
    assert!(pad.acts.contains(PlayerActs::TAKE_WEAPONS));
    assert!(pad.sim.player.arms.sword && !pad.sim.player.arms.pistols);
    assert!(!pad.sim.level.sword_in_altar);
    assert_eq!(pad.sim.player.style, CombatStyle::Unarmed);
    pad.tap(Buttons::SWORD);
    pad.tap(Buttons::LIGHT);
    pad.wait(0.05);
    assert_eq!(pad.motion(), Motion::Light { step: 0 });
}

// --- Defence ------------------------------------------------------------------------------------

#[test]
fn every_glint_comes_one_lead_before_contact() {
    let mut pad = awake_duel(3.0);
    pad.sim.debug.immortal = true;
    // Glints and the moments at which something reached her.
    let (mut glints, mut hits) = (Vec::new(), Vec::new());
    for i in 0..(30.0 / STEP) as u32 {
        pad.step(Buttons::empty(), Vec2::ZERO);
        for event in pad.sim.events.drain(..) {
            match event {
                GameEvent::EnemyTelegraph { unblockable, .. } => {
                    assert!(!unblockable);
                    glints.push(i as f32 * STEP);
                }
                GameEvent::PlayerHurt { .. } => hits.push(i as f32 * STEP),
                _ => {}
            }
        }
    }
    assert!(hits.len() >= 6, "{hits:?}");
    for hit in &hits {
        let glint = glints.iter().rev().find(|g| *g < hit).unwrap();
        assert!(
            (hit - glint - t::PARRY_LEAD).abs() < 1.6 * STEP,
            "{}",
            hit - glint
        );
    }
}

#[test]
fn a_parry_is_judged_by_its_timing() {
    // Seconds between the press and contact, and what it is worth.
    for (early, perfect, blocked) in [
        (0.02, true, false),
        (0.10, true, false),
        (0.15, true, false),
        (0.20, true, false),
        (0.25, true, false),
        (t::PARRY_LEAD, true, false),
        // An early press still catches the blow with an ordinary block.
        (0.38, false, true),
        (0.42, false, true),
        (0.60, false, false),
    ] {
        let mut pad = awake_duel(2.5);
        wait_for_contact(&mut pad, early);
        let health = pad.sim.player.health;
        pad.acts = PlayerActs::empty();
        pad.tap(Buttons::PARRY);
        pad.wait(early + 0.05);
        let got = (
            pad.acts.contains(PlayerActs::PARRY_PERFECT),
            pad.acts.contains(PlayerActs::PARRY_OK),
        );
        assert_eq!(got, (perfect, perfect || blocked), "{early} s early");
        let lost = health - pad.sim.player.health;
        if perfect {
            assert_eq!(lost, 0.0);
            assert!(guardian(&pad.sim).stagger > 0.3);
            assert!(matches!(guardian(&pad.sim).act, Act::Reel { .. }));
        } else if blocked {
            assert!(lost > 0.0 && lost < 0.06, "{lost}");
            // Worth less than the real thing, but not nothing.
            assert!((0.1..0.3).contains(&guardian(&pad.sim).stagger));
        } else {
            assert!(lost > 0.1, "{lost}");
        }
    }
}

#[test]
fn timing_assist_widens_the_window() {
    let mut pad = awake_duel(2.5);
    pad.sim.gameplay.timing_assist = 2.0;
    wait_for_contact(&mut pad, 0.36);
    pad.acts = PlayerActs::empty();
    pad.tap(Buttons::PARRY);
    pad.wait(0.4);
    assert!(pad.acts.contains(PlayerActs::PARRY_PERFECT));
}

#[test]
fn a_perfect_parry_leads_to_a_riposte() {
    let mut pad = awake_duel(2.5);
    wait_for_contact(&mut pad, 0.08);
    pad.tap(Buttons::PARRY);
    pad.wait(0.12);
    let health = guardian(&pad.sim).health;
    pad.tap(Buttons::LIGHT);
    pad.wait(0.02);
    assert_eq!(pad.motion(), Motion::Light { step: 3 });
    pad.wait(0.5);
    let dealt = health - guardian(&pad.sim).health;
    assert!(dealt > t::LIGHT[3].damage * 1.5, "{dealt}");
}

#[test]
fn a_dodge_in_time_slows_the_world_and_not_silver() {
    for (early, perfect) in [(0.05, true), (0.16, true), (0.26, false)] {
        let mut pad = awake_duel(2.5);
        wait_for_contact(&mut pad, early);
        let health = pad.sim.player.health;
        pad.acts = PlayerActs::empty();
        pad.tap(Buttons::DODGE);
        // Real seconds from the evasion until the world is back to normal.
        let mut real = 0.0;
        for _ in 0..((early + 0.03) / STEP) as u32 {
            pad.step(Buttons::empty(), Vec2::ZERO);
            if pad.sim.atmosphere.focus_time > 0.0 {
                real += STEP / pad.sim.combat.tempo.scale();
            }
        }
        assert_eq!(pad.sim.player.health, health, "{early}");
        assert_eq!(
            pad.acts.contains(PlayerActs::DODGE_PERFECT),
            perfect,
            "{early}"
        );
        if perfect {
            assert!(pad.sim.atmosphere.time_scale < 0.35);
            assert!(pad.sim.atmosphere.focus_time > 0.9);
            while pad.sim.atmosphere.focus_time > 0.0 {
                real += STEP / pad.sim.combat.tempo.scale();
                pad.step(Buttons::empty(), Vec2::ZERO);
            }
            assert!((real - t::FOCUS_TIME).abs() < 0.08, "{real}");
        }
    }
}

#[test]
fn an_untouched_dodge_is_nothing_special() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::DODGE);
    pad.wait(0.5);
    assert!(pad.acts.contains(PlayerActs::DODGE));
    assert!(
        !pad.acts
            .intersects(PlayerActs::DODGE_OK | PlayerActs::DODGE_PERFECT)
    );
    assert_eq!(pad.sim.atmosphere.time_scale, 1.0);
}

#[test]
fn parries_break_the_guard_and_open_a_takedown() {
    let mut pad = awake_duel(2.5);
    for _ in 0..3 {
        if guardian(&pad.sim).is_open() {
            break;
        }
        wait_for_contact(&mut pad, 0.08);
        pad.tap(Buttons::PARRY);
        pad.wait(0.4);
    }
    assert!(guardian(&pad.sim).is_open());
    let health = guardian(&pad.sim).health;
    pad.tap(Buttons::LIGHT);
    pad.wait(0.1);
    assert_eq!(pad.motion(), Motion::Takedown);
    pad.wait(1.2);
    assert!(pad.acts.contains(PlayerActs::TAKEDOWN));
    assert!(guardian(&pad.sim).health <= health - t::TAKEDOWN_DAMAGE + 0.1);
    assert!(pad.sim.player.health > 0.95);
}

// --- Air ----------------------------------------------------------------------------------------

/// A lone trooper that already fights, a few steps away.
fn lone_trooper(distance: f32) -> (Pad, u32) {
    let mut sim = sim_with(terrain::point(0.0, -134.0), 0.0, &[Encounter::Camp]);
    let id = Encounter::Camp.first_id();
    sim.enemies.keep_only(Encounter::Camp, id, &mut sim.physics);
    sim.enemies.wake(Encounter::Camp, &mut sim.events);
    let at = terrain::point(0.0, -134.0 - distance);
    sim.enemies.get_mut(id).unwrap().pos = at;
    (with_sword(sim), id)
}

#[test]
fn launcher_air_combo_and_pistols_keep_somebody_up() {
    let (mut pad, id) = lone_trooper(1.8);
    pad.hold(Buttons::HEAVY, 0.35);
    assert!(
        pad.acts
            .contains(PlayerActs::LAUNCHER | PlayerActs::LAUNCH_OK)
    );
    assert!(pad.sim.enemies.get(id).unwrap().is_juggled());
    assert!(
        !pad.sim.player.grounded(),
        "holding the button follows it up"
    );
    for _ in 0..2 {
        pad.tap(Buttons::LIGHT);
        pad.wait(0.26);
    }
    assert!(pad.acts.contains(PlayerActs::AIR_COMBO));
    let enemy = pad.sim.enemies.get(id).unwrap();
    assert!(enemy.is_juggled(), "{:?}", enemy.act);
    assert!(enemy.pos.y > terrain::height(0.0, enemy.pos.z) + 1.0);

    // Pistols alone hold it up for longer than it would take to fall.
    let (mut pad, id) = lone_trooper(1.8);
    pad.sim.enemies.get_mut(id).unwrap().health = 500.0;
    pad.hold(Buttons::HEAVY, 0.05);
    pad.wait(0.25);
    let fall = 2.0 * t::LAUNCH_SPEED / t::JUGGLE_GRAVITY;
    pad.hold(Buttons::PISTOLS | Buttons::AIM | Buttons::FIRE, fall + 0.2);
    assert!(pad.acts.contains(PlayerActs::SHOOT_HIT));
    assert!(pad.sim.enemies.get(id).unwrap().is_juggled());
    pad.hold(Buttons::AIM | Buttons::FIRE, 0.85);
    assert!(pad.sim.player.guns.reload().is_some(), "the volley ran out");
    assert!(
        !pad.sim.enemies.get(id).unwrap().is_juggled(),
        "the reload ends the juggle"
    );
    pad.hold(Buttons::AIM | Buttons::FIRE, 6.0);
    assert!(
        !pad.sim.enemies.get(id).unwrap().is_juggled(),
        "nobody floats for ever"
    );
}

#[test]
fn a_plunge_hits_everything_around() {
    let (mut pad, _) = lone_trooper(1.8);
    pad.tap(Buttons::JUMP);
    pad.wait(0.3);
    pad.tap(Buttons::HEAVY);
    pad.wait(0.45);
    assert!(
        pad.acts.contains(PlayerActs::PLUNGE | PlayerActs::HIT),
        "{:?}",
        pad.acts
    );
    assert!(pad.sim.player.grounded());
}

#[test]
fn somebody_who_lands_on_her_slides_her_aside() {
    for offset in [
        Vec3::ZERO,
        Vec3::new(0.1, 0.0, 0.0),
        Vec3::new(-0.2, 0.0, 0.25),
    ] {
        let (mut pad, id) = lone_trooper(6.0);
        let feet = pad.sim.player.pos;
        let enemy = pad.sim.enemies.get_mut(id).unwrap();
        enemy.pos = feet + offset;
        let mut last = feet;
        for _ in 0..120 {
            pad.step(Buttons::empty(), Vec2::ZERO);
            let now = pad.sim.player.pos;
            assert!(
                now.distance(last) < 0.08,
                "{:.2} m in one step",
                now.distance(last)
            );
            last = now;
        }
        let gap = pad.sim.enemies.get(id).unwrap().pos.distance(last);
        assert!(gap > 0.6, "still inside each other: {gap}");
    }
}

#[test]
fn locking_keeps_the_opponent_in_front_during_steps_and_dodges() {
    for (stick, direction) in [
        (Vec2::X, Vec3::X),
        (Vec2::NEG_X, Vec3::NEG_X),
        (Vec2::NEG_Y, Vec3::Z),
        (Vec2::ZERO, Vec3::Z),
    ] {
        let (mut pad, id) = lone_trooper(5.0);
        pad.tap(Buttons::LOCK_ON);
        assert_eq!(pad.sim.combat.lock, Some(id));
        pad.step(Buttons::DODGE, stick);
        let State::Dodge(dodge) = pad.sim.player.state else {
            panic!("expected a dodge");
        };
        assert!(dodge.dir.dot(direction) > 0.99);
        assert!(dodge.local.dot(direction) > 0.99);
        assert!(pad.sim.player.facing().dot(Vec3::NEG_Z) > 0.99);
    }
    let (mut pad, id) = lone_trooper(5.0);
    pad.tap(Buttons::LOCK_ON);
    for _ in 0..30 {
        pad.step(Buttons::empty(), Vec2::X);
    }
    let player = &pad.sim.player;
    let to = pad.sim.enemies.get(id).unwrap().pos - player.pos;
    assert!(player.vel.x > 2.0 && player.facing().dot(to.normalize()) > 0.95);
}

#[test]
fn flicks_are_relative_to_the_locked_target_while_the_camera_catches_up() {
    use slm_game::combat::aim;
    let (pad, _) = lone_trooper(5.0);
    let view = pad.sim.camera.direction();
    let template = aim::lockable(&pad.sim.enemies, None)[0];
    let foes = [1, 2, 3, 4].map(|id| aim::Foe {
        id,
        center: view.eye + view.forward * 8.0 + Vec3::X * id as f32,
        ..template
    });
    assert_eq!(aim::for_lock(&foes, view, Some(3), -1.0), Some(2));
    assert_eq!(aim::for_lock(&foes, view, Some(3), 1.0), Some(4));
    assert_eq!(aim::for_lock(&foes, view, Some(4), 1.0), None);
}

#[test]
fn a_locked_view_does_not_whip_when_the_target_passes_overhead() {
    let (mut pad, id) = lone_trooper(3.0);
    pad.tap(Buttons::LOCK_ON);
    assert_eq!(pad.sim.combat.lock, Some(id));
    pad.wait(0.4);
    let mut last = pad.sim.camera.direction().yaw;
    for i in 0..120 {
        // Flies over her from the front to the back in half a second.
        let k = (i as f32 / 60.0).min(1.0);
        let feet = pad.sim.player.pos;
        let enemy = pad.sim.enemies.get_mut(id).unwrap();
        enemy.pos = feet + Vec3::new(0.05, 3.0, -3.0 + 6.0 * k);
        enemy.vel = Vec3::ZERO;
        pad.step(Buttons::empty(), Vec2::ZERO);
        let yaw = pad.sim.camera.direction().yaw;
        let rate = slm_core::math::wrap_angle(yaw - last).abs() / STEP;
        assert!(rate < 4.0, "{rate:.1} rad/s");
        last = yaw;
    }
    // And it does get there in the end.
    pad.wait(1.2);
    assert_eq!(pad.sim.combat.lock, Some(id));
}

#[test]
fn an_encounter_is_won_the_moment_the_last_one_falls() {
    let (mut pad, id) = lone_trooper(6.0);
    pad.sim.enemies.get_mut(id).unwrap().health = 1.0;
    pad.tap(Buttons::PISTOLS);
    // With a bullet: those arrive after the enemies have moved.
    for _ in 0..(6.0 / STEP) as u32 {
        pad.step(Buttons::AIM | Buttons::FIRE, Vec2::ZERO);
        let status = pad.sim.enemies.status(Encounter::Camp);
        let wanted = if pad.sim.enemies.alive(Encounter::Camp) > 0 {
            Status::Fighting
        } else {
            Status::Defeated
        };
        assert_eq!(status, wanted);
    }
    assert_eq!(pad.sim.enemies.status(Encounter::Camp), Status::Defeated);
}

// --- Warden -------------------------------------------------------------------------------------

fn arena(distance: f32) -> Pad {
    let layout = slm_level::layout();
    let feet = layout.warden + Vec3::Z * distance;
    let mut sim = sim_with(feet, 0.0, &[Encounter::Warden]);
    sim.enemies.wake(Encounter::Warden, &mut sim.events);
    with_sword(sim)
}

#[test]
fn the_shield_takes_damage_and_the_beam_tears_it_off_early() {
    let mut pad = arena(3.4);
    let id = Encounter::Warden.first_id();
    pad.wait(1.75);
    let health = pad.sim.enemies.get(id).unwrap().health;
    pad.tap(Buttons::LIGHT);
    pad.wait(0.3);
    let foe = pad.sim.enemies.get(id).unwrap();
    assert!(foe.shield && foe.health <= health - t::LIGHT[0].damage);
    assert!(pad.acts.contains(PlayerActs::HIT));
    assert!(pad.count(|e| matches!(e, GameEvent::SwordHit { .. })) > 0);

    pad.sim
        .place(slm_level::layout().warden + Vec3::Z * 11.0, 0.0);
    pad.wait(0.2);
    // The first pull drags the shield aside, exposing it to stronger cuts.
    pad.hold(Buttons::GRAPPLE, 0.2);
    pad.until(2.0, "the shield dragged aside", |sim| {
        matches!(sim.enemies.get(id).unwrap().act, Act::Reel { .. })
    });
    assert!(pad.sim.enemies.get(id).unwrap().shield);
    assert!(!pad.acts.contains(PlayerActs::SHIELD_TEAR));
    pad.wait(t::WARDEN_DRAGGED + 0.1);
    pad.hold(Buttons::GRAPPLE, 0.2);
    pad.until(2.0, "the shield torn", |sim| {
        !sim.enemies.get(id).unwrap().shield
    });
    let warden = pad.sim.enemies.get(id).unwrap();
    assert!(warden.is_open() && warden.phase == 2);
    assert!(pad.acts.contains(PlayerActs::SHIELD_TEAR));
    assert_eq!(pad.count(|e| matches!(e, GameEvent::ShieldTorn { .. })), 1);
    let mut slid = 0.0;
    for _ in 0..(4.0 / slm_game::STEP) as u32 {
        pad.step(Buttons::empty(), glam::Vec2::ZERO);
        if let Some(rub) = pad.sim.combat.rub(&pad.sim.physics) {
            slid += rub.velocity.length() * slm_game::STEP;
        }
    }
    assert!((0.1..6.0).contains(&slid), "slides {slid} m");
    assert!(pad.sim.combat.rub(&pad.sim.physics).is_none(), "for ever");
    let mut props = Vec::new();
    pad.sim.combat.props(&mut props);
    let at = props[0].transform.w_axis.truncate();
    assert!(
        (at.y - 4.0).abs() < 0.4,
        "the shield lies on the floor: {at}"
    );
    let shields =
        |e: &GameEvent| matches!(e, GameEvent::Impact { hit, .. } if hit.thing == Thing::Shield);
    assert_eq!(pad.count(shields), 2, "it bounces once and stays");
}

#[test]
fn cuts_break_the_shield_without_a_parry_and_keep_the_combo_going() {
    let mut pad = arena(3.4);
    let id = Encounter::Warden.first_id();
    pad.wait(1.75);
    let threshold = t::WARDEN_HEALTH * t::WARDEN_PHASES[0];
    pad.sim.enemies.get_mut(id).unwrap().health = threshold + t::LIGHT[0].damage + 1.0;
    pad.tap(Buttons::LIGHT);
    pad.wait(0.2);
    assert!(pad.sim.enemies.get(id).unwrap().shield);
    pad.tap(Buttons::LIGHT);
    pad.wait(0.4);
    let foe = pad.sim.enemies.get(id).unwrap();
    assert!(!foe.shield && foe.phase == 2 && foe.is_open());
    assert!(foe.health < threshold, "the second cut carries through");
    assert_eq!(
        pad.count(|e| matches!(e, GameEvent::SwordSwing { combo: 1, .. })),
        1
    );
    assert_eq!(pad.count(|e| matches!(e, GameEvent::ShieldTorn { .. })), 1);
    let mut props = Vec::new();
    pad.sim.combat.props(&mut props);
    assert_eq!(props.len(), 1);
}

#[test]
fn shots_hurt_the_warden_through_the_shield_and_during_the_last_transition() {
    use slm_game::enemies::{Lift, Source, Wound};

    let mut pad = arena(3.4);
    pad.wait(1.75);
    let foe = pad
        .sim
        .enemies
        .get_mut(Encounter::Warden.first_id())
        .unwrap();
    let shot = Wound {
        source: Source::Bullet,
        damage: t::SHOT_DAMAGE,
        stagger: t::SHOT_STAGGER,
        dir: -foe.facing(),
        push: 0.0,
        lift: Lift::None,
        point: foe.center(),
    };
    for (phase, fraction) in [2, 3].into_iter().zip(t::WARDEN_PHASES) {
        let threshold = t::WARDEN_HEALTH * fraction;
        foe.health = threshold + 0.5;
        foe.take(&shot, &mut pad.sim.events);
        assert_eq!(foe.phase, phase);
        assert!(foe.health < threshold);
        let before = foe.health;
        foe.take(&shot, &mut pad.sim.events);
        assert!(foe.health < before);
    }
}

#[test]
fn the_last_phase_asks_for_a_dodge() {
    let mut pad = arena(4.0);
    pad.sim.debug.immortal = true;
    let id = Encounter::Warden.first_id();
    pad.wait(1.75);
    let warden = pad.sim.enemies.get_mut(id).unwrap();
    warden.tear_shield(&mut pad.sim.events);
    warden.phase = 3;
    let mut seen = (0, 0);
    for _ in 0..(40.0 / STEP) as u32 {
        pad.step(Buttons::empty(), Vec2::ZERO);
        for event in pad.sim.events.drain(..) {
            if let GameEvent::EnemyTelegraph { unblockable, .. } = event {
                let left = pad.sim.enemies.get(id).unwrap().contact_in().unwrap();
                let expected = if unblockable { 0.44 } else { 0.32 };
                assert!((left - expected).abs() <= STEP, "glint at {left} s");
                if unblockable {
                    seen.1 += 1
                } else {
                    seen.0 += 1
                }
            }
        }
    }
    assert!(seen.0 >= 6 && seen.1 >= 2, "{seen:?}");

    // A guard does not stop it.
    pad.until(20.0, "a slam", |sim| {
        let act = sim.enemies.get(id).unwrap().act;
        matches!(act, Act::Swing(s) if s.unblockable)
            && sim.enemies.next_contact().is_some_and(|(_, s)| s < 0.08)
    });
    pad.acts = PlayerActs::empty();
    pad.tap(Buttons::AIM);
    pad.wait(0.1);
    assert!(pad.acts.contains(PlayerActs::HURT) && !pad.acts.contains(PlayerActs::PARRY_OK));
}

#[test]
fn a_dodge_after_the_red_flash_avoids_the_dawn_wardens_slam() {
    let mut pad = arena(4.0);
    pad.wait(1.75);
    let id = Encounter::Warden.first_id();
    let warden = pad.sim.enemies.get_mut(id).unwrap();
    warden.tear_shield(&mut pad.sim.events);
    warden.phase = 3;
    warden.act = Act::Swing(t::WARDEN_SLAM);
    warden.time = 0.0;
    pad.sim.events.clear();
    pad.until(1.2, "red flash", |sim| {
        sim.events.iter().any(|e| {
            matches!(
                e,
                GameEvent::EnemyTelegraph {
                    unblockable: true,
                    ..
                }
            )
        })
    });
    pad.wait(0.28);
    pad.tap(Buttons::DODGE);
    pad.wait(0.22);
    assert!(pad.acts.contains(PlayerActs::DODGE_PERFECT));
    assert!(!pad.acts.contains(PlayerActs::HURT));
}

// --- Syndicate ----------------------------------------------------------------------------------

#[test]
fn rifle_bullets_can_be_sent_back() {
    let (mut pad, id) = lone_trooper(9.0);
    pad.until(12.0, "a burst", |sim| {
        sim.enemies
            .next_contact()
            .is_some_and(|(_, left)| left < 0.10)
    });
    let health = pad.sim.enemies.get(id).unwrap().health;
    pad.acts = PlayerActs::empty();
    pad.tap(Buttons::PARRY);
    pad.wait(0.9);
    assert!(pad.acts.contains(PlayerActs::PARRY_PERFECT));
    assert!(pad.sim.player.health > 0.99, "the whole burst is deflected");
    assert!(pad.sim.enemies.get(id).is_none_or(|e| e.health < health));
}

#[test]
fn low_walls_are_cover() {
    // Silver kneels right behind the wall in the middle of the camp, the trooper is beyond it.
    let wall = slm_level::layout()
        .solids
        .iter()
        .filter(|s| s.name == "camp_cover")
        .nth(2)
        .unwrap();
    let behind = |d: f32| terrain::point(wall.position.x, wall.position.z + d);
    let run = |held: Buttons| {
        let mut sim = sim_with(behind(0.75), 0.0, &[Encounter::Camp]);
        let id = Encounter::Camp.first_id();
        sim.enemies.keep_only(Encounter::Camp, id, &mut sim.physics);
        sim.enemies.get_mut(id).unwrap().pos = behind(-9.0);
        sim.enemies.get_mut(id).unwrap().yaw = std::f32::consts::PI;
        // Enter cover before the alarm. A fresh C press in combat is an evasion.
        let mut pad = Pad::new(sim);
        pad.step(held, Vec2::ZERO);
        pad.sim.enemies.wake(Encounter::Camp, &mut pad.sim.events);
        pad.hold(held, 5.0);
        let shots = pad.count(|e| matches!(e, GameEvent::EnemyShot { .. }));
        (pad.sim.player.health, shots)
    };
    let (standing, _) = run(Buttons::empty());
    let (kneeling, _) = run(Buttons::CROUCH);
    assert!(standing < 0.95, "{standing}");
    assert!(kneeling > 0.999, "{kneeling}");
}

#[test]
fn drones_fly_in_and_fall_to_the_pistols() {
    let mut sim = sim_with(terrain::point(0.0, -136.0), 0.0, &[]);
    sim.enemies.spawn(Encounter::Drones, &mut sim.physics);
    let mut pad = Pad::new(sim);
    pad.sim.debug.immortal = true;
    pad.tap(Buttons::PISTOLS);
    pad.wait(6.0);
    for drone in pad.sim.enemies.of(Encounter::Drones) {
        let height = drone.pos.y - terrain::height(drone.pos.x, drone.pos.z);
        let distance = drone.pos.distance(pad.sim.player.pos);
        assert!((2.0..5.0).contains(&height), "{height}");
        assert!((5.0..13.0).contains(&distance), "{distance}");
    }
    for _ in 0..30 {
        if pad.sim.enemies.alive(Encounter::Drones) == 0 {
            break;
        }
        pad.look_at_enemies();
        pad.hold(Buttons::AIM | Buttons::FIRE, 0.5);
    }
    pad.wait(0.2);
    assert_eq!(pad.sim.enemies.alive(Encounter::Drones), 0);
    assert!(pad.acts.contains(PlayerActs::SHOOT_HIT | PlayerActs::KILL));
    pad.wait(4.0);
    assert_eq!(pad.sim.enemies.status(Encounter::Drones), Status::Defeated);
    assert_eq!(
        pad.sim.enemies.of(Encounter::Drones).count(),
        0,
        "wrecks dissolve"
    );
}

#[test]
fn light_enemies_come_on_the_beam() {
    let (mut pad, id) = lone_trooper(12.0);
    pad.wait(0.1);
    pad.hold(Buttons::GRAPPLE, 0.2);
    pad.until(2.0, "the trooper pulled in", |sim| {
        matches!(sim.enemies.get(id).unwrap().act, Act::Reel { .. })
    });
    let gap = pad
        .sim
        .enemies
        .get(id)
        .unwrap()
        .pos
        .distance(pad.sim.player.pos);
    assert!(gap < 2.2, "{gap}");
    assert!(pad.acts.contains(PlayerActs::GRAPPLE_FOE));
}

/// The beam brings a soldier close; it does not win the fight.
#[test]
fn a_pulled_soldier_takes_more_than_one_cut() {
    let (mut pad, id) = lone_trooper(12.0);
    pad.wait(0.1);
    pad.hold(Buttons::GRAPPLE, 0.2);
    pad.until(2.0, "the trooper pulled in", |sim| {
        matches!(sim.enemies.get(id).unwrap().act, Act::Reel { .. })
    });
    pad.tap(Buttons::LIGHT);
    pad.wait(0.3);
    assert!(pad.acts.contains(PlayerActs::HIT) && !pad.acts.contains(PlayerActs::TAKEDOWN));
    assert!(pad.sim.enemies.get(id).unwrap().alive());
}

// --- What a hurried player does -----------------------------------------------------------------

/// Two clicks and then a parry: the clicks must never lower the guard before the blow lands.
#[test]
fn mashing_before_a_parry_does_not_spoil_it() {
    for lead in [0.12, 0.15, 0.2, 0.25, 0.35] {
        for gap in [0.03, 0.06, 0.09, 0.13, 0.18] {
            let mut pad = awake_duel(2.5);
            wait_for_contact(&mut pad, lead + gap + 0.12);
            pad.tap(Buttons::LIGHT);
            pad.wait(0.12 - 2.0 * STEP);
            pad.tap(Buttons::LIGHT);
            pad.wait(gap - 2.0 * STEP);
            pad.acts = PlayerActs::empty();
            pad.tap(Buttons::PARRY);
            pad.wait(lead + 0.05);
            assert!(!pad.acts.contains(PlayerActs::HURT), "{lead} s, {gap} s");
        }
    }
}

#[test]
fn the_sword_answers_at_once_after_shooting() {
    for pause in [0.02, 0.1, 0.3, 0.45] {
        for button in [Buttons::LIGHT, Buttons::HEAVY] {
            let mut pad = Pad::new(clear_field());
            pad.hold(Buttons::PISTOLS | Buttons::AIM | Buttons::FIRE, 0.4);
            assert!(pad.count(|e| matches!(e, GameEvent::PistolShot { .. })) > 0);
            pad.wait(pause);
            pad.tap(Buttons::SWORD | button);
            pad.wait(0.05);
            assert_eq!(pad.sim.player.style, CombatStyle::Sword);
            let swings = matches!(pad.sim.player.state, State::Attack(_));
            assert!(swings, "{button:?} {pause} s later: {:?}", pad.motion());
        }
    }
}

#[test]
fn the_vial_is_remembered_and_not_spilt() {
    // Asked for in the middle of a cut or a dodge.
    for button in [Buttons::LIGHT, Buttons::DODGE] {
        for moment in [0.02, 0.1, 0.2] {
            let mut pad = with_sword(clear_field());
            (pad.sim.player.health, pad.sim.player.vials) = (0.3, 1);
            pad.tap(button);
            pad.wait(moment);
            pad.tap(Buttons::HEAL);
            pad.wait(1.4);
            assert_eq!(pad.sim.player.vials, 0, "{button:?} {moment}");
        }
    }
    // Clicking on while she drinks.
    let mut pad = with_sword(clear_field());
    (pad.sim.player.health, pad.sim.player.vials) = (0.3, 1);
    pad.tap(Buttons::HEAL);
    for _ in 0..8 {
        pad.wait(0.08);
        pad.tap(Buttons::LIGHT);
    }
    assert_eq!(pad.sim.player.vials, 0);
    assert!(pad.sim.player.health > 0.5);
}

/// The pistols make way for the vial, and a press does not lie in wait until they are lowered.
#[test]
fn the_vial_works_while_aiming() {
    let mut pad = Pad::new(clear_field());
    pad.tap(Buttons::PISTOLS);
    (pad.sim.player.health, pad.sim.player.vials) = (0.3, 1);
    pad.hold(Buttons::AIM, 0.8);
    assert!(pad.sim.player.guns.aiming);
    pad.hold(Buttons::AIM | Buttons::HEAL, 0.05);
    pad.hold(Buttons::AIM, 0.8);
    assert_eq!(pad.sim.player.vials, 0);
    assert!(pad.sim.player.guns.aiming, "and then she goes on aiming");
}

#[test]
fn a_raised_guard_sounds_different_from_a_hit() {
    let metal = |pad: &Pad| {
        pad.count(|e| {
            matches!(
                e,
                GameEvent::SwordHit {
                    surface: slm_core::events::SurfaceKind::Metal,
                    ..
                }
            )
        })
    };
    let cut = |open: bool| {
        let mut pad = awake_duel(1.8);
        pad.wait(1.75);
        let id = Encounter::Guardian.first_id();
        pad.sim.enemies.get_mut(id).unwrap().act = match open {
            true => Act::Reel { seconds: 1.0 },
            false => Act::Free,
        };
        pad.sim.events.clear();
        pad.tap(Buttons::LIGHT);
        pad.wait(0.2);
        assert!(pad.acts.contains(PlayerActs::HIT));
        metal(&pad)
    };
    assert_eq!((cut(false), cut(true)), (1, 0));
}

#[test]
fn the_lock_outlives_a_takedown_and_a_defeat() {
    let mut pad = awake_duel(2.5);
    // Already while the statue rises.
    pad.wait(0.1);
    pad.tap(Buttons::LOCK_ON);
    let id = Encounter::Guardian.first_id();
    assert_eq!(pad.sim.combat.lock, Some(id));
    pad.wait(1.75);
    pad.sim.enemies.get_mut(id).unwrap().act = Act::Open;
    pad.tap(Buttons::LIGHT);
    pad.until(1.0, "the takedown", |sim| {
        matches!(guardian(sim).act, Act::Seized)
    });
    pad.wait(1.5);
    assert!(guardian(&pad.sim).alive());
    assert_eq!(pad.sim.combat.lock, Some(id));

    let mut pad = arena(4.0);
    pad.wait(0.1);
    pad.tap(Buttons::LOCK_ON);
    assert!(pad.sim.combat.lock.is_some());
    pad.sim.player.health = 0.0;
    pad.wait(6.0);
    assert!(pad.sim.player.health > 0.0 && pad.sim.combat.lock.is_some());
}

#[test]
fn a_defeat_gives_the_vials_back() {
    let mut pad = arena(9.0);
    pad.wait(0.5);
    (pad.sim.player.health, pad.sim.player.vials) = (0.3, 2);
    pad.tap(Buttons::HEAL);
    pad.wait(1.0);
    assert_eq!(pad.sim.player.vials, 1);
    let beaten = |pad: &mut Pad| {
        pad.sim.player.health = 0.0;
        pad.until(8.0, "a new attempt", |sim| sim.player.health > 0.0);
    };
    beaten(&mut pad);
    assert_eq!(pad.sim.player.vials, 2);
    // Whoever arrives without any gets one for the Warden.
    pad.sim.player.vials = 0;
    beaten(&mut pad);
    assert_eq!(pad.sim.player.vials, 1);
}

// --- Stealth ------------------------------------------------------------------------------------

/// Awareness of a lone, still trooper that looks towards +Z after a while.
fn noticed(offset: Vec3, stick: Vec2, held: Buttons, seconds: f32) -> f32 {
    // An open lane along the camp.
    let post = terrain::point(-7.0, -164.0);
    let at = post + offset;
    let feet = terrain::point(at.x, at.z);
    let mut sim = sim_with(feet, 0.0, &[Encounter::Camp]);
    let id = Encounter::Camp.first_id() + 1;
    sim.enemies.keep_only(Encounter::Camp, id, &mut sim.physics);
    let trooper = sim.enemies.get_mut(id).unwrap();
    trooper.post(post, std::f32::consts::PI);
    // Whatever it saw from its old place while everything settled.
    trooper.awareness = 0.0;
    let mut pad = Pad::new(sim);
    let mut most = 0.0f32;
    for _ in 0..(seconds / STEP) as u32 {
        pad.step(held, stick);
        let e = pad.sim.enemies.get(id).unwrap();
        most = most.max(if e.alert { 1.0 } else { e.awareness });
    }
    most
}

#[test]
fn sight_depends_on_distance_angle_and_posture() {
    let still = Vec2::ZERO;
    let none = Buttons::empty();
    assert_eq!(noticed(Vec3::Z * 5.0, still, none, 1.0), 1.0, "in the face");
    assert_eq!(
        noticed(Vec3::NEG_Z * 6.0, still, none, 3.0),
        0.0,
        "behind the back"
    );
    let far = noticed(Vec3::Z * 16.0, still, none, 0.6);
    let low = noticed(Vec3::Z * 16.0, still, Buttons::CROUCH, 0.6);
    assert!(far > 0.1 && far < 1.0 && low < 0.75 * far, "{far} {low}");
    // Walking up from behind: running is heard, sneaking is not.
    let run = noticed(Vec3::NEG_Z * 9.0, Vec2::new(0.0, -1.0), none, 1.3);
    let sneak = noticed(
        Vec3::NEG_Z * 9.0,
        Vec2::new(0.0, -1.0),
        Buttons::CROUCH,
        2.4,
    );
    assert!(run > 0.2, "{run}");
    assert_eq!(sneak, 0.0);
}

#[test]
fn tall_grass_hides_a_crouching_body() {
    let grass = slm_level::layout().tall_grass[0].center;
    let spot = terrain::point(grass.x, grass.y);
    let seen = |held: Buttons| {
        let mut sim = sim_with(spot, 0.0, &[Encounter::Camp]);
        let id = Encounter::Camp.first_id();
        sim.enemies.keep_only(Encounter::Camp, id, &mut sim.physics);
        let trooper = sim.enemies.get_mut(id).unwrap();
        trooper.post(
            terrain::point(grass.x + 8.0, grass.y),
            std::f32::consts::FRAC_PI_2,
        );
        let mut pad = Pad::new(sim);
        pad.hold(held, 2.5);
        pad.sim.enemies.get(id).unwrap().alert
    };
    assert!(seen(Buttons::empty()));
    assert!(!seen(Buttons::CROUCH));
}

#[test]
fn a_silent_takedown_leaves_the_others_calm() {
    // The one that stands still in the middle of the camp, with its two comrades on patrol.
    let id = Encounter::Camp.first_id() + 1;
    let patrol = &slm_level::layout().troopers[1];
    let behind = patrol.points[0] - slm_core::math::yaw_forward(patrol.yaw) * 2.2;
    let feet = terrain::point(behind.x, behind.z);
    let sim = sim_with(feet, patrol.yaw, &[Encounter::Camp]);
    let mut pad = with_sword(sim);
    pad.hold(Buttons::CROUCH, 0.3);
    pad.step(Buttons::CROUCH | Buttons::LIGHT, Vec2::ZERO);
    pad.wait(1.3);
    assert!(
        pad.acts
            .contains(PlayerActs::TAKEDOWN | PlayerActs::STEALTH_KILL | PlayerActs::KILL)
    );
    assert!(pad.sim.enemies.get(id).is_none_or(|e| !e.alive()));
    assert_eq!(pad.sim.enemies.alive(Encounter::Camp), 2);
    assert!(pad.sim.enemies.of(Encounter::Camp).all(|e| !e.alert));
    assert_eq!(pad.count(|e| matches!(e, GameEvent::EnemyAlert { .. })), 0);
    assert!(!pad.sim.combat.fighting);
}

#[test]
fn a_stray_shot_does_not_give_her_away() {
    let shoot = |target: Option<u32>| {
        let sim = sim_with(terrain::point(-7.0, -160.0), 0.0, &[Encounter::Camp]);
        let mut pad = Pad::new(sim);
        let id = Encounter::Camp.first_id() + 1;
        pad.sim
            .enemies
            .keep_only(Encounter::Camp, id, &mut pad.sim.physics);
        let trooper = pad.sim.enemies.get_mut(id).unwrap();
        // With its back to her.
        trooper.post(terrain::point(-7.0, -166.0), 0.0);
        let muzzle = pad.sim.player.pos + Vec3::Y * 1.3;
        let dir = (pad.sim.enemies.get(id).unwrap().center() - muzzle).normalize();
        pad.sim
            .combat
            .bullets
            .push(Bullet::from_silver(muzzle, dir, target));
        pad.wait(0.3);
        pad.sim.enemies.get(id).unwrap().alert
    };
    let trooper = Encounter::Camp.first_id() + 1;
    let drone = Encounter::Drones.first_id();
    assert!(!shoot(Some(drone)), "a miss that was meant for a drone");
    assert!(shoot(Some(trooper)) && shoot(None));
}

#[test]
fn soft_aim_stays_in_the_fight() {
    let spot = terrain::point(-7.0, -160.0);
    let mut sim = sim_with(spot, 0.0, &[Encounter::Camp]);
    let first = Encounter::Camp.first_id();
    // One right in front that knows nothing, and maybe one that attacks from the side.
    let calm = sim.enemies.get_mut(first).unwrap();
    calm.post(terrain::point(-7.0, -167.0), 0.0);
    let calm = first;
    let foes = |sim: &Sim| slm_game::combat::aim::foes(&sim.enemies, None);
    let aim = |sim: &Sim| {
        let view = sim.camera.direction();
        slm_game::combat::aim::for_pistols(&foes(sim), view, None, false, |_| true)
            .map(|(foe, _)| foe.id)
    };
    assert_eq!(aim(&sim), Some(calm), "an ambush is helped");
    let other = sim.enemies.get_mut(first + 1).unwrap();
    other.pos = terrain::point(-1.0, -161.0);
    other.alert = true;
    assert_eq!(aim(&sim), None, "somebody else is attacking her");
}

#[test]
fn a_sentry_calls_allies_facing_away() {
    let mut sim = sim_with(Vec3::new(0.0, 0.0, 60.0), 0.0, &[Encounter::Vanguard]);
    let first = Encounter::Vanguard.first_id();
    for i in 0..6 {
        let enemy = sim.enemies.get_mut(first + i).unwrap();
        enemy.awareness = 0.0;
        enemy.yaw = if i == 0 { std::f32::consts::PI } else { 0.0 };
    }
    let mut pad = Pad::new(sim);
    pad.wait(0.3);
    assert!(pad.sim.enemies.get(first).unwrap().awareness > 0.0);
    assert!(
        pad.sim
            .enemies
            .of(Encounter::Vanguard)
            .skip(1)
            .all(|e| e.awareness == 0.0)
    );
    pad.wait(1.5);
    assert!(pad.sim.enemies.of(Encounter::Vanguard).all(|e| e.alert));
    assert_eq!(pad.count(|e| matches!(e, GameEvent::EnemyAlert { .. })), 6);
}

#[test]
fn an_alarm_reaches_the_whole_camp() {
    let post = slm_level::layout().troopers[0].points[0];
    let sim = sim_with(post + Vec3::Z * 9.0, 0.0, &[Encounter::Camp]);
    let mut pad = Pad::new(sim);
    pad.sim.debug.immortal = true;
    pad.hold(Buttons::PISTOLS | Buttons::AIM | Buttons::FIRE, 0.4);
    assert!(pad.acts.contains(PlayerActs::SHOOT_HIT));
    pad.wait(3.0);
    assert!(pad.sim.enemies.of(Encounter::Camp).all(|e| e.alert));
    assert!(pad.sim.combat.fighting);
    assert_eq!(pad.count(|e| matches!(e, GameEvent::CombatStart)), 1);
    assert!(pad.sim.enemies.tokens().holders() <= t::ATTACK_TOKENS);
}

#[test]
fn a_hit_in_the_water_does_not_stop_the_swim() {
    let lake = slm_level::layout().water;
    let feet = Vec3::new(lake.center.x, lake.level - 1.4, lake.center.y);
    let mut pad = Pad::new(sim_with(feet, 0.0, &[]));
    pad.wait(0.5);
    assert_eq!(pad.motion(), Motion::Swim);
    let hit = slm_game::player::Incoming {
        damage: 0.1,
        dir: Vec3::X,
        unblockable: false,
        knocks: true,
        striker: None,
    };
    let answer = pad.sim.player.receive(&hit, 1.0, false);
    assert_eq!(answer, slm_game::player::Answer::Hurt { amount: 0.1 });
    pad.wait(0.05);
    assert_eq!(pad.motion(), Motion::Swim);
}

// --- Failure ------------------------------------------------------------------------------------

#[test]
fn a_defeat_starts_the_same_fight_again() {
    let mut pad = awake_duel(3.0);
    pad.sim
        .enemies
        .get_mut(Encounter::Guardian.first_id())
        .unwrap()
        .health = 60.0;
    pad.sim.player.health = 0.05;
    pad.until(20.0, "a defeat", |sim| {
        matches!(sim.player.state, State::Fallen)
    });
    assert_eq!(pad.count(|e| matches!(e, GameEvent::PlayerDown { .. })), 1);
    pad.wait(1.6);
    assert_eq!(pad.sim.player.health, 1.0);
    assert_eq!(pad.motion(), Motion::Ground);
    assert_eq!(pad.count(|e| matches!(e, GameEvent::PlayerDown { .. })), 1);
    let g = guardian(&pad.sim);
    assert_eq!(g.health, t::GUARDIAN_HEALTH);
    assert!(g.pos.distance(terrain::point(0., -141.5)) < 6.0);
    assert_eq!(
        pad.sim.enemies.status(Encounter::Guardian),
        Status::Fighting
    );
}

#[test]
fn the_pause_menu_puts_everything_back() {
    let mut pad = awake_duel(3.0);
    pad.wait(4.0);
    pad.sim.restart_checkpoint();
    assert_eq!(pad.sim.enemies.status(Encounter::Guardian), Status::Unaware);
    assert!(matches!(guardian(&pad.sim).act, Act::Dormant));
    assert!(pad.sim.combat.bullets.is_empty() && !pad.sim.combat.fighting);
}

#[test]
fn health_returns_only_in_peace_and_vials_work_on_the_move() {
    let mut pad = awake_duel(12.0);
    pad.sim.player.health = 0.4;
    pad.sim.player.vials = 1;
    pad.step(Buttons::empty(), Vec2::ZERO);
    pad.wait(1.0);
    assert_eq!(pad.sim.player.health, 0.4, "no regeneration in a fight");
    let from = pad.sim.player.pos;
    for i in 0..(t::DRINK_TIME / STEP) as u32 {
        let held = if i == 0 {
            Buttons::HEAL
        } else {
            Buttons::empty()
        };
        pad.step(held, Vec2::new(1.0, 0.0));
        if i == 40 {
            assert_eq!(pad.motion(), Motion::Drink);
        }
    }
    assert!(pad.acts.contains(PlayerActs::HEAL));
    assert!((pad.sim.player.health - 0.4 - t::VIAL_HEALTH).abs() < 1e-4);
    assert!(pad.sim.player.pos.distance(from) > 2.0);
    assert_eq!(pad.sim.player.vials, 0);

    let mut pad = Pad::new(clear_field());
    pad.sim.player.health = 0.5;
    pad.wait(6.0);
    assert!(pad.sim.player.health > 0.75);
}

// --- Sanity -------------------------------------------------------------------------------------

/// Random but legal input at every fight of the level.
fn chaos(seed: u64, seconds: f32) -> (Vec3, u64) {
    let mut rng = slm_core::math::Rng::new(seed);
    let actions = Buttons::from_bits_truncate(0xFFF) | Buttons::SWORD | Buttons::PISTOLS;
    let mut digest = 0u64;
    let spots = [
        (terrain::point(0.0, -137.0), Encounter::Guardian),
        (terrain::point(0.0, -150.0), Encounter::Camp),
        (Vec3::new(0.0, 4.0, -206.0), Encounter::Warden),
        (terrain::point(-3.0, -136.0), Encounter::Drones),
        (slm_level::layout().arena_center, Encounter::Arena),
    ];
    let mut last = Vec3::ZERO;
    for (spot, encounter) in spots {
        let mut sim = sim_with(spot, 0.0, &Encounter::ALL);
        if encounter == Encounter::Drones {
            sim.enemies.spawn(encounter, &mut sim.physics);
        }
        if encounter == Encounter::Arena {
            sim.enter_arena(Drill::Waves);
        }
        sim.enemies.wake(encounter, &mut sim.events);
        let mut pad = Pad::new(sim);
        let (mut held, mut stick) = (Buttons::empty(), Vec2::ZERO);
        for i in 0..(seconds / STEP) as u32 {
            if i % 11 == 0 {
                let bits = (rng.next_u64() & rng.next_u64()) as u32;
                held = Buttons::from_bits_truncate(bits) & actions;
                stick = rng.in_circle(1.0);
                pad.sim
                    .camera
                    .look(rng.range(-0.4, 0.4), rng.range(-0.1, 0.1));
            }
            pad.step(held, stick);
            let p = &pad.sim.player;
            assert!(p.pos.is_finite() && p.vel.is_finite() && p.yaw.is_finite());
            assert!((0.0..=1.0).contains(&p.health));
            for e in pad.sim.enemies.iter() {
                assert!(e.pos.is_finite() && e.vel.is_finite() && e.yaw.is_finite());
                assert!((0.0..=1.0).contains(&e.stagger) && e.health >= 0.0);
                assert!(e.pos.y > -40.0, "{:?} fell out of the world", e.kind);
                digest = digest.rotate_left(5) ^ u64::from(e.pos.x.to_bits() ^ e.health.to_bits());
            }
            assert!(pad.sim.enemies.tokens().holders() <= t::ATTACK_TOKENS);
            pad.sim.events.clear();
        }
        last += pad.sim.player.pos;
        digest = digest.rotate_left(9) ^ u64::from(last.x.to_bits() ^ last.z.to_bits());
    }
    (last, digest)
}

#[test]
fn random_fights_stay_sane_and_repeatable() {
    for seed in [3, 17] {
        assert_eq!(chaos(seed, 20.0), chaos(seed, 20.0));
    }
}

#[test]
fn sword_slide_avoids_a_guardian_blow_even_during_a_swing() {
    let mut pad = awake_duel(2.5);
    wait_for_contact(&mut pad, 0.14);
    let health = pad.sim.player.health;
    pad.tap(Buttons::LIGHT);
    pad.tap(Buttons::CROUCH);
    assert_eq!(pad.motion(), Motion::Slide);
    pad.wait(0.17);
    assert_eq!(pad.sim.player.health, health);
    assert!(pad.acts.contains(PlayerActs::DODGE_PERFECT));
}
