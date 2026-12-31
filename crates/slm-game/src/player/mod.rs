//! Silver's body: a state machine over a kinematic capsule.
//!
//! One file per family of moves:
//! * [`ground`] — run, sprint, crouch, slide, dodge, landings;
//! * [`air`] — jumps, falls and what they can turn into;
//! * [`traverse`] — vaults, ledges and climbs;
//! * [`wall`] — wall runs;
//! * [`beam`] — swing, zip and pull with the energy grapple;
//! * [`water`] — swimming and diving;
//! * [`strike`] — the sword: combos, launcher, plunge, takedowns, the altar;
//! * [`guard`] — parries, hits, falls and vials;
//! * [`leap`] — from one enemy to the next;
//! * [`counter`] — blows from where she is not looking;
//! * [`hold`] — grabs and throws, and what the grapple button means;
//! * [`flow`] — the chain of a fight;
//! * [`arms`] — weapons in her hands and the pistols, which work on top of other moves;
//! * [`body`] — what the animation system and the camera get to know.
//!
//! Adding a move: add a [`State`] variant with its data, a handler, its cancel windows in
//! [`Player::cancels`] and its [`Motion`](slm_core::view::Motion) in `body.rs`. Handlers read
//! buffered buttons with [`Player::try_actions`], so every move chains into every other one as
//! soon as its window opens.

mod air;
mod arms;
mod beam;
mod body;
mod counter;
mod flow;
mod ground;
mod guard;
mod hold;
mod leap;
mod strike;
mod traverse;
mod wall;
mod water;

use bitflags::bitflags;
use glam::{Quat, Vec3};
use slm_core::duet::{Mark, duet};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{approach, damp, damp_vec3, flat, wrap_angle, yaw_forward, yaw_of};
use slm_core::view::{CombatStyle, Motion, SwitchAttack};

pub use air::Air;
pub use arms::{Arms, Guns};
pub use beam::{Pull, Swing, Zip};
pub use body::{CameraCue, Pace};
pub use counter::{Counter, Threat};
pub use flow::Flow;
pub use ground::{Dodge, Slide};
pub use guard::{Answer, Incoming};
pub use hold::{FAct, Grip, Hold, f_act};
pub use leap::Leap;
pub use strike::{Attack, Combo, Takedown};
pub use traverse::{Climb, Hang, Vault};
pub use wall::WallRun;
pub use water::depth_at;

use crate::combat::aim::{self, Foe};
use crate::combat::shots::Bullet;
use crate::combat::{PlayerActs, Strike, tuning};
use crate::grapple::{Candidate, Grapple};
use crate::input::Controls;
use crate::level::LevelState;
use crate::motor::{self, Ground, Stance};
use crate::physics::{Hit, Physics, group};

/// Seconds the wake up animation lasts when nobody interrupts it.
pub const WAKE_TIME: f32 = 3.4;
/// Movement can cut it from here on.
const WAKE_CUT: f32 = 1.35;
/// Seconds of air under water.
pub const OXYGEN_TIME: f32 = 25.0;
/// Speed at which the body of an enemy pushes her aside, in metres per second.
const BODY_PUSH: f32 = 5.0;

#[derive(Clone, Copy, Debug)]
pub enum State {
    /// Asleep in the pod until the title screen lets go, then getting up.
    Wake {
        awake: bool,
    },
    Ground,
    Crouch,
    Land {
        hard: bool,
    },
    Roll {
        dir: Vec3,
        speed: f32,
    },
    Dodge(Dodge),
    Slide(Slide),
    Air(Air),
    Vault(Vault),
    WallRun(WallRun),
    Hang(Hang),
    Climb(Climb),
    Swing(Swing),
    Zip(Zip),
    Pull(Pull),
    Swim,
    Dive {
        /// Went down on purpose. After a splash she comes up by herself instead.
        deliberate: bool,
    },
    /// Sword attack on the ground or in the air.
    Attack(Attack),
    Plunge {
        landed: bool,
    },
    /// Guard up. Only a guard raised from rest can be a perfect parry.
    Guard {
        fresh: bool,
        /// It has already stopped a blow, so there is nothing left to wait for.
        met: bool,
        /// The light melee blow it was raised against, if there was one.
        against: Option<Threat>,
    },
    /// A perfect parry just happened.
    Deflect,
    Hurt,
    Floored,
    Takedown(Takedown),
    /// Defeated.
    Fallen,
    TakeSword,
    TakePistols,
    /// On her way to the next enemy.
    Leap(Leap),
    /// Turning under a blow and answering it.
    Counter(Counter),
    /// Seizing and throwing somebody.
    Hold(Hold),
}

