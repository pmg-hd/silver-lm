//! Runtime state of the level: everything that moves, opens, falls or can be picked up.

use glam::{Mat4, Quat, Vec3};
use rapier3d::math::Pose;
use rapier3d::prelude::{ColliderBuilder, ColliderHandle};
use slm_core::events::{GameEvent, PropSound, SurfaceKind};
use slm_core::math::{approach, smoothstep};
use slm_core::view::{Fx, PropKind, PropView};
use slm_level::{CheckpointId, DynamicId, GATE_TRAVEL, GrappleKind, Layout, Look, Shape, metrics};

use crate::grapple::{Candidate, HookKind, Target};
use crate::physics::{ColliderInfo, ColliderKind, Physics, group};

/// A slab lets go this long after the first step on it.
const SLAB_FUSE: f32 = 0.9;
/// Slabs on which she reappears, or has to aim from, wait longer.
const PATIENT_FUSE: f32 = 4.2;
/// The run-up to a glyph wall: time to get up from the slide before it.
const RUN_UP_FUSE: f32 = 1.5;
const SLAB_GRAVITY: f32 = 17.0;
/// How far the counterweight ring comes down when pulled.
const RING_TRAVEL: f32 = 1.5;
const GATE_TIME: f32 = 2.6;
/// Slabs below this are gone.
const ABYSS: f32 = -60.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum SlabState {
    Firm,
    Shaking(f32),
    Falling { speed: f32, time: f32 },
    Gone,
}

struct Slab {
    index: u8,
    home: Vec3,
    half: Vec3,
    collider: ColliderHandle,
    state: SlabState,
    fuse: f32,
    drop: f32,
}

struct Barrier {
    id: DynamicId,
    transform: Mat4,
    position: Vec3,
    collider: ColliderHandle,
    up: bool,
    opacity: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Gate {
    open: f32,
    /// The counterweight has been released; the gate finishes on its own.
    released: bool,
    /// Ring displacement 0..1.
    pull: f32,
    tugged: bool,
}

/// Something Silver picks up by touching it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pickup {
    Vial,
    Relic,
}

/// Position of an entity in the ECS world: feet for characters, centre for objects.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub position: Vec3,
    pub yaw: f32,
}

/// Draws an entity as a prop.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub kind: PropKind,
    pub state: f32,
}

pub struct LevelState {
    layout: &'static Layout,
    gate: Gate,
    gate_collider: ColliderHandle,
    gate_home: Vec3,
    slabs: Vec<Slab>,
    barriers: Vec<Barrier>,
    /// Highlight of every entry of `Layout::grapples`.
    pub rain_hooks: [bool; 3],
    highlight: Vec<f32>,
    /// Seconds since the bridge started to give way.
    escape: Option<f32>,
    pub pod_open: f32,
    /// 1 while the drill spins.
    pub drill: f32,
    pub sword_in_altar: bool,
    pub charges_armed: bool,
    pub time: f32,
    pub checkpoint: CheckpointId,
}

/// Half the side of a crate of the arena.
const ARENA_CRATE: f32 = 0.55;
/// Where they stand: angle around the middle, from the entry, and distance to it. Away from the
/// middle, so that leaps are free, and in front of the columns, so that throws find them.
const ARENA_CRATES: [(f32, f32); 6] = [
    (1.02, 9.4),
    (2.02, 9.0),
    (2.62, 9.8),
    (3.62, 9.2),
    (4.30, 9.6),
    (5.22, 9.0),
];

