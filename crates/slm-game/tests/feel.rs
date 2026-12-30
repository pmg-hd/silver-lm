//! Numbers behind the feel of the controls: response times, distances and forgiveness.

use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputFrame};
use slm_core::view::Motion;
use slm_game::Game;
use slm_level::{CheckpointId, metrics};

const FRAME: f32 = 1.0 / 120.0;
const FORWARD: Vec2 = Vec2::Y;

/// Drives a game with raw input, one step per frame.
struct Pad {
    game: Game,
    held: Buttons,
    pub stick: Vec2,
    events: Vec<GameEvent>,
}

impl Pad {
    fn at(feet: [f32; 3], yaw: f32) -> Self {
        let mut game = Game::new(Default::default(), Default::default());
        game.debug_clear_enemies();
        game.debug_place(feet.into(), yaw);
        let mut pad = Self {
            game,
            held: Buttons::empty(),
            stick: Vec2::ZERO,
            events: Vec::new(),
        };
        pad.wait(0.1);
        pad.events.clear();
        pad
    }

    fn frame(&mut self, held: Buttons) {
        let input = InputFrame {
            move_axis: self.stick,
            held,
            pressed: held - self.held,
            released: self.held - held,
            ..Default::default()
        };
        self.held = held;
        let view = self.game.update(&input, FRAME);
        self.events.extend(&view.events);
    }

    fn wait(&mut self, seconds: f32) {
        self.hold(self.held, seconds);
    }

    fn hold(&mut self, buttons: Buttons, seconds: f32) {
        for _ in 0..(seconds / FRAME).round() as u32 {
            self.frame(buttons);
        }
    }

    fn tap(&mut self, buttons: Buttons) {
        self.hold(buttons, 0.05);
        self.frame(Buttons::empty());
    }

    /// Repeats frames until `test` holds; returns the seconds it took.
    fn until(&mut self, limit: f32, test: impl Fn(&Self) -> bool) -> f32 {
        let mut time = 0.0;
        while !test(self) {
            assert!(
                time < limit,
                "waited {limit} s in vain at {:.2} doing {:?}",
                self.pos(),
                self.motion()
            );
            self.frame(self.held);
            time += FRAME;
        }
        time
    }

    fn pos(&self) -> Vec3 {
        self.game.sim().player.pos
    }

    fn vel(&self) -> Vec3 {
        self.game.sim().player.vel
    }

    fn speed(&self) -> f32 {
        self.game.sim().player.speed()
    }

    fn motion(&self) -> Motion {
        self.game.view().actors[0].body.motion
    }

    fn grounded(&self) -> bool {
        self.game.sim().player.grounded()
    }
}

/// Open floor with room to run: the arena.
fn arena() -> Pad {
    Pad::at([0.0, 4.0, -200.0], 0.0)
}

#[test]
fn starts_stops_and_turns_are_quick() {
    let mut pad = arena();
    pad.stick = FORWARD;
    let start = pad.until(1.0, |p| p.speed() > metrics::RUN_SPEED * 0.9);
    pad.wait(0.4);
    pad.stick = Vec2::ZERO;
    let from = pad.pos();
    let stop = pad.until(1.0, |p| p.speed() < 0.1);
    let skid = pad.pos().distance(from);
    pad.stick = FORWARD;
    pad.wait(0.5);
    pad.stick = -FORWARD;
    let turn = pad.until(1.0, |p| p.vel().z > metrics::RUN_SPEED * 0.8);
    println!("0-90% {start:.3} s, stop {stop:.3} s in {skid:.2} m, reversal {turn:.3} s");
    assert!(start < 0.17 && stop < 0.2 && skid < 0.5 && turn < 0.3);
}