bitflags! {
    /// What may interrupt the current move right now.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Cancel: u8 {
        const JUMP    = 1 << 0;
        const DODGE   = 1 << 1;
        const CROUCH  = 1 << 2;
        const GRAPPLE = 1 << 3;
        /// Sword. Pistols work on top of a move, see [`arms`].
        const ATTACK  = 1 << 4;
        const GUARD   = 1 << 5;
    }
}

/// Everything a move can touch during a step.
pub struct Ctx<'a> {
    pub dt: f32,
    pub controls: &'a mut Controls,
    pub physics: &'a Physics,
    pub level: &'a mut LevelState,
    pub events: &'a mut Vec<GameEvent>,
    /// Everything the bracer could latch onto this step.
    pub hooks: &'a [Candidate],
    /// Enemies she can aim at.
    pub foes: &'a [Foe],
    /// What the player performs during this step.
    pub acts: &'a mut PlayerActs,
    pub view: ViewDir,
}

/// Where the camera is and looks, as far as the simulation cares.
#[derive(Clone, Copy, Debug)]
pub struct ViewDir {
    pub eye: Vec3,
    pub forward: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

pub struct Player {
    /// Feet of the collision capsule.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Facing.
    pub yaw: f32,
    pub state: State,
    /// Seconds in the current state.
    pub time: f32,
    pub stance: Stance,
    pub ground: Option<Ground>,
    /// Vertical obstacle touched while walking this step.
    pub blocked: Option<Hit>,
    pub grapple: Grapple,

    /// 0..1.
    pub health: f32,
    /// 0..1.
    pub oxygen: f32,
    pub stamina: f32,
    exhausted: bool,
    stamina_delay: f32,
    yank_rest: f32,
    pub vials: u8,
    pub wetness: f32,
    pub exertion: f32,
    /// Water above the feet, 0 on dry land.
    pub depth: f32,
    /// How well tall grass hides her, 0..1. Only while crouched.
    pub cover: f32,
    /// Seconds of invulnerability left (dodge, roll).
    pub invulnerable: f32,

    pub arms: Arms,
    pub guns: Guns,
    pub combo: Combo,
    /// Seconds into a vial.
    pub drinking: Option<f32>,
    pub(crate) mana_drink: Option<bool>,
    pub(crate) used_mana_drink: bool,
    pub(crate) endurance: bool,
    /// Set in the steps in which her blade cuts, for the combat system.
    pub strike: Option<Strike>,
    /// Bullets fired since the combat system last took them.
    pub shots: Vec<Bullet>,
    /// What she wants of the enemy in her hands during this step.
    pub grabbed: Option<Grip>,
    pub flow: Flow,
    /// Enough enemies around her for the moves of a crowd.
    pub crowded: bool,
    pub style: CombatStyle,
    /// Active only for the action that consumed a recent draw.
    switch_attack: Option<SwitchAttack>,
    /// Whoever is close but behind a corner: her hand does not reach him.
    walled: Vec<slm_core::view::ActorId>,
    /// In a crowd her head stays on the threat: who strikes next, or whoever is close.
    watched: Option<Vec3>,
    /// Where the stick points for the grapple button: at the press, or now if there was none.
    pub points: Vec3,
    /// Where she was at the last press of the light attack: directions of the stick start there.
    lit_from: Vec3,
    /// How much wider the windows of defence are, see `GameplaySettings::timing_assist`.
    pub timing_assist: f32,
    guard_rest: f32,
    /// Seconds since something hurt her.
    unhurt: f32,
    /// Where the last dodge began and whether it already was a perfect one.
    dodge_from: Vec3,
    dodge_spent: bool,

