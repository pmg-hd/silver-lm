//! SDL3 playback stream fed by the synthesiser, plus an offline WAV sink for headless captures.

use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use sdl3::audio::{AudioCallback, AudioFormat, AudioSpec, AudioStream, AudioStreamWithCallback};
use slm_audio::AudioRenderer;

pub const SAMPLE_RATE: u32 = 48_000;

pub struct Callback {
    renderer: AudioRenderer,
    /// Sized once for the largest request seen, so the audio thread settles without allocating.
    buffer: Vec<f32>,
}

impl AudioCallback<f32> for Callback {
    fn callback(&mut self, stream: &mut AudioStream, requested: i32) {
        let samples = requested.max(0) as usize & !1;
        if samples == 0 {
            return;
        }
        if self.buffer.len() < samples {
            self.buffer.resize(samples, 0.0);
        }
        let out = &mut self.buffer[..samples];
        self.renderer.fill(out);
        // A failed push only drops this block; the next callback recovers.
        let _ = stream.put_data_f32(out);
    }
}

/// Opens the default device and starts playing.
pub fn play(sdl: &sdl3::Sdl, renderer: AudioRenderer) -> Result<AudioStreamWithCallback<Callback>> {
    let spec = AudioSpec {
        freq: Some(SAMPLE_RATE as i32),
        channels: Some(2),
        format: Some(AudioFormat::f32_sys()),
    };
    let callback = Callback { renderer, buffer: vec![0.0; 8192] };
    let stream = sdl.audio()?.open_playback_stream(&spec, callback).context("opening the audio device")?;
    stream.resume().context("starting audio playback")?;
    Ok(stream)
}

/// Writes interleaved stereo samples as 16-bit PCM.
pub fn write_wav(path: &Path, samples: &[f32]) -> Result<()> {
    let bytes = samples.len() as u32 * 2;
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + bytes).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&2u16.to_le_bytes())?;
    out.write_all(&SAMPLE_RATE.to_le_bytes())?;
    out.write_all(&(SAMPLE_RATE * 4).to_le_bytes())?;
    out.write_all(&4u16.to_le_bytes())?;
    out.write_all(&16u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&bytes.to_le_bytes())?;
    for s in samples {
        out.write_all(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())?;
    }
    out.flush()?;
    Ok(())
}
