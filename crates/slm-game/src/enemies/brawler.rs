//! Soldier who fights in a crowd, with his rifle for a club.
//!
//! He is good at his trade and no match for her: he runs slower than she does, turns slower than
//! she passes him, and looks at the wrong place for a moment when she does. What makes him
//! dangerous are the others.
//!
//! Between blows he is never a statue. A [`Mood`] lasts a second or so: he circles, stands
//! his ground, tries a step at her to see what she does, or gives way.

use glam::Vec3;
use slm_core::events::GameEvent;
use slm_core::math::{damp_vec3, flat, wrap_angle, yaw_of};

use super::body::{Act, Enemy};
use super::crowd::Place;
use super::{Committed, Scene};
use crate::combat::tuning::{self as t, Swing};

/// Beyond this from his place he runs.
const RUN_FROM: f32 = 2.6;
const WALK: f32 = 2.3;
/// She passes over or behind him within this distance and he loses her.
const PASSING: f32 = 3.0;
/// Angle to her at which he still has her in front, and from which she is behind him.
const IN_FRONT: f32 = 1.1;
const BEHIND: f32 = 1.75;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mood {
    /// Around her, to one side.
    Circle,
    /// On his feet, weighing her up.
    Watch,
    /// A step at her and back again.
    Feint,
    /// A step or two away from her.
    Yield,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Brawler {
    /// Seconds until he wants to attack again.
    patience: f32,
    mood: Mood,
    /// Seconds left of it.
    left: f32,
    side: f32,
    /// Where he believes she is: his eyes are a moment late.
    seen: Vec3,
    /// Seconds he still looks at the wrong place.
    lost: f32,
    /// He had her in front of him, so that he can lose her.
    had: bool,
    fresh: bool,
    /// This blow has been announced.
    warned: bool,
}

impl Default for Brawler {
    fn default() -> Self {
        Self {
            patience: 1.2,
            mood: Mood::Watch,
            left: 0.0,
            side: 1.0,
            seen: Vec3::ZERO,
            lost: 0.0,
            had: false,
            fresh: true,
            warned: false,
        }
    }
}

impl Brawler {
    pub fn step(&mut self, me: &mut Enemy, scene: &mut Scene) {
        // The advance patrol walks to the gate. A quiet approach buys her the first strike.
        if self.fresh && me.encounter == super::Encounter::Relief {
            me.distracted = !me.alert && scene.prey.feet.z > slm_level::forecourt::ENTRY;
            if !me.alert {
                let post = *me.home.route.last().expect("a patrol has a post");
                let to = flat(post - me.pos);
                if me.awareness > 0.15 {
                    me.face(flat(me.clue - me.pos), 3.0, scene.dt);
                } else if to.length() > 0.2 {
                    me.face(to, 5.0, scene.dt);
                    return me.go(scene, post, 3.0);
                } else {
                    me.face(Vec3::NEG_Z, 3.0, scene.dt);
                }
                return me.steer(scene, Vec3::ZERO);
            }
        }
        // He was sent here for her: there is nobody else he could be fighting.
        me.alert = true;
        if self.fresh {
            self.fresh = false;
            self.seen = scene.prey.feet;
            self.patience = me.rng.range(0.6, 2.2) * scene.crowd.calm(me.id);
            self.side = if me.rng.unit() < 0.5 { -1.0 } else { 1.0 };
        }
        self.watch(me, scene);
        if let Act::Swing(swing) = me.act {
            self.strike(me, scene, &swing);
            return;
        }
        self.patience -= scene.dt * scene.crowd.eagerness(me.id);
        self.left -= scene.dt;
        let startled = scene.crowd.startled(me.pos);
        // Whoever was about to strike does it all the same.
        if startled && self.mood != Mood::Yield && self.patience > 0.3 {
            self.mood = Mood::Yield;
            self.left = me.rng.range(0.35, 0.6);
        }
        if self.left <= 0.0 {
            self.change_mood(me, scene);
        }
        let Some(place) = scene.crowd.place(me.id) else {
            return me.steer(scene, Vec3::ZERO);
        };
        if self.lost > 0.0 {
            // Stops short, and his weight goes on where he was heading.
            return me.steer(scene, flat(me.vel) * 0.35);
        }
        if self.ready(me, scene, &place) {
            let swing = self.choose(me);
            self.patience = 0.0;
            self.warned = false;
            if scene.crowd.grants(me.id, swing.contact, &scene.prey) && scene.tokens.take(me.id) {
                return me.begin(swing);
            }
        }
        self.walk(me, scene, &place);
    }

    /// His eyes follow her with a delay, and lose her when she goes over him or behind him.
    fn watch(&mut self, me: &mut Enemy, scene: &mut Scene) {
        let dt = scene.dt;
        self.lost = (self.lost - dt).max(0.0);
        let to = flat(scene.prey.feet - me.pos);
        let off = wrap_angle(yaw_of(to) - me.yaw).abs();
        if off < IN_FRONT && to.length() > 0.8 {
            self.had = true;
        }
        let leaping = matches!(scene.prey.committed, Some(Committed::Leap { .. }));
        let over = leaping && to.length() < 1.3;
        if self.had && to.length() < PASSING && (off > BEHIND || over) {
            self.had = false;
            self.lost = t::LOST_TIME;
        }
        if self.lost <= 0.0 {
            self.seen = damp_vec3(self.seen, scene.prey.feet, 11.0, dt);
            let rate = if let Act::Swing(_) = me.act { 0.0 } else { 6.0 };
            me.turn(flat(self.seen - me.pos), rate, t::BRAWLER_TURN, dt);
        }
        // The head looks where he thinks she is.
        me.clue = self.seen + Vec3::Y * (scene.prey.head.y - scene.prey.feet.y);
        me.clue_age = 0.0;
    }

    fn strike(&mut self, me: &mut Enemy, scene: &mut Scene, swing: &Swing) {
        let left = swing.contact - me.time;
        // Long before the glint: from behind, a breath is all the warning she gets.
        // Whoever only slips out of her sight later is announced then, while it still helps.
        let due = (t::PARRY_LEAD + 0.1..=t::BREATH_LEAD).contains(&left);
        if due && !self.warned && scene.crowd.unseen(me.id) {
            self.warned = true;
            scene
                .events
                .push(GameEvent::BlowComing { pos: me.center() });
        }
        let turn = if self.lost > 0.0 {
            0.0
        } else {
            t::BRAWLER_TURN
        };
        let over = me.swing_with(scene, swing, turn);
        if left <= 0.0 {
            // His turn ends with the blow, not with getting over it: the next one may begin.
            scene.tokens.give_back(me.id);
        }
        if over {
            let [min, max] = t::BRAWLER_PATIENCE;
            let calm = scene.crowd.calm(me.id);
            self.patience = me.rng.range(min, max) * calm;
            if scene.crowd.wary() {
                self.patience += t::WARY_REST;
            }
            self.side = -self.side;
            self.mood = Mood::Yield;
            self.left = me.rng.range(0.5, 0.9);
            me.enter(Act::Free);
        }
    }

    fn ready(&self, me: &Enemy, scene: &Scene, place: &Place) -> bool {
        let to = flat(scene.prey.feet - me.pos);
        let ahead = wrap_angle(yaw_of(to) - me.yaw).abs() < 0.5;
        let level = (scene.prey.feet.y - me.pos.y).abs() < 1.2;
        self.patience <= 0.0
            && place.inner
            && ahead
            && level
            && self.mood != Mood::Yield
            && to.length() < t::BRAWLER_REACH
            && scene
                .crowd
                .way_is_free(me.id, me.pos, &scene.prey, scene.peers)
    }

    /// Any of his three, or his fists when she took his rifle.
    fn choose(&self, me: &mut Enemy) -> Swing {
        if me.disarmed {
            return t::BRAWLER_FIST;
        }
        let i = (me.rng.unit() * t::BRAWLER_SWINGS.len() as f32) as usize;
        t::BRAWLER_SWINGS[i.min(t::BRAWLER_SWINGS.len() - 1)]
    }

    fn change_mood(&mut self, me: &mut Enemy, scene: &Scene) {
        let inner = scene.crowd.place(me.id).is_some_and(|p| p.inner);
        let dice = me.rng.unit();
        let (mood, seconds) = match () {
            _ if inner && !scene.crowd.wary() && dice < 0.22 => (Mood::Feint, 0.7),
            _ if inner && dice < 0.45 => (Mood::Watch, me.rng.range(0.35, 0.8)),
            _ if dice < 0.25 => (Mood::Watch, me.rng.range(0.3, 0.6)),
            _ => (Mood::Circle, me.rng.range(0.8, 2.0)),
        };
        if mood == Mood::Circle && me.rng.unit() < 0.4 {
            self.side = -self.side;
        }
        self.mood = mood;
        self.left = seconds;
    }

    /// To his place on the ring, in the way his mood wants.
    fn walk(&mut self, me: &mut Enemy, scene: &Scene, place: &Place) {
        let feet = scene.prey.feet;
        let from = flat(me.pos - feet);
        let out = from.normalize_or(-me.facing());
        let gap = from.length();
        let around = Vec3::Y.cross(out) * self.side;
        if gap > place.radius + RUN_FROM {
            return me.go(scene, place.spot(feet, 0.0), t::BRAWLER_RUN);
        }
        let mut wish = flat(place.spot(feet, 0.0) - me.pos) * 1.8;
        // A little dead band keeps him from trembling on the spot.
        if wish.length() < 0.5 {
            wish = Vec3::ZERO;
        }
        match self.mood {
            Mood::Circle => wish += around * if place.inner { 1.1 } else { 1.5 },
            Mood::Watch => wish *= 0.6,
            // In with the first half, out with the second.
            Mood::Feint if gap > 1.9 && self.left > 0.38 => wish = -out * 2.6,
            Mood::Feint => wish += out * 0.8,
            Mood::Yield => wish += out * 1.6 + around * 0.5,
        }
        // Backwards nobody is as quick as forwards.
        let retreat = wish.dot(out) > 0.0;
        let limit = if retreat { WALK } else { WALK * 1.35 };
        me.stroll(scene, wish.clamp_length_max(limit));
        // A crate or a column in the way: the other way round.
        if self.mood == Mood::Circle && flat(me.vel).length() < 0.15 && wish.length() > 0.8 {
            self.side = -self.side;
            self.mood = Mood::Watch;
            self.left = 0.3;
        }
    }
}
