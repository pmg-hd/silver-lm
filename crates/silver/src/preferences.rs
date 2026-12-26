//! Loading and saving [`Settings`] in the per-user data directory.

use std::path::PathBuf;

use slm_core::i18n::Language;
use slm_core::settings::Settings;

const FILE: &str = "settings.ron";

fn location() -> PathBuf {
    if let Some(dir) = std::env::var_os("SLM_CONFIG_DIR") {
        return PathBuf::from(dir).join(FILE);
    }
    sdl3::filesystem::get_pref_path("Silver", "SilverAndTheLastMeridian")
        .map(|p| p.join(FILE))
        .unwrap_or_else(|_| PathBuf::from(FILE))
}

/// Saved settings, or defaults in the language of the operating system.
pub fn load() -> Settings {
    let path = location();
    match std::fs::read_to_string(&path) {
        Ok(text) => match ron::from_str(&text) {
            Ok(settings) => return settings,
            Err(e) => log::warn!("ignoring {}: {e}", path.display()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("cannot read {}: {e}", path.display()),
    }
    Settings { language: system_language(), ..Settings::default() }
}

pub fn save(settings: &Settings) {
    let path = location();
    let result = ron::ser::to_string_pretty(settings, ron::ser::PrettyConfig::default())
        .map_err(std::io::Error::other)
        .and_then(|text| std::fs::write(&path, text));
    if let Err(e) = result {
        log::warn!("cannot save {}: {e}", path.display());
    }
}

fn system_language() -> Language {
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
