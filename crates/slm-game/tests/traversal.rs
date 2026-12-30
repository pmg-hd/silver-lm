//! The level can be crossed using nothing but player input.

use glam::{Vec2, Vec3};
use rapier3d::prelude::Ball;
use slm_core::events::{GameEvent, Rub, Slider};
use slm_core::input::{Buttons, InputFrame};
use slm_core::math::Rng;
use slm_core::view::{ActorKind, Motion};
use slm_game::Game;
use slm_game::bot::{self, Bot, Section};
use slm_game::enemies::Encounter;
use slm_game::physics::group;
use slm_game::player::State;
use slm_level::{CheckpointId, DynamicId};

const FRAME: f32 = 1.0 / 60.0;

fn new_game() -> Game {
    Game::new(Default::default(), Default::default())
}

struct Run {
    bot: Bot,
    events: Vec<(f32, GameEvent)>,
    motions: Vec<(f32, Motion)>,
    rubs: Vec<(Motion, Rub)>,
}

impl Run {
    fn saw(&self, test: impl Fn(&Motion) -> bool) -> bool {
        self.motions.iter().any(|(_, m)| test(m))
    }
}

/// Lets the bot play until its route ends and prints how long every step took.
fn play(game: &mut Game, route: Vec<Section>, limit: f32) -> Run {
    let mut run = Run {
        bot: Bot::with_route(route),
        events: Vec::new(),
        motions: Vec::new(),
        rubs: Vec::new(),
    };
    let mut trace = Vec::new();
    while !run.bot.done && run.bot.time < limit {
        let input = run.bot.input(game, FRAME);
        let view = game.update(&input, FRAME);
        let silver = &view.actors[0];
        let time = run.bot.time;
        let motion = silver.body.motion;
        run.rubs.extend(view.rubs.iter().map(|rub| (motion, *rub)));
        run.events.extend(view.events.iter().map(|e| (time, *e)));
        if run
            .motions
            .last()
            .is_none_or(|(_, m)| *m != silver.body.motion)
        {
            run.motions.push((time, silver.body.motion));
            trace.push(format!(
                "{time:7.2}  {:<38} {:7.2} v {:6.2}",
                format!("{:?}", silver.body.motion),
                silver.position,
                silver.body.velocity
            ));
        }
        if run.bot.stuck.is_some() {
            break;
        }
    }
    for lap in &run.bot.laps {
        println!(
            "{:>16} | {:<22} {:5.2} s",
            lap.section, lap.step, lap.seconds
        );
    }
    println!("total {:.2} s, {} falls", run.bot.time, run.bot.falls);
    if run.bot.stuck.is_some() || !run.bot.done || std::env::var_os("TRACE").is_some() {
        println!("{}", trace.join("\n"));
    }
    assert!(run.bot.stuck.is_none(), "stuck: {}", run.bot.stuck.unwrap());
    assert!(run.bot.done, "out of time");
    run
}

#[test]
fn ruins_from_the_pod_to_the_garden() {
    let mut game = new_game();
    game.begin();
    let run = play(&mut game, bot::ruins(), 145.0);
    assert_eq!(run.bot.falls, 0);
    assert!(
        !run.saw(|m| *m == Motion::Vault),
        "the central aisle should not require a vault"
    );
    assert!(run.saw(|m| matches!(m, Motion::Melee { .. })));
    assert_eq!(
        run.events
            .iter()
            .filter(|(_, e)| matches!(
                e,
                GameEvent::EnemyDeath {
                    kind: ActorKind::Trooper,
                    ..
                }
            ))
            .count(),
        12
    );
    assert!(!run.events.iter().any(|(_, e)| matches!(
        e,
        GameEvent::SwordSwing { .. } | GameEvent::SwordDraw { .. } | GameEvent::PistolShot { .. }
    )));
    assert!(run.saw(|m| *m == Motion::Slide), "slides under the slab");
    // Boots scrape along the ground and her hand along the wall, and only then.
    for what in [Slider::Boots, Slider::Hand] {
        let all: Vec<_> = run.rubs.iter().filter(|(_, r)| r.what == what).collect();
        assert!(all.len() > 10, "{what:?} are heard {} times", all.len());
        assert!(all.iter().any(|(_, r)| r.velocity.length() > 5.0));
    }
    assert!(run.rubs.len() < run.bot.time as usize * 60 / 4);
    assert!(
        run.saw(|m| matches!(m, Motion::WallRun { .. })),
        "runs on the glyph wall"
    );
    assert!(
        run.saw(|m| *m == Motion::LedgeClimb),
        "climbs to the terrace"
    );
    assert!(run.saw(|m| *m == Motion::Swing), "swings over the chasm");
    assert_eq!(game.sim().level.checkpoint, CheckpointId::GardenEdge);
}

