//! Scripted actors that exercise every motion the way the simulation drives them.

use glam::{Quat, Vec3};
use slm_core::view::{ActorKind, ActorView, BodyState, Fx, Loadout, Motion, Side, SwitchAttack};

mod pairs;

/// Writes the state of an actor at a moment.
pub type Script = Box<dyn Fn(f32, &mut ActorView)>;

/// A box of scenery: centre, half extents.
pub type Block = (Vec3, Vec3);

pub struct Scene {
    pub name: &'static str,
    pub kind: ActorKind,
    pub loadout: Loadout,
    /// Seconds shown, after a lead-in that warms up blending and springs.
    pub seconds: f32,
    pub lead: f32,
    /// Position and state at `t` seconds; negative during the lead-in.
    pub script: Script,
    pub blocks: Vec<Block>,
    /// A soldier who takes part.
    pub other: Option<Script>,
    /// Where the camera of a scene for two looks at, by second.
    pub camera: Box<dyn Fn(f32) -> Vec3>,
}

impl Scene {
    pub fn camera(&self, t: f32) -> Vec3 {
        (self.camera)(t)
    }

    pub fn second(&self, t: f32) -> Option<ActorView> {
        let script = self.other.as_ref()?;
        let mut actor = ActorView {
            id: 201,
            kind: ActorKind::Trooper,
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            body: BodyState::default(),
            loadout: Loadout::default(),
            fx: Fx::default(),
        };
        script(t, &mut actor);
        Some(actor)
    }

    pub fn actor(&self, t: f32) -> ActorView {
        let mut actor = ActorView {
            id: 4,
            kind: self.kind,
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            body: BodyState::default(),
            loadout: self.loadout,
            fx: Fx::default(),
        };
        (self.script)(t, &mut actor);
        actor
    }

    /// Top of the highest block under a point, or the floor.
    pub fn ground(&self, p: Vec3) -> Option<(f32, Vec3)> {
        let mut height = if self.name.contains("air") || self.name.contains("swing") {
            None
        } else {
            Some(0.0f32)
        };
        for (center, half) in &self.blocks {
            let d = (p - *center).abs();
            let top = center.y + half.y;
            if d.x <= half.x && d.z <= half.z && top <= p.y {
                height = Some(height.unwrap_or(top).max(top));
            }
        }
        height.filter(|h| *h <= p.y).map(|h| (h, Vec3::Y))
    }
}

const BARE: Loadout = Loadout {
    unarmed: false,
    has_sword: true,
    has_pistols: true,
    sword_out: 0.0,
    pistols_out: 0.0,
    blade_charge: 0.0,
    blade_trail: 0.0,
    shield: false,
    disarmed: false,
};
const FISTS: Loadout = Loadout {
    unarmed: true,
    ..BARE
};
const SWORD: Loadout = Loadout {
    sword_out: 1.0,
    ..BARE
};
const PISTOLS: Loadout = Loadout {
    pistols_out: 1.0,
    ..BARE
};

fn scene(
    name: &'static str,
    loadout: Loadout,
    seconds: f32,
    script: impl Fn(f32, &mut ActorView) + 'static,
) -> Scene {
    Scene {
        name,
        kind: ActorKind::Silver,
        loadout,
        seconds,
        lead: 0.5,
        script: Box::new(script),
        blocks: Vec::new(),
        other: None,
        camera: Box::new(|_| Vec3::ZERO),
    }
}

/// Constant velocity along the ground.
fn moving(actor: &mut ActorView, velocity: Vec3, t: f32) {
    actor.body.velocity = velocity;
    actor.position = velocity * t;
}

/// Plays `motion` for `duration` seconds from standing, and returns to the ground afterwards.
fn acting(name: &'static str, loadout: Loadout, motion: Motion, duration: f32) -> Scene {
    scene(name, loadout, duration + 0.25, move |t, a| {
        act(a, motion, duration, t)
    })
}

fn act(a: &mut ActorView, motion: Motion, duration: f32, t: f32) {
    if t >= 0.0 && t < duration {
        (a.body.motion, a.body.time, a.body.progress) = (motion, t, t / duration);
    }
}

