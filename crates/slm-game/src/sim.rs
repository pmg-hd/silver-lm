//! The simulation: owns every system and runs them in a fixed order at 120 Hz.

use glam::Vec3;
use slm_core::events::{GameEvent, PropSound};
use slm_core::math::{approach, damp, damp_angle, damp_vec3, flat, smoothstep, yaw_of};
use slm_core::settings::{ControlSettings, GameplaySettings};
use slm_core::view::Atmosphere;
use slm_level::{CheckpointId, DynamicId, kill_height, terrain};

use crate::camera::{Camera, CameraAsk};
use crate::combat::tuning::DOWN_TIME;
use crate::combat::{self, Combat};
use crate::debris::Debris;
use crate::director::Director;
use crate::enemies::{Encounter, Enemies, Soren, Status};
use crate::grapple::{Candidate, HookKind, Target};
use crate::input::Controls;
use crate::level::{LevelState, Pickup, Place};
use crate::physics::{ColliderKind, Physics};
use crate::player::{Arms, Ctx, Player, State, depth_at};
use crate::rescue::{Rescue, Spot};
use crate::scenario::{Drill, Scenario, arena_spot};
use crate::story::Story;
use crate::{DebugFlags, STEP};

/// She has at least these at the start of every attempt in the arena.
const ARENA_VIALS: u8 = 2;

/// The pod is open before Silver sits up.
const POD_TIME: f32 = 0.85;

pub struct Sim {
    pub physics: Physics,
    pub level: LevelState,
    pub player: Player,
    pub camera: Camera,
    pub controls: Controls,
    /// Pickups and crates.
    pub world: hecs::World,
    pub enemies: Enemies,
    pub debris: Debris,
    pub combat: Combat,
    /// On stage while the story wants him there.
    pub soren: Option<Soren>,
    pub rescue: Rescue,
    pub director: Director,
    pub story: Story,
    pub journey: crate::journey::Journey,
    pub sanctuary: crate::canopy::Sanctuary,
    pub magic: crate::magic::Magic,
    pub events: Vec<GameEvent>,
    pub atmosphere: Atmosphere,
    /// Requests of lock-on and aiming for the camera.
    pub camera_ask: CameraAsk,
    pub gameplay: GameplaySettings,
    pub debug: DebugFlags,
    pub time: f64,
    /// Seconds since the final balcony was reached.
    pub finale: Option<f32>,
    pub scenario: Scenario,
    /// 0..1, the camera is under water.
    pub underwater: f32,
    begun: bool,
    /// She lost all her health and has not been put back yet.
    defeated: bool,
    rustle: f32,
}

impl Sim {
    pub fn new(gameplay: GameplaySettings, controls: ControlSettings) -> Self {
        let layout = slm_level::layout();
        let mut physics = Physics::new();
        let level = LevelState::new(&mut physics);
        let mut world = hecs::World::new();
        level.populate(&mut world, &mut physics);
        let enemies = Enemies::new(&mut physics);
        let debris = Debris::new(&mut physics);
        let mut camera = Camera::title(layout.player_yaw, layout.player_start);
        camera.set_shake_scale(gameplay.camera_shake);
        let mut rescue = Rescue::default();
        rescue.reset(Spot {
            feet: layout.player_start,
            yaw: layout.player_yaw,
        });
        Self {
            physics,
            level,
            player: Player::asleep(layout.pod, layout.player_yaw),
            camera,
            controls: Controls::new(controls),
            world,
            enemies,
            debris,
            combat: Combat::default(),
            soren: None,
            rescue,
            director: Director::new(),
            story: Story::default(),
            journey: Default::default(),
            sanctuary: Default::default(),
            magic: Default::default(),
            events: Vec::new(),
            atmosphere: Atmosphere::default(),
            camera_ask: CameraAsk::default(),
            gameplay,
            debug: DebugFlags::default(),
            time: 0.0,
            finale: None,
            scenario: Scenario::Prologue,
            underwater: 0.0,
            begun: false,
            defeated: false,
            rustle: 0.0,
        }
    }

    pub fn has_begun(&self) -> bool {
        self.begun
    }

