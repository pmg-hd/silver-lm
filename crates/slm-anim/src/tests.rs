//! Behaviour of the whole animator, driven the way the application drives it.

use std::sync::OnceLock;

use glam::{Quat, Vec3};
use slm_core::settings::PhysicsRate;
use slm_core::view::{ActorKind, ActorView, LeapStyle, Motion, Side};

use crate::animator::{AnimEnv, Animator};
use crate::asset::CharacterAsset;
use crate::skeleton::{LEFT, RIGHT, SPRING_PREFIX};
use crate::testing::{actor, character, library, motions};

const KINDS: [ActorKind; 5] = [
    ActorKind::Silver,
    ActorKind::Guardian,
    ActorKind::Warden,
    ActorKind::Trooper,
    ActorKind::Soren,
];

fn silver() -> &'static CharacterAsset {
    static ASSET: OnceLock<CharacterAsset> = OnceLock::new();
    ASSET.get_or_init(character)
}

/// An animator, its character and a clock.
struct Stage {
    asset: &'static CharacterAsset,
    animator: Animator,
    time: f32,
    wind: Vec3,
    rate: PhysicsRate,
}

impl Stage {
    fn new() -> Self {
        Self::of(silver())
    }

    fn of(asset: &'static CharacterAsset) -> Self {
        let animator = Animator::new(asset, library());
        Self {
            asset,
            animator,
            time: 0.0,
            wind: Vec3::ZERO,
            rate: PhysicsRate::Full,
        }
    }

    fn step(&mut self, actor: &ActorView, dt: f32) {
        let env = AnimEnv {
            wind: self.wind,
            time: self.time,
            underwater: actor.body.motion == Motion::Dive,
            physics: self.rate,
            ground: &|_| Some((0.0, Vec3::Y)),
            partner: None,
        };
        self.animator.update(self.asset, library(), actor, &env, dt);
        self.time += dt;
    }

    fn joint(&self, name: &str) -> Vec3 {
        self.animator.joint_position(self.asset, name).unwrap()
    }

    fn joints(&self) -> Vec<Vec3> {
        let joints = &self.asset.skeleton.joints;
        joints.iter().map(|j| self.joint(&j.name)).collect()
    }

    fn assert_finite(&self, what: &dyn std::fmt::Debug) {
        assert!(
            self.animator.palette().iter().all(|m| m.is_finite()),
            "palette of {what:?}"
        );
        let s = self.animator.sockets();
        let sockets = [
            s.hand_left,
            s.hand_right,
            s.holster_left,
            s.holster_right,
            s.hip,
            s.forearm_left,
            s.head,
            s.chest,
        ];
        assert!(sockets.iter().all(|m| m.is_finite()), "sockets of {what:?}");
    }

    /// Largest relative error of the length of a simulated bone.
    fn stretch(&self) -> f32 {
        let skeleton = &self.asset.skeleton;
        let is_spring = |j: usize| skeleton.joints[j].name.starts_with(SPRING_PREFIX);
        let mut worst = 0.0f32;
        for (i, joint) in skeleton.joints.iter().enumerate() {
            let Some(parent) = joint.parent.filter(|&p| is_spring(i) && is_spring(p)) else {
                continue;
            };
            let length = self
                .joint(&joint.name)
                .distance(self.joint(&skeleton.joints[parent].name));
            worst = worst.max((length / joint.translation.length() - 1.0).abs());
        }
        worst
    }
}

/// Everything a motion may need: edges to hold, something to aim at.
fn acting(kind: ActorKind, motion: Motion, t: f32) -> ActorView {
    let mut a = actor(kind);
    a.body.motion = motion;
    a.body.time = t;
    a.body.progress = (t / 0.8).min(1.0);
    a.loadout.sword_out = 1.0;
    a.loadout.shield = kind == ActorKind::Warden;
    match motion {
        Motion::Melee { .. } => {
            a.loadout.unarmed = true;
            a.loadout.sword_out = 0.0;
        }
        Motion::LedgeHang | Motion::LedgeClimb | Motion::Vault => {
            a.body.hand_holds = Some([Vec3::new(-0.2, 2.0, -0.35), Vec3::new(0.2, 2.0, -0.35)]);
        }
        Motion::Swing | Motion::Zip | Motion::Pull => {
            a.body.reach = Some(Vec3::new(0.5, 6.0, -4.0))
        }
        Motion::EnemyAim => a.body.aim = Some(Vec3::new(0.2, 0.1, -1.0).normalize()),
        Motion::Air | Motion::Juggled | Motion::Thrown | Motion::Leap { .. } => {
            a.body.grounded = false
        }
        _ => {}
    }
    a
}

