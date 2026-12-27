//! Loose things: pieces of broken crates, rubble and spent casings. These are real rigid bodies that
//! fall, bounce, roll and come to rest on the level and on each other.
//!
//! They live in a collision group of their own that no query asks for, so they never stop a
//! character, a bullet, a glance or the camera. Silver shoves them aside; nobody else notices.

use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec3};
use rapier3d::math::Pose;
use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder, RigidBodyHandle};
use slm_core::events::{GameEvent, Impact, PropSound, Rub, Slider, SurfaceKind, Thing};
use slm_core::math::Rng;
use slm_core::view::{Fx, Piece, PropKind, PropView};

use crate::physics::{Physics, group};
use crate::player::depth_at;

/// Between the real one and that of the characters, who fall faster than people do.
const GRAVITY: f32 = 15.0;
/// Pieces that exist at once. The oldest make way for new ones.
const MOST: usize = 130;
/// Impacts reported per step, the strongest first.
const MOST_IMPACTS: usize = 3;
/// Pieces heard sliding at once, and the speed from which they are.
const MOST_RUBS: usize = 4;
const QUIET: f32 = 0.3;
/// Time between two sounds of the same piece: a rattle is not a buzz.
const HUSH: f32 = 0.07;
/// Seconds a piece takes to dissolve.
const FADE: f32 = 0.7;
/// Pieces this far from Silver are forgotten.
const FAR: f32 = 80.0;
/// Below this nothing can be seen any more.
const ABYSS: f32 = -45.0;
/// Fastest a piece may go: nothing Silver kicks becomes a projectile.
const FASTEST: f32 = 11.0;
/// Keys of pieces in a snapshot, far away from those of other props.
const KEYS: u64 = 1 << 62;

struct Loose {
    piece: Piece,
    body: RigidBodyHandle,
    serial: u64,
    age: f32,
    /// Velocity before the solver ran.
    velocity: Vec3,
    hush: f32,
    /// Seconds since it began to dissolve.
    fading: Option<f32>,
    wet: bool,
}

pub struct Debris {
    pieces: Vec<Loose>,
    /// Shoves pieces out of Silver's way.
    shins: RigidBodyHandle,
    serial: u64,
    rng: Rng,
}

/// How a piece behaves.
struct Nature {
    density: f32,
    friction: f32,
    bounce: f32,
    /// Slowest blow that is worth a sound.
    audible: f32,
    /// Seconds until it dissolves.
    life: f32,
}

fn nature(piece: Piece) -> Nature {
    let nature = |density, friction, bounce, audible, life| Nature {
        density,
        friction,
        bounce,
        audible,
        life,
    };
    match piece {
        Piece::Panel => nature(1_500.0, 0.55, 0.22, 0.9, f32::MAX),
        Piece::Beam => nature(1_800.0, 0.55, 0.25, 0.9, f32::MAX),
        Piece::Rubble(_) => nature(2_400.0, 0.8, 0.12, 0.8, 16.0),
        Piece::Casing => nature(8_000.0, 0.35, 0.45, 0.45, 20.0),
    }
}

impl Debris {
    pub fn new(physics: &mut Physics) -> Self {
        physics.world.gravity = Vec3::NEG_Y * GRAVITY;
        let body = RigidBodyBuilder::kinematic_position_based().translation(Vec3::Y * -100.0);
        let shape = ColliderBuilder::capsule_y(0.45, 0.3).friction(0.1);
        let shins = physics.add_body(body, shape, group::SHINS, group::DEBRIS);
        Self {
            pieces: Vec::new(),
            shins,
            serial: 0,
            rng: Rng::new(0xDEB_215),
        }
    }

