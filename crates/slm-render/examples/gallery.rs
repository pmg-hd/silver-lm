//! Headless renderer that writes PNG previews of a material test scene.
//!
//! ```text
//! cargo run -p slm-render --example gallery -- OUT_DIR [--size 960x540] [--frames 12]
//!     [--preset low|medium|high|ultra] [--aa off|fxaa|taa] [--scale 0.5..1] [--pan M_PER_S]
//!     [--character FILE.glb] [--clip NAME] [--clip-time SECONDS] [--hero-light 0..1]
//!     [--level] [--raking-light] [SHOT...]
//! ```
//!
//! Without shot names every shot is rendered. `--level` shows the prologue level instead of the test
//! scene. `--raking-light` lowers the prologue sun for inspecting floor, edge, wall, trim and ivy.
//! `--character` takes any humanoid that follows
//! docs/CHARACTERS.md; without it a simple built-in figure stands in.

#[path = "gallery/character.rs"]
mod character;
#[path = "gallery/effects.rs"]
mod effects;
#[path = "gallery/shapes.rs"]
mod shapes;

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use glam::{EulerRot, Mat4, Quat, Vec3};
use slm_core::glam;
use slm_core::scene::{Displacer, ModelId, PointLight, RigidInstance, SceneFrame, SkinnedInstance};
use slm_core::settings::{AntiAliasing, GraphicsSettings, Preset};
use slm_core::view::{Atmosphere, CameraView, Focus, Fx};
use slm_render::Renderer;

struct Options {
    out: PathBuf,
    size: (u32, u32),
    frames: u32,
    preset: Preset,
    aa: Option<AntiAliasing>,
    scale: Option<f32>,
    character: Option<PathBuf>,
    clip: String,
    clip_time: f32,
    shots: Vec<String>,
    level: bool,
    raking_light: bool,
    /// Sideways camera speed in metres per second, to judge the temporal filter.
    pan: f32,
    hero_light: f32,
}

fn options() -> Result<Options> {
    let mut args = std::env::args().skip(1);
    let mut options = Options {
        out: args
            .next()
            .context("usage: gallery OUT_DIR [options] [SHOT...]")?
            .into(),
        size: (960, 540),
        frames: 12,
        preset: Preset::High,
        aa: None,
        scale: None,
        character: None,
        clip: "Idle_Loop".to_owned(),
        clip_time: 0.5,
        shots: Vec::new(),
        level: false,
        raking_light: false,
        pan: 0.0,
        hero_light: 0.6,
    };
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--size" => {
                let text = value()?;
                let (w, h) = text.split_once('x').context("--size WIDTHxHEIGHT")?;
                options.size = (w.parse()?, h.parse()?);
            }
            "--frames" => options.frames = value()?.parse()?,
            "--level" => options.level = true,
            "--raking-light" => {
                options.level = true;
                options.raking_light = true;
            }
            "--pan" => options.pan = value()?.parse()?,
            "--hero-light" => options.hero_light = value()?.parse()?,
            "--scale" => options.scale = Some(value()?.parse()?),
            "--character" => options.character = Some(value()?.into()),
            "--clip" => options.clip = value()?,
            "--clip-time" => options.clip_time = value()?.parse()?,
            "--aa" => {
                options.aa = Some(match value()?.as_str() {
                    "off" => AntiAliasing::Off,
                    "fxaa" => AntiAliasing::Fxaa,
                    "taa" => AntiAliasing::Taa,
                    other => bail!("unknown anti-aliasing `{other}`"),
                });
            }
            "--preset" => {
                options.preset = match value()?.as_str() {
                    "low" => Preset::Low,
                    "medium" => Preset::Medium,
                    "high" => Preset::High,
                    "ultra" => Preset::Ultra,
                    other => bail!("unknown preset `{other}`"),
                };
            }
            other if other.starts_with("--") => bail!("unknown option `{other}`"),
            shot => options.shots.push(shot.to_owned()),
        }
    }
    Ok(options)
}

fn look(from: Vec3, to: Vec3, fov_degrees: f32) -> CameraView {
    let d = (to - from).normalize();
    let rotation = Quat::from_euler(EulerRot::YXZ, (-d.x).atan2(-d.z), d.y.asin(), 0.0);
    CameraView {
        position: from,
        rotation,
        fov_y: fov_degrees.to_radians(),
        focus: None,
    }
}

struct Cast {
    figure: ModelId,
    palette: Vec<Mat4>,
    face_height: f32,
    knot: ModelId,
}