#[test]
fn jumps_match_the_metrics() {
    let mut pad = arena();
    let ground = pad.pos().y;
    let apex = |pad: &mut Pad| {
        let mut top = 0.0f32;
        while !pad.grounded() {
            top = top.max(pad.pos().y - ground);
            pad.frame(pad.held);
        }
        top
    };
    pad.hold(Buttons::JUMP, 0.05);
    let full = apex(&mut pad);
    pad.hold(Buttons::empty(), 0.3);
    pad.tap(Buttons::JUMP);
    let short = apex(&mut pad);

    pad.hold(Buttons::empty(), 0.3);
    pad.stick = FORWARD;
    pad.hold(Buttons::SPRINT, 1.0);
    let from = pad.pos();
    pad.hold(Buttons::SPRINT | Buttons::JUMP, 0.05);
    let time = pad.until(2.0, |p| p.grounded()) + 0.05;
    let reach = pad.pos().distance(from);
    println!("full {full:.2} m, tap {short:.2} m, sprint jump {reach:.2} m in {time:.2} s");
    assert!((full - metrics::JUMP_HEIGHT).abs() < 0.04, "{full}");
    assert!(short > 0.35 && short < full * 0.62, "{short}");
    assert!(
        (reach - metrics::sprint_jump_distance()).abs() < 0.4,
        "{reach}"
    );
}

#[test]
fn late_and_early_jumps_still_count() {
    // Coyote: running off the terrace and pressing a moment later.
    let mut pad = Pad::at([1.4, 0.0, -31.0], 0.0);
    pad.stick = FORWARD;
    pad.until(2.0, |p| !p.grounded());
    pad.wait(0.09);
    pad.tap(Buttons::JUMP);
    assert!(pad.vel().y > 2.0, "coyote jump, vy {}", pad.vel().y);

    // Buffer: pressing a moment before touching the ground.
    let mut pad = arena();
    pad.tap(Buttons::JUMP);
    pad.until(1.0, |p| p.vel().y < 0.0 && p.pos().y < 4.35);
    pad.tap(Buttons::JUMP);
    pad.wait(0.12);
    let jumps = pad
        .events
        .iter()
        .filter(|e| matches!(e, GameEvent::Jump { .. }))
        .count();
    assert_eq!(jumps, 2);
}

#[test]
fn sprint_uses_stamina_only_in_motion_and_recovers_after_exhaustion() {
    let mut pad = Pad::at(slm_level::layout().arena_center.to_array(), 0.0);
    pad.hold(Buttons::SPRINT, 0.5);
    assert_eq!(pad.game.sim().player.stamina, 1.0);
    pad.stick = FORWARD;
    pad.hold(Buttons::SPRINT, 0.3);
    assert_eq!(pad.motion(), Motion::Ground);
    assert!(!pad.game.sim().player.is_invulnerable());
    assert!(pad.speed() > metrics::RUN_SPEED);
    // Run a circle so there is no wall or seal to stop the sprint.
    for i in 0..732 {
        let angle = i as f32 * FRAME * 2.0 + pad.game.sim().camera.direction().yaw;
        pad.stick = Vec2::new(angle.sin(), angle.cos());
        pad.frame(Buttons::SPRINT);
    }
    assert_eq!(pad.game.sim().player.stamina, 0.0);
    // Momentum bleeds off over the next few steps, even with Shift still down.
    pad.hold(Buttons::SPRINT, 0.45);
    assert!(
        (pad.speed() - metrics::RUN_SPEED).abs() < 0.2,
        "{}",
        pad.speed()
    );
    pad.stick = Vec2::ZERO;
    pad.hold(Buttons::empty(), 3.7);
    assert_eq!(pad.game.sim().player.stamina, 1.0);
    assert_eq!(
        pad.events
            .iter()
            .filter(|e| **e == GameEvent::CatchBreath)
            .count(),
        1
    );
    pad.stick = FORWARD;
    pad.hold(Buttons::SPRINT, 0.3);
    assert!(
        pad.speed() > metrics::RUN_SPEED,
        "{:?} at {}",
        pad.motion(),
        pad.pos()
    );
}

#[test]
fn a_short_dash_does_not_leave_silver_out_of_breath() {
    let mut pad = arena();
    pad.stick = FORWARD;
    pad.hold(Buttons::SPRINT, 0.5);
    pad.stick = Vec2::ZERO;
    pad.hold(Buttons::empty(), 1.5);
    assert!(!pad.events.contains(&GameEvent::CatchBreath));
}

