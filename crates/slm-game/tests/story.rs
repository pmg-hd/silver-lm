//! Rules of the story that keep a player from getting stuck or from missing a fight.

use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputFrame};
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
fn patrols_and_reserves_already_occupy_their_posts_when_silver_wakes() {
    let mut game = Game::new(Default::default(), Default::default());
    game.begin();
    let start = slm_level::layout().player_start;
    let posts = |game: &Game| {
        game.sim()
            .enemies
            .iter()
            .filter(|e| {
                matches!(
                    e.encounter,
                    Encounter::Vanguard
                        | Encounter::Patrol
                        | Encounter::Drones
                        | Encounter::Relief
                        | Encounter::Guardian
                        | Encounter::Shield
                )
            })
            .map(|e| (e.id, e.pos))
            .collect::<Vec<_>>()
    };
    let initial = posts(&game);
    assert_eq!(initial.len(), 6 + 6 + 8 + 13 + 2);
    assert!(initial.iter().all(|(_, p)| p.distance(start) > 50.));
    wait(&mut game, 5.);
    assert_eq!(initial, posts(&game));
    for (group, size) in [
        (Encounter::Vanguard, 6),
        (Encounter::Patrol, 6),
        (Encounter::Drones, 8),
    ] {
        assert_eq!(game.sim().enemies.status(group), Status::Unaware);
        assert_eq!(game.sim().enemies.alive(group), size);
    }
    game.debug_place(Vec3::new(0., 0., 61.), 0.);
    wait(&mut game, 0.5);
    assert_eq!(
        game.sim().enemies.status(Encounter::Vanguard),
        Status::Unaware
    );
    assert!(
        game.sim()
            .enemies
            .of(Encounter::Vanguard)
            .any(|e| e.awareness > 0.0 && e.awareness < 1.0)
    );
    game.debug_place(Vec3::new(0., 0., 59.), 0.);
    wait(&mut game, 0.6);
    assert_eq!(
        game.sim().enemies.status(Encounter::Vanguard),
        Status::Fighting
    );
    assert_eq!(
        game.sim().enemies.status(Encounter::Patrol),
        Status::Unaware
    );
}

#[test]
fn drones_come_once_after_the_guardian() {
    let mut game = at(CheckpointId::Camp);
    assert_eq!(
        game.sim().enemies.status(Encounter::Drones),
        Status::Defeated
    );
    game = at(CheckpointId::Armoury);
    game.debug_place(slm_level::PISTOL_ALTAR + Vec3::new(0., -0.75, 1.2), 0.);
    wait(&mut game, 0.2);
    game.update(
        &InputFrame {
            held: slm_core::input::Buttons::INTERACT,
            ..Default::default()
        },
        1. / 60.,
    );
    wait(&mut game, 0.5);
    assert!(!game.sim().player.arms.pistols);
    wait(&mut game, 2.);
    assert!(game.sim().player.arms.pistols);
    assert_eq!(game.view().hud.styles_unlocked, 3);
    assert_eq!(game.view().hud.card.unwrap().title_key, "card.pistols");
    assert_eq!(
        game.sim().enemies.status(Encounter::Drones),
        Status::Unaware
    );
    game.debug_place(slm_level::AIRFIELD - Vec3::X * 20., 0.);
    wait(&mut game, 1.);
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
    game.debug_place(slm_level::layout().guardian + Vec3::Z * 8.0, 0.0);
    wait(&mut game, 0.5);
    let sim = game.sim();
    assert!(sim.player.arms.sword && !sim.player.arms.pistols);
    assert!(!sim.level.sword_in_altar);
    assert_eq!(game.view().hud.card.unwrap().title_key, "card.stances");
    assert_eq!(sim.enemies.status(Encounter::Guardian), Status::Fighting);
}

