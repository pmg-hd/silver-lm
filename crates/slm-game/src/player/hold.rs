//! What the hand of the bracer does: seizing somebody, throwing him, or firing the hook.
//!
//! The throw is a whirl for two. The duet says how both turn round each other, and ends with her
//! looking after him; the frame of the pair turns on top of it so that he leaves exactly where the
//! player wants him to go. She turns to the side that needs neither a twitch nor two rounds for it.

use std::f32::consts::PI;

use glam::{Quat, Vec3};
use slm_core::duet::{DuetId, DuetRole, Mark, duet};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{flat, smoothstep, wrap_angle, yaw_forward, yaw_of};
use slm_core::view::{ActorId, ActorKind};

use super::{Cancel, Ctx, Player, State, ViewDir};
use crate::combat::aim::{self, Foe};
use crate::combat::{PlayerActs, tuning as t};
use crate::grapple::{HookAction, HookKind, Marker, Target};
use crate::motor::{self, Stance};
use crate::physics::{ColliderKind, group};

/// Extra reach of the hand in a crowd.
const CROWD_REACH: f32 = 0.2;
/// Half angle around the stick, or her front, in which she seizes somebody.
const GRAB_CONE: f32 = 1.1;
/// A ring of the level is meant instead only when the view is right on it, and nobody is closer
/// to her than this.
const RING_CONE: f32 = 0.12;
const RING_GAP: f32 = 1.2;
/// Seconds before the grip in which she waits for him: his flight, a hair less.
const HAUL_LEAD: f32 = t::HAUL_TIME - 0.01;
/// Speed of the reach. A hand that ends farther than this from him closes on nothing.
const REACH_SPEED: f32 = 17.0;
const MISS: f32 = 0.45;
/// The whirl opens where the player points up to this long before the release.
const AIM_UNTIL: f32 = 0.10;
/// Fastest turn of the pair on top of the written one, in radians per second.
const STEER: f32 = 13.0;
/// The turn of a whirl she likes best, in radians: three quarters.
const WHIRL_TURN: f32 = 4.4;
/// Seconds of half a whirl and of a whole one.
const WHIRL: [f32; 2] = [0.24, 0.36];
/// Speeds of a throw at somebody, and of one at nobody: forwards and up.
const THROW_SPEED: [f32; 2] = [9.0, 14.0];
const THROW_FREE: Vec3 = Vec3::new(0.0, 3.0, 11.0);
/// Whoever, or whatever, is this close to the aim is meant.
const THROW_CONE: f32 = 0.30;
const THROW_RANGE: f32 = 7.0;

/// What she asks of the enemy in her hands. `combat::resolve::beam` carries it out in the same
/// step; she never changes an enemy herself.
#[derive(Clone, Copy, Debug)]
pub enum Grip {
    /// A takedown begins: he stands still, looking there.
    Seize { id: ActorId, facing: Vec3 },
    /// He is half of a duet. Asked anew in every step: whoever is forgotten falls out of it.
    Hold {
        id: ActorId,
        duet: DuetId,
        anchor: Vec3,
        yaw: f32,
        clock: f32,
    },
    /// Let go. `serial` tells one throw from the next.
    Hurl {
        id: ActorId,
        velocity: Vec3,
        serial: u32,
    },
}

/// Somebody in her hands, from the reach to the end of the throw.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub foe: ActorId,
    pub duet: DuetId,
    /// Frame of the pair.
    pub anchor: Vec3,
    pub yaw: f32,
    /// Authored seconds. Negative while she waits for somebody on the beam.
    pub clock: f32,
    /// Where he will land who comes on the beam.
    arrives: Option<Vec3>,
    /// How far her heading was from the written one when she began. It fades during the reach.
    twist: f32,
    /// Heading of the frame at the grip.
    start: f32,
}

impl Hold {
    /// Between grip and release: he is hers, and nobody touches her.
    pub fn holding(&self) -> bool {
        let duet = duet(self.duet);
        (duet.mark(Mark::Grip)..duet.mark(Mark::Release)).contains(&self.clock)
    }

    /// He has left her hands.
    pub fn over(&self) -> bool {
        self.clock >= duet(self.duet).mark(Mark::Release)
    }
}

