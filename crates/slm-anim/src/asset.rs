//! glTF models: skinned characters and rigid props.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use gltf::mesh::Mode;
use slm_core::material::{Material, Shading, Texture};
use slm_core::mesh::{MeshPart, ModelData, SkinnedModelData, SkinnedVertex, Vertex};
use slm_core::view::Expression;

use crate::body::BodyShape;
use crate::clips::{Clip, ClipLibrary, Retarget};
use crate::face::{FaceRig, MorphTargets};
use crate::skeleton::{Humanoid, Joint, Rig, Skeleton};
use crate::springs::SpringLayout;

/// glTF files face +Z; the engine faces -Z.
pub(crate) const FILE_TO_ENGINE: Quat = Quat::from_xyzw(0.0, 1.0, 0.0, 0.0);

/// A rigged model read from `assets/models/*.glb` (UE style bone names, see docs/CHARACTERS.md).
pub struct CharacterAsset {
    pub model: SkinnedModelData,
    pub skeleton: Skeleton,
    pub humanoid: Humanoid,
    pub(crate) body: BodyShape,
    pub(crate) springs: SpringLayout,
    pub(crate) face: FaceRig,
}

impl CharacterAsset {
    pub fn load(relative_path: &str) -> Result<Self> {
        let bytes = slm_core::assets::read_bytes(relative_path)?;
        let name = relative_path.rsplit('/').next().unwrap_or(relative_path);
        Self::from_glb(name, &bytes).with_context(|| format!("loading character {relative_path}"))
    }

    /// Loads a model outside the assets directory (tools and previews).
    pub fn load_file(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        Self::from_glb(&name, &bytes)
            .with_context(|| format!("loading character {}", path.display()))
    }

    pub fn from_glb(name: &str, bytes: &[u8]) -> Result<Self> {
        let file = File::parse(bytes)?;
        let (skeleton, joint_of_node) = file.skeleton()?;
        let mut parts = file.skinned_parts(&skeleton, &joint_of_node)?;
        Self::assemble(name, skeleton, &mut parts)
    }

    /// Derives everything the animator needs from the skeleton and the bind pose geometry.
    pub(crate) fn assemble(
        name: &str,
        skeleton: Skeleton,
        parts: &mut Vec<SkinnedPart>,
    ) -> Result<Self> {
        let humanoid = Humanoid::new(&skeleton)?;
        // Measured before the face rig rewrites the influences of the head mesh.
        let body = BodyShape::measure(&skeleton, &humanoid, parts);
        let springs = SpringLayout::new(&skeleton, &body, parts);
        let face = FaceRig::build(&skeleton, humanoid.head, parts);
        smooth_normals(parts);
        let model = SkinnedModelData {
            name: name.trim_end_matches(".glb").to_owned(),
            joint_count: skeleton.joint_count() + face.joint_count(),
            parts: parts.drain(..).map(|p| p.mesh).collect(),
        };
        Ok(Self {
            model,
            skeleton,
            humanoid,
            body,
            springs,
            face,
        })
    }

    /// Model-space palette of an untouched library clip, for auditioning in the preview tool.
    pub fn clip_palette(&self, library: &ClipLibrary, clip: &Clip, time: f32) -> Vec<Mat4> {
        let retarget = Retarget::new(library, &self.skeleton, &self.humanoid);
        let mut pose = self.skeleton.rest_pose(self.humanoid.pelvis);
        retarget.sample(clip, time, false, &mut pose);
        let rig = Rig::new(&self.skeleton, self.humanoid.pelvis, pose);
        let mut globals: Vec<Mat4> = (0..self.skeleton.body_len)
            .map(|i| rig.transform(i))
            .collect();
        for joint in &self.skeleton.joints[self.skeleton.body_len..] {
            let local = Mat4::from_rotation_translation(joint.rotation, joint.translation);
            globals.push(joint.parent.map_or(local, |p| globals[p] * local));
        }
        let joints = self.skeleton.joints.iter().zip(globals);
        let mut palette = joints.map(|(j, global)| global * j.inverse_bind).collect();
        self.face.append(&mut palette, &Expression::default());
        palette
    }
}

/// Geometry of one primitive while the asset is being assembled.
pub(crate) struct SkinnedPart {
    pub mesh: MeshPart<SkinnedVertex>,
    pub morphs: MorphTargets,
}

