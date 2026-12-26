//! The tutorial keeps its promises: it helps who hesitates and never bothers who does not.

use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputFrame};
use slm_core::settings::{GameplaySettings, HintMode};
use slm_core::ui_model::{PromptAnchor, PromptGlyph};
use slm_core::view::{ActorKind, Motion};
use slm_game::Game;
use slm_game::bot::{self, Bot};
use slm_game::enemies::Encounter;
use slm_level::Lesson;

const FRAME: f32 = 1.0 / 60.0;

fn game(hints: HintMode) -> Game {
    let gameplay = GameplaySettings {
        hints,
        ..Default::default()
    };
    Game::new(gameplay, Default::default())
}

/// What the player saw while standing still, with the second in which it first appeared.
#[derive(Default, Debug)]
struct Seen {
    echo: Option<f32>,
    glyph: Option<f32>,
    word: Option<f32>,
    thought: Option<f32>,
    echoes: Vec<u32>,
    motions: Vec<Motion>,
}

fn watch(game: &mut Game, input: &InputFrame, seconds: f32) -> Seen {
    let mut seen = Seen::default();
    for i in 0..(seconds / FRAME) as usize {
        let now = (i + 1) as f32 * FRAME;
        let view = game.update(input, FRAME);
        for echo in view.actors.iter().filter(|a| a.kind == ActorKind::Echo) {
            seen.echo.get_or_insert(now);
            if !seen.echoes.contains(&echo.id) {
                seen.echoes.push(echo.id);
            }
            if seen.motions.last() != Some(&echo.body.motion) {
                seen.motions.push(echo.body.motion);
            }
            assert!(echo.fx.ghost > 0.9);
        }
        if let Some(prompt) = view.hud.prompts.first() {
            seen.glyph.get_or_insert(now);
            if prompt.label.is_some() {
                seen.word.get_or_insert(now);
            }
        }
        for event in &view.events {
            if let GameEvent::Line { key, .. } = event
                && key.starts_with("line.think.")
            {
                seen.thought.get_or_insert(now);
            }
        }
        assert_eq!(
            view.atmosphere.time_scale, 1.0,
            "the game never slows down to teach"
        );
        assert!(view.hud.prompts.len() <= 1, "one hint at a time");
    }
    seen
}

fn near(value: Option<f32>, expected: f32) -> bool {
    value.is_some_and(|v| (v - expected).abs() < 0.15)
}

/// Places on dry ground in front of each traversal lesson.
const SPOTS: [(Lesson, [f32; 3]); 7] = [
    (Lesson::Vault, [0.0, 0.0, -13.0]),
    (Lesson::Jump, [0.0, 0.0, -32.0]),
    (Lesson::Slide, [0.0, -0.3, -40.5]),
    (Lesson::WallRun, [0.0, -0.3, -45.0]),
    (Lesson::Climb, [0.0, -0.3, -64.0]),
    (Lesson::Swing, [0.0, 2.9, -78.0]),
    (Lesson::Pull, [0.0, 4.0, -178.0]),
];

#[test]
fn hesitation_climbs_the_ladder_at_the_documented_times() {
    for (lesson, spot) in SPOTS {
        let mut game = game(HintMode::Adaptive);
        // The patrol sees the gate, and being shot at is no moment for lessons.
        game.debug_win(Encounter::Camp);
        game.debug_place(spot.into(), 0.0);
        let seen = watch(&mut game, &InputFrame::default(), 32.0);
        println!(
            "{lesson:?}: {:?} {:?} {:?} {:?}",
            seen.echo, seen.glyph, seen.word, seen.thought
        );
        assert!(near(seen.echo, 2.5), "{lesson:?}: echo at {:?}", seen.echo);
        assert!(
            near(seen.glyph, 9.0),
            "{lesson:?}: glyph at {:?}",
            seen.glyph
        );
        assert!(near(seen.word, 18.0), "{lesson:?}: word at {:?}", seen.word);
        assert!(
            seen.thought.is_some_and(|t| t >= 18.0),
            "{lesson:?}: {:?}",
            seen.thought
        );
        assert!(seen.echoes.len() >= 2, "{lesson:?}: the echo comes back");
        let expected = |m: &Motion| match lesson {
            Lesson::Vault => *m == Motion::Vault,
            Lesson::Jump => *m == Motion::JumpStart,
            Lesson::Slide => *m == Motion::Slide,
            Lesson::WallRun => matches!(m, Motion::WallRun { .. }),
            Lesson::Climb => *m == Motion::LedgeClimb,
            Lesson::Swing => *m == Motion::Swing,
            _ => *m == Motion::Pull,
        };
        assert!(
            seen.motions.iter().any(expected),
            "{lesson:?}: {:?}",
            seen.motions
        );
    }
}

#[test]
fn waking_up_is_the_first_lesson() {
    let mut game = game(HintMode::Adaptive);
    game.begin();
    let seen = watch(&mut game, &InputFrame::default(), 24.0);
    let up = slm_game::player::WAKE_TIME;
    assert!(
        near(seen.echo, up + 2.5) && near(seen.glyph, up + 9.0),
        "{seen:?}"
    );
    let glyph = game.view().hud.prompts[0];
    assert_eq!(glyph.glyph, PromptGlyph::Move);
    assert_eq!(glyph.anchor, PromptAnchor::BesidePlayer);
}

#[test]
fn hint_modes_are_respected() {
    let mut quiet = game(HintMode::EchoesOnly);
    quiet.debug_place(Vec3::new(0.0, 0.0, -32.0), 0.0);
    let seen = watch(&mut quiet, &InputFrame::default(), 25.0);
    assert!(near(seen.echo, 2.5) && seen.glyph.is_none() && seen.thought.is_none());

    let mut off = game(HintMode::Off);
    off.debug_place(Vec3::new(0.0, 0.0, -32.0), 0.0);
    let seen = watch(&mut off, &InputFrame::default(), 25.0);
    assert!(seen.echo.is_none() && seen.glyph.is_none() && seen.thought.is_none());
}

