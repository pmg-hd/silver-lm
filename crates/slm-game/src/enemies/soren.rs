//! Soren Halberg: an actor posed by the story. He cannot be attacked, hooked nor aimed at.

use glam::{Quat, Vec3};
use slm_core::math::{flat, yaw_of};
use slm_core::view::{ActorId, ActorKind, ActorView, BodyState, Fx, Motion};

pub const SOREN_ID: ActorId = 50;

#[derive(Clone, Debug)]
pub struct Soren {
    pub position: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    /// 0 solid .. 1 gone.
    pub dissolve: f32,
    pub look_at: Option<Vec3>,
    pub mouth_open: f32,
    motion: Motion,
    time: f32,
}

impl Soren {
    pub fn new(position: Vec3, yaw: f32) -> Self {
        Self {
            position,
            yaw,
            velocity: Vec3::ZERO,
            dissolve: 0.0,
            look_at: None,
            mouth_open: 0.0,
            motion: Motion::Talk,
            time: 0.0,
        }
    }

    /// Where the level places him, looking at `target`.
    pub fn on_balcony(target: Vec3) -> Self {
        let at = slm_level::layout().soren;
        Self {
            look_at: Some(target),
            ..Self::new(at, yaw_of(flat(target - at)))
        }
    }

    /// Changes what he does; repeating the current motion does not restart it.
    pub fn play(&mut self, motion: Motion) {
        if self.motion != motion {
            self.motion = motion;
            self.time = 0.0;
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.time += dt;
        self.position += self.velocity * dt;
    }

    pub fn view(&self) -> ActorView {
        let mut body = BodyState {
            motion: self.motion,
            time: self.time,
            velocity: self.velocity,
            look_at: self.look_at,
            ..BodyState::default()
        };
        body.face.mouth_open = self.mouth_open;
        ActorView {
            id: SOREN_ID,
            kind: ActorKind::Soren,
            position: self.position,
            rotation: Quat::from_rotation_y(self.yaw),
            body,
            loadout: Default::default(),
            fx: Fx {
                dissolve: self.dissolve,
                ..Fx::default()
            },
        }
    }
}
