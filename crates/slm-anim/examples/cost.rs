//! Processor time of one animator update, per character and physics setting.
//!
//! ```text
//! cargo run -p slm-anim --example cost [-- MODEL.glb ...]
//! ```

use std::time::Instant;

use anyhow::Result;
use glam::{Quat, Vec3};
use slm_anim::{AnimEnv, Animator, CharacterAsset, ClipLibrary};
use slm_core::settings::PhysicsRate;
use slm_core::view::{ActorKind, ActorView, BodyState, Fx, Loadout, Motion};

const FRAMES: usize = 1200;
const DT: f32 = 1.0 / 60.0;

fn main() -> Result<()> {
    let mut models: Vec<_> = std::env::args()
        .skip(1)
        .map(std::path::PathBuf::from)
        .collect();
    if models.is_empty() {
        models = ["silver", "guardian", "warden", "trooper", "soren"]
            .map(|n| slm_core::assets::path(&format!("models/{n}.glb")))
            .to_vec();
    }
    let library = ClipLibrary::load()?;
    println!("microseconds per update, median and worst hundredth");
    for path in models {
        let asset = CharacterAsset::load_file(&path)?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let kind = match name.as_ref() {
            "guardian" => ActorKind::Guardian,
            "warden" => ActorKind::Warden,
            "trooper" => ActorKind::Trooper,
            "soren" => ActorKind::Soren,
            _ => ActorKind::Silver,
        };
        for rate in [
            PhysicsRate::Full,
            PhysicsRate::Half,
            PhysicsRate::Simplified,
        ] {
            let mut samples = measure(&asset, &library, kind, rate);
            samples.sort_by(f64::total_cmp);
            // Unlike the mean, the median survives a busy machine.
            let median = samples[samples.len() / 2];
            println!(
                "{name:>12} {rate:?}: {median:6.1} {:6.1}",
                samples[samples.len() * 99 / 100]
            );
        }
    }
    Ok(())
}

/// Runs, jumps and fights in circles for a while.
fn measure(
    asset: &CharacterAsset,
    library: &ClipLibrary,
    kind: ActorKind,
    physics: PhysicsRate,
) -> Vec<f64> {
    let mut animator = Animator::new(asset, library);
    let mut actor = ActorView {
        id: 1,
        kind,
        position: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        body: BodyState::default(),
        loadout: Loadout {
            has_sword: true,
            sword_out: 1.0,
            ..Loadout::default()
        },
        fx: Fx::default(),
    };
    (0..FRAMES)
        .map(|i| {
            let t = i as f32 * DT;
            let phase = t % 3.0;
            actor.rotation = Quat::from_rotation_y(t * 0.8);
            actor.body.velocity = actor.rotation * Vec3::NEG_Z * 5.4;
            actor.position += actor.body.velocity * DT;
            (actor.body.motion, actor.body.time) = match phase {
                p if p < 1.5 => (Motion::Ground, p),
                p if p < 2.1 => (
                    Motion::Light {
                        step: (t / 3.0) as u8 % 4,
                    },
                    p - 1.5,
                ),
                p => (Motion::Air, p - 2.1),
            };
            actor.body.progress = (actor.body.time / 0.6).min(1.0);
            actor.body.grounded = actor.body.motion != Motion::Air;
            let env = AnimEnv {
                wind: Vec3::new(1.2, 0.0, -0.6),
                time: t,
                underwater: false,
                physics,
                ground: &|_| Some((0.0, Vec3::Y)),
                partner: None,
            };
            let start = Instant::now();
            animator.update(asset, library, &actor, &env, DT);
            start.elapsed().as_secs_f64() * 1e6
        })
        .collect()
}
