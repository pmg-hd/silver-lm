//! Checks that what was written by hand for two bodies fits both of them, at any rate of frames.
//!
//! They find errors and not beauty: whoever writes a move also looks at it with `pose_sheet`. Run
//! with `--nocapture` for the numbers behind every limit.

use std::sync::OnceLock;

use glam::{Mat4, Quat, Vec3};
use slm_core::duet::{Duet, DuetId, DuetRole, Mark, SoloId, duet, solo};
use slm_core::settings::PhysicsRate;
use slm_core::view::{ActorKind, ActorView, DuetView, LeapStyle, Motion, Side};

use crate::animator::{AnimEnv, Animator};
use crate::asset::CharacterAsset;
use crate::ik::hand_with_palm;
use crate::skeleton::{LEFT, RIGHT};
use crate::testing;

const ROLES: [DuetRole; 2] = [DuetRole::Lead, DuetRole::Partner];
const RATES: [f32; 4] = [120.0, 30.0, 60.0, 144.0];

#[test]
fn duets_only_name_joints_that_exist() {
    let asset = testing::character();
    let exists = |name: &str| asset.skeleton.find(name).is_some();
    for id in DuetId::ALL {
        let duet = duet(id);
        for role in ROLES {
            for (name, _) in duet.posture(role, 0.0).joints {
                assert!(exists(name), "{id:?} turns {name}");
            }
            for i in 0..=100 {
                for contact in duet.contacts(role, duet.length * i as f32 / 100.0) {
                    assert!(exists(&contact.on.1), "{id:?} holds {}", contact.on.1);
                }
            }
        }
    }
}

/// The shipped characters: proportions decide whether a hand reaches.
fn model(kind: ActorKind) -> &'static CharacterAsset {
    static MODELS: [OnceLock<CharacterAsset>; 2] = [const { OnceLock::new() }; 2];
    let (slot, file) = match kind {
        ActorKind::Silver => (0, "models/silver.glb"),
        _ => (1, "models/trooper.glb"),
    };
    MODELS[slot].get_or_init(|| CharacterAsset::load(file).unwrap())
}

struct Dancer {
    asset: &'static CharacterAsset,
    animator: Animator,
    actor: ActorView,
}

impl Dancer {
    fn new(kind: ActorKind) -> Self {
        let asset = model(kind);
        let mut actor = testing::actor(kind);
        actor.id = if kind == ActorKind::Silver { 1 } else { 2 };
        Self {
            asset,
            animator: Animator::new(asset, testing::library()),
            actor,
        }
    }

    fn step(&mut self, partner: Option<&Dancer>, time: f32, dt: f32) {
        let find = |name: &str| partner?.joint(name);
        let env = AnimEnv {
            wind: Vec3::ZERO,
            time,
            underwater: false,
            physics: PhysicsRate::Full,
            ground: &|_| Some((0.0, Vec3::Y)),
            partner: Some(&find),
        };
        let library = testing::library();
        self.animator
            .update(self.asset, library, &self.actor, &env, dt);
    }

    fn joint(&self, name: &str) -> Option<Mat4> {
        self.animator.joint_transform(self.asset, name)
    }

    fn at(&self, name: &str) -> Vec3 {
        self.joint(name).unwrap().w_axis.truncate()
    }

    /// Length of a bone chain, first joint to last.
    fn length(&self, chain: [&str; 3]) -> f32 {
        self.at(chain[0]).distance(self.at(chain[1]))
            + self.at(chain[1]).distance(self.at(chain[2]))
    }

    /// The point her hand closes around.
    fn grasp(&self, side: Side) -> Vec3 {
        let (name, side) = match side {
            Side::Left => ("hand_l", LEFT),
            Side::Right => ("hand_r", RIGHT),
        };
        let written = hand_with_palm(side, Vec3::Y, Vec3::X).inverse();
        let hand = self.joint(name).unwrap();
        let turn = Quat::from_mat4(&hand);
        let along = turn * (written * Vec3::Y);
        let palm = turn * (written * Vec3::X);
        let legs = self.animator.scale();
        let [reach, depth] = crate::duet::PALM;
        hand.w_axis.truncate() + (along * reach + palm * depth) * legs
    }