/// What the grapple button does right now. The marker on the HUD comes from the same answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FAct {
    /// Throws whoever she holds.
    Release,
    PullShield(ActorId),
    Grab(ActorId),
    /// Pulls herself to somebody too heavy to be moved.
    Spring(ActorId),
    Hook(Target),
    Nothing,
}

/// In M1 nobody heavy is close enough for a spring: he is hooked as before from where the beam
/// works, and shrugs her off when he is closer.
pub fn f_act(player: &Player, foes: &[Foe], marker: Option<&Marker>, view: ViewDir) -> FAct {
    if let State::Hold(_) = player.state {
        return FAct::Release;
    }
    let marker = marker.filter(|m| m.ready >= 1.0);
    if let Some(Marker { hook, .. }) = marker
        && let Target::Foe(id) = hook.target
        && hook.kind == HookKind::Foe(HookAction::Yank)
        && foes
            .iter()
            .any(|f| f.id == id && f.kind == ActorKind::Warden)
    {
        return FAct::PullShield(id);
    }
    let near = |f: &&Foe| f.gap(player.pos) < RING_GAP && !f.unaware;
    let ring = marker.is_some_and(|m| {
        let off = (m.hook.position - view.eye).angle_between(view.forward);
        matches!(m.hook.kind, HookKind::Level(_)) && off < RING_CONE
    }) && !foes.iter().any(|f| near(&f));
    if !ring && let Some(foe) = in_reach(player, foes) {
        return FAct::Grab(foe.id);
    }
    marker.map_or(FAct::Nothing, |m| FAct::Hook(m.hook.target))
}

/// Whoever her hand would close around.
fn in_reach<'a>(player: &Player, foes: &'a [Foe]) -> Option<&'a Foe> {
    if !player.grounded() || player.depth > 0.5 {
        return None;
    }
    let steered = player.points.length() > aim::STEERED;
    let ahead = if steered {
        player.points
    } else {
        player.facing()
    };
    let reach = t::GRAB_RANGE + if player.crowded { CROWD_REACH } else { 0.0 };
    foes.iter()
        // Whoever knows nothing of her belongs to the takedown.
        .filter(|f| f.light && f.alert && !f.unaware && !f.flying && !f.floored)
        .filter(|f| !player.walled.contains(&f.id))
        .filter(|f| (f.feet.y - player.pos.y).abs() < 0.9 && f.gap(player.pos) <= reach)
        .filter_map(|f| {
            let off = f.toward(player.pos).angle_between(ahead);
            (off <= GRAB_CONE).then_some((off + 0.25 * f.gap(player.pos), f))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, f)| f)
}

/// From one body of a pair to the other.
pub(super) fn toward(frame: f32) -> Vec3 {
    yaw_forward(frame)
}

impl Player {
    /// Seizes whoever [`f_act`] says. Consumes the press only if it does, and then clears
    /// `grapple.pending` too, or the hook would fire after the throw.
    pub(super) fn try_hold(&mut self, ctx: &mut Ctx) -> bool {
        if !self.cancels().contains(Cancel::GRAPPLE) || matches!(self.state, State::Hold(_)) {
            return false;
        }
        let marker = self.grapple.marker;
        let FAct::Grab(id) = f_act(self, ctx.foes, marker.as_ref(), ctx.view) else {
            return false;
        };
        let Some(foe) = ctx.foes.iter().find(|f| f.id == id).copied() else {
            return false;
        };
        ctx.controls.take_within(Buttons::GRAPPLE, 0.25);
        self.start_hold(ctx, id, foe.feet, None);
        true
    }

    /// Finds out who stands behind a column, for the marker as much as for the hand.
    pub(super) fn look_for_walls(&mut self, ctx: &Ctx) {
        let center = self.center();
        self.walled.clear();
        let near = ctx.foes.iter().filter(|f| f.gap(self.pos) < 3.5);
        let hidden = near.filter(|f| !ctx.physics.clear(center, f.center, group::OPAQUE));
        self.walled.extend(hidden.map(|f| f.id));
    }

    /// The beam has pulled somebody off his feet and the button is still down: he arrives in her
    /// hands.
    pub(super) fn await_hold(&mut self, ctx: &mut Ctx, foe: &Foe) {
        let away = flat(foe.feet - self.pos).normalize_or(self.facing());
        let arrives = self.pos + away * t::HAULED_TO;
        self.start_hold(ctx, foe.id, arrives, Some(arrives));
    }