#[test]
fn garden_and_gate() {
    let mut game = new_game();
    game.debug_teleport(CheckpointId::GardenEdge);
    game.debug_barrier(DynamicId::ArenaExit, false);
    let run = play(&mut game, bot::garden(false), 240.0);
    assert_eq!(run.bot.falls, 0);
    assert!(run.saw(|m| *m == Motion::Pull));
    let mut knights = 0;
    let mut fired = false;
    let mut drones = 0;
    for (_, e) in &run.events {
        match e {
            GameEvent::EnemyDeath {
                kind: ActorKind::Guardian,
                ..
            } => knights += 1,
            GameEvent::PistolShot { .. } | GameEvent::PistolDraw { .. } => {
                assert_eq!(knights, 2);
                fired |= matches!(e, GameEvent::PistolShot { .. });
            }
            GameEvent::EnemyDeath {
                kind: ActorKind::Drone,
                ..
            } => drones += 1,
            _ => {}
        }
    }
    assert!(run.saw(|m| *m == Motion::TakePistols));
    assert!(fired);
    assert_eq!(drones, 3);
    assert_eq!(game.sim().level.gate_opening(), 1.0);
}

#[test]
fn lake_relic_and_back() {
    let mut game = new_game();
    game.debug_place(Vec3::new(4.0, 2.7, -142.0), -std::f32::consts::FRAC_PI_2);
    let run = play(&mut game, bot::lake(), 60.0);
    let time_of = |event: GameEvent| {
        run.events
            .iter()
            .find(|(_, e)| *e == event)
            .expect("event missing")
            .0
    };
    let under = time_of(GameEvent::Surface) - time_of(GameEvent::Submerge);
    println!("{under:.1} s under water");
    assert!(
        under < slm_game::player::OXYGEN_TIME * 0.5,
        "plenty of air left"
    );
    assert!(
        run.events
            .iter()
            .any(|(_, e)| matches!(e, GameEvent::PickupRelic { .. }))
    );
    assert!(
        run.events
            .iter()
            .any(|(_, e)| matches!(e, GameEvent::WaterExit { .. }))
    );
    let silver = &game.view().actors[0];
    assert!(silver.body.grounded && silver.fx.wetness > 0.7);
}

#[test]
fn escape_to_the_balcony() {
    let mut game = new_game();
    game.debug_teleport(CheckpointId::EscapeStart);
    let run = play(&mut game, bot::escape(), 60.0);
    assert_eq!(run.bot.falls, 0);
    for expected in [Motion::Slide, Motion::Swing, Motion::Zip, Motion::LandRoll] {
        assert!(
            run.saw(|m| *m == expected),
            "{expected:?} is part of the escape"
        );
    }
    let collapsed = run
        .events
        .iter()
        .filter(|(_, e)| matches!(e, GameEvent::Collapse { .. }))
        .count();
    assert!(
        collapsed >= 4,
        "the bridge falls behind her, {collapsed} slabs did"
    );
    assert!(
        run.events
            .iter()
            .any(|(_, e)| *e == GameEvent::PrologueComplete)
    );
}

/// The same input gives the same run, bit by bit.
#[test]
fn deterministic() {
    let play = || {
        let mut game = new_game();
        game.begin();
        let mut bot = Bot::with_route(bot::ruins());
        let mut trail = Vec::new();
        while !bot.done && bot.time < 40.0 {
            let input = bot.input(&game, FRAME);
            let view = game.update(&input, FRAME);
            let s = &view.actors[0];
            trail.push((
                s.position.to_array().map(f32::to_bits),
                view.camera.position.to_array().map(f32::to_bits),
            ));
        }
        trail
    };
    assert!(play() == play());
}