impl LevelState {
    pub fn new(physics: &mut Physics) -> Self {
        let layout = slm_level::layout();
        let mut slabs = Vec::new();
        let mut barriers = Vec::new();
        let mut gate = None;
        for solid in &layout.dynamics {
            let shape = ColliderBuilder::cuboid(solid.half.x, solid.half.y, solid.half.z)
                .position(Pose::from_translation(solid.position));
            let barrier = matches!(
                solid.id,
                DynamicId::ArenaEntry | DynamicId::ArenaExit | DynamicId::Seal(_)
            );
            let membership = if barrier {
                group::BARRIER
            } else {
                group::MOVING
            };
            let surface = if barrier {
                SurfaceKind::Crystal
            } else {
                SurfaceKind::Stone
            };
            let info = ColliderInfo {
                kind: ColliderKind::Dynamic(solid.id),
                surface,
                runnable: false,
            };
            let collider = physics.add(shape, membership, info);
            match solid.id {
                DynamicId::TempleGate => gate = Some((collider, solid.position)),
                DynamicId::ArenaEntry | DynamicId::ArenaExit | DynamicId::Seal(_) => {
                    let up = solid.id != DynamicId::ArenaEntry;
                    physics.set_enabled(collider, up);
                    let opacity = if up { 1.0 } else { 0.0 };
                    let mut transform = Mat4::from_translation(solid.position);
                    if matches!(solid.id, DynamicId::Seal(_)) {
                        if solid.half.z > solid.half.x {
                            transform *= Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
                        }
                        transform *= Mat4::from_scale(Vec3::new(
                            solid.half.x.max(solid.half.z) / 6.6,
                            1.,
                            1.,
                        ));
                    }
                    barriers.push(Barrier {
                        transform,
                        id: solid.id,
                        position: solid.position,
                        collider,
                        up,
                        opacity,
                    });
                }
                DynamicId::Bridge(index) => slabs.push(Slab {
                    index,
                    home: solid.position,
                    half: solid.half,
                    collider,
                    state: SlabState::Firm,
                    fuse: slab_fuse(layout, solid.position, solid.half),
                    drop: 0.0,
                }),
            }
        }
        let (gate_collider, gate_home) = gate.expect("the layout has a temple gate");
        physics.step();
        Self {
            layout,
            gate: Gate::default(),
            gate_collider,
            gate_home,
            slabs,
            barriers,
            rain_hooks: [false; 3],
            highlight: vec![0.0; layout.grapples.len()],
            escape: None,
            pod_open: 0.0,
            drill: 1.0,
            sword_in_altar: true,
            charges_armed: false,
            time: 0.0,
            checkpoint: CheckpointId::Pod,
        }
    }

    /// Creates the entities that live in the level from the start.
    pub fn populate(&self, world: &mut hecs::World, physics: &mut Physics) {
        for &position in &self.layout.vials {
            let place = Place { position, yaw: 0.0 };
            world.spawn((
                place,
                Prop {
                    kind: PropKind::Vial,
                    state: 1.0,
                },
                Pickup::Vial,
            ));
        }
        let relic = Place {
            position: self.layout.relic,
            yaw: 0.0,
        };
        world.spawn((
            relic,
            Prop {
                kind: PropKind::Relic,
                state: 1.0,
            },
            Pickup::Relic,
        ));
        for solid in self
            .layout
            .solids
            .iter()
            .filter(|s| s.look == slm_level::Look::Crate)
        {
            let slm_level::Shape::Box(half) = solid.shape else {
                continue;
            };
            spawn_crate(
                world,
                physics,
                solid.position,
                solid.rotation,
                half,
                solid.surface,
            );
        }
        physics.step();
    }

    /// Whole crates in the hall, whatever was left of the ones before.
    pub fn stock_arena(&self, world: &mut hecs::World, physics: &mut Physics) {
        let center = self.layout.arena_center;
        let old: Vec<_> = world
            .query::<(hecs::Entity, &Place, &Crate)>()
            .iter()
            .filter(|(_, place, _)| {
                place.position.distance(center) < self.layout.arena_radius + 1.0
            })
            .map(|(entity, _, crate_)| (entity, crate_.collider))
            .collect();
        for (entity, collider) in old {
            world.despawn(entity).expect("the entity was just found");
            physics.remove(collider);
        }
        let half = Vec3::splat(ARENA_CRATE);
        for (turn, out) in ARENA_CRATES {
            let around = Quat::from_rotation_y(turn);
            let position = center + around * Vec3::Z * out + Vec3::Y * half.y;
            let rotation = Quat::from_rotation_y(turn * 2.3);
            spawn_crate(world, physics, position, rotation, half, SurfaceKind::Metal);
        }
        physics.step();
    }

    // --- Direction ----------------------------------------------------------------------------

