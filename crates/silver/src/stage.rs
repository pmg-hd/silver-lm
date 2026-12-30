//! Glue between the simulation picture and the renderer: owns the characters' animation state and
//! builds a [`SceneFrame`] from every [`GameView`].

use std::collections::{HashMap, VecDeque};

use anyhow::Result;
use glam::{Mat4, Quat, Vec3};
use slm_anim::{AnimEnv, Animator, CharacterAsset, ClipLibrary, Sockets};
use slm_core::events::{Footfall, Impact, Rub, Slider, SurfaceKind, Thing};
use slm_core::material::Texture;
use slm_core::mesh::ModelData;
use slm_core::scene::{
    Displacer, ModelId, PointLight, Ribbon, RibbonKind, RigidInstance, SceneFrame, SkinnedInstance, StaticScene,
};
use slm_core::settings::PhysicsRate;
use slm_core::duet::{DuetRole, duet};
use slm_core::view::{ActorId, ActorKind, ActorView, BeamView, Fx, GameView, Motion, Piece, PropKind, PropView};
use slm_game::Game;
use slm_render::Renderer;

use crate::fx::{self, EffectQueue, Rumble};

/// Humanoids and their files. Echoes reuse Silver.
const CHARACTERS: [(ActorKind, &str); 5] = [
    (ActorKind::Silver, "models/silver.glb"),
    (ActorKind::Guardian, "models/guardian.glb"),
    (ActorKind::Warden, "models/warden.glb"),
    (ActorKind::Trooper, "models/trooper.glb"),
    (ActorKind::Soren, "models/soren.glb"),
];

const BRIDGE_SLABS: u8 = 8;
const TRAIL_SECONDS: f32 = 0.2;
/// Blade span used by the trail, metres from the grip along the blade.
const BLADE: (f32, f32) = (0.28, 1.18);
/// Fastest a blade is taken to scrape along a wall, in metres per second.
const MAX_GRAZE: f32 = 18.0;
/// Keys of blades among everything that rubs.
const GRAZE_KEY: u64 = 1 << 40;

/// CPU-side content, produced on a loading thread.
pub struct Content {
    pub scene: StaticScene,
    characters: Vec<(ActorKind, CharacterAsset)>,
    clips: ClipLibrary,
    weapons: HashMap<String, ModelData>,
    /// Parts and where each one sits on the body.
    drone: Vec<(ModelData, Vec3)>,
    props: Vec<(PropKind, ModelData)>,
}

impl Content {
    pub fn load() -> Result<Self> {
        let started = std::time::Instant::now();
        let ((scene, props), rest) = rayon::join(
            || rayon::join(slm_world::build_static, build_props),
            || -> Result<_> {
                let clips = ClipLibrary::load()?;
                let mut characters = CHARACTERS
                    .iter()
                    .map(|(kind, path)| Ok((*kind, CharacterAsset::load(path)?)))
                    .collect::<Result<Vec<_>>>()?;
                characters.push((ActorKind::Resident, keeper()?));
                let mut weapons = HashMap::new();
                weapons.insert("holster".to_owned(), slm_world::pistol_holster());
                for file in ["models/weapons.glb", "models/enemy_weapons.glb"] {
                    for model in slm_anim::load_rigid(file)? {
                        weapons.insert(model.name.clone(), model);
                    }
                }
                Ok((clips, characters, weapons, slm_anim::load_rigid_placed("models/drone.glb")?))
            },
        );
        let (clips, characters, weapons, drone) = rest?;
        log::info!("content ready in {:.1} s", started.elapsed().as_secs_f32());
        Ok(Self { scene, characters, clips, weapons, drone, props })
    }
}

fn build_props() -> Vec<(PropKind, ModelData)> {
    use rayon::prelude::*;
    let mut kinds = vec![
        PropKind::PodWing(0),
        PropKind::PodWing(1),
        PropKind::AltarSword,
        PropKind::TempleGate,
        PropKind::GateRing,
        PropKind::GrappleAnchor,
        PropKind::Barrier,
        PropKind::Core,
        PropKind::Vial,
        PropKind::Relic,
        PropKind::Charge,
        PropKind::Drill,
        PropKind::Crate,
        PropKind::WardenShield,
    ];
    kinds.extend(Piece::all().map(PropKind::Piece));
    kinds.extend((0..BRIDGE_SLABS).map(PropKind::BridgeSlab));
    kinds.into_par_iter().map(|k| (k, slm_world::build_prop(k))).collect()
}