#[test]
fn dodge_and_sprint_are_independent() {
    let mut pad = arena();
    pad.stick = Vec2::X;
    pad.frame(Buttons::DODGE);
    assert!(
        matches!(pad.motion(), Motion::Dodge { .. }) && pad.game.sim().player.is_invulnerable()
    );
    assert!(pad.vel().x > 10.0, "{}", pad.vel());
    pad.hold(Buttons::empty(), 0.5);
    let dash = pad.pos().x;
    assert!(dash > 2.8 && dash < 5.0, "dash {dash}");
    assert!(pad.speed() < metrics::RUN_SPEED + 0.5);

    pad.stick = FORWARD;
    pad.hold(Buttons::SPRINT, 0.8);
    assert_eq!(pad.motion(), Motion::Ground);
    assert!(
        (pad.speed() - metrics::SPRINT_SPEED).abs() < 0.2,
        "{}",
        pad.speed()
    );
    pad.hold(Buttons::empty(), 0.6);
    assert!(
        (pad.speed() - metrics::RUN_SPEED).abs() < 0.2,
        "{}",
        pad.speed()
    );

    // Without a direction she hops back, still facing forward.
    let mut pad = arena();
    pad.tap(Buttons::DODGE);
    assert!(pad.vel().z > 5.0);
    assert!(pad.game.sim().player.facing().z < -0.99);
}

#[test]
fn momentum_survives_a_chain() {
    // Sprint, slide, jump out of it, land and keep running.
    let mut pad = Pad::at([0.0, 4.0, -198.0], 0.0);
    pad.stick = FORWARD;
    pad.hold(Buttons::DODGE | Buttons::SPRINT, 0.7);
    pad.hold(Buttons::DODGE | Buttons::CROUCH, 0.3);
    assert_eq!(pad.motion(), Motion::Slide);
    let slide = pad.speed();
    pad.hold(Buttons::DODGE | Buttons::JUMP, 0.1);
    let jump = pad.speed();
    pad.hold(Buttons::DODGE, 0.1);
    pad.until(1.0, |p| p.grounded());
    let landing = pad.speed();
    println!("slide {slide:.1}, jump {jump:.1}, landing {landing:.1} m/s");
    assert!(
        slide >= metrics::SLIDE_SPEED - 0.1
            && jump >= slide - 0.4
            && landing > metrics::SPRINT_SPEED
    );
}

/// The button that closes a menu or chooses a checkpoint is still down in the first frames of play.
#[test]
fn leaving_a_menu_does_not_move_her() {
    for restart in [false, true] {
        for button in [Buttons::JUMP, Buttons::DODGE] {
            let mut pad = arena();
            let menu = InputFrame::default();
            for _ in 0..30 {
                pad.game.update(&menu, 0.0);
            }
            if restart {
                pad.game.restart_checkpoint();
            }
            let down = InputFrame {
                held: button,
                ..Default::default()
            };
            for _ in 0..12 {
                pad.game.update(&down, FRAME);
                assert_eq!(pad.motion(), Motion::Ground, "{button:?}, {restart}");
            }
        }
    }
}

#[test]
fn a_run_is_enough_to_slide() {
    let mut pad = Pad::at([0.0, 4.0, -198.0], 0.0);
    pad.stick = FORWARD;
    pad.wait(0.8);
    pad.tap(Buttons::CROUCH);
    assert_eq!(pad.motion(), Motion::Slide);
}

/// With the crouch as a toggle one press is one slide, not one on every landing.
#[test]
fn a_toggled_slide_happens_once() {
    let mut pad = Pad::at([0.0, 4.0, -196.0], 0.0);
    let controls = slm_core::settings::ControlSettings {
        toggle_crouch: true,
        ..Default::default()
    };
    pad.game.set_settings(Default::default(), controls);
    pad.stick = FORWARD;
    pad.wait(0.8);
    pad.tap(Buttons::CROUCH);
    assert_eq!(pad.motion(), Motion::Slide);
    pad.tap(Buttons::JUMP);
    pad.until(1.0, |p| !p.grounded());
    pad.until(2.0, |p| p.grounded());
    pad.wait(0.2);
    assert!(!matches!(pad.motion(), Motion::Slide | Motion::Crouch));
}

#[test]
fn stays_low_under_the_slab() {
    // Stops in the middle of the slide slab and tries to stand and jump there.
    let mut pad = Pad::at([0.0, -0.3, -40.8], 0.0);
    pad.stick = FORWARD * 0.6;
    pad.hold(Buttons::CROUCH, 0.7);
    pad.stick = Vec2::ZERO;
    pad.hold(Buttons::empty(), 0.5);
    assert!(pad.pos().z < -41.9 && pad.pos().z > -43.0, "{}", pad.pos());
    assert_eq!(pad.motion(), Motion::Crouch);
    pad.tap(Buttons::JUMP);
    pad.wait(0.1);
    assert!(pad.grounded() && pad.motion() == Motion::Crouch);
    pad.stick = FORWARD;
    pad.wait(0.8);
    assert_eq!(pad.motion(), Motion::Ground);
}

