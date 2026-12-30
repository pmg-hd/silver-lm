//! Who lives in a town: the recipe of a resident and the pieces it may name.
//!
//! A [`Look`] is written by hand (RON) or grown from a seed with [`Look::grow`]. Turning it into a
//! model is the job of `slm_anim::people::Wardrobe`. See docs/PEOPLE.md.

use std::fmt;

use serde::{Deserialize, Serialize};

mod folk;
mod grow;
mod palette;

pub use folk::Folk;

/// An sRGB colour, written `"#rrggbb"`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Paint(pub [u8; 3]);

impl Paint {
    pub const WHITE: Paint = Paint([255; 3]);

    /// From `0xrrggbb`.
    pub const fn hex(code: u32) -> Self {
        Self([(code >> 16) as u8, (code >> 8) as u8, code as u8])
    }

    /// Linear RGB, what materials and vertex colours use.
    pub fn linear(self) -> [f32; 3] {
        self.0.map(|v| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    pub fn mix(self, other: Paint, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self([0, 1, 2].map(|i| {
            let (a, b) = (self.0[i] as f32, other.0[i] as f32);
            (a + (b - a) * t).round() as u8
        }))
    }

    /// Brightness as the eye sees it, 0..1.
    pub fn luma(self) -> f32 {
        let [r, g, b] = self.0.map(f32::from);
        (r * 0.299 + g * 0.587 + b * 0.114) / 255.0
    }
}

impl fmt::Display for Paint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}

impl fmt::Debug for Paint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl From<Paint> for String {
    fn from(paint: Paint) -> Self {
        paint.to_string()
    }
}

impl TryFrom<String> for Paint {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let digits = text.strip_prefix('#').unwrap_or(&text);
        let code = match digits.len() {
            6 => u32::from_str_radix(digits, 16).ok(),
            _ => None,
        };
        code.map(Paint::hex)
            .ok_or_else(|| format!("{text:?} is not a colour like \"#8fb4d8\""))
    }
}

/// Amounts of the shapes of the face, 0..1; down to -0.5 for the opposite. Names match the morph
/// targets.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FaceShape {
    #[serde(skip_serializing_if = "none")]
    pub face_round: f32,
    #[serde(skip_serializing_if = "none")]
    pub face_long: f32,
    #[serde(skip_serializing_if = "none")]
    pub face_square: f32,
    #[serde(skip_serializing_if = "none")]
    pub face_sharp: f32,
    #[serde(skip_serializing_if = "none")]
    pub cheeks: f32,
    #[serde(skip_serializing_if = "none")]
    pub jaw: f32,
    #[serde(skip_serializing_if = "none")]
    pub eyes_big: f32,
    #[serde(skip_serializing_if = "none")]
    pub eyes_narrow: f32,
    #[serde(skip_serializing_if = "none")]
    pub eyes_up: f32,
    #[serde(skip_serializing_if = "none")]
    pub eyes_down: f32,
    #[serde(skip_serializing_if = "none")]
    pub eyes_apart: f32,
    #[serde(skip_serializing_if = "none")]
    pub nose_big: f32,
    #[serde(skip_serializing_if = "none")]
    pub nose_long: f32,
    #[serde(skip_serializing_if = "none")]
    pub lips_full: f32,
    #[serde(skip_serializing_if = "none")]
    pub mouth_wide: f32,
    #[serde(skip_serializing_if = "none")]
    pub brow_low: f32,
}

fn none(amount: &f32) -> bool {
    *amount == 0.0
}

/// A garment, hat or bag and the colours of its cloth.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Worn {
    /// Full name, `kind:name`.
    pub piece: String,
    #[serde(default = "Worn::plain")]
    pub main: Paint,
    #[serde(default = "Worn::plain")]
    pub second: Paint,
    #[serde(default = "Worn::plain")]
    pub accent: Paint,
}

impl Worn {
    fn plain() -> Paint {
        Paint::hex(0xe9e0cd)
    }

    pub fn new(piece: &str, main: Paint, second: Paint, accent: Paint) -> Self {
        Self {
            piece: piece.to_owned(),
            main,
            second,
            accent,
        }
    }
}