#[test]
fn every_motion_of_every_character_is_finite_and_keeps_its_bones() {
    for kind in KINDS {
        for motion in motions() {
            let mut stage = Stage::new();
            for i in 0..50 {
                stage.step(&acting(kind, motion, i as f32 / 60.0), 1.0 / 60.0);
            }
            stage.assert_finite(&(kind, motion));
            assert!(
                stage.stretch() < 1e-3,
                "{kind:?} {motion:?} stretched {}",
                stage.stretch()
            );
            let head = stage.joint("Head");
            assert!(
                head.length() < 4.0,
                "{kind:?} {motion:?} left the actor: {head}"
            );
        }
    }
}

#[test]
fn invalid_input_never_reaches_the_picture() {
    let bad = Vec3::new(f32::NAN, f32::INFINITY, 0.0);
    for motion in motions() {
        let mut stage = Stage::new();
        for i in 0..30 {
            let mut a = acting(ActorKind::Silver, motion, i as f32 / 60.0);
            let mut dt = 1.0 / 60.0;
            if i % 3 == 1 {
                a.position = bad;
                a.rotation = Quat::from_xyzw(0.0, 0.0, 0.0, 0.0);
                a.body.velocity = bad;
                a.body.aim = Some(Vec3::ZERO);
                a.body.look_at = Some(bad);
                a.body.reach = Some(bad);
                a.body.hand_holds = Some([bad; 2]);
                a.body.time = f32::NAN;
                a.body.progress = f32::NAN;
                a.body.exertion = f32::NAN;
                a.body.recoil = [f32::NAN; 2];
                a.body.ground_normal = Vec3::ZERO;
                a.fx.wetness = f32::NAN;
                stage.wind = bad;
            }
            if i % 7 == 2 {
                dt = [f32::NAN, -1.0, 0.0, 9.0][i / 7 % 4];
            }
            stage.step(&a, dt);
            stage.assert_finite(&(motion, i));
        }
    }
}

/// The strikes land on the combat clock. Silver can turn on the ball of her foot without
/// dragging it, including during the launch and recovery of the spinning kick.
#[test]
fn melee_contact_and_support_foot() {
    for (step, limb, duration, hit) in [
        (0, "hand_l", 0.38, 0.11),
        (1, "hand_r", 0.41, 0.13),
        (2, "foot_r", 0.56, 0.22),
    ] {
        let mut a = actor(ActorKind::Silver);
        a.loadout.unarmed = true;
        let mut stage = Stage::new();
        let dt = 0.01;
        for _ in 0..40 {
            stage.step(&a, dt);
        }
        let plant = stage.joint("ball_l");
        let mut drift = 0.0_f32;
        let mut reach = Vec3::ZERO;
        a.body.motion = Motion::Melee { step };
        for frame in 0..=(duration / dt).round() as usize {
            a.body.time = dt * frame as f32;
            a.body.progress = a.body.time / duration;
            stage.step(&a, dt);
            let foot = stage.joint("ball_l");
            drift = drift.max((foot - plant).with_y(0.0).length());
            if (a.body.time - hit).abs() < dt * 0.5 {
                reach = stage.joint(limb);
            }
        }
        println!("{limb} at contact {reach:.3}, lead foot drift {drift:.3} m");
        assert!(drift < 0.03, "step {step} slid by {drift} m");
        let distance = if step == 2 { 0.95 } else { 0.70 };
        assert!(reach.z < -distance && reach.y > 1.0 && reach.x.abs() < 0.33);
    }
}

/// Use the shipped model for measurements that depend on the exact mounts and limb lengths.
fn silver_model() -> &'static CharacterAsset {
    static ASSET: OnceLock<CharacterAsset> = OnceLock::new();
    ASSET.get_or_init(|| CharacterAsset::load("models/silver.glb").unwrap())
}

#[test]
fn walking_keeps_the_blade_against_the_back_and_clear_of_hair_and_cloth() {
    let asset = silver_model();
    for pistols in [0.0, 1.0] {
        let mut stage = Stage::of(asset);
        let mut a = actor(ActorKind::Silver);
        a.body.velocity = Vec3::NEG_Z * 2.0;
        a.loadout.pistols_out = pistols;
        let mut range = (f32::MAX, f32::MIN);
        for frame in -60..=60 {
            a.position += a.body.velocity / 60.0;
            stage.step(&a, 1.0 / 60.0);
            if frame < 0 {
                continue;
            }
            let sockets = stage.animator.sockets();
            let blade = sockets.sword_on_back(pistols);
            let tip = blade.transform_point3(Vec3::NEG_Z * 1.08) - a.position;
            range = (range.0.min(tip.x), range.1.max(tip.x));
            let flat = blade.transform_point3(Vec3::NEG_Z * 0.30);
            let depth = sockets.chest.inverse().transform_point3(flat).z;
            assert!(
                (0.17..0.28).contains(&depth),
                "blade {depth} m behind sternum"
            );

            if frame % 4 != 0 {
                continue;
            }
            // Skin the actual mesh in weapon space and check the solid inner
            // section of the blade, away from its taper and decorative edges.
            let local = blade.inverse();
            let joints: Vec<_> = stage
                .animator
                .palette()
                .iter()
                .map(|m| local * *m)
                .collect();
            for part in &asset.model.parts {
                let material = part.material.name.as_str();
                if !matches!(
                    material,
                    "hair_main" | "cloth_blue" | "cloth_ribbon" | "metal_armor"
                ) {
                    continue;
                }
                for v in &part.vertices {
                    let mut p = Vec3::ZERO;
                    for (&joint, &weight) in v.joints.iter().zip(&v.weights) {
                        if weight > 0.0 {
                            p +=
                                joints[joint as usize].transform_point3(v.position.into()) * weight;
                        }
                    }
                    let inside =
                        (0.25..0.90).contains(&-p.z) && p.y.abs() < 0.025 && p.x.abs() < 0.006;
                    assert!(!inside, "{material} inside the blade at {p}, frame {frame}");
                }
            }
        }
        assert!(
            range.1 - range.0 < 0.075,
            "tip sways from {} to {}",
            range.0,
            range.1
        );
    }
}