    /// Runs the solver around everything loose and reports what hit something. `feet` is Silver.
    pub fn step(
        &mut self,
        physics: &mut Physics,
        feet: Vec3,
        restless: bool,
        events: &mut Vec<GameEvent>,
        dt: f32,
    ) {
        if let Some(shins) = physics.world.bodies.get_mut(self.shins) {
            let to = feet + Vec3::Y * 0.8;
            if shins.translation().distance(to) > 1.0 {
                // Put somewhere else, not walking there.
                shins.set_position(Pose::from_translation(to), true);
            }
            shins.set_next_kinematic_position(Pose::from_translation(to));
        }
        for loose in &mut self.pieces {
            if restless {
                // Floors that fall do not wake what sleeps on them.
                physics.world.wake_up(loose.body, true);
            }
            if let Some(body) = physics.world.bodies.get(loose.body) {
                loose.velocity = body.linvel();
            }
        }
        physics.step();

        let mut hits: Vec<(f32, Impact)> = Vec::new();
        for loose in &mut self.pieces {
            loose.age += dt;
            loose.hush = (loose.hush - dt).max(0.0);
            if let Some(hit) = loose.settle(physics, dt) {
                hits.push((hit.speed * loose.piece.half().length(), hit));
            }
        }
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        hits.truncate(MOST_IMPACTS);
        events.extend(
            hits.into_iter()
                .map(|(_, hit)| GameEvent::Impact { hit, noise: 0.0 }),
        );

        let surplus = self.pieces.len().saturating_sub(MOST);
        for loose in &mut self.pieces[..surplus] {
            loose.fading.get_or_insert(0.0);
        }
        self.pieces.retain_mut(|loose| {
            if loose.age > nature(loose.piece).life {
                loose.fading.get_or_insert(0.0);
            }
            if let Some(t) = &mut loose.fading {
                *t += dt;
            }
            let at = physics.world.bodies[loose.body].translation();
            let gone = loose.fading.is_some_and(|t| t > FADE)
                || at.y < ABYSS
                || at.distance_squared(feet) > FAR * FAR;
            if gone {
                physics.world.remove_body(loose.body);
            }
            !gone
        });
    }

    /// Throws the pieces that belong to what happened in this step.
    pub fn react(&mut self, physics: &mut Physics, events: &[GameEvent]) {
        for event in events {
            match *event {
                GameEvent::PistolShot { muzzle, dir, .. } => self.casing(physics, muzzle, dir, 0.3),
                GameEvent::EnemyShot { muzzle, dir } => self.casing(physics, muzzle, dir, 0.55),
                GameEvent::Collapse { pos, size } => {
                    let spread = (size * 0.5).min(1.8);
                    self.rubble(physics, pos, spread, 2 + size as u32, 1.6);
                }
                GameEvent::Prop {
                    pos,
                    sound: PropSound::ChargeExplosion,
                } => self.rubble(physics, pos, 0.5, 7, 6.5),
                GameEvent::SwordHit {
                    pos,
                    surface: SurfaceKind::Stone,
                    heavy: true,
                    ..
                } => self.chips(physics, pos),
                _ => {}
            }
        }
    }

    /// Takes a crate apart. `dir` is where the blow went.
    pub fn shatter(
        &mut self,
        physics: &mut Physics,
        center: Vec3,
        turn: Quat,
        half: f32,
        dir: Vec3,
    ) {
        let mut parts = Vec::new();
        for face in [Vec3::X, Vec3::Y, Vec3::Z] {
            let lying = Quat::from_rotation_arc(Vec3::Z, face);
            for side in [-1.0, 1.0] {
                parts.push((Piece::Panel, face * side * (half - 0.03), lying));
            }
        }
        for k in 0..4 {
            let (x, z) = ([-1.0, 1.0][k & 1], [-1.0, 1.0][k >> 1]);
            let edge = half - Piece::Beam.half().x;
            let upright = Quat::from_rotation_x(TAU / 4.0);
            parts.push((Piece::Beam, Vec3::new(x, 0.0, z) * edge, upright));
            let across = if k & 1 == 0 {
                Quat::IDENTITY
            } else {
                Quat::from_rotation_y(TAU / 4.0)
            };
            let up = if k < 2 { edge } else { -edge };
            parts.push((Piece::Beam, Vec3::Y * up * 0.6, across));
        }
        for (piece, offset, pose) in parts {
            let offset = turn * offset;
            let away = offset.normalize_or(Vec3::Y);
            let speed = away * self.rng.range(1.2, 2.6)
                + dir * self.rng.range(1.5, 3.4)
                + Vec3::Y * self.rng.range(1.4, 3.0);
            self.throw(physics, piece, center + offset, turn * pose, speed, 7.0);
        }
    }

