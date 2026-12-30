//! Contact sheets of townspeople, dressed from the kit and drawn by the real renderer.
//!
//! ```text
//! cargo run -p slm-render --example lineup -- OUT_DIR [--kit FILE.glb] [--folk NAME|FILE.ron]
//!     [--seed 0] [--count 12] [--looks FILE.ron] [--row 6] [--clip NAME [--clip-time SECONDS]]
//!     [--clips FILE.glb] [--back] [--motion [--front] | --talk] [--level] [--silver] [--cell 300] [--frames 8]
//!     [--face BLINK,SMILE,...] [--turn DEGREES] [--faces]
//!     [--portrait FILE.glb ...] [--views YAW:ELEVATION[:BLINK],...] [--full]
//! ```
//!
//! Residents grow from consecutive seeds, or come from a list of looks. Every sheet shows a row of
//! them full length, from behind with `--back`, and their faces. They stand as in the game, with
//! simulated hair and cloth; `--clip` holds a library clip instead, once these came to rest. `--motion`
//! gives every resident a strip of moments seen from behind (or from the front): standing, walking,
//! stopping, turning round, running. `--silver` puts Silver at the head of each row, `--level` stands
//! them in the first level instead of the test scene. `--clips` reads another motion library, for clips
//! the game does not ship yet, such as sitting. `--turn` says how far everybody is turned away from the
//! camera (13 degrees without it), `--faces` leaves the full length out. The recipes are written to
//! `looks.ron`, ready to be edited and shown again with `--looks`.
//!
//! For character reviews, each `--portrait` adds one row to portraits.png instead of dressing
//! the crowd. Angles are in degrees, with negative elevation looking up from below the face.
//! For example, `--portrait assets/models/silver.glb --views 55:-12,65:-6:0.55,90:0 --level`.
//! `--full` shows them full length: with eight views it is the turnaround of the concept sheet.

#[allow(dead_code)]
#[path = "gallery/shapes.rs"]
mod shapes;

use std::f32::consts::PI;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use image::{Rgba, RgbaImage, imageops};
use slm_anim::people::{Wardrobe, settled_palette};
use slm_anim::{AnimEnv, Animator, CharacterAsset, ClipLibrary};
use slm_core::glam::{EulerRot, Mat4, Quat, Vec3};
use slm_core::people::{self, Folk, Look};
use slm_core::scene::{ModelId, SceneFrame, SkinnedInstance};
use slm_core::settings::{GraphicsSettings, PhysicsRate, Preset};
use slm_core::view::{ActorKind, ActorView, BodyState, CameraView, Expression, Fx, Loadout, Motion, Passerby, Resident};
use slm_render::Renderer;

struct Options {
    out: PathBuf,
    kit: Option<PathBuf>,
    folk: Folk,
    seed: u64,
    count: u64,
    looks: Option<PathBuf>,
    row: usize,
    clip: Option<String>,
    clip_time: f32,
    clips: Option<PathBuf>,
    back: bool,
    motion: bool,
    talk: bool,
    front: bool,
    level: bool,
    silver: bool,
    cell: u32,
    frames: u32,
    face: Expression,
    turn: f32,
    faces: bool,
    portraits: Vec<PathBuf>,
    views: Vec<(f32, f32, Option<f32>)>,
    full: bool,
}

