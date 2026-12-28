//! A player made of code for the combat tests.

// Every test crate uses its own part of this.
#![allow(dead_code)]

use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputFrame};
use slm_core::math::{flat, wrap_angle, yaw_of};
use slm_core::view::Motion;
use slm_game::STEP;
use slm_game::combat::PlayerActs;
use slm_game::enemies::Encounter;
use slm_game::player::Arms;
use slm_game::sim::Sim;
use slm_level::terrain;

/// Silver armed, awake and settled at `feet`, with these encounters ahead of her and all
/// others already won, as the story would have it.
pub fn sim_with(feet: Vec3, yaw: f32, encounters: &[Encounter]) -> Sim {
    let mut sim = Sim::new(Default::default(), Default::default());
    for encounter in Encounter::ALL {
        if !encounters.contains(&encounter) {
            sim.enemies.skip(encounter, &mut sim.physics);
        }
    }
    // Single-opponent recordings use the same flat training ring as before the expansion.
    if let Some(guard) = sim.enemies.get_mut(Encounter::Guardian.first_id()) {
        guard.post(terrain::point(0., -141.5), std::f32::consts::PI);
    }
    if encounters.contains(&Encounter::Drones) {
        sim.enemies.spawn(Encounter::Drones, &mut sim.physics);
    }
    sim.player.arms = Arms::all();
    sim.level.sword_in_altar = false;
    sim.place(feet, yaw);
    for _ in 0..4 {
        sim.step();
    }
    sim.events.clear();
    sim
}

/// The duel ring with nobody in it.
pub fn clear_field() -> Sim {
    sim_with(terrain::point(0.0, -134.0), 0.0, &[])
}

pub struct Pad {
    pub sim: Sim,
    /// Everything performed so far.
    pub acts: PlayerActs,
}

impl Pad {
    pub fn new(sim: Sim) -> Self {
        Self {
            sim,
            acts: PlayerActs::empty(),
        }
    }

    pub fn step(&mut self, held: Buttons, stick: Vec2) {
        self.sim.controls.frame(&InputFrame {
            held,
            move_axis: stick,
            ..Default::default()
        });
        self.sim.step();
        self.acts |= self.sim.combat.acts;
    }

    pub fn hold(&mut self, held: Buttons, seconds: f32) {
        for _ in 0..(seconds / STEP).round() as u32 {
            self.step(held, Vec2::ZERO);
        }
    }

    pub fn wait(&mut self, seconds: f32) {
        self.hold(Buttons::empty(), seconds);
    }

    /// Press and release.
    pub fn tap(&mut self, button: Buttons) {
        self.step(button, Vec2::ZERO);
        self.step(Buttons::empty(), Vec2::ZERO);
    }

    pub fn until(&mut self, limit: f32, what: &str, mut done: impl FnMut(&Sim) -> bool) {
        for _ in 0..(limit / STEP) as u32 {
            if done(&self.sim) {
                return;
            }
            self.step(Buttons::empty(), Vec2::ZERO);
        }
        panic!("waited {limit} s for {what}");
    }

    pub fn motion(&self) -> Motion {
        self.sim.player.view(Vec3::NEG_Z).body.motion
    }

    pub fn count(&self, matching: impl Fn(&GameEvent) -> bool) -> usize {
        self.sim.events.iter().filter(|e| matching(e)).count()
    }

    /// Turns the view to the closest enemy that is still standing.
    pub fn look_at_enemies(&mut self) {
        let view = self.sim.camera.direction();
        let closest = self
            .sim
            .enemies
            .iter()
            .filter(|e| e.alive())
            .min_by(|a, b| {
                let d = |p: Vec3| p.distance(self.sim.player.pos);
                d(a.pos).total_cmp(&d(b.pos))
            });
        if let Some(enemy) = closest {
            let to = enemy.center() - view.eye;
            let rise = (to.y / flat(to).length().max(0.5)).atan() - view.pitch;
            self.sim
                .camera
                .look(-wrap_angle(yaw_of(to) - view.yaw), rise);
        }
    }
}
