//! Moves with an enemy: leaps, the counter and the throw, timed the way the simulation times them.

use glam::{Quat, Vec3};
use slm_core::duet::{Duet, DuetId, DuetRole, Mark, SoloId, duet, solo};
use slm_core::math::smoothstep;
use slm_core::view::{ActorView, DuetView, LeapStyle, Motion};

use super::{SWORD, Scene, act, moving, scene};

/// Gap between two bodies after a leap: both radii and the room a blade needs.
const LANDING: f32 = 1.15;
const GRAVITY: f32 = 22.0;
const THROWN_GRAVITY: f32 = 18.0;

pub fn all() -> Vec<Scene> {
    vec![
        leap("leap spin", LeapStyle::Spin, 3.0, 0.24),
        leap("leap flip", LeapStyle::Flip, 5.0, 0.46),
        counter(),
        throw("throw", DuetId::ThrowWhirl),
        throw("throw mirrored", DuetId::ThrowWhirlMirrored),
        Scene {
            // The same, seen from beside him.
            camera: Box::new(|t| {
                let whole = duet(DuetId::ThrowWhirl);
                let release = whole.mark(Mark::Release);
                let from = whole.root(DuetRole::Partner, release.min(t)).0;
                from + Vec3::X * 11.0 * (t - release).clamp(0.0, 0.42)
            }),
            ..throw("thrown away", DuetId::ThrowWhirl)
        },
    ]
}

fn leap(name: &'static str, style: LeapStyle, way: f32, flight: f32) -> Scene {
    let written = solo(match style {
        LeapStyle::Spin => SoloId::Spin,
        _ => SoloId::Flip,
    });
    let drive = written.takeoff;
    let contact = drive + flight;
    let length = contact + written.length - written.landing;
    let place = move |t: f32| {
        let ground = 0.12 * way * (t / drive).clamp(0.0, 1.0).powi(2);
        let air = 0.88 * way * ((t - drive) / flight).clamp(0.0, 1.0);
        Vec3::NEG_Z * (ground + air)
    };
    let mut s = scene(name, SWORD, length + 0.35, move |t, a| {
        a.position = place(t);
        a.body.velocity = (place(t + 0.004) - place(t - 0.004)) / 0.008;
        act(a, Motion::Leap { style }, length, t);
        a.body.look_at = Some(Vec3::NEG_Z * (way + LANDING) + Vec3::Y * 1.5);
        if (drive..contact).contains(&t) {
            let k = t - drive;
            a.position.y = 0.5 * GRAVITY * k * (flight - k);
            a.body.velocity.y = 0.5 * GRAVITY * (flight - 2.0 * k);
            a.body.grounded = false;
        }
    });
    s.other = Some(Box::new(move |t, a| {
        a.position = Vec3::NEG_Z * (way + LANDING);
        a.rotation = Quat::from_rotation_y(std::f32::consts::PI);
        act(a, Motion::Hurt, 0.95, t - contact);
        if t > contact {
            a.position.z -= 0.35 * (1.0 - (-(t - contact) * 7.0).exp());
        }
    }));
    s.camera = Box::new(move |t| place(t - 0.02));
    s
}

fn hold(a: &mut ActorView, id: DuetId, role: DuetRole, clock: f32) {
    let duet = duet(id);
    let (feet, heading) = duet.place(role, clock, Vec3::ZERO, 0.0);
    a.position = feet;
    a.rotation = Quat::from_rotation_y(heading);
    a.body.motion = Motion::Duet { id, role };
    a.body.time = clock;
    a.body.progress = clock / duet.length;
    a.body.duet = Some(DuetView {
        id,
        role,
        partner: if role == DuetRole::Lead { 201 } else { 4 },
        anchor: Vec3::ZERO,
        yaw: 0.0,
        clock,
    });
}

