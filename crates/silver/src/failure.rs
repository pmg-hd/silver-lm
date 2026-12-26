//! Telling the player why the game cannot go on. A release on Windows has no console, so without
//! this it would just vanish.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

use sdl3::messagebox::{MessageBoxFlag, show_simple_message_box};
use slm_core::i18n::Language;

use crate::preferences;

/// Interface texts built into the program, because the files next to it may be what is missing.
const TEXTS: [(Language, &str); 3] = [
    (Language::English, include_str!("../../../assets/locales/en/ui.json")),
    (Language::Spanish, include_str!("../../../assets/locales/es/ui.json")),
    (Language::Japanese, include_str!("../../../assets/locales/ja/ui.json")),
];

/// Attached as context to errors the player can do something about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Files,
    Graphics,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Failure::Files => "game files missing or damaged",
            Failure::Graphics => "no usable graphics adapter",
        })
    }
}

impl std::error::Error for Failure {}

fn log_path() -> PathBuf {
    preferences::directory().join("silver.log")
}

/// Copies the log to a file next to the settings, besides the console if there is one.
pub fn log_file() -> Option<Box<dyn Write + Send>> {
    struct Both(File);
    impl Write for Both {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            // Without a console this fails, and the file is what matters.
            let _ = std::io::stderr().write_all(bytes);
            self.0.write(bytes)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0.flush()
        }
    }
    Some(Box::new(Both(File::create(log_path()).ok()?)))
}

/// Logs every panic. One on the main thread is the end of the game and is also shown; the others
/// reach the main thread as errors.
pub fn watch_panics(language: Language) {
    std::panic::set_hook(Box::new(move |info| {
        log::error!("{info}");
        if std::thread::current().name() == Some("main") {
            show(&message(None, language));
        }
    }));
}

pub fn report(error: &anyhow::Error, language: Language) {
    log::error!("{error:?}");
    show(&message(error.downcast_ref().copied(), language));
}

fn message(failure: Option<Failure>, language: Language) -> String {
    let source = TEXTS.iter().find(|(l, _)| *l == language).map_or("{}", |(_, text)| text);
    let table: BTreeMap<String, String> = serde_json::from_str(source).unwrap_or_default();
    let text = |key: &str| table.get(key).cloned().unwrap_or_default();
    let reason = text(match failure {
        Some(Failure::Files) => "error.files",
        Some(Failure::Graphics) => "error.graphics",
        None => "error.other",
    });
    format!("{reason}\n\n{}\n{}", text("error.log"), log_path().display())
}

fn show(message: &str) {
    if let Err(e) = show_simple_message_box(MessageBoxFlag::ERROR, "Silver and the Last Meridian", message, None) {
        log::warn!("cannot show a message box: {e}");
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::*;

    #[test]
    fn every_failure_is_explained_in_every_language() {
        for language in Language::ALL {
            let all = [None, Some(Failure::Files), Some(Failure::Graphics)].map(|f| message(f, language));
            assert!(all.iter().all(|m| m.contains("silver.log") && !m.starts_with('\n')));
            assert!(all[0] != all[1] && all[1] != all[2]);
        }
    }

    #[test]
    fn the_cause_survives_more_context() {
        let error = Err::<(), _>(anyhow::anyhow!("no such file"))
            .context(Failure::Files)
            .context("loading")
            .unwrap_err();
        assert_eq!(error.downcast_ref::<Failure>(), Some(&Failure::Files));
    }
}