    /// A tremor cracks the pod: Silver wakes and the title camera starts its flight.
    pub fn begin(&mut self) {
        if self.begun {
            return;
        }
        self.begun = true;
        let pos = slm_level::layout().pod;
        self.events.push(GameEvent::Quake {
            strength: 0.3,
            seconds: 0.9,
        });
        self.events.push(GameEvent::Prop {
            pos,
            sound: PropSound::PodOpen,
        });
        self.player.wake();
        self.camera.begin();
        self.controls.flush();
        self.controls.pause();
    }

    pub fn step(&mut self) {
        let dt = STEP;
        self.time += dt as f64;
        let view = self.camera.direction();
        // During a perfect dodge the world is slow and Silver is not.
        let haste = self.combat.tempo.haste();
        if let Some(t) = self.story.departure {
            self.descend(t, dt);
        } else if self.finale.is_some() {
            self.walk_to_horizon(dt);
        } else {
            self.controls.step(view.yaw, dt * haste);
            if self.player.pos.z <= slm_level::aurelia::BRIDGE && self.level.checkpoint.on_road() {
                self.controls.peaceful();
                self.player.stow_weapons();
            }
            if self.sanctuary.active {
                self.sanctuary_input();
            } else if self.level.checkpoint.on_road() && !self.scenario.is_arena() {
                let mut journey = std::mem::take(&mut self.journey);
                journey.step(self);
                self.journey = journey;
            }
        }
        if !self.begun {
            self.controls.flush();
        }
        let first_event = self.events.len();
        self.prepare_magic();

        self.level.step(&mut self.physics, &mut self.events, dt);
        self.level.pod_open = approach(
            self.level.pod_open,
            if self.begun { 1.0 } else { 0.0 },
            dt / POD_TIME,
        );
        self.debris.step(
            &mut self.physics,
            self.player.pos,
            self.level.escape_time().is_some(),
            &mut self.events,
            dt,
        );

        let hooks = self.hooks();
        let foes = combat::aim::foes(&self.enemies, self.combat.lock);
        self.combat.begin();
        self.player.timing_assist = self.gameplay.timing_assist;
        self.player.select_style(&mut self.controls);
        self.controls.route_guard(self.player.style);
        if self.player.grounded()
            && (self.combat.fighting
                || foes
                    .iter()
                    .any(|f| f.alert && f.gap(self.player.pos) < 10.0))
        {
            self.controls.evade_in_combat();
        }
        if self.sanctuary.riding.is_some() {
            self.controls.consume_menu();
            self.cable_step(dt);
        } else {
            self.player.step(&mut Ctx {
                dt: dt * haste,
                controls: &mut self.controls,
                physics: &self.physics,
                level: &mut self.level,
                events: &mut self.events,
                hooks: &hooks,
                foes: &foes,
                acts: &mut self.combat.acts,
                view,
            });
        }
        let chosen = self
            .player
            .grapple
            .marker
            .and_then(|m| match m.hook.target {
                Target::Point(i) => Some((i, m.ready)),
                Target::Foe(_) => None,
            });
        self.level.highlight(chosen, dt);
        combat::step(self, first_event, dt);
        if let Some(soren) = &mut self.soren {
            soren.step(dt);
        }

        if self.debug.immortal {
            self.player.health = 1.0;
            self.player.oxygen = 1.0;
        }
        if self.sanctuary.active {
            self.sanctuary_step(dt);
        } else {
            self.step_world(dt);
        }
        self.step_failure(dt);
        if !self.scenario.is_arena() && !self.sanctuary.active {
            self.step_direction(first_event, dt);
        }
        self.step_air(dt);
        self.debris
            .react(&mut self.physics, &self.events[first_event..]);

        for event in &self.events[first_event..] {
            self.camera.on_event(event);
        }
        let cue = self
            .player
            .camera_cue(self.player.sprinting(&self.controls));
        self.camera.step(
            &cue,
            self.camera_ask,
            self.controls.device,
            &self.physics,
            dt,
        );
    }

    pub fn pistol_cache(&self) -> Option<Vec3> {
        (!self.player.arms.pistols && !self.scenario.is_arena())
            .then_some(slm_level::PISTOL_ALTAR + Vec3::Y * 0.15)
    }