    coyote: f32,
    dodge_rest: f32,
    dodge_chain: u8,
    slide_rest: f32,
    ledge_rest: f32,
    /// Normal of the last wall she ran on during this flight.
    last_wall: Option<Vec3>,
    push_time: f32,
    stuck_time: f32,
    pub submerged: bool,
    in_water: bool,

    turn_rate: f32,
    stride: f32,
    stroke: f32,
    drown_tick: f32,
    /// Drawn body relative to the capsule. Eases out sudden corrections.
    visual_offset: Vec3,
    tilt: Quat,
    motion: Motion,
    motion_time: f32,
    entered: bool,
    clock: f32,
}

impl Player {
    pub fn asleep(pod: Vec3, yaw: f32) -> Self {
        Self {
            pos: pod,
            vel: Vec3::ZERO,
            yaw,
            state: State::Wake { awake: false },
            time: 0.0,
            stance: Stance::STAND,
            ground: None,
            blocked: None,
            grapple: Grapple::default(),
            health: 1.0,
            oxygen: 1.0,
            stamina: 1.0,
            exhausted: false,
            stamina_delay: 0.0,
            yank_rest: 0.0,
            vials: 0,
            wetness: 0.0,
            exertion: 0.0,
            depth: 0.0,
            cover: 0.0,
            invulnerable: 0.0,
            arms: Arms::default(),
            guns: Guns::default(),
            combo: Combo::default(),
            drinking: None,
            mana_drink: None,
            used_mana_drink: false,
            endurance: false,
            strike: None,
            shots: Vec::new(),
            grabbed: None,
            flow: Flow::default(),
            crowded: false,
            style: CombatStyle::Unarmed,
            switch_attack: None,
            walled: Vec::new(),
            watched: None,
            points: Vec3::ZERO,
            lit_from: pod,
            timing_assist: 1.0,
            guard_rest: 0.0,
            unhurt: 0.0,
            dodge_from: Vec3::ZERO,
            dodge_spent: false,
            coyote: 0.0,
            dodge_rest: 0.0,
            dodge_chain: 0,
            slide_rest: 0.0,
            ledge_rest: 0.0,
            last_wall: None,
            push_time: 0.0,
            stuck_time: 0.0,
            submerged: false,
            in_water: false,
            turn_rate: 0.0,
            stride: 0.0,
            stroke: 0.0,
            drown_tick: 0.0,
            visual_offset: Vec3::ZERO,
            tilt: Quat::IDENTITY,
            motion: Motion::Wake,
            motion_time: 0.0,
            entered: true,
            clock: 0.0,
        }
    }

    pub fn wake(&mut self) {
        if let State::Wake { awake } = &mut self.state
            && !*awake
        {
            *awake = true;
            self.time = 0.0;
        }
    }

    /// Puts her on her feet somewhere else, forgetting whatever she was doing.
    pub fn place(&mut self, pos: Vec3, yaw: f32) {
        self.pos = pos;
        self.vel = Vec3::ZERO;
        self.yaw = yaw;
        self.stance = Stance::STAND;
        self.ground = None;
        self.grapple = Grapple::default();
        self.guns = Guns::default();
        self.combo = Combo::default();
        self.drinking = None;
        self.strike = None;
        self.shots.clear();
        self.grabbed = None;
        self.flow.end();
        self.visual_offset = Vec3::ZERO;
        self.tilt = Quat::IDENTITY;
        self.turn_rate = 0.0;
        self.last_wall = None;
        self.oxygen = 1.0;
        self.stamina = 1.0;
        self.exhausted = false;
        self.stamina_delay = 0.0;
        self.yank_rest = 0.0;
        self.depth = 0.0;
        self.in_water = false;
        self.submerged = false;
        self.enter(State::Ground);
    }

    /// Changes move. Timers of the new state start at zero.
    pub fn enter(&mut self, state: State) {
        self.switch_attack = None;
        self.state = state;
        self.time = 0.0;
        self.entered = true;
        self.push_time = 0.0;
        self.stuck_time = 0.0;
    }

    pub fn grounded(&self) -> bool {
        self.ground.is_some()
    }