    /// Round parts of the body: from, to and radius.
    fn volumes(&self) -> Vec<(&'static str, Vec3, Vec3, f32)> {
        let armoured = self.actor.kind != ActorKind::Silver;
        let pick = |thin: f32, thick: f32| if armoured { thick } else { thin };
        let mut parts = vec![
            ("pelvis", "pelvis", "spine_03", pick(0.10, 0.15)),
            ("chest", "spine_02", "neck_01", pick(0.10, 0.15)),
            ("head", "Head", "Head", pick(0.09, 0.12)),
        ];
        for [thigh, calf, foot, shoulder, elbow, hand] in [
            [
                "thigh_l",
                "calf_l",
                "foot_l",
                "upperarm_l",
                "lowerarm_l",
                "hand_l",
            ],
            [
                "thigh_r",
                "calf_r",
                "foot_r",
                "upperarm_r",
                "lowerarm_r",
                "hand_r",
            ],
        ] {
            parts.push((thigh, thigh, calf, pick(0.07, 0.085)));
            parts.push((calf, calf, foot, pick(0.05, 0.07)));
            parts.push((shoulder, shoulder, elbow, pick(0.04, 0.06)));
            parts.push((elbow, elbow, hand, pick(0.035, 0.05)));
        }
        let placed = |(name, a, b, r)| (name, self.at(a), self.at(b), r);
        parts.into_iter().map(placed).collect()
    }
}

/// Both bodies of a duet from half a second before it to its end.
struct Pair {
    lead: Dancer,
    partner: Dancer,
    duet: &'static Duet,
    /// When he joins.
    joins: f32,
    leaves: f32,
}

impl Pair {
    fn new(id: DuetId) -> Self {
        let duet = duet(id);
        let (joins, leaves) = match id {
            DuetId::CounterBack => (duet.mark(Mark::Contact), duet.length),
            _ => (duet.mark(Mark::Grip), duet.mark(Mark::Release)),
        };
        Self {
            lead: Dancer::new(ActorKind::Silver),
            partner: Dancer::new(ActorKind::Trooper),
            duet,
            joins,
            leaves,
        }
    }

    /// Calls `see` for every frame of the duet itself.
    fn dance(&mut self, rate: f32, mut see: impl FnMut(&Pair, f32)) {
        let dt = 1.0 / rate;
        let first = -(rate * 0.5) as i32;
        for i in first..=(self.duet.length * rate) as i32 {
            let clock = i as f32 * dt;
            let duet = self.duet;
            for (role, dancer, from, to) in [
                (DuetRole::Lead, &mut self.lead, 0.0, duet.length),
                (
                    DuetRole::Partner,
                    &mut self.partner,
                    self.joins,
                    self.leaves,
                ),
            ] {
                let within = clock >= from;
                let (feet, heading) = duet.root(role, clock.clamp(from, to));
                let actor = &mut dancer.actor;
                (actor.position, actor.rotation) = (feet, Quat::from_rotation_y(heading));
                actor.loadout.disarmed = role == DuetRole::Partner && within;
                actor.body.motion = Motion::Ground;
                actor.body.duet = None;
                if within {
                    actor.body.motion = Motion::Duet { id: duet.id, role };
                    actor.body.time = clock - from;
                    actor.body.duet = Some(DuetView {
                        id: duet.id,
                        role,
                        partner: 3 - actor.id,
                        anchor: Vec3::ZERO,
                        yaw: 0.0,
                        clock: clock.min(to),
                    });
                }
            }
            let time = clock + 10.0;
            self.partner.step(None, time, dt);
            self.lead.step(Some(&self.partner), time, dt);
            if clock >= 0.0 {
                see(self, clock);
            }
        }
    }
}