/// Everything that makes a resident look like themselves. Omitted fields keep the average woman.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    /// 0 woman .. 1 man.
    pub male: f32,
    /// Scale of the whole body; men are already taller than women at 1.
    pub height: f32,
    #[serde(skip_serializing_if = "none")]
    pub heavy: f32,
    #[serde(skip_serializing_if = "none")]
    pub slim: f32,
    #[serde(skip_serializing_if = "none")]
    pub strong: f32,
    #[serde(skip_serializing_if = "none")]
    pub elder: f32,
    pub face: FaceShape,
    pub skin: Paint,
    pub hair_root: Paint,
    pub hair_tip: Paint,
    pub iris: Paint,
    /// Optional second pigment for the pool of light below the pupil.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iris_lower: Option<Paint>,
    /// Extra lip colour along the painted mouth line in the base head.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lip_tint: Option<Paint>,
    /// Signed bias of the smile toward one cheek. Zero keeps the kit expression.
    #[serde(skip_serializing_if = "none")]
    pub smile_bias: f32,
    /// Raise one brow at rest. Positive lifts the character's right brow.
    #[serde(skip_serializing_if = "none")]
    pub brow_lift: f32,
    /// Length of the two additional tapered lashes on each upper lid (0 to 1).
    #[serde(skip_serializing_if = "none")]
    pub lash_length: f32,
    /// Extra outline width relative to the authored strokes. Zero keeps the original.
    #[serde(skip_serializing_if = "none")]
    pub ink_gain: f32,
    /// Fraction of the smile held at rest. Full expression stays unchanged.
    #[serde(skip_serializing_if = "none")]
    pub rest_smile: f32,
    /// Resting direction in the head frame. Positive is her right and up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaze: Option<[f32; 2]>,
    pub leather: Paint,
    pub metal: Paint,
    /// Names without their kind; empty for none.
    pub brows: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub beard: String,
    pub hair: String,
    /// Clothes, hats and extras.
    pub worn: Vec<Worn>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            male: 0.0,
            height: 1.0,
            heavy: 0.0,
            slim: 0.0,
            strong: 0.0,
            elder: 0.0,
            face: FaceShape::default(),
            skin: Paint::hex(0xfbdcc8),
            hair_root: Paint::hex(0x5e3a28),
            hair_tip: Paint::hex(0x8a5a3c),
            iris: Paint::hex(0x6f8fae),
            iris_lower: None,
            lip_tint: None,
            smile_bias: 0.0,
            brow_lift: 0.0,
            lash_length: 0.0,
            ink_gain: 0.0,
            rest_smile: 0.0,
            gaze: None,
            leather: Paint::hex(0x7a5236),
            metal: Paint::hex(0xd9b566),
            brows: String::new(),
            beard: String::new(),
            hair: String::new(),
            worn: Vec::new(),
        }
    }
}

