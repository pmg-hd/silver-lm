//! The waves in the hands of a bad player, at any frame rate and in the worst corners of the hall:
//! nothing may get stuck, get lost in a wall or hit her without a warning.

use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputFrame};
use slm_core::math::{Rng, flat};
use slm_core::view::Motion;
use slm_game::Game;
use slm_game::player::State;
use slm_game::scenario::{Drill, Scenario};

/// Bad habits.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hands {
    /// Hammers the sword and never touches the stick.
    Masher,
    /// Never lets go of the hook.
    Clinger,
    /// Every button at any moment, the stick somewhere else each time.
    Drunk,
    /// The guard at random, far too early and far too late.
    Nervous,
}

#[derive(Default, Debug)]
struct Report {
    hurt: u32,
    unfair: u32,
    /// Longest time in one move, in seconds, and which.
    longest: (f32, String),
    /// Fastest that the eye of the camera went, in m/s.
    camera: f32,
    /// Longest that she did nothing while the sword was hammered.
    idle: f32,
}

/// `corner` pulls her there: walls, columns and crates.
fn play(hands: Hands, fps: f32, corner: Vec3, seed: u64) -> Report {
    let mut game = Game::with_scenario(
        Default::default(),
        Default::default(),
        Scenario::Arena(Drill::Waves),
    );
    let layout = slm_level::layout();
    let mut rng = Rng::new(seed);
    let (mut held, mut stick) = (Buttons::empty(), Vec2::ZERO);
    let mut report = Report::default();
    let (mut warned, mut until) = (Vec::<f32>::new(), 0.0);
    let (mut idle, mut eye) = (0.0f32, None::<Vec3>);
    let dt = 1.0 / fps;
    for frame in 0..(40.0 * fps) as u32 {
        let now = frame as f32 * dt;
        if now >= until {
            until = now + 0.04 + 0.12 * rng.unit();
            let was = held;
            let any = [
                Buttons::LIGHT,
                Buttons::HEAVY,
                Buttons::GRAPPLE,
                Buttons::PARRY,
                Buttons::DODGE,
                Buttons::JUMP,
                Buttons::CROUCH,
                Buttons::LOCK_ON,
            ];
            held = match hands {
                Hands::Masher if was.is_empty() => Buttons::LIGHT,
                Hands::Clinger => Buttons::GRAPPLE,
                Hands::Nervous if was.is_empty() => Buttons::PARRY,
                Hands::Drunk => any[(rng.unit() * any.len() as f32) as usize % any.len()],
                _ => Buttons::empty(),
            };
            stick = match hands {
                Hands::Masher => Vec2::ZERO,
                _ => rng.in_circle(1.0),
            };
        }
        // Back to the corner whenever she strays from it.
        let p = &game.sim().player;
        let away = flat(layout.arena_center + corner - p.pos);
        if hands != Hands::Masher && away.length() > 3.0 {
            let forward = game.sim().camera.direction().forward;
            let forward = flat(forward).normalize_or_zero();
            let go = away.normalize_or_zero();
            stick = Vec2::new(go.dot(forward.cross(Vec3::Y)), go.dot(forward));
        }
        let input = InputFrame {
            held,
            move_axis: stick,
            ..Default::default()
        };
        let view = game.update(&input, dt);
        let camera = view.camera.position;
        let mut down = false;
        for event in &view.events {
            match event {
                GameEvent::EnemyTelegraph { .. } => warned.push(now),
                GameEvent::PlayerHurt { .. } => {
                    report.hurt += 1;
                    let fair = |t: &f32| (0.15..1.0).contains(&(now - t));
                    report.unfair += u32::from(!warned.iter().any(fair));
                }
                GameEvent::PlayerDown { .. } | GameEvent::PlayerRespawn { .. } => down = true,
                _ => {}
            }
        }
        warned.retain(|t| now - t < 1.0);
        let sim = game.sim();
        let p = &sim.player;
        assert!(p.pos.is_finite() && p.vel.is_finite());
        let out = flat(p.pos - layout.arena_center).length();
        assert!(
            out < layout.arena_radius + 0.1,
            "{hands:?} at {fps} Hz seed {seed} t={now} outside at {:?} going {:?} in {:?}",
            p.pos,
            p.vel,
            p.state
        );
        for foe in sim.enemies.iter().filter(|e| e.alive()) {
            let out = flat(foe.pos - layout.arena_center).length();
            assert!(out < layout.arena_radius + 1.0, "{:?} outside", foe.act);
            assert!(foe.pos.y > layout.arena_center.y - 0.5, "{:?}", foe.act);
        }
        let busy = !matches!(
            p.state,
            State::Ground | State::Crouch | State::Air(_) | State::Guard { .. } | State::Fallen
        );
        if busy && p.time > report.longest.0 {
            report.longest = (p.time, format!("{:?}", p.view(Vec3::NEG_Z).body.motion));
        }
        let near = sim
            .enemies
            .iter()
            .any(|e| e.alive() && flat(e.pos - p.pos).length() < 2.5);
        let still = matches!(p.view(Vec3::NEG_Z).body.motion, Motion::Ground);
        idle = if still && near { idle + dt } else { 0.0 };
        report.idle = report.idle.max(idle);
        if let Some(last) = eye.filter(|_| !down && !matches!(p.state, State::Fallen)) {
            report.camera = report.camera.max(camera.distance(last) / dt);
        }
        eye = Some(camera);
    }
    report
}

#[test]
fn bad_habits_break_nothing_at_any_frame_rate() {
    // The middle, the wall, and the ring of columns and crates.
    let corners = [Vec3::ZERO, Vec3::X * 16.0, Vec3::new(-6.0, 0.0, 6.0)];
    std::thread::scope(|scope| {
        for hands in [Hands::Masher, Hands::Clinger, Hands::Drunk, Hands::Nervous] {
            scope.spawn(move || {
                for (i, fps) in [30.0, 60.0, 144.0].into_iter().enumerate() {
                    for (k, corner) in corners.into_iter().enumerate() {
                        let report = play(hands, fps, corner, (i * 3 + k) as u64 + 1);
                        println!("{hands:?} {fps} {k}: {report:?}");
                        assert_eq!(report.unfair, 0, "{hands:?} {fps} {corner}: {report:?}");
                        assert!(report.longest.0 < 3.0, "{hands:?} {fps}: {report:?}");
                        if hands == Hands::Masher {
                            assert!(report.idle < 0.5, "{fps}: presses lost, {report:?}");
                        }
                    }
                }
            });
        }
    });
}
