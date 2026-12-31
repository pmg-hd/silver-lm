//! Simulation of the prologue: player, combat, enemies, camera, tutorial director and story.
//!
//! No GPU, window or audio device is needed, so the whole level can be played by a bot in tests.
//!
//! [`Game`] is what the application sees. It feeds [`sim::Sim`], which advances in fixed steps of
//! [`STEP`], and interpolates the last two [`view::Snapshot`]s for any frame rate. Only the look
//! direction of the camera skips that pipeline: it is applied on the very frame it arrives.

pub mod bot;
pub mod camera;
pub mod canopy;
pub mod combat;
pub mod debris;
pub mod director;
pub mod enemies;
pub mod grapple;
pub mod hud;
pub mod input;
pub mod level;
pub mod magic;
pub mod journey;
pub mod motor;
pub mod physics;
pub mod player;
pub mod rescue;
pub mod scenario;
pub mod sim;
pub mod story;
pub mod view;

use glam::Vec3;
use slm_core::events::SurfaceKind;
use slm_core::input::InputFrame;
use slm_core::settings::{ControlSettings, GameplaySettings};
use slm_core::view::GameView;
use slm_level::{CheckpointId, DynamicId};

use crate::physics::group;
use crate::scenario::Scenario;
use crate::sim::Sim;
use crate::view::Snapshot;

/// Fixed simulation step. [`Game::update`] accumulates real time and interpolates the view.
pub const STEP: f32 = 1.0 / 120.0;
/// Longest frame that is simulated in full; beyond it the game slows down instead of spiralling.
const LONGEST_FRAME: f32 = 0.1;

/// Switches for the headless runner and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DebugFlags {
    /// Lungs never empty and health never drops.
    pub immortal: bool,
}

pub struct Game {
    sim: Sim,
    prev: Snapshot,
    now: Snapshot,
    view: GameView,
    accumulator: f32,
}

impl Game {
    /// Builds the level with Silver asleep in the pod and the title camera running.
    pub fn new(gameplay: GameplaySettings, controls: ControlSettings) -> Self {
        let mut sim = Sim::new(gameplay, controls);
        // Two steps give the interpolation something to work with on the first frame.
        sim.step();
        let prev = Snapshot::capture(&sim);
        sim.step();
        let now = Snapshot::capture(&sim);
        let mut game = Self {
            sim,
            prev,
            now,
            view: GameView::default(),
            accumulator: 0.0,
        };
        game.refresh_view();
        game
    }

    /// The same for any scenario. An arena is under way at once: there is nothing to wake up from.
    pub fn with_scenario(
        gameplay: GameplaySettings,
        controls: ControlSettings,
        scenario: Scenario,
    ) -> Self {
        let mut game = Self::new(gameplay, controls);
        if let Scenario::Arena(drill) = scenario {
            game.sim.enter_arena(drill);
            game.resync();
        }
        game
    }

    /// Makes the current view match a simulation that was changed from outside a step.
    fn resync(&mut self) {
        self.now = Snapshot::capture(&self.sim);
        self.prev = self.now.clone();
        self.refresh_view();
    }

    /// Leaves the title camera and wakes Silver up without a cut.
    pub fn begin(&mut self) {
        self.sim.begin();
    }

    /// Advances by `real_dt` seconds (any frame rate) and returns the interpolated view.
    /// `view.events` holds every event since the previous call.
    pub fn update(&mut self, input: &InputFrame, real_dt: f32) -> &GameView {
        if real_dt > 0.0 && self.sim.finale.is_none() {
            self.sim.controls.frame(input);
        } else {
            self.sim.controls.pause();
        }
        if self.sim.finale.is_none() && !self.sim.journey.open() {
            self.sim.camera.look(input.look.x, input.look.y);
            self.sim.director.looked(input.look);
        }
        self.accumulator += self
            .sim
            .combat
            .tempo
            .spend(real_dt.clamp(0.0, LONGEST_FRAME));
        while self.accumulator >= STEP {
            self.accumulator -= STEP;
            self.sim.step();
            // Only the last two steps are ever drawn.
            if self.accumulator < 2.0 * STEP {
                std::mem::swap(&mut self.prev, &mut self.now);
                self.now = Snapshot::capture(&self.sim);
            }
        }
        self.refresh_view();
        self.view.events.clear();
        self.view.events.append(&mut self.sim.events);
        &self.view
    }