pub fn all() -> Vec<Scene> {
    let mut scenes = ground();
    scenes.extend(traversal());
    scenes.extend(combat());
    scenes.extend(story());
    scenes.extend(enemies());
    scenes.extend(pairs::all());
    scenes
}

fn ground() -> Vec<Scene> {
    let steady = |name, loadout, speed: f32, seconds| {
        let mut s = scene(name, loadout, seconds, move |t, a| {
            moving(a, Vec3::NEG_Z * speed, t)
        });
        s.lead = 1.0;
        s
    };
    let strafe = |name, velocity: Vec3| {
        let mut s = scene(name, PISTOLS, 0.9, move |t, a| {
            moving(a, velocity, t);
            a.body.aim = Some(Vec3::new(0.0, 0.05, -1.0).normalize());
        });
        s.lead = 1.0;
        s
    };
    let stairs = {
        let mut s = scene("stairs", BARE, 1.2, |t, a| {
            moving(a, Vec3::NEG_Z * 2.2, t);
            let steps = (-a.position.z / 0.32).floor().max(0.0);
            a.position.y = steps * 0.16;
        });
        s.lead = 1.0;
        s.blocks = (0..12)
            .map(|i| {
                (
                    Vec3::new(0.0, 0.08 * i as f32, -0.32 * i as f32 - 0.16),
                    Vec3::new(0.7, 0.08 * i as f32, 0.16),
                )
            })
            .collect();
        s
    };
    vec![
        scene("idle", BARE, 7.0, |_, _| {}),
        scene("idle sword", SWORD, 7.0, |_, _| {}),
        scene("idle pistols", PISTOLS, 2.0, |_, _| {}),
        scene("draw sword", FISTS, 0.22, |t, a| {
            a.loadout.unarmed = t < 0.0;
            a.loadout.sword_out = (t / 0.22).clamp(0.0, 1.0);
        }),
        scene("draw pistols", FISTS, 0.22, |t, a| {
            a.loadout.unarmed = t < 0.0;
            a.loadout.pistols_out = (t / 0.22).clamp(0.0, 1.0);
        }),
        scene("switch weapons", SWORD, 0.38, |t, a| {
            a.loadout.sword_out = (1.0 - t / 0.16).clamp(0.0, 1.0);
            a.loadout.pistols_out = ((t - 0.16) / 0.22).clamp(0.0, 1.0);
        }),
        scene("switch running", SWORD, 0.32, |t, a| {
            moving(a, Vec3::NEG_Z * 7.0, t);
            a.loadout.sword_out = (1.0 - t / 0.16).clamp(0.0, 1.0);
            a.loadout.pistols_out = (t / 0.16 - 1.0).clamp(0.0, 1.0);
        }),
        scene("idle look", BARE, 2.0, |t, a| {
            a.body.look_at = Some(Vec3::new(5.0 * (t * 3.0).sin(), 2.0, -2.0));
        }),
        steady("walk", BARE, 2.0, 1.0),
        steady("jog", BARE, 5.4, 0.75),
        steady("sprint", BARE, 8.4, 0.65),
        steady("walk sword", SWORD, 2.0, 1.0),
        steady("jog sword", SWORD, 5.4, 0.75),
        steady("sprint sword", SWORD, 8.4, 0.65),
        scene("start stop", BARE, 1.6, |t, a| {
            let v = if t > 0.0 && t < 0.8 {
                (t * 6.0).min(1.0) * 5.4
            } else {
                0.0
            };
            a.body.velocity = Vec3::NEG_Z * v;
            let d = if t < 0.0 {
                0.0
            } else if t < 1.0 / 6.0 {
                16.2 * t * t
            } else {
                0.45 + (t.min(0.8) - 1.0 / 6.0) * 5.4
            };
            a.position = Vec3::NEG_Z * d;
        }),
        scene("turn", BARE, 1.0, |t, a| {
            let yaw = t * 3.0;
            a.rotation = Quat::from_rotation_y(yaw);
            let r = 5.4 / 3.0;
            a.position = Vec3::new(r * yaw.cos() - r, 0.0, -r * yaw.sin());
            a.body.velocity = a.rotation * Vec3::NEG_Z * 5.4;
        }),
        scene("turn in place", BARE, 1.2, |t, a| {
            a.rotation = Quat::from_rotation_y((t * 3.0).clamp(0.0, 1.57));
        }),
        stairs,
        scene("crouch idle", BARE, 1.5, |_, a| {
            a.body.motion = Motion::Crouch
        }),
        {
            let mut s = scene("crouch walk", BARE, 1.0, |t, a| {
                moving(a, Vec3::NEG_Z * 2.0, t);
                a.body.motion = Motion::Crouch;
            });
            s.lead = 1.0;
            s
        },
        scene("aim", PISTOLS, 1.2, |t, a| {
            let yaw = 0.8 * (t * 2.6).sin();
            a.body.aim = (t > 0.0)
                .then(|| Vec3::new(yaw.sin(), 0.35 * (t * 4.0).sin(), -yaw.cos()).normalize());
            let shot = t.rem_euclid(0.3);
            a.body.recoil = [shot, (t + 0.15).rem_euclid(0.3)];
        }),
        strafe("strafe right", Vec3::X * 3.4),
        strafe("strafe left", Vec3::NEG_X * 3.4),
        strafe("strafe back", Vec3::Z * 3.0),
        strafe("strafe diagonal", Vec3::new(2.4, 0.0, -2.4)),
    ]
}