impl Options {
    fn parse() -> Result<Self> {
        let mut args = std::env::args().skip(1);
        let out = args.next().context("usage: lineup OUT_DIR [options]")?;
        let mut o = Self {
            out: out.into(),
            kit: None,
            folk: Folk::default(),
            seed: 0,
            count: 12,
            looks: None,
            row: 6,
            clip: None,
            clip_time: 0.5,
            clips: None,
            back: false,
            motion: false,
            talk: false,
            front: false,
            level: false,
            silver: false,
            cell: 300,
            frames: 8,
            face: Expression::default(),
            turn: 12.6,
            faces: false,
            portraits: Vec::new(),
            views: Vec::new(),
            full: false,
        };
        while let Some(flag) = args.next() {
            let mut value = || args.next().with_context(|| format!("{flag} needs a value"));
            match flag.as_str() {
                "--kit" => o.kit = Some(value()?.into()),
                "--folk" => {
                    let name = value()?;
                    o.folk = match Folk::named(&name) {
                        Some(folk) => folk,
                        None => {
                            let text = std::fs::read_to_string(&name).with_context(|| {
                                format!("no folk or file {name:?}; there are {:?}", Folk::NAMES)
                            })?;
                            people::read_folk(&text)?
                        }
                    };
                }
                "--seed" => o.seed = value()?.parse()?,
                "--count" => o.count = value()?.parse()?,
                "--looks" => o.looks = Some(value()?.into()),
                "--row" => o.row = value()?.parse::<usize>()?.max(1),
                "--clip" => o.clip = Some(value()?),
                "--clip-time" => o.clip_time = value()?.parse()?,
                "--clips" => o.clips = Some(value()?.into()),
                "--back" => o.back = true,
                "--motion" => o.motion = true,
                "--talk" => o.talk = true,
                "--front" => o.front = true,
                "--level" => o.level = true,
                "--silver" => o.silver = true,
                "--turn" => o.turn = value()?.parse()?,
                "--faces" => o.faces = true,
                "--portrait" => o.portraits.push(value()?.into()),
                "--views" => {
                    for view in value()?.split(',') {
                        let mut fields = view.split(':');
                        let yaw = fields.next().context("missing yaw")?.parse()?;
                        let elevation = fields.next().context("missing elevation")?.parse()?;
                        let blink = fields.next().map(str::parse).transpose()?;
                        if fields.next().is_some() {
                            bail!("expected yaw:elevation[:blink], got {view}");
                        }
                        o.views.push((yaw, elevation, blink));
                    }
                }
                "--full" => o.full = true,
                "--cell" => o.cell = value()?.parse()?,
                "--frames" => o.frames = value()?.parse::<u32>()?.max(1),
                "--face" => {
                    let amounts = value()?;
                    let mut amounts = amounts.split(',').map(|v| v.parse().unwrap_or(0.0));
                    let mut next = || amounts.next().unwrap_or(0.0);
                    o.face = Expression {
                        blink: next(),
                        smile: next(),
                        focus: next(),
                        pain: next(),
                        mouth_open: next(),
                    };
                }
                other => bail!("unknown option {other}"),
            }
        }
        Ok(o)
    }
}

struct Person {
    kind: ActorKind,
    asset: CharacterAsset,
    model: ModelId,
    head: usize,
}

impl Person {
    fn new(asset: CharacterAsset, renderer: &mut Renderer) -> Result<Self> {
        Ok(Self {
            kind: ActorKind::Silver,
            model: renderer.add_skinned_model(&asset.model),
            head: asset.skeleton.find("Head").context("no head bone")?,
            asset,
        })
    }

    /// Where a palette puts the middle of the face.
    fn face(&self, palette: &[Mat4]) -> Vec3 {
        let bind = self.asset.skeleton.joints[self.head].inverse_bind.inverse();
        let (head, neck) = (palette[self.head] * bind, bind.w_axis.y);
        head.w_axis.truncate() + Vec3::Y * neck * 0.055
    }
}

/// What somebody does before a picture is taken: how fast, and which way, for how long.
type Leg = (f32, f32, f32);

const MOMENTS: [(&str, Leg); 10] = [
    ("standing", (0.0, 0.0, 1.0)),
    ("walk", (1.35, 0.0, 1.10)),
    ("walk", (1.35, 0.0, 0.25)),
    ("stop", (0.0, 0.0, 0.12)),
    ("stopped", (0.0, 0.0, 0.35)),
    ("turning", (0.0, 1.0, 0.25)),
    ("turned", (0.0, 0.0, 0.25)),
    ("run", (4.2, 0.0, 0.80)),
    ("run", (4.2, 0.0, 0.17)),
    ("halt", (0.0, 0.0, 0.20)),
];

struct Walker<'a> {
    person: &'a Person,
    clips: &'a ClipLibrary,
    animator: Animator,
    view: ActorView,
    yaw: f32,
    time: f32,
}

impl<'a> Walker<'a> {
    fn new(
        person: &'a Person,
        clips: &'a ClipLibrary,
        id: u64,
        yaw: f32,
        face: Expression,
    ) -> Self {
        let body = BodyState {
            face,
            ..Default::default()
        };
        Self {
            person,
            clips,
            animator: Animator::new(&person.asset, clips),
            view: ActorView {
                id: id as _,
                kind: person.kind,
                position: Vec3::ZERO,
                rotation: Quat::from_rotation_y(yaw),
                body,
                loadout: Loadout::default(),
                fx: Fx::default(),
            },
            yaw,
            time: id as f32 * 0.37,
        }
    }