struct DronePart {
    model: ModelId,
    place: Vec3,
    /// Radians per second around its own vertical axis.
    spin: f32,
}

struct Puppet {
    animator: Animator,
    trail: VecDeque<(Vec3, Vec3, f32)>,
    /// Where the blade cuts into a wall, how that place moves along it and what it is made of.
    graze: Option<(Vec3, Vec3, SurfaceKind)>,
    /// Tip of the swinging blade in the last picture, and when that was.
    tip: Option<(Vec3, f64)>,
    last_seen: u64,
}

pub struct Stage {
    characters: HashMap<ActorKind, (CharacterAsset, ModelId)>,
    clips: ClipLibrary,
    weapons: HashMap<String, ModelId>,
    drone: Vec<DronePart>,
    props: HashMap<PropKind, ModelId>,
    puppets: HashMap<ActorId, Puppet>,
    effects: EffectQueue,
    frame: SceneFrame,
    footfalls: Vec<Footfall>,
    crashes: Vec<Impact>,
    rubs: Vec<Rub>,
    counter: u64,
    breath: f32,
}

impl Stage {
    /// Uploads everything to the GPU.
    pub fn new(content: Content, renderer: &mut Renderer) -> Result<Self> {
        renderer.load_static(&content.scene)?;
        let characters = content
            .characters
            .into_iter()
            .map(|(kind, asset)| {
                let id = renderer.add_skinned_model(&asset.model);
                (kind, (asset, id))
            })
            .collect();
        Ok(Self {
            characters,
            clips: content.clips,
            weapons: content.weapons.iter().map(|(n, m)| (n.clone(), renderer.add_model(m))).collect(),
            drone: content
                .drone
                .iter()
                .map(|(model, place)| DronePart {
                    model: renderer.add_model(model),
                    place: *place,
                    // Counter-rotating, as on a real twin rotor.
                    spin: match model.name.as_str() {
                        "rotor_l" => 38.0,
                        "rotor_r" => -38.0,
                        _ => 0.0,
                    },
                })
                .collect(),
            props: content.props.iter().map(|(k, m)| (*k, renderer.add_model(m))).collect(),
            puppets: HashMap::new(),
            effects: EffectQueue::default(),
            frame: SceneFrame::default(),
            footfalls: Vec::new(),
            crashes: Vec::new(),
            rubs: Vec::new(),
            counter: 0,
            breath: 0.0,
        })
    }

    /// Forgets animation state, e.g. when a new game starts.
    pub fn reset(&mut self) {
        self.puppets.clear();
    }

    pub fn frame(&self) -> &SceneFrame {
        &self.frame
    }

    /// Feet that came down in the picture built last, to be heard along with it.
    pub fn footfalls(&self) -> &[Footfall] {
        &self.footfalls
    }

    /// Bodies that hit the floor in the last picture.
    pub fn crashes(&self) -> &[Impact] {
        &self.crashes
    }

    /// Everything that slides or rolls in the last picture.
    pub fn rubs(&self) -> &[Rub] {
        &self.rubs
    }