#[test]
fn put_down_under_something_low_she_ducks() {
    let mut pad = Pad::at([0.2, -0.3, -42.5], 0.0);
    assert_eq!(pad.motion(), Motion::Crouch);
    pad.stick = FORWARD;
    pad.until(1.0, |p| p.motion() == Motion::Ground);
    assert!(pad.pos().z < -43.0 && pad.grounded(), "{}", pad.pos());
}

#[test]
fn a_full_slide_leaves_time_to_see_the_wall_even_at_a_sprint() {
    let mut pad = Pad::at([0.0, 0.0, -31.0], 0.0);
    pad.stick = FORWARD;
    pad.until(1.0, |p| p.pos().z < -33.3);
    pad.hold(Buttons::JUMP, 0.15);
    pad.hold(Buttons::JUMP | Buttons::SPRINT, 0.1);
    pad.until(1.0, |p| p.grounded());
    pad.until(1.0, |p| p.pos().z < -39.5);
    pad.frame(Buttons::SPRINT | Buttons::CROUCH);
    pad.frame(Buttons::SPRINT);
    assert_eq!(pad.motion(), Motion::Slide);
    pad.until(1.0, |p| p.motion() == Motion::Ground);
    let remaining = pad.pos().z - slm_level::causeway::TAKEOFF;
    assert!(remaining >= metrics::SPRINT_SPEED, "{remaining} m left");
    pad.wait(1.0);
    assert!(pad.grounded());
}

#[test]
fn hard_landings_roll_when_moving() {
    let mut pad = Pad::at([1.0, 2.9, -74.0], std::f32::consts::PI);
    // Off the upper terrace, back towards the climb slab: 3.2 m plus the jump.
    pad.stick = FORWARD;
    pad.wait(0.2);
    pad.tap(Buttons::JUMP);
    pad.until(2.0, |p| p.motion() == Motion::LandRoll);
    let speed = pad.speed();
    pad.until(1.0, |p| p.motion() == Motion::Ground);
    assert!(speed > 5.0 && pad.speed() > 5.0, "{speed} {}", pad.speed());
}

#[test]
fn ledges_can_be_dropped_and_jumped_from() {
    let mut pad = Pad::at([1.4, -0.3, -70.6], 0.0);
    pad.stick = FORWARD;
    pad.hold(Buttons::JUMP, 0.2);
    pad.until(1.0, |p| p.motion() == Motion::LedgeHang);
    // Letting the stick go keeps her hanging.
    pad.stick = Vec2::ZERO;
    pad.hold(Buttons::empty(), 1.0);
    assert_eq!(pad.motion(), Motion::LedgeHang);
    let holds = pad.game.view().actors[0].body.hand_holds.unwrap();
    assert!(
        holds.iter().all(|h| (h.y - 2.9).abs() < 0.02) && holds[0].x < holds[1].x,
        "{holds:?}"
    );
    pad.tap(Buttons::CROUCH);
    pad.until(2.0, |p| p.grounded());
    assert!(pad.pos().y < 0.0);

    pad.stick = FORWARD;
    pad.hold(Buttons::JUMP, 0.2);
    pad.until(1.0, |p| p.motion() == Motion::LedgeHang);
    pad.stick = -FORWARD;
    pad.hold(Buttons::empty(), 0.1);
    pad.tap(Buttons::JUMP);
    assert!(pad.vel().z > 4.0 && pad.vel().y > 4.0, "{}", pad.vel());
}

#[test]
fn wall_run_can_be_jumped_off_forward_and_away() {
    let mut pad = Pad::at([1.7, -0.3, slm_level::causeway::TAKEOFF + 2.6], 0.0);
    pad.stick = Vec2::new(0.25, 0.97);
    pad.hold(Buttons::DODGE, 0.25);
    pad.hold(Buttons::DODGE | Buttons::JUMP, 0.2);
    pad.until(1.0, |p| matches!(p.motion(), Motion::WallRun { .. }));
    pad.hold(Buttons::DODGE, 0.4);
    pad.stick = FORWARD;
    pad.hold(Buttons::DODGE | Buttons::JUMP, 0.05);
    assert!(
        pad.vel().z < -8.0 && pad.vel().x < -2.5 && pad.vel().y > 6.0,
        "{}",
        pad.vel()
    );
}