    /// Half a turn takes a quarter of a second at a turn rate of one.
    fn live(&mut self, (speed, turn, seconds): Leg) {
        const STEP: f32 = 1.0 / 60.0;
        for _ in 0..(seconds / STEP).round() as u32 {
            let rate = turn * PI / 0.25;
            self.yaw += rate * STEP;
            self.view.rotation = Quat::from_rotation_y(self.yaw);
            let wanted = self.view.rotation * Vec3::NEG_Z * speed;
            let body = &mut self.view.body;
            body.velocity = body.velocity.move_towards(wanted, 14.0 * STEP);
            body.turn_rate = rate;
            self.view.position += body.velocity * STEP;
            self.time += STEP;
            body.time += STEP;
            let env = AnimEnv {
                wind: Vec3::new(0.9, 0.0, 0.5) * (1.0 + (self.time * 1.7).sin() * 0.5),
                time: self.time,
                underwater: false,
                physics: PhysicsRate::Full,
                ground: &|_| Some((0.0, Vec3::Y)),
                partner: None,
            };
            let asset = &self.person.asset;
            self.animator
                .update(asset, self.clips, &self.view, &env, STEP);
        }
    }

    /// The pose as if the actor stood on the origin.
    fn palette(&self) -> Vec<Mat4> {
        let back = Mat4::from_translation(-self.view.position);
        self.animator.palette().iter().map(|m| back * *m).collect()
    }
}

fn camera(from: Vec3, to: Vec3, fov_degrees: f32) -> CameraView {
    let d = (to - from).normalize();
    CameraView {
        position: from,
        rotation: Quat::from_euler(EulerRot::YXZ, (-d.x).atan2(-d.z), d.y.asin(), 0.0),
        fov_y: fov_degrees.to_radians(),
        focus: None,
    }
}

/// Somebody, their palette around the origin, where they stand and which way they face.
type Standing<'a> = (&'a Person, Vec<Mat4>, Vec3, f32);

struct Studio {
    renderer: Renderer,
    frames: u32,
    clock: f32,
    key: u64,
}

