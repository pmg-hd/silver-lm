//! The entire forecourt roster uses perception and responds to normal player inputs.

use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputFrame};
use slm_core::view::{ActorKind, Motion};
use slm_game::Game;
use slm_game::bot::{Bot, Gait, Section, Step, Until};
use slm_game::enemies::{Encounter, Status};
use slm_game::grapple::Target;
use slm_game::player::State;
use slm_level::{CheckpointId, forecourt, terrain};

const DT: f32 = 1.0 / 60.0;

fn quiet_camp() -> Game {
    let mut game = Game::new(Default::default(), Default::default());
    game.debug_teleport(CheckpointId::Camp);
    game.debug_win(Encounter::Drones);
    game.debug_win(Encounter::Camp);
    game.debug_place(terrain::point(-5.0, -154.0), 0.0);
    game.update(&InputFrame::default(), DT);
    assert_eq!(game.sim().enemies.status(Encounter::Relief), Status::Absent);
    game
}

fn enter(game: &mut Game) {
    game.debug_place(terrain::point(-5.0, -158.0), 0.0);
    game.update(&InputFrame::default(), DT);
    assert!(
        game.sim()
            .enemies
            .of(Encounter::Relief)
            .take(forecourt::POSTS.len())
            .all(|e| e.pos.x.abs() > 7.0)
    );
    for _ in 0..240 {
        game.update(&InputFrame::default(), DT);
    }
    assert!(
        game.sim()
            .enemies
            .of(Encounter::Relief)
            .take(forecourt::POSTS.len())
            .all(|e| e.pos.x.abs() < 5.0)
    );
    game.debug_place(terrain::point(-5.0, forecourt::ENTRY - 1.0), 0.0);
    for _ in 0..15 {
        game.update(&InputFrame::default(), DT);
    }
    let enemies = &game.sim().enemies;
    assert!(
        enemies
            .iter()
            .any(|e| e.encounter == Encounter::Relief && e.awareness > 0.0)
    );
    assert_eq!(enemies.status(Encounter::Relief), Status::Unaware);
    assert_eq!(enemies.alive(Encounter::Relief), 13);
    assert!(enemies.of(Encounter::Relief).all(|e| e.is_brawler()));
}

fn fighter() -> Bot {
    Bot::with_route(vec![Section {
        name: "forecourt",
        from_z: forecourt::ENTRY,
        steps: vec![Step::fight(Encounter::Relief)],
    }])
}

#[test]
fn bypassing_the_riflemen_still_reaches_the_relief() {
    let mut game = Game::new(Default::default(), Default::default());
    game.debug_teleport(CheckpointId::Camp);
    game.debug_win(Encounter::Drones);
    game.debug_place(terrain::point(-5.0, forecourt::ENTRY - 1.0), 0.0);
    game.update(&InputFrame::default(), DT);
    let enemies = &game.sim().enemies;
    assert_eq!(enemies.alive(Encounter::Camp), 3);
    assert_eq!(enemies.alive(Encounter::Relief), 13);
    assert_eq!(enemies.status(Encounter::Relief), Status::Unaware);
}

#[test]
fn one_sighting_reaches_both_flanks_before_anyone_falls() {
    let mut game = quiet_camp();
    enter(&mut game);
    for _ in 0..90 {
        game.update(&InputFrame::default(), DT);
    }
    let guards: Vec<_> = game.sim().enemies.of(Encounter::Relief).collect();
    assert_eq!(guards.len(), 13);
    assert!(guards.iter().all(|e| e.alert && e.alive()));
}

