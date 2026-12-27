//! Reading the kit: pieces with their shapes, tags and rules.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result, bail};
use glam::Vec3;
use serde_json::Value;
use slm_core::math::smoothstep;
use slm_core::mesh::{MeshPart, SkinnedVertex};
use slm_core::people;

use super::Wardrobe;
use super::shape::corner_normals;
use crate::asset::{FILE_TO_ENGINE, File, NamedMesh, SkinnedPart};
use crate::skeleton::Skeleton;

/// Offsets below this do not show.
const EPSILON: f32 = 1e-6;
/// Expressions stay in the model; every other morph target is a shape.
const EXPRESSIONS: [&str; 5] = ["blink", "smile", "focus", "pain", "mouth_open"];

/// Only the vertices a morph target moves.
pub(super) type Offsets = Vec<(u32, Vec3)>;

pub(super) struct Part {
    pub mesh: MeshPart<SkinnedVertex>,
    pub shapes: Vec<(String, Offsets)>,
    pub expressions: Vec<Expression>,
    /// Vertices of the same place have the same number, across all parts shaped together.
    pub places: Vec<u32>,
}

/// An expression, or the correction one needs on a face with some shape (`blink+eyes_big`).
pub(super) struct Expression {
    pub name: String,
    pub shape: Option<String>,
    pub offsets: Offsets,
}

pub(super) struct Piece {
    /// `kind:name`, or `head`.
    pub name: String,
    pub hides: Vec<String>,
    pub parts: Vec<Part>,
    /// Normal of every place before shaping. Shared by a group of pieces: only the first has it.
    pub normals: Vec<Vec3>,
}

impl Piece {
    pub fn kind(&self) -> &str {
        self.name.split(':').next().unwrap_or_default()
    }

    fn new(name: String, hides: Vec<String>, parts: Vec<SkinnedPart>, head: usize) -> Self {
        Self {
            name,
            hides,
            parts: parts.into_iter().map(|p| Part::new(p, head)).collect(),
            normals: Vec::new(),
        }
    }
}

impl Part {
    fn new(part: SkinnedPart, head: usize) -> Self {
        // Expressions tie what they move to the head. The neck has to keep its own weights, or it
        // would come off when the head turns.
        let firm: Vec<f32> = part
            .mesh
            .vertices
            .iter()
            .map(|v| {
                let weights = v.joints.iter().zip(v.weights);
                let held: f32 = weights
                    .filter(|(j, _)| **j as usize == head)
                    .map(|(_, w)| w)
                    .sum();
                smoothstep(0.90, 0.99, held)
            })
            .collect();
        let (mut shapes, mut expressions) = (Vec::new(), Vec::new());
        for (name, offsets) in part.morphs {
            let moved = offsets.into_iter().enumerate();
            let offsets: Offsets = moved
                .filter(|(_, d)| d.length_squared() > EPSILON * EPSILON && d.is_finite())
                .map(|(i, d)| (i as u32, d))
                .collect();
            if offsets.is_empty() {
                continue;
            }
            let (stem, shape) = match name.split_once('+') {
                Some((stem, shape)) => (stem, Some(shape.to_owned())),
                None => (name.as_str(), None),
            };
            if EXPRESSIONS.contains(&stem) {
                let offsets = offsets.into_iter().map(|(i, d)| (i, d * firm[i as usize]));
                let offsets = offsets.filter(|(_, d)| d.length_squared() > 0.0).collect();
                expressions.push(Expression {
                    name: stem.to_owned(),
                    shape,
                    offsets,
                });
            } else {
                shapes.push((name, offsets));
            }
        }
        Self {
            places: Vec::new(),
            mesh: part.mesh,
            shapes,
            expressions,
        }
    }
}

