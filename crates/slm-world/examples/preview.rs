//! Headless previews of the generated world from the cameras of the game.
//!
//! ```text
//! cargo run -p slm-world --example preview -- OUT_DIR [--size 960x540] [--frames 10]
//!     [--preset low|medium|high|ultra] [SHOT... | --at X,Y,Z,TX,TY,TZ[,FOV]...]
//! ```
//!
//! Shots named `p_*` show single props; without names the whole route is rendered.

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use glam::{EulerRot, Mat4, Quat, Vec3};
use slm_core::scene::{ModelId, RigidInstance, SceneFrame};
use slm_core::settings::{GraphicsSettings, Preset};
use slm_core::view::{CameraView, Fx, PropKind};
use slm_level::{DynamicId, GrappleKind, Look, layout};
use slm_render::Renderer;

fn look(from: Vec3, to: Vec3, fov: f32) -> CameraView {
    let d = (to - from).normalize();
    let rotation = Quat::from_euler(EulerRot::YXZ, (-d.x).atan2(-d.z), d.y.asin(), 0.0);
    CameraView {
        position: from,
        rotation,
        fov_y: fov.to_radians(),
        focus: None,
    }
}

/// Gameplay camera behind a player whose feet are at `feet`; `yaw` 0 looks at -Z.
fn follow(feet: [f32; 3], yaw: f32, pitch: f32) -> CameraView {
    let rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    let pivot = Vec3::from(feet) + Vec3::Y * 1.62;
    CameraView {
        position: pivot + rotation * Vec3::new(0.35, 0.28, 3.5),
        rotation,
        fov_y: 58f32.to_radians(),
        focus: None,
    }
}

fn route() -> Vec<(&'static str, CameraView)> {
    let v = Vec3::new;
    vec![
        ("title", look(v(2.7, 1.9, 6.2), v(0.0, 0.75, 3.9), 40.0)),
        ("sanctum", follow([0.0, 0.35, 2.2], 0.0, -0.05)),
        (
            "sanctum_back",
            look(v(0.0, 2.2, -6.5), v(0.0, 2.6, 6.0), 62.0),
        ),
        ("corridor", follow([0.0, 0.0, -8.0], 0.0, -0.04)),
        ("terrace", follow([0.0, 0.0, -21.0], 0.0, -0.03)),
        ("gap", follow([0.4, 0.0, -31.5], 0.0, -0.10)),
        ("slab", follow([0.4, -0.3, -37.8], 0.0, -0.06)),
        ("wallrun", follow([1.0, -0.3, -48.0], -0.06, 0.0)),
        (
            "wallrun_side",
            look(v(-2.6, 1.5, -55.5), v(2.3, 1.4, -62.0), 60.0),
        ),
        ("climb", follow([0.0, -0.3, -66.6], 0.0, 0.05)),
        ("upper", follow([0.0, 2.9, -75.0], 0.0, 0.05)),
        ("swing", follow([0.0, 2.9, -78.5], 0.0, 0.10)),
        ("garden", follow([0.0, 2.1, -110.0], 0.0, 0.02)),
        ("shrine", follow([1.0, 2.5, -116.0], 0.08, 0.0)),
        ("duel", follow([0.0, 2.6, -130.0], 0.0, -0.02)),
        (
            "shield_court",
            follow([-104.0, 3.0, -141.0], std::f32::consts::FRAC_PI_2, 0.0),
        ),
        (
            "armoury",
            look(v(-146.0, 3.8, -146.0), v(-151.0, 6.6, -160.0), 58.0),
        ),
        (
            "flight_deck",
            follow([-102.0, 3.0, -180.0], -std::f32::consts::FRAC_PI_2, 0.0),
        ),
        (
            "lake",
            look(v(4.5, 5.2, -133.0), v(28.0, 3.5, -143.0), 58.0),
        ),
        (
            "underwater",
            look(v(13.0, 0.4, -137.0), v(19.5, -3.0, -143.0), 62.0),
        ),
        ("camp", follow([0.0, 2.9, -146.0], 0.0, -0.02)),
        (
            "camp_close",
            look(v(4.6, 5.6, -155.5), v(-1.8, 4.4, -165.5), 55.0),
        ),
        (
            "forecourt",
            look(v(-2.5, 8.4, -168.2), v(0.0, 4.0, -174.5), 65.0),
        ),
        ("facade", follow([0.0, 3.9, -170.0], 0.0, 0.22)),
        (
            "facade_statue",
            look(v(5.0, 6.0, -174.0), v(10.5, 9.4, -183.0), 45.0),
        ),
        ("hall", follow([0.0, 4.0, -184.5], 0.0, 0.06)),
        ("arena", follow([0.0, 4.0, -197.0], 0.0, 0.10)),
        (
            "arena_back",
            look(v(6.0, 6.2, -225.0), v(-1.0, 9.0, -209.0), 62.0),
        ),
        ("exit", follow([0.0, 4.0, -222.0], 0.0, 0.08)),
        ("bridge", follow([0.0, 4.0, -239.0], 0.0, -0.06)),
        ("escape_wall", follow([-0.6, 4.0, -260.0], 0.10, 0.0)),
        ("escape_swing", follow([0.0, 4.0, -282.0], 0.0, 0.10)),
        ("zip", follow([0.0, 4.5, -315.0], 0.0, 0.22)),
        ("finale", follow([0.0, 12.0, -337.5], -0.06, 0.02)),
        ("finale_close", follow([0.6, 12.0, -346.4], -0.06, 0.05)),
        (
            "aerial_start",
            look(v(26.0, 24.0, 16.0), v(-3.0, -2.0, -34.0), 55.0),
        ),
        (
            "aerial_garden",
            look(v(-52.0, 38.0, -96.0), v(4.0, -2.0, -150.0), 55.0),
        ),
        (
            "aerial_temple",
            look(v(-44.0, 40.0, -172.0), v(2.0, 4.0, -222.0), 55.0),
        ),
        (
            "aerial_escape",
            look(v(-34.0, 26.0, -318.0), v(2.0, 2.0, -276.0), 55.0),
        ),
    ]
}