fn traversal() -> Vec<Scene> {
    let jump = |name, speed: f32, loadout| {
        scene(name, loadout, 1.35, move |t, a| {
            a.body.velocity = Vec3::NEG_Z * speed;
            a.position = Vec3::NEG_Z * speed * t;
            let (v0, g) = (7.0, 17.0);
            let air = 2.0 * v0 / g;
            if t >= 0.0 && t < air {
                a.position.y = v0 * t - 0.5 * g * t * t;
                a.body.velocity.y = v0 - g * t;
                a.body.grounded = false;
                let takeoff = 0.14;
                (a.body.motion, a.body.time) = if t < takeoff {
                    (Motion::JumpStart, t)
                } else {
                    (Motion::Air, t - takeoff)
                };
                a.body.progress = 0.0;
            } else if t >= air && t < air + 0.22 && speed < 1.0 {
                (a.body.motion, a.body.time) = (Motion::Land { hard: false }, t - air);
                a.body.progress = (t - air) / 0.22;
            }
        })
    };
    let wall = |name, side: Side, x: f32| {
        let mut s = scene(name, BARE, 0.9, move |t, a| {
            moving(a, Vec3::NEG_Z * 7.0, t);
            if t >= 0.0 {
                a.body.motion = Motion::WallRun { side };
                a.body.time = t;
                a.body.grounded = false;
                a.position.y = 0.6;
            }
        });
        s.blocks = vec![(Vec3::new(x, 1.5, -4.0), Vec3::new(0.05, 1.5, 12.0))];
        s
    };
    let edge = |t: f32, a: &mut ActorView, motion, duration: f32| {
        // The edge is 1.9 m above the hanging feet, the wall plane at z = -0.32.
        let feet = Vec3::new(0.0, 0.3, 0.0);
        let holds = [Vec3::new(-0.21, 2.18, -0.37), Vec3::new(0.21, 2.18, -0.37)];
        a.position = feet;
        a.body.grounded = false;
        a.body.motion = Motion::LedgeHang;
        a.body.time = (t + 0.5).max(0.0);
        a.body.hand_holds = Some(holds);
        if motion == Motion::LedgeClimb && t >= 0.0 {
            let p = (t / duration).min(1.0);
            let up = slm_core::math::smoothstep(0.0, 0.75, p) * 1.88;
            let ahead = slm_core::math::smoothstep(0.55, 1.0, p) * 0.75;
            a.position = feet + Vec3::new(0.0, up, -ahead);
            (a.body.motion, a.body.time, a.body.progress) = (motion, t, p);
            a.body.hand_holds = (p < 0.7).then_some(holds);
            if t > duration {
                a.body = BodyState::default();
            }
        }
    };
    let cliff = vec![(Vec3::new(0.0, 1.09, -1.32), Vec3::new(0.8, 1.09, 1.0))];
    let mut hang = scene("ledge hang", BARE, 1.0, move |t, a| {
        edge(t, a, Motion::LedgeHang, 1.0)
    });
    hang.blocks.clone_from(&cliff);
    let mut climb = scene("ledge climb", BARE, 0.85, move |t, a| {
        edge(t, a, Motion::LedgeClimb, 0.62)
    });
    climb.blocks = cliff;
    let mut vault = scene("vault", BARE, 0.75, |t, a| {
        moving(a, Vec3::NEG_Z * 5.0, t);
        let duration = 0.42;
        if t >= 0.0 && t < duration {
            let p = t / duration;
            act(a, Motion::Vault, duration, t);
            a.position.y = (p * std::f32::consts::PI).sin() * 0.75;
            let hold = |x: f32| Vec3::new(x, 0.95, -0.95);
            a.body.hand_holds = (0.12..0.72).contains(&p).then(|| [hold(-0.25), hold(0.25)]);
        }
    });
    vault.blocks = vec![(Vec3::new(0.0, 0.475, -1.05), Vec3::new(0.7, 0.475, 0.22))];

    let swing = scene("air swing", BARE, 1.6, |t, a| {
        let angle = -(t * 2.0 - 0.3).cos();
        let speed = 2.0 * (t * 2.0 - 0.3).sin() * 6.0;
        let anchor = Vec3::Y * 7.0;
        // The simulation lines the body up with part of the rope.
        let tilt = Quat::from_rotation_x(angle * 0.85);
        let bob = anchor - Vec3::new(0.0, angle.cos(), angle.sin()) * 6.0;
        let up = tilt * Vec3::Y;
        a.rotation = tilt;
        a.position = bob - up;
        a.body.velocity = Vec3::new(0.0, angle.sin(), -angle.cos()).normalize() * speed;
        a.body.motion = Motion::Swing;
        a.body.time = t + 0.5;
        a.body.grounded = false;
        a.body.reach = Some(a.position + up * 2.02);
    });
    let zip = scene("air zip", BARE, 0.7, |t, a| {
        let k = t.max(0.0) / 0.5;
        a.body.velocity = Vec3::new(0.0, 6.0 - 14.0 * k, -12.0);
        a.position = Vec3::new(
            0.0,
            6.0 * t.max(0.0) - 14.0 * t.max(0.0) * k * 0.5,
            -12.0 * t.max(0.0),
        );
        a.body.grounded = false;
        a.body.motion = Motion::Air;
        if t >= 0.0 && k < 1.0 {
            (a.body.motion, a.body.time, a.body.progress) = (Motion::Zip, t, k);
            a.body.reach = (k < 0.84).then(|| a.position + Vec3::new(0.17, 1.6, -0.5));
        }
    });
    let mut pull = scene("pull", BARE, 1.4, |t, a| {
        act(a, Motion::Pull, 1.25, t);
        a.body.reach = Some(Vec3::new(0.17, 1.75, -0.55));
    });
    pull.lead = 0.4;
    let water = |name, motion: Motion, velocity: Vec3| {
        // Show one full stroke at the simulation's cruising cadence.
        let mut s = scene(name, BARE, 1.0 / 0.60, move |t, a| {
            a.body.velocity = velocity;
            a.position = velocity * t + Vec3::Y * 0.1;
            a.body.motion = motion;
            a.body.time = t + 1.0;
            a.body.progress = (a.body.time * 0.60).rem_euclid(1.0);
            a.body.grounded = false;
        });
        s.lead = 1.0;
        if motion == Motion::Swim {
            s.blocks = vec![(Vec3::new(1.5, 1.52, -4.0), Vec3::new(0.3, 0.008, 9.0))];
        }
        s
    };
    vec![
        jump("jump", 0.0, BARE),
        jump("jump run", 6.0, BARE),
        jump("jump run sword", 6.0, SWORD),
        scene("air fall", BARE, 1.0, |t, a| {
            a.body.motion = Motion::Air;
            a.body.time = t + 0.5;
            a.body.grounded = false;
            a.body.velocity = Vec3::new(0.0, -4.0 - 14.0 * t.max(0.0), -2.0);
            a.position.z = -2.0 * t;
        }),
        scene("land hard", BARE, 0.9, |t, a| {
            act(a, Motion::Land { hard: true }, 0.55, t)
        }),
        scene("land roll", SWORD, 0.7, |t, a| {
            moving(a, Vec3::NEG_Z * 6.0, t);
            act(a, Motion::LandRoll, 0.52, t);
        }),
        scene("slide", BARE, 1.3, |t, a| {
            moving(a, Vec3::NEG_Z * 7.0, t);
            act(a, Motion::Slide, 0.85, t);
        }),
        wall("wall run right", Side::Right, 0.40),
        wall("wall run left", Side::Left, -0.40),
        hang,
        climb,
        vault,
        swing,
        zip,
        pull,
        water("swim idle", Motion::Swim, Vec3::ZERO),
        water("swim", Motion::Swim, Vec3::NEG_Z * 3.3),
        water("dive", Motion::Dive, Vec3::new(0.0, -1.8, -3.4)),
        water("dive up", Motion::Dive, Vec3::new(0.0, 2.8, -2.0)),
        water("dive idle", Motion::Dive, Vec3::ZERO),
    ]
}