    pub(crate) fn can_parry(&self) -> bool {
        (self.arms.sword || self.arms.fists)
            && self.guard_rest == 0.0
            && !matches!(self.state, State::Guard { .. } | State::Counter(_))
            && !matches!(self.state, State::Attack(a) if a.is_riposte() && self.time < a.cut.contact)
            && self.cancels().contains(Cancel::GUARD)
    }

    pub fn facing(&self) -> Vec3 {
        yaw_forward(self.yaw)
    }

    /// Hips: aim point for the camera, the HUD and enemies.
    pub fn center(&self) -> Vec3 {
        self.pos + Vec3::Y * (self.stance.height * 0.55)
    }

    /// Horizontal speed.
    pub fn speed(&self) -> f32 {
        flat(self.vel).length()
    }

    /// True while nothing can hurt her.
    pub fn is_invulnerable(&self) -> bool {
        let untouchable = match &self.state {
            State::Wake { .. }
            | State::Zip(_)
            | State::Takedown(_)
            | State::TakeSword
            | State::TakePistols
            | State::Fallen => true,
            State::Leap(leap) => leap.airborne(self.time),
            State::Hold(hold) => hold.holding(),
            _ => false,
        };
        self.invulnerable > 0.0 || untouchable
    }

    /// Cancel windows of the current move.
    pub fn cancels(&self) -> Cancel {
        let after = |t: f32, set: Cancel| if self.time >= t { set } else { Cancel::empty() };
        let opens = |free: bool| if free { Cancel::all() } else { Cancel::empty() };
        match self.state {
            State::Wake { .. } => Cancel::empty(),
            State::Ground | State::Crouch | State::Land { hard: false } => Cancel::all(),
            State::Land { hard: true } => Cancel::DODGE | after(0.15, Cancel::all()),
            State::Roll { .. } => {
                after(0.12, Cancel::JUMP | Cancel::GRAPPLE) | after(0.26, Cancel::all())
            }
            State::Dodge(_) => {
                after(0.1, Cancel::JUMP | Cancel::CROUCH)
                    | after(0.18, Cancel::ATTACK | Cancel::GRAPPLE | Cancel::GUARD)
            }
            State::Slide(_) => {
                Cancel::JUMP
                    | Cancel::GRAPPLE
                    | Cancel::GUARD
                    | after(0.15, Cancel::DODGE | Cancel::ATTACK)
            }
            State::Air(_) => {
                Cancel::JUMP | Cancel::GRAPPLE | Cancel::GUARD | after(0.06, Cancel::ATTACK)
            }
            State::WallRun(_) => Cancel::JUMP | Cancel::GRAPPLE,
            State::Hang(_) => Cancel::JUMP | Cancel::CROUCH | Cancel::GRAPPLE,
            State::Climb(c) => {
                if self.time > c.duration * 0.8 {
                    Cancel::JUMP | Cancel::DODGE
                } else {
                    Cancel::empty()
                }
            }
            State::Vault(v) => {
                if self.time > v.duration * 0.75 {
                    Cancel::JUMP
                } else {
                    Cancel::empty()
                }
            }
            State::Swing(_) => Cancel::JUMP | Cancel::CROUCH,
            State::Pull(_) => after(0.2, Cancel::JUMP | Cancel::DODGE),
            State::Zip(_) => Cancel::empty(),
            State::Swim => Cancel::JUMP | Cancel::CROUCH | Cancel::GRAPPLE,
            State::Dive { .. } => Cancel::CROUCH,
            // Defence comes out at any moment, everything else once the blow has landed.
            State::Attack(a) => {
                Cancel::DODGE
                    | Cancel::GUARD
                    | after(a.cut.contact + 0.03, Cancel::JUMP | Cancel::GRAPPLE)
                    | after(a.cut.chain, Cancel::ATTACK | Cancel::CROUCH)
            }
            State::Plunge { landed: false } => Cancel::empty(),
            State::Plunge { landed: true } => {
                Cancel::DODGE | Cancel::GUARD | after(tuning::PLUNGE.chain, Cancel::all())
            }
            // An attack never lowers a guard that is still waiting for its blow.
            State::Guard { met, .. } => {
                let answer = if met { Cancel::ATTACK } else { Cancel::empty() };
                Cancel::DODGE
                    | Cancel::JUMP
                    | answer
                    | after(0.1, Cancel::GRAPPLE)
                    | after(tuning::GUARD_MIN, Cancel::GUARD | Cancel::ATTACK)
            }
            State::Deflect => Cancel::all(),
            State::Hurt => after(0.12, Cancel::DODGE | Cancel::GUARD) | after(0.24, Cancel::all()),
            State::Floored => after(0.5, Cancel::DODGE | Cancel::GUARD) | after(0.8, Cancel::all()),
            State::Takedown(_) => after(tuning::TAKEDOWN_TIME * 0.72, Cancel::all()),
            State::TakePistols => Cancel::empty(),
            State::TakeSword => after(1.35, Cancel::all()),
            State::Fallen => Cancel::empty(),
            State::Leap(leap) if self.time < leap.drive => Cancel::DODGE | Cancel::GUARD,
            // The cut has landed in its first step: defence need not wait for the knees.
            State::Leap(leap) => {
                after(leap.contact() + 0.02, Cancel::DODGE | Cancel::GUARD)
                    | after(leap.contact() + tuning::LEAP_FREE, Cancel::all())
            }
            State::Counter(c) => {
                let duet = duet(c.duet);
                let answered = c.clock > duet.mark(Mark::Answer) + 0.02;
                let defence = if answered {
                    Cancel::DODGE | Cancel::GUARD
                } else {
                    Cancel::empty()
                };
                defence | opens(c.clock >= duet.mark(Mark::Free))
            }
            State::Hold(hold) => {
                let duet = duet(hold.duet);
                if hold.clock < duet.mark(Mark::Grip) {
                    Cancel::DODGE | Cancel::GUARD
                } else if hold.over() && hold.clock < duet.mark(Mark::Free) {
                    // Nothing protects her any more from the moment she lets go.
                    Cancel::DODGE | Cancel::GUARD
                } else {
                    opens(hold.clock >= duet.mark(Mark::Free))
                }
            }
        }
    }