    fn hooks(&self) -> Vec<Candidate> {
        let mut hooks: Vec<Candidate> = self.level.hooks().collect();
        // As with soft aim, a soldier behind the fight shouldn't steal a grapple.
        let fighting = self.enemies.iter().any(|e| e.alert && e.alive());
        hooks.extend(self.enemies.iter().filter_map(|e| {
            if fighting && e.unaware() && self.combat.lock != Some(e.id) {
                return None;
            }
            let (action, position) = e.hook()?;
            Some(Candidate {
                target: Target::Foe(e.id),
                kind: HookKind::Foe(action),
                position,
                // The strap of a shield is within reach even when she is hacking at it.
                near: if e.shield { 0.4 } else { Candidate::NEAR },
            })
        }));
        hooks
    }

    /// Tutorial and story look at what happened in this step and react to it.
    fn step_direction(&mut self, first_event: usize, dt: f32) {
        let mut director = std::mem::take(&mut self.director);
        director.step(self, first_event, dt);
        self.director = director;
        let mut story = std::mem::take(&mut self.story);
        story.step(self, first_event, dt);
        self.story = story;
    }

    /// What the place does with her: slabs, checkpoints, pickups, tall grass, the finale.
    fn step_world(&mut self, dt: f32) {
        let feet = self.player.pos;
        let under = self
            .player
            .ground
            .map(|g| self.physics.info(g.collider).kind);
        self.level.stand_on(match under {
            Some(ColliderKind::Dynamic(id)) => Some(id),
            _ => None,
        });
        let duelling = [Encounter::Guardian, Encounter::Shield]
            .into_iter()
            .any(|group| self.enemies.status(group) == Status::Fighting);
        // The arena is no part of the journey, and must not be saved as if it were.
        let journey = !self.scenario.is_arena();
        if journey && under.is_some() && !duelling && self.level.reach_checkpoint(feet) {
            if self.level.checkpoint.on_road() {
                self.level.end_escape();
            }
            self.events.push(GameEvent::Checkpoint);
        }

        let mut taken = Vec::new();
        for (entity, place, pickup) in self.world.query_mut::<(hecs::Entity, &Place, &Pickup)>() {
            let reach = if *pickup == Pickup::Relic { 1.5 } else { 1.1 };
            if place.position.distance(self.player.center()) < reach {
                taken.push((entity, *pickup, place.position));
            }
        }
        for (entity, pickup, pos) in taken {
            self.world
                .despawn(entity)
                .expect("the entity was just found");
            match pickup {
                Pickup::Vial => {
                    self.player.vials = self.player.vials.saturating_add(1);
                    self.journey.progress.talents.mana =
                        (self.journey.progress.talents.mana + 25).min(100);
                    self.events.push(GameEvent::PickupVial { pos });
                }
                Pickup::Relic => self.events.push(GameEvent::PickupRelic { pos }),
            }
        }

        // Tall grass hides a crouching body and complains when crossed.
        let grass = slm_level::layout()
            .tall_grass
            .iter()
            .map(|patch| patch.cover(feet.x, feet.z))
            .fold(0.0, f32::max);
        let on_ground = matches!(under, Some(ColliderKind::Terrain));
        let inside = if on_ground {
            smoothstep(0.02, 0.16, grass)
        } else {
            0.0
        };
        let crouched = matches!(self.player.state, State::Crouch | State::Slide(_));
        self.player.cover = if crouched { inside } else { 0.0 };
        self.atmosphere.grass_hidden =
            damp(self.atmosphere.grass_hidden, self.player.cover, 6.0, dt);
        let speed = self.player.speed();
        if inside > 0.3 && speed > 0.6 {
            self.rustle += speed * dt;
            if self.rustle > 0.95 {
                self.rustle = 0.0;
                let intensity = (speed / 8.0).clamp(0.08, 1.0) * inside;
                self.events.push(GameEvent::GrassRustle {
                    pos: feet,
                    intensity,
                });
            }
        }

        if let Some(t) = &mut self.finale {
            *t += dt;
        } else if under.is_some() && !self.story.finished() && slm_level::layout().finale.contains(feet) {
            // The shot can start partway through a rendered frame, even in a dodge or slide.
            // Keep only the momentum towards the mark and discard held and buffered actions.
            let toward = flat(Story::BALCONY_MARK - feet).normalize_or_zero();
            let pace = self
                .player
                .vel
                .dot(toward)
                .clamp(0.0, slm_level::metrics::RUN_SPEED);
            let ground = self.player.ground;
            self.player.place(feet, self.player.yaw);
            self.player.ground = ground;
            self.player.vel = toward * pace;
            let device = self.controls.device;
            self.controls = Controls::new(self.controls.settings);
            self.controls.device = device;
            self.finale = Some(0.0);
            self.events.push(GameEvent::PrologueComplete);
        }
    }