const PROPS: [(&str, PropKind, f32); 15] = [
    ("p_pod_wing_l", PropKind::PodWing(0), 2.6),
    ("p_pod_wing_r", PropKind::PodWing(1), 2.6),
    ("p_altar", PropKind::AltarSword, 0.8),
    ("p_gate", PropKind::TempleGate, 7.6),
    ("p_ring", PropKind::GateRing, 4.4),
    ("p_anchor", PropKind::GrappleAnchor, 3.0),
    ("p_barrier", PropKind::Barrier, 9.0),
    ("p_slab", PropKind::BridgeSlab(2), 6.6),
    ("p_core", PropKind::Core, 6.2),
    ("p_vial", PropKind::Vial, 0.5),
    ("p_relic", PropKind::Relic, 1.0),
    ("p_charge", PropKind::Charge, 0.8),
    ("p_drill", PropKind::Drill, 5.0),
    ("p_crate", PropKind::Crate, 2.0),
    ("p_shield", PropKind::WardenShield, 2.2),
];

/// Props where the simulation puts them at the start of the game.
fn placed_props() -> Vec<(PropKind, Mat4, f32)> {
    let l = layout();
    let mut list = vec![
        (PropKind::PodWing(0), Mat4::from_translation(l.pod), 0.0),
        (PropKind::PodWing(1), Mat4::from_translation(l.pod), 0.0),
        (PropKind::AltarSword, Mat4::from_translation(l.altar), 1.0),
        (PropKind::GateRing, Mat4::from_translation(l.gate_ring), 0.0),
        (PropKind::Core, Mat4::from_translation(l.core), 0.0),
        (PropKind::Drill, Mat4::from_translation(l.drill), 1.0),
        (PropKind::Relic, Mat4::from_translation(l.relic), 1.0),
    ];
    list.extend(l.vials.iter().map(|p| {
        (
            PropKind::Vial,
            Mat4::from_translation(*p + Vec3::Y * 0.45),
            1.0,
        )
    }));
    list.extend(
        l.charges
            .iter()
            .map(|p| (PropKind::Charge, Mat4::from_translation(*p), 1.0)),
    );
    for s in l.solids.iter().filter(|s| s.look == Look::Crate) {
        list.push((
            PropKind::Crate,
            Mat4::from_rotation_translation(s.rotation, s.position),
            1.0,
        ));
    }
    for g in l.grapples.iter().filter(|g| g.kind != GrappleKind::Pull) {
        list.push((
            PropKind::GrappleAnchor,
            Mat4::from_translation(g.position),
            0.0,
        ));
    }
    for d in &l.dynamics {
        let kind = match d.id {
            DynamicId::TempleGate => PropKind::TempleGate,
            DynamicId::Bridge(i) => PropKind::BridgeSlab(i),
            DynamicId::ArenaExit => PropKind::Barrier,
            DynamicId::ArenaEntry | DynamicId::Seal(_) => continue,
        };
        list.push((kind, Mat4::from_translation(d.position), 1.0));
    }
    list
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let mut args = std::env::args().skip(1);
    let out: PathBuf = args
        .next()
        .context("usage: preview OUT_DIR [options] [SHOT...]")?
        .into();
    let (mut size, mut frames, mut preset) = ((960u32, 540u32), 10u32, Preset::High);
    let (mut names, mut free) = (Vec::new(), Vec::new());
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--size" => {
                let text = value()?;
                let (w, h) = text.split_once('x').context("--size WIDTHxHEIGHT")?;
                size = (w.parse()?, h.parse()?);
            }
            "--frames" => frames = value()?.parse()?,
            "--preset" => {
                preset = match value()?.as_str() {
                    "low" => Preset::Low,
                    "medium" => Preset::Medium,
                    "high" => Preset::High,
                    "ultra" => Preset::Ultra,
                    other => bail!("unknown preset `{other}`"),
                }
            }
            "--at" => {
                let n: Vec<f32> = value()?
                    .split(',')
                    .map(|s| s.trim().parse())
                    .collect::<Result<_, _>>()?;
                anyhow::ensure!(n.len() >= 6, "--at X,Y,Z,TX,TY,TZ[,FOV]");
                free.push(look(
                    Vec3::new(n[0], n[1], n[2]),
                    Vec3::new(n[3], n[4], n[5]),
                    n.get(6).copied().unwrap_or(55.0),
                ));
            }
            _ => names.push(arg),
        }
    }
    std::fs::create_dir_all(&out)?;

    let started = Instant::now();
    let scene = slm_world::build_static();
    println!(
        "static scene: {:.2} s, {} models, {} blades",
        started.elapsed().as_secs_f32(),
        scene.models.len(),
        scene.grass.len()
    );
    let mut renderer = Renderer::headless(size, &GraphicsSettings::preset(preset))?;
    println!("adapter: {}", renderer.adapter_name());
    renderer.load_static(&scene)?;
    let mut upload = |kind| -> ModelId { renderer.add_model(&slm_world::build_prop(kind)) };
    let studio: Vec<(PropKind, ModelId)> = PROPS.iter().map(|p| (p.1, upload(p.1))).collect();
    let slabs: Vec<(PropKind, ModelId)> = (0..8)
        .map(|i| (PropKind::BridgeSlab(i), upload(PropKind::BridgeSlab(i))))
        .collect();
    let model = |kind: PropKind| {
        slabs
            .iter()
            .chain(&studio)
            .find(|m| m.0 == kind)
            .expect("every prop is uploaded")
            .1
    };
    let mut world: Vec<RigidInstance> = Vec::new();
    let mut lid_open = Vec::new();
    for (kind, place, state) in placed_props() {
        let pose = |state| place * slm_world::prop_pose(kind, state, 3.0);
        let opened = if matches!(kind, PropKind::PodWing(_)) { 1.0 } else { state };
        world.push(RigidInstance {
            model: model(kind),
            transform: pose(state),
            fx: Fx::default(),
        });
        lid_open.push(RigidInstance {
            model: model(kind),
            transform: pose(opened),
            fx: Fx::default(),
        });
    }

    let mut shots: Vec<(String, SceneFrame)> = Vec::new();
    let base = |camera| SceneFrame {
        camera,
        dt: 1.0 / 30.0,
        time: 40.0,
        ..Default::default()
    };
    let wanted = |name: &str| {
        if names.is_empty() {
            free.is_empty()
        } else {
            names.iter().any(|n| n == name)
        }
    };
    for (name, camera) in route().into_iter().filter(|(n, _)| wanted(n)) {
        let mut frame = base(camera);
        frame.rigid = if name == "title" {
            world.clone()
        } else {
            lid_open.clone()
        };
        shots.push((name.to_owned(), frame));
    }
    for (i, camera) in free.iter().enumerate() {
        let mut frame = base(*camera);
        frame.rigid = lid_open.clone();
        shots.push((format!("at_{i}"), frame));
    }
    for (name, kind, distance) in PROPS.into_iter().filter(|p| names.iter().any(|n| n == p.0)) {
        // In the open sky beside the garden, lit like everything else.
        let place = Vec3::new(-44.0, 30.0, -120.0);
        let mut frame = base(look(
            place + Vec3::new(0.55, 0.32, 0.77).normalize() * distance,
            place,
            42.0,
        ));
        frame.rigid = vec![RigidInstance {
            model: model(kind),
            transform: Mat4::from_translation(place),
            fx: Fx::default(),
        }];
        shots.push((name.to_owned(), frame));
    }
    for (name, frame) in shots {
        let started = Instant::now();
        let mut frame = frame;
        for _ in 0..frames.max(1) {
            renderer.render(&frame, &mut |_| {})?;
            frame.time += frame.dt;
        }
        renderer.capture()?.save(out.join(format!("{name}.png")))?;
        println!(
            "{name}: {:.1} s, {:?}",
            started.elapsed().as_secs_f32(),
            renderer.stats()
        );
    }
    Ok(())
}
