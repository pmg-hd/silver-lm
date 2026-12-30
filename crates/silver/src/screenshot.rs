//! Save the composited window image without making PNG compression part of every frame.

use std::fs::{self, File};
use std::io::{BufWriter, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use image::{ImageFormat, RgbaImage};
use slm_render::Renderer;

/// At most one encoder can be running. Wait for it on shutdown, even after a quick F12 and quit.
#[derive(Default)]
pub struct ScreenshotWriter(Option<JoinHandle<()>>);

impl ScreenshotWriter {
    pub fn capture(&mut self, renderer: &mut Renderer) {
        if let Err(error) = self.start(renderer) {
            log::warn!("screenshot failed: {error:#}");
        }
    }

    fn start(&mut self, renderer: &mut Renderer) -> Result<()> {
        let dir = std::env::current_dir()?.join("screenshots");
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let image = renderer.capture().context("reading the presented frame")?;
        self.finish();
        let worker = thread::Builder::new()
            .name("screenshot".into())
            .spawn(move || match save(&dir, stamp, &image) {
                Ok(path) => log::info!("screenshot saved to {}", path.display()),
                Err(error) => log::warn!("cannot save screenshot in {}: {error:#}", dir.display()),
            })?;
        self.0 = Some(worker);
        Ok(())
    }

    fn finish(&mut self) {
        if let Some(worker) = self.0.take()
            && worker.join().is_err()
        {
            log::warn!("screenshot encoder stopped unexpectedly");
        }
    }
}

impl Drop for ScreenshotWriter {
    fn drop(&mut self) {
        self.finish();
    }
}

fn save(dir: &Path, stamp: u128, image: &RgbaImage) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    // Multiple instances can share a working directory and a timestamp.
    for index in 0..1000 {
        let path = dir.join(format!("silver-{stamp}-{index:03}.png"));
        let file = match File::create_new(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        };
        let mut output = BufWriter::new(file);
        let result = image
            .write_to(&mut output, ImageFormat::Png)
            .and_then(|()| output.flush().map_err(Into::into));
        if let Err(error) = result {
            drop(output);
            let _ = fs::remove_file(&path);
            return Err(error.into());
        }
        return Ok(path);
    }
    bail!("all screenshot names for {stamp} are already taken")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_timestamp_preserves_both_frames_and_a_blocked_directory_returns_an_error() {
        let dir = std::env::temp_dir().join(format!("slm-screenshots-{}", std::process::id()));
        let mut image = RgbaImage::from_pixel(3, 2, image::Rgba([0, 255, 0, 255]));
        let green = save(&dir, 42, &image).unwrap();
        image.put_pixel(1, 0, image::Rgba([255, 0, 0, 255]));
        let red = save(&dir, 42, &image).unwrap();
        assert_ne!(green, red);
        assert!(save(&green, 42, &image).is_err());
        assert_eq!(
            image::open(&green).unwrap().to_rgba8().get_pixel(1, 0).0,
            [0, 255, 0, 255]
        );
        assert_eq!(image::open(&red).unwrap().to_rgba8(), image);
        fs::remove_file(green).unwrap();
        fs::remove_file(red).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
