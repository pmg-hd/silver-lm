//! The arena and the calls with which Silver and her enemies share a move.

mod common;

use glam::Vec3;
use rapier3d::prelude::Ball;
use slm_core::duet::{DuetId, DuetRole, Mark, duet};
use slm_core::events::GameEvent;
use slm_core::input::InputFrame;
use slm_core::view::{ActorKind, Motion, PropKind};
use slm_game::bot::Showcase;
use slm_game::enemies::{Act, Encounter, Status};
use slm_game::physics::group;
use slm_game::scenario::{Drill, Scenario};
use slm_game::{Game, STEP};
use slm_level::DynamicId;

fn arena(drill: Drill) -> Game {
    Game::with_scenario(
        Default::default(),
        Default::default(),
        Scenario::Arena(drill),
    )
}

#[test]
fn every_drill_opens_in_a_closed_hall_and_leaves_the_journey_alone() {
    for drill in Drill::ALL {
        assert_eq!(Drill::named(drill.name()), Some(drill));
        let mut game = arena(drill);
        let layout = slm_level::layout();
        let mut showcase = Showcase::new(drill, 1);
        for _ in 0..60 * 20 {
            let input = showcase.input(&game, 1.0 / 60.0);
            let view = game.update(&input, 1.0 / 60.0);
            let saved = |e: &GameEvent| {
                matches!(
                    e,
                    GameEvent::Checkpoint | GameEvent::PrologueComplete | GameEvent::Line { .. }
                )
            };
            assert!(!view.events.iter().any(saved));
            assert!(view.hud.prompts.is_empty() && view.hud.card.is_none());
        }
        let sim = game.sim();
        assert!(sim.enemies.iter().all(|e| e.encounter == Encounter::Arena));
        assert!(sim.level.barrier_is_up(DynamicId::ArenaEntry));
        assert!(sim.level.barrier_is_up(DynamicId::ArenaExit));
        assert!(sim.player.pos.distance(layout.arena_center) < layout.arena_radius);
        assert!(!game.finished());
    }
}

#[test]
fn a_new_attempt_brings_everybody_back() {
    let mut game = arena(Drill::Leap);
    let count = |game: &Game| game.sim().enemies.alive(Encounter::Arena);
    let all = count(&game);
    assert!(all >= 2);
    assert_eq!(
        game.sim().enemies.status(Encounter::Arena),
        Status::Fighting
    );
    game.debug_win(Encounter::Arena);
    assert_eq!(count(&game), 0);
    game.restart_checkpoint();
    game.update(&InputFrame::default(), 0.05);
    assert_eq!(count(&game), all);
}