#[test]
fn drawing_and_stowing_meet_the_moving_hilt_and_holsters() {
    for (motion, speed) in [
        (Motion::Ground, 0.0),
        (Motion::Ground, 2.0),
        (Motion::Ground, 3.9),
        (Motion::Ground, 7.0),
        (Motion::Crouch, 0.0),
    ] {
        for sword in [true, false] {
            let mut stage = Stage::of(silver_model());
            let mut a = actor(ActorKind::Silver);
            a.body.motion = motion;
            a.body.velocity = Vec3::NEG_Z * speed;
            let mut previous = Vec3::ZERO;
            for frame in -80_i32..=60 {
                // Run in, draw, then reverse at full extension.
                let p = (frame.min(60 - frame) as f32 / 30.0).max(0.0);
                a.loadout.unarmed = !(0..=30).contains(&frame);
                a.position += a.body.velocity / 120.0;
                if sword {
                    a.loadout.sword_out = p;
                } else {
                    a.loadout.pistols_out = p;
                }
                stage.step(&a, 1.0 / 120.0);
                let s = stage.animator.sockets();
                let hand = s.hand_right.w_axis.truncate() - a.position;
                if frame >= 0 {
                    assert!(
                        hand.distance(previous) < 0.15,
                        "wrist jumped at {p}, {speed} m/s"
                    );
                }
                previous = hand;
                if (0.40..=0.46).contains(&p) {
                    if sword {
                        assert!(s.hand_right.w_axis.distance(s.sword_on_back(0.0).w_axis) < 0.01);
                    } else {
                        assert!(s.hand_right.w_axis.distance(s.holster_right.w_axis) < 0.01);
                        assert!(s.hand_left.w_axis.distance(s.holster_left.w_axis) < 0.01);
                    }
                }
                if sword && p >= 0.40 {
                    let tip = s.hand_right.transform_point3(Vec3::NEG_Z * 1.18);
                    assert!(tip.y > 0.01, "blade below floor at {p}, {speed} m/s");
                }
            }
        }
    }
}

#[test]
fn changing_weapons_keeps_the_sprint_in_step() {
    let mut sprint = Stage::new();
    let mut draw = Stage::new();
    let mut a = actor(ActorKind::Silver);
    a.body.velocity = Vec3::NEG_Z * 7.0;
    for frame in -60..=60 {
        a.position += a.body.velocity / 120.0;
        a.loadout.unarmed = true;
        a.loadout.sword_out = 0.0;
        a.loadout.pistols_out = 0.0;
        sprint.step(&a, 1.0 / 120.0);
        a.loadout.unarmed = frame < 0;
        let t = (frame as f32 / 20.0).max(0.0);
        a.loadout.sword_out = (1.0 - (t - 1.0).abs()).max(0.0);
        a.loadout.pistols_out = (t - 2.0).max(0.0);
        draw.step(&a, 1.0 / 120.0);
        for foot in ["ball_l", "ball_r"] {
            assert!(sprint.joint(foot).distance(draw.joint(foot)) < 0.001);
        }
    }
}

#[test]
fn switch_cuts_reach_the_target_on_contact_and_clear_the_floor() {
    use slm_core::view::SwitchAttack::{LungeSlash, RisingSlash};
    for (attack, hit) in [(RisingSlash, 34), (LungeSlash, 42)] {
        let mut stage = Stage::of(silver_model());
        let mut a = actor(ActorKind::Silver);
        a.loadout.sword_out = 1.0;
        let dt = 0.46 / 100.0;
        for _ in 0..70 {
            stage.step(&a, dt);
        }
        a.body.motion = Motion::Light { step: 0 };
        a.body.switch_attack = Some(attack);
        for frame in 0..=100 {
            a.body.time = dt * frame as f32;
            a.body.progress = frame as f32 / 100.0;
            stage.step(&a, dt);
            let hand = stage.animator.sockets().hand_right;
            let tip = hand.transform_point3(Vec3::NEG_Z * 1.18);
            assert!(tip.y > 0.0, "{attack:?} below floor at {frame}");
            if frame == hit {
                assert!(
                    tip.z < -1.55 && tip.x.abs() < 0.45,
                    "{attack:?} missed at {tip}"
                );
            }
        }
    }
}