    /// The supports are blown: from now on slabs fall after being stepped on.
    pub fn start_escape(&mut self, events: &mut Vec<GameEvent>) {
        if self.escape.is_none() {
            self.escape = Some(0.0);
            self.set_barrier(DynamicId::ArenaExit, false, events);
            events.push(GameEvent::Quake {
                strength: 0.9,
                seconds: 1.6,
            });
        }
    }

    /// Crossing to the aqueduct retires the moving bridge, including on Continue.
    pub fn end_escape(&mut self) {
        self.escape = None;
        for slab in &mut self.slabs {
            slab.state = SlabState::Gone;
        }
    }

    pub fn escape_time(&self) -> Option<f32> {
        self.escape
    }

    /// Makes one slab shake now and fall after `delay`, stepped on or not.
    pub fn loosen_slab(&mut self, index: u8, delay: f32) {
        if let Some(slab) = self.slabs.iter_mut().find(|s| s.index == index)
            && slab.state == SlabState::Firm
        {
            slab.fuse = delay;
            slab.state = SlabState::Shaking(0.0);
        }
    }

    /// Puts every slab back, for a new attempt.
    pub fn restore_bridge(&mut self) {
        for slab in &mut self.slabs {
            slab.state = SlabState::Firm;
            slab.drop = 0.0;
            slab.fuse = slab_fuse(self.layout, slab.home, slab.half);
        }
    }

    /// Gives every slab that still stands `more` seconds, for whoever keeps falling.
    pub fn ease_bridge(&mut self, more: f32) {
        for slab in &mut self.slabs {
            slab.fuse += more;
        }
    }

    pub fn slab_is_firm(&self, index: u8) -> bool {
        self.slabs
            .iter()
            .any(|s| s.index == index && s.state == SlabState::Firm)
    }

    pub fn set_seal(
        &mut self,
        gate: slm_level::Seal,
        up: bool,
        listener: Vec3,
        events: &mut Vec<GameEvent>,
    ) {
        let id = DynamicId::Seal(gate);
        if let Some(barrier) = self.barriers.iter_mut().find(|b| b.id == id) {
            if barrier.position.distance(listener) > 32. {
                barrier.up = up;
            } else {
                self.set_barrier(id, up, events);
            }
        }
    }

    pub fn set_barrier(&mut self, id: DynamicId, up: bool, events: &mut Vec<GameEvent>) {
        if let Some(barrier) = self.barriers.iter_mut().find(|b| b.id == id)
            && barrier.up != up
        {
            barrier.up = up;
            let sound = if up {
                PropSound::BarrierUp
            } else {
                PropSound::BarrierDown
            };
            events.push(GameEvent::Prop {
                pos: barrier.position,
                sound,
            });
        }
    }

    pub fn barrier_is_up(&self, id: DynamicId) -> bool {
        self.barriers.iter().any(|b| b.id == id && b.up)
    }

    /// The player is pulling hook `index` of the layout; `amount` 0..1 this step.
    pub fn tug(&mut self, index: usize, amount: f32) {
        if self.layout.grapples[index].kind == GrappleKind::Pull && !self.gate.released {
            self.gate.tugged = true;
            self.gate.pull = self.gate.pull.max(amount);
        }
    }

    /// The counterweight falls and the gate goes up for good.
    pub fn release_counterweight(&mut self, events: &mut Vec<GameEvent>) {
        if !self.gate.released {
            self.gate.released = true;
            let pos = self.layout.gate_ring;
            events.push(GameEvent::Prop {
                pos,
                sound: PropSound::MechanismClick,
            });
            events.push(GameEvent::Prop {
                pos: self.gate_home,
                sound: PropSound::GateGrind,
            });
            events.push(GameEvent::Quake {
                strength: 0.22,
                seconds: GATE_TIME,
            });
        }
    }

    pub fn gate_opening(&self) -> f32 {
        self.gate.open
    }

    /// Opens the gate without ceremony (checkpoints past it).
    pub fn force_gate(&mut self) {
        self.gate = Gate {
            open: 1.0,
            released: true,
            pull: 1.0,
            tugged: false,
        };
    }