    /// Builds the renderer input for the current view. Returns the rumble requested by events.
    pub fn update(&mut self, game: &Game, time: f32, dt: f32, physics: PhysicsRate) -> Vec<Rumble> {
        let view = game.view();
        self.counter += 1;
        self.effects.begin_frame(dt);
        let rumbles = view.events.iter().filter_map(|e| self.effects.event(e)).collect();

        self.frame = SceneFrame {
            time,
            dt,
            camera: view.camera,
            atmosphere: view.atmosphere,
            ..SceneFrame::default()
        };
        let sim_dt = dt * view.atmosphere.time_scale;
        self.footfalls.clear();
        self.crashes.clear();
        self.rubs.clone_from(&view.rubs);
        let mut bracer = Vec3::ZERO;
        // Whoever is held has to be posed before the hands that hold him.
        let held = |a: &&ActorView| a.body.duet.is_some_and(|d| d.role == DuetRole::Partner);
        let others = view.actors.iter().filter(|a| !held(a));
        for actor in view.actors.iter().filter(held).chain(others) {
            if actor.kind == ActorKind::Drone {
                self.push_drone(actor, time);
            } else if let Some(sockets) = self.push_humanoid(game, view, actor, time, sim_dt, physics)
                && actor.kind == ActorKind::Silver
            {
                bracer = sockets.hand_right.w_axis.truncate();
                self.push_diving_breath(actor, &sockets, sim_dt);
            }
        }
        let counter = self.counter;
        self.puppets.retain(|_, p| p.last_seen == counter);
        self.effects.rub(&self.rubs, sim_dt);

        for prop in &view.props {
            self.push_prop(prop, time);
        }
        if let Some(at) = game.sim().pistol_cache()
            && let Some(&model) = self.weapons.get("pistol")
        {
            for side in [-1.0, 1.0] {
                let center = at + Vec3::new(side * 0.23, 0., 0.);
                let transform = Mat4::from_translation(center) * Mat4::from_rotation_y(-side * 0.95);
                self.frame.rigid.push(RigidInstance { model, transform, fx: Fx { glow: 3., ..Default::default() } });
            }
        }
        for beam in &view.beams {
            self.push_beam(beam, bracer, time);
        }
        for shot in &view.projectiles {
            let color = if shot.hostile { Vec3::new(5.0, 0.7, 0.3) } else { Vec3::new(0.6, 2.4, 5.0) };
            let tail = shot.position - shot.direction * 1.1;
            self.frame.ribbons.push(Ribbon {
                kind: RibbonKind::Tracer,
                points: vec![(tail, tail, 1.0), (shot.position, shot.position, 0.0)],
                color,
            });
            self.frame.lights.push(PointLight { position: shot.position, radius: 2.5, color: color * 0.3 });
        }
        self.frame.lights.extend(self.effects.lights());
        self.frame.bursts.append(&mut self.effects.bursts);
        rumbles
    }

    /// Draws a prop with the motion and light of its state.
    fn push_prop(&mut self, prop: &PropView, time: f32) {
        let state = prop.state;
        if prop.kind == PropKind::Barrier && state <= 0.0 {
            return;
        }
        let transform = prop.transform * slm_world::prop_pose(prop.kind, state, time);
        let glow = match prop.kind {
            PropKind::GrappleAnchor => 1.0 + 1.5 * state,
            PropKind::Charge => 0.25 + 2.0 * state,
            PropKind::Core => 1.0 + state,
            _ => 1.0,
        };
        if let Some(&model) = self.props.get(&prop.kind) {
            let fx = Fx { glow: prop.fx.glow * glow, ..prop.fx };
            self.frame.rigid.push(RigidInstance { model, transform, fx });
        }
        if prop.kind == PropKind::AltarSword
            && state > 0.5
            && let Some(&model) = self.weapons.get("sword")
        {
            let transform = prop.transform * slm_world::altar_sword_socket();
            self.frame.rigid.push(RigidInstance { model, transform, fx: prop.fx });
        }
    }

    /// Where the joints are that `actor` holds on the other body of a duet.
    fn held_joints(&self, view: &GameView, actor: &ActorView) -> Vec<(&'static str, Mat4)> {
        let Some(half) = actor.body.duet else {
            return Vec::new();
        };
        let Some(other) = view.actors.iter().find(|a| a.id == half.partner) else {
            return Vec::new();
        };
        let (Some(puppet), Some((asset, _))) = (self.puppets.get(&other.id), self.characters.get(&other.kind)) else {
            return Vec::new();
        };
        duet(half.id)
            .contacts(half.role, half.clock)
            .filter_map(|c| Some((c.on.1.as_str(), puppet.animator.joint_transform(asset, &c.on.1)?)))
            .collect()
    }