#[test]
fn backflip_inverts_and_aims_both_pistols_in_time_for_the_shot() {
    let mut stage = Stage::of(silver_model());
    let mut a = actor(ActorKind::Silver);
    a.loadout.pistols_out = 1.0;
    let dt = 0.56 / 100.0;
    for _ in 0..70 {
        stage.step(&a, dt);
    }
    a.body.motion = Motion::Air;
    a.body.switch_attack = Some(slm_core::view::SwitchAttack::Backflip);
    a.body.grounded = false;
    let aim = Vec3::new(0.1, -0.25, -1.0).normalize();
    for frame in 0..=100 {
        let p = frame as f32 / 100.0;
        a.body.time = 0.56 * p;
        a.body.progress = p;
        a.body.aim = (p >= 0.62).then_some(aim);
        a.position.y = 3.6 * p * (1.0 - p);
        stage.step(&a, dt);
        if frame == 40 {
            let head = stage.joint("Head").y;
            assert!(stage.joint("ball_l").y > head + 0.6);
            assert!(stage.joint("ball_r").y > head + 0.6);
        } else if frame == 73 {
            let s = stage.animator.sockets();
            for hand in [s.hand_left, s.hand_right] {
                assert!((-hand.z_axis.truncate()).angle_between(aim) < 0.06);
            }
        }
    }
}

#[test]
fn sword_guard_covers_the_chest() {
    let mut stage = Stage::new();
    let mut a = actor(ActorKind::Silver);
    a.loadout.sword_out = 1.0;
    for _ in 0..20 {
        stage.step(&a, 1.0 / 60.0);
    }
    a.body.motion = Motion::ParryStance;
    for _ in 0..30 {
        a.body.time += 1.0 / 60.0;
        stage.step(&a, 1.0 / 60.0);
        if a.body.time >= 0.15 {
            let grip = stage.animator.sockets().hand_right;
            let hilt = grip.transform_point3(Vec3::ZERO);
            let blade = grip.transform_vector3(Vec3::NEG_Z);
            assert!(hilt.z < -0.35, "hilt {hilt} behind guard");
            assert!(
                blade.x < -0.45 && blade.y > 0.45 && blade.z < 0.0,
                "blade {blade}"
            );
        }
    }
}

/// The feet of someone walking in any direction stay where they land.
#[test]
fn planted_feet_do_not_slide() {
    for (velocity, aiming) in [
        (Vec3::NEG_Z * 1.2, false),
        (Vec3::NEG_Z * 2.0, false),
        (Vec3::NEG_Z * 5.4, false),
        (Vec3::NEG_Z * 8.4, false),
        (Vec3::X * 3.4, true),
        (Vec3::Z * 3.0, true),
        (Vec3::new(-2.4, 0.0, -2.4), true),
    ] {
        let mut stage = Stage::new();
        let mut a = actor(ActorKind::Silver);
        a.body.velocity = velocity;
        a.body.aim = aiming.then_some(Vec3::NEG_Z);
        a.loadout.pistols_out = if aiming { 1.0 } else { 0.0 };
        let dt = 1.0 / 120.0;
        let names = ["ball_l", "ball_r"];
        let mut anchor: [Option<Vec3>; 2] = [None; 2];
        let (mut worst, mut planted) = (0.0f32, 0);
        for i in 0..360 {
            a.position += velocity * dt;
            stage.step(&a, dt);
            let feet = names.map(|n| stage.joint(n));
            for side in [LEFT, RIGHT] {
                let down = stage.animator.contacts()[side] && i > 90;
                anchor[side] = down.then(|| anchor[side].unwrap_or(feet[side]));
                if let Some(start) = anchor[side] {
                    planted += 1;
                    worst = worst.max((feet[side] - start).with_y(0.0).length());
                }
            }
        }
        assert!(planted > 40, "{velocity} hardly touched the ground");
        assert!(worst < 0.03, "{velocity} slides {worst} m");
    }
}

#[test]
fn changing_motion_never_teleports_a_limb() {
    let watched = [
        "Head",
        "hand_l",
        "hand_r",
        "foot_l",
        "foot_r",
        "pelvis",
        "lowerarm_l",
        "calf_r",
    ];
    let dt = 1.0 / 60.0;
    let motions = motions();
    for (i, &from) in motions.iter().enumerate() {
        // Every motion after every fifth one: a few hundred pairs that cover all of them.
        for &to in motions.iter().skip(i % 5).step_by(5) {
            let mut stage = Stage::new();
            for k in 0..18 {
                stage.step(&acting(ActorKind::Silver, from, k as f32 * dt), dt);
            }
            let mut before = watched.map(|n| stage.joint(n));
            for k in 0..6 {
                stage.step(&acting(ActorKind::Silver, to, k as f32 * dt), dt);
                let now = watched.map(|n| stage.joint(n));
                for ((name, a), b) in watched.iter().zip(before).zip(now) {
                    // The hand swings the sword at some 30 m/s; a pop would be several times that.
                    let speed = a.distance(b) / dt;
                    assert!(
                        speed < 46.0,
                        "{name} at {speed} m/s, {from:?} -> {to:?}, frame {k}"
                    );
                }
                before = now;
            }
        }
    }
}

