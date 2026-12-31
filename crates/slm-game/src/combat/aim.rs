//! Who Silver means: soft lock of the sword, soft aim of the pistols and the explicit lock-on.
//!
//! None of it moves the camera. The sword turns her body, the pistols bend the shot.

use glam::Vec3;
use slm_core::math::flat;
use slm_core::view::{ActorId, ActorKind};

use super::tuning as t;
use super::{Strike, StrikeKind};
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
    /// Seconds until his melee blow lands. A gunshot is not a blow.
    pub contact: Option<f32>,
    /// How far from him it still lands, in metres between the axes of both bodies.
    pub blow_range: f32,
    /// That blow cannot be parried.
    pub unblockable: bool,
    /// Can be seized and thrown.
    pub light: bool,
    /// Off balance for a moment.
    pub reeling: bool,
    /// Lying on the floor, or getting up.
    pub floored: bool,
    /// Off the ground and not by his own will: thrown up, or on his way along the beam.
    pub flying: bool,
}

impl Foe {
    fn new(e: &Enemy, lock: Option<ActorId>) -> Self {
        let stance = e.stance();
        let blow = e.blow_in();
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
            contact: blow.map(|(seconds, _)| seconds),
            blow_range: e.blow_range().unwrap_or(0.0),
            unblockable: blow.is_some_and(|(_, unblockable)| unblockable),
            light: e.is_light(),
            reeling: matches!(e.act, Act::Reel { .. } | Act::Hauled { .. }),
            floored: matches!(e.act, Act::Floored { .. }),
            flying: matches!(e.act, Act::Juggled | Act::Hauled { .. }),
        }
    }

    /// Distance between the skin of the enemy and the axis of a body at `from`, on the ground.
    pub fn gap(&self, from: Vec3) -> f32 {
        flat(self.center - from).length() - self.radius
    }

    /// Close, level and solidly behind an unsuspecting human guard.
    pub(crate) fn can_knock_out(&self, feet: Vec3) -> bool {
        self.kind == ActorKind::Trooper
            && self.unaware
            && !self.alert
            && !self.juggled
            && (self.feet.y - feet.y).abs() < 0.72
            && self.gap(feet) < 1.08
            && self.toward(feet).dot(self.facing) > 0.64
    }

    /// Horizontal direction to him from `from`.
    pub fn toward(&self, from: Vec3) -> Vec3 {
        flat(self.center - from).normalize_or(-self.facing)
    }

    /// Reachable by a sword from `feet` without flying.
    pub fn level_with(&self, feet: Vec3) -> bool {
        (-1.6..2.1).contains(&(self.feet.y - feet.y))
    }
}

/// Everybody a cut or a bullet can be meant for.
pub fn foes(enemies: &Enemies, lock: Option<ActorId>) -> Vec<Foe> {
    enemies
        .iter()
        .filter(|e| e.alive() && !e.in_her_hands())
        .filter(|e| !matches!(e.act, Act::Dormant | Act::Rising | Act::Seized))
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
    let fighting = foes.iter().any(|f| f.alert);
    let cost = |foe: &Foe| {
        if fighting && foe.unaware && !foe.locked {
            return None;
        }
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

/// Tilt from which the stick says where to.
pub const STEERED: f32 = 0.3;
/// Nobody farther than this from where the stick points is who the player means.
const MEANT_CONE: f32 = 1.05;
/// Half angle in front of the view in which somebody is seen, for presses without a direction.
const SEEN_CONE: f32 = 0.95;
/// Pointing this far away from a locked enemy means somebody else.
const LOCK_CONE: f32 = 0.9;

/// Enough enemies around `feet` for the moves of a crowd. With fewer a fight is a duel.
pub fn crowded(foes: &[Foe], feet: Vec3) -> bool {
    let near = foes
        .iter()
        .filter(|f| f.alert && f.gap(feet) + f.radius < t::CROWD_RANGE);
    near.count() >= t::CROWD
}

/// Who the player means with a light attack in a crowd, at most `range` away. The stick decides if
/// it is tilted: the angle to it counts most, then closeness; whoever winds up a blow comes a bit
/// earlier, whoever she has just hit and whoever lies on the floor later. Without a direction it
/// is the closest one in view.
pub fn for_crowd(
    foes: &[Foe],
    feet: Vec3,
    stick: Vec3,
    view: Vec3,
    range: f32,
    last: Option<ActorId>,
) -> Option<Foe> {
    let steered = stick.length() > STEERED;
    let ahead = if steered { stick } else { flat(view) };
    let cost = |foe: &Foe| {
        let gap = foe.gap(feet);
        let there = foe.alert && !foe.flying && foe.kind != ActorKind::Drone;
        if !there || gap > range || !foe.level_with(feet) {
            return None;
        }
        let off = foe.toward(feet).angle_between(ahead);
        if foe.locked && (!steered || off < LOCK_CONE) {
            return Some(-10.0);
        }
        if off > if steered { MEANT_CONE } else { SEEN_CONE } {
            return None;
        }
        let floored = if foe.floored { 0.6 } else { 0.0 };
        if !steered {
            // In metres: only the distance counts, but nobody is kicked while others stand.
            return Some(gap + 10.0 * floored);
        }
        let winding = if foe.contact.is_some() { -0.25 } else { 0.0 };
        let again = if last == Some(foe.id) { 0.35 } else { 0.0 };
        Some(off + 0.06 * gap.max(0.0) + winding + again + floored)
    };
    foes.iter()
        .filter_map(|f| Some((cost(f)?, f)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, f)| *f)
}

/// Whether `strike` meets `foe`: what the contact of the combat system will find a moment later in
/// the same step.
pub fn reaches(strike: &Strike, foe: &Foe) -> bool {
    if let StrikeKind::Takedown(id) | StrikeKind::Counter(id) = strike.kind {
        return foe.id == id;
    }
    let gap = foe.gap(strike.feet);
    let ahead =
        gap < 0.35 || foe.toward(strike.feet).angle_between(strike.dir) < strike.cut.half_arc;
    let below = strike.feet.y - (foe.feet.y + foe.height);
    let above = foe.feet.y - (strike.feet.y + 2.3);
    gap < strike.cut.reach && ahead && below < 0.35 && above < 0.35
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
        if !(0.5..=t::SHOT_RANGE).contains(&distance) {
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
pub fn for_lock(
    foes: &[Foe],
    view: ViewDir,
    current: Option<ActorId>,
    side: f32,
) -> Option<ActorId> {
    // While the camera is still catching up, the current target may be well off centre.
    // Choose its neighbour on the requested side in screen space.
    let right = view.forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let offset = |to: Vec3| to.dot(right).atan2(to.dot(view.forward));
    let from = foes
        .iter()
        .find(|f| Some(f.id) == current)
        .map_or(0.0, |f| offset(f.center - view.eye));
    // Framing the knight can put a distant patrol right under the reticle. A flick
    // can still target it deliberately, but the initial lock stays in the fight.
    let fighting = side == 0.0 && foes.iter().any(|f| f.alert && f.center.distance(view.eye) < 34.0);
    foes.iter()
        .filter(|f| !fighting || !f.unaware)
        .filter(|f| Some(f.id) != current && f.center.distance(view.eye) < 34.0)
        .filter_map(|f| {
            let to = f.center - view.eye;
            let angle = to.angle_between(view.forward);
            if side == 0.0 {
                return (angle < 0.75).then_some((angle + to.length() * 0.012, f.id));
            }
            let across = (offset(to) - from) * side;
            (across > 0.005 && angle < 0.95).then_some((across + to.length() * 0.004, f.id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}
