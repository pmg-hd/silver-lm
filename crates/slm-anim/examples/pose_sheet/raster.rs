//! Flat shaded, depth buffered triangles. Just enough to judge a pose.

use std::path::Path;

use anyhow::Result;
use glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::material::Material;
use slm_core::mesh::{ModelData, SkinnedModelData};

/// Where a picture is taken from. Characters face -Z.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Angle {
    /// From where they look to.
    Front,
    /// From their right.
    Side,
    /// From their left and a little ahead, where most of a body shows.
    Quarter,
    /// From above, -Z up.
    Top,
    /// Over her shoulder, with the lens of the game.
    Game,
}

impl Angle {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "front" => Self::Front,
            "side" => Self::Side,
            "quarter" => Self::Quarter,
            "top" => Self::Top,
            "game" => Self::Game,
            _ => return None,
        })
    }
}

/// Distance, height over the feet, pitch and shift to the shoulder of the camera of a fight, and its
/// vertical field of view.
const GAME: [f32; 5] = [4.4, 1.9, -0.24, 0.35, 0.96];

/// Maps world space onto one cell of the sheet.
pub struct View {
    origin: (usize, usize),
    size: (usize, usize),
    center: Vec3,
    /// Screen right, screen up and towards the camera.
    axes: [Vec3; 3],
    scale: f32,
    /// Enlarges the picture of a camera with perspective.
    lens: f32,
    /// Vertical field of view of that camera.
    fov: f32,
    /// Place of a camera with perspective.
    eye: Option<Vec3>,
    /// Where the centre is from the top of the cell.
    middle: f32,
}

impl View {
    pub fn new(
        origin: (usize, usize),
        size: (usize, usize),
        center: Vec3,
        angle: Angle,
        scale: f32,
    ) -> Self {
        let axes = match angle {
            Angle::Front => [Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z],
            Angle::Side => [Vec3::NEG_Z, Vec3::Y, Vec3::X],
            Angle::Quarter => {
                let (turn, tilt) = (Quat::from_rotation_y(2.3), Quat::from_rotation_x(-0.14));
                [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| turn * tilt * axis)
            }
            Angle::Top => [Vec3::X, Vec3::NEG_Z, Vec3::Y],
            Angle::Game => {
                let tilt = Quat::from_rotation_x(GAME[2]);
                [Vec3::X, tilt * Vec3::Y, tilt * Vec3::Z]
            }
        };
        let eye = (angle == Angle::Game).then(|| {
            // The middle of the picture is where the camera looks at, not the feet.
            let [distance, height, _, shoulder, _] = GAME;
            center + Vec3::new(shoulder, height - 0.35, 0.0) + axes[2] * distance
        });
        Self {
            fov: GAME[4],
            lens: scale / 95.0 * 230.0 / size.1 as f32,
            eye,
            middle: if matches!(angle, Angle::Top) {
                0.5
            } else {
                0.88
            },
            origin,
            size,
            center,
            axes,
            scale,
        }
    }

    /// A whole picture from a free camera.
    #[allow(dead_code)]
    pub fn camera(size: (usize, usize), eye: Vec3, rotation: Quat, fov: f32) -> Self {
        Self {
            fov,
            lens: 1.0,
            eye: Some(eye),
            middle: 0.5,
            origin: (0, 0),
            size,
            center: eye + rotation * Vec3::NEG_Z * 4.0,
            axes: [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| rotation * axis),
            scale: 1.0,
        }
    }

    /// In front of the lens. Whoever is half behind it is not drawn.
    fn shows(&self, p: Vec3) -> bool {
        self.eye.is_none_or(|eye| (eye - p).dot(self.axes[2]) > 0.12)
    }

    fn project(&self, p: Vec3) -> Vec3 {
        if let Some(eye) = self.eye {
            let p = p - eye;
            let away = (-p.dot(self.axes[2])).max(0.05);
            let focus = self.lens * self.size.1 as f32 * 0.5 / (self.fov * 0.5).tan() / away;
            return Vec3::new(
                self.origin.0 as f32 + self.size.0 as f32 * 0.5 + p.dot(self.axes[0]) * focus,
                self.origin.1 as f32 + self.size.1 as f32 * 0.5 - p.dot(self.axes[1]) * focus,
                1.0 / away,
            );
        }
        let p = p - self.center;
        Vec3::new(
            self.origin.0 as f32 + self.size.0 as f32 * 0.5 + p.dot(self.axes[0]) * self.scale,
            self.origin.1 as f32 + self.size.1 as f32 * self.middle
                - p.dot(self.axes[1]) * self.scale,
            p.dot(self.axes[2]),
        )
    }
}