fn combat() -> Vec<Scene> {
    let aloft = |name, motion: Motion, duration: f32| {
        scene(name, SWORD, duration + 0.2, move |t, a| {
            a.body.grounded = false;
            a.body.motion = Motion::Air;
            a.body.time = 1.0;
            a.position.y = 0.5;
            act(a, motion, duration, t);
        })
    };
    let cut = |name, from: Loadout, attack| {
        scene(name, from, 0.46, move |t, a| {
            act(a, Motion::Light { step: 0 }, 0.46, t);
            if matches!(a.body.motion, Motion::Light { .. }) {
                a.body.switch_attack = Some(attack);
            }
            a.loadout.unarmed = from.unarmed && t < 0.0;
            a.loadout.pistols_out = (from.pistols_out - t / 0.05).clamp(0.0, from.pistols_out);
            a.loadout.sword_out = (t / 0.05 - from.pistols_out).clamp(0.0, 1.0);
        })
    };
    vec![
        cut("switch rise", FISTS, SwitchAttack::RisingSlash),
        cut("switch lunge", PISTOLS, SwitchAttack::LungeSlash),
        scene("switch flip", FISTS, 0.56, |t, a| {
            a.loadout.unarmed = t < 0.0;
            a.loadout.pistols_out = (t / 0.16).clamp(0.0, 1.0);
            act(a, Motion::Air, 0.56, t);
            let p = a.body.progress;
            if a.body.motion == Motion::Air {
                a.body.switch_attack = Some(SwitchAttack::Backflip);
                a.body.grounded = false;
                a.body.aim = (p >= 0.62).then_some(Vec3::new(0.0, -0.24, -0.97).normalize());
                a.position.y = 3.6 * p * (1.0 - p);
            }
        }),
        acting("jab", FISTS, Motion::Melee { step: 0 }, 0.38),
        acting("cross", FISTS, Motion::Melee { step: 1 }, 0.41),
        acting("spinning kick", FISTS, Motion::Melee { step: 2 }, 0.56),
        acting("cover", FISTS, Motion::ParryStance, 0.55),
        acting("light 0", SWORD, Motion::Light { step: 0 }, 0.55),
        acting("light 1", SWORD, Motion::Light { step: 1 }, 0.55),
        acting("light 2", SWORD, Motion::Light { step: 2 }, 0.65),
        acting("light 3", SWORD, Motion::Light { step: 3 }, 0.85),
        // The simulation turns her at once to somebody behind her.
        scene("light behind", SWORD, 0.8, |t, a| {
            act(a, Motion::Light { step: 0 }, 0.55, t);
            if t < 0.0 {
                a.rotation = Quat::from_rotation_y(2.8);
            }
        }),
        acting("launcher", SWORD, Motion::Launcher, 0.6),
        aloft("air light 0", Motion::AirLight { step: 0 }, 0.4),
        aloft("air light 1", Motion::AirLight { step: 1 }, 0.4),
        aloft("air light 2", Motion::AirLight { step: 2 }, 0.55),
        scene("plunge", SWORD, 1.0, |t, a| {
            a.position.y = (2.0 - t.max(0.0) * 4.0).max(0.0);
            a.body.motion = Motion::Air;
            a.body.grounded = t >= 0.5;
            if t >= 0.0 {
                (a.body.motion, a.body.time) = (Motion::Plunge, t);
                a.body.velocity.y = if t < 0.5 { -4.0 } else { 0.0 };
            }
        }),
        acting("parry stance", SWORD, Motion::ParryStance, 0.4),
        scene("parry deflect", SWORD, 0.8, |t, a| {
            if t < 0.0 {
                (a.body.motion, a.body.time) = (Motion::ParryStance, t + 0.5);
            }
            act(a, Motion::ParryDeflect, 0.5, t);
        }),
        dodge("dodge forward", Vec3::NEG_Z, SWORD),
        dodge("dodge back", Vec3::Z, BARE),
        dodge("dodge right", Vec3::X, PISTOLS),
        acting("takedown", SWORD, Motion::Takedown, 1.2),
        acting("hurt", BARE, Motion::Hurt, 0.35),
        acting("knockdown", BARE, Motion::Knockdown, 1.6),
        scene("death", BARE, 2.2, |t, a| act(a, Motion::Death, 9.0, t)),
    ]
}

