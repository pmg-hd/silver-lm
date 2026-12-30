//! Residents of a town, put together from one kit of body shapes, faces, hair and clothes.
//!
//! [`Wardrobe`] reads the kit (`assets/models/people/`, see docs/PEOPLE.md) and
//! [`Wardrobe::dress`] turns a [`Look`] into an ordinary [`CharacterAsset`]:
//!
//! 1. `shape` adds up the morph targets, moves the joints and turns the normals along;
//! 2. `paint` multiplies the colours of the look into the vertices;
//! 3. `merge` joins what one draw can show;
//! 4. `prune` removes the spring bones nobody hangs from;
//! 5. the rest is what every other character goes through.
//!
//! Residents share the textures of the kit, so the renderer uploads them once.

use std::path::Path;

use anyhow::{Context, Result, anyhow, ensure};
use slm_core::people::{Catalogue, Look};

use crate::asset::{CharacterAsset, File, SkinnedPart};
use crate::skeleton::Skeleton;

mod kit;
mod merge;
mod paint;
mod prune;
mod shape;
mod still;
#[cfg(test)]
mod tests;

use kit::Piece;
use shape::Figure;
pub use still::settled_palette;

/// Most draws a resident may take.
pub const MAX_DRAWS: usize = 10;

/// Everything residents are made of.
pub struct Wardrobe {
    skeleton: Skeleton,
    /// Offset of every joint per shape, in model space.
    joint_shapes: Vec<(String, Vec<(usize, glam::Vec3)>)>,
    /// Skin and head: measured on every resident, even where clothes hide them.
    body: Vec<Piece>,
    pieces: Vec<Piece>,
    catalogue: Catalogue,
}

impl Wardrobe {
    pub const FILE: &'static str = "models/people/people.gltf";

    pub fn load() -> Result<Self> {
        Self::load_file(&slm_core::assets::path(Self::FILE))
    }

    /// Loads a kit outside the assets directory (tools and previews).
    pub fn load_file(path: &Path) -> Result<Self> {
        File::open(path)
            .and_then(|file| Self::from_kit(&file))
            .with_context(|| format!("loading {}", path.display()))
    }

    /// Names, tags and exclusions of the pieces, for [`Look::grow`].
    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    /// Builds the model of a resident. Fails when the look names a piece that does not exist.
    pub fn dress(&self, look: &Look) -> Result<CharacterAsset> {
        let shapes = look.shapes();
        let valid = |v: f32| v.is_finite() && (-0.5..=1.5).contains(&v);
        for (name, amount) in shapes {
            ensure!(valid(amount), "{name} is {amount}, it should be -0.5 to 1");
        }
        ensure!(
            (0.5..=1.5).contains(&look.height),
            "height is {}, a scale around 1",
            look.height
        );
        ensure!(
            (0.0..=2.0).contains(&look.ink_gain),
            "ink_gain must be between 0 and 2"
        );
        let worn = self.wear(look)?;
        let hidden = |region: &Piece| {
            let hides = |p: &&Piece| p.hides.iter().any(|h| region.name == format!("skin:{h}"));
            worn.iter().any(hides)
        };

        ensure!(look.smile_bias.is_finite() && look.smile_bias.abs() <= 1.0, "invalid smile bias");
        ensure!(
            (0.0..=1.0).contains(&look.lash_length),
            "invalid lash length"
        );
        ensure!(look.brow_lift.is_finite() && look.brow_lift.abs() <= 1.0, "invalid brow lift");
        ensure!((0.0..=0.65).contains(&look.rest_smile), "invalid resting smile");
        if let Some(gaze) = look.gaze {
            ensure!(gaze.iter().all(|v| v.abs() <= 1.0), "invalid gaze");
        }
        let figure = Figure::new(&shapes, look.height, look.smile_bias, look.rest_smile);
        let mut skeleton = figure.skeleton(&self.skeleton, &self.joint_shapes);
        let palette = paint::Palette::new(look);
        let lip_colour = look.lip_tint.and_then(|tint| {
            let head = self.skeleton.find("Head")?;
            let head_y = self.skeleton.joints[head].inverse_bind.inverse().w_axis.y;
            Some((tint, head_y))
        });
        let (mut visible, mut volume) = (Vec::new(), Vec::new());
        let mut add = |piece: &Piece, parts: Vec<SkinnedPart>, show: bool| {
            // Hats and bags would inflate the body that hair and cloth collide with.
            if !matches!(piece.kind(), "hat" | "extra" | "hair" | "beard" | "brows") {
                volume.extend(parts.iter().map(outline_of));
            }
            if show {
                visible.extend(parts.into_iter().zip(&piece.parts).map(|(part, source)| {
                    let mut part = paint::apply(part, palette.of(piece, source), look.ink_gain);
                    if let Some(gaze) = look.gaze {
                        paint::gaze(&mut part, gaze, look.height);
                    }
                    if source.mesh.material.name == "face_lash" {
                        paint::lashes(&mut part, source, look);
                    }
                    if piece.kind() == "brows" && look.brow_lift != 0.0 {
                        for vertex in &mut part.mesh.vertices {
                            let x = vertex.position[0] / look.height;
                            if x * look.brow_lift > 0.0 {
                                let arch = 1.0 - ((x.abs() - 0.048) / 0.05).powi(2).min(1.0);
                                vertex.position[1] += 0.008 * arch * look.height * look.brow_lift.abs();
                            }
                        }
                    }
                    if let Some((tint, head_y)) = lip_colour {
                        paint::lips(&mut part, source, tint, head_y);
                    }
                    part
                }));
            }
        };
        // Regions of skin share their borders, so their normals are worked out together.
        for (piece, parts) in self.body.iter().zip(figure.shape(&self.body)) {
            add(piece, parts, !hidden(piece));
        }
        for piece in &worn {
            let parts = figure.shape(std::slice::from_ref(*piece)).remove(0);
            add(piece, parts, true);
        }

        let mut parts = merge::merge(visible, MAX_DRAWS);
        prune::prune(&mut skeleton, &mut [&mut parts, &mut volume]);
        CharacterAsset::assemble_around("resident", skeleton, &mut parts, Some(&volume))
    }

    fn wear(&self, look: &Look) -> Result<Vec<&Piece>> {
        let find = |name: &String| {
            let found = self.pieces.iter().find(|p| p.name == *name);
            found.ok_or_else(|| {
                let kind = name.split(':').next().unwrap_or_default();
                let near: Vec<&str> = self
                    .catalogue
                    .of_kind(kind)
                    .map(|p| p.name.as_str())
                    .collect();
                anyhow!("the wardrobe has no piece {name:?}; it has {near:?}")
            })
        };
        look.pieces().iter().map(find).collect()
    }
}

/// The vertices of a part, all that matters to measure a body.
fn outline_of(part: &SkinnedPart) -> SkinnedPart {
    SkinnedPart {
        mesh: slm_core::mesh::MeshPart {
            vertices: part.mesh.vertices.clone(),
            indices: Vec::new(),
            material: slm_core::material::Material {
                shading: part.mesh.material.shading,
                ..Default::default()
            },
        },
        morphs: Vec::new(),
    }
}