impl Cast {
    fn stand(&self, key: u64, position: Vec3, yaw: f32, fx: Fx) -> SkinnedInstance {
        let place = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), position);
        SkinnedInstance {
            model: self.figure,
            key,
            palette: self.palette.iter().map(|m| place * *m).collect(),
            center: position + Vec3::Y * 0.9,
            radius: 1.2,
            face_forward: Quat::from_rotation_y(yaw) * Vec3::NEG_Z,
            fx,
        }
    }
}

/// `(name, frame)` for every preview.
fn material_shots(cast: &Cast) -> Vec<(&'static str, SceneFrame)> {
    let base = |camera| SceneFrame {
        camera,
        dt: 1.0 / 30.0,
        time: 40.0,
        ..Default::default()
    };
    let hero = shapes::FIGURE_SPOT;
    let face = hero + Vec3::Y * cast.face_height;
    let front = Vec3::new(0.0, 0.0, -1.0);
    let dry = Fx {
        hero: 1.0,
        ..Fx::default()
    };
    let mut list = Vec::new();

    let mut frame = base(look(
        Vec3::new(0.0, 1.75, 5.6),
        Vec3::new(0.0, 0.95, 0.0),
        46.0,
    ));
    frame.rigid.push(RigidInstance {
        model: cast.knot,
        transform: Mat4::from_translation(Vec3::new(0.0, 2.35, -0.6)),
        fx: dry,
    });
    list.push(("materials", frame));
    list.push((
        "close",
        base(look(
            Vec3::new(-0.9, 1.0, 2.3),
            Vec3::new(-0.9, 0.45, 0.0),
            50.0,
        )),
    ));
    list.push((
        "close_metal",
        base(look(
            Vec3::new(0.95, 0.9, 1.9),
            Vec3::new(0.95, 0.42, 0.0),
            50.0,
        )),
    ));

    let mut frame = base(look(
        hero + front * 3.4 + Vec3::new(0.7, 1.35, 0.0),
        hero + Vec3::Y * 0.92,
        40.0,
    ));
    frame.skinned.push(cast.stand(1, hero, 0.0, dry));
    list.push(("character", frame.clone()));
    frame.camera = look(
        hero - front * 2.9 + Vec3::new(-0.9, 1.5, 0.0),
        hero + Vec3::Y * 0.95,
        48.0,
    );
    list.push(("character_back", frame.clone()));
    frame.camera = look(
        face + front * 0.95 + Vec3::new(0.24, 0.05, 0.0),
        face + Vec3::Y * -0.03,
        32.0,
    );
    list.push(("face", frame.clone()));
    // The two hardest backgrounds for her: broken stone while the sky is torn, seen from behind.
    let mut torn = frame.clone();
    torn.atmosphere.fracture = 1.0;
    torn.camera = look(
        hero - front * 2.9 + Vec3::new(0.9, 1.9, 0.0),
        hero + Vec3::Y * 0.85,
        46.0,
    );
    list.push(("character_torn", torn));

    frame.camera = look(
        hero + front * 1.7 + Vec3::new(-0.75, 1.25, 0.0),
        hero + Vec3::Y * 1.08,
        44.0,
    );
    list.push(("bust", frame.clone()));

    frame.skinned = vec![cast.stand(
        1,
        hero,
        0.0,
        Fx {
            wetness: 1.0,
            ..dry
        },
    )];
    frame.camera = look(
        hero + front * 1.9 + Vec3::new(0.55, 1.45, 0.0),
        hero + Vec3::Y * 1.18,
        38.0,
    );
    list.push(("wet", frame.clone()));

    frame.skinned = vec![
        cast.stand(1, hero + Vec3::X * 0.75, 0.0, Fx { ghost: 1.0, ..dry }),
        cast.stand(
            2,
            hero - Vec3::X * 0.75,
            0.0,
            Fx {
                dissolve: 0.5,
                ..dry
            },
        ),
        cast.stand(
            3,
            hero + Vec3::new(2.1, 0.0, 0.4),
            0.3,
            Fx {
                flash: [1.2, 0.5, 0.3],
                ..dry
            },
        ),
    ];
    frame.camera = look(
        hero + front * 3.9 + Vec3::new(0.7, 1.4, 0.0),
        hero + Vec3::new(0.55, 0.92, 0.0),
        42.0,
    );
    list.push(("effects", frame));

    let mut echo = base(look(
        hero + front * 2.0 + Vec3::new(-0.9, 1.35, 0.0),
        hero + Vec3::Y * 1.12,
        40.0,
    ));
    echo.skinned
        .push(cast.stand(1, hero, 0.5, Fx { ghost: 1.0, ..dry }));
    list.push(("echo", echo));

    let mut vista = base(look(
        Vec3::new(-3.0, 2.4, 9.0),
        Vec3::new(1.5, 3.6, -30.0),
        55.0,
    ));
    vista
        .skinned
        .push(cast.stand(1, Vec3::new(-0.6, 0.0, 2.4), 0.2, dry));
    list.push(("vista", vista.clone()));
    vista.atmosphere = Atmosphere {
        fracture: 1.0,
        ..Default::default()
    };
    list.push(("fracture", vista.clone()));
    vista.atmosphere = Atmosphere {
        focus_time: 1.0,
        ..Default::default()
    };
    list.push(("focus_time", vista));

    for (name, direction) in [
        ("sky_lit", Vec3::new(-0.52, 0.26, 0.42)),
        ("sky_side", Vec3::new(-0.42, 0.22, -0.52)),
    ] {
        let from = Vec3::new(0.0, 30.0, 0.0);
        list.push((name, base(look(from, from + direction, 60.0))));
    }
    let toward_sun = Vec3::new(0.52, 0.30, -0.42).normalize();
    list.push((
        "sun",
        base(look(
            Vec3::new(-2.0, 1.8, 6.0),
            Vec3::new(-2.0, 1.8, 6.0) + toward_sun,
            60.0,
        )),
    ));
    list.push((
        "down",
        base(look(
            Vec3::new(0.0, 6.0, -11.5),
            Vec3::new(6.0, -26.0, -60.0),
            60.0,
        )),
    ));

    let mut staged = base(look(
        hero + front * 2.3 + Vec3::new(0.9, 1.5, 0.0),
        hero + Vec3::Y * 1.25,
        34.0,
    ));
    staged.skinned.push(cast.stand(1, hero, 0.0, dry));
    staged.camera.focus = Some(Focus {
        distance: 2.4,
        blur: 1.0,
    });
    list.push(("depth_of_field", staged));

    let mut night = base(look(
        Vec3::new(-6.4, 1.6, 0.6),
        Vec3::new(-7.6, 1.0, -6.0),
        50.0,
    ));
    night.lights = vec![
        PointLight {
            position: Vec3::new(-7.4, 1.2, -4.2),
            radius: 7.0,
            color: Vec3::new(0.7, 2.6, 5.0),
        },
        PointLight {
            position: Vec3::new(-5.2, 0.8, -5.2),
            radius: 5.0,
            color: Vec3::new(4.5, 1.3, 0.4),
        },
    ];
    list.push(("lights", night));
    list
}