    fn casing(&mut self, physics: &mut Physics, muzzle: Vec3, dir: Vec3, back: f32) {
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let speed = side * self.rng.range(1.4, 2.3) + Vec3::Y * self.rng.range(1.6, 2.4)
            - dir * self.rng.range(0.1, 0.6);
        let turn = Quat::from_rotation_arc(Vec3::Y, dir.normalize_or(Vec3::Y));
        let at = muzzle - dir * back + Vec3::Y * 0.04;
        self.throw(physics, Piece::Casing, at, turn, speed, 26.0);
    }

    fn rubble(&mut self, physics: &mut Physics, pos: Vec3, spread: f32, count: u32, speed: f32) {
        for _ in 0..count.min(8) {
            let out = self.sphere();
            let size = (self.rng.unit() * Piece::RUBBLE as f32) as u8;
            let turn = Quat::from_scaled_axis(self.sphere() * 3.0);
            let velocity = out * self.rng.range(0.4, 1.0) * speed + Vec3::Y * speed * 0.6;
            let at = pos + out * spread + Vec3::Y * 0.4;
            let piece = Piece::Rubble(size.min(Piece::RUBBLE - 1));
            self.throw(physics, piece, at, turn, velocity, 5.0);
        }
    }

    fn chips(&mut self, physics: &mut Physics, pos: Vec3) {
        for _ in 0..2 {
            let velocity = self.sphere() * 2.4 + Vec3::Y * 2.0;
            self.throw(
                physics,
                Piece::Rubble(0),
                pos,
                Quat::IDENTITY,
                velocity,
                9.0,
            );
        }
    }

    /// Any direction, not quite evenly.
    fn sphere(&mut self) -> Vec3 {
        let mut part = || self.rng.range(-1.0, 1.0);
        Vec3::new(part(), part(), part()).normalize_or(Vec3::Y)
    }

    fn throw(
        &mut self,
        physics: &mut Physics,
        piece: Piece,
        at: Vec3,
        turn: Quat,
        velocity: Vec3,
        spin: f32,
    ) {
        let nature = nature(piece);
        let half = piece.half();
        let shape = match piece {
            Piece::Casing => ColliderBuilder::cylinder(half.y, half.x),
            _ => ColliderBuilder::cuboid(half.x, half.y, half.z),
        };
        let shape = shape
            .density(nature.density)
            .friction(nature.friction)
            .restitution(nature.bounce);
        let body = RigidBodyBuilder::dynamic()
            .pose(Pose::from_parts(at, turn))
            .linvel(velocity)
            .angvel(self.sphere() * spin)
            // Thin things on the thin shell of the terrain.
            .ccd_enabled(true)
            // Whatever rolls stops some day.
            .angular_damping(if piece == Piece::Casing { 1.2 } else { 0.5 });
        // Casings are too small to matter to anybody but the floor.
        let touches = match piece {
            Piece::Casing => group::OPAQUE,
            _ => group::OPAQUE | group::DEBRIS | group::SHINS,
        };
        let body = physics.add_body(body, shape, group::DEBRIS, touches);
        self.serial += 1;
        self.pieces.push(Loose {
            piece,
            body,
            serial: self.serial,
            age: 0.0,
            velocity,
            hush: 0.0,
            fading: None,
            wet: false,
        });
    }

    /// Pieces sliding or rolling over the level, the ones that matter most.
    pub fn rubs(&self, physics: &Physics, out: &mut Vec<Rub>) {
        let mut all: Vec<(f32, Rub)> = (self.pieces.iter())
            .filter(|loose| !loose.wet && loose.fading.is_none())
            .filter_map(|loose| {
                let rub = loose.rub(physics)?;
                let weight = loose.piece.half().length() * rub.velocity.length();
                Some((weight, rub))
            })
            .collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        out.extend(all.into_iter().take(MOST_RUBS).map(|(_, rub)| rub));
    }

