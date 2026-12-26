//! Locating files shipped next to the executable.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Returns the `assets` directory.
///
/// Lookup order: `SLM_ASSETS`, next to the executable, any ancestor of the executable,
/// any ancestor of the working directory, and finally the source checkout.
pub fn root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        if let Some(dir) = std::env::var_os("SLM_ASSETS") {
            return PathBuf::from(dir);
        }
        let starts = [std::env::current_exe().ok(), std::env::current_dir().ok()];
        for start in starts.into_iter().flatten() {
            for dir in start.ancestors() {
                let candidate = dir.join("assets");
                if candidate.join("locales").is_dir() {
                    return candidate;
                }
            }
        }
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
    })
}

/// Joins a `/`-separated relative path onto the assets directory.
pub fn path(relative: &str) -> PathBuf {
    let mut out = root().to_path_buf();
    out.extend(relative.split('/'));
    out
}

/// Reads a text asset, naming the file in the error.
pub fn read_text(relative: &str) -> anyhow::Result<String> {
    let full = path(relative);
    std::fs::read_to_string(&full).map_err(|e| anyhow::anyhow!("reading {}: {e}", full.display()))
}

/// Reads a binary asset, naming the file in the error.
pub fn read_bytes(relative: &str) -> anyhow::Result<Vec<u8>> {
    let full = path(relative);
    std::fs::read(&full).map_err(|e| anyhow::anyhow!("reading {}: {e}", full.display()))
}