/// The view of the player at every checkpoint of the level, plus two overviews.
fn level_shots(cast: &Cast) -> Vec<(String, SceneFrame)> {
    let base = |camera| SceneFrame {
        camera,
        dt: 1.0 / 30.0,
        time: 40.0,
        ..Default::default()
    };
    let mut list: Vec<(String, SceneFrame)> = Vec::new();
    for checkpoint in &slm_level::layout().checkpoints {
        let facing = Quat::from_rotation_y(checkpoint.yaw);
        let head = checkpoint.spawn + Vec3::Y * 1.45;
        let mut frame = base(look(
            head + facing * Vec3::new(0.55, 0.45, 3.6),
            head + facing * Vec3::NEG_Z * 4.0,
            58.0,
        ));
        frame
            .skinned
            .push(cast.stand(1, checkpoint.spawn, checkpoint.yaw, Fx::default()));
        list.push((format!("{:?}", checkpoint.id).to_lowercase(), frame));
    }
    // Places without a checkpoint: grass, tall grass, the lake from above and from below.
    let ground = |x: f32, z: f32| Vec3::new(x, slm_level::terrain::height(x, z), z);
    let mut place = |name: &str, spot: Vec3, from: Vec3, to: Vec3, fov: f32| {
        let mut frame = base(look(from, to, fov));
        frame.skinned.push(cast.stand(1, spot, 0.6, Fx::default()));
        frame.displacers.push(Displacer {
            position: spot,
            radius: 0.54,
            velocity: Vec3::new(0.0, 0.0, -3.0),
        });
        list.push((name.to_owned(), frame));
    };
    let meadow = ground(-8.0, -133.0);
    let dock = slm_level::canopy::DOCK;
    place(
        "rainseed",
        dock - Vec3::Z * 3.,
        dock + Vec3::new(1.2, 2.05, 1.3),
        dock + Vec3::new(-0.9, 5., -34.),
        59.,
    );
    let nest = slm_level::canopy::NEST;
    place(
        "watch",
        nest + Vec3::X * 3.,
        nest + Vec3::new(-2., 2.2, 0.),
        nest + Vec3::new(32., 12., -10.),
        56.,
    );
    place(
        "meadow",
        meadow,
        meadow + Vec3::new(1.2, 0.8, 2.2),
        meadow + Vec3::new(-1.0, 0.3, -2.0),
        58.0,
    );
    let tall = ground(-14.5, -152.0);
    place(
        "tall",
        tall,
        tall + Vec3::new(1.2, 1.9, 4.2),
        tall + Vec3::new(0.0, 0.8, -3.0),
        58.0,
    );
    let water = slm_level::layout().water;
    let surface = |x: f32, z: f32| Vec3::new(water.center.x + x, water.level, water.center.y + z);
    let shore = surface(-8.0, 6.0);
    place(
        "lake",
        shore - Vec3::Y * 0.6,
        shore + Vec3::new(-5.0, 1.8, 5.0),
        shore + Vec3::new(6.0, 0.0, -6.0),
        58.0,
    );
    place(
        "falls",
        surface(2.0, 0.0) - Vec3::Y * 0.9,
        surface(-3.0, 4.0) + Vec3::Y * 1.2,
        slm_level::layout().waterfall.bottom + Vec3::Y * 4.0,
        60.0,
    );
    place(
        "dive",
        surface(1.0, -2.0) - Vec3::Y * 2.4,
        surface(-2.5, 1.5) - Vec3::Y * 1.6,
        surface(3.0, -5.0) - Vec3::Y * 1.4,
        64.0,
    );
    place(
        "skim",
        surface(0.0, -3.0) - Vec3::Y * 0.9,
        surface(-1.0, 1.5) + Vec3::Y * 0.04,
        surface(0.0, -5.0) + Vec3::Y * 0.1,
        64.0,
    );

    let spawn = slm_level::layout().checkpoints[1].spawn;
    let above = base(look(
        spawn + Vec3::new(26.0, 20.0, 18.0),
        spawn + Vec3::new(0.0, 0.0, -26.0),
        55.0,
    ));
    list.push(("overview_causeway".to_owned(), above));
    let temple = slm_level::layout().warden;
    let above = base(look(
        temple + Vec3::new(-48.0, 34.0, 78.0),
        temple + Vec3::new(0.0, 6.0, 0.0),
        55.0,
    ));
    list.push(("overview_temple".to_owned(), above));
    // Fixed cameras make it possible to compare geometry, parallax and wind
    // independently of the player pose. Keep the same time across TAA runs.
    for (name, eye, aim, fov) in [
        ("sanctuary", [1901., 2.6, -502.], [1900., 6., -540.], 55.),
        ("court_rain", [1900., 5., -524.], [1900., 8., -546.], 58.),
        ("well", [1900., 9.4, -579.], [1900., 10., -593.], 57.),
        ("vault", [1904., 8.5, -582.], [1896., 13., -591.], 65.),
        ("gallery_rain", [1906., 10., -555.], [1896., 12., -568.], 65.),
        ("crown", [1929., 18., -570.], [1929., 21., -556.], 61.),
        ("canopy", [1947., 32., -515.], [1908., 10., -553.], 56.),
        ("cable", [1929., 19.5, -556.], [1929., 4., -518.], 64.),
        ("plaza", [-3.0, -12.2, -741.0], [3.0, -11.8, -753.0], 52.0),
        (
            "waterfront",
            [-10.0, -13.5, -698.0],
            [-11.0, -11.7, -719.0],
            52.0,
        ),
        ("garden", [2.0, -11.9, -779.0], [-7.5, -11.0, -787.0], 48.0),
        ("market", [1.0, -12.4, -701.0], [9.0, -12.1, -708.0], 52.0),
        ("gorge", [19.0, -24.2, -400.0], [41.0, -22.0, -424.0], 55.0),
        ("bend", [-25.0, -23.2, -579.0], [-36.0, -22.0, -603.0], 54.0),
        ("reach", [4.0, -4.0, -496.0], [18.0, -19.0, -520.0], 53.0),
        ("landing", [0.0, -12.0, -690.0], [0.0, -10.0, -709.0], 55.0),
        ("floor", [-1.86, 0.26, 68.45], [-0.72, 0.0, 68.17], 36.0),
        ("edge", [-1.93, 0.46, 67.78], [-0.95, -0.07, 67.18], 39.0),
        ("wall", [-2.13, 1.52, 81.10], [-2.68, 1.46, 82.23], 38.0),
        ("trim", [-1.81, 3.19, 81.46], [-2.65, 3.35, 82.52], 37.0),
        ("ivy", [4.49, 1.09, 84.38], [3.55, 0.78, 82.84], 41.0),
    ] {
        let frame = base(look(eye.into(), aim.into(), fov));
        list.push((name.to_owned(), frame));
    }
    list
}

