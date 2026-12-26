//! Energy grapple: which hook the bracer would latch onto, and the state of the beam.

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::math::smoothstep;
use slm_core::view::ActorId;
use slm_level::{GrappleKind, metrics};

use crate::physics::{Physics, group};
use crate::player::ViewDir;

/// Speed of the tip while it shoots out, m/s.
const BEAM_SPEED: f32 = 95.0;
/// Beyond the usable range the marker already hints that something is there.
const HINT_RANGE: f32 = metrics::GRAPPLE_RANGE * 1.35;
/// Half angle around the centre of the view in which a hook can be picked.
const CONE: f32 = 0.72;
/// In the air there is no time to aim.
const AIR_CONE: f32 = 1.25;

/// What the beam is, or could be, attached to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Index into `slm_level::Layout::grapples`.
    Point(usize),
    /// An enemy, or what it carries.
    Foe(ActorId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookAction {
    /// Reels Silver next to it to start a combo.
    ZipTo,
    /// She stands her ground and yanks it (shields, light enemies).
    Yank,
}

/// Outcome of hooking an enemy, for the combat system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookResult {
    pub foe: ActorId,
    pub action: HookAction,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HookKind {
    Level(GrappleKind),
    Foe(HookAction),
}

/// A hook that exists this step.
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub target: Target,
    pub kind: HookKind,
    pub position: Vec3,
    /// Closer than this there is nothing to pull at, metres.
    pub near: f32,
}

impl Candidate {
    pub const NEAR: f32 = 2.5;
}

#[derive(Clone, Copy, Debug, Default)]
pub enum Beam {
    #[default]
    Idle,
    /// Shooting out; attaches when `extension` reaches 1.
    Flying { hook: Candidate, extension: f32 },
    /// Holding something. The matching player state drives the body.
    Attached { hook: Candidate },
    /// Let go, snapping back to the bracer.
    Fading { tip: Vec3, extension: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Marker {
    pub hook: Candidate,
    /// 1 = usable right now.
    pub ready: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Grapple {
    pub beam: Beam,
    pub marker: Option<Marker>,
    /// Seconds until the bracer can fire again.
    pub rest: f32,
    /// A press that found nothing to hook yet. It stays valid while the button is held.
    pub pending: bool,
    /// Enemies hooked since the owner last drained this list.
    pub results: Vec<HookResult>,
}

impl Grapple {
    /// Chooses the hook closest to where the player looks.
    pub fn aim(
        &mut self,
        physics: &Physics,
        view: ViewDir,
        hand: Vec3,
        airborne: bool,
        hooks: &[Candidate],
    ) {
        let cone = if airborne { AIR_CONE } else { CONE };
        let mut best: Option<(f32, Marker)> = None;
        for &hook in hooks {
            let distance = hand.distance(hook.position);
            let angle = (hook.position - view.eye).angle_between(view.forward);
            if distance > HINT_RANGE || angle > cone || distance < hook.near {
                continue;
            }
            let score = angle / cone + 0.35 * distance / metrics::GRAPPLE_RANGE;
            let ready = 1.0 - smoothstep(metrics::GRAPPLE_RANGE, HINT_RANGE, distance);
            if best.is_none_or(|(s, _)| score < s) && line_of_sight(physics, hand, hook.position) {
                best = Some((score, Marker { hook, ready }));
            }
        }
        self.marker = best.map(|(_, marker)| marker);
    }

    pub fn usable(&self) -> Option<Candidate> {
        self.marker.filter(|m| m.ready >= 1.0).map(|m| m.hook)
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.beam, Beam::Idle | Beam::Fading { .. })
    }

    pub fn fire(&mut self, hand: Vec3, hook: Candidate, events: &mut Vec<GameEvent>) {
        self.beam = Beam::Flying {
            hook,
            extension: 0.0,
        };
        events.push(GameEvent::GrappleFire {
            from: hand,
            to: hook.position,
        });
    }

    /// Lets go. Safe to call at any moment.
    pub fn release(&mut self, events: &mut Vec<GameEvent>) {
        let (tip, extension) = match self.beam {
            Beam::Flying { hook, extension } => (hook.position, extension),
            Beam::Attached { hook } => (hook.position, 1.0),
            Beam::Idle | Beam::Fading { .. } => return,
        };
        self.beam = Beam::Fading { tip, extension };
        self.rest = 0.25;
        events.push(GameEvent::GrappleRelease { pos: tip });
    }

    /// Advances the tip. Returns the hook in the step in which it is reached, and again on every
    /// following step until somebody attaches or releases it.
    pub fn advance(&mut self, hand: Vec3, hooks: &[Candidate], dt: f32) -> Option<Candidate> {
        self.rest = (self.rest - dt).max(0.0);
        match &mut self.beam {
            Beam::Flying { hook, extension } => {
                track(hook, hooks);
                let length = hand.distance(hook.position).max(1.0);
                *extension = (*extension + BEAM_SPEED * dt / length).min(1.0);
                (*extension >= 1.0).then_some(*hook)
            }
            Beam::Attached { hook } => {
                track(hook, hooks);
                None
            }
            Beam::Fading { extension, .. } => {
                *extension -= dt / 0.14;
                if *extension <= 0.0 {
                    self.beam = Beam::Idle;
                }
                None
            }
            Beam::Idle => None,
        }
    }
}

/// Follows hooks that move (the counterweight ring, enemies).
fn track(hook: &mut Candidate, hooks: &[Candidate]) {
    if let Some(now) = hooks.iter().find(|h| h.target == hook.target) {
        hook.position = now.position;
    }
}

fn line_of_sight(physics: &Physics, from: Vec3, to: Vec3) -> bool {
    // Rings hang next to walls: stop a little short of them.
    let short = to - (to - from).normalize_or_zero() * 0.7;
    physics.clear(from, short, group::OPAQUE)
}
