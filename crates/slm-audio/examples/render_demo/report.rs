//! Measurements printed next to every rendered file, to judge a mix without loudspeakers.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use anyhow::Result;
use tono_core::analysis::{spectral_frames, spectrogram_png_with, stats_stereo_with};
use tono_core::dsp::{loudness_lufs_gated, true_peak_oversampled};

pub struct Take {
    pub rate: u32,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-7).log10()
}

fn rms(x: impl Iterator<Item = f32>) -> f32 {
    let (mut sum, mut n) = (0.0f64, 0usize);
    for v in x {
        sum += (v as f64).powi(2);
        n += 1;
    }
    (sum / n.max(1) as f64).sqrt() as f32
}

impl Take {
    pub fn secs(&self) -> f32 {
        self.left.len() as f32 / self.rate as f32
    }

    fn mid(&self) -> Vec<f32> {
        self.left
            .iter()
            .zip(&self.right)
            .map(|(l, r)| 0.5 * (l + r))
            .collect()
    }

    pub fn lufs(&self, from: f32, to: f32) -> f32 {
        let at = |t: f32| ((t * self.rate as f32) as usize).min(self.left.len());
        let range = at(from)..at(to);
        loudness_lufs_gated(&[&self.left[range.clone()], &self.right[range]], self.rate)
    }

    /// Sudden steps that do not belong to the signal around them: `(seconds, how many times
    /// steeper than its neighbourhood)`.
    pub fn clicks(&self) -> Vec<(f32, f32)> {
        let mid = self.mid();
        let bend: Vec<f32> = mid
            .windows(3)
            .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
            .collect();
        let window = self.rate as usize / 200;
        let mut found = Vec::new();
        for (k, chunk) in bend.chunks(window).enumerate() {
            let (at, peak) = chunk
                .iter()
                .copied()
                .enumerate()
                .fold(
                    (0, 0.0f32),
                    |best, (i, x)| if x > best.1 { (i, x) } else { best },
                );
            // A transient keeps its neighbourhood busy; a click is alone.
            let start = (k * window).saturating_sub(window);
            let around = &bend[start..((k + 2) * window).min(bend.len())];
            let mut sorted = around.to_vec();
            sorted.sort_by(f32::total_cmp);
            let usual = sorted[sorted.len() * 9 / 10].max(1e-5);
            if peak > 0.004 && peak > usual * 22.0 {
                found.push(((k * window + at) as f32 / self.rate as f32, peak / usual));
            }
        }
        found
    }

    pub fn summary(&self, name: &str) -> String {
        let mid = self.mid();
        let frames = spectral_frames(&mid);
        let stats = stats_stereo_with(&self.left, &self.right, self.rate, &frames);
        let side = rms(self
            .left
            .iter()
            .zip(&self.right)
            .map(|(l, r)| 0.5 * (l - r)));
        let width = db(side) - db(rms(mid.iter().copied()));
        let peak = true_peak_oversampled(&self.left).max(true_peak_oversampled(&self.right));
        format!(
            "{name:<24} {:6.1} s  {:6.1} LUFS  true peak {:5.1} dB  width {width:5.1} dB  centroid {:5.0} Hz",
            self.secs(),
            self.lufs(0.0, self.secs()),
            db(peak),
            stats.spectral_centroid_hz,
        )
    }

    /// Loudness per slice of `every` seconds.
    pub fn contour(&self, every: f32) -> String {
        let mut line = String::from("    ");
        let mut t = 0.0;
        while t + every * 0.5 < self.secs() {
            line += &format!("{:4.0}", self.lufs(t, t + every).max(-99.0));
            t += every;
        }
        line
    }

    pub fn save(&self, folder: &Path, name: &str) -> Result<()> {
        let path = folder.join(format!("{name}.wav"));
        let mut out = BufWriter::new(File::create(path)?);
        let bytes = self.left.len() as u32 * 4;
        out.write_all(b"RIFF")?;
        out.write_all(&(36 + bytes).to_le_bytes())?;
        out.write_all(b"WAVEfmt ")?;
        out.write_all(&16u32.to_le_bytes())?;
        out.write_all(&1u16.to_le_bytes())?;
        out.write_all(&2u16.to_le_bytes())?;
        out.write_all(&self.rate.to_le_bytes())?;
        out.write_all(&(self.rate * 4).to_le_bytes())?;
        out.write_all(&4u16.to_le_bytes())?;
        out.write_all(&16u16.to_le_bytes())?;
        out.write_all(b"data")?;
        out.write_all(&bytes.to_le_bytes())?;
        for (l, r) in self.left.iter().zip(&self.right) {
            for x in [l, r] {
                out.write_all(&((x.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes())?;
            }
        }
        out.flush()?;
        let image = spectrogram_png_with(&spectral_frames(&self.mid()))?;
        std::fs::write(folder.join(format!("{name}.png")), image)?;
        Ok(())
    }
}