    pub fn step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt;
        // Incoming attacks keep world time even when a dodge speeds Silver up.
        self.time += if matches!(self.state, State::Guard { .. }) {
            dt.min(crate::STEP)
        } else {
            dt
        };
        self.clock += dt;
        for timer in [
            &mut self.coyote,
            &mut self.dodge_rest,
            &mut self.yank_rest,
            &mut self.slide_rest,
            &mut self.ledge_rest,
            &mut self.invulnerable,
            &mut self.guard_rest,
        ] {
            *timer = (*timer - dt).max(0.0);
        }
        if self.dodge_rest == 0.0 {
            self.dodge_chain = 0;
        }

        self.crowded = aim::crowded(ctx.foes, self.pos);
        self.look_for_walls(ctx);
        self.watched = self.crowded.then(|| self.threat(ctx)).flatten();
        if ctx.controls.pressed(Buttons::LIGHT) {
            self.lit_from = self.pos;
        }

        // Under something low without having crouched (put there, or it came down): duck first, or
        // the push below would press her into the floor.
        let upright = matches!(self.state, State::Ground | State::Land { .. });
        if upright
            && !self.can_stand(ctx)
            && motor::fits(ctx.physics, Stance::LOW, self.pos, group::WALKABLE)
        {
            self.stance = Stance::LOW;
            self.enter(State::Crouch);
        }
        // Kinematic paths were checked when they started; everything else is pushed out of
        // solids that moved into her.
        if !self.on_rails() {
            // Bodies yield softly: an enemy that lands on her slides her aside instead of moving
            // her in one step. Walls do not wait, and have the last word.
            let aside = motor::unstick(ctx.physics, self.stance, self.pos, group::BODY) - self.pos;
            self.pos += flat(aside).clamp_length_max(BODY_PUSH * dt);
            self.pos = motor::unstick(ctx.physics, self.stance, self.pos, group::WALKABLE);
        }
        let yaw = self.yaw;
        self.step_grapple(ctx);
        // A buffered grab uses the stick at its press. The marker previews a fresh
        // press, including on the first frame back from a throw or a retracting beam.
        self.points = ctx.controls.wish;
        self.guns_step(ctx);
        match self.state {
            State::Wake { awake } => self.wake_step(ctx, awake),
            State::Ground => self.ground_step(ctx),
            State::Crouch => self.crouch_step(ctx),
            State::Land { hard } => self.land_step(ctx, hard),
            State::Roll { dir, speed } => self.roll_step(ctx, dir, speed),
            State::Dodge(dodge) => self.dodge_step(ctx, dodge),
            State::Slide(slide) => self.slide_step(ctx, slide),
            State::Air(air) => self.air_step(ctx, air),
            State::Vault(vault) => self.vault_step(ctx, vault),
            State::WallRun(run) => self.wall_step(ctx, run),
            State::Hang(hang) => self.hang_step(ctx, hang),
            State::Climb(climb) => self.climb_step(ctx, climb),
            State::Swing(swing) => self.swing_step(ctx, swing),
            State::Zip(zip) => self.zip_step(ctx, zip),
            State::Pull(pull) => self.pull_step(ctx, pull),
            State::Swim => self.swim_step(ctx),
            State::Dive { deliberate } => self.dive_step(ctx, deliberate),
            State::Attack(attack) => self.attack_step(ctx, attack),
            State::Plunge { landed } => self.plunge_step(ctx, landed),
            State::Guard { .. } => self.guard_step(ctx),
            State::Deflect => self.deflect_step(ctx),
            State::Hurt => self.hurt_step(ctx),
            State::Floored => self.floored_step(ctx),
            State::Takedown(takedown) => self.takedown_step(ctx, takedown),
            State::Fallen => self.fallen_step(ctx),
            State::TakeSword | State::TakePistols => self.take_sword_step(ctx),
            State::Leap(leap) => self.leap_step(ctx, leap),
            State::Counter(counter) => self.counter_step(ctx, counter),
            State::Hold(hold) => self.hold_step(ctx, hold),
        }
        self.water_step(ctx);
        self.drink_step(ctx);
        self.arms_step(ctx);
        self.flow_step(ctx);
        let attacking = matches!(
            self.state,
            State::Attack(_) | State::Plunge { .. } | State::Leap(_)
        );
        self.combo.step(attacking, self.grounded(), dt);
        self.settle_visuals(dt);
        let turn = wrap_angle(self.yaw - yaw) / dt;
        self.turn_rate = damp(self.turn_rate, turn, 12.0, dt);
        self.track_motion(dt);
        self.stamina_step(ctx);
        self.exertion_step(ctx);
    }

