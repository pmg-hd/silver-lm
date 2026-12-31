//! What the game remembers between runs, in the per-user data directory: [`Settings`] and the
//! last checkpoint.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use slm_core::i18n::Language;
use slm_core::settings::Settings;
use slm_level::CheckpointId;

const SETTINGS: &str = "settings.ron";
const PROGRESS: &str = "progress.txt";

/// Folder of everything this program writes.
pub fn directory() -> PathBuf {
    if let Some(dir) = std::env::var_os("SLM_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    sdl3::filesystem::get_pref_path("Silver", "SilverAndTheLastMeridian").unwrap_or_default()
}

/// Saved settings, or defaults in the language of the operating system.
pub fn load() -> Settings {
    load_from(&directory().join(SETTINGS), Settings { language: system_language(), ..Settings::default() })
}

pub fn save(settings: &Settings) {
    save_to(&directory().join(SETTINGS), settings);
}

/// Checkpoint to continue from, if a prologue was left unfinished.
type Save = (CheckpointId, slm_game::journey::Progress, u8);

fn parse_progress(text: &str) -> Option<Save> {
    let mut lines = text.lines();
    let id = checkpoint(lines.next()?.trim())?;
    // Original saves contain just the checkpoint name.
    let (quests, vials) = lines.next().and_then(|line| ron::from_str(line).ok()).unwrap_or_default();
    Some((id, quests, vials))
}

pub fn load_progress() -> Option<Save> {
    parse_progress(&std::fs::read_to_string(directory().join(PROGRESS)).ok()?)
}

pub fn save_progress((checkpoint, quests, vials): Save) {
    let state = ron::to_string(&(quests, vials)).expect("quest flags serialize");
    let path = directory().join(PROGRESS);
    if let Err(e) = replace(&path, &format!("{checkpoint:?}\n{state}\n")) {
        log::warn!("cannot save {}: {e}", path.display());
    }
}

/// The story was told to its end: nothing left to continue.
/// Finds a checkpoint by name, in any case.
pub fn checkpoint(name: &str) -> Option<CheckpointId> {
    let mut all = slm_level::layout().checkpoints.iter().map(|c| c.id);
    all.find(|id| format!("{id:?}").eq_ignore_ascii_case(name))
}

fn load_from(path: &Path, defaults: Settings) -> Settings {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return defaults,
        Err(e) => {
            log::warn!("cannot read {}: {e}", path.display());
            return defaults;
        }
    };
    let (settings, problems) = parse(&text);
    if !problems.is_empty() {
        // The next save would overwrite it, and it may have been written by hand.
        let backup = path.with_extension("ron.bad");
        log::warn!("{}: {}; original kept as {}", path.display(), problems.join("; "), backup.display());
        if let Err(e) = std::fs::copy(path, &backup) {
            log::warn!("cannot write {}: {e}", backup.display());
        }
    }
    sanitise(settings.unwrap_or(defaults))
}

/// Reads as much as possible: a value nobody understands only costs that value.
fn parse(text: &str) -> (Option<Settings>, Vec<String>) {
    let mut text = text.to_owned();
    let mut problems = Vec::new();
    loop {
        let error = match ron::from_str::<Settings>(&text) {
            Ok(settings) => return (Some(settings), problems),
            Err(e) => e,
        };
        problems.push(error.to_string());
        let at = error.span.end;
        let line: usize = text.split_inclusive('\n').take(at.line.saturating_sub(1)).map(str::len).sum();
        let column = text[line..].char_indices().nth(at.col.saturating_sub(1)).map_or(text.len() - line, |(i, _)| i);
        let Some(field) = field_at(&text, line + column) else {
            return (None, problems);
        };
        text.replace_range(field, "");
    }
}

/// The last `name: value,` that starts before `end`. Values are numbers, booleans and names, so
/// they never contain punctuation of their own.
fn field_at(text: &str, end: usize) -> Option<std::ops::Range<usize>> {
    let mut fields = text.char_indices().filter(|(_, c)| *c == ':').filter_map(|(colon, _)| {
        let start = text[..colon].rfind(['(', ',']).map_or(0, |i| i + 1);
        let value = &text[colon + 1..];
        let length = value.find([',', '(', ')'])?;
        let comma = match value.as_bytes()[length] {
            b'(' => return None,
            b',' => 1,
            _ => 0,
        };
        Some(start..colon + 1 + length + comma)
    });
    fields.rfind(|f| f.start < end)
}

/// Keeps numbers edited by hand inside what the options menu allows.
fn sanitise(mut s: Settings) -> Settings {
    let d = Settings::default();
    let limits = [
        (&mut s.graphics.render_scale, 0.5, 1.0, d.graphics.render_scale),
        (&mut s.graphics.grass_density, 0.0, 1.0, d.graphics.grass_density),
        (&mut s.graphics.grass_distance, 20.0, 120.0, d.graphics.grass_distance),
        (&mut s.audio.master, 0.0, 1.0, d.audio.master),
        (&mut s.audio.music, 0.0, 1.0, d.audio.music),
        (&mut s.audio.effects, 0.0, 1.0, d.audio.effects),
        (&mut s.audio.voice, 0.0, 1.0, d.audio.voice),
        (&mut s.audio.interface, 0.0, 1.0, d.audio.interface),
        (&mut s.gameplay.timing_assist, 1.0, 2.0, d.gameplay.timing_assist),
        (&mut s.gameplay.camera_shake, 0.0, 1.0, d.gameplay.camera_shake),
        (&mut s.controls.mouse_sensitivity, 0.1, 3.0, d.controls.mouse_sensitivity),
        (&mut s.controls.stick_sensitivity, 0.1, 3.0, d.controls.stick_sensitivity),
    ];
    for (value, low, high, default) in limits {
        *value = if value.is_finite() { value.clamp(low, high) } else { default };
    }
    s
}