/// Loads a rigid glTF model (weapons, drone parts); one entry per top-level node.
///
/// Geometry is relative to the origin of its node, with the rotation and scale of the node baked
/// in, so a part can be placed or spun around its own pivot. [`load_rigid_placed`] also returns
/// where each node sits in the file.
pub fn load_rigid(relative_path: &str) -> Result<Vec<ModelData>> {
    Ok(load_rigid_placed(relative_path)?
        .into_iter()
        .map(|(model, _)| model)
        .collect())
}

/// Like [`load_rigid`], with the position of every top-level node in the engine convention.
pub fn load_rigid_placed(relative_path: &str) -> Result<Vec<(ModelData, Vec3)>> {
    let bytes = slm_core::assets::read_bytes(relative_path)?;
    File::parse(&bytes)
        .and_then(|file| file.rigid_models())
        .with_context(|| format!("loading model {relative_path}"))
}

struct File {
    document: gltf::Document,
    buffers: Vec<gltf::buffer::Data>,
    textures: Vec<Texture>,
}

impl File {
    fn parse(bytes: &[u8]) -> Result<Self> {
        let (document, buffers, images) = gltf::import_slice(bytes)?;
        let textures = images
            .into_iter()
            .map(decode_image)
            .collect::<Result<_>>()?;
        Ok(Self {
            document,
            buffers,
            textures,
        })
    }

