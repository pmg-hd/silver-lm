//! Headless route through the mill, both sides of the bridge and the registry.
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
use slm_level::aurelia::*;

pub struct Arrival {
    fight: Showcase,
    detour: Detour,
    wait: f32,
    stop: usize,
}

impl Arrival {
    pub fn new(seed: u64) -> Self {
        Self {
            fight: Showcase::mill(seed),
            detour: Detour::default(),
            wait: 0.,
            stop: 0,
        }
    }

    pub fn input(&mut self, g: &Game, dt: f32) -> InputFrame {
        let sim = g.sim();
        let p = sim.journey.progress;
        let pos = sim.player.pos;
        let idle = InputFrame::default();
        self.wait -= dt;
        if self.wait > 0. {
            return idle;
        }
        if let Some(c) = &g.view().hud.conversation {
            self.wait = 1.85;
            let pressed = match c.line {
                "teo.paid" | "ines.signed" | "kite.repaired" => Buttons::UI_BACK,
                _ => Buttons::UI_ACCEPT,
            };
            return InputFrame { pressed, ..idle };
        }
        if p.registered {
            return self.terraces(g, dt);
        }
        if sim.enemies.status(Encounter::Mill) == Status::Fighting {
            return self.fight.input(g, dt);
        }
        let (target, interact) = match p.mail {
            Stage::Available if pos.z > -585. => {
                (Vec3::new(trail(pos.z - 3.), Y, pos.z - 7.), false)
            }
            Stage::Available if pos.z > -626. => (Vec3::new(0., Y, -629.), false),
            Stage::Available if pos.z > -664. => (Vec3::new(0., Y, -667.), false),
            Stage::Available => (LIGHTER, true),
            Stage::Active if !p.satchel && pos.z < -660. => (Vec3::new(0., Y, -657.), false),
            Stage::Active if !p.satchel => (BAG, true),
            // Approaching from town, we can slip behind the guards and pick
            // up the satchel before they notice us. The road still isn't safe.
            Stage::Active if !p.mill_clear => (MILL + Vec3::Z * 9., false),
            Stage::Active if pos.z > -664. => (Vec3::new(0., Y, -667.), false),
            Stage::Active if pos.z > -698. => (Vec3::new(0., Y, -701.), false),
            Stage::Active => (WRIGHT, true),
            Stage::Paid if pos.z > -737. => (Vec3::new(3., Y, -740.), false),
            Stage::Paid if !p.registered => (CLERK, true),
            _ => return idle,
        };
        if interact && pos.distance(target) < 2.40 {
            if sim.player.ground.is_none() {
                return idle;
            }
            self.wait = 2.2;
            return InputFrame {
                pressed: Buttons::INTERACT,
                ..idle
            };
        }
        let wish = (target - pos).with_y(0.).normalize_or_zero();
        let dir = self.detour.steer(g, wish, dt);
        let angle = wrap_angle(yaw_of(dir) - sim.camera.direction().yaw);
        InputFrame {
            move_axis: Vec2::new(-angle.sin(), angle.cos()),
            look: Vec2::new((-angle).clamp(-dt * 3., dt * 3.), 0.),
            ..idle
        }
    }

    // A full walk in both directions using the street openings, never teleporting.
    fn terraces(&mut self, g: &Game, dt: f32) -> InputFrame {
        let sim = g.sim();
        let p = sim.journey.progress;
        let idle = InputFrame::default();
        if p.kite == Stage::Paid {
            return idle;
        }
        let route: &[(f32, f32)] = match (p.kite, p.thread, p.fabric) {
            (Stage::Available, _, _) => &[
                (3., -735.),
                (-4., -735.),
                (-4., -723.),
                (-21., -723.),
                (-21., -729.),
            ],
            (_, false, _) => &[
                (-21., -723.),
                (-4., -723.),
                (-4., -735.),
                (-18., -735.),
                (-18., -766.),
                (-22., -771.),
                (-22., -811.),
                (-32., -819.),
                (-32., -831.),
            ],
            (_, true, false) => &[(-32., -820.), (34.5, -820.), (34.5, -824.)],
            _ => &[
                (34.5, -819.),
                (29., -813.),
                (22., -809.),
                (22., -766.),
                (18., -764.),
                (18., -755.),
                (-18., -755.),
                (-18., -735.),
                (-4., -735.),
                (-4., -723.),
                (-21., -723.),
                (-21., -729.),
            ],
        };
        let (x, z) = route[self.stop];
        let dir = Vec3::new(x, sim.player.pos.y, z) - sim.player.pos;
        if dir.length() < 0.4 {
            self.stop += 1;
            if self.stop == route.len() {
                self.stop = 0;
                self.wait = 1.8;
                return InputFrame {
                    pressed: Buttons::INTERACT,
                    ..idle
                };
            }
            return idle;
        }
        let angle = wrap_angle(yaw_of(dir) - sim.camera.direction().yaw);
        InputFrame {
            move_axis: Vec2::new(-angle.sin(), angle.cos()),
            look: Vec2::new((-angle).clamp(-dt * 3., dt * 3.), 0.),
            ..idle
        }
    }
}