fn save_to(path: &Path, settings: &Settings) {
    let result = ron::ser::to_string_pretty(settings, ron::ser::PrettyConfig::default())
        .map_err(std::io::Error::other)
        .and_then(|text| replace(path, &text));
    if let Err(e) = result {
        log::warn!("cannot save {}: {e}", path.display());
    }
}

/// Writes a file so that a crash half way leaves the old one.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let new = path.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

/// First language the operating system asks for.
pub fn system_language() -> Language {
    // SAFETY: SDL returns either null or a null terminated array owned by us until `SDL_free`.
    unsafe {
        let mut count = 0;
        let list = sdl3::sys::locale::SDL_GetPreferredLocales(&mut count);
        if list.is_null() {
            return Language::default();
        }
        let language = (0..count as usize)
            .map(|i| std::ffi::CStr::from_ptr((**list.add(i)).language).to_string_lossy().into_owned())
            .next()
            .map(|code| Language::from_locale(&code))
            .unwrap_or_default();
        sdl3::sys::stdinc::SDL_free(list.cast());
        language
    }
}

#[cfg(test)]
mod tests {
    use slm_core::settings::Quality;

    use super::*;

    #[test]
    fn one_unknown_value_costs_only_itself() {
        let (settings, problems) = parse("(language: Klingon, controls: (mouse_sensitivity: 2.5))");
        let settings = settings.unwrap();
        assert_eq!(problems.len(), 1);
        assert_eq!(settings.language, Language::default());
        assert_eq!(settings.controls.mouse_sensitivity, 2.5);
    }

    #[test]
    fn every_other_value_survives_a_damaged_file() {
        let mut saved = Settings { language: Language::Japanese, ..Default::default() };
        saved.graphics.water = Quality::Low;
        saved.audio.music = 0.2;
        saved.gameplay.subtitles = false;
        let text = ron::ser::to_string_pretty(&saved, Default::default()).unwrap();
        let broken = text
            .replace("shadows: High", "shadows: Marvellous")
            .replace("bloom: true", "bloom: 7")
            .replace("rumble: true", "rumble: maybe");
        assert_ne!(text, broken);
        let (settings, problems) = parse(&broken);
        assert_eq!((settings, problems.len()), (Some(saved), 3));
    }

    #[test]
    fn nonsense_becomes_defaults_and_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("slm-preferences-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(SETTINGS);
        let defaults = Settings { language: Language::Spanish, ..Default::default() };
        assert_eq!(load_from(&path, defaults), defaults);
        std::fs::write(&path, "}{ not a settings file").unwrap();
        assert_eq!(load_from(&path, defaults), defaults);
        assert!(dir.join("settings.ron.bad").exists());
        let mut other = defaults;
        other.audio.master = 0.4;
        other.audio.voice = 0.0;
        save_to(&path, &other);
        assert_eq!(load_from(&path, defaults), other);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_audio_keeps_its_mix_and_adds_silvers_voice() {
        let (settings, problems) = parse("(audio: (master: 0.5, music: 0.1, effects: 0.6, interface: 0.2))");
        assert!(problems.is_empty());
        let audio = settings.unwrap().audio;
        assert_eq!((audio.master, audio.music, audio.effects, audio.interface), (0.5, 0.1, 0.6, 0.2));
        assert_eq!(audio.voice, 0.8);
    }

    #[test]
    fn numbers_stay_in_range() {
        let (settings, _) = parse("(controls: (mouse_sensitivity: 0), audio: (master: NaN, music: 9, voice: -1))");
        let settings = sanitise(settings.unwrap());
        assert_eq!(settings.controls.mouse_sensitivity, 0.1);
        assert_eq!((settings.audio.master, settings.audio.music), (0.8, 1.0));
        assert_eq!(settings.audio.voice, 0.0);
    }

    #[test]
    fn quest_state_is_optional_in_legacy_saves() {
        use slm_game::journey::{Progress, Stage};
        assert_eq!(parse_progress("Aqueduct\n"), Some((CheckpointId::Aqueduct, Progress::default(), 0)));
        let mut state = Progress { bounty: Stage::Paid, lamp: Stage::Active, cleared: true, lens: true, prism: false, ..Default::default() };
        let old = parse_progress("Quarry\n((bounty:Paid,lamp:Active,cleared:true,lens:true,prism:false),3)\n");
        assert_eq!(old, Some((CheckpointId::Quarry, state, 3)));
        state.talents.dawn = true;
        state.talents.coins = 43;
        state.talents.mana_key = true;
        state.talents.flasks = 2;
        state.talents.bought = true;
        assert!(state.talents.learn(slm_core::talents::Talent::Echo));
        let data = ron::to_string(&(state, 3u8)).unwrap();
        assert_eq!(parse_progress(&format!("Quarry\n{data}\n")), Some((CheckpointId::Quarry, state, 3)));
    }

    #[test]
    fn checkpoints_are_found_by_the_name_they_are_saved_with() {
        for c in &slm_level::layout().checkpoints {
            assert_eq!(checkpoint(&format!("{:?}", c.id)), Some(c.id));
        }
        assert_eq!(checkpoint("Atlantis"), None);
    }
}