/// Numbers the places of pieces that are shaped together and remembers their normals.
pub(super) fn index(pieces: &mut [Piece]) {
    let key = |p: [f32; 3]| p.map(|v| (v * 20_000.0).round() as i32);
    let mut known: HashMap<[i32; 3], u32> = HashMap::new();
    for part in pieces.iter_mut().flat_map(|p| &mut p.parts) {
        let vertices = part.mesh.vertices.iter();
        part.places = vertices
            .map(|v| {
                let next = known.len() as u32;
                *known.entry(key(v.position)).or_insert(next)
            })
            .collect();
    }
    let parts = pieces.iter().flat_map(|p| &p.parts);
    let meshes = parts.map(|p| (&p.mesh.vertices[..], &p.mesh.indices[..], &p.places[..]));
    let normals = corner_normals(known.len(), meshes);
    if let Some(first) = pieces.first_mut() {
        first.normals = normals;
    }
}

impl Wardrobe {
    pub(super) fn from_kit(file: &File) -> Result<Self> {
        let (skeleton, joint_of_node) = file.skeleton()?;
        let meshes = file.named_meshes(&skeleton, &joint_of_node)?;
        Self::new(skeleton, &file.scene_extras(), meshes)
    }

    /// Sorts the meshes of a file into body and pieces.
    pub(super) fn new(skeleton: Skeleton, scene: &Value, meshes: Vec<NamedMesh>) -> Result<Self> {
        let (mut body, mut pieces) = (Vec::new(), Vec::<Piece>::new());
        let mut catalogue = people::Catalogue::default();
        let head = skeleton.find("Head").context("no bone called \"Head\"")?;
        for mesh in meshes {
            let list =
                |key: &str| words(mesh.extras.iter().map(|e| &e[key]).find(|v| !v.is_null()));
            let (tags, forbids) = (list("tags"), list("forbids"));
            let piece = Piece::new(mesh.name.clone(), list("hides"), mesh.parts, head);
            if mesh.name == "head" || piece.kind() == "skin" {
                body.push(piece);
            } else if mesh.name.contains(':') {
                if pieces.iter().any(|p| p.name == piece.name) {
                    bail!("two pieces are called {:?}", piece.name);
                }
                catalogue.pieces.push(people::Piece {
                    name: mesh.name,
                    tags,
                    forbids,
                });
                pieces.push(piece);
            } else {
                log::warn!("{:?} is not a piece, skipped", mesh.name);
            }
        }
        if !body.iter().any(|p| p.name == "head") {
            // Half built kits can be looked at too.
            log::warn!("the kit has no mesh called \"head\"");
        }
        index(&mut body);
        pieces
            .iter_mut()
            .for_each(|p| index(std::slice::from_mut(p)));
        Ok(Self {
            joint_shapes: joint_shapes(&skeleton, &parsed(&scene["shapes"]))?,
            skeleton,
            body,
            pieces,
            catalogue,
        })
    }
}

/// Exporters without nested properties write them as text.
fn parsed(value: &Value) -> Value {
    match value {
        Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
        other => other.clone(),
    }
}

/// A list of words: an array, its text, or words separated by commas or spaces.
fn words(value: Option<&Value>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    match (value, parsed(value)) {
        (_, Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str())
            .map(str::to_owned)
            .collect(),
        (Value::String(text), _) => text
            .split([',', ' ', ';'])
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

type JointShapes = Vec<(String, Vec<(usize, Vec3)>)>;

fn joint_shapes(skeleton: &Skeleton, shapes: &Value) -> Result<JointShapes> {
    let Some(shapes) = shapes.as_object() else {
        return Ok(Vec::new());
    };
    let mut all = Vec::new();
    for (shape, bones) in shapes {
        let bones: BTreeMap<String, [f32; 3]> = serde_json::from_value(bones.clone())
            .with_context(|| format!("joint offsets of the shape {shape:?}"))?;
        let mut offsets = Vec::new();
        for (bone, offset) in bones {
            match skeleton.find(&bone) {
                Some(joint) => offsets.push((joint, FILE_TO_ENGINE * Vec3::from(offset))),
                None => log::warn!("the shape {shape:?} moves an unknown bone {bone:?}"),
            }
        }
        all.push((shape.clone(), offsets));
    }
    Ok(all)
}