impl Studio {
    fn shoot(
        &mut self,
        size: (u32, u32),
        camera: CameraView,
        cast: &[Standing<'_>],
    ) -> Result<RgbaImage> {
        self.renderer.resize(size);
        let mut frame = SceneFrame {
            camera,
            dt: 1.0 / 30.0,
            time: self.clock,
            ..Default::default()
        };
        for (person, palette, place, yaw) in cast {
            self.key += 1;
            let to = Mat4::from_translation(*place);
            frame.skinned.push(SkinnedInstance {
                model: person.model,
                // A new key every time: no motion vectors from the previous picture.
                key: self.key,
                palette: palette.iter().map(|m| to * *m).collect(),
                center: *place + Vec3::Y * 0.9,
                radius: 1.4,
                face_forward: Quat::from_rotation_y(*yaw) * Vec3::NEG_Z,
                fx: Fx::default(),
            });
        }
        for _ in 0..self.frames {
            self.renderer.render(&frame, &mut |_| {})?;
            frame.time += frame.dt;
        }
        self.clock += 1.0;
        self.renderer.capture()
    }
}

fn stack(rows: Vec<RgbaImage>) -> RgbaImage {
    let width = rows.iter().map(|r| r.width()).max().unwrap_or(1);
    let height = rows.iter().map(|r| r.height()).sum::<u32>().max(1);
    let mut sheet = RgbaImage::from_pixel(width, height, Rgba([24, 26, 32, 255]));
    let mut y = 0;
    for row in &rows {
        imageops::replace(&mut sheet, row, 0, y as i64);
        y += row.height();
    }
    sheet
}

fn beside(cells: &[RgbaImage]) -> RgbaImage {
    let width = cells.iter().map(|c| c.width()).sum::<u32>().max(1);
    let height = cells.iter().map(|c| c.height()).max().unwrap_or(1);
    let mut row = RgbaImage::new(width, height);
    let mut x = 0;
    for cell in cells {
        imageops::replace(&mut row, cell, x as i64, 0);
        x += cell.width();
    }
    row
}

/// Distance between neighbours of a row.
const SPACING: f32 = 0.95;

fn portraits(o: &Options, studio: &mut Studio, clips: &ClipLibrary, spot: Vec3) -> Result<()> {
    let defaults = [
        (0., 0., None),
        (52., -12., None),
        (65., -6., Some(0.55)),
        (90., 0., None),
    ];
    let views = if o.views.is_empty() {
        &defaults[..]
    } else {
        &o.views
    };
    let mut rows = Vec::new();
    for file in &o.portraits {
        let person = Person::new(CharacterAsset::load_file(file)?, &mut studio.renderer)?;
        let mut cells = Vec::new();
        for &(yaw, elevation, blink) in views {
            let expression = Expression {
                blink: blink.unwrap_or(o.face.blink),
                ..o.face
            };
            let mut walker = Walker::new(&person, clips, 0, 0., expression);
            walker.live((0., 0., 1.2));
            let palette = walker.palette();
            let center = person.face(&palette) + spot;
            let orbit = Quat::from_rotation_y(-yaw.to_radians())
                * Quat::from_rotation_x(elevation.to_radians());
            let (size, view) = if o.full {
                let middle = spot + Vec3::Y * 0.93;
                let from = middle + orbit * Vec3::NEG_Z * 6.0;
                ((o.cell, o.cell * 8 / 5), camera(from, middle, 19.0))
            } else {
                let from = center + orbit * Vec3::NEG_Z * 3.4;
                ((o.cell, o.cell), camera(from, center, 6.6))
            };
            cells.push(studio.shoot(size, view, &[(&person, palette, spot, 0.)])?);
        }
        rows.push(beside(&cells));
    }
    stack(rows).save(o.out.join("portraits.png"))?;
    Ok(())
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let o = Options::parse()?;
    // Turned a little, so that the volume of a face shows.
    let turn = o.turn.to_radians();
    std::fs::create_dir_all(&o.out)?;

    let clips = match &o.clips {
        Some(file) => ClipLibrary::from_glb(&std::fs::read(file)?)?,
        None => ClipLibrary::load()?,
    };
    let settings = GraphicsSettings::preset(Preset::High);
    let mut renderer = Renderer::headless((o.cell, o.cell), &settings)?;
    let (scene, spot) = if o.level {
        let spot = slm_level::layout().checkpoints[1].spawn;
        (slm_world::build_static(), spot)
    } else {
        (shapes::scene(), Vec3::new(3.2, 0.0, -2.6))
    };
    renderer.load_static(&scene)?;

    if !o.portraits.is_empty() {
        let mut studio = Studio {
            renderer,
            frames: o.frames,
            clock: 40.0,
            key: 0,
        };
        return portraits(&o, &mut studio, &clips, spot);
    }
    let started = Instant::now();
    let wardrobe = match &o.kit {
        Some(file) => Wardrobe::load_file(file)?,
        None => Wardrobe::load()?,
    };
    let catalogue = wardrobe.catalogue();
    println!(
        "{} pieces read in {:.1} s",
        catalogue.pieces.len(),
        started.elapsed().as_secs_f32()
    );
    let looks = match &o.looks {
        Some(file) => people::read_looks(&std::fs::read_to_string(file)?)?,
        None => (o.seed..o.seed + o.count)
            .map(|seed| Look::grow(seed, &o.folk, catalogue))
            .collect(),
    };
    std::fs::write(o.out.join("looks.ron"), people::write_looks(&looks)?)?;
    let mut crowd = Vec::new();
    for (i, look) in looks.iter().enumerate() {
        for problem in catalogue.problems(look) {
            println!("look {i}: {problem}");
        }
        let started = Instant::now();
        let asset = wardrobe.dress(look).with_context(|| format!("look {i}"))?;
        let took = started.elapsed().as_secs_f32() * 1000.0;
        let triangles: usize = asset.model.parts.iter().map(|p| p.indices.len() / 3).sum();
        let chains = asset.skeleton.joint_count() - asset.skeleton.body_len;
        println!(
            "{:>4}: {} draws, {triangles} triangles, {chains} spring bones, {took:.1} ms, {}",
            o.seed + i as u64,
            asset.model.parts.len(),
            look.pieces().join(" ")
        );
        let mut person = Person::new(asset, &mut renderer)?;
        // Named looks carry tools. Exercise their real holds in the review sheets.
        person.kind = match look.hair.as_str() {
            "mara" => ActorKind::Resident(Resident::Mara),
            "alba" => ActorKind::Resident(Resident::Alba),
            "ines" => ActorKind::Resident(Resident::Ines),
            "teo" => ActorKind::Resident(Resident::Teo),
            "iria" => ActorKind::Resident(Resident::Iria),
            _ if look.male > 0.5 => ActorKind::Passerby(Passerby::Porter),
            _ => ActorKind::Passerby(Passerby::Shopper),
        };
        crowd.push(person);
    }
    let silver = if o.silver {
        Some(Person::new(
            CharacterAsset::load("models/silver.glb")?,
            &mut renderer,
        )?)
    } else {
        None
    };
    let mut studio = Studio {
        renderer,
        frames: o.frames,
        clock: 40.0,
        key: 0,
    };

    for (sheet, group) in crowd.chunks(o.row).enumerate() {
        let started = Instant::now();
        let row: Vec<&Person> = silver.iter().chain(group).collect();
        let mut rows = Vec::new();
        if o.motion {
            let size = (o.cell, o.cell * 8 / 5);
            for (i, person) in row.iter().enumerate() {
                let mut walker = Walker::new(person, &clips, i as u64, turn, o.face);
                let mut cells = Vec::new();
                for (_, leg) in MOMENTS {
                    walker.live(leg);
                    let palette = walker.palette();
                    // Always from the same side of the body, so that the strands can be compared.
                    let ahead = if o.front { -1.0 } else { 1.0 };
                    let side = walker.view.rotation * Vec3::new(1.9, 1.25, 2.6 * ahead);
                    let view = camera(spot + side, spot + Vec3::Y * 0.88, 36.0);
                    cells.push(studio.shoot(size, view, &[(person, palette, spot, walker.yaw)])?);
                }
                rows.push(beside(&cells));
            }
        } else {
            let posed: Vec<Vec<Mat4>> = row
                .iter()
                .enumerate()
                .map(|(i, person)| match &o.clip {
                    Some(name) => {
                        let clip = clips.find(name).with_context(|| {
                            let names = clips.clips().iter().map(|c| c.name.as_str());
                            format!(
                                "no clip {name:?}; there are {:?}",
                                names.collect::<Vec<_>>()
                            )
                        })?;
                        let round = Mat4::from_rotation_y(turn);
                        let palette = settled_palette(&person.asset, &clips, clip, o.clip_time);
                        Ok(palette.iter().map(|m| round * *m).collect())
                    }
                    None => {
                        let mut walker = Walker::new(person, &clips, i as u64, turn, o.face);
                        if o.talk && person.kind != ActorKind::Silver {
                            walker.view.body.motion = Motion::Talk;
                        }
                        walker.live((0.0, 0.0, 1.2 + i as f32 * 0.21));
                        Ok(walker.palette())
                    }
                })
                .collect::<Result<_>>()?;
            // Give the staff and the skirts room at the edges of a named line-up.
            let named = row.iter().any(|person| matches!(person.kind, ActorKind::Resident(_)));
            let spacing = if named { 1.16 } else { SPACING };
            let middle = (row.len() - 1) as f32 * 0.5;
            let turned = |yaw: f32| -> Vec<Vec<Mat4>> {
                let round = Mat4::from_rotation_y(yaw);
                let person = |p: &Vec<Mat4>| p.iter().map(|m| round * *m).collect();
                posed.iter().map(person).collect()
            };
            let place = |palettes: &[Vec<Mat4>], yaw: f32| -> Vec<Standing<'_>> {
                // Seen from -Z, the first one is on the left.
                let side = |i: usize| Vec3::X * (middle - i as f32) * spacing;
                let people = row.iter().zip(palettes).enumerate();
                people
                    .map(|(i, (person, p))| (*person, p.clone(), spot + side(i), turn + yaw))
                    .collect()
            };
            // The frame is as wide as the row and tall enough for a hat.
            let size = (o.cell * row.len() as u32, o.cell * 11 / 5);
            let distance = 4.8;
            let tall = spacing * 11.0 / 5.0;
            let fov = 2.0 * (tall * 0.5 / distance).atan().to_degrees();
            let center = spot + Vec3::Y * 0.93;
            let view = camera(center + Vec3::new(0.0, 0.3, -distance), center, fov);
            let cast = place(&posed, 0.0);
            if !o.faces {
                rows.push(studio.shoot(size, view, &cast)?);
            }
            if o.back {
                // They turn round, the light stays.
                let cast = place(&turned(PI), PI);
                rows.push(studio.shoot(size, view, &cast)?);
            }
            let mut faces = Vec::new();
            for one in &cast {
                let face = one.0.face(&one.1) + one.2;
                let from = face + Vec3::new(0.0, 0.02, -1.6);
                let view = camera(from, face, 15.0);
                faces.push(studio.shoot((o.cell, o.cell), view, std::slice::from_ref(one))?);
            }
            rows.push(beside(&faces));
        }
        let name = if o.motion { "motion" } else { "lineup" };
        let file = o.out.join(format!("{name}_{sheet:02}.png"));
        stack(rows).save(&file)?;
        println!(
            "{} in {:.0} s",
            file.display(),
            started.elapsed().as_secs_f32()
        );
    }
    Ok(())
}