    /// Downwards speed of a moving solid.
    pub fn fall_speed(&self, id: DynamicId) -> f32 {
        self.slabs
            .iter()
            .find(|s| DynamicId::Bridge(s.index) == id)
            .map_or(0.0, |s| {
                if let SlabState::Falling { speed, .. } = s.state {
                    speed
                } else {
                    0.0
                }
            })
    }

    // --- Simulation ---------------------------------------------------------------------------

    pub fn step(&mut self, physics: &mut Physics, events: &mut Vec<GameEvent>, dt: f32) {
        self.time += dt;
        if let Some(t) = &mut self.escape {
            *t += dt;
        }
        self.step_gate(physics, events, dt);
        for barrier in &mut self.barriers {
            let target = if barrier.up { 1.0 } else { 0.0 };
            barrier.opacity = approach(barrier.opacity, target, dt / 0.6);
            physics.set_enabled(barrier.collider, barrier.up);
        }
        for slab in &mut self.slabs {
            slab.step(physics, events, dt);
        }
    }

    fn step_gate(&mut self, physics: &mut Physics, events: &mut Vec<GameEvent>, dt: f32) {
        let gate = &mut self.gate;
        if gate.released {
            gate.pull = approach(gate.pull, 1.0, dt / 0.3);
            if gate.open < 1.0 {
                gate.open = (gate.open + dt / GATE_TIME).min(1.0);
                if gate.open == 1.0 {
                    let pos = self.gate_home + Vec3::Y * GATE_TRAVEL;
                    events.push(GameEvent::Prop {
                        pos,
                        sound: PropSound::GateThud,
                    });
                    events.push(GameEvent::Quake {
                        strength: 0.35,
                        seconds: 0.4,
                    });
                }
            }
        } else if !gate.tugged {
            // Let go too soon: the weight wins.
            gate.pull = approach(gate.pull, 0.0, dt / 0.5);
        }
        gate.tugged = false;
        let pose = Pose::from_translation(self.gate_position());
        if physics.world.colliders[self.gate_collider].translation() != pose.translation {
            physics.place(self.gate_collider, pose);
        }
    }

    /// The gate already creaks a hand's width up while the ring is being pulled.
    fn gate_position(&self) -> Vec3 {
        let eased = smoothstep(0.0, 1.0, self.gate.open);
        let creak = 0.16 * self.gate.pull;
        self.gate_home + Vec3::Y * (creak + (GATE_TRAVEL - creak) * eased)
    }

    pub fn ring_position(&self) -> Vec3 {
        self.layout.gate_ring - Vec3::Y * RING_TRAVEL * self.gate.pull
    }

    /// Weight on a slab during the escape lights its fuse.
    pub fn stand_on(&mut self, id: Option<DynamicId>) {
        if self.escape.is_some()
            && let Some(DynamicId::Bridge(index)) = id
            && let Some(slab) = self.slabs.iter_mut().find(|s| s.index == index)
            && slab.state == SlabState::Firm
        {
            slab.state = SlabState::Shaking(0.0);
        }
    }

    /// The temple is linear. Beyond it, crossing back through the sluice also saves.
    pub fn reach_checkpoint(&mut self, feet: Vec3) -> bool {
        if self.checkpoint.on_road() {
            // A few metres between triggers keep a footstep on a seam from saving twice.
            let next = self.layout.checkpoints.iter().find(|c| {
                c.id.on_road() && c.zone.contains(feet) && feet.z < c.zone.max.z - 1.
                    && feet.z > c.zone.min.z + 3.
            });
            if let Some(c) = next && c.id != self.checkpoint {
                self.checkpoint = c.id;
                return true;
            }
            return false;
        }
        let order = |id| self.layout.checkpoints.iter().position(|c| c.id == id);
        let current = order(self.checkpoint);
        let reached = self
            .layout
            .checkpoints
            .iter()
            .enumerate()
            .filter(|(i, c)| Some(*i) > current && c.zone.contains(feet))
            .map(|(_, c)| c.id)
            .next_back();
        if let Some(id) = reached {
            self.checkpoint = id;
        }
        reached.is_some()
    }

    fn hook_enabled(&self, i: usize) -> bool {
        let start = self.layout.grapples.len() - self.rain_hooks.len();
        i < start || self.rain_hooks[i - start]
    }

