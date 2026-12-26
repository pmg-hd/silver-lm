//! What can be learnt, where hesitation is measured and which glyph answers it.

use glam::Vec3;
use slm_core::input::Buttons;
use slm_core::ui_model::{PromptAnchor, PromptGlyph};
use slm_level::{GrappleKind, Lesson, LessonSite, Zone};

/// Something the director may have to teach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Topic {
    Lesson(Lesson),
    /// The Warden only opens up once the grapple has torn its shield off.
    TearShield,
}

impl From<Lesson> for Topic {
    fn from(lesson: Lesson) -> Self {
        Topic::Lesson(lesson)
    }
}

impl Topic {
    /// Stable identity of its prompt.
    pub fn id(self) -> u32 {
        match self {
            Topic::Lesson(lesson) => 1 + lesson as u32,
            Topic::TearShield => 100,
        }
    }
}

/// Seconds of hesitation until an echo, a glyph and a word appear.
#[derive(Clone, Copy, Debug)]
pub struct Ladder {
    pub echo: f32,
    pub glyph: f32,
    pub word: f32,
}

/// The ladder of every lesson, traversal and combat.
pub const LADDER: Ladder = Ladder {
    echo: 2.5,
    glyph: 9.0,
    word: 18.0,
};

/// A lesson tied to a place.
#[derive(Clone, Debug)]
pub struct Site {
    pub lesson: Lesson,
    pub zone: Zone,
    /// Once past this `z` the lesson is over, learnt or not.
    pub done_z: f32,
    pub anchor: PromptAnchor,
}

/// Every place in the order in which it is reached.
pub fn sites() -> Vec<Site> {
    let layout = slm_level::layout();
    let sanctum = |lesson, end| Site {
        lesson,
        zone: Zone::new(Vec3::new(-10.0, -1.0, end), Vec3::new(10.0, 6.0, 10.0)),
        done_z: end,
        anchor: PromptAnchor::BesidePlayer,
    };
    let mut sites = vec![sanctum(Lesson::Move, -9.0), sanctum(Lesson::Look, -13.5)];
    sites.extend(layout.lessons.iter().map(|site| Site {
        lesson: site.lesson,
        zone: site.zone,
        done_z: site.done_z,
        anchor: PromptAnchor::World(anchor(site)),
    }));
    let zip = layout.grapples.iter().find(|g| g.kind == GrappleKind::Zip);
    let last_slab = layout
        .checkpoints
        .last()
        .expect("the level has checkpoints");
    sites.push(Site {
        lesson: Lesson::Zip,
        zone: last_slab.zone,
        done_z: -330.0,
        anchor: PromptAnchor::World(zip.expect("the escape ends with a zip").position),
    });
    sites
}

/// Beside the part of the obstacle the move starts from.
fn anchor(site: &LessonSite) -> Vec3 {
    let layout = slm_level::layout();
    match site.lesson {
        Lesson::Vault => Vec3::new(0.0, 1.5, -14.2),
        Lesson::Jump => Vec3::new(0.0, 1.1, -33.8),
        Lesson::Slide => Vec3::new(0.0, 0.35, -41.6),
        Lesson::WallRun => Vec3::new(2.2, 1.3, -47.2),
        Lesson::Climb => Vec3::new(0.0, 3.2, -65.9),
        Lesson::Swing => layout.grapples[0].position,
        Lesson::Pull => layout.gate_ring,
        _ => site.from + Vec3::Y * 1.4,
    }
}

/// Button and verb that answer a topic.
pub fn glyph(topic: Topic) -> (PromptGlyph, &'static str) {
    use PromptGlyph::{Combo, Hold, Look, Move, Press};
    let lesson = match topic {
        Topic::Lesson(lesson) => lesson,
        Topic::TearShield => return (Press(Buttons::GRAPPLE), "hint.pull"),
    };
    match lesson {
        Lesson::Look => (Look, "hint.look"),
        Lesson::Move => (Move, "hint.move"),
        Lesson::Vault => (Move, "hint.vault"),
        Lesson::Jump => (Press(Buttons::JUMP), "hint.jump"),
        Lesson::Slide => (Combo(Buttons::DODGE, Buttons::CROUCH), "hint.slide"),
        Lesson::WallRun => (Press(Buttons::JUMP), "hint.wall_run"),
        Lesson::Climb => (Press(Buttons::JUMP), "hint.climb"),
        Lesson::Swing => (Combo(Buttons::JUMP, Buttons::GRAPPLE), "hint.swing"),
        Lesson::TakeWeapons => (Press(Buttons::INTERACT), "hint.take"),
        Lesson::LightCombo => (Press(Buttons::LIGHT), "hint.attack"),
        Lesson::Parry => (Press(Buttons::PARRY), "hint.parry"),
        Lesson::Dodge => (Press(Buttons::DODGE), "hint.dodge"),
        Lesson::Launcher => (Press(Buttons::HEAVY), "hint.launch"),
        Lesson::Pistols => (Combo(Buttons::AIM, Buttons::FIRE), "hint.shoot"),
        Lesson::Stealth => (Hold(Buttons::CROUCH), "hint.crouch"),
        Lesson::Pull => (Press(Buttons::GRAPPLE), "hint.pull"),
        Lesson::Dive => (Press(Buttons::CROUCH), "hint.dive"),
        Lesson::Heal => (Press(Buttons::HEAL), "hint.heal"),
        Lesson::Zip => (Press(Buttons::GRAPPLE), "hint.zip"),
    }
}