fn hair_tips(stage: &Stage) -> [Vec3; 3] {
    [
        "spring_hair_tail_l_0_8",
        "spring_hair_tail_r_1_8",
        "spring_skirt_r_2_3",
    ]
    .map(|n| stage.joint(n))
}

/// Where hair and cloth trail on average while running at some frame rate.
fn trailing(fps: usize) -> [Vec3; 3] {
    let mut stage = Stage::new();
    stage.wind = Vec3::new(1.2, 0.0, -0.6);
    let mut a = actor(ActorKind::Silver);
    a.body.velocity = Vec3::NEG_Z * 5.0;
    let dt = 1.0 / fps as f32;
    let mut mean = [Vec3::ZERO; 3];
    for i in 0..fps * 4 {
        a.position += a.body.velocity * dt;
        stage.step(&a, dt);
        if i >= fps * 2 {
            for (sum, tip) in mean.iter_mut().zip(hair_tips(&stage)) {
                *sum += (tip - a.position) / (fps * 2) as f32;
            }
        }
    }
    mean
}

#[test]
fn hair_trails_alike_at_every_frame_rate() {
    let reference = trailing(120);
    assert!(
        reference[0].z > 0.25,
        "hair does not trail: {}",
        reference[0]
    );
    for fps in [30, 60, 144, 240] {
        for (&a, b) in reference.iter().zip(trailing(fps)) {
            assert!(
                a.distance(b) < 0.08,
                "{fps} fps: {b}, {} m away from {a}",
                a.distance(b)
            );
        }
    }
}

#[test]
fn hair_survives_sudden_turns_and_teleports() {
    for rate in [
        PhysicsRate::Full,
        PhysicsRate::Half,
        PhysicsRate::Simplified,
    ] {
        let mut stage = Stage::new();
        stage.rate = rate;
        let mut a = actor(ActorKind::Silver);
        let dt = 1.0 / 60.0;
        for i in 0..240 {
            if i % 40 == 20 {
                a.rotation *= Quat::from_rotation_y(std::f32::consts::PI);
            }
            if i == 130 {
                a.position += Vec3::new(120.0, 30.0, -300.0);
            }
            stage.step(&a, dt);
            assert!(stage.stretch() < 1e-3);
            for tip in hair_tips(&stage) {
                assert!(
                    tip.distance(a.position + Vec3::Y) < 2.4,
                    "{rate:?} frame {i}: {tip}"
                );
            }
        }
        // Everything calms down within seconds.
        for _ in 0..240 {
            stage.step(&a, dt);
        }
        let before = stage.joints();
        stage.step(&a, dt);
        let moved = before
            .iter()
            .zip(stage.joints())
            .map(|(a, b)| a.distance(b))
            .fold(0.0, f32::max);
        assert!(
            moved / dt < 0.35,
            "{rate:?} still moves at {} m/s",
            moved / dt
        );
    }
}

/// Strands never end up inside the trunk.
#[test]
fn hair_stays_outside_the_body() {
    let dt = 1.0 / 60.0;
    let asset = silver();
    let skeleton = &asset.skeleton;
    for motion in [
        Motion::Ground,
        Motion::Crouch,
        Motion::Light { step: 2 },
        Motion::LandRoll,
        Motion::Air,
    ] {
        let mut stage = Stage::new();
        let mut deepest = 0.0f32;
        for i in 0..90 {
            let mut a = acting(ActorKind::Silver, motion, i as f32 * dt);
            a.rotation = Quat::from_rotation_y((i as f32 * 0.09).sin() * 1.5);
            stage.step(&a, dt);
            let frame =
                |j: usize| stage.animator.palette()[j] * skeleton.joints[j].inverse_bind.inverse();
            for joint in skeleton
                .joints
                .iter()
                .filter(|j| j.name.starts_with("spring_hair_tail"))
            {
                let p = stage.joint(&joint.name);
                if p.y < 0.12 {
                    // Squeezed between a rolling body and the floor there is nowhere to go.
                    continue;
                }
                // The chest and the hips: limbs move too fast for strands to always escape.
                for c in asset.body.capsules.iter().take(7) {
                    let gap = |p: Vec3, space: glam::Mat4| {
                        let (from, to) = (space.transform_point3(c.a), space.transform_point3(c.b));
                        p.distance(crate::body::closest_on_segment(p, from, to))
                    };
                    // Strands may lie as close to the body as they were modelled.
                    let modelled = gap(
                        joint.inverse_bind.inverse().w_axis.truncate(),
                        skeleton.joints[c.joint].inverse_bind.inverse(),
                    );
                    deepest = deepest.max(c.radius.min(modelled) - gap(p, frame(c.joint)));
                }
            }
        }
        assert!(deepest < 0.03, "{motion:?}: {deepest} m inside");
    }
}

