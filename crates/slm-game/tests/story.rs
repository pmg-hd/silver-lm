//! Rules of the story that keep a player from getting stuck or from missing a fight.

use glam::Vec3;
use slm_core::input::InputFrame;
use slm_game::Game;
use slm_game::enemies::{Encounter, Status};
use slm_level::{CheckpointId, DynamicId};

const FRAME: f32 = 1.0 / 60.0;

fn at(checkpoint: CheckpointId) -> Game {
    let mut game = Game::new(Default::default(), Default::default());
    game.debug_teleport(checkpoint);
    game.debug_flags().immortal = true;
    game
}

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / FRAME) as u32 {
        game.update(&InputFrame::default(), FRAME);
    }
}

fn entry_is_up(game: &Game) -> bool {
    game.sim().level.barrier_is_up(DynamicId::ArenaEntry)
}

#[test]
fn the_arena_closes_behind_her_and_stays_closed() {
    let mut game = at(CheckpointId::Hall);
    wait(&mut game, 1.0);
    assert!(!entry_is_up(&game), "open before the fight");
    game.debug_place(Vec3::new(0.0, 4.0, -201.0), 0.0);
    wait(&mut game, 0.5);
    assert_eq!(
        game.sim().enemies.status(Encounter::Warden),
        Status::Fighting
    );
    assert!(entry_is_up(&game));
    // Backing up against the curtain does not open it.
    game.debug_place(Vec3::new(0.0, 4.0, -195.9), 0.0);
    wait(&mut game, 0.5);
    assert!(entry_is_up(&game));
    // Whoever ends up outside gets in again.
    game.debug_place(Vec3::new(0.0, 4.0, -187.0), 0.0);
    wait(&mut game, 0.2);
    assert!(!entry_is_up(&game));
}

#[test]
fn restarting_the_fight_opens_the_arena() {
    let mut game = at(CheckpointId::Hall);
    game.debug_place(Vec3::new(0.0, 4.0, -201.0), 0.0);
    wait(&mut game, 1.0);
    assert!(entry_is_up(&game));
    game.restart_checkpoint();
    wait(&mut game, 0.5);
    assert!(!entry_is_up(&game));
    assert_eq!(
        game.sim().enemies.status(Encounter::Warden),
        Status::Unaware
    );
}

#[test]
fn drones_come_once_after_the_guardian() {
    let mut game = at(CheckpointId::Camp);
    game.debug_place(slm_level::terrain::point(0.0, -136.0), 0.0);
    wait(&mut game, 8.0);
    assert_eq!(
        game.sim().enemies.status(Encounter::Drones),
        Status::Fighting
    );
    // Seen from the duel ring, the patrol minds its own business.
    assert_eq!(game.sim().enemies.status(Encounter::Camp), Status::Unaware);
}

#[test]
fn the_sword_does_not_stay_behind() {
    let mut game = Game::new(Default::default(), Default::default());
    game.begin();
    game.debug_place(slm_level::terrain::point(0.0, -133.5), 0.0);
    wait(&mut game, 0.5);
    let sim = game.sim();
    assert!(sim.player.arms.sword && sim.player.arms.pistols);
    assert!(!sim.level.sword_in_altar);
    assert_eq!(sim.enemies.status(Encounter::Guardian), Status::Fighting);
}

/// Seconds at which each line starts while `play` is at the controls.
fn lines(
    game: &mut Game,
    seconds: f32,
    mut play: impl FnMut(&Game) -> InputFrame,
) -> Vec<(f32, &'static str)> {
    let mut said = Vec::new();
    for i in 0..(seconds / FRAME) as u32 {
        let input = play(game);
        for event in &game.update(&input, FRAME).events {
            if let slm_core::events::GameEvent::Line { key, .. } = event {
                said.push((i as f32 * FRAME, *key));
            }
        }
    }
    said
}

