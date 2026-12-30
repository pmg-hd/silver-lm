//! `assets/dialogue/prologue.ron`: which lines are spoken, by whom and when.
//!
//! Text lives in the locale tables; the script only knows keys and timing.

use std::sync::OnceLock;

use serde::Deserialize;
use slm_core::ui_model::Speaker;
use slm_level::Lesson;

const FILE: &str = "dialogue/prologue.ron";

/// Moments of the prologue somebody may have something to say about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum Cue {
    /// Silver opens her eyes.
    Wake,
    /// First steps out of the pod.
    Sanctum,
    /// First look at the sky.
    Vista,
    /// The Meridian flickers over the causeway.
    Flicker,
    /// In front of the great chasm.
    Chasm,
    Garden,
    /// An echo waits beside the altar.
    ShrineEcho,
    SwordTaken,
    GuardianWakes,
    GuardianFalls,
    DronesArrive,
    DronesFall,
    /// Troopers in sight, still unaware.
    CampSeen,
    CampClear,
    /// The camp was cleared without a single alert.
    CampSilent,
    ReliefArrives,
    ReliefFalls,
    /// First time out of the water.
    Soaked,
    /// What the relic remembers, and what Silver says once she has air again.
    Relic,
    RelicAnswer,
    GateSeen,
    GateOpens,
    Hall,
    WardenWakes,
    WardenShieldTorn,
    WardenDesperate,
    WardenFalls,
    /// Soren Halberg on his balcony: the whole conversation.
    Soren,
    /// Something hit Soren's shield.
    SorenStruck,
    /// The charges start beeping.
    Charges,
    Collapse,
    BridgeSwing,
    Tower,
    Finale,
    Departure,
    // --- Barks ---
    TrooperSuspicious,
    TrooperAlert,
    TrooperLost,
    TrooperDown,
    PerfectParry,
    PerfectDodge,
    /// Badly hurt.
    Hurt,
    /// Back on solid ground after a fall.
    Fall,
    /// Back in the fight after being beaten.
    Defeat,
    /// The bridge fell with her on it.
    BridgeFall,
    /// An echo starts to show a move.
    Echo(#[serde(with = "LessonName")] Lesson),
    /// The first and second time the player repeats what an echo was showing.
    FirstEcho,
    SecondEcho,
    /// Top of the hint ladder: a thought out loud that contains the answer.
    Stuck(#[serde(with = "LessonName")] Lesson),
    /// The same in front of the Warden's shield.
    StuckOnShield,
}

/// What may talk over what.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum Priority {
    /// Said right now or never.
    Bark,
    /// Waits a moment for its turn.
    #[default]
    Comment,
    /// Waits as long as it takes and goes before everything else.
    Story,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Pick {
    /// Every line in order: a conversation.
    #[default]
    All,
    /// One of them each time, never the same twice in a row.
    One,
}

/// Lines that belong to the same moment.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exchange {
    pub on: Cue,
    #[serde(default)]
    pub priority: Priority,
    #[serde(default = "yes")]
    pub once: bool,
    /// Seconds before the same thing may be remarked on again.
    #[serde(default)]
    pub every: f32,
    #[serde(default)]
    pub pick: Pick,
    pub lines: Vec<ScriptLine>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptLine {
    pub key: String,
    #[serde(with = "SpeakerName")]
    pub speaker: Speaker,
    /// Seconds after the cue, or after the previous line of the exchange has ended.
    #[serde(default)]
    pub delay: f32,
    /// Seconds on screen.
    pub duration: f32,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(remote = "Speaker")]
enum SpeakerName {
    Silver,
    Soren,
    Echo,
    Trooper,
}

#[derive(Deserialize)]
#[serde(remote = "Lesson")]
enum LessonName {
    Look,
    Move,
    Vault,
    Jump,
    Slide,
    WallRun,
    Climb,
    Swing,
    TakeWeapons,
    LightCombo,
    Parry,
    Dodge,
    Launcher,
    Pistols,
    Stealth,
    Pull,
    Dive,
    Heal,
    Zip,
}

fn load() -> anyhow::Result<Vec<Exchange>> {
    let text = slm_core::assets::read_text(FILE)?;
    ron::from_str(&text).map_err(|e| anyhow::anyhow!("{FILE}: {e}"))
}

/// The script, read once. A broken file leaves the characters mute instead of ending the game.
pub fn script() -> &'static [Exchange] {
    static SCRIPT: OnceLock<Vec<Exchange>> = OnceLock::new();
    SCRIPT.get_or_init(|| {
        load().unwrap_or_else(|error| {
            log::error!("no dialogue: {error:#}");
            Vec::new()
        })
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use slm_core::i18n::{Language, Localizer};

    use super::*;

    /// First part of every key that belongs in `story.json`.
    const PREFIXES: [&str; 4] = ["line.", "hint.", "card.", "enemy."];

    fn table(language: Language) -> Localizer {
        Localizer::load(language).unwrap()
    }

    /// Keys mentioned by the script and by the code of this crate.
    fn used_keys() -> BTreeSet<String> {
        fn sources(dir: &std::path::Path, out: &mut String) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    sources(&path, out);
                } else {
                    out.push_str(&std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let mut code = String::new();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        sources(&root, &mut code);
        let mut keys: BTreeSet<String> = code
            .split('"')
            .filter(|s| {
                PREFIXES
                    .iter()
                    .any(|p| s.starts_with(p) && s.len() > p.len())
            })
            .filter(|s| {
                s.chars()
                    .all(|c| c.is_ascii_lowercase() || c == '.' || c == '_')
            })
            .map(String::from)
            .collect();
        for exchange in load().unwrap() {
            keys.extend(exchange.lines.into_iter().map(|l| l.key));
        }
        keys
    }

    /// The last step of the hint ladder is a thought of Silver, except for looking around, which the
    /// glyph says better. A defeat never passes in silence either.
    #[test]
    fn every_hint_has_its_words() {
        use slm_level::Lesson::*;
        let script = load().unwrap();
        let mut cues = vec![Cue::Defeat, Cue::StuckOnShield];
        cues.extend(
            [
                Move,
                Vault,
                Jump,
                Slide,
                WallRun,
                Climb,
                Swing,
                TakeWeapons,
                LightCombo,
                Parry,
                Dodge,
                Launcher,
                Pistols,
                Stealth,
                Pull,
                Dive,
                Heal,
                Zip,
            ]
            .map(Cue::Stuck),
        );
        for cue in cues {
            assert!(
                script.iter().any(|e| e.on == cue),
                "nothing said on {cue:?}"
            );
        }
    }

    #[test]
    fn every_line_is_translated_and_every_translation_is_used() {
        let used = used_keys();
        for language in Language::ALL {
            let table = table(language);
            let keys: BTreeSet<&str> = table
                .keys(language)
                .filter(|k| PREFIXES.iter().any(|p| k.starts_with(p)))
                .collect();
            for key in &used {
                assert!(keys.contains(key.as_str()), "{language:?} lacks {key}");
                assert!(
                    !table.get(key).trim().is_empty(),
                    "{language:?}: {key} is empty"
                );
            }
            for key in keys {
                assert!(used.contains(key), "{language:?}: {key} is never used");
            }
        }
    }

    /// Comfortable reading speeds: about 16 characters a second in Latin script, 7.5 in Japanese,
    /// after a moment to notice the line.
    #[test]
    fn lines_stay_long_enough_to_be_read() {
        let tables = Language::ALL.map(|l| (l, table(l)));
        let mut hasty = Vec::new();
        for line in load().unwrap().iter().flat_map(|e| &e.lines) {
            for (language, table) in &tables {
                let rate = if *language == Language::Japanese {
                    7.5
                } else {
                    16.0
                };
                let need = 0.55 + table.get(&line.key).chars().count() as f32 / rate;
                if line.duration < need {
                    hasty.push(format!(
                        "{} {language:?}: {:.1} < {need:.1}",
                        line.key, line.duration
                    ));
                }
            }
        }
        assert!(hasty.is_empty(), "{}", hasty.join("\n"));
    }

    #[test]
    fn cues_are_described_once() {
        let mut seen = std::collections::HashSet::new();
        for exchange in load().unwrap() {
            assert!(seen.insert(exchange.on), "{:?} appears twice", exchange.on);
            assert!(!exchange.lines.is_empty());
        }
    }
}