fn dodge(name: &'static str, dir: Vec3, loadout: Loadout) -> Scene {
    scene(name, loadout, 0.6, move |t, a| {
        a.position = dir * 10.0 * t.clamp(0.0, 0.36);
        act(a, Motion::Dodge { dir }, 0.36, t);
        if a.body.motion != Motion::Ground {
            a.body.velocity = dir * 10.0;
        }
    })
}

fn story() -> Vec<Scene> {
    let none = Loadout::default();
    let mut wake = scene("wake", none, 3.7, |t, a| {
        act(a, Motion::Wake, 3.4, t.max(0.0));
        a.body.face.blink = if t < 0.6 { 1.0 } else { 0.0 };
    });
    wake.lead = 0.3;
    vec![
        wake,
        acting("interact", BARE, Motion::Interact, 1.0),
        scene("take sword", SWORD, 2.4, |t, a| {
            act(a, Motion::TakeSword, 2.2, t);
            a.loadout.sword_out = if t > 0.0 { 1.0 } else { 0.0 };
        }),
        scene("drink", BARE, 1.3, |t, a| act(a, Motion::Drink, 1.1, t)),
        scene("drink walk", BARE, 1.3, |t, a| {
            moving(a, Vec3::NEG_Z * 2.0, t);
            act(a, Motion::Drink, 1.1, t);
        }),
        scene("grapple shot", PISTOLS, 0.6, |t, a| {
            a.body.reach = (0.0..0.35)
                .contains(&t)
                .then_some(Vec3::new(0.3, 1.9, -0.45));
        }),
    ]
}