#[test]
fn weapons_point_where_they_aim() {
    for (kind, direction) in [
        (ActorKind::Silver, Vec3::new(0.0, 0.0, -1.0)),
        (ActorKind::Silver, Vec3::new(0.7, 0.35, -0.6)),
        (ActorKind::Silver, Vec3::new(-0.8, -0.3, -0.5)),
        (ActorKind::Trooper, Vec3::new(0.3, 0.2, -0.9)),
        (ActorKind::Trooper, Vec3::new(-0.4, -0.25, -0.9)),
    ] {
        let direction = direction.normalize();
        let mut stage = Stage::new();
        let mut a = actor(kind);
        a.loadout.pistols_out = 1.0;
        a.body.aim = Some(direction);
        if kind == ActorKind::Trooper {
            a.body.motion = Motion::EnemyAim;
        }
        for _ in 0..60 {
            stage.step(&a, 1.0 / 60.0);
        }
        let s = stage.animator.sockets();
        let hands = if kind == ActorKind::Silver {
            vec![s.hand_left, s.hand_right]
        } else {
            vec![s.hand_right]
        };
        for hand in hands {
            let barrel = -hand.z_axis.truncate();
            assert!(
                barrel.angle_between(direction) < 0.03,
                "{kind:?} {direction}: {barrel}"
            );
        }
        if kind == ActorKind::Trooper {
            let support = stage.joint("hand_l").distance(stage.joint("hand_r"));
            assert!(
                (0.18..0.50).contains(&support),
                "hands {support} m apart on the rifle"
            );
        }
    }
}

#[test]
fn hands_hold_the_ledge() {
    let mut stage = Stage::new();
    let a = acting(ActorKind::Silver, Motion::LedgeHang, 0.5);
    for _ in 0..40 {
        stage.step(&a, 1.0 / 60.0);
    }
    for (hand, hold) in ["hand_l", "hand_r"]
        .into_iter()
        .zip(a.body.hand_holds.unwrap())
    {
        let gap = stage.joint(hand).distance(hold);
        assert!(gap < 0.12, "{hand} is {gap} m away from the ledge");
    }
}

#[test]
fn statues_do_not_move() {
    let mut stage = Stage::new();
    let a = acting(ActorKind::Guardian, Motion::Dormant, 0.0);
    for _ in 0..60 {
        stage.step(&a, 1.0 / 60.0);
    }
    let body = |s: &Stage| s.joints()[..s.asset.skeleton.body_len].to_vec();
    let before = body(&stage);
    for _ in 0..30 {
        stage.step(&a, 1.0 / 60.0);
    }
    let moved = before
        .iter()
        .zip(body(&stage))
        .map(|(a, b)| a.distance(b))
        .fold(0.0, f32::max);
    assert!(moved < 1e-3, "moved {moved} m");
}

/// Walks `asset` for four seconds and returns the side and the time of every footfall, along with
/// the height of both soles at every frame.
fn walk(
    asset: &'static CharacterAsset,
    kind: ActorKind,
    motion: Motion,
    velocity: Vec3,
    dt: f32,
) -> (Vec<(usize, usize)>, Vec<[f32; 2]>) {
    let mut stage = Stage::of(asset);
    let mut a = actor(kind);
    a.body.motion = motion;
    a.body.velocity = velocity;
    let (mut falls, mut heights) = (Vec::new(), Vec::new());
    for i in 0..(4.0 / dt) as usize {
        a.position += velocity * dt;
        stage.step(&a, dt);
        let feet = stage.animator.footfalls();
        falls.extend(
            [LEFT, RIGHT]
                .into_iter()
                .filter(|&s| feet[s].is_some())
                .map(|s| (s, i)),
        );
        heights.push([LEFT, RIGHT].map(|side| {
            let [heel, ball] = stage.animator.sole(asset, side);
            heel.y.min(ball.y)
        }));
    }
    (falls, heights)
}

#[test]
fn footfalls_alternate_with_the_stride() {
    let wall = Motion::WallRun { side: Side::Left };
    for (motion, speed) in [(Motion::Ground, 2.0), (Motion::Ground, 5.4), (wall, 8.8)] {
        for fps in [30.0, 60.0, 144.0] {
            let velocity = Vec3::NEG_Z * speed;
            let (falls, _) = walk(silver(), ActorKind::Silver, motion, velocity, 1.0 / fps);
            let speed = if motion == wall { speed * 0.94 } else { speed };
            let expected = 4.0 * speed / crate::gait::step_length(speed);
            assert!(
                (falls.len() as f32 - expected).abs() < 1.6,
                "{motion:?} at {fps}: {} steps, expected {expected}",
                falls.len()
            );
            assert!(
                falls.windows(2).all(|w| w[0].0 != w[1].0),
                "{motion:?} at {fps}"
            );
        }
    }
}