#[test]
fn a_tap_on_the_grapple_is_enough_and_the_player_may_hesitate() {
    let mut pad = Pad::at([0.5, 2.9, -78.0], 0.0);
    pad.stick = FORWARD;
    pad.hold(Buttons::JUMP, 0.35);
    pad.hold(Buttons::empty(), 0.02);
    pad.tap(Buttons::GRAPPLE);
    pad.until(1.0, |p| p.motion() == Motion::Swing);
    pad.stick = Vec2::ZERO;
    pad.wait(6.0);
    assert_eq!(
        pad.motion(),
        Motion::Swing,
        "stays on the rope without holding anything"
    );
    let bottom = pad.game.sim().player.pos.y;
    assert!(bottom > -4.0);
    // Then pushes forward and gets across without pressing release.
    pad.stick = FORWARD;
    pad.until(8.0, |p| p.motion() != Motion::Swing);
    pad.until(3.0, |p| p.grounded());
    assert!(pad.pos().z < -105.0, "{}", pad.pos());
    let respawned = pad
        .events
        .iter()
        .any(|e| matches!(e, GameEvent::PlayerRespawn { .. }));
    assert!(!respawned);
}

#[test]
fn any_release_near_the_end_crosses() {
    let mut crossed = Vec::new();
    for tenths in 4..14 {
        let mut pad = Pad::at([0.5, 2.9, -76.0], 0.0);
        pad.stick = FORWARD;
        pad.wait(0.4);
        pad.hold(Buttons::JUMP, 0.25);
        pad.hold(Buttons::GRAPPLE, 0.1);
        pad.until(1.0, |p| p.motion() == Motion::Swing);
        let wait = tenths as f32 * 0.1;
        pad.wait(wait);
        let released_at = pad.pos().z;
        pad.tap(Buttons::JUMP);
        pad.until(6.0, |p| p.grounded());
        let ok = pad.pos().z < -104.0;
        println!(
            "released after {wait:.1} s at z {released_at:.1}: {}",
            if ok { "across" } else { "fell" }
        );
        crossed.push((released_at, ok));
    }
    assert!(
        crossed
            .iter()
            .filter(|(z, _)| *z < -99.0)
            .all(|(_, ok)| *ok),
        "{crossed:?}"
    );
    assert!(crossed.iter().any(|(z, _)| *z < -99.0));
}

#[test]
fn falling_costs_less_than_a_second() {
    let mut pad = Pad::at([0.0, 0.0, -31.0], 0.0);
    pad.stick = FORWARD;
    pad.until(2.0, |p| p.pos().y < slm_level::kill_height(p.pos().z));
    pad.stick = Vec2::ZERO;
    let back = pad.until(1.0, |p| {
        p.events
            .iter()
            .any(|e| matches!(e, GameEvent::PlayerRespawn { .. }))
    });
    assert!(
        pad.pos().z > -34.0 && pad.pos().y.abs() < 0.1,
        "{}",
        pad.pos()
    );
    let clear = pad.until(1.0, |p| p.game.view().atmosphere.fade == 0.0);
    println!(
        "moved after {back:.2} s, picture clear after {:.2} s",
        back + clear
    );
    assert!(back + clear < 0.8);
    // Immediately playable and not falling again.
    pad.stick = -FORWARD;
    pad.wait(0.2);
    assert!(pad.grounded() && pad.speed() > 4.0);
}