/// Where effects are shown: ground position and camera.
fn test_stage() -> (Vec3, CameraView) {
    let spot = Vec3::new(0.0, 0.0, 1.5);
    (
        spot,
        look(spot + Vec3::new(0.0, 2.2, 7.0), spot + Vec3::Y * 1.9, 42.0),
    )
}

fn level_stage() -> (Vec3, CameraView) {
    let checkpoint = &slm_level::layout().checkpoints[1];
    let facing = Quat::from_rotation_y(checkpoint.yaw);
    let spot = checkpoint.spawn + facing * Vec3::NEG_Z * 2.0;
    (
        spot,
        look(
            spot + facing * Vec3::new(0.0, 2.2, 7.0),
            spot + Vec3::Y * 1.9,
            42.0,
        ),
    )
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let options = options()?;
    std::fs::create_dir_all(&options.out)?;
    let mut settings = GraphicsSettings::preset(options.preset);
    settings.hero_light = options.hero_light;
    settings.anti_aliasing = options.aa.unwrap_or(settings.anti_aliasing);
    settings.render_scale = options.scale.unwrap_or(settings.render_scale);

    let started = Instant::now();
    let mut renderer = Renderer::headless(options.size, &settings)?;
    println!("adapter: {}", renderer.adapter_name());
    let mut scene = if options.level {
        slm_world::build_static()
    } else {
        shapes::scene()
    };
    if options.raking_light {
        scene.sun_direction = Vec3::new(0.28, 0.38, -0.88).normalize();
    }
    let instances: usize = scene.models.iter().map(|(_, places)| places.len()).sum();
    println!(
        "scene: {} models, {instances} instances",
        scene.models.len()
    );
    renderer.load_static(&scene)?;
    let figure = match &options.character {
        Some(file) => character::load(file, &options.clip, options.clip_time)?,
        None => character::stand_in(),
    };
    let cast = Cast {
        figure: renderer.add_skinned_model(&figure.model),
        palette: figure.palette,
        face_height: figure.face_height,
        knot: renderer.add_model(&shapes::knot()),
    };
    println!("ready in {:.1} s", started.elapsed().as_secs_f32());

    let mut shots: Vec<(String, SceneFrame)> = if options.level {
        level_shots(&cast)
    } else {
        material_shots(&cast)
            .into_iter()
            .map(|(name, frame)| (name.to_owned(), frame))
            .collect()
    };
    let mut cues = std::collections::HashMap::new();
    let (stage, view) = if options.level {
        level_stage()
    } else {
        test_stage()
    };
    let empty = SceneFrame {
        camera: view,
        dt: 1.0 / 30.0,
        time: 40.0,
        ..Default::default()
    };
    for (name, list) in effects::sheets(stage) {
        shots.push((name.to_owned(), empty.clone()));
        cues.insert(name.to_owned(), list);
    }
    let mut frame = empty;
    effects::ribbons(&mut frame, stage);
    shots.push(("ribbons".to_owned(), frame));
    for (name, mut frame) in shots {
        if !options.shots.is_empty() && !options.shots.contains(&name) {
            continue;
        }
        let started = Instant::now();
        if options.level && matches!(name.as_str(), "floor" | "edge" | "wall" | "trim" | "ivy") {
            frame.time -= options.frames.saturating_sub(1) as f32 * frame.dt;
        }
        for i in 0..options.frames {
            let left = options.frames - i;
            let due = cues
                .get(&name)
                .into_iter()
                .flatten()
                .filter(|cue| cue.0 == left);
            frame.bursts = due.map(|cue| cue.1).collect();
            renderer.render(&frame, &mut |_| {})?;
            frame.time += frame.dt;
            frame.camera.position += frame.camera.rotation * Vec3::X * options.pan * frame.dt;
        }
        let image = renderer.capture()?;
        let file = options.out.join(format!("{name}.png"));
        image.save(&file)?;
        let stats = renderer.stats();
        println!(
            "{name:>16}: {} draws, {} triangles ({} shadows), {:.2} ms CPU, {:.0} ms per frame including the GPU",
            stats.draw_calls,
            stats.triangles,
            stats.shadow_triangles,
            stats.cpu_ms,
            started.elapsed().as_secs_f32() * 1000.0 / options.frames as f32,
        );
    }
    Ok(())
}
