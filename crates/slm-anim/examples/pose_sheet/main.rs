//! Contact sheets of character poses, drawn by a tiny software rasteriser.
//!
//! ```text
//! cargo run -p slm-anim --example pose_sheet -- --out DIR [--model MODEL.glb] [--clips CLIPS.glb]
//!     [--only NAME,NAME] [--columns N] [--rows N] [--size FACTOR] [--zoom FACTOR] [--raw] [--bones]
//!     [--views front,side,quarter,top,game] [--from SECONDS] [--to SECONDS]
//!     [--wide FACTOR] [--alone]
//! ```
//!
//! Every motion takes one row per view, and every column is one moment in time. A scene with two
//! bodies poses the held one first, as the game does. The
//! animator runs at 60 Hz in between, exactly as in the game. `--raw` plays library clips
//! untouched instead, `--bones` draws the simulated hair and cloth chains. `--size` enlarges the
//! cells, `--zoom` the characters inside them. Weapons come from `assets/models` when present.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use glam::{Mat4, Vec3};
use slm_anim::{AnimEnv, Animator, CharacterAsset, ClipLibrary, Sockets};
use slm_core::mesh::ModelData;
use slm_core::settings::PhysicsRate;
use slm_core::view::{ActorKind, ActorView, Motion};

mod raster;
mod scenes;
use raster::{Angle, Canvas, View};
use scenes::Scene;

struct Options {
    model: PathBuf,
    clips: Option<PathBuf>,
    out: PathBuf,
    only: Vec<String>,
    columns: usize,
    rows: usize,
    size: f32,
    zoom: f32,
    raw: bool,
    bones: bool,
    views: Vec<Angle>,
    from: f32,
    to: Option<f32>,
    /// Width of a cell; moves with two bodies need more.
    wide: f32,
    /// Leaves out the other body, who may hide her.
    alone: bool,
}

impl Options {
    fn parse() -> Result<Self> {
        let mut options = Self {
            model: slm_core::assets::path("models/silver.glb"),
            clips: None,
            out: PathBuf::from("."),
            only: Vec::new(),
            columns: 8,
            rows: 4,
            size: 1.0,
            zoom: 1.0,
            raw: false,
            bones: false,
            views: vec![Angle::Front, Angle::Side],
            from: 0.0,
            to: None,
            wide: 1.0,
            alone: false,
        };
        let mut args = std::env::args().skip(1);
        while let Some(flag) = args.next() {
            let mut value = || args.next().with_context(|| format!("{flag} needs a value"));
            match flag.as_str() {
                "--model" => options.model = value()?.into(),
                "--clips" => options.clips = Some(value()?.into()),
                "--out" => options.out = value()?.into(),
                "--only" => options.only = value()?.split(',').map(str::to_owned).collect(),
                "--columns" => options.columns = value()?.parse()?,
                "--rows" => options.rows = value()?.parse()?,
                "--size" => options.size = value()?.parse()?,
                "--zoom" => options.zoom = value()?.parse()?,
                "--raw" => options.raw = true,
                "--alone" => options.alone = true,
                "--wide" => options.wide = value()?.parse()?,
                "--from" => options.from = value()?.parse()?,
                "--to" => options.to = Some(value()?.parse()?),
                "--views" => {
                    options.views = value()?
                        .split(',')
                        .map(|name| Angle::parse(name).with_context(|| format!("no view {name}")))
                        .collect::<Result<_>>()?
                }
                "--bones" => options.bones = true,
                other => bail!("unknown option {other}"),
            }
        }
        Ok(options)
    }

    fn wants(&self, name: &str) -> bool {
        self.only.is_empty()
            || self
                .only
                .iter()
                .any(|o| name.to_lowercase().contains(&o.to_lowercase()))
    }
}

const CELL: (f32, f32) = (190.0, 230.0);
/// Pixels per metre for a character of human size.
const SCALE: f32 = 95.0;

/// Cell size and scale of the drawings.
struct Layout {
    cell: (usize, usize),
    scale: f32,
}

