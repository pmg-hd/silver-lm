//! From the pod to the last card, with nothing but a pad.

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::ui_model::PromptGlyph;
use slm_game::Game;
use slm_game::bot::{Bot, Style};
use slm_game::enemies::{Encounter, Status};

const FRAME: f32 = 1.0 / 60.0;
/// Nobody needs longer than this, not even the clumsy one.
const PATIENCE: f32 = 1200.0;

struct Run {
    seconds: f32,
    deaths: u32,
    falls: u32,
    /// Whether the camp ever noticed her.
    noticed: bool,
    relic: bool,
    /// Adaptive prompts, apart from the one-time introduction to the glint.
    glyphs: u32,
    /// Steps of the route that ran out of time.
    stuck: u32,
    /// Longest fight in seconds.
    fight: f32,
    /// Largest turn of the camera between two frames, in radians, cuts aside.
    whip: f32,
}

fn play(seed: u64, style: Style) -> Run {
    let mut game = Game::new(Default::default(), Default::default());
    game.begin();
    let mut bot = Bot::with_style(seed, style);
    let mut run = Run {
        seconds: 0.0,
        deaths: 0,
        falls: 0,
        noticed: false,
        relic: false,
        glyphs: 0,
        stuck: 0,
        fight: 0.0,
        whip: 0.0,
    };
    let mut trail = String::new();
    let mut laps = 0;
    let slow: f32 = std::env::var("SLOW").map_or(8.0, |s| s.parse().unwrap());
    let mut forward = game.view().camera.rotation * Vec3::NEG_Z;
    let mut intro_frames = 0;
    let mut introducing = false;
    while !game.finished() {
        let input = bot.input(&game, FRAME);
        game.update(&input, FRAME);
        run.seconds += FRAME;
        let view = game.view();
        let feet = view.actors[0].position;
        assert!(feet.is_finite(), "seed {seed}: Silver left the world");
        let parry = PromptGlyph::Press(Buttons::PARRY);
        let teaching = view.hud.prompts.iter().any(|p| p.glyph == parry);
        if teaching {
            assert!(introducing || intro_frames == 0, "parry prompt repeated");
            intro_frames += 1;
            assert!(intro_frames as f32 * FRAME <= 0.36, "parry prompt lingered");
        }
        introducing = teaching;
        if let Some(prompt) = view.hud.prompts.iter().find(|p| p.glyph != parry) {
            if run.glyphs == 0 {
                trail += &format!(
                    "{:.1}s glyph {:?} at {feet:.1}\n",
                    run.seconds, prompt.glyph
                );
            }
            run.glyphs += 1;
        }
        let mut cut = false;
        for event in &view.events {
            match event {
                GameEvent::PlayerDown { .. } => {
                    run.deaths += 1;
                    trail += &format!("{:.0}s down at {feet:.0}\n", run.seconds);
                }
                GameEvent::PlayerRespawn { .. } => {
                    run.falls += 1;
                    cut = true;
                    trail += &format!("{:.0}s back at {feet:.0}\n", run.seconds);
                }
                GameEvent::PickupRelic { .. } => run.relic = true,
                _ => {}
            }
        }
        let enemies = &game.sim().enemies;
        if !run.noticed && enemies.status(Encounter::Camp) == Status::Fighting {
            run.noticed = true;
            trail += &format!("{:.0}s noticed at {feet:.1} by", run.seconds);
            for enemy in enemies.of(Encounter::Camp).filter(|e| e.alert) {
                trail += &format!(" {} ({:.0} hp) at {:.1}", enemy.id, enemy.health, enemy.pos);
            }
            trail += "\n";
        }
        let now = view.camera.rotation * Vec3::NEG_Z;
        let turn = now.angle_between(forward);
        if !cut && turn > 0.2 {
            trail += &format!("{:.1}s camera turned {turn:.2} at {feet:.0}\n", run.seconds);
        }
        if !cut {
            run.whip = run.whip.max(turn);
        }
        forward = now;
        for lap in &bot.laps[laps..] {
            if lap.step.starts_with("fight") {
                run.fight = run.fight.max(lap.seconds);
            }
            if lap.seconds > slow {
                trail += &format!(
                    "{:.0}s {} / {} took {:.1}\n",
                    run.seconds, lap.section, lap.step, lap.seconds
                );
            }
        }
        laps = bot.laps.len();
        if let Some(stuck) = bot.stuck.take() {
            run.stuck += 1;
            trail += &format!("{:.0}s stuck: {stuck}\n", run.seconds);
        }
        assert!(
            run.seconds < PATIENCE,
            "seed {seed}: not finished, at {feet:.1}, health {:.2}\n{trail}",
            view.hud.health
        );
    }
    let book = game.sim().journey.progress.talents;
    assert!(book.dawn && book.points() == 3 && book.coins >= 50);
    println!(
        "{style:?} {seed}: {:.0} s, {} defeats, {} returns, noticed {}, relic {}, whip {:.2}\n{trail}",
        run.seconds, run.deaths, run.falls, run.noticed, run.relic, run.whip
    );
    run
}

/// What an expert run has to look like.
fn expert(seed: u64) {
    let run = play(seed, Style::Expert);
    // Length has to come from playing, not from standing in front of something.
    assert_eq!(run.stuck, 0, "the route has steps that do not work");
    assert!(run.fight < 180.0, "a fight of {:.0} s drags on", run.fight);
    // The prologue is designed for six to ten minutes in the hands of a person. The bot never
    // wonders where to go, so it stays under that; much less would mean that it skips something.
    assert!(
        (270.0..600.0).contains(&run.seconds),
        "{:.0} s is not the length of the prologue",
        run.seconds
    );
    assert!(run.deaths <= 2, "an expert was beaten {} times", run.deaths);
    assert_eq!(run.falls, run.deaths, "an expert does not fall");
    assert_eq!(run.glyphs, 0, "frames with a glyph on screen");
    assert!(run.relic, "the bot dives for the relic");
    assert!(run.whip < 0.2, "the camera whips {:.2} rad", run.whip);
}

#[test]
fn expert_seed_1() {
    expert(1);
}

#[test]
fn expert_seed_2() {
    expert(2);
}

#[test]
fn expert_seed_3() {
    expert(3);
}

/// Patrols are somewhere else on every seed, so one lucky run proves nothing.
#[test]
fn stealthy_is_never_noticed() {
    for seed in 11..17 {
        let run = play(seed, Style::Stealthy);
        assert!(!run.noticed, "seed {seed}: the camp saw the stealthy one");
        assert_eq!(run.stuck, 0);
    }
}

#[test]
fn clumsy_players_get_there_too() {
    play(21, Style::Clumsy);
}