pub struct Canvas {
    width: usize,
    height: usize,
    color: Vec<[u8; 3]>,
    depth: Vec<f32>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            color: vec![[34, 36, 44]; width * height],
            depth: vec![f32::MIN; width * height],
        }
    }

    /// The rows of the picture, three bytes a pixel.
    #[allow(dead_code)]
    pub fn bytes(&self) -> Vec<u8> {
        self.color.iter().flatten().copied().collect()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        image::save_buffer(
            path,
            &self.bytes(),
            self.width as u32,
            self.height as u32,
            image::ColorType::Rgb8,
        )?;
        Ok(())
    }

    /// Floor line plus the frame of the cell.
    pub fn ground(&mut self, view: &View) {
        if view.eye.is_some() {
            let around = |v: f32| v.round();
            let (x, z) = (around(view.center.x), around(view.center.z));
            // A metre between two lines.
            for i in -4..=4 {
                let i = i as f32;
                for (from, to) in [
                    (
                        Vec3::new(x + i, 0.0, z - 6.0),
                        Vec3::new(x + i, 0.0, z + 2.0),
                    ),
                    (
                        Vec3::new(x - 4.0, 0.0, z + i - 2.0),
                        Vec3::new(x + 4.0, 0.0, z + i - 2.0),
                    ),
                ] {
                    for k in 0..=300 {
                        let p = view.project(from.lerp(to, k as f32 / 300.0));
                        let inside = p.x >= view.origin.0 as f32
                            && p.x < (view.origin.0 + view.size.0) as f32
                            && p.y >= view.origin.1 as f32
                            && p.y < (view.origin.1 + view.size.1) as f32;
                        if inside {
                            self.put(p.x as usize, p.y as usize, [62, 67, 80]);
                        }
                    }
                }
            }
        }
        let y = view.project(Vec3::ZERO).y as usize;
        for x in 0..view.size.0 {
            if view.eye.is_none() {
                self.put(view.origin.0 + x, y, [96, 104, 120]);
            }
            self.put(view.origin.0 + x, view.origin.1, [58, 62, 74]);
        }
        for y in 0..view.size.1 {
            self.put(view.origin.0, view.origin.1 + y, [58, 62, 74]);
        }
    }

    /// Whatever is drawn next covers what is already there, so walls never hide the character.
    pub fn flatten(&mut self) {
        self.depth.fill(f32::MIN);
    }

    fn put(&mut self, x: usize, y: usize, color: [u8; 3]) {
        if x < self.width && y < self.height {
            self.color[y * self.width + x] = color;
        }
    }

    pub fn skinned(&mut self, view: &View, model: &SkinnedModelData, palette: &[Mat4]) {
        for part in &model.parts {
            let positions: Vec<Vec3> = part
                .vertices
                .iter()
                .map(|v| {
                    let p = Vec3::from(v.position);
                    (0..4)
                        .filter(|&i| v.weights[i] > 0.0)
                        .map(|i| palette[v.joints[i] as usize].transform_point3(p) * v.weights[i])
                        .sum()
                })
                .collect();
            for t in part.indices.as_chunks::<3>().0 {
                let t = [t[0], t[1], t[2]].map(|i| i as usize);
                let tint = surface(
                    &part.material,
                    t.map(|i| part.vertices[i].uv),
                    part.vertices[t[0]].color,
                );
                self.triangle(view, t.map(|i| positions[i]), tint);
            }
        }
    }

    pub fn rigid(&mut self, view: &View, model: &ModelData, transform: Mat4) {
        for part in &model.parts {
            for t in part.indices.as_chunks::<3>().0 {
                let corners = [t[0], t[1], t[2]].map(|i| &part.vertices[i as usize]);
                let tint = surface(&part.material, corners.map(|v| v.uv), corners[0].color);
                self.triangle(
                    view,
                    corners.map(|v| transform.transform_point3(v.position.into())),
                    tint,
                );
            }
        }
    }

    /// Solid box with the given half extents.
    pub fn block(
        &mut self,
        view: &View,
        transform: Mat4,
        center: Vec3,
        half: Vec3,
        color: [f32; 3],
    ) {
        let corner = |i: usize| {
            let sign = Vec3::new(
                if i & 1 == 0 { -1.0 } else { 1.0 },
                if i & 2 == 0 { -1.0 } else { 1.0 },
                if i & 4 == 0 { -1.0 } else { 1.0 },
            );
            transform.transform_point3(center + half * sign)
        };
        for [a, b, c, d] in [
            [0, 1, 3, 2],
            [4, 6, 7, 5],
            [0, 4, 5, 1],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 5, 7, 3],
        ] {
            self.triangle(view, [corner(a), corner(b), corner(c)], color);
            self.triangle(view, [corner(a), corner(c), corner(d)], color);
        }
    }

    fn triangle(&mut self, view: &View, world: [Vec3; 3], tint: [f32; 3]) {
        if !world.iter().all(|p| view.shows(*p)) {
            return;
        }
        let normal = (world[1] - world[0])
            .cross(world[2] - world[0])
            .normalize_or_zero();
        let light = view.axes[2] + view.axes[1] * 0.6 + view.axes[0] * 0.5;
        // Two sided: cloth and hair cards are single sheets.
        let shade = 0.35
            + 0.65
                * (normal * normal.dot(view.axes[2]).signum())
                    .dot(light.normalize())
                    .max(0.0);
        let color = tint.map(|c| ((c * shade).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
        let [a, b, c] = world.map(|p| view.project(p));
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area.abs() < 1e-6 {
            return;
        }
        let clip = |v: f32, low: usize, size: usize| {
            v.clamp(low as f32, (low + size) as f32 - 1.0) as usize
        };
        let (x0, x1) = (a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x));
        let (y0, y1) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
        for y in clip(y0, view.origin.1, view.size.1)..=clip(y1 + 1.0, view.origin.1, view.size.1) {
            for x in
                clip(x0, view.origin.0, view.size.0)..=clip(x1 + 1.0, view.origin.0, view.size.0)
            {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let edge = |a: Vec3, b: Vec3| {
                    ((b.x - a.x) * (p.1 - a.y) - (b.y - a.y) * (p.0 - a.x)) / area
                };
                let (wa, wb, wc) = (edge(b, c), edge(c, a), edge(a, b));
                if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                    continue;
                }
                let depth = a.z * wa + b.z * wb + c.z * wc;
                let i = y * self.width + x;
                if depth > self.depth[i] {
                    self.depth[i] = depth;
                    self.color[i] = color;
                }
            }
        }
    }

    /// 3x5 capitals, digits and a few signs, drawn at double size.
    pub fn text(&mut self, x: usize, y: usize, text: &str) {
        for (i, c) in text.chars().enumerate() {
            let glyph = glyph(c.to_ascii_uppercase());
            for bit in 0..15 {
                if glyph >> (14 - bit) & 1 == 1 {
                    let (px, py) = (x + i * 8 + (bit % 3) * 2, y + (bit / 3) * 2);
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        self.put(px + dx, py + dy, [245, 225, 150]);
                    }
                }
            }
        }
    }
}