#[test]
fn the_whole_forecourt_can_be_defeated_without_respawns() {
    let mut game = quiet_camp();
    enter(&mut game);
    let roster: Vec<_> = game
        .sim()
        .enemies
        .iter()
        .filter(|e| e.encounter == Encounter::Relief)
        .map(|e| (e.id, e.pos))
        .collect();
    assert_eq!(roster.len(), 13);
    let mut bot = fighter();
    let (mut deaths, mut peak, mut links) = (0, 0, 0);
    let (mut leaps, mut counters, mut throws) = (false, false, 0);
    while !bot.done && bot.time < 90.0 {
        let input = bot.input(&game, DT);
        for event in &game.update(&input, DT).events {
            match event {
                GameEvent::EnemyDeath {
                    kind: ActorKind::Trooper,
                    ..
                } => deaths += 1,
                GameEvent::Throw { .. } => throws += 1,
                GameEvent::EnemyShot { .. } => panic!("the relief fights hand to hand"),
                _ => {}
            }
        }
        let sim = game.sim();
        for guard in sim
            .enemies
            .iter()
            .filter(|e| e.encounter == Encounter::Relief)
        {
            let (_, post) = roster
                .iter()
                .find(|(id, _)| *id == guard.id)
                .expect("unexpected reinforcement");
            if !guard.alert && guard.alive() {
                assert!(guard.pos.distance(*post) < 0.25, "a waiting guard moved");
            }
        }
        peak = peak.max(sim.enemies.alive(Encounter::Relief));
        links = links.max(sim.player.flow.links());
        leaps |= matches!(sim.player.state, State::Leap(_));
        counters |= matches!(sim.player.state, State::Counter(_));
    }
    println!(
        "{} s, {deaths} down, peak {peak}, chain {links}, leap {leaps}, counter {counters}, throws {throws}",
        bot.time
    );
    assert!(bot.done && bot.falls == 0);
    assert_eq!(deaths, 13);
    assert!(peak >= 6 && links >= 3 && leaps && counters && throws > 0);
    assert_eq!(game.sim().level.gate_opening(), 0.0);
    game.restart_checkpoint();
    assert_eq!(
        game.sim().enemies.status(Encounter::Relief),
        Status::Defeated
    );
}

#[test]
fn a_lost_brawl_starts_again_but_the_riflemen_stay_down() {
    let mut game = quiet_camp();
    enter(&mut game);
    let mut bot = fighter();
    while game
        .sim()
        .enemies
        .of(Encounter::Relief)
        .filter(|e| e.alert)
        .count()
        < 4
        && bot.time < 30.0
    {
        let input = bot.input(&game, DT);
        game.update(&input, DT);
    }
    assert!(
        game.sim()
            .enemies
            .of(Encounter::Relief)
            .filter(|e| e.alert)
            .count()
            >= 4
    );
    game.debug_hurt(2.0);
    for _ in 0..240 {
        game.update(&InputFrame::default(), DT);
    }
    assert_eq!(game.sim().level.checkpoint, CheckpointId::Camp);
    assert_eq!(game.sim().enemies.status(Encounter::Camp), Status::Defeated);
    assert_eq!(game.sim().enemies.status(Encounter::Relief), Status::Absent);
    enter(&mut game);
    game.restart_checkpoint();
    enter(&mut game);
}

#[test]
fn the_relief_can_be_left_behind() {
    let mut game = quiet_camp();
    enter(&mut game);
    let ring = slm_level::layout().gate_ring;
    let at = game.sim().player.pos.to_array();
    let mut bot = Bot::with_route(vec![Section {
        name: "slip past the relief",
        from_z: forecourt::ENTRY,
        steps: vec![
            Step::to(
                "look up",
                at,
                Until::Check(|game| {
                    game.sim()
                        .player
                        .grapple
                        .usable()
                        .is_some_and(|h| matches!(h.target, Target::Point(_)))
                }),
            )
            .gait(Gait::Still)
            .look(ring),
            Step::to("pull", at, Until::Motion(|m| m == Motion::Pull))
                .gait(Gait::Still)
                .look(ring)
                .hold(Buttons::GRAPPLE),
            Step::to(
                "wait",
                at,
                Until::Check(|g| g.sim().level.gate_opening() > 0.8),
            )
            .gait(Gait::Still),
            Step::to("between posts", [-2.0, 4.0, -175.0], Until::Near(0.8)).gait(Gait::Sprint),
            Step::to("enter", [0.0, 4.0, -188.0], Until::PastZ(forecourt::EXIT)).gait(Gait::Sprint),
        ],
    }]);
    while !bot.done && bot.time < 15.0 {
        let input = bot.input(&game, DT);
        let view = game.update(&input, DT);
        assert!(
            !view
                .events
                .iter()
                .any(|e| matches!(e, GameEvent::EnemyDeath { .. }))
        );
    }
    assert!(bot.done, "{:?} at {:?}", bot.stuck, game.sim().player.pos);
    assert_eq!(game.sim().level.gate_opening(), 1.0);
    for _ in 0..240 {
        game.update(&InputFrame::default(), DT);
    }
    assert_eq!(
        game.sim().enemies.status(Encounter::Relief),
        Status::Defeated
    );
    assert_eq!(game.sim().enemies.alive(Encounter::Relief), 0);
    game.debug_teleport(CheckpointId::Hall);
    assert_eq!(
        game.sim().enemies.status(Encounter::Relief),
        Status::Defeated
    );
}
