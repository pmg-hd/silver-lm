//! Drive the same interactions and movement as a player in headless captures.
use super::{Detour, Showcase};
use crate::{
    Game,
    enemies::{Encounter, Status},
    journey::Stage,
};
use glam::{Vec2, Vec3};
use slm_core::{
    input::{Buttons, InputFrame},
    math::{wrap_angle, yaw_of},
};
use slm_level::road::{BOARD, KEEPER, LENS, PRISM, YARD};

pub struct Road {
    fight: Showcase,
    arrival: super::Arrival,
    wait: f32,
    step: usize,
    detour: Detour,
}

impl Road {
    pub fn new(seed: u64, quarry: bool) -> Self {
        Self {
            fight: Showcase::quarry(seed),
            arrival: super::Arrival::new(seed),
            wait: 0.,
            step: if quarry { 10 } else { 0 },
            detour: Detour::default(),
        }
    }
    pub fn input(&mut self, game: &Game, dt: f32) -> InputFrame {
        let sim = game.sim();
        let mut frame = InputFrame::default();
        self.wait -= dt;
        if self.wait > 0. {
            return frame;
        }
        let p = sim.journey.progress;
        let feet = sim.player.pos;
        let mut walk = |target: Vec3| {
            let dir = self.detour.steer(
                game,
                ((target - feet) * Vec3::new(1., 0., 1.)).normalize_or_zero(),
                dt,
            );
            let angle = wrap_angle(yaw_of(dir) - sim.camera.direction().yaw);
            InputFrame {
                move_axis: Vec2::new(-angle.sin(), angle.cos()),
                look: Vec2::new((-angle).clamp(-dt * 3., dt * 3.), 0.),
                ..Default::default()
            }
        };
        // Two visits to the board, one conversation, then free navigation
        // until the second conversation. Never change simulation facts here.
        let target = match self.step {
            0 | 3 => BOARD,
            7 => KEEPER,
            10 if sim.enemies.status(Encounter::Quarry) == Status::Fighting => {
                return self.fight.input(game, dt);
            }
            10 if !p.cleared && feet.z > -432. => return walk(Vec3::new(0., -8., -436.)),
            10 if !p.cleared => return walk(YARD),
            10 if p.lamp == Stage::Active && !p.lens => LENS,
            10 if p.lamp == Stage::Active && !p.prism => PRISM,
            10 if p.lamp != Stage::Active => return self.arrival.input(game, dt),
            10 if feet.z < -432. => return walk(Vec3::new(0., -8., -430.)),
            10 => KEEPER,
            15.. if feet.z > -435. => return walk(Vec3::new(0., -8., -439.)),
            15.. => return self.arrival.input(game, dt),
            _ => feet,
        };
        if target != feet && feet.distance(target) > 2.35 {
            return walk(target);
        }
        if sim.player.ground.is_none() {
            return frame;
        }
        frame.pressed = match self.step {
            0 | 3 | 7 | 10 => Buttons::INTERACT,
            4 => Buttons::UI_DOWN,
            14 => Buttons::UI_BACK,
            _ => Buttons::UI_ACCEPT,
        };
        self.wait = match self.step {
            0 | 1 | 5 | 7 | 8 | 11 | 13 => 2.,
            3 | 4 | 12 => 0.75,
            _ => 0.55,
        };
        if target != LENS && target != PRISM {
            self.step += 1;
        }
        frame
    }
}