/// She takes the sword over the voices of her sisters and runs into the duel. Nobody goes on about
/// the altar, and the advice about the glint is heard.
#[test]
fn a_hurried_player_hears_what_matters_now() {
    let mut game = at(CheckpointId::Shrine);
    game.debug_place(Vec3::new(0.0, 2.6, -113.0), 0.0);
    let mut said = lines(&mut game, 1.0, |_| InputFrame::default());
    game.debug_place(Vec3::new(0.0, 3.0, -120.6), 0.0);
    said.extend(lines(&mut game, 3.4, |game| InputFrame {
        held: match game.sim().player.time > 0.5 {
            true => slm_core::input::Buttons::INTERACT,
            false => Default::default(),
        },
        ..Default::default()
    }));
    assert!(game.sim().player.arms.sword);
    assert!(
        said.iter().any(|(_, k)| *k == "line.shrine.blade"),
        "{said:?}"
    );
    game.debug_place(slm_level::terrain::point(0.0, -133.5), 0.0);
    let duel = lines(&mut game, 20.0, |_| InputFrame::default());
    let at = |key: &str| duel.iter().find(|(_, k)| *k == key).map(|(t, _)| *t);
    assert!(
        at("line.guardian.friend").is_some_and(|t| t < 3.0),
        "{duel:?}"
    );
    assert!(at("line.echo.parry").is_some(), "{duel:?}");
    said.extend(duel);
    assert!(
        said.iter().all(|(_, k)| *k != "line.shrine.denial"),
        "{said:?}"
    );
}

/// Running on after the guardian brings the drones, not the soldiers.
#[test]
fn the_camp_stays_out_of_the_drone_fight() {
    let mut game = at(CheckpointId::Camp);
    game.debug_place(slm_level::terrain::point(0.0, -147.0), 0.0);
    let said = lines(&mut game, 14.0, |_| InputFrame {
        held: slm_core::input::Buttons::AIM | slm_core::input::Buttons::FIRE,
        ..Default::default()
    });
    assert_eq!(game.sim().enemies.status(Encounter::Camp), Status::Unaware);
    assert!(
        said.iter().all(|(_, k)| !k.starts_with("line.trooper.")),
        "{said:?}"
    );
}

/// The jokes about falling are for falls.
#[test]
fn nobody_laughs_at_a_defeat() {
    let mut game = at(CheckpointId::Hall);
    game.debug_flags().immortal = false;
    game.debug_place(Vec3::new(0.0, 4.0, -203.0), 0.0);
    let mut defeats = 0;
    let said = lines(&mut game, 60.0, |game| {
        let down = |e: &slm_core::events::GameEvent| {
            matches!(e, slm_core::events::GameEvent::PlayerDown { .. })
        };
        defeats += game.view().events.iter().filter(|e| down(e)).count();
        InputFrame::default()
    });
    assert!(defeats > 0);
    assert!(
        said.iter().all(|(_, k)| !k.starts_with("line.fall.")),
        "{said:?}"
    );
}

/// Through the grass or along the lake, a defeat at the gate does not go back to the shrine.
#[test]
fn every_way_through_the_garden_reaches_the_camp_checkpoint() {
    for x in [-14.0, 11.0] {
        let mut game = at(CheckpointId::Shrine);
        for z in [-128.0, -168.0] {
            game.debug_place(slm_level::terrain::point(x, z), 0.0);
            wait(&mut game, 0.3);
        }
        assert_eq!(game.sim().level.checkpoint, CheckpointId::Camp, "x {x}");
    }
}

/// Stepping around the statue is not getting past it: *Continue* must not skip the duel.
#[test]
fn the_camp_is_not_reached_in_the_middle_of_the_duel() {
    let mut game = at(CheckpointId::Shrine);
    game.debug_flags().immortal = true;
    game.debug_place(slm_level::terrain::point(0.0, -136.0), 0.0);
    wait(&mut game, 3.0);
    assert_eq!(
        game.sim().enemies.status(Encounter::Guardian),
        Status::Fighting
    );
    game.debug_place(slm_level::terrain::point(2.0, -144.0), 0.0);
    wait(&mut game, 0.5);
    assert_eq!(game.sim().level.checkpoint, CheckpointId::Shrine);
    game.debug_place(slm_level::terrain::point(2.0, -160.0), 0.0);
    wait(&mut game, 0.5);
    assert_eq!(game.sim().level.checkpoint, CheckpointId::Camp);
}