#[test]
fn swim_strokes_follow_speed_and_splash_on_the_pull() {
    let lake = slm_level::layout().water;
    let mut pad = Pad::at([lake.center.x, lake.level - 1.42, lake.center.y + 6.0], 0.0);
    pad.wait(1.0);
    assert!(
        pad.events
            .iter()
            .all(|e| !matches!(e, GameEvent::SwimStroke { .. }))
    );
    // Sample halfway between simulation steps to exercise cyclic interpolation.
    pad.game.update(&InputFrame::default(), FRAME * 0.5);
    pad.stick = FORWARD;
    let mut phase = pad.game.view().actors[0].body.progress;
    let mut pulls = 0;
    for (buttons, frames, rate) in [
        (Buttons::empty(), 210, 0.60),
        (Buttons::SPRINT, 145, 0.727),
        (Buttons::CROUCH, 110, 0.60),
    ] {
        let mut last_rate = 0.0;
        for _ in 0..frames {
            pad.frame(buttons);
            let body = &pad.game.view().actors[0].body;
            let advance = (body.progress - phase).rem_euclid(1.0);
            last_rate = advance / FRAME;
            assert!(last_rate <= 0.751, "stroke jumped at {:?}", body.motion);
            phase = body.progress;
            for e in pad.events.drain(..) {
                if let GameEvent::SwimStroke { pos } = e {
                    assert!((phase - 0.60).abs() <= 0.75 * FRAME, "pull at {phase}");
                    if body.motion == Motion::Swim {
                        assert!((pos.y - lake.level).abs() < 1e-3);
                    }
                    pulls += 1;
                }
            }
        }
        assert!((last_rate - rate).abs() < 0.025, "stroke rate {last_rate}");
    }
    assert_eq!(pad.motion(), Motion::Dive);
    assert_eq!(pulls, 3);
}

#[test]
fn drowning_warns_and_then_returns_to_the_shore() {
    let lake = slm_level::layout().water;
    let mut pad = Pad::at(
        [lake.center.x - 14.0, 2.6, lake.center.y - 2.0],
        -std::f32::consts::FRAC_PI_2,
    );
    pad.stick = FORWARD;
    pad.until(4.0, |p| p.motion() == Motion::Swim);
    pad.wait(1.0);
    pad.tap(Buttons::CROUCH);
    pad.stick = Vec2::ZERO;
    assert_eq!(pad.motion(), Motion::Dive);
    pad.hold(Buttons::CROUCH, 24.0);
    assert!(pad.game.view().hud.oxygen.unwrap() < 0.08);
    assert_eq!(pad.game.sim().player.health, 1.0);
    let survived = pad.until(12.0, |p| {
        p.events
            .iter()
            .any(|e| matches!(e, GameEvent::PlayerDown { .. }))
    });
    assert!(survived > 3.0, "{survived}");
    pad.hold(Buttons::empty(), 0.6);
    assert!(pad.grounded() && pad.game.sim().player.health == 1.0);
    assert!(pad.game.sim().player.wetness > 0.8);
}

#[test]
fn a_splash_comes_back_up_by_itself() {
    let lake = slm_level::layout().water;
    let mut pad = Pad::at([lake.center.x, 9.0, lake.center.y], 0.0);
    pad.until(3.0, |p| p.events.contains(&GameEvent::Submerge));
    let under = pad.until(4.0, |p| p.motion() == Motion::Swim);
    pad.wait(1.5);
    let float = lake.level - pad.pos().y;
    println!("surfaced after {under:.2} s, floats {float:.2} m deep");
    assert!((float - 1.42).abs() < 0.1 && pad.vel().length() < 0.2);
}

#[test]
fn waking_can_be_cut_short_but_looking_never_waits() {
    let mut game = Game::new(Default::default(), Default::default());
    game.begin();
    let turn = InputFrame {
        look: Vec2::new(0.02, 0.0),
        ..Default::default()
    };
    let mut last = game.view().camera.rotation;
    let mut turned = 0.0;
    for _ in 0..30 {
        let now = game.update(&turn, 1.0 / 60.0).camera.rotation;
        turned += now.angle_between(last);
        last = now;
    }
    assert!(turned > 0.02, "looking works during the flight");
    let run = InputFrame {
        move_axis: FORWARD,
        ..Default::default()
    };
    let mut time = 0.5;
    while game.view().actors[0].body.motion == Motion::Wake {
        game.update(&run, 1.0 / 60.0);
        time += 1.0 / 60.0;
    }
    println!("in control after {time:.2} s");
    assert!(time < 1.6);
}

#[test]
fn restart_returns_to_the_checkpoint() {
    let mut pad = arena();
    pad.game.debug_teleport(CheckpointId::Camp);
    pad.stick = FORWARD;
    pad.wait(1.5);
    pad.game.restart_checkpoint();
    let camp = slm_level::layout()
        .checkpoints
        .iter()
        .find(|c| c.id == CheckpointId::Camp)
        .unwrap();
    assert!(pad.pos().distance(camp.spawn) < 0.1);
}