impl Layout {
    fn new(options: &Options, asset: &CharacterAsset) -> Self {
        let head = asset.skeleton.joints[asset.humanoid.head]
            .inverse_bind
            .inverse()
            .w_axis
            .y;
        let cell = (
            (CELL.0 * options.size * options.wide) as usize,
            (CELL.1 * options.size) as usize,
        );
        Self {
            cell,
            scale: SCALE * options.size * options.zoom * (1.6 / head).min(1.0),
        }
    }

    fn view(&self, column: usize, row: usize, center: Vec3, angle: Angle) -> View {
        View::new(
            (column * self.cell.0, row * self.cell.1),
            self.cell,
            center,
            angle,
            self.scale,
        )
    }
}

/// The real weapon models that exist.
struct Armoury(Vec<ModelData>);

impl Armoury {
    fn open() -> Self {
        let files = ["models/weapons.glb", "models/enemy_weapons.glb"];
        Self(
            files
                .into_iter()
                .filter_map(|file| slm_anim::load_rigid(file).ok())
                .flatten()
                .collect(),
        )
    }

    fn draw(&self, canvas: &mut Canvas, view: &View, name: &str, transform: Mat4) -> bool {
        let model = self.0.iter().find(|m| m.name == name);
        if let Some(model) = model {
            canvas.rigid(view, model, transform);
        }
        model.is_some()
    }
}

fn main() -> Result<()> {
    let options = Options::parse()?;
    std::fs::create_dir_all(&options.out)?;
    let asset = CharacterAsset::load_file(&options.model)?;
    let library = match &options.clips {
        Some(path) => ClipLibrary::from_glb(&std::fs::read(path)?)?,
        None => ClipLibrary::load()?,
    };
    if options.raw {
        raw_sheets(&options, &asset, &library)
    } else {
        motion_sheets(&options, &asset, &library)
    }
}

const STEP: f32 = 1.0 / 60.0;

/// One body of a scene.
struct Performer<'a> {
    asset: &'a CharacterAsset,
    animator: Animator,
}

impl Performer<'_> {
    fn step(
        &mut self,
        library: &ClipLibrary,
        actor: &ActorView,
        scene: &Scene,
        t: f32,
        partner: Option<&Performer>,
    ) {
        let find = |name: &str| {
            let other = partner?;
            other.animator.joint_transform(other.asset, name)
        };
        let env = AnimEnv {
            wind: Vec3::new(0.8, 0.0, 0.4),
            time: t + 10.0,
            underwater: actor.body.motion == Motion::Dive,
            physics: PhysicsRate::Full,
            ground: &|p| scene.ground(p),
            partner: Some(&find),
        };
        self.animator.update(self.asset, library, actor, &env, STEP);
    }
}

