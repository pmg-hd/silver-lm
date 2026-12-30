//! Adaptive score and effects synthesised with [`tono`](https://github.com/marmikshah/tono),
//! mixed with Silver's recorded vocal reactions.
//!
//! [`create`] returns at once and renders effects and score in the background; everything joins
//! as soon as it exists. [`AudioControl`] belongs to the game thread and
//! [`AudioRenderer`] to the audio thread. They share a lock-free queue of commands and a handful
//! of atomics, and the audio thread never allocates, locks or waits.
//!
//! ```text
//! GameEvent, AudioState ─▶ AudioControl ─ring, atomics─▶ AudioRenderer ─▶ device
//!                                                         ├─ Voices    effects around the listener
//!                                                         ├─ Physical  impacts computed as they happen
//!                                                         ├─ Friction  sliding and rolling, likewise
//!                                                         ├─ Director  layers, transitions, cues
//!                                                         └─ rooms, ducking, limiter
//! ```

pub mod clip;
mod control;
mod director;
mod dsp;
mod friction;
mod mixer;
mod physical;
mod ring;
pub mod score;
pub mod sfx;
mod shared;
mod synth;
mod voices;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use slm_core::settings::AudioSettings;

pub use control::AudioControl;
pub use mixer::AudioRenderer;

use clip::ScoreBank;
use control::Loader;
use sfx::SfxBank;
use shared::Shared;

/// Messages in flight. A frame of heavy combat sends about forty.
const QUEUE: usize = 1024;

/// Returns at once. Effects and score are rendered by background threads in the order the game
/// needs them, and whatever is not ready yet stays silent. Offline captures call
/// [`AudioControl::wait_until_ready`] first.
pub fn create(sample_rate: u32, settings: &AudioSettings) -> (AudioControl, AudioRenderer) {
    let sounds = Arc::new(SfxBank::new(sample_rate.clamp(22_050, 48_000), sample_rate));
    let score = Arc::new(ScoreBank::default());
    let shared = Arc::new(Shared::new(settings));
    let (outbox, inbox) = ring::channel(QUEUE);
    let loader = render_in_background(sounds.clone(), score.clone());
    let renderer = AudioRenderer::new(sample_rate, shared.clone(), sounds, score, inbox);
    (
        AudioControl::new(shared, outbox, loader, settings),
        renderer,
    )
}

/// Uses threads of its own, so that rendering never holds up the game's use of the global pool.
fn render_in_background(sounds: Arc<SfxBank>, score: Arc<ScoreBank>) -> Loader {
    let abandon = Arc::new(AtomicBool::new(false));
    let abandoned = abandon.clone();
    let work = move || {
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(cores.saturating_sub(2).clamp(1, 6))
            .thread_name(|i| format!("synth-{i}"))
            .build();
        let pool = match pool {
            Ok(pool) => pool,
            Err(e) => return log::error!("no threads to render audio, playing without: {e}"),
        };
        let started = std::time::Instant::now();
        let report = |what: &str, bytes: usize| {
            let secs = started.elapsed().as_secs_f32();
            log::info!("{what} rendered after {secs:.1} s, {} MB", bytes >> 20);
        };
        let stop = || abandoned.load(Relaxed);
        pool.install(|| {
            sounds.prepare_interface();
            score.prepare_title(&stop);
            sounds.prepare_all(&stop);
            report("effects", sounds.bytes());
            score.prepare_all(&stop);
            report("score", score.bytes());
        });
    };
    let thread = std::thread::Builder::new().name("synth".into()).spawn(work);
    let thread = thread
        .inspect_err(|e| log::error!("cannot render audio: {e}"))
        .ok();
    Loader { thread, abandon }
}
