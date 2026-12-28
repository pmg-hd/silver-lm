//! React to what reaches a rendered frame, through the same button as a player.
//! No synthetic strikes, forced guard states or knowledge of when an attack starts.

use std::f32::consts::PI;

use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputFrame};
use slm_core::ui_model::PromptGlyph;
use slm_core::view::Quarter;
use slm_game::Game;
use slm_game::combat::tuning;
use slm_game::enemies::Encounter;
use slm_game::scenario::{Drill, Scenario, arena_spot};
use slm_level::CheckpointId;

const FRAME: f32 = 1.0 / 60.0;

fn duel(foe: Encounter) -> Game {
    let mut game = Game::new(Default::default(), Default::default());
    game.begin();
    match foe {
        Encounter::Guardian => game.debug_place(slm_level::layout().guardian + Vec3::Z * 8.0, 0.0),
        Encounter::Warden => enter_hall(&mut game),
        _ => unreachable!(),
    }
    game
}

fn enter_hall(game: &mut Game) {
    game.debug_teleport(CheckpointId::Hall);
    game.debug_place(Vec3::new(0.0, 4.0, -203.0), 0.0);
}

fn parry_button(game: &Game) -> bool {
    game.view().hud.prompts.iter().any(|prompt| {
        if prompt.glyph != PromptGlyph::Press(Buttons::PARRY) || prompt.alpha <= 0.0 {
            return false;
        }
        assert_eq!(prompt.alpha, 1.0, "no fading lead-in to a tap");
        assert_eq!(prompt.ring, None, "no countdown to wait through");
        true
    })
}

fn wait_for(game: &mut Game, dt: f32, cue: impl Fn(&Game) -> bool) {
    // Keep looking away from the ambush. Left idle, the camera follows the nearest soldier.
    let mut input = InputFrame::default();
    if game.sim().scenario.is_arena() {
        input.look = Vec2::new(0.0, -0.04 * dt);
    }
    for _ in 0..(15.0 / dt) as usize {
        game.update(&input, dt);
        if cue(game) {
            return;
        }
    }
    panic!("no cue in 15 seconds");
}

/// Press once on the very next input frame, or after a short human reaction time.
fn answer(game: &mut Game, dt: f32, reaction: f32, counter: bool) {
    let (_, left) = game
        .sim()
        .enemies
        .next_contact()
        .expect("an incoming attack");
    assert!(
        (reaction..=tuning::PARRY_WINDOW).contains(&left),
        "cue appeared {left:.3}s before contact, reaction {reaction:.3}s"
    );
    let health = game.sim().player.health;
    for _ in 0..(reaction / dt).round() as usize {
        game.update(&InputFrame::default(), dt);
    }
    for frame in 0..(0.6 / dt) as usize {
        let input = InputFrame {
            held: if frame == 0 {
                Buttons::PARRY
            } else {
                Buttons::empty()
            },
            pressed: if frame == 0 {
                Buttons::PARRY
            } else {
                Buttons::empty()
            },
            released: if frame == 1 {
                Buttons::PARRY
            } else {
                Buttons::empty()
            },
            ..Default::default()
        };
        game.update(&input, dt);
        assert!(
            !parry_button(game),
            "the tap must dismiss the prompt immediately"
        );
        assert_eq!(
            game.sim().player.health,
            health,
            "the advertised parry leaked damage"
        );
        for event in &game.view().events {
            if let GameEvent::Parry {
                perfect, turned, ..
            } = event
            {
                assert!(*perfect, "only blocked when tapping after {reaction:.3}s");
                assert_eq!(*turned, counter);
                return;
            }
        }
    }
    panic!("no parry after a tap {reaction:.3}s after the cue");
}

#[test]
fn first_visible_button_works_in_both_duels() {
    for foe in [Encounter::Guardian, Encounter::Warden] {
        for (dt, reaction) in [(FRAME, 0.0), (1.0 / 30.0, 0.18)] {
            let mut game = duel(foe);
            wait_for(&mut game, dt, parry_button);
            let (attacker, _) = game.sim().enemies.next_contact().unwrap();
            assert_eq!(attacker, foe.first_id());
            answer(&mut game, dt, reaction, false);
        }
    }
}

#[test]
fn missing_the_tutorial_still_leaves_only_the_glint_on_later_blows() {
    let mut game = duel(Encounter::Guardian);
    wait_for(&mut game, FRAME, parry_button);
    // Let this attack actually hit. The lesson is still unlearnt.
    for _ in 0..60 {
        game.update(&InputFrame::default(), FRAME);
    }
    assert!(game.sim().player.health < 1.0);
    for hall in [false, true] {
        if hall {
            enter_hall(&mut game);
        }
        wait_for(&mut game, FRAME, |g| {
            assert!(!parry_button(g), "the tutorial button appeared again");
            g.view().events.iter().any(|e| {
                matches!(
                    e,
                    GameEvent::EnemyTelegraph {
                        unblockable: false,
                        ..
                    }
                )
            })
        });
        answer(&mut game, FRAME, 0.0, false);
    }
}

#[test]
fn first_melee_marker_works_in_front_and_behind() {
    for (drill, yaw, behind) in [(Drill::Waves, 0.0, false), (Drill::Counter, PI, true)] {
        for reaction in [0.0, 0.18] {
            let mut game = Game::with_scenario(
                Default::default(),
                Default::default(),
                Scenario::Arena(drill),
            );
            game.debug_place(arena_spot().feet, yaw);
            wait_for(&mut game, FRAME, |g| {
                let hud = &g.view().hud;
                let onscreen = hud.enemies.iter().find_map(|e| e.attack);
                let offscreen = hud.warnings.first().copied();
                let Some(warning) = onscreen.or(offscreen) else {
                    return false;
                };
                let player = &g.sim().player;
                let side = Quarter::of(player.yaw, warning.pos - player.pos);
                assert_eq!(offscreen.is_some(), behind, "{drill:?} from {side:?}");
                assert_eq!(side == Quarter::Back, behind, "{drill:?} from {side:?}");
                assert!(!warning.unblockable);
                true
            });
            answer(&mut game, FRAME, reaction, behind);
        }
    }
}