/// Every obstacle also works at frame rates far away from the simulation rate.
#[test]
fn frame_rate_does_not_matter() {
    for rate in [24.0, 45.0, 90.0, 240.0] {
        for (start, route) in [
            (CheckpointId::Pod, bot::ruins()),
            (CheckpointId::EscapeStart, bot::escape()),
        ] {
            let mut game = new_game();
            game.debug_teleport(start);
            let mut bot = Bot::with_route(route);
            while !bot.done && bot.time < 145.0 && bot.stuck.is_none() {
                let input = bot.input(&game, 1.0 / rate);
                game.update(&input, 1.0 / rate);
            }
            println!(
                "{rate:>4} fps from {start:?}: {:.2} s, {} falls",
                bot.time, bot.falls
            );
            assert!(
                bot.done && bot.stuck.is_none(),
                "{rate} fps, {start:?}: {:?}",
                bot.stuck
            );
        }
    }
}

/// Mashes everything at random for a while from many places. Nothing may escape the level, enter
/// a solid, freeze or produce garbage. `FUZZ_ROUNDS=20` turns it into a soak test.
#[test]
fn random_input_never_breaks_her() {
    let rounds = std::env::var("FUZZ_ROUNDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1u64);
    for round in 0..rounds {
        fuzz(0x5117_3213 + round);
    }
}

fn fuzz(seed: u64) {
    let mut rng = Rng::new(seed);
    let layout = slm_level::layout();
    let buttons = [
        Buttons::JUMP,
        Buttons::DODGE,
        Buttons::CROUCH,
        Buttons::GRAPPLE,
        Buttons::JUMP | Buttons::DODGE,
        Buttons::DODGE | Buttons::CROUCH,
    ];
    for checkpoint in &layout.checkpoints {
        let mut game = new_game();
        game.debug_teleport(checkpoint.id);
        let mut input = InputFrame::default();
        let (mut stick_left, mut button_left, mut still, mut furthest) = (0.0, 0.0, 0.0f32, 0.0f32);
        let (mut last, mut falls) = (checkpoint.spawn, 0);
        let mut log = Vec::new();
        for _ in 0..(40.0 / FRAME) as u32 {
            stick_left -= FRAME;
            button_left -= FRAME;
            if stick_left <= 0.0 {
                stick_left = rng.range(0.1, 1.6);
                input.move_axis = if rng.unit() < 0.1 {
                    Vec2::ZERO
                } else {
                    rng.in_circle(1.0).normalize_or_zero()
                };
                input.look = Vec2::new(rng.range(-0.06, 0.06), rng.range(-0.01, 0.01));
            }
            if button_left <= 0.0 {
                button_left = rng.range(0.03, 0.7);
                let pick = rng.next_u64() as usize % (buttons.len() * 2);
                input.held = buttons.get(pick).copied().unwrap_or_default();
            }
            let view = game.update(&input, FRAME);
            falls += view
                .events
                .iter()
                .filter(|e| matches!(e, GameEvent::PlayerRespawn { .. }))
                .count();
            let silver = &view.actors[0];
            let (camera, position, velocity) = (view.camera, silver.position, silver.body.velocity);
            let motion = silver.body.motion;
            let about = || {
                format!(
                    "seed {seed:x}, {:?} at {position:.2} doing {motion:?}",
                    checkpoint.id
                )
            };
            assert!(
                position.is_finite() && velocity.is_finite() && camera.position.is_finite(),
                "{}",
                about()
            );
            // Only the new channel reaches below the former world floor.
            // Its bed has up to 0.82 m of relief and the dive capsule is lifted.
            let floor = if slm_level::river::surface(position) == Some(slm_level::river::RIVER.level) {
                slm_level::river::BED - 0.85 - slm_game::motor::Stance::SWIM.lift
            } else {
                -30.0
            };
            assert!(
                position.y > floor && velocity.length() < 60.0,
                "{} v {velocity}",
                about()
            );

            // Stop only while the shot owns the controls. The aqueduct
            // checkpoint is playable after the prologue has finished.
            if game.sim().finale.is_some() {
                break;
            }
            let sim = game.sim();
            let player = &sim.player;
            let moving_freely = !matches!(
                player.state,
                State::Vault(_) | State::Climb(_) | State::Zip(_) | State::Hang(_)
            );
            if moving_freely {
                let core = Ball::new(0.2);
                let center = player.pos + Vec3::Y * (player.stance.lift + 0.32);
                assert!(
                    !sim.physics.overlaps(&core, center, group::WALKABLE),
                    "inside a solid: {}",
                    about()
                );
            }
            assert!(
                !sim.physics
                    .overlaps(&Ball::new(0.06), camera.position, group::OPAQUE),
                "camera inside something at {}: {}",
                camera.position,
                about()
            );
            log.push(format!(
                "{position:.3} v {velocity:.2} {:?} {:?} g {:?} held {:?} wish {:.2}",
                sim.player.state,
                sim.player.stance,
                sim.player.ground.map(|g| g.height),
                input.held,
                input.move_axis
            ));
            if still > 3.9 {
                println!("{}", log[log.len() - 330..].join("\n"));
            }
            // Pushing the stick for long without getting anywhere means stuck.
            let calm = matches!(
                motion,
                Motion::Ground | Motion::Air | Motion::Crouch | Motion::Slide
            );
            still = if calm && input.move_axis != Vec2::ZERO && position.distance(last) < 0.002 {
                still + FRAME
            } else {
                0.0
            };
            assert!(still < 4.0, "stuck: {}", about());
            furthest = furthest.max(position.distance(checkpoint.spawn));
            last = position;
        }
        println!(
            "{:?}: wandered {furthest:.0} m, {falls} falls",
            checkpoint.id
        );
        assert!(furthest > 4.0);
    }
}

/// Hesitating on the bridge drops her, twice, and she still gets to the end.
#[test]
fn hesitating_on_the_bridge_is_forgiven() {
    let mut game = new_game();
    game.debug_teleport(CheckpointId::EscapeMiddle);
    let mut respawns = 0;
    for _ in 0..(12.0 / FRAME) as u32 {
        let view = game.update(&InputFrame::default(), FRAME);
        respawns += view
            .events
            .iter()
            .filter(|e| matches!(e, GameEvent::PlayerRespawn { .. }))
            .count();
    }
    assert!((2..=4).contains(&respawns), "{respawns}");
    play(&mut game, bot::escape(), 40.0);
}

/// Neither Silver nor the camera ever jump between two frames, except when she is put back.
#[test]
fn pictures_are_continuous() {
    let mut worst = (0.0f32, 0.0f32, 0.0f32);
    let mut hasty = 0;
    for (start, route) in [
        (None, bot::ruins()),
        (Some(CheckpointId::GardenEdge), bot::garden(false)),
        (Some(CheckpointId::EscapeStart), bot::escape()),
    ] {
        let mut game = new_game();
        match start {
            Some(id) => game.debug_teleport(id),
            None => game.begin(),
        }
        // Fights have a test of their own below.
        for encounter in Encounter::ALL {
            game.debug_win(encounter);
        }
        let mut bot = Bot::with_route(route);
        let mut last: Option<(Vec3, slm_core::view::CameraView)> = None;
        while !bot.done && bot.time < 60.0 {
            let input = bot.input(&game, FRAME);
            let view = game.update(&input, FRAME);
            let (feet, camera, motion) = (
                view.actors[0].position,
                view.camera,
                view.actors[0].body.motion,
            );
            if let Some((old_feet, old)) = last {
                let step = feet.distance(old_feet);
                let moved = camera.position.distance(old.position);
                let turned = camera.rotation.angle_between(old.rotation);
                let at = format!("{motion:?} at {feet:.2}, t {:.2}", bot.time);
                assert!(step < 0.5, "Silver jumps {step:.2} m: {at}");
                assert!(moved < 0.95, "camera jumps {moved:.2} m: {at}");
                assert!(turned < 0.12, "camera whips {turned:.2} rad: {at}");
                hasty += u32::from(moved > 0.55);
                worst = (worst.0.max(step), worst.1.max(moved), worst.2.max(turned));
            }
            last = Some((feet, camera));
        }
    }
    println!(
        "largest steps in 1/60 s: Silver {:.2} m, camera {:.2} m and {:.3} rad",
        worst.0, worst.1, worst.2
    );
    // One dash out from under the beam on the bridge is allowed, a habit is not.
    assert!(hasty <= 2, "{hasty} hasty frames");
}

/// Sliding under something low is the hardest thing the camera follows. Whatever the player looks
/// at, it glides down, through and up again next to her: no jolts, and it never falls behind.
#[test]
fn slides_are_steady() {
    let beam = (
        CheckpointId::EscapeStart,
        Vec3::new(0.0, 4.0, -252.0),
        -254.0,
    );
    let ruin = (CheckpointId::SlideSlab, Vec3::new(0.0, -0.3, -37.8), -40.0);
    for (id, start, press) in [beam, ruin] {
        for x in [-1.2, 0.0, 1.8] {
            for pitch in [-0.5f32, -0.3, -0.16, 0.0, 0.2] {
                let mut game = new_game();
                game.debug_teleport(id);
                game.debug_place(start + Vec3::X * x, 0.0);
                let mut last: Option<Vec3> = None;
                let mut slid = false;
                for i in 0..75 {
                    let mut held = Buttons::SPRINT;
                    if game.sim().player.pos.z < press {
                        held |= Buttons::CROUCH;
                    }
                    let look = Vec2::new(0.0, if i == 0 { pitch + 0.16 } else { 0.0 });
                    let input = InputFrame {
                        held,
                        move_axis: Vec2::Y,
                        look,
                        ..Default::default()
                    };
                    let view = game.update(&input, FRAME);
                    let silver = &view.actors[0];
                    slid |= silver.body.motion == Motion::Slide;
                    let arm = view.camera.position - silver.position;
                    if let Some(last) = last {
                        let speed = arm.distance(last) / FRAME;
                        assert!(
                            speed < 11.0,
                            "{speed:.1} m/s around her at {:.2}, pitch {pitch}",
                            silver.position
                        );
                    }
                    assert!(arm.length() > 2.0, "in her neck at {:.2}", silver.position);
                    last = Some(arm);
                }
                assert!(slid);
            }
        }
    }
}

/// The same for a duel: blows and falling statues push her around, but never in a single frame.
#[test]
fn fights_are_continuous() {
    let mut game = new_game();
    game.debug_teleport(CheckpointId::GardenEdge);
    let mut bot = Bot::with_route(bot::garden(false));
    let mut last: Option<Vec3> = None;
    while !bot.done && bot.time < 60.0 {
        let input = bot.input(&game, FRAME);
        let silver = &game.update(&input, FRAME).actors[0];
        let step = last.map_or(0.0, |last| silver.position.distance(last));
        assert!(
            step < 0.5,
            "Silver jumps {step:.2} m: {:?} at {:.2}, t {:.2}",
            silver.body.motion,
            silver.position,
            bot.time
        );
        last = Some(silver.position);
    }
}

/// The simulation must leave nearly all of the frame to everybody else.
#[test]
fn steps_are_cheap() {
    let mut game = new_game();
    game.debug_teleport(CheckpointId::EscapeStart);
    let mut bot = Bot::with_route(bot::escape());
    let (mut frames, mut slowest) = (0, 0.0f64);
    let start = std::time::Instant::now();
    while !bot.done {
        let input = bot.input(&game, FRAME);
        let before = std::time::Instant::now();
        game.update(&input, FRAME);
        slowest = slowest.max(before.elapsed().as_secs_f64() * 1e3);
        frames += 1;
    }
    let mean = start.elapsed().as_secs_f64() * 1e3 / frames as f64;
    println!("{mean:.3} ms per 60 Hz frame, slowest {slowest:.3} ms");
    // Far above the measured cost: the machine that runs the tests may be busy.
    assert!(mean < 4.0);
}