/// Colour in the middle of a triangle: texture, tint and a little of the glow.
fn surface(material: &Material, uv: [[f32; 2]; 3], color: [f32; 4]) -> [f32; 3] {
    let center = uv.into_iter().map(Vec2::from).sum::<Vec2>() / 3.0;
    let texel = material.base_texture.as_ref().map_or([1.0; 3], |texture| {
        let at =
            |v: f32, size: u32| ((v - v.floor()) * size as f32).min(size as f32 - 1.0) as usize;
        let i = (at(center.y, texture.height) * texture.width as usize
            + at(center.x, texture.width))
            * 4;
        [0, 1, 2].map(|c| {
            (texture.rgba[i + c] as f32 / 255.0).powf(if texture.srgb { 2.2 } else { 1.0 })
        })
    });
    [0, 1, 2].map(|c| material.base_color[c] * color[c] * texel[c] + material.emissive[c] * 0.3)
}

fn glyph(c: char) -> u16 {
    match c {
        'A' => 0b010_101_111_101_101,
        'B' => 0b110_101_110_101_110,
        'C' => 0b011_100_100_100_011,
        'D' => 0b110_101_101_101_110,
        'E' => 0b111_100_110_100_111,
        'F' => 0b111_100_110_100_100,
        'G' => 0b011_100_101_101_011,
        'H' => 0b101_101_111_101_101,
        'I' => 0b111_010_010_010_111,
        'J' => 0b001_001_001_101_010,
        'K' => 0b101_101_110_101_101,
        'L' => 0b100_100_100_100_111,
        'M' => 0b101_111_111_101_101,
        'N' => 0b110_101_101_101_101,
        'O' => 0b010_101_101_101_010,
        'P' => 0b110_101_110_100_100,
        'Q' => 0b010_101_101_110_011,
        'R' => 0b110_101_110_101_101,
        'S' => 0b011_100_010_001_110,
        'T' => 0b111_010_010_010_010,
        'U' => 0b101_101_101_101_111,
        'V' => 0b101_101_101_101_010,
        'W' => 0b101_101_111_111_101,
        'X' => 0b101_101_010_101_101,
        'Y' => 0b101_101_010_010_010,
        'Z' => 0b111_001_010_100_111,
        '0' => 0b111_101_101_101_111,
        '1' => 0b010_110_010_010_111,
        '2' => 0b110_001_010_100_111,
        '3' => 0b110_001_010_001_110,
        '4' => 0b101_101_111_001_001,
        '5' => 0b111_100_110_001_110,
        '6' => 0b011_100_111_101_111,
        '7' => 0b111_001_010_010_010,
        '8' => 0b111_101_111_101_111,
        '9' => 0b111_101_111_001_110,
        '.' => 0b000_000_000_000_010,
        '-' => 0b000_000_111_000_000,
        '+' => 0b000_010_111_010_000,
        '_' => 0b000_000_000_000_111,
        ':' => 0b000_010_000_010_000,
        '/' => 0b001_001_010_100_100,
        _ => 0,
    }
}