    fn start_hold(&mut self, ctx: &mut Ctx, foe: ActorId, at: Vec3, arrives: Option<Vec3>) {
        self.grapple.pending = false;
        self.holster();
        self.stance = Stance::STAND;
        ctx.controls.stand_up();
        self.combo.riposte = 0.0;
        self.combo.next = 0;
        let yaw = yaw_of(flat(at - self.pos).normalize_or(self.facing()));
        let id = self.whirl_side(ctx, at, yaw);
        let duet = duet(id);
        let clock = arrives.map_or(0.0, |_| duet.mark(Mark::Grip) - HAUL_LEAD);
        let (_, first) = duet.root(DuetRole::Lead, 0.0);
        self.enter(State::Hold(Hold {
            foe,
            duet: id,
            anchor: self.pos,
            yaw,
            clock,
            arrives,
            twist: wrap_angle(self.yaw - yaw - first),
            start: yaw,
        }));
    }

    /// Where he is to go: the stick now, or else the view.
    fn throw_aim(&self, ctx: &Ctx) -> Vec3 {
        let wish = ctx.controls.wish;
        let ahead = if wish.length() > aim::STEERED {
            wish
        } else {
            flat(ctx.view.forward)
        };
        ahead.normalize_or(self.facing())
    }

    /// To the left or to the right: where the turn is neither too short nor too long, unless
    /// there is a wall on that side.
    fn whirl_side(&self, ctx: &Ctx, at: Vec3, yaw: f32) -> DuetId {
        let aim = yaw_of(self.throw_aim(ctx));
        let cost = |id: &DuetId| {
            let duet = duet(*id);
            let (grip, release) = (duet.mark(Mark::Grip), duet.mark(Mark::Release));
            let extra = extra_turn(*id, yaw, aim);
            let (his, _) = duet.root(DuetRole::Partner, grip);
            let anchor = at - Quat::from_rotation_y(yaw) * his;
            let blocked = (1..=8).filter(|i| {
                let k = *i as f32 / 8.0;
                let clock = grip + (release - grip) * k;
                let (feet, _) = duet.place(DuetRole::Partner, clock, anchor, yaw + extra * k);
                !motor::fits(ctx.physics, Stance::STAND, feet, group::WALKABLE)
            });
            let (_, turn) = duet.root(DuetRole::Lead, release);
            blocked.count() as f32 + ((turn + extra).abs() - WHIRL_TURN).abs()
        };
        [DuetId::ThrowWhirl, DuetId::ThrowWhirlMirrored]
            .into_iter()
            .min_by(|a, b| cost(a).total_cmp(&cost(b)))
            .unwrap_or(DuetId::ThrowWhirl)
    }

    pub(super) fn hold_step(&mut self, ctx: &mut Ctx, mut hold: Hold) {
        ctx.controls.keep(self.time);
        if self.try_actions(ctx) {
            return;
        }
        let duet = duet(hold.duet);
        let (grip, release) = (duet.mark(Mark::Grip), duet.mark(Mark::Release));
        let before = hold.clock;
        if before < grip {
            return self.reach(ctx, hold);
        }
        hold.clock += ctx.dt * self.whirl_rate(&hold);
        if before < release {
            self.steer_whirl(ctx, &mut hold, release);
            // He never goes through a wall: the pair moves away from it as one.
            let (his, _) = duet.place(DuetRole::Partner, hold.clock, hold.anchor, hold.yaw);
            let out = motor::unstick(ctx.physics, Stance::STAND, his, group::WALKABLE) - his;
            hold.anchor += flat(out).clamp_length_max(0.25);
        }
        self.follow_duet(ctx, &mut hold, 0.0);
        if hold.clock < release {
            self.grabbed = Some(hold.grip());
        } else if before < release {
            self.let_go(ctx, &hold);
        }
        self.state = State::Hold(hold);
        let moving = ctx.controls.wish.length() > aim::STEERED && self.cancels() == Cancel::all();
        if hold.clock >= duet.length || moving {
            self.resume();
        }
    }