    fn roots(&self) -> Result<Vec<gltf::Node<'_>>> {
        let scene = self
            .document
            .default_scene()
            .or_else(|| self.document.scenes().next());
        Ok(scene.context("the file has no scene")?.nodes().collect())
    }

    /// Joints of every skin, parents first, plus the glTF node to joint mapping.
    fn skeleton(&self) -> Result<(Skeleton, HashMap<usize, usize>)> {
        let mut inverse_bind = HashMap::new();
        for skin in self.document.skins() {
            let reader = skin.reader(|b| Some(&self.buffers[b.index()]));
            let mut matrices = reader.read_inverse_bind_matrices().into_iter().flatten();
            for joint in skin.joints() {
                let matrix = matrices
                    .next()
                    .map_or(Mat4::IDENTITY, |m| Mat4::from_cols_array_2d(&m));
                inverse_bind.entry(joint.index()).or_insert(matrix);
            }
        }
        if inverse_bind.is_empty() {
            bail!("the file has no skin");
        }
        let mut builder = JointBuilder {
            inverse_bind,
            joints: Vec::new(),
            joint_of_node: HashMap::new(),
        };
        for root in self.roots()? {
            builder.visit(&root, None, Mat4::from_quat(FILE_TO_ENGINE))?;
        }
        let (skeleton, new_index) = Skeleton::new(builder.joints);
        let joint_of_node = builder
            .joint_of_node
            .into_iter()
            .map(|(n, j)| (n, new_index[j]))
            .collect();
        Ok((skeleton, joint_of_node))
    }

    fn skinned_parts(
        &self,
        skeleton: &Skeleton,
        joint_of_node: &HashMap<usize, usize>,
    ) -> Result<Vec<SkinnedPart>> {
        let mut parts = Vec::new();
        for root in self.roots()? {
            self.collect_skinned(
                &root,
                Mat4::from_quat(FILE_TO_ENGINE),
                None,
                skeleton,
                joint_of_node,
                &mut parts,
            )?;
        }
        if parts.is_empty() {
            bail!("the file has no mesh");
        }
        Ok(parts)
    }

    fn collect_skinned(
        &self,
        node: &gltf::Node<'_>,
        parent: Mat4,
        parent_joint: Option<usize>,
        skeleton: &Skeleton,
        joint_of_node: &HashMap<usize, usize>,
        parts: &mut Vec<SkinnedPart>,
    ) -> Result<()> {
        let global = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        let own_joint = joint_of_node.get(&node.index()).copied().or(parent_joint);
        if let Some(mesh) = node.mesh() {
            let names = target_names(&mesh);
            // The transform of a skinned mesh node is ignored, as the specification requires. A mesh
            // parented to a bone without a skin follows that bone rigidly.
            let (transform, joints): (Mat4, Vec<u16>) = match (node.skin(), own_joint) {
                (Some(skin), _) => (
                    Mat4::from_quat(FILE_TO_ENGINE),
                    skin.joints()
                        .map(|j| joint_of_node[&j.index()] as u16)
                        .collect(),
                ),
                (None, Some(joint)) => (global, vec![joint as u16]),
                (None, None) => {
                    log::warn!(
                        "mesh {:?} is not attached to the skeleton, skipped",
                        node.name()
                    );
                    return Ok(());
                }
            };
            for primitive in mesh.primitives() {
                if let Some(raw) = self.read_primitive(&primitive, transform)? {
                    parts.push(raw.into_skinned(&joints, &names, skeleton));
                }
            }
        }
        for child in node.children() {
            self.collect_skinned(&child, global, own_joint, skeleton, joint_of_node, parts)?;
        }
        Ok(())
    }

    fn rigid_models(&self) -> Result<Vec<(ModelData, Vec3)>> {
        let mut models = Vec::new();
        for (i, root) in self.roots()?.into_iter().enumerate() {
            let transform = Mat4::from_quat(FILE_TO_ENGINE)
                * Mat4::from_cols_array_2d(&root.transform().matrix());
            let origin = transform.w_axis.truncate();
            let mut local = transform;
            local.w_axis = Vec4::W;
            let name = root
                .name()
                .map_or_else(|| format!("node_{i}"), str::to_owned);
            let mut model = ModelData {
                name,
                parts: Vec::new(),
            };
            self.collect_rigid(&root, local, &mut model)?;
            if !model.parts.is_empty() {
                models.push((model, origin));
            }
        }
        if models.is_empty() {
            bail!("the file has no mesh");
        }
        Ok(models)
    }

    fn collect_rigid(
        &self,
        node: &gltf::Node<'_>,
        transform: Mat4,
        model: &mut ModelData,
    ) -> Result<()> {
        for primitive in node.mesh().iter().flat_map(|m| m.primitives()) {
            if let Some(raw) = self.read_primitive(&primitive, transform)? {
                model.parts.push(raw.into_rigid());
            }
        }
        for child in node.children() {
            let local = Mat4::from_cols_array_2d(&child.transform().matrix());
            self.collect_rigid(&child, transform * local, model)?;
        }
        Ok(())
    }

    /// Reads a triangle list and moves it to the engine space given by `transform`.
    fn read_primitive(
        &self,
        primitive: &gltf::Primitive<'_>,
        transform: Mat4,
    ) -> Result<Option<RawPrimitive>> {
        if primitive.mode() != Mode::Triangles {
            log::warn!("ignoring a primitive made of {:?}", primitive.mode());
            return Ok(None);
        }
        let reader = primitive.reader(|b| Some(&self.buffers[b.index()]));
        let linear = Mat3::from_mat4(transform);
        let normal_matrix = linear.inverse().transpose();
        let positions: Vec<Vec3> = reader
            .read_positions()
            .context("a primitive has no positions")?
            .map(|p| transform.transform_point3(p.into()))
            .collect();
        let n = positions.len();
        let mut indices: Vec<u32> = match reader.read_indices() {
            Some(indices) => indices.into_u32().collect(),
            None => (0..n as u32).collect(),
        };
        if linear.determinant() < 0.0 {
            indices
                .as_chunks_mut::<3>()
                .0
                .iter_mut()
                .for_each(|t| t.swap(1, 2));
        }
        if indices.iter().any(|&i| i as usize >= n) {
            bail!("a primitive indexes vertices it does not have");
        }
        let normals = match reader.read_normals() {
            Some(normals) => normals
                .map(|v| (normal_matrix * Vec3::from(v)).normalize_or(Vec3::Y))
                .collect(),
            None => face_normals(&positions, &indices),
        };
        let uvs = match reader.read_tex_coords(0) {
            Some(uvs) => uvs.into_f32().collect(),
            None => vec![[0.0; 2]; n],
        };
        let colors = match reader.read_colors(0) {
            Some(colors) => colors.into_rgba_f32().collect(),
            None => vec![[1.0; 4]; n],
        };
        let joints = reader
            .read_joints(0)
            .map(|j| j.into_u16().collect())
            .unwrap_or_default();
        let weights = reader
            .read_weights(0)
            .map(|w| w.into_f32().collect())
            .unwrap_or_default();
        let morphs = reader
            .read_morph_targets()
            .map(|(positions, _, _)| match positions {
                Some(offsets) => offsets.map(|v| linear * Vec3::from(v)).collect(),
                None => vec![Vec3::ZERO; n],
            })
            .collect();
        let material = self.material(&primitive.material());
        Ok(Some(RawPrimitive {
            positions,
            normals,
            uvs,
            colors,
            indices,
            joints,
            weights,
            morphs,
            material,
        }))
    }

    fn material(&self, source: &gltf::Material<'_>) -> Material {
        let name = source.name().unwrap_or_default().to_owned();
        let shading = shading_from_name(&name);
        let pbr = source.pbr_metallic_roughness();
        let texture = |index: usize, srgb: bool| {
            let mut texture = self.textures[index].clone();
            texture.srgb = srgb;
            Some(Arc::new(texture))
        };
        let strength = source.emissive_strength().unwrap_or(1.0);
        Material {
            shading,
            base_color: pbr.base_color_factor(),
            metallic: pbr.metallic_factor(),
            roughness: pbr.roughness_factor(),
            emissive: source.emissive_factor().map(|c| c * strength),
            surface: None,
            base_texture: pbr
                .base_color_texture()
                .and_then(|t| texture(t.texture().source().index(), true)),
            normal_texture: source
                .normal_texture()
                .and_then(|t| texture(t.texture().source().index(), false)),
            orm_texture: pbr
                .metallic_roughness_texture()
                .and_then(|t| texture(t.texture().source().index(), false)),
            alpha_cutoff: match source.alpha_mode() {
                gltf::material::AlphaMode::Opaque => 0.0,
                gltf::material::AlphaMode::Mask => source.alpha_cutoff().unwrap_or(0.5),
                // The renderer has no sorted transparency for characters.
                gltf::material::AlphaMode::Blend => 0.5,
            },
            double_sided: source.double_sided(),
            outline: match shading {
                Shading::Crystal | Shading::Emissive => 0.0,
                _ => OUTLINE_WIDTH,
            },
            weathering: 0.0,
            name,
        }
    }
}