    fn push_humanoid(
        &mut self,
        game: &Game,
        view: &GameView,
        actor: &ActorView,
        time: f32,
        dt: f32,
        physics: PhysicsRate,
    ) -> Option<Sockets> {
        let asset_kind = if actor.kind == ActorKind::Echo { ActorKind::Silver } else { actor.kind };
        let (asset, model) = self.characters.get(&asset_kind)?;
        let joints = self.held_joints(view, actor);
        let partner = |name: &str| joints.iter().find(|(n, _)| *n == name).map(|(_, m)| *m);
        let puppet = self.puppets.entry(actor.id).or_insert_with(|| Puppet {
            animator: Animator::new(asset, &self.clips),
            trail: VecDeque::new(),
            graze: None,
            tip: None,
            last_seen: 0,
        });
        puppet.last_seen = self.counter;
        let env = AnimEnv {
            wind: view.atmosphere.wind,
            time,
            underwater: actor.body.motion == Motion::Dive,
            physics,
            ground: &|p| game.ground_probe(p),
            partner: (!joints.is_empty()).then_some(&partner),
        };
        puppet.animator.update(asset, &self.clips, actor, &env, dt);
        let sockets = *puppet.animator.sockets();
        if actor.kind != ActorKind::Echo {
            for step in puppet.animator.footfalls().into_iter().flatten() {
                let footfall = Footfall {
                    kind: actor.kind,
                    pos: step.position,
                    surface: match actor.body.motion {
                        Motion::WallRun { .. } => SurfaceKind::Stone,
                        _ => game.surface_at(step.position).unwrap_or_default(),
                    },
                    force: if step.settling { 0.12 } else { effort(actor) },
                    // Slow motion stretches the step, and the sound waits in real time.
                    roll: step.roll / view.atmosphere.time_scale.max(0.1),
                };
                self.effects.footfall(&footfall);
                self.footfalls.push(footfall);
            }
        }
        if let Some(thing) = Thing::body(actor.kind) {
            for thud in puppet.animator.thuds().into_iter().flatten() {
                let crash = Impact {
                    pos: thud.position,
                    thing,
                    surface: game.surface_at(thud.position).unwrap_or_default(),
                    speed: thud.speed,
                };
                self.effects.crash(&crash);
                self.crashes.push(crash);
            }
        }

        let height = match actor.kind {
            ActorKind::Warden => 3.6,
            ActorKind::Guardian => 2.4,
            _ => 1.8,
        };
        self.frame.skinned.push(SkinnedInstance {
            model: *model,
            key: u64::from(actor.id),
            palette: puppet.animator.palette().to_vec(),
            center: actor.position + Vec3::Y * height * 0.5,
            radius: height * 0.85,
            face_forward: sockets.head.transform_vector3(Vec3::NEG_Z).normalize_or(Vec3::NEG_Z),
            fx: actor.fx,
        });
        if actor.kind != ActorKind::Echo && actor.position.y > -20.0 {
            self.frame.displacers.push(Displacer {
                position: actor.position,
                radius: height * 0.3,
                velocity: actor.body.velocity,
            });
        }

        let weapons = &self.weapons;
        let rigid = &mut self.frame.rigid;
        let mut attach = |name: &str, transform: Mat4, fx: Fx| {
            if let Some(&model) = weapons.get(name) {
                rigid.push(RigidInstance { model, transform, fx });
            }
        };
        let load = &actor.loadout;
        match actor.kind {
            ActorKind::Silver | ActorKind::Echo => {
                if load.has_sword {
                    let back = sockets.sword_on_back(load.pistols_out);
                    let glow = actor.fx.glow * (1.0 + 2.5 * load.blade_charge);
                    if let Some(grip) = Sockets::transfer(actor, load.sword_out) {
                        attach("sword", mix_rigid(back, sockets.hand_right, grip), Fx { glow, ..actor.fx });
                    } else {
                        // An attack or a ledge can interrupt the reach. Keep the quick aether
                        // exchange so an authored move always has its hands when it needs them.
                        if load.sword_out < 0.99 && actor.kind == ActorKind::Silver && actor.body.motion != Motion::TakeSword {
                            attach("sword", back, Fx { dissolve: actor.fx.dissolve.max(load.sword_out), ..actor.fx });
                        }
                        if load.sword_out > 0.01 {
                            let dissolve = actor.fx.dissolve.max(1.0 - load.sword_out);
                            attach("sword", sockets.hand_right, Fx { dissolve, glow, ..actor.fx });
                        }
                    }
                }
                if load.has_pistols {
                    let grip = Sockets::transfer(actor, load.pistols_out).unwrap_or(load.pistols_out);
                    for (hand, holster) in
                        [(sockets.hand_right, sockets.holster_right), (sockets.hand_left, sockets.holster_left)]
                    {
                        attach("holster", holster, actor.fx);
                        attach("pistol", mix_rigid(holster, hand, grip), actor.fx);
                    }
                }
            }
            ActorKind::Trooper if load.disarmed => {}
            ActorKind::Trooper => attach("rifle", sockets.hand_right, actor.fx),
            ActorKind::Soren => attach("rifle_lance", sockets.hand_right, actor.fx),
            ActorKind::Guardian => {
                attach("guardian_blade", sockets.hand_right, actor.fx);
                if load.shield {
                    attach("warden_shield", sockets.forearm_left * Mat4::from_scale(Vec3::splat(0.72)), actor.fx);
                }
            }
            ActorKind::Warden => {
                attach("warden_mace", sockets.hand_right, actor.fx);
                if load.shield {
                    attach("warden_shield", sockets.forearm_left, actor.fx);
                }
            }
            ActorKind::Drone | ActorKind::Resident => {}
        }

        Self::advance_trail(puppet, &sockets, load.blade_trail, dt);
        if matches!(actor.kind, ActorKind::Silver | ActorKind::Guardian) {
            let chest = actor.position + Vec3::Y * height * 0.65;
            if let Some((crash, normal)) = Self::graze(game, puppet, chest, load.blade_trail, view.time) {
                self.effects.impact(crash.pos, normal, crash.surface, 0.8);
                self.crashes.push(crash);
            }
            if let Some((pos, velocity, surface)) = puppet.graze {
                self.rubs.push(Rub {
                    key: GRAZE_KEY | u64::from(actor.id),
                    what: Slider::Blade,
                    surface,
                    pos,
                    velocity,
                    slip: 1.0,
                });
            }
        }
        if puppet.trail.len() > 2 {
            let hostile = matches!(actor.kind, ActorKind::Guardian | ActorKind::Warden);
            let color = if hostile { Vec3::new(1.6, 1.5, 1.2) } else { Vec3::new(0.7, 2.2, 4.2) };
            let mut points = smooth_trail(&puppet.trail);
            if actor.kind == ActorKind::Silver {
                // Drawn with a brush: it thins out towards the edge, and she is seen through her own dance.
                for (hilt, tip, age) in &mut points {
                    *hilt = hilt.lerp(*tip, 0.35 + 0.6 * *age);
                }
            }
            self.frame.ribbons.push(Ribbon {
                kind: RibbonKind::SwordTrail,
                points,
                color: color * (1.0 + load.blade_charge),
            });
        }
        Some(sockets)
    }

