//! Films a drill of the arena with the software rasteriser of `pose_sheet`: seconds instead of the
//! minutes that a real picture takes without a graphics card, so that motion can be judged as motion.
//!
//! ```text
//! cargo run --release -p silver --example reel -- [leap|counter|throw|waves] [--seed N] [--from S] [--to S]
//!     [--view game|side|front|top] [--slow FACTOR] [--size WxH] [--video FILE.mp4] [--check] [--trace]
//! ```
//!
//! Every colour is one body. `--check` also lists what the eye would catch: limbs that jump, soles that
//! slide and bodies inside each other;
//! `--trace` says who begins what. Needs ffmpeg for the video.

#[path = "../../slm-anim/examples/pose_sheet/raster.rs"]
#[allow(dead_code)]
mod raster;

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};
use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use glam::{Mat4, Quat, Vec3};
use raster::{Canvas, View};
use rayon::prelude::*;
use slm_anim::{AnimEnv, Animator, CharacterAsset, ClipLibrary};
use slm_core::duet::DuetRole;
use slm_core::events::GameEvent;
use slm_core::mesh::ModelData;
use slm_core::settings::{ControlSettings, GameplaySettings, PhysicsRate};
use slm_core::view::{ActorId, ActorKind, ActorView, Motion, PropKind};
use slm_game::Game;
use slm_game::bot::Showcase;
use slm_game::scenario::{Drill, Scenario};

struct Options {
    drill: Drill,
    seed: u64,
    from: f32,
    to: f32,
    view: String,
    slow: f32,
    size: (usize, usize),
    video: Option<String>,
    check: bool,
    trace: bool,
}

/// Pictures a second, before slowing down.
const FPS: f32 = 60.0;

fn options() -> Result<Options> {
    let mut o = Options {
        drill: Drill::default(),
        seed: 1,
        from: 0.0,
        to: 12.0,
        view: "game".into(),
        slow: 1.0,
        size: (640, 360),
        video: None,
        check: false,
        trace: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--seed" => o.seed = value()?.parse()?,
            "--from" => o.from = value()?.parse()?,
            "--to" => o.to = value()?.parse()?,
            "--view" => o.view = value()?,
            "--slow" => o.slow = value()?.parse()?,
            "--size" => {
                let text = value()?;
                let (w, h) = text.split_once('x').context("--size expects WxH")?;
                o.size = (w.parse()?, h.parse()?);
            }
            "--video" => o.video = Some(value()?),
            "--check" => o.check = true,
            "--trace" => o.trace = true,
            name => o.drill = Drill::named(name).with_context(|| format!("unknown option {name}"))?,
        }
    }
    Ok(o)
}

