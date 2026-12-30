//! What Silver carries: sword and pistols, when they are in her hands, and shooting.

use crate::input::Controls;
use glam::Vec3;
use slm_core::duet::{Mark, duet};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{approach, damp, yaw_forward};
use slm_core::ui_model::PISTOL_CAPACITY;
use slm_core::view::{ActorId, CombatStyle, Loadout, SwitchAttack};

use super::{Ctx, Player, State};
use crate::combat::shots::Bullet;
use crate::combat::{PlayerActs, StrikeKind, aim, tuning as t};
use crate::physics::group;

/// Time per weapon. A deliberate swap passes through both holsters. An immediate
/// attack fits both reaches inside its wind-up, without a lockout on the input.
const DRAW: f32 = 0.22;
const SWAP: f32 = 0.16;
const QUICK_DRAW: f32 = 0.05;
/// Seconds after a toggle in which a primary attack can use its special motion.
const FOLLOW_UP_WINDOW: f32 = 0.38;
/// Height of the pistols over the feet of a standing body, as a fraction of it.
const GUN_LINE: f32 = 0.79;

/// Weapons she owns and how far out they are.
#[derive(Clone, Copy, Debug, Default)]
pub struct Arms {
    pub fists: bool,
    pub sword: bool,
    pub pistols: bool,
    /// One continuous track: -1 both pistols, 0 hands free, +1 sword.
    /// Reversing a draw retraces the same path, even halfway through a swap.
    draw: f32,
    /// Limited opportunity for an offensive follow-up, consumed by one press.
    pub(super) follow_up: Option<SwitchAttack>,
    remaining: f32,
    charge: f32,
    trail: f32,
}

impl Arms {
    /// Everything from the altar.
    pub fn all() -> Self {
        Self {
            fists: true,
            sword: true,
            pistols: true,
            ..Self::default()
        }
    }