fn enemies() -> Vec<Scene> {
    let armed = Loadout {
        sword_out: 1.0,
        ..Loadout::default()
    };
    let shielded = Loadout {
        shield: true,
        ..armed
    };
    let of = |kind: ActorKind, mut s: Scene| {
        s.kind = kind;
        s
    };
    let guardian = ActorKind::Guardian;
    let trooper = ActorKind::Trooper;
    let mut scenes = vec![
        of(
            guardian,
            scene("g dormant", armed, 1.0, |_, a| {
                a.body.motion = Motion::Dormant
            }),
        ),
        of(
            guardian,
            scene("g wakes", armed, 1.2, |t, a| {
                a.body.motion = if t < 0.0 {
                    Motion::Dormant
                } else {
                    Motion::Ground
                };
            }),
        ),
        of(guardian, scene("g idle", armed, 2.5, |_, _| {})),
        of(
            guardian,
            scene("g walk", armed, 1.4, |t, a| moving(a, Vec3::NEG_Z * 2.2, t)),
        ),
        of(
            ActorKind::Warden,
            scene("w dormant", shielded, 1.0, |_, a| {
                a.body.motion = Motion::Dormant
            }),
        ),
        of(ActorKind::Warden, scene("w idle", shielded, 2.5, |_, _| {})),
        of(
            ActorKind::Warden,
            scene("w walk", shielded, 1.4, |t, a| {
                moving(a, Vec3::NEG_Z * 2.2, t)
            }),
        ),
        of(
            ActorKind::Warden,
            acting(
                "w attack 0",
                shielded,
                Motion::EnemyAttack { variant: 0 },
                1.6,
            ),
        ),
        of(
            ActorKind::Warden,
            acting(
                "w attack 3",
                shielded,
                Motion::EnemyAttack { variant: 3 },
                1.6,
            ),
        ),
        of(
            guardian,
            acting("g attack 0", armed, Motion::EnemyAttack { variant: 0 }, 1.5),
        ),
        of(
            guardian,
            acting("g attack 1", armed, Motion::EnemyAttack { variant: 1 }, 1.5),
        ),
        of(
            guardian,
            acting("g attack 2", armed, Motion::EnemyAttack { variant: 2 }, 1.8),
        ),
        of(guardian, acting("g stagger", armed, Motion::Stagger, 1.4)),
        of(
            guardian,
            scene("g juggled air", armed, 1.0, |t, a| {
                a.position.y = 1.0;
                a.body.grounded = false;
                act(a, Motion::Juggled, 5.0, t);
            }),
        ),
        of(
            guardian,
            scene("g death", armed, 2.6, |t, a| act(a, Motion::Death, 9.0, t)),
        ),
        of(trooper, scene("t idle", Loadout::default(), 2.0, |_, _| {})),
        of(
            trooper,
            scene("t walk", Loadout::default(), 1.2, |t, a| {
                moving(a, Vec3::NEG_Z * 1.6, t)
            }),
        ),
        of(
            trooper,
            scene("t run", Loadout::default(), 0.8, |t, a| {
                moving(a, Vec3::NEG_Z * 5.0, t)
            }),
        ),
        of(
            trooper,
            scene("t aim", Loadout::default(), 1.4, |t, a| {
                if t > 0.0 {
                    a.body.motion = Motion::EnemyAim;
                    a.body.time = t;
                    a.body.aim = Some(Vec3::new(0.3, 0.15 * (t * 3.0).sin(), -1.0).normalize());
                    a.body.recoil = [10.0, (t - 0.8).max(0.0) + if t < 0.8 { 10.0 } else { 0.0 }];
                }
            }),
        ),
        of(
            trooper,
            scene("t search", Loadout::default(), 5.0, |t, a| {
                if t > 0.0 {
                    a.body.motion = Motion::Search;
                    a.body.time = t;
                }
            }),
        ),
        of(
            trooper,
            acting(
                "t butt",
                Loadout::default(),
                Motion::EnemyAttack { variant: 0 },
                1.1,
            ),
        ),
        of(
            trooper,
            acting("t hurt", Loadout::default(), Motion::Hurt, 0.4),
        ),
        of(
            trooper,
            acting("t death", Loadout::default(), Motion::Death, 2.2),
        ),
        of(
            ActorKind::Soren,
            acting(
                "s attack",
                Loadout::default(),
                Motion::EnemyAttack { variant: 0 },
                1.4,
            ),
        ),
        of(
            ActorKind::Soren,
            scene("s idle", Loadout::default(), 2.0, |_, _| {}),
        ),
        of(
            ActorKind::Soren,
            scene("s walk", Loadout::default(), 1.1, |t, a| {
                moving(a, Vec3::NEG_Z * 1.5, t)
            }),
        ),
        of(
            ActorKind::Soren,
            scene("s talk", Loadout::default(), 7.0, |t, a| {
                if t > 0.0 {
                    a.body.motion = Motion::Talk;
                    a.body.time = t;
                }
            }),
        ),
    ];
    for s in &mut scenes {
        s.lead = 1.0;
    }
    scenes
}
