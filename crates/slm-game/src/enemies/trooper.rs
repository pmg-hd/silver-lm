//! Iron Syndicate rifleman: patrols, suspects, calls for help and fights from cover.

use std::sync::OnceLock;

use glam::{Quat, Vec3};
use slm_core::events::GameEvent;
use slm_core::math::{Rng, flat, yaw_forward};
use slm_core::view::ActorId;
use slm_level::{Look, Shape};

use super::Scene;
use super::body::{Act, Enemy, firm};
use crate::combat::shots::Bullet;
use crate::combat::tuning as t;
use crate::physics::group;

/// Muzzle over the feet of a standing trooper.
const MUZZLE: f32 = 1.46;
/// Below this distance the rifle is useless.
const BATON_FROM: f32 = 2.4;

/// Wind-up, glint and rounds of a rifle or a drone.
#[derive(Clone, Copy, Debug)]
pub(super) struct Gun {
    pub windup: f32,
    pub rounds: u8,
    pub gap: f32,
    /// Seconds the weapon stays up after the last round.
    pub lower: f32,
    pub damage: f32,
    pub spread: f32,
    /// Seconds the bullet needs to reach her, as last measured.
    flight: f32,
    glinted: bool,
}

impl Gun {
    pub const RIFLE: Gun = Gun {
        windup: t::TROOPER_WINDUP,
        rounds: t::TROOPER_BURST,
        gap: t::TROOPER_BURST_GAP,
        lower: t::TROOPER_LOWER,
        damage: t::BULLET_DAMAGE,
        spread: t::TROOPER_SPREAD,
        flight: 0.0,
        glinted: false,
    };
    pub const BOLT: Gun = Gun {
        windup: t::DRONE_WINDUP,
        rounds: 1,
        gap: 0.0,
        lower: 0.35,
        damage: t::BOLT_DAMAGE,
        spread: 0.0,
        ..Self::RIFLE
    };

    pub fn ready(&mut self) {
        self.glinted = false;
        self.flight = 0.0;
    }

    pub fn contact_in(&self, time: f32) -> Option<f32> {
        Some(self.windup + self.flight - time).filter(|s| *s > 0.0)
    }

    /// Runs one burst from `muzzle` along `me.aim`. True once the weapon is down again.
    pub fn step(&mut self, me: &mut Enemy, scene: &mut Scene, muzzle: Vec3, fired: u8) -> bool {
        let dt = scene.dt;
        let target = if me.clue_age < 0.2 {
            scene.prey.center
        } else {
            me.clue
        };
        let wanted = (target - muzzle).normalize_or(me.facing());
        // Follows her while it winds up and commits at the end: running sideways is a dodge.
        let grip = if me.time < self.windup - 0.12 {
            10.0
        } else {
            3.5
        };
        let aim = me.aim.unwrap_or(me.facing());
        let aim = aim.lerp(wanted, 1.0 - (-grip * dt).exp());
        let aim = aim.normalize_or(wanted);
        me.aim = Some(aim);
        me.face(aim, 9.0, dt);

        if !self.glinted {
            let distance = (target.distance(muzzle) - 0.35).max(0.0);
            self.flight = distance / t::BULLET_SPEED;
            if me.time >= self.windup + self.flight - t::PARRY_LEAD {
                self.glinted = true;
                scene.events.push(GameEvent::EnemyTelegraph {
                    pos: muzzle,
                    unblockable: false,
                });
            }
        }
        if fired < self.rounds && me.time >= self.windup + fired as f32 * self.gap {
            let dir = scatter(&mut me.rng, aim, self.spread * fired.min(1) as f32);
            scene
                .bullets
                .push(Bullet::from_enemy(me.id, muzzle, dir, self.damage));
            scene.events.push(GameEvent::EnemyShot { muzzle, dir });
            me.kick();
            me.act = Act::Aim { fired: fired + 1 };
        }
        let last = self.windup + (self.rounds - 1) as f32 * self.gap;
        me.time >= last + self.lower
    }
}