/// The worst of something, and when.
#[derive(Clone, Copy, Debug, Default)]
struct Worst(f32, #[allow(dead_code, reason = "printed")] f32);

impl Worst {
    fn see(&mut self, value: f32, clock: f32) {
        if value > self.0 {
            *self = Self(value, clock);
        }
    }
}

#[test]
fn hands_close_on_the_other_body_and_never_stretch() {
    for id in DuetId::ALL {
        for rate in RATES {
            let mut pair = Pair::new(id);
            let (mut gap, mut reach) = (Worst::default(), Worst::default());
            let (mut frames, mut close) = (0, 0);
            pair.dance(rate, |pair, clock| {
                for contact in pair.duet.contacts(DuetRole::Lead, clock) {
                    let on = pair.partner.joint(&contact.on.1).unwrap();
                    let point = on.transform_point3(contact.on.2);
                    let chain = match contact.hand {
                        Side::Left => ["upperarm_l", "lowerarm_l", "hand_l"],
                        Side::Right => ["upperarm_r", "lowerarm_r", "hand_r"],
                    };
                    let straight = pair.lead.at(chain[0]).distance(pair.lead.at(chain[2]));
                    if (contact.from..=contact.to).contains(&clock) {
                        let off = pair.lead.grasp(contact.hand).distance(point);
                        gap.see(off, clock);
                        reach.see(straight / pair.lead.length(chain), clock);
                        frames += 1;
                        close += (off < 0.01) as usize;
                    }
                }
            });
            println!("{id:?} at {rate}: gap {gap:?}, reach {reach:?}, close {close}/{frames}");
            assert!(gap.0 < 0.02, "{id:?} at {rate}: {gap:?}");
            assert!(reach.0 < 0.965, "{id:?} at {rate}: {reach:?}");
            assert!(close as f32 >= frames as f32 * 0.95, "{id:?} at {rate}");
        }
    }
}

#[test]
fn planted_feet_stay_and_soles_never_sink() {
    for id in DuetId::ALL {
        for rate in RATES {
            let mut pair = Pair::new(id);
            let mut sunk = Worst::default();
            let mut slide = Worst::default();
            let mut print: [Option<Vec3>; 2] = [None; 2];
            pair.dance(rate, |pair, clock| {
                let planted = pair.duet.planted(DuetRole::Lead, clock);
                for (side, ball) in ["ball_l", "ball_r"].into_iter().enumerate() {
                    for body in [&pair.lead, &pair.partner] {
                        let joint = body.asset.skeleton.find(ball).unwrap();
                        let rest = body.asset.skeleton.joints[joint].inverse_bind.inverse();
                        sunk.see(rest.w_axis.y - body.at(ball).y, clock);
                    }
                    let at = pair.lead.at(ball);
                    let first = *print[side].get_or_insert(at);
                    if planted[side] {
                        slide.see((at - first).with_y(0.0).length(), clock);
                    } else {
                        print[side] = None;
                    }
                }
            });
            println!("{id:?} at {rate}: sunk {sunk:?}, slide {slide:?}");
            assert!(sunk.0 < 0.015, "{id:?} at {rate}: {sunk:?}");
            assert!(slide.0 < 0.03, "{id:?} at {rate}: {slide:?}");
        }
    }
}

/// Shortest distance between two segments.
fn between(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> f32 {
    let mut best = f32::MAX;
    for i in 0..=12 {
        let p = a.0.lerp(a.1, i as f32 / 12.0);
        let along = b.1 - b.0;
        let t = ((p - b.0).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
        best = best.min(p.distance(b.0 + along * t));
    }
    best
}

#[test]
fn bodies_never_go_through_each_other() {
    for id in DuetId::ALL {
        let mut pair = Pair::new(id);
        let mut deepest = (0.0, 0.0, "", "");
        let (joins, leaves) = (pair.joins, pair.leaves);
        pair.dance(120.0, |pair, clock| {
            if !(joins..leaves).contains(&clock) {
                return;
            }
            for (hers, a, b, r) in pair.lead.volumes() {
                for (his, c, d, s) in pair.partner.volumes() {
                    // What the hands do to his arm is the business of the contacts.
                    let held = pair
                        .duet
                        .contacts(DuetRole::Lead, clock)
                        .any(|_| hers.contains("arm") && his.contains("arm"));
                    let depth = r + s - between((a, b), (c, d));
                    if !held && depth > deepest.0 {
                        deepest = (depth, clock, hers, his);
                    }
                }
            }
        });
        println!("{id:?}: {deepest:?}");
        assert!(deepest.0 < 0.025, "{id:?}: {deepest:?}");
    }
}

/// He goes on the way he was going, or his flight would break in two. The throw is aimed by her
/// heading, so that is where he has to go.
#[test]
fn a_throw_leaves_along_her_heading() {
    for id in [DuetId::ThrowWhirl, DuetId::ThrowWhirlMirrored] {
        let duet = duet(id);
        let way = duet.departure(Mark::Release);
        let (_, heading) = duet.root(DuetRole::Lead, duet.mark(Mark::Release));
        let ahead = Quat::from_rotation_y(heading) * Vec3::NEG_Z;
        let off = way.with_y(0.0).angle_between(ahead);
        println!("{id:?}: {way} m/s, {off} rad off");
        assert!(off < 0.35, "{id:?} leaves {off} rad off");
        assert!((7.0..16.0).contains(&way.length()), "{id:?}: {way}");
    }
}

/// Somebody pressed a button.
#[test]
fn moves_begin_within_fifty_milliseconds() {
    let begin = |motion: Motion, view: Option<DuetView>| {
        let mut her = Dancer::new(ActorKind::Silver);
        let dt = 1.0 / 60.0;
        let watched = ["hand_l", "hand_r", "Head", "pelvis", "foot_r", "foot_l"];
        for i in 0..30 {
            her.step(None, i as f32 * dt, dt);
        }
        let before = watched.map(|n| her.at(n));
        for i in 1..=3 {
            her.actor.body.motion = motion;
            her.actor.body.time = i as f32 * dt;
            her.actor.body.progress = i as f32 * dt / 0.6;
            her.actor.body.duet = view.map(|v| DuetView {
                clock: i as f32 * dt,
                ..v
            });
            her.step(None, 0.5 + i as f32 * dt, dt);
        }
        let now = watched.map(|n| her.at(n));
        let moved = before.iter().zip(now).map(|(a, b)| a.distance(b));
        moved.fold(0.0, f32::max)
    };
    let leaps = [LeapStyle::Spin, LeapStyle::Flip];
    let mut moves: Vec<_> = leaps.map(|style| (Motion::Leap { style }, None)).into();
    for id in DuetId::ALL {
        let role = DuetRole::Lead;
        let (_, heading) = duet(id).root(role, 0.0);
        let view = DuetView {
            id,
            role,
            partner: 2,
            anchor: Vec3::ZERO,
            yaw: -heading,
            clock: 0.0,
        };
        moves.push((Motion::Duet { id, role }, Some(view)));
    }
    for (motion, view) in moves {
        let moved = begin(motion, view);
        println!("{motion:?}: {moved} m");
        assert!(moved > 0.08, "{motion:?} moves {moved} m");
    }
}

/// In the air a body turns around its centre of mass, and that one follows the simulation.
#[test]
fn leaps_fly_along_the_parabola_of_the_simulation() {
    for (style, id) in [
        (LeapStyle::Spin, SoloId::Spin),
        (LeapStyle::Flip, SoloId::Flip),
    ] {
        let script = solo(id);
        for rate in RATES {
            let mut her = Dancer::new(ActorKind::Silver);
            let dt = 1.0 / rate;
            for i in 0..rate as i32 {
                her.step(None, i as f32 * dt, dt);
            }
            let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
            for i in 0..=(script.landing * rate) as i32 {
                let clock = i as f32 * dt;
                let flown = clock - script.takeoff;
                let body = &mut her.actor.body;
                body.motion = Motion::Leap { style };
                (body.time, body.progress) = (clock, clock / script.length);
                body.grounded = flown < 0.0;
                body.velocity = Vec3::NEG_Z * 6.0;
                if flown > 0.0 {
                    let flight = script.landing - script.takeoff;
                    body.velocity.y = 11.0 * (flight - 2.0 * flown);
                    her.actor.position.y = (11.0 * flown * (flight - flown)).max(0.0);
                }
                her.actor.position.z -= 6.0 * dt;
                her.step(None, 1.0 + clock, dt);
                // Until then the change of motion is fading, and later the foot looks for the floor.
                if (0.12..0.76 * (script.landing - script.takeoff)).contains(&flown) {
                    let at = |joint: usize| her.at(&her.asset.skeleton.joints[joint].name);
                    let center = crate::duet::mass_center(at, &her.asset.humanoid);
                    let center = center - her.actor.position;
                    (low, high) = (low.min(center), high.max(center));
                }
            }
            let off = high - low;
            println!("{style:?} at {rate}: {off}");
            assert!(off.max_element() < 0.015, "{style:?} at {rate}: {off}");
        }
    }
}