    /// The last steps use the normal ground motor while the camera pulls back.
    fn walk_to_horizon(&mut self, dt: f32) {
        let to_mark = flat(Story::BALCONY_MARK - self.player.pos);
        let left = to_mark.length();
        if left > 0.05 {
            let pace = 0.4 + 0.5 * smoothstep(1.0, 7.0, left);
            self.controls.wish = to_mark.normalize() * pace.min(left * 0.7);
        } else {
            self.controls.wish = Vec3::ZERO;
            let horizon = yaw_of(slm_level::layout().aurelia - self.player.pos);
            self.player.yaw = damp_angle(self.player.yaw, horizon, 7.0, dt);
        }
    }

    /// Direct the normal jump, grapple, swing and landing motors in world space.
    /// Trigger each beat by position rather than by render frame or camera heading.
    fn descend(&mut self, t: f32, dt: f32) {
        use slm_core::input::{Buttons, InputFrame};
        let p = &mut self.player;
        let mut input = InputFrame {
            device: self.controls.device,
            ..Default::default()
        };
        if t >= 3.4 && self.level.checkpoint != CheckpointId::Aqueduct {
            input.move_axis = glam::Vec2::Y;
            if p.pos.z <= -347.45 && p.pos.y > 11.0 {
                input.held = Buttons::JUMP;
                if p.grounded() {
                    input.pressed = Buttons::JUMP;
                }
            }
            if p.pos.y < 6.0
                && p.pos.z > slm_level::AQUEDUCT_RING.z
                && p.vel.y < 0.0
                && p.grapple.is_idle()
            {
                let ring = self
                    .level
                    .hooks()
                    .find(|h| h.position == slm_level::AQUEDUCT_RING)
                    .expect("the road has a swing ring");
                p.grapple.fire(p.bracer(), ring, &mut self.events);
            }
            if let State::Swing(swing) = p.state
                && swing.angle(p.pos) > 0.48
            {
                input.pressed = Buttons::JUMP;
            }
        }
        self.controls.frame(&input);
        self.controls.step(0.0, dt);
    }

    fn step_failure(&mut self, dt: f32) {
        self.rescue
            .observe(&self.player, &self.level, &self.physics);
        if self.player.health <= 0.0 {
            if !self.defeated {
                self.defeated = true;
                self.events.push(GameEvent::PlayerDown {
                    pos: self.player.pos,
                });
            }
            // Beaten by an enemy she goes down first; under water there is nothing to see.
            if !matches!(self.player.state, State::Fallen) || self.player.time > DOWN_TIME {
                self.rescue.trigger();
            }
        }
        // Keep the escape and the final leap over the chasm intact. Only
        // after landing on the aqueduct can Silver descend into the river.
        let feet = self.player.pos;
        if (feet.y < kill_height(feet.z)
            || (self.sanctuary.active && self.sanctuary.riding.is_none()
                && feet.y < slm_level::canopy::REST[self.sanctuary.room].y - 12.))
            && !(self.level.checkpoint.on_road() && slm_level::river::surface(feet).is_some())
        {
            self.rescue.trigger();
        }
        if self.rescue.step(dt) {
            if self.sanctuary.active {
                if std::mem::take(&mut self.defeated) {
                    self.retry_sanctuary();
                } else {
                    let room = self.sanctuary.room;
                    self.place(
                        slm_level::canopy::REST[room],
                        if room == 4 { std::f32::consts::PI } else { 0. },
                    );
                }
                return;
            }
            let spot = if std::mem::take(&mut self.defeated) {
                combat::retry(self);
                self.reset_arena();
                self.retry_spot()
            } else {
                self.rescue_spot()
            };
            self.put_back(spot, None);
        }
    }

    /// Where a lost fight starts again. In the arena that is inside the barrier, so it can stay up.
    fn retry_spot(&mut self) -> Spot {
        let layout = slm_level::layout();
        let feet = self.player.pos;
        if feet.distance(layout.arena_center) < layout.arena_radius {
            return arena_spot();
        }
        if self.level.escape_time().is_some() {
            return self.rescue_spot();
        }
        self.checkpoint_spot()
    }