#[test]
fn whoever_is_held_follows_her_clock_and_never_stays_held() {
    let mut game = arena(Drill::Throw);
    let mut pad = common::Pad::new(common::clear_field());
    // A trooper of the camp, brought to the open field.
    let encounter = Encounter::Camp;
    pad.sim.enemies.spawn(encounter, &mut pad.sim.physics);
    let id = encounter.first_id();
    let (whirl, yaw) = (duet(DuetId::ThrowWhirl), 0.7);
    let anchor = pad.sim.player.pos;
    let mut clock = whirl.mark(Mark::Grip);
    while clock < whirl.mark(Mark::Release) {
        let foe = pad.sim.enemies.get_mut(id).unwrap();
        foe.hold(DuetId::ThrowWhirl, anchor, yaw, clock);
        pad.wait(STEP);
        let foe = pad.sim.enemies.get(id).unwrap();
        let (feet, _) = whirl.place(DuetRole::Partner, clock, anchor, yaw);
        assert!(foe.pos.distance(feet) < 1e-3);
        let view = foe.view();
        assert_eq!(
            view.body.motion,
            Motion::Duet {
                id: DuetId::ThrowWhirl,
                role: DuetRole::Partner
            }
        );
        assert_eq!(view.body.duet.map(|d| d.clock), Some(clock));
        assert!(view.loadout.disarmed);
        let foes = slm_game::combat::aim::foes(&pad.sim.enemies, None);
        assert!(foes.iter().all(|f| f.id != id));
        clock += STEP;
    }
    // Thrown, he flies and comes down.
    let from = pad.sim.enemies.get(id).unwrap().pos;
    let foe = pad.sim.enemies.get_mut(id).unwrap();
    foe.hurl(Vec3::new(9.0, 3.0, 0.0), 1);
    pad.wait(0.1);
    let foe = pad.sim.enemies.get(id).unwrap();
    assert!(matches!(foe.act, Act::Thrown { .. }) && foe.pos.y > from.y);
    pad.wait(1.0);
    let foe = pad.sim.enemies.get(id).unwrap();
    assert!(matches!(foe.act, Act::Floored { .. }), "{:?}", foe.act);
    assert!(foe.pos.distance(from) > 2.0);

    // Forgotten in the middle of it, he falls out of it.
    let foe = pad.sim.enemies.get_mut(id).unwrap();
    foe.hold(DuetId::ThrowWhirl, anchor, yaw, 0.3);
    pad.wait(0.05);
    let foe = pad.sim.enemies.get(id).unwrap();
    assert!(!foe.in_her_hands(), "{:?}", foe.act);

    // The picture knows who has a rifle.
    let view = game.update(&InputFrame::default(), 0.05);
    let mut soldiers = view.actors.iter().filter(|a| a.kind == ActorKind::Trooper);
    assert!(soldiers.all(|a| !a.loadout.disarmed));
}

/// Beaten in the middle of it, everything is as at the first attempt.
#[test]
fn a_defeat_starts_the_drill_again() {
    for drill in Drill::ALL {
        let mut game = arena(drill);
        let places = |game: &Game| {
            let sim = game.sim();
            let mut all: Vec<Vec3> = sim.enemies.iter().map(|e| e.pos).collect();
            all.extend(crates(game));
            all
        };
        let first = places(&game);
        let mut showcase = Showcase::new(drill, 3);
        for _ in 0..60 * 8 {
            let input = showcase.input(&game, 1.0 / 60.0);
            game.update(&input, 1.0 / 60.0);
        }
        // Nobody answers for her any more.
        game.debug_hurt(5.0);
        let mut back = false;
        for _ in 0..60 * 12 {
            let view = game.update(&InputFrame::default(), 1.0 / 60.0);
            back = view
                .events
                .iter()
                .any(|e| matches!(e, GameEvent::PlayerRespawn { .. }));
            if back {
                break;
            }
        }
        assert!(back, "{drill:?}");
        let sim = game.sim();
        assert_eq!(sim.player.health, 1.0);
        assert!(!sim.player.is_invulnerable());
        assert!(sim.enemies.iter().all(|e| !e.in_her_hands()));
        let now = places(&game);
        assert_eq!(now.len(), first.len());
        let moved = now
            .iter()
            .zip(&first)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f32::max);
        // A few steps have gone by since.
        assert!(moved < 0.2, "{drill:?}: {moved}");
    }
}

/// Crates of the hall, wherever they are.
fn crates(game: &Game) -> Vec<Vec3> {
    let layout = slm_level::layout();
    let mut found: Vec<Vec3> = game
        .view()
        .props
        .iter()
        .filter(|p| p.kind == PropKind::Crate)
        .map(|p| p.transform.w_axis.truncate())
        .filter(|p| p.distance(layout.arena_center) < layout.arena_radius)
        .collect();
    found.sort_by(|a, b| a.x.total_cmp(&b.x));
    found
}

#[test]
fn crates_stand_free_of_columns_and_of_where_she_starts() {
    let game = arena(Drill::Throw);
    let crates = crates(&game);
    assert_eq!(crates.len(), 6);
    let sim = game.sim();
    for at in &crates {
        assert!(at.distance(sim.player.pos) > 2.5);
        let lid = Ball::new(0.3);
        assert!(
            !sim.physics
                .overlaps(&lid, *at + Vec3::Y * 0.95, group::STATIC)
        );
    }
}