    /// Her feet and her heading are where the duet has them. `twist` is what is left of the heading
    /// she came with.
    fn follow_duet(&mut self, ctx: &mut Ctx, hold: &mut Hold, twist: f32) {
        let duet = duet(hold.duet);
        let (feet, heading) = duet.place(DuetRole::Lead, hold.clock, hold.anchor, hold.yaw);
        self.glide_to(ctx, feet);
        hold.anchor.y = self.pos.y;
        self.yaw = wrap_angle(heading + twist);
    }

    /// Up to the grip: she steps to him, or waits for him to arrive. She can be hit.
    fn reach(&mut self, ctx: &mut Ctx, mut hold: Hold) {
        let dt = ctx.dt;
        let duet = duet(hold.duet);
        let grip = duet.mark(Mark::Grip);
        let left = grip - hold.clock;
        let Some(foe) = ctx.foes.iter().find(|f| f.id == hold.foe).copied() else {
            // Dead, or somebody else's: the hand closes on nothing.
            return self.resume();
        };
        hold.clock += dt;
        let at = match hold.arrives {
            // Still on his way: she stays a hair before the grip until he is here.
            Some(at) if foe.flying => {
                hold.clock = hold.clock.min(grip - 1e-3);
                at
            }
            _ => {
                hold.arrives = None;
                foe.feet
            }
        };
        if foe.flying && hold.arrives.is_none() {
            return self.resume();
        }
        if flat(at - self.pos).length() > 0.3 {
            hold.yaw = yaw_of(at - self.pos);
        }
        // The frame is laid so that he already stands where the duet has him at the grip.
        let (his, _) = duet.root(DuetRole::Partner, grip);
        hold.anchor = (at - Quat::from_rotation_y(hold.yaw) * his).with_y(self.pos.y);
        let way = flat(hold.anchor - self.pos);
        let share = (dt / left.max(dt)).min(1.0);
        // Slow only while there is time: the first step is seen at once.
        let step = (way * share).clamp_length_max(REACH_SPEED * dt);
        self.glide_to(ctx, self.pos + step);
        let (_, first) = duet.root(DuetRole::Lead, hold.clock);
        let fade = 1.0 - smoothstep(0.0, grip * 0.8, hold.clock);
        self.yaw = wrap_angle(hold.yaw + first + hold.twist * fade);
        if hold.clock >= grip {
            if flat(hold.anchor - self.pos).length() > MISS {
                return self.resume();
            }
            hold.clock = grip;
            hold.start = hold.yaw;
            *ctx.acts |= PlayerActs::GRAB;
            ctx.events.push(GameEvent::Seize { pos: foe.center });
            self.grabbed = Some(hold.grip());
        }
        self.state = State::Hold(hold);
    }

    /// How fast the clock runs: a longer whirl takes a little longer.
    fn whirl_rate(&self, hold: &Hold) -> f32 {
        let duet = duet(hold.duet);
        let (past, release) = (duet.mark(Mark::Past), duet.mark(Mark::Release));
        if !(past..release).contains(&hold.clock) {
            return 1.0;
        }
        let (_, turn) = duet.root(DuetRole::Lead, release);
        let whole = (turn + hold.yaw - hold.start).abs();
        let k = ((whole - PI) / PI).clamp(0.0, 1.0);
        (release - past) / (WHIRL[0] + (WHIRL[1] - WHIRL[0]) * k)
    }

    /// Turns the frame so that the whirl opens towards the aim.
    fn steer_whirl(&self, ctx: &Ctx, hold: &mut Hold, release: f32) {
        let left = release - AIM_UNTIL - hold.clock;
        if left <= 0.0 {
            return;
        }
        let aim = yaw_of(self.throw_aim(ctx));
        let off = extra_turn(hold.duet, hold.yaw, aim);
        let step = off * (ctx.dt / left).min(1.0);
        hold.yaw += step.clamp(-STEER * ctx.dt, STEER * ctx.dt);
    }