    fn refresh_view(&mut self) {
        let alpha = self.accumulator / STEP;
        view::interpolate(&self.prev, &self.now, alpha, &mut self.view);
        let mut camera = self.sim.camera.view(&self.sim.physics, alpha);
        if self.sim.finale.is_some() {
            // The last vista is a landscape: sharp from the balustrade to the horizon.
            camera.focus = None;
        }
        self.view.camera = camera;
        self.view.audio.listener_pos = camera.position;
        self.view.audio.listener_right = camera.rotation * Vec3::X;
        // Dissolves Silver when the camera is squeezed against her.
        if let Some(silver) = self.view.actors.first_mut() {
            let chest = silver.position + Vec3::Y * 1.2;
            let near = camera.position.distance(chest);
            silver.fx.near_fade = slm_core::math::smoothstep(0.35, 0.85, near);
        }
    }

    pub fn view(&self) -> &GameView {
        &self.view
    }

    pub fn set_settings(&mut self, gameplay: GameplaySettings, controls: ControlSettings) {
        self.sim.gameplay = gameplay;
        self.sim.controls.settings = controls;
        self.sim.camera.set_shake_scale(gameplay.camera_shake);
    }

    /// Reloads the last checkpoint (pause menu).
    pub fn restart_checkpoint(&mut self) {
        self.sim.restart_checkpoint();
        self.resync();
    }

    /// Ground under `point`: `(height, normal)`. Used by foot placement.
    pub fn ground_probe(&self, point: Vec3) -> Option<(f32, Vec3)> {
        let from = point + Vec3::Y * 0.6;
        let hit = self
            .sim
            .physics
            .ray(from, Vec3::NEG_Y, 1.4, group::OPAQUE)?;
        (hit.distance > 0.0 && hit.normal.y > 0.4).then_some((hit.point.y, hit.normal))
    }

    /// What a foot at `point` stands on. Asked a little lower than [`Game::ground_probe`], so feet
    /// over an edge still find the floor they are about to leave.
    pub fn surface_at(&self, point: Vec3) -> Option<SurfaceKind> {
        let from = point + Vec3::Y * 0.6;
        let physics = &self.sim.physics;
        let hit = physics.ray(from, Vec3::NEG_Y, 1.6, group::OPAQUE)?;
        Some(if player::depth_at(hit.point) > 0.02 {
            SurfaceKind::Water
        } else {
            physics.surface(hit.collider, hit.point)
        })
    }

    /// First wall in the way from `from` to `to`: where, which way it faces and what it is made of.
    /// Floors do not count, and neither do crates, which answer for themselves.
    pub fn wall_between(&self, from: Vec3, to: Vec3) -> Option<(Vec3, Vec3, SurfaceKind)> {
        let physics = &self.sim.physics;
        let way = to - from;
        let length = way.length();
        if length < 1e-3 {
            return None;
        }
        let hit = physics.ray(from, way / length, length, group::OPAQUE)?;
        let solid = physics.info(hit.collider).kind != physics::ColliderKind::Entity;
        (solid && hit.distance > 0.0 && hit.normal.y.abs() < 0.5).then(|| {
            (
                hit.point,
                hit.normal,
                physics.surface(hit.collider, hit.point),
            )
        })
    }

    /// True after the prologue hands control back on the aqueduct.
    pub fn finished(&self) -> bool {
        self.sim.finished()
    }