/// The complaint this guards against: steps heard at another moment than they are seen.
#[test]
fn footfalls_happen_when_the_sole_reaches_the_floor() {
    let dt = 1.0 / 240.0;
    for file in ["silver", "guardian", "warden", "trooper"] {
        let asset = CharacterAsset::load(&format!("models/{file}.glb")).unwrap();
        let asset: &'static CharacterAsset = Box::leak(Box::new(asset));
        let kind = match file {
            "silver" => ActorKind::Silver,
            "guardian" => ActorKind::Guardian,
            "warden" => ActorKind::Warden,
            _ => ActorKind::Trooper,
        };
        for velocity in [
            Vec3::NEG_Z * 1.4,
            Vec3::NEG_Z * 2.0,
            Vec3::X * 2.0,
            Vec3::Z * 2.0,
            Vec3::Z * 3.5,
            Vec3::new(1.7, 0.0, 1.7),
            Vec3::NEG_Z * 3.0,
            Vec3::NEG_Z * 5.4,
            Vec3::NEG_Z * 8.4,
        ] {
            // Statues never walk backwards.
            let colossus = matches!(kind, ActorKind::Guardian | ActorKind::Warden);
            if colossus && velocity.z > 0.0 {
                continue;
            }
            let (falls, heights) = walk(asset, kind, Motion::Ground, velocity, dt);
            assert!(
                falls.windows(2).all(|w| w[0].0 != w[1].0),
                "{file} at {velocity}: {falls:?}"
            );
            if kind != ActorKind::Silver {
                continue;
            }
            for &(side, at) in falls.iter().filter(|(_, at)| (240..900).contains(at)) {
                let high = |i: usize| heights[i][side] > 0.05;
                // Walking backwards her toes skim the floor before they settle on it.
                let window = if velocity.z > 0.0 { 0.19 } else { 0.11 };
                let window = (window / dt) as usize;
                assert!(
                    (at - window..=at).any(high),
                    "{velocity}: heard long after the foot came down"
                );
                assert!(
                    !high(at + 6),
                    "{velocity}: heard long before the foot comes down"
                );
            }
        }
    }
}

/// Speeding up, slowing down and stopping must neither lose steps nor repeat them.
#[test]
fn footfalls_alternate_while_the_pace_changes() {
    let mut stage = Stage::new();
    let mut a = actor(ActorKind::Silver);
    let dt = 1.0 / 60.0;
    let mut falls: Vec<(usize, f32)> = Vec::new();
    for i in 0..900 {
        let t = i as f32 * dt;
        let speed = 3.6 + 2.6 * (t * 1.9).sin();
        a.body.velocity = Vec3::NEG_Z * speed;
        a.position += a.body.velocity * dt;
        stage.step(&a, dt);
        let feet = stage.animator.footfalls();
        falls.extend(
            [LEFT, RIGHT]
                .into_iter()
                .filter(|&s| feet[s].is_some())
                .map(|s| (s, t)),
        );
    }
    assert!(falls.windows(2).all(|w| w[0].0 != w[1].0), "{falls:?}");
    assert!(falls.windows(2).all(|w| w[1].1 - w[0].1 < 0.8), "{falls:?}");

    // The foot that was in the air when she stops is heard as well.
    let mut heard = 0;
    a.body.velocity = Vec3::ZERO;
    for _ in 0..60 {
        stage.step(&a, dt);
        heard += stage.animator.footfalls().iter().flatten().count();
    }
    assert!((1..=3).contains(&heard), "{heard} steps to stop");
}

#[test]
fn blows_that_step_forward_are_heard() {
    let mut stage = Stage::new();
    let mut a = actor(ActorKind::Silver);
    let dt = 1.0 / 60.0;
    let mut heard = [0; 4];
    for (step, heard) in heard.iter_mut().enumerate() {
        a.body.motion = Motion::Light { step: step as u8 };
        for i in 0..36 {
            (a.body.time, a.body.progress) = (i as f32 * dt, i as f32 / 36.0);
            stage.step(&a, dt);
            *heard += stage.animator.footfalls().iter().flatten().count();
        }
    }
    assert!(heard.iter().sum::<usize>() >= 4, "{heard:?}");
    assert!(heard.iter().all(|&n| n <= 4), "{heard:?}");
}

#[test]
fn feet_are_silent_in_the_air_and_when_time_stops() {
    let mut stage = Stage::new();
    let mut a = actor(ActorKind::Silver);
    a.body.velocity = Vec3::NEG_Z * 5.4;
    let mut run = |motion: Motion, dt: f32| {
        a.body.motion = motion;
        (0..90)
            .filter(|_| {
                a.position += a.body.velocity * dt;
                stage.step(&a, dt);
                stage.animator.footfalls() != [None; 2]
            })
            .count()
    };
    assert!(run(Motion::Ground, 1.0 / 60.0) > 2);
    assert_eq!(run(Motion::Ground, 0.0), 0);
    assert_eq!(run(Motion::Air, 1.0 / 60.0), 0);
    assert_eq!(run(Motion::Slide, 1.0 / 60.0), 0);
}