#[test]
fn shrine_guide_leaves_movement_and_both_stances_live() {
    use slm_core::view::CombatStyle;
    let mut game = at(CheckpointId::Shrine);
    game.debug_place(Vec3::new(0.0, 3.0, -121.5), 0.0);
    wait(&mut game, 0.6);
    game.update(
        &InputFrame {
            held: Buttons::INTERACT,
            ..Default::default()
        },
        FRAME,
    );
    wait(&mut game, 2.8);
    let start = game.sim().player.pos;
    assert_eq!(game.view().hud.styles_unlocked, 2);
    assert_eq!(game.view().hud.card.unwrap().title_key, "card.stances");
    for (button, style) in [
        (Buttons::UNARMED, CombatStyle::Unarmed),
        (Buttons::PISTOLS, CombatStyle::Unarmed),
        (Buttons::STYLE_NEXT, CombatStyle::Sword),
    ] {
        game.update(
            &InputFrame {
                held: button,
                ..Default::default()
            },
            FRAME,
        );
        assert_eq!(game.view().hud.style, Some(style));
    }
    for _ in 0..30 {
        game.update(
            &InputFrame {
                move_axis: Vec2::X,
                ..Default::default()
            },
            FRAME,
        );
    }
    assert!(game.sim().player.pos.distance(start) > 0.5);
    assert_eq!(game.view().hud.card.unwrap().title_key, "card.stances");
    wait(&mut game, 10.0);
    assert!(game.view().hud.card.is_none());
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
    game.debug_place(slm_level::layout().guardian + Vec3::Z * 8.0, 0.0);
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
    let mut game = at(CheckpointId::Armoury);
    game.debug_place(slm_level::PISTOL_ALTAR + Vec3::new(0., -0.75, 1.2), 0.);
    wait(&mut game, 0.2);
    game.update(
        &InputFrame {
            held: Buttons::INTERACT,
            ..Default::default()
        },
        FRAME,
    );
    wait(&mut game, 2.5);
    game.debug_place(slm_level::AIRFIELD - Vec3::X * 18., 0.);
    wait(&mut game, 0.1);
    assert_eq!(
        game.sim().enemies.status(Encounter::Drones),
        Status::Unaware
    );
    wait(&mut game, 0.9);
    assert_eq!(
        game.sim().enemies.status(Encounter::Drones),
        Status::Fighting
    );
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
    game.debug_place(slm_level::layout().guardian + Vec3::Z * 6., 0.0);
    wait(&mut game, 3.0);
    assert_eq!(
        game.sim().enemies.status(Encounter::Guardian),
        Status::Fighting
    );
    game.debug_place(Vec3::new(-69., 3., -144.), 0.0);
    wait(&mut game, 0.5);
    assert_eq!(game.sim().level.checkpoint, CheckpointId::Shrine);
    game.debug_win(Encounter::Guardian);
    game.debug_win(Encounter::Shield);
    game.debug_place(slm_level::terrain::point(2.0, -160.0), 0.0);
    wait(&mut game, 0.5);
    assert_eq!(game.sim().level.checkpoint, CheckpointId::Camp);
}

#[test]
fn soren_gets_to_the_charges_while_silver_can_still_move() {
    let mut game = at(CheckpointId::Hall);
    game.debug_win(Encounter::Warden);
    game.debug_place(Vec3::new(0.0, 4.0, -212.0), 0.0);
    let said = lines(&mut game, 34.0, |game| {
        let sim = game.sim();
        let talking = sim
            .story
            .subtitle()
            .is_some_and(|s| s.key == "line.soren.thanks");
        InputFrame {
            move_axis: if talking && sim.player.pos.x < 1.5 {
                Vec2::X
            } else {
                Vec2::ZERO
            },
            ..Default::default()
        }
    });
    let at = |key| {
        said.iter()
            .find(|(_, k)| *k == key)
            .unwrap_or_else(|| panic!("{said:?}"))
            .0
    };
    let elapsed = at("line.charges") - at("line.soren.thanks");
    assert!(elapsed < 23.0, "{said:?}");
    assert!(at("line.soren.people") < at("line.soren.done"));
    assert!(game.sim().player.pos.x > 1.0);
    assert!(game.sim().level.charges_armed);
}

#[test]
fn waiting_at_the_exit_skips_to_sorens_warning() {
    let mut game = at(CheckpointId::Hall);
    game.debug_win(Encounter::Warden);
    game.debug_place(Vec3::new(0.0, 4.0, -226.0), 0.0);
    let said = lines(&mut game, 18.0, |_| InputFrame::default());
    let heard = |key| said.iter().any(|(_, k)| *k == key);
    assert!(!heard("line.soren.people"), "{said:?}");
    assert!(
        heard("line.soren.done") && heard("line.charges"),
        "{said:?}"
    );
    assert!(game.sim().level.charges_armed);
}

/// Cross the threshold during a dodge, with several simulation steps per frame.
fn reach_balcony() -> Game {
    let mut game = at(CheckpointId::EscapeSwing);
    game.debug_place(Vec3::new(-5.9, 12.0, -336.5), 0.0);
    wait(&mut game, 0.2);
    let run = InputFrame {
        move_axis: Vec2::Y,
        held: Buttons::DODGE,
        ..Default::default()
    };
    for _ in 0..30 {
        if game
            .update(&run, 2.0 * FRAME)
            .events
            .contains(&GameEvent::PrologueComplete)
        {
            return game;
        }
    }
    panic!("missed the balcony at {:?}", game.sim().player.pos);
}