    fn let_go(&mut self, ctx: &mut Ctx, hold: &Hold) {
        let duet = duet(hold.duet);
        let release = duet.mark(Mark::Release);
        let (his, _) = duet.place(DuetRole::Partner, release, hold.anchor, hold.yaw);
        // The last correction is the hand's.
        let open = hold.yaw + opens(hold.duet);
        let off = wrap_angle(yaw_of(self.throw_aim(ctx)) - open);
        let dir = yaw_forward(open + off.clamp(-0.4, 0.4));
        let velocity = self.throw_velocity(ctx, his, dir);
        self.combo.serial += 1;
        self.flow.remember(hold.foe);
        self.flow.link();
        *ctx.acts |= PlayerActs::THROW | PlayerActs::CHAIN;
        self.grabbed = Some(Grip::Hurl {
            id: hold.foe,
            velocity,
            serial: self.combo.serial,
        });
        ctx.events.push(GameEvent::Throw {
            pos: his + Vec3::Y,
            velocity,
        });
    }

    /// Velocity of a body that leaves her hand at `from` towards `dir`: at somebody close to the
    /// aim, or else a crate, or else a wall, or else just away.
    fn throw_velocity(&self, ctx: &Ctx, from: Vec3, dir: Vec3) -> Vec3 {
        let foes = ctx
            .foes
            .iter()
            .filter(|f| f.kind != ActorKind::Drone && !f.unaware && f.level_with(from))
            .filter_map(|f| {
                let to = flat(f.feet - from);
                let off = to.angle_between(dir);
                let near = (0.6..THROW_RANGE).contains(&to.length()) && off < THROW_CONE;
                // He goes on walking while the other one flies.
                let ahead = flat(f.velocity) * (to.length() / THROW_SPEED[1]);
                near.then_some((off + 0.04 * to.length(), f.feet + ahead + Vec3::Y * 0.4))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, at)| at);
        let crates = || {
            let eye = from + Vec3::Y * 0.6;
            [0.0, 0.1, -0.1, 0.2, -0.2, 0.3, -0.3]
                .into_iter()
                .find_map(|turn| {
                    let dir = Quat::from_rotation_y(turn) * dir;
                    let hit = ctx.physics.ray(eye, dir, THROW_RANGE, group::OPAQUE)?;
                    let loose = ctx.physics.info(hit.collider).kind == ColliderKind::Entity;
                    loose.then_some(hit.point - Vec3::Y * 0.5)
                })
        };
        let wall = || {
            let eye = from + Vec3::Y * 0.9;
            let hit = ctx.physics.ray(eye, dir, THROW_RANGE, group::OPAQUE)?;
            (hit.normal.y.abs() < 0.35).then_some(hit.point - Vec3::Y * 0.3)
        };
        let Some(at) = foes.or_else(crates).or_else(wall) else {
            return dir * THROW_FREE.z + Vec3::Y * THROW_FREE.y;
        };
        let way = flat(at - from);
        let distance = way.length().max(0.1);
        let speed = (distance / 0.45).clamp(THROW_SPEED[0], THROW_SPEED[1]);
        let seconds = distance / speed;
        let rise = (at.y - from.y) / seconds + 0.5 * t::THROWN_GRAVITY * seconds;
        way / distance * speed + Vec3::Y * rise.clamp(0.5, 7.0)
    }

    /// One step to `feet` along the floor for moves whose way is written: walls still count,
    /// bodies do not.
    pub(super) fn glide_to(&mut self, ctx: &Ctx, feet: Vec3) {
        let before = self.pos;
        let out = motor::slide(
            ctx.physics,
            self.stance,
            self.pos,
            flat(feet - self.pos),
            true,
            group::WALKABLE,
        );
        match motor::probe(ctx.physics, self.stance, out.feet, 0.6, group::WALKABLE) {
            Some(ground) if ground.walkable() => {
                self.pos = out.feet.with_y(ground.height);
                self.ground = Some(ground);
            }
            // Not over an edge.
            _ => {}
        }
        self.vel = flat(self.pos - before) / ctx.dt;
    }
}

impl Hold {
    fn grip(&self) -> Grip {
        Grip::Hold {
            id: self.foe,
            duet: self.duet,
            anchor: self.anchor,
            yaw: self.yaw,
            clock: self.clock,
        }
    }
}

/// Where he leaves to, in the pair frame: what she looks at when it is over.
fn opens(id: DuetId) -> f32 {
    let duet = duet(id);
    duet.root(DuetRole::Lead, duet.length).1
}

/// What the frame has to turn on top of the written whirl so that it opens towards `aim`.
fn extra_turn(id: DuetId, yaw: f32, aim: f32) -> f32 {
    wrap_angle(aim - opens(id) - yaw)
}