    /// Last solid ground, or the checkpoint when the way she came from no longer exists.
    fn rescue_spot(&mut self) -> Spot {
        let checkpoint = self.checkpoint_spot();
        let last = self.rescue.last_spot().unwrap_or(checkpoint);
        if self.level.escape_time().is_none() {
            return last;
        }
        self.level.restore_bridge();
        // The level runs along -Z: whichever is further ahead.
        if last.feet.z < checkpoint.feet.z {
            last
        } else {
            checkpoint
        }
    }

    pub(crate) fn checkpoint_spot(&self) -> Spot {
        if self.scenario.is_arena() {
            return arena_spot();
        }
        let id = self.level.checkpoint;
        let c = slm_level::layout()
            .checkpoints
            .iter()
            .find(|c| c.id == id)
            .expect("every checkpoint is in the layout");
        Spot {
            feet: c.spawn,
            yaw: c.yaw,
        }
    }

    /// `camera_yaw` turns the camera as well; otherwise it keeps looking where the player left it.
    fn put_back(&mut self, spot: Spot, camera_yaw: Option<f32>) {
        self.magic = Default::default();
        self.journey.close();
        if self.finale.take().is_some() {
            self.story = Story::default();
            self.story.start_from(self.level.checkpoint);
            self.camera.cut_to_play();
        }
        self.player.place(spot.feet, spot.yaw);
        if self.player.health <= 0.0 {
            self.player.health = 1.0;
        }
        self.rescue.placed();
        self.controls.flush();
        self.camera.snap(&self.physics, spot.feet, camera_yaw);
        self.events
            .push(GameEvent::PlayerRespawn { pos: spot.feet });
    }

    /// Pause menu: back to the last checkpoint, healthy.
    pub fn restart_checkpoint(&mut self) {
        if self.sanctuary.active {
            self.defeated = false;
            self.retry_sanctuary();
            self.controls.pause();
            return;
        }
        let spot = self.checkpoint_spot();
        if self.level.checkpoint.on_road() {
            self.level.end_escape();
        } else {
            self.level.restore_bridge();
        }
        self.rescue.reset(spot);
        combat::restart(self);
        self.reset_arena();
        self.defeated = false;
        self.player.health = 1.0;
        self.put_back(spot, Some(spot.yaw));
        // Chosen in a menu, with a button that also means something here.
        self.controls.pause();
        self.camera.cut_to_play();
        self.begun = true;
    }

    /// Jumps to a checkpoint with the level in the state the story would have left it in.
    pub fn teleport(&mut self, id: CheckpointId) {
        let past = |other: CheckpointId| {
            let order = |id| {
                slm_level::layout()
                    .checkpoints
                    .iter()
                    .position(|c| c.id == id)
            };
            order(id) >= order(other)
        };
        self.sanctuary = Default::default();
        self.level.rain_hooks = [false; 3];
        self.enemies.remove(Encounter::Canopy, &mut self.physics);
        self.journey = Default::default();
        self.enemies.reset_road(&mut self.physics);
        self.level.checkpoint = id;
        self.level.pod_open = 1.0;
        if past(CheckpointId::Arcade) {
            self.enemies.skip(Encounter::Vanguard, &mut self.physics);
        }
        if past(CheckpointId::Causeway) {
            self.enemies.skip(Encounter::Patrol, &mut self.physics);
        }
        if past(CheckpointId::Rampart) {
            self.player.equip_sword();
            self.level.sword_in_altar = false;
            self.enemies.skip(Encounter::Guardian, &mut self.physics);
        }
        if past(CheckpointId::Armoury) {
            self.enemies.skip(Encounter::Shield, &mut self.physics);
        }
        if past(CheckpointId::Camp) {
            self.level.sword_in_altar = false;
            self.player.arms = Arms::all();
            self.enemies.skip(Encounter::Drones, &mut self.physics);
        }
        if past(CheckpointId::Hall) {
            self.level.force_gate();
            self.enemies.skip(Encounter::Drones, &mut self.physics);
            self.enemies.skip(Encounter::Camp, &mut self.physics);
            self.enemies.skip(Encounter::Relief, &mut self.physics);
        }
        if past(CheckpointId::EscapeStart) {
            self.journey.progress.talents.dawn = true;
            self.enemies.skip(Encounter::Warden, &mut self.physics);
            if id.on_road() {
                self.level.end_escape();
            } else {
                self.level.start_escape(&mut self.events);
            }
        }
        self.story.start_from(id);
        // Moved solids have to be in place before anybody stands on them.
        self.level.step(&mut self.physics, &mut self.events, STEP);
        self.physics.step();
        self.restart_checkpoint();
    }