#[test]
fn the_shot_owns_silver_and_the_camera_until_the_landing_roll_ends() {
    let mut game = reach_balcony();
    let mut idle = reach_balcony();
    let mut saw_title = false;
    let mut saw_swing = false;
    let mut saw_roll = false;
    let mut saved = 0;
    for i in 0..2160 {
        let buttons = match i % 4 {
            0 => Buttons::JUMP | Buttons::DODGE,
            1 => Buttons::AIM | Buttons::FIRE,
            2 => Buttons::GRAPPLE | Buttons::LIGHT,
            _ => Buttons::CROUCH,
        };
        let input = InputFrame {
            move_axis: Vec2::X,
            look: Vec2::new(0.1, 0.02),
            held: buttons,
            ..Default::default()
        };
        let view = game.update(&input, FRAME);
        assert!(!view.events.contains(&GameEvent::PrologueComplete));
        assert!(
            !view
                .events
                .iter()
                .any(|e| matches!(e, GameEvent::PlayerRespawn { .. }))
        );
        {
            let reference = idle.update(&InputFrame::default(), FRAME);
            assert_eq!(view.camera, reference.camera);
            assert_eq!(view.actors[0].position, reference.actors[0].position);
            assert_eq!(view.actors[0].rotation, reference.actors[0].rotation);
            assert_eq!(view.actors[0].body.motion, reference.actors[0].body.motion);
        }
        let sim = game.sim();
        let player = &sim.player;
        if saw_title {
            saw_swing |= matches!(player.state, slm_game::player::State::Swing(_));
            saw_roll |= matches!(player.state, slm_game::player::State::Roll { .. });
            saved += game
                .view()
                .events
                .iter()
                .filter(|e| **e == GameEvent::Checkpoint)
                .count();
            if game.finished() {
                break;
            }
            if sim.story.card().is_none() {
                continue;
            }
        }
        assert!(player.grounded() && slm_level::layout().finale.contains(player.pos));
        if i >= 240 {
            assert!(
                player.pos.x.abs() < 1.0 && player.pos.z < -345.0,
                "{:?}",
                player.pos
            );
            assert!(player.speed() < 0.01);
            let city = (slm_level::layout().aurelia - player.pos)
                .with_y(0.0)
                .normalize();
            assert!(player.facing().dot(city) > 0.999);
        }
        saw_title |= sim
            .story
            .card()
            .is_some_and(|c| c.title_key == "card.final");
    }
    assert!(saw_title && saw_swing && saw_roll && game.finished());
    assert_eq!(saved, 1);
    assert_eq!(game.sim().level.checkpoint, CheckpointId::Aqueduct);
    assert!(game.sim().finale.is_none());
    assert!(game.sim().level.escape_time().is_none());
    assert_eq!(game.sim().story.card().unwrap().title_key, "card.chapter");
    assert!(game.sim().player.grounded());
    let z = game.sim().player.pos.z;
    for _ in 0..60 {
        game.update(
            &InputFrame {
                move_axis: Vec2::Y,
                ..Default::default()
            },
            FRAME,
        );
    }
    assert!(game.sim().player.pos.z < z - 3.0);
    game.restart_checkpoint();
    wait(&mut game, 1.0);
    assert!(game.sim().player.grounded() && game.sim().finale.is_none());
    let mut loaded = at(CheckpointId::Aqueduct);
    wait(&mut loaded, 1.0);
    assert_eq!(game.sim().player.pos, loaded.sim().player.pos);
    assert!(loaded.sim().player.grounded() && loaded.sim().finale.is_none());
    assert!(loaded.sim().player.arms.pistols);
    assert!(loaded.sim().story.card().is_none());
    assert!(loaded.sim().level.escape_time().is_none());
}

#[test]
fn restarting_during_the_shot_restores_control_and_rearms_the_finale() {
    let mut game = reach_balcony();
    wait(&mut game, 2.0);
    game.restart_checkpoint();
    assert!(game.sim().finale.is_none());
    let start = game.sim().player.pos;
    let run = InputFrame {
        move_axis: Vec2::Y,
        ..Default::default()
    };
    for _ in 0..24 {
        game.update(&run, FRAME);
    }
    assert!(game.sim().player.pos.z < start.z - 1.0);
    game.debug_place(Vec3::new(4.0, 12.0, -338.0), 0.0);
    wait(&mut game, 5.0);
    assert!(game.sim().finale.is_some());
    assert!(game.sim().player.pos.x.abs() < 1.0);
    assert!(game.sim().story.subtitle().is_some());
}