    /// The head of whoever deserves her attention. A blow on its way comes before all the rest.
    fn threat(&self, ctx: &Ctx) -> Option<Vec3> {
        let worth = |f: &aim::Foe| {
            let to = flat(f.feet - self.pos);
            let blow = f.contact.map_or(0.0, |left| 4.0 - 2.0 * left.min(1.0));
            to.length() + 1.2 * to.angle_between(self.facing()) - blow
        };
        ctx.foes
            .iter()
            .filter(|f| f.alert && !f.floored)
            .min_by(|a, b| worth(a).total_cmp(&worth(b)))
            .map(|f| f.feet + Vec3::Y * 1.5)
    }

    /// True while a move follows a precomputed path.
    fn on_rails(&self) -> bool {
        match &self.state {
            State::Wake { .. }
            | State::Vault(_)
            | State::Hang(_)
            | State::Climb(_)
            | State::Zip(_)
            | State::Counter(_)
            | State::Hold(_) => true,
            State::Leap(leap) => leap.airborne(self.time),
            _ => false,
        }
    }

    fn wake_step(&mut self, ctx: &mut Ctx, awake: bool) {
        let layout = slm_level::layout();
        if !awake {
            self.time = 0.0;
            return;
        }
        let progress = (self.time / WAKE_TIME).clamp(0.0, 1.0);
        self.pos = layout.pod.lerp(
            layout.player_start,
            slm_core::math::smoothstep(0.3, 0.8, progress),
        );
        let eager = ctx.controls.wish != Vec3::ZERO || ctx.controls.peek(Buttons::JUMP, 0.3);
        if progress >= 1.0 || (self.time > WAKE_CUT && eager) {
            self.enter(State::Ground);
        }
    }