    pub(super) fn view(&self) -> Loadout {
        Loadout {
            unarmed: false,
            has_sword: self.sword,
            has_pistols: self.pistols,
            sword_out: self.draw.max(0.0),
            pistols_out: (-self.draw).max(0.0),
            blade_charge: self.charge,
            blade_trail: self.trail,
            shield: false,
            disarmed: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Guns {
    /// The player holds the aim button: over the shoulder view.
    pub aiming: bool,
    /// In both hands, pointing somewhere: aiming, or firing from the hip.
    pub raised: bool,
    /// Enemy the soft aim chose and the point of it that is aimed at.
    pub target: Option<(ActorId, Vec3)>,
    /// World point both pistols aim at.
    pub point: Vec3,
    /// 0..1, opens the reticle after every shot.
    pub spread: f32,
    dir: Vec3,
    recoil: [f32; 2],
    left: bool,
    rest: f32,
    pub rounds: u8,
    reload_left: f32,
    hip: f32,
    /// Seconds of this flight spent floating behind the pistols.
    floated: f32,
    /// A quick tap must survive drawing the pistols or recovering from a cut.
    queued: f32,
}

impl Default for Guns {
    fn default() -> Self {
        Self {
            aiming: false,
            raised: false,
            target: None,
            point: Vec3::ZERO,
            spread: 0.0,
            dir: Vec3::NEG_Z,
            recoil: [10.0; 2],
            left: false,
            rest: 0.0,
            rounds: PISTOL_CAPACITY,
            reload_left: 0.0,
            hip: 0.0,
            floated: 0.0,
            queued: 0.0,
        }
    }
}

impl Guns {
    pub fn reload(&self) -> Option<f32> {
        (self.reload_left > 0.0).then_some(1.0 - self.reload_left / t::RELOAD_TIME)
    }

    fn reload_step(&mut self, dt: f32, manual: bool) {
        if self.reload_left > 0.0 {
            self.reload_left = (self.reload_left - dt).max(0.0);
            if self.reload_left == 0.0 {
                self.rounds = PISTOL_CAPACITY;
                self.left = false;
            }
        } else if self.rounds == 0 || (manual && self.rounds < PISTOL_CAPACITY) {
            self.reload_left = t::RELOAD_TIME;
            self.queued = 0.0;
        }
    }

    pub(super) fn aim(&self) -> Option<Vec3> {
        self.raised.then_some(self.dir)
    }

    pub(super) fn recoil(&self) -> [f32; 2] {
        self.recoil
    }

    pub(super) fn direction(&self) -> Vec3 {
        self.dir
    }
}

impl Player {
    pub(crate) fn equip_sword(&mut self) {
        self.arms.fists = true;
        self.arms.sword = true;
        self.combo.next = 0;
    }

    pub(crate) fn stow_weapons(&mut self) {
        self.style = CombatStyle::Unarmed;
        self.arms.follow_up = None;
        self.guns.reload_left = 0.;
        self.holster();
    }

    /// Each edge either selects its weapon directly or puts it away.
    pub(crate) fn select_style(&mut self, controls: &mut Controls) {
        use CombatStyle::{Pistols, Sword, Unarmed};
        let requested = if self.arms.sword && controls.pressed(Buttons::SWORD) {
            Sword
        } else if self.arms.pistols && controls.pressed(Buttons::PISTOLS) {
            Pistols
        } else {
            return;
        };
        let next = if self.style == requested {
            Unarmed
        } else {
            requested
        };
        self.arms.follow_up = match (self.style, next) {
            (Unarmed, Sword) => Some(SwitchAttack::RisingSlash),
            (Sword, Unarmed) => Some(SwitchAttack::SpinKick),
            (Unarmed, Pistols) => Some(SwitchAttack::Backflip),
            (Pistols, Sword) => Some(SwitchAttack::LungeSlash),
            _ => None,
        };
        self.arms.remaining = FOLLOW_UP_WINDOW;
        self.style = next;
        if !controls.pressed(Buttons::AIM) {
            controls.forget(Buttons::AIM);
        }
        // Putting the pair away never grants a free refill.
        self.guns.reload_left = 0.0;
        self.holster();
        // Keep attacks pressed together with the toggle, discard old buffered inputs.
        for button in [Buttons::LIGHT, Buttons::HEAVY] {
            if !controls.pressed(button) {
                controls.forget(button);
            }
        }
    }

    /// A blow already under way keeps the weapon it started with, even after
    /// the HUD and buffered actions have moved on to the next style.
    pub(crate) fn using_sword(&self) -> bool {
        self.arms.sword
            && match self.state {
                State::Attack(a) => !a.unarmed,
                State::Leap(leap) => leap.sword,
                State::Counter(c) => c.sword,
                State::Plunge { .. } | State::Takedown(_) => true,
                _ => self.style == CombatStyle::Sword,
            }
    }

    fn in_combat(&self, ctx: &Ctx) -> bool {
        ctx.foes.iter().any(|f| f.alert && f.gap(self.pos) < 10.0)
    }

    pub(super) fn take_follow_up(&mut self, ctx: &Ctx) -> Option<SwitchAttack> {
        let action = self.arms.follow_up.take()?;
        (self.grounded() && self.in_combat(ctx)).then_some(action)
    }

    /// Whether the hands are free to hold pistols.
    fn can_shoot(&self) -> bool {
        match self.state {
            State::Ground
            | State::Crouch
            | State::Land { .. }
            | State::Air(_)
            | State::Slide(_)
            | State::Deflect => true,
            State::Roll { .. } | State::Dodge(_) => self.time > 0.2,
            State::Attack(a) => self.time > a.cut.contact + t::CUT_WINDOW,
            _ => false,
        }
    }

    /// Raises, aims and fires. Runs before the move of the step, which reads the result.
    pub(super) fn guns_step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt;
        let held = ctx.controls.held(Buttons::AIM);
        let selected = self.arms.pistols && self.style == CombatStyle::Pistols;
        let primary = Buttons::FIRE | Buttons::LIGHT;
        let defending = ctx.controls.pressed(Buttons::DODGE | Buttons::PARRY);
        let able = selected && self.can_shoot() && !self.is_swallowing() && !defending;
        if defending {
            self.arms.follow_up = None;
            self.holster();
        }
        if selected {
            ctx.controls.forget(Buttons::LIGHT);
            if able && self.arms.draw < -0.90 {
                let before = self.guns.reload_left;
                self.guns.reload_step(dt, ctx.controls.take(Buttons::HEAVY));
                // The two latch clicks coincide with the staggered wrist motions.
                let seat = t::RELOAD_TIME * 0.62;
                if before > seat && self.guns.reload_left <= seat {
                    ctx.events.push(GameEvent::PistolReload { pos: self.center() });
                }
            }
            if ctx.controls.pressed(primary) && !defending {
                // A shot may have to wait for the contact of the previous swing
                // and the subsequent exchange of weapons.
                self.guns.queued = t::ATTACK_BUFFER + 2.0 * QUICK_DRAW;
            }
            if held {
                self.arms.follow_up = None;
            }
            if able
                && self.guns.queued > 0.0
                && self.take_follow_up(ctx) == Some(SwitchAttack::Backflip)
            {
                self.try_backflip(ctx);
            }
        }
        // Bring the barrels onto the target just before the release on descent.
        let flip = if self.backflipping() {
            self.time / super::air::FLIP_TIME
        } else {
            1.0
        };
        let finishing_cut = matches!(self.state, State::Attack(_)) && !self.can_shoot();
        if !finishing_cut && flip >= 0.73 {
            self.guns.queued = (self.guns.queued - dt).max(0.0);
        }
        let trigger = selected && (ctx.controls.held(primary) || self.guns.queued > 0.0);
        let able = able && flip >= 0.62;
        let guns = &mut self.guns;
        for recoil in &mut guns.recoil {
            *recoil += dt;
        }
        guns.rest = (guns.rest - dt).max(0.0);
        guns.spread = damp(guns.spread, 0.0, 5.0, dt);
        guns.hip = if trigger {
            t::HIP_TIME
        } else {
            (guns.hip - dt).max(0.0)
        };
        guns.aiming = able && held;
        guns.raised = able && (held || guns.hip > 0.0);
        if self.grounded() {
            self.guns.floated = 0.0;
        }
        if !self.guns.raised {
            self.guns.target = None;
            return;
        }
        if self.guns.aiming {
            *ctx.acts |= PlayerActs::AIM;
        }

        let chest = self.pos + Vec3::Y * self.stance.height * GUN_LINE;
        let current = self.guns.target.map(|(id, _)| id);
        let chosen = aim::for_pistols(ctx.foes, ctx.view, current, !self.guns.aiming, |p| {
            ctx.physics.clear(chest, p, group::OPAQUE)
        });
        let point = match chosen {
            Some((_, point)) => point,
            None => {
                // Start the ray level with her: whatever is behind her back is not a target.
                let forward = ctx.view.forward;
                let skip = (chest - ctx.view.eye).dot(forward).max(0.0);
                let from = ctx.view.eye + forward * skip;
                let hit = ctx.physics.ray(from, forward, t::SHOT_RANGE, group::OPAQUE);
                hit.map_or(from + forward * t::SHOT_RANGE, |h| h.point)
            }
        };
        self.guns.target = chosen.map(|(foe, point)| (foe.id, point));
        self.guns.point = point;
        self.guns.dir = (point - chest).normalize_or(self.facing());

        // Pistols that are still coming up do not fire.
        let steady = self.arms.draw < -0.90;
        if !trigger
            || self.guns.reload_left > 0.0
            || self.guns.rounds == 0
            || self.guns.rest > 0.0
            || !steady
            || flip < 0.73
        {
            return;
        }
        let left = self.guns.left;
        let side =
            yaw_forward(self.yaw + if left { 1.0 } else { -1.0 } * std::f32::consts::FRAC_PI_2);
        let muzzle = chest + side * 0.15 + self.guns.dir * 0.62;
        let lead = chosen.map_or(Vec3::ZERO, |(foe, _)| {
            foe.velocity * (point.distance(muzzle) / t::SHOT_SPEED)
        });
        let dir = (point + lead - muzzle).normalize_or(self.guns.dir);
        let target = self.guns.target.map(|(id, _)| id);
        self.shots.push(Bullet::from_silver(muzzle, dir, target));
        ctx.events.push(GameEvent::PistolShot {
            muzzle,
            dir,
            left_hand: left,
        });
        *ctx.acts |= PlayerActs::SHOOT;
        self.guns.recoil[usize::from(!left)] = 0.0;
        self.guns.left = !left;
        self.guns.rounds -= 1;
        if self.guns.rounds == 0 {
            self.guns.reload_left = t::RELOAD_TIME;
        }
        self.guns.queued = 0.0;
        self.guns.rest = t::SHOT_INTERVAL;
        self.guns.spread = (self.guns.spread + 0.16).min(1.0);
    }

    /// Lowers the pistols at once.
    pub(super) fn holster(&mut self) {
        self.guns.queued = 0.0;
        self.guns.hip = 0.0;
        self.guns.raised = false;
        self.guns.aiming = false;
        self.guns.target = None;
    }

    /// Gravity in the air: shooting holds her up for a moment.
    pub(super) fn float_factor(&mut self, dt: f32) -> f32 {
        if !self.guns.raised || self.vel.y > 1.0 || self.guns.floated > t::AIR_AIM_TIME {
            return 1.0;
        }
        self.guns.floated += dt;
        // Whatever fall she brought is caught first.
        if self.vel.y < -2.0 {
            self.vel.y = damp(self.vel.y, -1.0, 9.0, dt);
        }
        t::AIR_AIM_GRAVITY
    }

    /// A selected weapon stays out between encounters. Traversal temporarily
    /// frees the hands without changing the choice.
    pub(super) fn arms_step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt;
        self.arms.remaining = (self.arms.remaining - dt).max(0.0);
        if self.arms.remaining <= 0.0 {
            self.arms.follow_up = None;
        }
        let striking = matches!(
            self.state,
            State::Attack(_)
                | State::Plunge { .. }
                | State::Takedown(_)
                | State::Leap(_)
                | State::Counter(_)
                | State::Guard { .. }
                | State::Deflect
        );
        let hands_busy = matches!(
            self.state,
            State::Swim
                | State::Dive { .. }
                | State::Hang(_)
                | State::Climb(_)
                | State::Swing(_)
                | State::Zip(_)
                | State::Pull(_)
        ) || matches!(self.state, State::Hold(h) if !h.over());
        let taking = matches!(self.state, State::TakeSword | State::TakePistols);
        let out = self.using_sword() && !hands_busy && self.drinking.is_none();
        let target = if taking || hands_busy || self.drinking.is_some() {
            0.0
        } else if out {
            1.0
        } else if !striking && self.style == CombatStyle::Pistols && self.arms.pistols {
            -1.0
        } else {
            0.0
        };
        let before = self.arms.draw;
        let seconds = if striking || self.guns.raised {
            QUICK_DRAW
        } else if target * before < 0.0 || self.in_combat(ctx) {
            SWAP
        } else {
            DRAW
        };
        self.arms.draw = match self.state {
            // Pickup poses and sounds follow the authored grab, independent of selection.
            State::TakeSword if self.arms.sword => approach(before, 1.0, dt / 0.16),
            State::TakePistols if self.arms.pistols => -((2.13 - self.time) / 0.32).clamp(0., 1.),
            _ => approach(before, target, dt / seconds),
        };
        if !taking {
            if before <= 0.0 && self.arms.draw > 0.0 {
                ctx.events.push(GameEvent::SwordDraw { pos: self.center() });
            } else if before >= 0.0 && self.arms.draw < 0.0 {
                ctx.events
                    .push(GameEvent::PistolDraw { pos: self.center() });
            }
        }

        let cutting = match self.state {
            State::Attack(a) if a.charge > 0.0 && a.charge < t::SWORD_CHARGE => false,
            State::Attack(a) => (a.cut.contact - 0.09..a.cut.contact + 0.13).contains(&self.time),
            State::Plunge { landed } => !landed && self.time > t::PLUNGE_HANG,
            State::Takedown(_) => {
                let k = self.time / t::TAKEDOWN_TIME;
                (t::TAKEDOWN_CONTACT - 0.12..t::TAKEDOWN_CONTACT + 0.06).contains(&k)
            }
            State::Leap(leap) => {
                (leap.contact() - 0.10..leap.contact() + 0.12).contains(&self.time)
            }
            State::Counter(c) => {
                let answer = duet(c.duet).mark(Mark::Answer);
                (answer - 0.10..answer + 0.10).contains(&c.clock)
            }
            _ => false,
        };
        self.arms.trail = if cutting && out { 1.0 } else { 0.0 };
        let strong = match self.state {
            State::Attack(a) => {
                a.bonus > 1.0 || matches!(a.kind, StrikeKind::Launcher | StrikeKind::Light(3))
            }
            State::Leap(leap) => leap.bonus > 1.0,
            _ => false,
        };
        let glow = if strong
            || matches!(
                self.state,
                State::Plunge { .. } | State::Deflect | State::Counter(_)
            ) {
            1.0
        } else if let State::Attack(a) = self.state
            && a.charge > 0.0
        {
            a.charge / t::SWORD_CHARGE
        } else if self.combo.riposte > 0.0 {
            0.7
        } else {
            0.0
        };
        self.arms.charge = damp(self.arms.charge, glow, 12.0, dt);
    }
}