fn motion_sheets(options: &Options, asset: &CharacterAsset, library: &ClipLibrary) -> Result<()> {
    let (layout, armoury) = (Layout::new(options, asset), Armoury::open());
    let cell = layout.cell;
    let views = options.views.len();
    let scenes: Vec<Scene> = scenes::all()
        .into_iter()
        .filter(|s| options.wants(s.name))
        .collect();
    let soldier = if scenes.iter().any(|s| s.other.is_some()) {
        Some(CharacterAsset::load("models/trooper.glb")?)
    } else {
        None
    };
    for (page, scenes) in scenes.chunks(options.rows).enumerate() {
        let mut canvas = Canvas::new(cell.0 * options.columns, cell.1 * views * scenes.len());
        for (row, scene) in scenes.iter().enumerate() {
            let perform = |asset| Performer {
                asset,
                animator: Animator::new(asset, library),
            };
            let mut one = perform(asset);
            let mut other = soldier
                .as_ref()
                .filter(|_| scene.other.is_some())
                .map(perform);
            let mut t = -scene.lead;
            let until = options.to.unwrap_or(scene.seconds);
            let interval = (until - options.from) / (options.columns - 1).max(1) as f32;
            for column in 0..options.columns {
                let until = options.from + interval * column as f32;
                let (mut actor, mut second) = (scene.actor(t), scene.second(t));
                while t <= until + 1e-4 {
                    (actor, second) = (scene.actor(t), scene.second(t));
                    if let (Some(other), Some(actor)) = (&mut other, &second) {
                        other.step(library, actor, scene, t, None);
                    }
                    one.step(library, &actor, scene, t, other.as_ref());
                    t += STEP;
                }
                for (i, &angle) in options.views.iter().enumerate() {
                    let line = row * views + i;
                    let origin = (column * cell.0, line * cell.1);
                    let center = match angle {
                        Angle::Game | Angle::Top => scene.camera(t),
                        _ if scene.other.is_some() => scene.camera(t),
                        _ => actor
                            .position
                            .with_y((actor.position.y - 0.25).max(0.0) + actor.position.y.min(0.0)),
                    };
                    let view = layout.view(column, line, center, angle);
                    canvas.ground(&view);
                    for (center, half) in &scene.blocks {
                        canvas.block(&view, Mat4::IDENTITY, *center, *half, [0.16, 0.16, 0.2]);
                    }
                    canvas.flatten();
                    let one_id = actor.id;
                    let bodies = [
                        (Some(&one), Some(&actor)),
                        (other.as_ref(), second.as_ref()),
                    ];
                    for (who, actor) in bodies {
                        let (Some(who), Some(actor)) = (who, actor) else {
                            continue;
                        };
                        if options.alone && actor.id != one_id {
                            continue;
                        }
                        canvas.skinned(&view, &who.asset.model, who.animator.palette());
                        if options.bones {
                            draw_chains(&mut canvas, &view, who.asset, &who.animator);
                        }
                        draw_weapons(&mut canvas, &view, actor, who.animator.sockets(), &armoury);
                    }
                    if let Some(target) = actor.body.reach {
                        canvas.block(
                            &view,
                            Mat4::IDENTITY,
                            target,
                            Vec3::splat(0.02),
                            [0.1, 1.0, 1.0],
                        );
                    }
                    if i == 0 {
                        canvas.text(origin.0 + 4, origin.1 + cell.1 - 12, &format!("{until:.2}"));
                        if column == 0 {
                            canvas.text(origin.0 + 4, origin.1 + 4, scene.name);
                        }
                    }
                }
            }
        }
        save(&canvas, &options.out, &format!("sheet_{page:02}"))?;
    }
    Ok(())
}

fn draw_chains(canvas: &mut Canvas, view: &View, asset: &CharacterAsset, animator: &Animator) {
    for joint in &asset.skeleton.joints[asset.skeleton.body_len..] {
        if let Some(p) = animator.joint_position(asset, &joint.name) {
            canvas.block(view, Mat4::IDENTITY, p, Vec3::splat(0.012), [1.0, 0.3, 0.8]);
        }
    }
}