    /// Starts whatever the player asked for among `allowed` and the open cancel windows. Returns
    /// true when the state changed.
    fn try_actions(&mut self, ctx: &mut Ctx) -> bool {
        let open = self.cancels();
        if open.contains(Cancel::DODGE) && self.grounded() && self.try_dodge(ctx) {
            return true;
        }
        if open.contains(Cancel::GUARD) && self.try_guard(ctx) {
            return true;
        }
        if open.contains(Cancel::JUMP) && self.try_jump(ctx) {
            return true;
        }
        if open.contains(Cancel::ATTACK) && self.try_attack(ctx) {
            return true;
        }
        open.contains(Cancel::CROUCH) && self.grounded() && self.try_slide(ctx)
    }

    /// Turns the body towards `dir`, faster when slow.
    fn face(&mut self, dir: Vec3, rate: f32, dt: f32) {
        if dir.length_squared() < 1e-4 {
            return;
        }
        let delta = wrap_angle(yaw_of(dir) - self.yaw);
        // A straight reversal can round to either side of PI on different platforms.
        // Keep the positive half-turn convention of wrap_angle in that tie.
        let delta = if delta < -std::f32::consts::PI + 1e-5 {
            std::f32::consts::PI
        } else {
            delta
        };
        let step = delta * (1.0 - (-rate * dt).exp());
        self.yaw = wrap_angle(self.yaw + step.clamp(-17.0 * dt, 17.0 * dt));
    }

    fn settle_visuals(&mut self, dt: f32) {
        // Swinging and diving own the visual pose; everything else relaxes to upright.
        if !matches!(self.state, State::Swing(_)) {
            self.visual_offset = damp_vec3(self.visual_offset, Vec3::ZERO, 15.0, dt);
            self.tilt = self.tilt.slerp(Quat::IDENTITY, 1.0 - (-11.0 * dt).exp());
        }
    }

    pub(crate) fn sprinting(&self, controls: &Controls) -> bool {
        controls.sprint() && !self.exhausted && !self.guns.aiming
    }

    fn stamina_step(&mut self, ctx: &mut Ctx) {
        let exerting = match self.state {
            State::Ground => self.speed() > slm_level::metrics::RUN_SPEED,
            State::Swim | State::Dive { .. } => self.speed() > 0.5,
            _ => false,
        };
        if exerting && self.sprinting(ctx.controls) {
            self.stamina = (self.stamina - ctx.dt / if self.endurance { 8. } else { 6. }).max(0.0);
            self.stamina_delay = 0.7;
            self.exhausted = self.stamina == 0.0;
        } else if self.stamina_delay > 0.0 {
            self.stamina_delay -= ctx.dt;
            if self.stamina_delay <= 0.0 && self.stamina < 0.4 && !self.submerged {
                ctx.events.push(GameEvent::CatchBreath);
            }
        } else {
            self.stamina = (self.stamina + ctx.dt / 3.0).min(1.0);
            self.exhausted &= self.stamina < 0.3;
        }
    }

    fn exertion_step(&mut self, ctx: &Ctx) {
        let dt = ctx.dt;
        let effort = match self.state {
            State::Ground => ((self.speed() - 5.8) / 2.6).clamp(0.0, 1.0) * 0.7,
            State::Climb(_) | State::WallRun(_) | State::Pull(_) => 0.9,
            State::Hang(_) | State::Dive { .. } | State::Swing(_) => 0.7,
            State::Slide(_) | State::Vault(_) | State::Dodge(_) => 0.8,
            State::Attack(_) | State::Plunge { .. } | State::Takedown(_) => 0.8,
            State::Leap(_) | State::Counter(_) | State::Hold(_) => 0.8,
            State::Hurt | State::Floored => 1.0,
            _ => 0.1,
        };
        let rate = if effort > self.exertion { 0.12 } else { 0.07 };
        self.exertion = approach(self.exertion, effort, rate * dt);
    }

    /// Damage that ignores invulnerability (drowning). Returns true when it was fatal.
    pub fn suffer(&mut self, amount: f32, events: &mut Vec<GameEvent>) -> bool {
        self.health = (self.health - amount).max(0.0);
        self.unhurt = 0.0;
        events.push(GameEvent::PlayerHurt {
            pos: self.center(),
            amount,
        });
        self.health == 0.0
    }
}
