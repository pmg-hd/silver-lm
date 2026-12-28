//! What Silver carries: sword and pistols, when they are in her hands, and shooting.

use crate::input::Controls;
use glam::Vec3;
use slm_core::duet::{Mark, duet};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{approach, damp, flat, yaw_forward};
use slm_core::view::{ActorId, CombatStyle, Loadout};

use super::{Ctx, Player, State};
use crate::combat::shots::Bullet;
use crate::combat::{PlayerActs, StrikeKind, aim, tuning as t};
use crate::physics::group;

/// Seconds the sword stays out after its last use.
const SHEATHE: f32 = 4.5;
/// Height of the pistols over the feet of a standing body, as a fraction of it.
const GUN_LINE: f32 = 0.79;

/// Weapons she owns and how far out they are.
#[derive(Clone, Copy, Debug, Default)]
pub struct Arms {
    pub fists: bool,
    pub sword: bool,
    pub pistols: bool,
    /// Seconds the sword remains in her hand.
    ready: f32,
    sword_out: f32,
    pistols_out: f32,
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
            sword_out: self.sword_out,
            pistols_out: self.pistols_out,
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
            hip: 0.0,
            floated: 0.0,
            queued: 0.0,
        }
    }
}

impl Guns {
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
        self.style = CombatStyle::Sword;
        self.style_chosen = false;
        self.combo.next = 0;
    }

    /// Introduce hand combat in the forecourt, but never override a choice by the player.
    pub(crate) fn select_style(&mut self, controls: &mut Controls, brawl: bool) {
        use CombatStyle::{Pistols, Sword, Unarmed};
        if !self.arms.sword {
            self.style = Unarmed;
            return;
        }
        let chosen = if controls.pressed(Buttons::UNARMED) {
            Some(Unarmed)
        } else if controls.pressed(Buttons::SWORD) {
            Some(Sword)
        } else if self.arms.pistols && controls.pressed(Buttons::PISTOLS) {
            Some(Pistols)
        } else if controls.pressed(Buttons::STYLE_NEXT | Buttons::STYLE_PREV) {
            let forward = controls.pressed(Buttons::STYLE_NEXT);
            Some(if !self.arms.pistols {
                if self.style == Sword { Unarmed } else { Sword }
            } else {
                match (self.style, forward) {
                    (Unarmed, true) | (Pistols, false) => Sword,
                    (Sword, true) | (Unarmed, false) => Pistols,
                    (Pistols, true) | (Sword, false) => Unarmed,
                }
            })
        } else {
            None
        };
        self.style_chosen |= chosen.is_some();
        let next = chosen.unwrap_or(if self.style_chosen {
            self.style
        } else if brawl {
            Unarmed
        } else {
            Sword
        });
        if next != self.style {
            self.style = next;
            self.combo.next = 0;
            self.holster();
            if !controls.pressed(Buttons::LIGHT) {
                controls.forget(Buttons::LIGHT);
            }
        }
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
        let selected = self.style == CombatStyle::Pistols;
        let primary = if selected {
            Buttons::FIRE | Buttons::LIGHT
        } else {
            Buttons::FIRE
        };
        if selected {
            ctx.controls.forget(Buttons::LIGHT);
        }
        if self.arms.pistols && ctx.controls.pressed(primary) {
            self.guns.queued = t::ATTACK_BUFFER;
        }
        self.guns.queued = (self.guns.queued - dt).max(0.0);
        let trigger = ctx.controls.held(primary) || self.guns.queued > 0.0;
        let able = self.arms.pistols && self.can_shoot() && !self.is_swallowing();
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
        let was_raised = guns.raised;
        guns.aiming = able && held;
        guns.raised = able && (held || guns.hip > 0.0);
        if self.grounded() {
            self.guns.floated = 0.0;
        }
        if !self.guns.raised {
            self.guns.target = None;
            return;
        }
        if !was_raised {
            ctx.events
                .push(GameEvent::PistolDraw { pos: self.center() });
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
        let steady = self.arms.pistols_out > 0.65;
        if !trigger || self.guns.rest > 0.0 || !steady {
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
        self.guns.queued = 0.0;
        self.guns.rest = t::SHOT_INTERVAL;
        self.guns.spread = (self.guns.spread + 0.16).min(1.0);
    }

    /// Whether her hands can take the sword. Pistols that are only up because they fired a moment ago
    /// make way at once for whoever asks for a cut; aiming on purpose does not.
    pub(super) fn frees_hands(&mut self, ctx: &Ctx) -> bool {
        if self.is_swallowing() || self.guns.aiming {
            return false;
        }
        if self.guns.raised {
            let asked = [Buttons::LIGHT, Buttons::HEAVY, Buttons::INTERACT]
                .into_iter()
                .any(|b| ctx.controls.peek(b, t::ATTACK_BUFFER));
            if !asked {
                return false;
            }
            self.holster();
        }
        true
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

    /// Weapons appear and vanish by themselves.
    pub(super) fn arms_step(&mut self, ctx: &mut Ctx) {
        let dt = ctx.dt;
        let bare = self.style == CombatStyle::Unarmed;
        let using = matches!(
            self.state,
            State::Plunge { .. } | State::Takedown(_) | State::Leap(_) | State::Counter(_)
        ) || matches!(self.state, State::Attack(a) if !a.unarmed)
            || (!bare && matches!(self.state, State::Guard { .. } | State::Deflect));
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
        let threatened = ctx
            .foes
            .iter()
            .any(|f| f.alert && flat(f.center - self.pos).length() < 14.0);
        if self.style != CombatStyle::Sword {
            self.arms.ready = 0.0;
        } else if using || threatened {
            self.arms.ready = SHEATHE;
        } else {
            self.arms.ready = (self.arms.ready - dt).max(0.0);
        }
        let taking =
            matches!(self.state, State::TakeSword) && self.time > super::strike::TAKE_SWORD_GRAB;
        let out = self.arms.sword
            && !self.guns.raised
            && !hands_busy
            && self.drinking.is_none()
            && (using
                || taking
                || self.arms.ready > 0.0 && !matches!(self.state, State::Attack(a) if a.unarmed));
        if using && out && self.arms.sword_out < 0.1 {
            ctx.events.push(GameEvent::SwordDraw { pos: self.center() });
        }
        let speed = if using || bare { 0.05 } else { 0.16 };
        self.arms.sword_out =
            approach(self.arms.sword_out, if out { 1.0 } else { 0.0 }, dt / speed);
        let raised = if self.guns.raised { 1.0 } else { 0.0 };
        self.arms.pistols_out = if matches!(self.state, State::TakePistols) && self.arms.pistols {
            ((2.13 - self.time) / 0.32).clamp(0., 1.)
        } else {
            approach(self.arms.pistols_out, raised, dt / 0.09)
        };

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