    /// Hooks of the level that can be used this step.
    pub fn hooks(&self) -> impl Iterator<Item = Candidate> + '_ {
        self.layout
            .grapples
            .iter()
            .enumerate()
            .filter_map(|(i, point)| {
                if !self.hook_enabled(i) {
                    return None;
                }
                let pull = point.kind == GrappleKind::Pull;
                if pull && self.gate.released {
                    return None;
                }
                let position = if pull {
                    self.ring_position()
                } else {
                    point.position
                };
                Some(Candidate {
                    target: Target::Point(i),
                    kind: HookKind::Level(point.kind),
                    position,
                    near: Candidate::NEAR,
                })
            })
    }

    /// Brightens the ring the bracer would pick.
    pub fn highlight(&mut self, chosen: Option<(usize, f32)>, dt: f32) {
        for (i, value) in self.highlight.iter_mut().enumerate() {
            let target = chosen
                .filter(|(c, _)| *c == i)
                .map_or(0.0, |(_, ready)| ready);
            *value = slm_core::math::damp(*value, target, 9.0, dt);
        }
    }

    // --- View ---------------------------------------------------------------------------------

    /// Unique pieces of the level, in a fixed order. Transforms of the gate, barriers and slabs
    /// are at the centre of their box; everything else uses the point given by the layout.
    pub fn props(&self, out: &mut Vec<PropView>) {
        let l = self.layout;
        let mut push = |kind, transform: Mat4, state: f32| {
            out.push(PropView {
                kind,
                transform,
                state,
                fx: Fx::default(),
            });
        };
        let at = Mat4::from_translation;
        for side in 0..2 {
            push(PropKind::PodWing(side), at(l.pod), self.pod_open);
        }
        push(
            PropKind::AltarSword,
            at(l.altar),
            if self.sword_in_altar { 1.0 } else { 0.0 },
        );
        push(
            PropKind::TempleGate,
            at(self.gate_position()),
            self.gate.open,
        );
        push(PropKind::GateRing, at(self.ring_position()), self.gate.pull);
        for (i, point) in l.grapples.iter().enumerate() {
            if self.hook_enabled(i) && point.kind != GrappleKind::Pull {
                let turn = Quat::from_rotation_y(self.time * 0.35 + i as f32);
                let bob = Vec3::Y * 0.06 * (self.time * 1.1 + i as f32 * 2.0).sin();
                let transform = Mat4::from_rotation_translation(turn, point.position + bob);
                push(PropKind::GrappleAnchor, transform, self.highlight[i]);
            }
        }
        for barrier in &self.barriers {
            push(PropKind::Barrier, barrier.transform, barrier.opacity);
        }
        for slab in &self.slabs {
            push(
                PropKind::BridgeSlab(slab.index),
                slab.transform(),
                slab.view_state(),
            );
        }
        let hum = Vec3::Y * 0.25 * (self.time * 0.6).sin();
        push(
            PropKind::Core,
            at(l.core + hum),
            self.escape.map_or(0.0, |t| (t * 0.5).min(1.0)),
        );
        push(PropKind::Drill, at(l.drill), self.drill);
        for &charge in &l.charges {
            let beat = (self.time * 2.6).fract();
            let blink = if self.charges_armed && beat < 0.4 {
                1.0
            } else {
                0.0
            };
            push(PropKind::Charge, at(charge), blink);
        }
    }
}

/// A crate still in one piece.
#[derive(Clone, Copy, Debug)]
pub struct Crate {
    pub collider: ColliderHandle,
    pub turn: Quat,
    pub half: Vec3,
    /// Damage it still stands.
    pub life: f32,
}

/// Two cuts, one heavy blow or a handful of bullets.
const CRATE_LIFE: f32 = 1.0;