fn scatter(rng: &mut Rng, dir: Vec3, spread: f32) -> Vec3 {
    let off = rng.in_circle(spread);
    let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = side.cross(dir);
    (dir + side * off.x + up * off.y).normalize_or(dir)
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Trooper {
    patience: f32,
    gun: Gun,
    /// Next point of the patrol and seconds left standing at the current one.
    leg: usize,
    wait: f32,
    /// Where it is taking cover.
    post: Option<Vec3>,
    /// Seconds until it looks for a better place.
    settle: f32,
    side: f32,
}

impl Default for Trooper {
    fn default() -> Self {
        Self {
            patience: 0.9,
            gun: Gun::RIFLE,
            leg: 0,
            wait: 1.0,
            post: None,
            settle: 0.0,
            side: 1.0,
        }
    }
}

impl Trooper {
    pub fn contact_in(&self, time: f32) -> Option<f32> {
        self.gun.contact_in(time)
    }

    pub fn step(&mut self, me: &mut Enemy, scene: &mut Scene) {
        match me.act {
            Act::Swing(swing) => {
                if me.swing(scene, &swing) {
                    self.rest(me);
                }
            }
            Act::Aim { fired } => {
                me.steer(scene, Vec3::ZERO);
                let muzzle = me.pos + Vec3::Y * MUZZLE + me.facing() * 0.65;
                if self.gun.step(me, scene, muzzle, fired) {
                    self.rest(me);
                }
            }
            _ if me.alert => self.fight(me, scene),
            _ if me.awareness >= t::SUSPICION || (me.searching && me.awareness > 0.12) => {
                self.search(me, scene);
            }
            _ => self.patrol(me, scene),
        }
    }

    fn rest(&mut self, me: &mut Enemy) {
        let [min, max] = t::TROOPER_PATIENCE;
        self.patience = me.rng.range(min, max);
        self.side = -self.side;
        me.aim = None;
        me.enter(Act::Free);
    }

    fn patrol(&mut self, me: &mut Enemy, scene: &mut Scene) {
        me.searching = false;
        me.low = false;
        me.aim = None;
        let goal = me.home.route[self.leg % me.home.route.len()];
        if flat(goal - me.pos).length() > 0.35 {
            me.go(scene, goal, t::TROOPER_WALK);
            let heading = flat(me.vel);
            me.face(heading, 5.0, scene.dt);
            return;
        }
        me.steer(scene, Vec3::ZERO);
        // Looks from side to side while it stands.
        let last = self.leg % me.home.route.len() == me.home.route.len() - 1;
        let base = if last {
            yaw_forward(me.home.yaw)
        } else {
            me.facing()
        };
        let scan = if last {
            (self.wait * 1.1).sin() * 0.5
        } else {
            0.0
        };
        me.face(Quat::from_rotation_y(scan) * base, 2.0, scene.dt);
        self.wait -= scene.dt;
        if self.wait <= 0.0 {
            self.wait = me.rng.range(2.0, 4.0);
            self.leg += 1;
        }
    }

    fn search(&mut self, me: &mut Enemy, scene: &mut Scene) {
        me.searching = true;
        let to = flat(me.clue - me.pos);
        // Turns first, then goes and looks if it insists.
        if me.awareness > 0.55 && to.length() > 2.0 {
            me.go(scene, me.clue, t::TROOPER_WALK * 1.2);
        } else {
            me.steer(scene, Vec3::ZERO);
        }
        me.face(to, 3.5, scene.dt);
    }

    fn fight(&mut self, me: &mut Enemy, scene: &mut Scene) {
        self.patience -= scene.dt;
        self.settle -= scene.dt;
        me.searching = false;
        let to = flat(scene.prey.feet - me.pos);
        let distance = to.length();
        if scene.prey.out {
            me.low = false;
            me.aim = None;
            return me.steer(scene, Vec3::ZERO);
        }
        let near = distance < BATON_FROM && (scene.prey.feet.y - me.pos.y).abs() < 1.2;
        if near && self.patience < 0.6 && scene.tokens.take(me.id) {
            return me.begin(t::TROOPER_BATON);
        }
        let sees = me.sees(scene);
        let standing = me.pos + Vec3::Y * MUZZLE;
        let clear = scene
            .physics
            .clear(standing, scene.prey.head, group::OPAQUE);
        let ready = self.patience <= 0.0 && distance < t::TROOPER_RANGE && !near;
        if ready && sees && clear && scene.tokens.take(me.id) {
            self.gun.ready();
            me.low = false;
            me.aim = Some(me.facing());
            return me.enter(Act::Aim { fired: 0 });
        }

        if self.settle <= 0.0 {
            self.settle = me.rng.range(3.0, 5.0);
            self.post = find_cover(me.pos, scene, me.id);
        }
        // Rifle at the ready, pointing at her.
        me.aim = Some(to.normalize_or(me.facing()));
        match self.post {
            Some(post) if distance > 4.0 => {
                let there = flat(post - me.pos).length();
                me.low = there < 0.5 && self.patience > 0.25;
                if there > 0.3 {
                    me.go(scene, post, t::TROOPER_RUN);
                    let look = if there > 3.0 { flat(me.vel) } else { to };
                    me.face(look, 8.0, scene.dt);
                } else {
                    me.steer(scene, Vec3::ZERO);
                    me.face(to, 6.0, scene.dt);
                }
            }
            _ if !sees && me.clue_age > 1.5 => {
                me.low = false;
                me.go(scene, me.clue, t::TROOPER_RUN * 0.8);
                me.face(to, 5.0, scene.dt);
            }
            _ => {
                me.low = false;
                me.circle(scene, 6.5, 13.0, t::TROOPER_RUN * 0.6, self.side);
            }
        }
    }
}

/// Places next to low walls and crates where somebody can crouch. The height is the ground's.
fn posts() -> &'static [Vec3] {
    static POSTS: OnceLock<Vec<Vec3>> = OnceLock::new();
    POSTS.get_or_init(|| {
        let mut posts = Vec::new();
        for solid in &slm_level::layout().solids {
            let Shape::Box(half) = solid.shape else {
                continue;
            };
            let along: &[f32] = match solid.look {
                Look::LowWall => &[-0.6, 0.0, 0.6],
                Look::Crate => &[0.0],
                _ => continue,
            };
            for &k in along {
                for side in [-1.0, 1.0] {
                    let local = Vec3::new(half.x * k, 0.0, side * (half.z + 0.5));
                    let at = solid.position + solid.rotation * local;
                    posts.push(slm_level::terrain::point(at.x, at.z));
                }
            }
        }
        posts
    })
}

/// Closest post that hides a crouching body from Silver and lets a standing one see her.
fn find_cover(from: Vec3, scene: &Scene, me: ActorId) -> Option<Vec3> {
    let eye = scene.prey.head;
    let taken = |post: Vec3| {
        scene
            .peers
            .iter()
            .any(|(id, pos, _)| *id != me && pos.distance(post) < 1.6)
    };
    posts()
        .iter()
        .copied()
        .filter(|post| {
            let range = post.distance(scene.prey.feet);
            (6.0..20.0).contains(&range) && post.distance(from) < 13.0
        })
        .filter(|post| {
            let hidden = !scene
                .physics
                .clear(eye, *post + Vec3::Y * 0.7, group::OPAQUE);
            let sees = scene
                .physics
                .clear(eye, *post + Vec3::Y * 1.55, group::OPAQUE);
            hidden
                && sees
                && !taken(*post)
                && firm(scene.physics, crate::motor::Stance::STAND, *post)
        })
        .min_by(|a, b| {
            let cost =
                |p: &Vec3| p.distance(from) + (p.distance(scene.prey.feet) - 11.0).abs() * 0.6;
            cost(a).total_cmp(&cost(b))
        })
}