    fn advance_trail(puppet: &mut Puppet, sockets: &Sockets, strength: f32, dt: f32) {
        for p in &mut puppet.trail {
            p.2 += dt / TRAIL_SECONDS;
        }
        while puppet.trail.front().is_some_and(|p| p.2 >= 1.0) {
            puppet.trail.pop_front();
        }
        if strength > 0.05 {
            let at = |d: f32| sockets.hand_right.transform_point3(Vec3::NEG_Z * d);
            puppet.trail.push_back((at(BLADE.0), at(BLADE.1), 0.0));
        }
    }

    /// Follows a swinging blade through whatever wall it meets; `now` is the time of the world.
    /// Returns the blow of the first contact and the direction the wall faces.
    fn graze(game: &Game, puppet: &mut Puppet, chest: Vec3, strength: f32, now: f64) -> Option<(Impact, Vec3)> {
        let edge = puppet.trail.back().filter(|_| strength > 0.05).map(|p| (p.0, p.1));
        let Some((hilt, tip)) = edge else {
            (puppet.graze, puppet.tip) = (None, None);
            return None;
        };
        // The time of the world, because it nearly stops for a moment when a blow lands.
        let before = puppet.tip.replace((tip, now)).filter(|(_, then)| now > then + 1e-5);
        let wall = game.wall_between(chest, hilt).or_else(|| game.wall_between(hilt, tip));
        let Some((pos, normal, surface)) = wall else {
            puppet.graze = None;
            return None;
        };
        let since = before.map_or(f32::INFINITY, |(_, then)| (now - then) as f32);
        if let Some((last, velocity, _)) = puppet.graze {
            let velocity = if since.is_finite() {
                ((pos - last) / since).clamp_length_max(MAX_GRAZE)
            } else {
                velocity
            };
            puppet.graze = Some((pos, velocity, surface));
            return None;
        }
        let velocity = before.map_or(Vec3::ZERO, |(old, _)| ((tip - old) / since).clamp_length_max(MAX_GRAZE));
        puppet.graze = Some((pos, velocity, surface));
        let speed = velocity.length();
        // A blade that is hardly moving only touches.
        (speed > 2.0).then_some((Impact { pos, thing: Thing::Blade, surface, speed }, normal))
    }