/// Kind, palette, the weapon and where it is.
type Posed = (ActorKind, Vec<Mat4>, Option<(&'static str, Mat4)>);

/// Everything one picture needs, so that pictures can be drawn side by side.
struct Shot {
    time: f32,
    eye: Vec3,
    rotation: Quat,
    fov: f32,
    note: String,
    bodies: Vec<Posed>,
    boxes: Vec<(Mat4, Vec3, Vec3, [f32; 3])>,
}

struct Puppet {
    animator: Animator,
    seen: u32,
    /// Joints of the last two pictures, and the motion then.
    past: Option<(Vec<Vec3>, Vec<Vec3>, Motion)>,
}

/// What the eye would catch: joints whose speed changes at once, soles that slide.
#[derive(Default)]
struct Report {
    /// By body, joint and motions: the worst, when, and how often.
    pops: HashMap<String, (f32, f32, u32)>,
    slides: Vec<(f32, String)>,
    inside: HashMap<(ActorId, ActorId, String), (f32, f32, u32)>,
}

const JOINTS: [&str; 10] = [
    "pelvis", "spine_03", "Head", "hand_l", "hand_r", "foot_l", "foot_r", "lowerarm_l", "calf_l", "calf_r",
];

fn main() -> Result<()> {
    let o = options()?;
    let mut game =
        Game::with_scenario(GameplaySettings::default(), ControlSettings::default(), Scenario::Arena(o.drill));
    let mut bot = Showcase::new(o.drill, o.seed);
    game.begin();
    let clips = ClipLibrary::load()?;
    let models: HashMap<ActorKind, CharacterAsset> =
        [(ActorKind::Silver, "models/silver.glb"), (ActorKind::Trooper, "models/trooper.glb")]
            .into_iter()
            .map(|(kind, file)| Ok((kind, CharacterAsset::load(file)?)))
            .collect::<Result<_>>()?;
    let weapons: Vec<ModelData> = ["models/weapons.glb", "models/enemy_weapons.glb"]
        .into_iter()
        .filter_map(|file| slm_anim::load_rigid(file).ok())
        .flatten()
        .collect();
    let mut film = o
        .video
        .as_ref()
        .map(|path| {
            Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24"])
                .args(["-s", &format!("{}x{}", o.size.0, o.size.1)])
                .args(["-r", &(FPS / o.slow).to_string(), "-i", "-"])
                .args(["-r", "60", "-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", path])
                .stdin(Stdio::piped())
                .spawn()
                .context("starting ffmpeg")
        })
        .transpose()?;

    let dt = 1.0 / FPS;
    let mut puppets: HashMap<ActorId, Puppet> = HashMap::new();
    let mut shots = Vec::new();
    let mut report = Report::default();
    let mut orbit = Vec3::ZERO;
    let mut doing: HashMap<ActorId, Motion> = HashMap::new();
    let mut notes: Vec<(f32, String)> = Vec::new();
    for frame in 0..(o.to * FPS) as u32 {
        let time = frame as f32 * dt;
        let input = bot.input(&game, dt);
        game.update(&input, dt);
        let view = game.view();
        let sim_dt = dt * view.atmosphere.time_scale;
        for event in &view.events {
            let note = match event {
                GameEvent::Leap { .. } => "LEAP",
                GameEvent::Parry { perfect: true, .. } => "PARRY",
                GameEvent::Seize { .. } => "GRIP",
                GameEvent::Throw { .. } => "THROW",
                GameEvent::PlayerHurt { .. } => "HURT",
                GameEvent::BlowComing { .. } => "BEHIND",
                GameEvent::EnemyTelegraph { .. } => "GLINT",
                _ => continue,
            };
            notes.push((time, note.into()));
            if o.trace && time >= o.from {
                println!("{time:6.2}      {note}");
            }
        }
        notes.retain(|(at, _)| time - at < 0.5);

        let held = |a: &&ActorView| a.body.duet.is_some_and(|d| d.role == DuetRole::Partner);
        if o.trace && time >= o.from {
            for actor in &view.actors {
                let motion = actor.body.motion;
                if doing.insert(actor.id, motion) != Some(motion) {
                    let gap = actor.position.with_y(0.0).distance(view.actors[0].position.with_y(0.0));
                    println!("{time:6.2} #{:<3} {} ({gap:.2} m)", actor.id, name_of(&motion));
                }
            }
        }
        let mut bodies = Vec::new();
        let others = view.actors.iter().filter(|a| !held(a));
        for actor in view.actors.iter().filter(held).chain(others) {
            let Some(asset) = models.get(&actor.kind) else { continue };
            let partner = actor.body.duet.and_then(|d| {
                let other = view.actors.iter().find(|a| a.id == d.partner)?;
                let puppet = puppets.get(&other.id)?;
                let asset = &models[&other.kind];
                Some(
                    asset
                        .skeleton
                        .joints
                        .iter()
                        .filter_map(|j| Some((j.name.clone(), puppet.animator.joint_transform(asset, &j.name)?)))
                        .collect::<HashMap<_, _>>(),
                )
            });
            let find = |name: &str| partner.as_ref()?.get(name).copied();
            let env = AnimEnv {
                wind: view.atmosphere.wind,
                time,
                underwater: false,
                physics: PhysicsRate::Full,
                ground: &|p| game.ground_probe(p),
                partner: partner.is_some().then_some(&find),
            };
            let puppet = puppets.entry(actor.id).or_insert_with(|| Puppet {
                animator: Animator::new(asset, &clips),
                seen: 0,
                past: None,
            });
            if puppet.seen + 1 < frame {
                puppet.past = None;
            }
            puppet.seen = frame;
            puppet.animator.update(asset, &clips, actor, &env, sim_dt);
            if o.check && time >= o.from {
                watch(puppet, asset, actor, time, sim_dt, &mut report);
            }
            let sockets = puppet.animator.sockets();
            let load = &actor.loadout;
            let weapon = match actor.kind {
                ActorKind::Silver if load.sword_out > 0.5 => Some(("sword", sockets.hand_right)),
                ActorKind::Trooper if !load.disarmed => Some(("rifle", sockets.hand_right)),
                _ => None,
            };
            if actor.fx.dissolve < 0.6 {
                bodies.push((actor.kind, puppet.animator.palette().to_vec(), weapon));
            }
        }
        if o.check && time >= o.from {
            overlaps(&game, &puppets, &models, time, &mut report);
        }
        let silver = &view.actors[0];
        if frame == 0 {
            orbit = silver.position;
        }
        orbit = orbit.lerp(silver.position, 0.12);
        if time < o.from || film.is_none() {
            continue;
        }
        let (eye, rotation, fov) = match o.view.as_str() {
            "game" => (view.camera.position, view.camera.rotation, view.camera.fov_y),
            name => {
                let yaw = match name {
                    "front" => PI,
                    "side" => FRAC_PI_2,
                    "top" => 0.0,
                    other => bail!("no view {other}"),
                };
                let pitch = if name == "top" { -1.35 } else { -0.18 };
                let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
                (orbit + Vec3::Y * 1.0 + turn * Vec3::Z * 5.0, turn, 0.8)
            }
        };
        let boxes = view
            .props
            .iter()
            .filter(|p| p.kind == PropKind::Crate)
            .map(|p| (p.transform, Vec3::Y * 0.5, Vec3::splat(0.5), [0.25, 0.2, 0.12]))
            .collect();
        let words: Vec<_> = notes.iter().map(|n| n.1.as_str()).collect();
        shots.push(Shot {
            time,
            eye,
            rotation,
            fov,
            note: format!("{time:.2} {} {}", name_of(&silver.body.motion), words.join(" ")),
            bodies,
            boxes,
        });
        if shots.len() >= 24 {
            develop(&mut shots, &mut film, o.size, &models, &weapons)?;
        }
        if bot.done() {
            break;
        }
    }
    develop(&mut shots, &mut film, o.size, &models, &weapons)?;
    if let Some(mut film) = film {
        drop(film.stdin.take());
        film.wait()?;
    }
    if o.check {
        report.print();
    }
    Ok(())
}

fn name_of(motion: &Motion) -> String {
    format!("{motion:?}").replace(['{', '}', ','], " ").split_whitespace().take(4).collect::<Vec<_>>().join(" ")
}

fn develop(
    shots: &mut Vec<Shot>,
    film: &mut Option<std::process::Child>,
    size: (usize, usize),
    models: &HashMap<ActorKind, CharacterAsset>,
    weapons: &[ModelData],
) -> Result<()> {
    let pictures: Vec<Vec<u8>> = shots.par_iter().map(|shot| draw(shot, size, models, weapons)).collect();
    shots.clear();
    if let Some(input) = film.as_mut().and_then(|f| f.stdin.as_mut()) {
        for picture in pictures {
            input.write_all(&picture)?;
        }
    }
    Ok(())
}

fn draw(
    shot: &Shot,
    size: (usize, usize),
    models: &HashMap<ActorKind, CharacterAsset>,
    weapons: &[ModelData],
) -> Vec<u8> {
    let mut canvas = Canvas::new(size.0, size.1);
    let view = View::camera(size, shot.eye, shot.rotation, shot.fov);
    let hall = slm_level::layout().arena_center;
    // A chequered floor tells sliding soles from planted ones.
    for i in -15..15 {
        for k in -15..15 {
            let shade = if (i + k) % 2 == 0 { 0.030 } else { 0.022 };
            let at = hall.with_y(hall.y - 0.02) + Vec3::new(i as f32 + 0.5, 0.0, k as f32 + 0.5);
            canvas.block(&view, Mat4::IDENTITY, at, Vec3::new(0.5, 0.005, 0.5), [shade, shade, shade * 1.3]);
        }
    }
    for (transform, center, half, color) in &shot.boxes {
        canvas.block(&view, *transform, *center, *half, *color);
    }
    for (kind, palette, weapon) in &shot.bodies {
        canvas.skinned(&view, &models[kind].model, palette);
        if let Some((name, at)) = weapon
            && let Some(model) = weapons.iter().find(|m| m.name == *name)
        {
            canvas.rigid(&view, model, *at);
        }
    }
    canvas.text(6, 6, &shot.note);
    let _ = shot.time;
    canvas.bytes()
}

fn watch(puppet: &mut Puppet, asset: &CharacterAsset, actor: &ActorView, time: f32, dt: f32, out: &mut Report) {
    let joints: Vec<Vec3> =
        JOINTS.iter().map(|j| puppet.animator.joint_position(asset, j).unwrap_or(actor.position)).collect();
    let motion = actor.body.motion;
    if dt < 0.4 / FPS {
        // The world almost stands still: speeds mean nothing.
        puppet.past = None;
        return;
    }
    let who = |joint: &str, before: &Motion| {
        format!("{time:6.2} #{} {joint:10} {} -> {}", actor.id, name_of(before), name_of(&motion))
    };
    let mut speeds = vec![Vec3::ZERO; joints.len()];
    if let Some((before, old, was)) = &puppet.past {
        for (i, joint) in joints.iter().enumerate() {
            speeds[i] = (*joint - before[i]) / dt;
            let jump = (speeds[i] - old[i]).length();
            if old[i] != Vec3::ZERO && jump > 6.0 {
                let kind = if actor.id == 0 { "she" } else { "he" };
                let what = format!("{kind} {:10} {} -> {}", JOINTS[i], name_of(was), name_of(&motion));
                let entry = out.pops.entry(what).or_insert((jump, time, 0));
                if jump > entry.0 {
                    (entry.0, entry.1) = (jump, time);
                }
                entry.2 += 1;
            }
        }
        for i in [5, 6] {
            let low = joints[i].y - actor.position.y;
            let level = speeds[i].with_y(0.0).length();
            if actor.body.grounded && low < 0.10 && speeds[i].y.abs() < 0.4 && level > 1.0 {
                out.slides.push((level, who(JOINTS[i], was)));
            }
        }
    }
    puppet.past = Some((joints, speeds, motion));
}

/// Trunks closer together than two people can be.
fn overlaps(
    game: &Game,
    puppets: &HashMap<ActorId, Puppet>,
    models: &HashMap<ActorKind, CharacterAsset>,
    time: f32,
    out: &mut Report,
) {
    let trunk = |a: &ActorView| {
        let puppet = puppets.get(&a.id)?;
        let asset = models.get(&a.kind)?;
        let at = |j| puppet.animator.joint_position(asset, j);
        Some((at("pelvis")?, at("spine_03")?))
    };
    let actors: Vec<_> = game.view().actors.iter().filter(|a| a.fx.dissolve < 0.5).collect();
    for (i, a) in actors.iter().enumerate() {
        for b in &actors[i + 1..] {
            let (Some(p), Some(q)) = (trunk(a), trunk(b)) else { continue };
            let gap = [(p.0, q.0), (p.0, q.1), (p.1, q.0), (p.1, q.1)]
                .into_iter()
                .map(|(x, y)| x.distance(y))
                .fold(f32::MAX, f32::min);
            if gap < 0.30 {
                let key = (a.id, b.id, format!("{} / {}", name_of(&a.body.motion), name_of(&b.body.motion)));
                let entry = out.inside.entry(key).or_insert((time, gap, 0));
                entry.1 = entry.1.min(gap);
                entry.2 += 1;
            }
        }
    }
}

impl Report {
    fn print(mut self) {
        let mut pops: Vec<_> = self.pops.into_iter().collect();
        pops.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        println!("--- jumps of a joint, m/s in one picture: {}", pops.len());
        for (what, (jump, time, times)) in pops.iter().take(60) {
            println!("{jump:6.1} {time:6.2} x{times:<3} {what}");
        }
        self.slides.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("--- sliding soles, m/s: {}", self.slides.len());
        for (speed, what) in self.slides.iter().take(20) {
            println!("{speed:6.1} {what}");
        }
        let mut inside: Vec<_> = self.inside.into_iter().collect();
        inside.sort_by_key(|(_, (_, _, frames))| std::cmp::Reverse(*frames));
        println!("--- trunks inside each other: {}", inside.len());
        for ((a, b, what), (time, gap, frames)) in inside.iter().take(30) {
            println!("{time:6.2} #{a} #{b} {gap:.2} m, {frames} pictures: {what}");
        }
    }
}