#[test]
fn a_dying_body_is_heard_when_it_hits_the_floor() {
    let (asset, clips) = (character(), library());
    for kind in [ActorKind::Trooper, ActorKind::Guardian, ActorKind::Warden] {
        let mut animator = Animator::new(&asset, clips);
        let mut view = actor(kind);
        let env = AnimEnv {
            wind: Vec3::ZERO,
            time: 0.0,
            underwater: false,
            physics: PhysicsRate::default(),
            ground: &|_| Some((0.0, Vec3::Y)),
            partner: None,
        };
        let dt = 1.0 / 60.0;
        let mut thuds = Vec::new();
        for i in -30..150 {
            if i >= 0 {
                view.body.motion = Motion::Death;
                view.body.time = i as f32 * dt;
            }
            animator.update(&asset, clips, &view, &env, dt);
            thuds.extend(animator.thuds().into_iter().flatten().map(|t| (i, t)));
        }
        // Hips and back, each once, and none while the knees are only giving way.
        assert_eq!(thuds.len(), 2, "{kind:?}: {thuds:?}");
        let (first, last) = (thuds[0].0 as f32 * dt, thuds[1].0 as f32 * dt);
        assert!(first > 0.5 && last < 1.6, "{kind:?}: {thuds:?}");
    }
}

/// The simulation turns her at once to whoever she strikes; the picture has to take a moment.
#[test]
fn a_sudden_turn_is_seen_as_a_turn() {
    let dt = 1.0 / 60.0;
    let mut stage = Stage::new();
    let mut her = actor(ActorKind::Silver);
    for _ in 0..30 {
        stage.step(&her, dt);
    }
    let nose = |stage: &Stage| {
        let across = stage.joint("upperarm_r") - stage.joint("upperarm_l");
        Vec3::Y.cross(across).normalize()
    };
    let before = nose(&stage);
    her.rotation = Quat::from_rotation_y(2.8);
    stage.step(&her, dt);
    let first = nose(&stage).angle_between(before);
    assert!((0.05..1.2).contains(&first), "{first} rad in one frame");
    for _ in 0..12 {
        stage.step(&her, dt);
    }
    let left = nose(&stage).angle_between(her.rotation * before);
    assert!(left < 0.15, "{left} rad late after 0.2 s");
}

/// Hair that kept up with a leap would hang down in the middle of a somersault.
#[test]
fn hair_trails_behind_a_leap() {
    let behind = |grounded: bool| {
        let dt = 1.0 / 60.0;
        let mut stage = Stage::new();
        let mut her = actor(ActorKind::Silver);
        for _ in 0..60 {
            stage.step(&her, dt);
        }
        her.body.motion = Motion::Leap {
            style: LeapStyle::Flip,
        };
        her.body.grounded = grounded;
        her.body.velocity = Vec3::NEG_Z * 9.0;
        for i in 1..=6 {
            her.body.time = i as f32 * dt;
            her.body.progress = her.body.time / 0.8;
            her.position += her.body.velocity * dt;
            stage.step(&her, dt);
        }
        stage.joint("spring_hair_tail_l_0_8").z - stage.joint("Head").z
    };
    let (flying, running) = (behind(false), behind(true));
    assert!(
        flying > running + 0.05,
        "{flying} m behind, {running} m on the floor"
    );
}

/// Over a landing place well below her there is still a floor for the hair to fall on.
#[test]
fn hair_of_somebody_falling_stays_over_the_floor() {
    let dt = 1.0 / 60.0;
    let mut stage = Stage::new();
    let mut her = actor(ActorKind::Silver);
    her.body.motion = Motion::Air;
    her.body.grounded = false;
    her.position.y = 1.4;
    // Upside down, so that the long tails reach below her feet.
    her.rotation = Quat::from_rotation_x(3.1);
    her.position.y += 0.6;
    for _ in 0..90 {
        stage.step(&her, dt);
    }
    for name in ["spring_hair_tail_l_0_8", "spring_hair_tail_r_1_8"] {
        let tip = stage.joint(name);
        assert!(tip.y > -0.03, "{name} at {tip}");
    }
}

/// Whoever is thrown must not go on holding a rifle that is no longer there.
#[test]
fn a_disarmed_soldier_lets_go_of_the_rifle() {
    let hands = |disarmed: bool| {
        let mut stage = Stage::new();
        let mut him = actor(ActorKind::Trooper);
        him.loadout.disarmed = disarmed;
        for _ in 0..60 {
            stage.step(&him, 1.0 / 60.0);
        }
        stage.joint("hand_l").distance(stage.joint("hand_r"))
    };
    let (free, holding) = (hands(true), hands(false));
    assert!(
        free > holding + 0.1,
        "{free} m apart, {holding} m on a rifle"
    );
}