fn spawn_crate(
    world: &mut hecs::World,
    physics: &mut Physics,
    position: Vec3,
    turn: Quat,
    half: Vec3,
    surface: SurfaceKind,
) {
    let pose = Pose::from_parts(position, turn);
    let info = ColliderInfo {
        kind: ColliderKind::Entity,
        surface,
        runnable: false,
    };
    let shape = ColliderBuilder::cuboid(half.x, half.y, half.z).position(pose);
    let collider = physics.add(shape, group::MOVING, info);
    let yaw = slm_core::math::yaw_of(turn * Vec3::NEG_Z);
    world.spawn((
        Place { position, yaw },
        Prop {
            kind: PropKind::Crate,
            state: 1.0,
        },
        Crate {
            collider,
            turn,
            half,
            life: CRATE_LIFE,
        },
    ));
}

impl Slab {
    fn step(&mut self, physics: &mut Physics, events: &mut Vec<GameEvent>, dt: f32) {
        match &mut self.state {
            SlabState::Firm => {}
            SlabState::Shaking(t) => {
                *t += dt;
                if *t >= self.fuse {
                    self.state = SlabState::Falling {
                        speed: 0.0,
                        time: 0.0,
                    };
                    let size = self.half.length();
                    events.push(GameEvent::Collapse {
                        pos: self.home,
                        size,
                    });
                    events.push(GameEvent::Quake {
                        strength: 0.3,
                        seconds: 0.35,
                    });
                }
            }
            SlabState::Falling { speed, time } => {
                *speed += SLAB_GRAVITY * dt;
                *time += dt;
                self.drop += *speed * dt;
                if self.home.y - self.drop < ABYSS {
                    self.state = SlabState::Gone;
                }
            }
            SlabState::Gone => {}
        }
        let solid = self.state != SlabState::Gone;
        physics.set_enabled(self.collider, solid);
        // The collider only sinks; the tumble is visual so feet are never thrown sideways.
        let at = self.home - Vec3::Y * self.drop;
        if solid && physics.world.colliders[self.collider].translation() != at {
            physics.place(self.collider, Pose::from_translation(at));
        }
    }

    fn transform(&self) -> Mat4 {
        let phase = self.index as f32 * 1.7;
        let (offset, tilt) = match self.state {
            SlabState::Shaking(t) => {
                let grow = 0.4 + 0.6 * (t / self.fuse).min(1.0);
                let shake = Vec3::new(
                    (t * 71.0 + phase).sin(),
                    0.7 * (t * 93.0).sin(),
                    (t * 83.0).cos(),
                );
                (
                    shake * 0.018 * grow,
                    Vec3::new((t * 57.0).sin(), 0.0, (t * 64.0 + phase).sin()) * 0.004 * grow,
                )
            }
            SlabState::Falling { time, .. } => {
                let roll = if self.index.is_multiple_of(2) {
                    0.32
                } else {
                    -0.27
                };
                (Vec3::ZERO, Vec3::new(0.21, 0.05, roll) * time * time)
            }
            _ => (Vec3::ZERO, Vec3::ZERO),
        };
        let rotation = Quat::from_scaled_axis(tilt);
        Mat4::from_rotation_translation(rotation, self.home - Vec3::Y * self.drop + offset)
    }

    /// 0 firm, up to 1 when it lets go, 2 once it has left the world.
    fn view_state(&self) -> f32 {
        match self.state {
            SlabState::Firm => 0.0,
            SlabState::Shaking(t) => (t / self.fuse).min(1.0),
            SlabState::Falling { .. } => 1.0,
            SlabState::Gone => 2.0,
        }
    }
}

/// Fuse of a slab: longer where a checkpoint puts her back.
fn slab_fuse(layout: &Layout, position: Vec3, half: Vec3) -> f32 {
    let hosts_spawn = layout.checkpoints.iter().any(|c| {
        let d = (c.spawn - position).abs();
        d.x <= half.x && d.z <= half.z && d.y < half.y + metrics::STEP_HEIGHT
    });
    let (near, far) = (position.z + half.z, position.z - half.z);
    let run_up = layout.solids.iter().any(|s| {
        // The wall begins beside this slab and goes on past its edge.
        matches!(s.shape, Shape::Box(h) if s.look == Look::GlyphWall
            && (far..near).contains(&(s.position.z + h.z)))
    });
    if hosts_spawn {
        PATIENT_FUSE
    } else if run_up {
        RUN_UP_FUSE
    } else {
        SLAB_FUSE
    }
}