    fn push_diving_breath(&mut self, silver: &ActorView, sockets: &Sockets, dt: f32) {
        if silver.body.motion != Motion::Dive {
            self.breath = 0.0;
            return;
        }
        self.breath += dt;
        if self.breath > 1.1 {
            self.breath = 0.0;
            let mouth = sockets.head.transform_point3(Vec3::new(0.0, 0.0, -0.14));
            self.effects.bursts.push(fx::breath(mouth));
        }
    }

    fn push_drone(&mut self, actor: &ActorView, time: f32) {
        let base = Mat4::from_rotation_translation(actor.rotation, actor.position);
        for part in &self.drone {
            let local = Mat4::from_translation(part.place) * Mat4::from_rotation_y(time * part.spin);
            self.frame.rigid.push(RigidInstance { model: part.model, transform: base * local, fx: actor.fx });
        }
        self.frame.lights.push(PointLight {
            position: actor.position + actor.rotation * Vec3::NEG_Z * 0.4,
            radius: 3.5,
            color: Vec3::new(2.2, 0.35, 0.2) * (1.0 - actor.fx.dissolve),
        });
    }

    fn push_beam(&mut self, beam: &BeamView, bracer: Vec3, time: f32) {
        const SEGMENTS: usize = 28;
        let from = beam.from.unwrap_or(bracer);
        let to = from.lerp(beam.to, beam.extension.clamp(0.0, 1.0));
        let axis = to - from;
        let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(axis).normalize_or(Vec3::Y);
        let points = (0..=SEGMENTS)
            .map(|i| {
                let t = i as f32 / SEGMENTS as f32;
                let belly = (t * std::f32::consts::PI).sin();
                let wave = (t * 21.0 - time * 26.0).sin() * belly;
                let p = from + axis * t
                    + (side * wave + up * wave * 0.6) * (0.03 + 0.16 * beam.slack)
                    + Vec3::NEG_Y * belly * beam.slack * axis.length() * 0.08;
                (p, p, t)
            })
            .collect();
        self.frame.ribbons.push(Ribbon {
            kind: RibbonKind::EnergyBeam,
            points,
            color: Vec3::new(0.5, 2.0, 4.6),
        });
        for t in [0.0, 1.0] {
            self.frame.lights.push(PointLight {
                position: from.lerp(to, t),
                radius: 4.0,
                color: Vec3::new(0.25, 0.9, 1.9),
            });
        }
    }
}

/// How hard the steps of an actor are.
fn effort(actor: &ActorView) -> f32 {
    let pace = (0.2 + 0.095 * actor.body.velocity.with_y(0.0).length()).min(1.0);
    match actor.body.motion {
        Motion::Crouch => pace * 0.35,
        Motion::Ground | Motion::Search | Motion::EnemyAim | Motion::WallRun { .. } => pace,
        // Blows and parries are planted firmly, however little ground they cover.
        _ => pace.max(0.45),
    }
}