    /// Read access to the simulation, for the bot, tests and tools.
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// Restore quest facts before capturing the first frame after Continue.
    pub fn continue_from(&mut self, id: CheckpointId, progress: journey::Progress, vials: u8) {
        self.sim.teleport(id);
        let past_warden = self.sim.journey.progress.talents.dawn;
        if id.on_road() {
            self.sim.journey.progress = progress;
            self.sim.player.vials = vials;
            if progress.mill_clear {
                self.sim.enemies.skip(enemies::Encounter::Mill, &mut self.sim.physics);
            }
            if progress.cleared {
                self.sim.enemies.skip(enemies::Encounter::Quarry, &mut self.sim.physics);
            }
        }
        let mut book = progress.talents;
        book.dawn |= past_warden;
        book.monsoon |= progress.rain_seed;
        book.normalize();
        self.sim.journey.progress.talents = book;
        self.resync();
    }

    pub fn talent_action(&mut self, action: slm_core::talents::Action) -> bool {
        if !self.sim.talent_action(action) {
            return false;
        }
        self.resync();
        true
    }

    pub fn acknowledge_shop(&mut self) {
        self.sim.magic.open_shop = false;
        self.resync();
    }

    // --- Debugging ----------------------------------------------------------------------------

    /// Skips the title and drops Silver at a checkpoint, with the level as the story leaves it.
    /// Checkpoints on the bridge start the escape.
    pub fn debug_teleport(&mut self, id: CheckpointId) {
        self.sim.teleport(id);
        self.resync();
    }

    /// Start at the left edge of the cleared Nest for the grapple regression shot.
    pub fn debug_gallery(&mut self) {
        self.sim.teleport(CheckpointId::Aurelia);
        self.sim.visit_sanctuary(false);
        self.sim.sanctuary.room = 2;
        self.debug_win(enemies::Encounter::Canopy);
        self.debug_place(slm_level::canopy::NEST - Vec3::X * 3.1, 0.);
    }

    /// Headless camera and hair regression shot, just after claiming the Seed.
    pub fn debug_cable(&mut self) {
        self.sim.teleport(CheckpointId::Aurelia);
        self.sim.journey.progress.rain_seed = true;
        self.sim.visit_sanctuary(true);
        self.sim.sanctuary.room = 5;
        self.debug_win(enemies::Encounter::Canopy);
        self.debug_place(slm_level::canopy::EXIT, std::f32::consts::PI);
    }

    /// Puts Silver anywhere. The caller is responsible for the place making sense.
    pub fn debug_place(&mut self, feet: Vec3, yaw: f32) {
        self.sim.place(feet, yaw);
        self.resync();
    }

    pub fn debug_flags(&mut self) -> &mut DebugFlags {
        &mut self.sim.debug
    }

    pub fn debug_give_vials(&mut self, vials: u8) {
        self.sim.player.vials = vials;
    }

    /// As if somebody had struck her for this much.
    pub fn debug_hurt(&mut self, amount: f32) {
        self.sim.player.suffer(amount, &mut self.sim.events);
    }

    /// The level as if this fight had already been won.
    pub fn debug_win(&mut self, encounter: enemies::Encounter) {
        self.sim.enemies.skip(encounter, &mut self.sim.physics);
    }

    /// Blows the supports of the bridge.
    pub fn debug_start_escape(&mut self) {
        self.sim.level.start_escape(&mut self.sim.events);
    }

    /// Empties the level of enemies, to try the traversal in peace.
    pub fn debug_clear_enemies(&mut self) {
        for encounter in enemies::Encounter::ALL {
            self.sim.enemies.remove(encounter, &mut self.sim.physics);
        }
        self.resync();
    }

    /// Raises or lowers an aether barrier.
    pub fn debug_barrier(&mut self, id: DynamicId, up: bool) {
        self.sim.level.set_barrier(id, up, &mut self.sim.events);
    }
}