/// Default ink line of characters, scaled per vertex by the alpha of the vertex colour.
const OUTLINE_WIDTH: f32 = 0.0035;

fn shading_from_name(name: &str) -> Shading {
    match name.split('_').next().unwrap_or_default() {
        "skin" => Shading::Skin,
        "face" => Shading::Face,
        "hair" => Shading::Hair,
        "cloth" => Shading::Cloth,
        "metal" => Shading::Metal,
        "crystal" => Shading::Crystal,
        "emissive" => Shading::Emissive,
        // "stone" and anything unknown: plain physically based surface.
        _ => Shading::Environment,
    }
}

fn decode_image(image: gltf::image::Data) -> Result<Texture> {
    use gltf::image::Format;
    let pixels = &image.pixels;
    let rgba = match image.format {
        Format::R8 => pixels.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        Format::R8G8 => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], 0, 255])
            .collect(),
        Format::R8G8B8 => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        Format::R8G8B8A8 => image.pixels,
        // glTF stores sixteen bit images in native order after decoding; keep the high byte.
        Format::R16G16B16 => pixels
            .as_chunks::<6>()
            .0
            .iter()
            .flat_map(|p| [high(p, 0), high(p, 1), high(p, 2), 255])
            .collect(),
        Format::R16G16B16A16 => pixels
            .as_chunks::<8>()
            .0
            .iter()
            .flat_map(|p| [high(p, 0), high(p, 1), high(p, 2), high(p, 3)])
            .collect(),
        other => bail!("unsupported texture format {other:?}"),
    };
    Ok(Texture {
        width: image.width,
        height: image.height,
        rgba,
        srgb: true,
    })
}

fn high(pixel: &[u8], channel: usize) -> u8 {
    (u16::from_ne_bytes([pixel[channel * 2], pixel[channel * 2 + 1]]) >> 8) as u8
}

struct JointBuilder {
    inverse_bind: HashMap<usize, Mat4>,
    joints: Vec<Joint>,
    joint_of_node: HashMap<usize, usize>,
}