impl Look {
    /// Amount of every body and face shape, by the name of its morph target.
    pub fn shapes(&self) -> [(&'static str, f32); 25] {
        let (man, woman) = (self.male, 1.0 - self.male);
        let f = &self.face;
        [
            ("male", man),
            ("heavy_f", self.heavy * woman),
            ("heavy_m", self.heavy * man),
            ("slim_f", self.slim * woman),
            ("slim_m", self.slim * man),
            ("strong_f", self.strong * woman),
            ("strong_m", self.strong * man),
            ("elder_f", self.elder * woman),
            ("elder_m", self.elder * man),
            ("face_round", f.face_round),
            ("face_long", f.face_long),
            ("face_square", f.face_square),
            ("face_sharp", f.face_sharp),
            ("cheeks", f.cheeks),
            ("jaw", f.jaw),
            ("eyes_big", f.eyes_big),
            ("eyes_narrow", f.eyes_narrow),
            ("eyes_up", f.eyes_up),
            ("eyes_down", f.eyes_down),
            ("eyes_apart", f.eyes_apart),
            ("nose_big", f.nose_big),
            ("nose_long", f.nose_long),
            ("lips_full", f.lips_full),
            ("mouth_wide", f.mouth_wide),
            ("brow_low", f.brow_low),
        ]
    }

    /// Full names of every piece it uses, face pieces first.
    pub fn pieces(&self) -> Vec<String> {
        let face = [
            ("brows", &self.brows),
            ("beard", &self.beard),
            ("hair", &self.hair),
        ];
        face.into_iter()
            .filter(|(_, name)| !name.is_empty())
            .map(|(kind, name)| full_name(kind, name))
            .chain(self.worn.iter().map(|w| w.piece.clone()))
            .collect()
    }
}

/// Reads a RON file with one look or a list of them.
pub fn read_looks(text: &str) -> anyhow::Result<Vec<Look>> {
    match ron::from_str::<Vec<Look>>(text) {
        Ok(looks) => Ok(looks),
        Err(list) => ron::from_str(text).map(|look| vec![look]).map_err(|one| {
            if text.trim_start().starts_with('[') {
                list
            } else {
                one
            }
            .into()
        }),
    }
}

/// Reads a [`Folk`] written in RON; what it leaves out is as in any town.
pub fn read_folk(text: &str) -> anyhow::Result<Folk> {
    Ok(ron::from_str(text)?)
}

/// The text [`read_looks`] understands.
pub fn write_looks(looks: &[Look]) -> anyhow::Result<String> {
    let config = ron::ser::PrettyConfig::default().depth_limit(3);
    Ok(ron::ser::to_string_pretty(looks, config)?)
}

/// `bob` and `hair:bob` are both understood where the kind is known.
fn full_name(kind: &str, name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("{kind}:{name}")
    }
}

/// What the wardrobe says about one of its pieces.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    /// `kind:name`.
    pub name: String,
    pub tags: Vec<String>,
    /// Kinds or full names that cannot be worn with it.
    pub forbids: Vec<String>,
}

impl Piece {
    pub fn kind(&self) -> &str {
        kind_of(&self.name)
    }

    pub fn has(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }

    fn bans(&self, other: &Piece) -> bool {
        self.forbids
            .iter()
            .any(|f| *f == other.name || f == other.kind())
    }

    /// Whether both can be worn at once. `needs_x` is satisfied by a hairstyle tagged `x`.
    pub fn suits(&self, other: &Piece) -> bool {
        let (a, b) = (self.kind(), other.kind());
        let replaced = |x: &str, y: &str| x == "dress" && (y == "top" || y == "bottom");
        let lacks = |hat: &Piece, hair: &Piece| {
            let mut needs = hat.tags.iter().filter_map(|t| t.strip_prefix("needs_"));
            hair.kind() == "hair" && needs.any(|need| !hair.has(need))
        };
        (a != b || a == "extra" && self.name != other.name)
            && !(replaced(a, b) || replaced(b, a))
            && !(self.bans(other) || other.bans(self))
            && !(lacks(self, other) || lacks(other, self))
    }

    /// Whether it was made for somebody of that sex.
    pub fn fits(&self, male: f32) -> bool {
        let (f, m) = (self.has("f"), self.has("m"));
        f == m || (male >= 0.5) == m
    }
}

fn kind_of(name: &str) -> &str {
    name.split(':').next().unwrap_or_default()
}

/// The pieces of a wardrobe by name, without their geometry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalogue {
    pub pieces: Vec<Piece>,
}

impl Catalogue {
    pub fn find(&self, name: &str) -> Option<&Piece> {
        self.pieces.iter().find(|p| p.name == name)
    }

    pub fn of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Piece> {
        self.pieces.iter().filter(move |p| p.kind() == kind)
    }

    /// Everything wrong with a look: unknown pieces and pairs that do not go together.
    pub fn problems(&self, look: &Look) -> Vec<String> {
        let mut problems = Vec::new();
        let mut known: Vec<&Piece> = Vec::new();
        for name in look.pieces() {
            match self.find(&name) {
                Some(piece) => known.push(piece),
                None => problems.push(format!("there is no piece {name:?}")),
            }
        }
        for (i, a) in known.iter().enumerate() {
            if !a.fits(look.male) {
                problems.push(format!("{:?} was made for the other sex", a.name));
            }
            for b in known[i + 1..].iter().filter(|b| !a.suits(b)) {
                problems.push(format!("{:?} cannot be combined with {:?}", a.name, b.name));
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests;
