//! Edited mono takes by mvVoiceActing (CC0). See ASSETS_LICENSE.md for the source recordings.

use crate::dsp::cubic;

pub const EFFORT: &[&[u8]] = &[
    include_bytes!("../../voice/effort1.pcm"),
    include_bytes!("../../voice/effort2.pcm"),
    include_bytes!("../../voice/effort3.pcm"),
    include_bytes!("../../voice/effort4.pcm"),
];
pub const CRY: &[&[u8]] = &[
    include_bytes!("../../voice/cry1.pcm"),
    include_bytes!("../../voice/cry2.pcm"),
];
pub const HURT: &[&[u8]] = &[
    include_bytes!("../../voice/hurt1.pcm"),
    include_bytes!("../../voice/hurt2.pcm"),
    include_bytes!("../../voice/hurt3.pcm"),
    include_bytes!("../../voice/hurt4.pcm"),
];
pub const BREATH: &[&[u8]] = &[
    include_bytes!("../../voice/breath1.pcm"),
    include_bytes!("../../voice/breath2.pcm"),
    include_bytes!("../../voice/breath3.pcm"),
];
pub const GASP: &[&[u8]] = &[
    include_bytes!("../../voice/gasp1.pcm"),
    include_bytes!("../../voice/gasp2.pcm"),
];

/// Signed little-endian PCM, band limited during editing. The game runs at 48 kHz.
/// Prepare other device rates once on the loader thread.
pub fn samples(bytes: &[u8], rate: u32) -> Vec<f32> {
    const RATE: usize = 48_000;
    let mut pcm: Vec<f32> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| i16::from_le_bytes(pair) as f32 / 32768.0)
        .collect();
    let rate = rate as usize;
    if rate == RATE {
        return pcm;
    }
    let frames = pcm.len() * rate / RATE;
    pcm.extend([0.0, 0.0]);
    (0..frames)
        .map(|i| {
            let j = i * RATE / rate;
            let t = (i * RATE % rate) as f32 / rate as f32;
            cubic(pcm[j.saturating_sub(1)], pcm[j], pcm[j + 1], pcm[j + 2], t)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::{Bus, Sfx, peak_level, render_variant};

    #[test]
    fn voice_takes_are_short_calibrated_and_click_free_at_device_rates() {
        for &sfx in Sfx::ALL.iter().filter(|s| s.spec().bus == Bus::Voice) {
            let spec = sfx.spec();
            assert!(spec.variants > 1 && !spec.looped && spec.max == 1);
            for variant in 0..spec.variants {
                for rate in [22_050, 44_100, 48_000] {
                    let clip = render_variant(sfx, variant, rate);
                    let data = &clip.data()[1..=clip.frames()];
                    assert!((0.18..1.2).contains(&(data.len() as f32 / rate as f32)));
                    assert_eq!((data[0], data[data.len() - 1]), (0, 0));
                    let mono: Vec<_> = data.iter().map(|&s| s as f32 * clip.scale).collect();
                    let db = 20.0 * peak_level(&mono, rate).log10();
                    assert!(
                        (db - spec.level).abs() < 0.05,
                        "{sfx:?} {variant} {rate}: {db}"
                    );
                }
            }
        }
    }
}
