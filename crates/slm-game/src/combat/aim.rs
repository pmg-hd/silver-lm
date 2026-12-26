//! Who Silver means: soft lock of the sword, soft aim of the pistols and the explicit lock-on.
//!
//! None of it moves the camera. The sword turns her body, the pistols bend the shot.

use glam::Vec3;
use slm_core::math::flat;
use slm_core::view::{ActorId, ActorKind};

use super::tuning as t;
use crate::enemies::{Act, Enemies, Enemy};
use crate::player::ViewDir;

/// An enemy as Silver's moves see it.
#[derive(Clone, Copy, Debug)]
pub struct Foe {
    pub id: ActorId,
    pub kind: ActorKind,
    pub feet: Vec3,
    pub center: Vec3,
    pub velocity: Vec3,
    pub facing: Vec3,
    pub height: f32,
    pub radius: f32,
    /// Where a well aimed bullet goes.
    pub weak: Option<Vec3>,
    /// Guard broken.
    pub open: bool,
    pub juggled: bool,
    /// Has not noticed her.
    pub unaware: bool,
    pub alert: bool,
    /// Explicitly locked by the player.
    pub locked: bool,
}

impl Foe {
    fn new(e: &Enemy, lock: Option<ActorId>) -> Self {
        let stance = e.stance();
        Self {
            id: e.id,
            kind: e.kind,
            feet: if e.kind == ActorKind::Drone {
                e.pos - Vec3::Y * 0.9
            } else {
                e.pos
            },
            center: e.center(),
            velocity: e.vel,
            facing: e.facing(),
            height: stance.height,
            radius: stance.radius,
            weak: e.weak_point(),
            open: e.is_open(),
            juggled: e.is_juggled(),
            unaware: e.unaware(),
            alert: e.alert,
            locked: lock == Some(e.id),
        }
    }

    /// Distance between the skin of the enemy and the axis of a body at `from`, on the ground.
    pub fn gap(&self, from: Vec3) -> f32 {
        flat(self.center - from).length() - self.radius
    }

    /// Reachable by a sword from `feet` without flying.
    fn level_with(&self, feet: Vec3) -> bool {
        (-1.6..2.1).contains(&(self.feet.y - feet.y))
    }
}

/// Everybody a cut or a bullet can be meant for.
pub fn foes(enemies: &Enemies, lock: Option<ActorId>) -> Vec<Foe> {
    enemies
        .iter()
        .filter(|e| e.alive() && !matches!(e.act, Act::Dormant | Act::Rising | Act::Seized))
        .map(|e| Foe::new(e, lock))
        .collect()
}

/// Everybody the view can be locked on: a statue counts from the moment it stirs.
pub fn lockable(enemies: &Enemies, lock: Option<ActorId>) -> Vec<Foe> {
    enemies
        .iter()
        .filter(|e| e.alive() && !matches!(e.act, Act::Dormant))
        .map(|e| Foe::new(e, lock))
        .collect()
}

/// Most relevant enemy for a cut that starts at `feet`. The stick decides if it is tilted, then
/// closeness and where she and the player look.
pub fn for_sword(
    foes: &[Foe],
    feet: Vec3,
    wish: Vec3,
    facing: Vec3,
    view: Vec3,
    airborne: bool,
) -> Option<Foe> {
    let steered = wish.length() > 0.3;
    let cost = |foe: &Foe| {
        let gap = foe.gap(feet);
        let within = if foe.locked { 1.6 } else { 1.0 } * t::MAGNET_RANGE;
        let reachable = foe.level_with(feet) || (airborne && (foe.feet.y - feet.y).abs() < 3.2);
        if gap > within || !reachable {
            return None;
        }
        let to = flat(foe.center - feet).normalize_or(facing);
        let off = if steered {
            to.angle_between(wish)
        } else {
            to.angle_between(facing).min(to.angle_between(flat(view)))
        };
        // Pushing the stick away from everybody is a wish to cut the air.
        if steered && off > 1.35 && gap > 1.2 && !foe.locked {
            return None;
        }
        let bonus = if foe.locked { 10.0 } else { 0.0 } + if foe.unaware { 0.0 } else { 0.4 };
        Some(gap.max(0.0) / t::MAGNET_RANGE + off * 0.55 - bonus)
    };
    foes.iter()
        .filter_map(|f| Some((cost(f)?, f)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, f)| *f)
}

/// Enemy closest to the centre of the view, if it is inside the soft cone, and the point of it a
/// bullet should go to. `current` is kept a little longer so that the aim does not jump.
pub fn for_pistols(
    foes: &[Foe],
    view: ViewDir,
    current: Option<ActorId>,
    wide: bool,
    clear: impl Fn(Vec3) -> bool,
) -> Option<(Foe, Vec3)> {
    // In a fight the help is for the fight. Whoever knows nothing of it is only shot at by
    // pointing right at him.
    let fighting = foes.iter().any(|f| f.alert);
    let mut best: Option<(f32, Foe, Vec3)> = None;
    for foe in foes {
        if fighting && foe.unaware && !foe.locked {
            continue;
        }
        let to = foe.center - view.eye;
        let distance = to.length();
        if distance > t::SHOT_RANGE || distance < 0.5 {
            continue;
        }
        // Wider for big and close targets: the cone is measured from the edge of the body.
        let size = (foe.height * 0.4 / distance).atan();
        let angle = (to.angle_between(view.forward) - size).max(0.0);
        let mut cone = if wide { 0.9 } else { t::SOFT_AIM };
        if current == Some(foe.id) || foe.locked {
            cone += t::SOFT_AIM_STICKY;
        }
        let score = angle + distance * 0.002 - if foe.locked { 0.2 } else { 0.0 };
        if angle > cone || best.as_ref().is_some_and(|(s, ..)| *s <= score) {
            continue;
        }
        let point = aim_point(foe, view);
        if clear(point) || clear(foe.center) {
            best = Some((score, *foe, point));
        }
    }
    best.map(|(_, foe, point)| (foe, point))
}

/// Exposed cores and lenses draw the aim; a head has to be meant.
fn aim_point(foe: &Foe, view: ViewDir) -> Vec3 {
    let Some(weak) = foe.weak else {
        return foe.center;
    };
    let off = |p: Vec3| (p - view.eye).angle_between(view.forward);
    if foe.kind != ActorKind::Trooper || off(weak) < off(foe.center) * 0.6 {
        weak
    } else {
        foe.center
    }
}

/// Target of the lock-on button.
pub fn for_lock(foes: &[Foe], view: ViewDir, not: Option<ActorId>, side: f32) -> Option<ActorId> {
    let right = view.forward.cross(Vec3::Y);
    foes.iter()
        .filter(|f| Some(f.id) != not && f.center.distance(view.eye) < 34.0)
        .filter_map(|f| {
            let to = f.center - view.eye;
            let angle = to.angle_between(view.forward);
            let sideways = side == 0.0 || to.dot(right) * side > 0.0;
            (angle < 0.75 && sideways).then_some((angle + to.length() * 0.012, f.id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}