/// Interpolates two rigid frames.
fn mix_rigid(a: Mat4, b: Mat4, t: f32) -> Mat4 {
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    let (sa, ra, ta) = a.to_scale_rotation_translation();
    let (sb, rb, tb) = b.to_scale_rotation_translation();
    Mat4::from_scale_rotation_translation(sa.lerp(sb, t), Quat::slerp(ra, rb, t), ta.lerp(tb, t))
}

/// Catmull-Rom subdivision so fast swings draw an arc instead of a polygon at low frame rates.
fn smooth_trail(points: &VecDeque<(Vec3, Vec3, f32)>) -> Vec<(Vec3, Vec3, f32)> {
    const STEPS: usize = 5;
    let at = |i: isize| points[i.clamp(0, points.len() as isize - 1) as usize];
    let spline = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32| {
        0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * (b - c) + d - a) * t * t * t)
    };
    let mut out = Vec::with_capacity(points.len() * STEPS);
    for i in 0..points.len() as isize - 1 {
        let [p0, p1, p2, p3] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
        for s in 0..STEPS {
            let t = s as f32 / STEPS as f32;
            out.push((
                spline(p0.0, p1.0, p2.0, p3.0, t),
                spline(p0.1, p1.1, p2.1, p3.1, t),
                p1.2 + (p2.2 - p1.2) * t,
            ));
        }
    }
    out.extend(points.back().copied());
    out
}

/// Projection used for world anchored UI; matches the renderer's camera without jitter.
pub fn view_projection(camera: &slm_core::view::CameraView, aspect: f32) -> Mat4 {
    let view = Mat4::from_rotation_translation(camera.rotation, camera.position).inverse();
    glam::camera::rh::proj::directx::perspective(camera.fov_y, aspect, 0.05, 4000.0) * view
}

/// Window icon cropped from the crystal of the logo.
pub fn icon() -> Result<Texture> {
    let image = image::open(slm_core::assets::path("ui/icon.png"))?.to_rgba8();
    Ok(Texture { width: image.width(), height: image.height(), rgba: image.into_raw(), srgb: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_passes_through_samples_and_keeps_order() {
        let points: VecDeque<_> =
            (0..5).map(|i| (Vec3::X * i as f32, Vec3::X * i as f32 + Vec3::Y, 1.0 - i as f32 * 0.2)).collect();
        let smooth = smooth_trail(&points);
        assert_eq!(smooth.last().unwrap().0, Vec3::X * 4.0);
        assert!(smooth.windows(2).all(|w| w[1].2 <= w[0].2 + 1e-5));
    }

    #[test]
    fn rigid_mix_hits_both_ends() {
        let a = Mat4::from_translation(Vec3::X);
        let b = Mat4::from_rotation_y(1.0);
        assert_eq!(mix_rigid(a, b, 0.0), a);
        assert_eq!(mix_rigid(a, b, 1.0), b);
    }
}

fn keeper() -> Result<CharacterAsset> {
    use slm_core::people::{Look, Worn, Paint};
    let piece = |name, color| Worn::new(name, Paint::hex(color), Paint::hex(0xede2be), Paint::hex(0xeeba69));
    let mut resident = slm_anim::people::Wardrobe::load()?.dress(&Look {
        hair: "braid".into(),
        brows: "soft".into(),
        worn: vec![
            piece("top:work", 0x308782),
            piece("bottom:work", 0x26364c),
            piece("shoes:ankle", 0x653928),
            piece("extra:tool_belt", 0x783b21),
            piece("extra:earrings", 0xefba64),
        ],
        ..Look::default()
    })?;
    // The resident kit's moving lip and eyelid contours cross the ink hull at portrait range.
    for part in &mut resident.model.parts {
        if part.material.shading == slm_core::material::Shading::Face {
            part.material.outline = 0.;
        }
    }
    Ok(resident)
}