    /// Shuts her in the Warden's hall, armed, with nobody but the groups of the drill.
    pub fn enter_arena(&mut self, drill: Drill) {
        self.scenario = Scenario::Arena(drill);
        for encounter in Encounter::ALL {
            if encounter != Encounter::Arena {
                self.enemies.skip(encounter, &mut self.physics);
            }
        }
        self.player.arms = Arms::all();
        self.level.checkpoint = CheckpointId::Hall;
        self.level.sword_in_altar = false;
        self.level.pod_open = 1.0;
        self.level.force_gate();
        for barrier in [DynamicId::ArenaEntry, DynamicId::ArenaExit] {
            self.level.set_barrier(barrier, true, &mut self.events);
        }
        self.level.step(&mut self.physics, &mut self.events, STEP);
        self.physics.step();
        self.restart_checkpoint();
        // Nobody heard the hall being closed.
        self.events.clear();
    }

    /// Everybody and everything in the arena back in its place, for a new attempt.
    fn reset_arena(&mut self) {
        let Scenario::Arena(drill) = self.scenario else {
            return;
        };
        self.enemies.open_arena(drill, &mut self.physics);
        self.debris.clear(&mut self.physics);
        self.level.stock_arena(&mut self.world, &mut self.physics);
        self.player.vials = self.player.vials.max(ARENA_VIALS);
    }

    /// Drops her anywhere, awake and with the camera behind her.
    pub fn place(&mut self, feet: Vec3, yaw: f32) {
        let spot = Spot { feet, yaw };
        self.rescue.reset(spot);
        self.put_back(spot, Some(yaw));
        self.camera.cut_to_play();
        self.level.pod_open = 1.0;
        self.begun = true;
    }

    /// Wind, sky and the ear under water.
    fn step_air(&mut self, dt: f32) {
        let eye = self.camera.direction().eye;
        let t = self.time as f32;
        let exposure = exposure(self.player.pos);
        let gust = 1.0 + 0.35 * (t * 0.43).sin() + 0.2 * (t * 1.13 + 1.0).sin();
        let strength = exposure * gust * (1.0 + 0.6 * self.atmosphere.fracture);
        let target = Vec3::new(1.7, 0.0, -0.85) * strength;
        self.atmosphere.wind = damp_vec3(self.atmosphere.wind, target, 1.2, dt);
        self.atmosphere.fade = self.rescue.fade();
        self.atmosphere.fade_white = true;
        let deep = if depth_at(eye) > 0.0 { 1.0 } else { 0.0 };
        self.underwater = approach(self.underwater, deep, dt / 0.12);
    }

    pub fn finished(&self) -> bool {
        self.story.finished()
    }

    /// Loudness of the wind at the ear, 0..1.
    pub fn wind_level(&self) -> f32 {
        let speed = smoothstep(4.0, 22.0, self.player.vel.length());
        let place = exposure(self.player.pos) * 0.42;
        (place + 0.55 * speed + 0.12 * self.atmosphere.fracture).min(1.0)
            * (1.0 - 0.9 * self.underwater)
    }
}

/// How open to the sky a place is: 0 inside the sanctum, above 1 out on the bridges.
fn exposure(p: Vec3) -> f32 {
    let indoors = |from: f32, to: f32| {
        smoothstep(from + 3.0, from - 3.0, p.z) * smoothstep(to - 3.0, to + 3.0, p.z)
    };
    let shelter = (indoors(9.0, -22.0) * 0.9)
        .max(indoors(-184.0, -196.0) * 0.7)
        .max(indoors(-229.0, -240.0) * 0.6);
    let island = if terrain::inside(p.x, p.z) { 0.72 } else { 1.0 };
    let height = 1.0 + 0.045 * (p.y - 2.0).clamp(0.0, 12.0);
    (island * height * (1.0 - shelter)).max(0.06)
}