/// Jumping on the spot, away from any gap, is enough to never hear about jumping again.
#[test]
fn a_move_done_anywhere_is_learnt_for_good() {
    let mut game = game(HintMode::Adaptive);
    game.debug_place(Vec3::ZERO, 0.0);
    let jump = InputFrame {
        held: Buttons::JUMP,
        pressed: Buttons::JUMP,
        ..Default::default()
    };
    game.update(&jump, FRAME);
    watch(&mut game, &InputFrame::default(), 1.0);
    assert!(game.sim().director.has_learnt(Lesson::Jump));
    game.debug_place(Vec3::new(0.0, 0.0, -32.0), 0.0);
    let seen = watch(&mut game, &InputFrame::default(), 20.0);
    assert!(seen.echo.is_none() && seen.glyph.is_none(), "{seen:?}");
}

/// Doing what the echo shows dissolves it on the spot and takes the glyph away.
#[test]
fn performing_the_move_answers_the_echo() {
    let mut game = game(HintMode::Adaptive);
    game.debug_place(Vec3::new(0.0, 0.0, -32.0), 0.0);
    let seen = watch(&mut game, &InputFrame::default(), 10.0);
    assert!(seen.glyph.is_some());
    let jump = InputFrame {
        move_axis: Vec2::Y,
        held: Buttons::JUMP,
        pressed: Buttons::JUMP,
        ..Default::default()
    };
    let view = game.update(&jump, FRAME);
    let fulfilled = view
        .events
        .iter()
        .any(|e| matches!(e, GameEvent::EchoFulfilled { .. }));
    assert!(fulfilled, "the echo approves");
    for _ in 0..40 {
        game.update(&InputFrame::default(), FRAME);
    }
    let view = game.view();
    assert!(view.hud.prompts.is_empty());
    assert!(view.actors.iter().all(|a| a.kind != ActorKind::Echo));
}

/// Falling into a gap and trying again counts as hesitation.
#[test]
fn falls_bring_help_sooner() {
    let mut game = game(HintMode::Adaptive);
    game.debug_place(Vec3::new(0.0, 0.0, -33.0), 0.0);
    let run = InputFrame {
        move_axis: Vec2::Y,
        ..Default::default()
    };
    // The event of being placed there is still in the queue.
    game.update(&InputFrame::default(), FRAME);
    let mut falls = 0;
    for _ in 0..(6.0 / FRAME) as usize {
        let view = game.update(&run, FRAME);
        falls += view
            .events
            .iter()
            .filter(|e| matches!(e, GameEvent::PlayerRespawn { .. }))
            .count();
    }
    let hesitation = game.sim().director.hesitation(Lesson::Jump);
    println!("{falls} falls, {hesitation:.1} s");
    assert!(falls >= 1 && hesitation >= falls as f32 * 3.0);
}

/// Somebody who knows the moves crosses the ruins without meeting the tutorial.
#[test]
fn experts_see_no_glyph_and_no_echo() {
    let mut game = game(HintMode::Adaptive);
    game.begin();
    let mut bot = Bot::with_route(bot::ruins());
    while !bot.done && bot.time < 60.0 {
        let input = bot.input(&game, FRAME);
        let view = game.update(&input, FRAME);
        assert!(view.hud.prompts.is_empty(), "glyph at {:.1} s", bot.time);
        let teaching = view
            .actors
            .iter()
            .any(|a| a.kind == ActorKind::Echo && a.position.z > -100.0);
        assert!(!teaching, "echo at {:.1} s", bot.time);
    }
    assert!(bot.done);
}

/// Somebody who stands in front of the guardian without a clue sees an echo parry its blows in the
/// very instant they land, then a glyph on the enemy, and never a hint while the pad knows better.
#[test]
fn the_echo_parries_in_time() {
    let mut game = game(HintMode::Adaptive);
    game.begin();
    game.debug_place(slm_level::terrain::point(0.0, -133.5), 0.0);
    game.debug_flags().immortal = true;
    let (mut echo_at, mut glyph_at, mut parry_at) = (None, None, f32::MIN);
    let (mut blows, mut answered) = (0, 0);
    let mut t = 0.0;
    while t < 45.0 {
        let left = game.sim().enemies.next_contact().map(|(_, left)| left);
        game.update(&InputFrame::default(), FRAME);
        t += FRAME;
        let view = game.view();
        let echo = view
            .actors
            .iter()
            .find(|a| a.kind == ActorKind::Echo && a.position.z < -126.0);
        if let Some(echo) = echo {
            echo_at.get_or_insert(t);
            if matches!(echo.body.motion, Motion::ParryDeflect) && echo.body.time < 0.1 {
                parry_at = t;
            }
        }
        if let Some(prompt) = view.hud.prompts.first() {
            glyph_at.get_or_insert(t);
            assert!(
                prompt.ring.is_some(),
                "it closes on the instant of the blow"
            );
        }
        let lands = left.is_some_and(|left| left <= FRAME);
        if lands && echo.is_some_and(|e| e.fx.dissolve < 0.1) {
            blows += 1;
            answered += u32::from(t - parry_at < 0.2);
        }
    }
    println!("echo {echo_at:?}, glyph {glyph_at:?}, {answered} of {blows} blows answered");
    assert!(
        echo_at.unwrap() < glyph_at.unwrap(),
        "first the example, then the button"
    );
    assert!(blows >= 3 && answered == blows, "{answered} of {blows}");
}
