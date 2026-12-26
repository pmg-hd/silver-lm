//! Movement metrics. The level is measured against these numbers and the player controller uses
//! them as its tuning source, so a change here shows up in the layout tests immediately.

pub const GRAVITY: f32 = 22.0;
/// Extra gravity multiplier while falling, for a snappier arc.
pub const FALL_GRAVITY_SCALE: f32 = 1.25;
pub const WALK_SPEED: f32 = 2.0;
pub const RUN_SPEED: f32 = 5.4;
pub const SPRINT_SPEED: f32 = 8.4;
pub const CROUCH_SPEED: f32 = 2.6;
pub const JUMP_SPEED: f32 = 8.4;
/// Apex of a full jump in metres.
pub const JUMP_HEIGHT: f32 = JUMP_SPEED * JUMP_SPEED / (2.0 * GRAVITY);

pub const PLAYER_RADIUS: f32 = 0.32;
pub const PLAYER_HEIGHT: f32 = 1.72;
/// Capsule height while crouched or sliding.
pub const PLAYER_LOW_HEIGHT: f32 = 0.95;
/// Walkable step without jumping.
pub const STEP_HEIGHT: f32 = 0.38;
/// Highest ledge (above the feet when standing) reachable with jump + grab.
pub const LEDGE_REACH: f32 = 3.5;
/// Obstacles up to this height are vaulted automatically when running into them.
pub const VAULT_HEIGHT: f32 = 1.15;

pub const WALL_RUN_SPEED: f32 = 8.8;
pub const WALL_RUN_TIME: f32 = 1.15;
pub const SLIDE_TIME: f32 = 0.85;
pub const SLIDE_SPEED: f32 = 9.5;

pub const GRAPPLE_RANGE: f32 = 24.0;

/// Air time of a full jump landing at the same height.
pub fn jump_air_time() -> f32 {
    let rise = JUMP_SPEED / GRAVITY;
    let fall = (2.0 * JUMP_HEIGHT / (GRAVITY * FALL_GRAVITY_SCALE)).sqrt();
    rise + fall
}

/// Horizontal reach of a level sprint jump.
pub fn sprint_jump_distance() -> f32 {
    SPRINT_SPEED * jump_air_time()
}

pub fn run_jump_distance() -> f32 {
    RUN_SPEED * jump_air_time()
}