fn counter() -> Scene {
    let id = DuetId::CounterBack;
    let whole = duet(id);
    let contact = whole.mark(Mark::Contact);
    let mut s = scene("counter", SWORD, whole.length + 0.25, move |t, a| {
        a.rotation = Quat::from_rotation_y(std::f32::consts::PI);
        if (0.0..whole.length).contains(&t) {
            hold(a, id, DuetRole::Lead, t);
        } else if t >= whole.length {
            let (feet, heading) = whole.root(DuetRole::Lead, whole.length);
            (a.position, a.rotation) = (feet, Quat::from_rotation_y(heading));
        }
        if t > contact {
            a.body.look_at = Some(Vec3::new(0.1, 1.5, -1.6));
        }
    });
    s.other = Some(Box::new(move |t, a| {
        let (feet, heading) = whole.root(DuetRole::Partner, contact);
        a.position = feet - Vec3::Z * 0.5 * (1.0 - smoothstep(-0.25, contact, t));
        a.rotation = Quat::from_rotation_y(heading);
        // The blow lands at two thirds of the swing.
        let swing = 0.95;
        act(
            a,
            Motion::EnemyAttack { variant: 4 },
            swing / 0.66,
            t - contact + swing,
        );
        if t >= contact {
            hold(a, id, DuetRole::Partner, t.min(whole.length));
        }
    }));
    s.lead = 1.2;
    s.camera = Box::new(|_| Vec3::new(0.0, 0.0, -0.5));
    s
}

fn throw(name: &'static str, id: DuetId) -> Scene {
    let whole: &'static Duet = duet(id);
    let (grip, release) = (whole.mark(Mark::Grip), whole.mark(Mark::Release));
    let mut s = scene(name, SWORD, 1.6, move |t, a| {
        a.loadout.sword_out = if t < 0.0 || t > whole.mark(Mark::Free) {
            1.0
        } else {
            0.0
        };
        let approach = Vec3::Z * 0.8 * (1.0 - smoothstep(0.0, grip, t));
        a.position = whole.root(DuetRole::Lead, 0.0).0 + approach;
        if (0.0..whole.length).contains(&t) {
            hold(a, id, DuetRole::Lead, t);
            a.position += approach;
        } else if t >= whole.length {
            let (feet, heading) = whole.root(DuetRole::Lead, whole.length);
            (a.position, a.rotation) = (feet, Quat::from_rotation_y(heading));
        }
    });
    s.other = Some(Box::new(move |t, a| {
        let (feet, heading) = whole.root(DuetRole::Partner, grip);
        (a.position, a.rotation) = (feet, Quat::from_rotation_y(heading));
        a.loadout.disarmed = t >= grip;
        if (grip..release).contains(&t) {
            hold(a, id, DuetRole::Partner, t);
        } else if t >= release {
            let (from, heading) = whole.root(DuetRole::Partner, release);
            let way = whole
                .departure(Mark::Release)
                .with_y(0.0)
                .normalize_or(Vec3::NEG_Z);
            let velocity = way * 11.0 + Vec3::Y * 3.0;
            let k = t - release;
            let height = from.y + velocity.y * k - 0.5 * THROWN_GRAVITY * k * k;
            let landed = {
                let b = velocity.y;
                (b + (b * b + 2.0 * THROWN_GRAVITY * from.y).sqrt()) / THROWN_GRAVITY
            };
            a.rotation = Quat::from_rotation_y(heading);
            if k < landed {
                moving(a, velocity.with_y(0.0), k);
                a.position += from.with_y(height);
                a.body.velocity.y = velocity.y - THROWN_GRAVITY * k;
                a.body.grounded = false;
                (a.body.motion, a.body.time) = (Motion::Thrown, k);
            } else {
                a.position = (from + velocity * landed).with_y(0.0);
                act(a, Motion::Knockdown, 1.5, k - landed);
            }
        }
    }));
    s.camera = Box::new(|_| Vec3::ZERO);
    s
}
