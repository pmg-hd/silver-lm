//! The camera and the warnings in a crowd, with the showcase bot playing every drill.

use glam::Vec3;
use slm_core::math::{flat, wrap_angle};
use slm_game::bot::Showcase;
use slm_game::combat::{PlayerActs, tuning};
use slm_game::enemies::Act;
use slm_game::physics::group;
use slm_game::scenario::{Drill, Scenario};
use slm_game::{Game, STEP};

#[derive(Debug, Default)]
struct Watch {
    /// Attackers in the moment of the glint: seen, and only announced by an arc.
    seen: u32,
    told: u32,
    missed: u32,
    /// Fastest turn of the view in radians per second, and largest jump of the eye in a step.
    whip: f32,
    jump: f32,
    /// Steps in which the eye moves faster than 15 m/s.
    rush: u32,
    walls: u32,
    crowded: f32,
    hurt: u32,
    kills: u32,
    time: f32,
    /// Moves performed: leaps, counters, throws, throws that hit somebody.
    leaps: u32,
    counters: u32,
    throws: u32,
    dominoes: u32,
}

fn watch(drill: Drill, seed: u64, seconds: f32) -> Watch {
    let mut game = Game::with_scenario(
        Default::default(),
        Default::default(),
        Scenario::Arena(drill),
    );
    let mut bot = Showcase::new(drill, seed);
    let mut w = Watch::default();
    let mut acted = PlayerActs::empty();
    let mut before: Option<(f32, Vec3)> = None;
    let mut glint: Vec<u32> = Vec::new();
    while w.time < seconds && !bot.done() {
        let input = bot.input(&game, STEP);
        game.update(&input, STEP);
        w.time += STEP;
        let view = game.view();
        let camera = view.camera;
        let forward = camera.rotation * Vec3::NEG_Z;
        let respawn = view.events.iter().any(|e| {
            use slm_core::events::GameEvent::*;
            w.hurt += u32::from(matches!(e, PlayerHurt { .. }));
            w.leaps += u32::from(matches!(e, Leap { .. }));
            w.throws += u32::from(matches!(e, Throw { .. }));
            w.kills += u32::from(matches!(e, EnemyDeath { .. }));
            matches!(e, PlayerRespawn { .. })
        });
        let yaw = game.sim().camera.direction().yaw;
        if let Some((old, eye)) = before
            && !respawn
        {
            w.whip = w.whip.max(wrap_angle(yaw - old).abs() / STEP);
            let moved = eye.distance(camera.position);
            w.jump = w.jump.max(moved);
            w.rush += u32::from(moved > 15.0 * STEP);
        }
        before = Some((yaw, camera.position));
        let sim = game.sim();
        // A stop on impact shows the same step again.
        let acts = sim.combat.acts - acted;
        acted = sim.combat.acts;
        w.counters += u32::from(acts.contains(PlayerActs::COUNTER));
        w.dominoes += u32::from(acts.contains(PlayerActs::THROW_HIT));
        let chest = sim.player.pos + Vec3::Y * 1.2;
        w.walls += u32::from(!sim.physics.clear(chest, camera.position, group::OPAQUE));
        w.crowded += STEP * f32::from(u8::from(sim.camera_ask.group.is_some()));
        for foe in sim.enemies.iter() {
            // A blow from too far away will not reach her.
            let near = foe
                .blow_range()
                .is_some_and(|reach| flat(foe.pos - sim.player.pos).length() < reach);
            let due = near
                && matches!(foe.act, Act::Swing(_))
                && foe.contact_in().is_some_and(|s| s <= tuning::PARRY_LEAD);
            if !due {
                glint.retain(|id| *id != foe.id);
                continue;
            }
            if glint.contains(&foe.id) {
                continue;
            }
            glint.push(foe.id);
            let to = foe.center() - camera.position;
            let half = (camera.fov_y * 0.5).tan() * 16.0 / 9.0;
            let deep = to.dot(forward);
            let side = to.dot(camera.rotation * Vec3::X);
            if deep > 0.3 && side.abs() < deep * half {
                w.seen += 1;
            } else if view
                .hud
                .warnings
                .iter()
                .any(|a| flat(a.pos - foe.center()).length() < 0.6)
            {
                w.told += 1;
            } else {
                w.missed += 1;
            }
        }
    }
    w
}

#[test]
fn whoever_strikes_is_in_the_picture_or_announced() {
    let (mut seen, mut told) = (0, 0);
    for drill in Drill::ALL {
        // Include leaps where the follow-up punch goes around a column.
        let seeds = if drill == Drill::Leap { 9 } else { 3 };
        for seed in 1..=seeds {
            let w = watch(drill, seed, 60.0);
            println!("{} {seed}: {w:?}", drill.name());
            assert_eq!(w.missed, 0, "{drill:?} {seed}");
            assert_eq!(w.walls, 0, "Silver was hidden in {drill:?} {seed}");
            // The thumb of the bot turns at most this fast, and the camera adds its own.
            assert!(w.whip < 2.6, "{drill:?} {seed}: {}", w.whip);
            // Even when she lands in front of a column, the rush should be brief.
            let rush = w.rush as f32 * STEP / w.time;
            assert!(rush < 0.03, "{drill:?} {seed}: {rush}");
            seen += w.seen;
            told += w.told;
        }
    }
    // The warning is for the exception.
    assert!(seen > 8 * told, "{seen} seen, {told} told");
}