    pub fn props(&self, physics: &Physics, out: &mut Vec<(u64, PropView)>) {
        out.extend(self.pieces.iter().map(|loose| {
            let body = &physics.world.bodies[loose.body];
            let view = PropView {
                kind: PropKind::Piece(loose.piece),
                transform: Mat4::from_rotation_translation(*body.rotation(), body.translation()),
                state: 1.0,
                fx: Fx {
                    dissolve: loose.fading.map_or(0.0, |t| (t / FADE).min(1.0)),
                    ..Fx::default()
                },
            };
            (KEYS | loose.serial, view)
        }));
    }

    /// Sweeps everything away.
    pub fn clear(&mut self, physics: &mut Physics) {
        for loose in self.pieces.drain(..) {
            physics.world.remove_body(loose.body);
        }
    }

    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// Where every piece is, for tests and tools.
    pub fn iter<'a>(
        &'a self,
        physics: &'a Physics,
    ) -> impl Iterator<Item = (Piece, Vec3, Vec3)> + 'a {
        self.pieces.iter().map(|loose| {
            let body = &physics.world.bodies[loose.body];
            (loose.piece, body.translation(), body.linvel())
        })
    }
}

impl Loose {
    /// How it moves over whatever it lies on, if it does.
    fn rub(&self, physics: &Physics) -> Option<Rub> {
        let body = &physics.world.bodies[self.body];
        let travel = body.linvel();
        if body.is_sleeping() || travel.length().max(body.angvel().length() * 0.1) < QUIET {
            return None;
        }
        let own = *body.colliders().first()?;
        let ground = physics.touching(own, group::OPAQUE)?;
        let at = body.translation();
        // The lowest point is the one that touches.
        let half = self.piece.half();
        let down = body.rotation().inverse() * Vec3::NEG_Y;
        let arm = *body.rotation() * (down.signum() * half);
        let skid = travel + body.angvel().cross(arm);
        let (skid, travel) = (skid.with_y(0.0), travel.with_y(0.0));
        let velocity = if skid.length_squared() > travel.length_squared() {
            skid
        } else {
            travel
        };
        let speed = velocity.length();
        (speed > QUIET).then(|| Rub {
            key: KEYS | self.serial,
            what: Slider::Piece(self.piece),
            surface: physics.surface(ground, at),
            pos: at + arm,
            velocity,
            slip: (skid.length() / speed).min(1.0),
        })
    }

    /// After the solver: how it hit something, if it did.
    fn settle(&mut self, physics: &mut Physics, dt: f32) -> Option<Impact> {
        let nature = nature(self.piece);
        let gravity = physics.world.gravity * dt;
        let body = physics.world.bodies.get_mut(self.body)?;
        if body.is_sleeping() {
            return None;
        }
        let at = body.translation();
        let now = body.linvel();
        if now.length_squared() > FASTEST * FASTEST {
            body.set_linvel(now.clamp_length_max(FASTEST), true);
        }
        let impact = |pos, surface, speed| Impact {
            pos,
            thing: Thing::Piece(self.piece),
            surface,
            speed,
        };
        if !self.wet && depth_at(at) > 0.05 {
            self.wet = true;
            body.set_linear_damping(3.5);
            body.set_angular_damping(3.0);
            return Some(impact(at, SurfaceKind::Water, now.length()));
        }
        // Only a contact changes the velocity by more than gravity does.
        let push = now - self.velocity - gravity;
        let speed = push.length();
        if speed < nature.audible || self.hush > 0.0 || self.wet {
            return None;
        }
        // Whatever pushed it is on the other side. Pieces and Silver's boots stay quiet.
        let reach = self.piece.half().length() + 0.08;
        let hit = physics.ray(at, -push / speed, reach, group::OPAQUE)?;
        self.hush = HUSH;
        let surface = physics.surface(hit.collider, hit.point);
        Some(impact(hit.point, surface, speed))
    }
}