/// The weapon models, or simple stand-ins with the same axes.
fn draw_weapons(
    canvas: &mut Canvas,
    view: &View,
    actor: &ActorView,
    s: &Sockets,
    armoury: &Armoury,
) {
    const BLADE: [f32; 3] = [0.2, 0.8, 1.0];
    const GUN: [f32; 3] = [0.75, 0.75, 0.8];
    const GRIP: [f32; 3] = [0.9, 0.3, 0.1];
    let mut sword = |name: &str, m: Mat4, length: f32| {
        if armoury.draw(canvas, view, name, m) {
            return;
        }
        canvas.block(
            view,
            m,
            Vec3::new(0.0, 0.0, -0.12 - length * 0.5),
            Vec3::new(0.006, 0.022, length * 0.5),
            BLADE,
        );
        canvas.block(
            view,
            m,
            Vec3::new(0.0, 0.0, -0.11),
            Vec3::new(0.015, 0.09, 0.012),
            GRIP,
        );
        canvas.block(view, m, Vec3::ZERO, Vec3::new(0.012, 0.014, 0.11), GRIP);
    };
    let load = &actor.loadout;
    match actor.kind {
        ActorKind::Silver | ActorKind::Resident(_) | ActorKind::Passerby(_) | ActorKind::Echo => {
            let grip = |p| Sockets::transfer(actor, p).unwrap_or(p) > 0.5;
            if grip(load.sword_out) {
                sword("sword", s.hand_right, 1.0);
            } else if load.has_sword && actor.kind == ActorKind::Silver && actor.body.motion != Motion::TakeSword {
                sword("sword", s.sword_on_back(load.pistols_out), 1.0);
            }
            if load.has_pistols {
                let out = grip(load.pistols_out);
                let sockets = if out {
                    [s.hand_right, s.hand_left]
                } else {
                    [s.holster_right, s.holster_left]
                };
                for m in sockets {
                    if armoury.draw(canvas, view, "pistol", m) {
                        continue;
                    }
                    canvas.block(
                        view,
                        m,
                        Vec3::new(0.0, 0.045, -0.08),
                        Vec3::new(0.013, 0.02, 0.13),
                        GUN,
                    );
                    canvas.block(
                        view,
                        m,
                        Vec3::new(0.0, -0.01, 0.0),
                        Vec3::new(0.012, 0.05, 0.02),
                        GRIP,
                    );
                }
            }
        }
        ActorKind::Trooper if load.disarmed => {}
        ActorKind::Trooper => {
            let m = s.hand_right;
            if armoury.draw(canvas, view, "rifle", m) {
                return;
            }
            canvas.block(
                view,
                m,
                Vec3::new(0.0, 0.05, -0.28),
                Vec3::new(0.02, 0.035, 0.4),
                GUN,
            );
            canvas.block(
                view,
                m,
                Vec3::new(0.0, 0.02, 0.17),
                Vec3::new(0.018, 0.05, 0.1),
                GUN,
            );
            canvas.block(
                view,
                m,
                Vec3::new(0.0, -0.01, 0.0),
                Vec3::new(0.014, 0.05, 0.02),
                GRIP,
            );
        }
        ActorKind::Soren => sword("rifle_lance", s.hand_right, 0.9),
        ActorKind::Guardian => sword("guardian_blade", s.hand_right, 1.2),
        ActorKind::Warden => {
            sword("warden_mace", s.hand_right, 1.2);
            if load.shield && !armoury.draw(canvas, view, "warden_shield", s.forearm_left) {
                canvas.block(
                    view,
                    s.forearm_left,
                    Vec3::new(0.0, 0.0, -0.16),
                    Vec3::new(0.40, 0.85, 0.03),
                    [0.6, 0.55, 0.4],
                );
            }
        }
        ActorKind::Drone => {}
    }
}

fn raw_sheets(options: &Options, asset: &CharacterAsset, library: &ClipLibrary) -> Result<()> {
    let layout = Layout::new(options, asset);
    let cell = layout.cell;
    let clips: Vec<_> = library
        .clips()
        .iter()
        .filter(|c| options.wants(&c.name))
        .collect();
    for (page, clips) in clips.chunks(options.rows).enumerate() {
        let mut canvas = Canvas::new(cell.0 * options.columns, cell.1 * 2 * clips.len());
        for (row, clip) in clips.iter().enumerate() {
            for column in 0..options.columns {
                let time = clip.duration * column as f32 / (options.columns - 1).max(1) as f32;
                let palette = asset.clip_palette(library, clip, time);
                for (i, angle) in [Angle::Front, Angle::Side].into_iter().enumerate() {
                    let origin = (column * cell.0, (row * 2 + i) * cell.1);
                    let view = layout.view(column, row * 2 + i, Vec3::ZERO, angle);
                    canvas.ground(&view);
                    canvas.skinned(&view, &asset.model, &palette);
                    let hand = asset.humanoid.hand[1];
                    let hand = palette[hand] * asset.skeleton.joints[hand].inverse_bind.inverse();
                    canvas.block(
                        &view,
                        hand,
                        Vec3::new(-0.03, 0.09, 0.5),
                        Vec3::new(0.006, 0.025, 0.45),
                        [0.2, 0.8, 1.0],
                    );
                    canvas.block(
                        &view,
                        hand,
                        Vec3::new(-0.03, 0.09, 0.0),
                        Vec3::new(0.012, 0.012, 0.1),
                        [0.9, 0.2, 0.1],
                    );
                    if column == 0 && i == 0 {
                        canvas.text(origin.0 + 4, origin.1 + 4, &clip.name);
                    }
                    if i == 0 {
                        canvas.text(origin.0 + 4, origin.1 + cell.1 - 12, &format!("{time:.2}"));
                    }
                }
            }
        }
        save(&canvas, &options.out, &format!("raw_{page:02}"))?;
    }
    Ok(())
}

fn save(canvas: &Canvas, dir: &Path, name: &str) -> Result<()> {
    let path = dir.join(format!("{name}.png"));
    canvas.save(&path)?;
    println!("{}", path.display());
    Ok(())
}
