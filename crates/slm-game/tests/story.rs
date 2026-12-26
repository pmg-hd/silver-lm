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