impl JointBuilder {
    /// `prefix` accumulates the transforms of nodes that are not joints (armature objects).
    fn visit(&mut self, node: &gltf::Node<'_>, parent: Option<usize>, prefix: Mat4) -> Result<()> {
        let local = prefix * Mat4::from_cols_array_2d(&node.transform().matrix());
        let Some(&inverse_bind) = self.inverse_bind.get(&node.index()) else {
            for child in node.children() {
                self.visit(&child, parent, local)?;
            }
            return Ok(());
        };
        let (scale, rotation, translation) = local.to_scale_rotation_translation();
        let name = node.name().context("a joint has no name")?.to_owned();
        if (scale - Vec3::ONE).abs().max_element() > 0.01 {
            bail!("joint {name:?} is scaled by {scale}; apply the scale before exporting");
        }
        let index = self.joints.len();
        self.joints.push(Joint {
            name,
            parent,
            translation,
            rotation: rotation.normalize(),
            inverse_bind: inverse_bind * Mat4::from_quat(FILE_TO_ENGINE.inverse()),
        });
        self.joint_of_node.insert(node.index(), index);
        for child in node.children() {
            self.visit(&child, Some(index), Mat4::IDENTITY)?;
        }
        Ok(())
    }
}

/// Exporters store morph target names in the `targetNames` extra of the mesh.
fn target_names(mesh: &gltf::Mesh<'_>) -> Vec<String> {
    let Some(extras) = mesh.extras() else {
        return Vec::new();
    };
    let value: serde_json::Value = serde_json::from_str(extras.get()).unwrap_or_default();
    let names = value["targetNames"].as_array().into_iter().flatten();
    names
        .map(|n| n.as_str().unwrap_or_default().to_owned())
        .collect()
}

struct RawPrimitive {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    morphs: Vec<Vec<Vec3>>,
    material: Material,
}

impl RawPrimitive {
    fn into_skinned(self, joint_map: &[u16], names: &[String], skeleton: &Skeleton) -> SkinnedPart {
        let vertices = (0..self.positions.len())
            .map(|i| {
                let source = self.joints.get(i).copied().unwrap_or_default();
                let mut weights = self.weights.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]);
                let mut joints = [0u16; 4];
                for (slot, &j) in source.iter().enumerate() {
                    match joint_map.get(j as usize) {
                        Some(&joint) if (joint as usize) < skeleton.joint_count() => {
                            joints[slot] = joint
                        }
                        _ => weights[slot] = 0.0,
                    }
                }
                let sum: f32 = weights.iter().sum();
                let weights = if sum > 1e-6 {
                    weights.map(|w| w / sum)
                } else {
                    [1.0, 0.0, 0.0, 0.0]
                };
                SkinnedVertex {
                    position: self.positions[i].into(),
                    normal: self.normals[i].into(),
                    smooth_normal: self.normals[i].into(),
                    uv: self.uvs[i],
                    color: self.colors[i],
                    joints,
                    weights,
                }
            })
            .collect();
        let name_of = |i: usize| names.get(i).cloned().unwrap_or_default();
        let morphs = self
            .morphs
            .into_iter()
            .enumerate()
            .map(|(i, offsets)| (name_of(i), offsets))
            .collect();
        SkinnedPart {
            mesh: MeshPart {
                vertices,
                indices: self.indices,
                material: self.material,
            },
            morphs,
        }
    }

    fn into_rigid(self) -> MeshPart<Vertex> {
        let vertices = (0..self.positions.len())
            .map(|i| Vertex {
                position: self.positions[i].into(),
                normal: self.normals[i].into(),
                uv: self.uvs[i],
                color: self.colors[i],
            })
            .collect();
        MeshPart {
            vertices,
            indices: self.indices,
            material: self.material,
        }
    }
}

fn face_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| positions[i as usize]);
        let normal = (b - a).cross(c - a);
        t.iter().for_each(|&i| normals[i as usize] += normal);
    }
    normals
        .into_iter()
        .map(|n| n.normalize_or(Vec3::Y))
        .collect()
}

/// Averages normals over all vertices that share a position, across every part of the model.
fn smooth_normals(parts: &mut [SkinnedPart]) {
    let key = |p: [f32; 3]| p.map(|v| (v * 20_000.0).round() as i32);
    let mut sums: HashMap<[i32; 3], Vec3> = HashMap::new();
    for v in parts.iter().flat_map(|p| &p.mesh.vertices) {
        *sums.entry(key(v.position)).or_default() += Vec3::from(v.normal);
    }
    for v in parts.iter_mut().flat_map(|p| &mut p.mesh.vertices) {
        // Opposite faces of a card cancel out: keep the original normal there.
        let sum = sums[&key(v.position)];
        v.smooth_normal = if sum.length() > 0.2 {
            sum.normalize().into()
        } else {
            v.normal
        };
    }
}
