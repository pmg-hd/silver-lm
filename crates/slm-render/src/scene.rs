//! Uploaded models, instance data and the per-frame draw lists.

use std::collections::HashMap;
use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, UVec4, Vec3, Vec4};
use rayon::prelude::*;
use slm_core::material::{Material, Shading};
use slm_core::mesh::{ModelData, SkinnedModelData, Vertex};
use slm_core::scene::{ModelId, SceneFrame, StaticScene};
use slm_core::view::Fx;

use crate::culling::{Frustum, LightVolume};
use crate::frame::Camera;
use crate::geometry::Geometry;
use crate::gpu::Gpu;
use crate::lod::{self, Level};
use crate::material::{MaterialId, Materials, shading_index};
use crate::passes::mesh::MeshPass;

/// `shading_index` of leaves.
pub const FOLIAGE: u32 = 8;

/// Everything besides the pass that selects a mesh pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DrawFlags(u16);

impl DrawFlags {
    pub const SKINNED: u16 = 1 << 4;
    pub const DOUBLE_SIDED: u16 = 1 << 5;
    /// The depth pass must run a fragment shader that can discard.
    pub const DISCARD: u16 = 1 << 6;
    pub const GHOST: u16 = 1 << 7;
    pub const OUTLINE: u16 = 1 << 8;

    fn new(shading: Shading) -> Self {
        Self(shading_index(shading) as u16)
    }

    pub fn shading(self) -> u32 {
        (self.0 & 15) as u32
    }

    pub fn has(self, bit: u16) -> bool {
        self.0 & bit != 0
    }

    pub fn with(self, bit: u16) -> Self {
        Self(self.0 | bit)
    }

    pub fn without(self, bits: u16) -> Self {
        Self(self.0 & !bits)
    }

    /// Mirrored placements reverse the winding, so culling one side would remove the wrong one.
    fn mirrored(self, mirrored: bool) -> Self {
        if mirrored {
            self.with(Self::DOUBLE_SIDED)
        } else {
            self
        }
    }

    /// Same flags with the plain environment shading, for passes that do not shade.
    pub fn unshaded(self) -> Self {
        Self(self.0 & !15)
    }
}

/// One material of a model.
#[derive(Clone, Copy)]
pub struct Part {
    pub material: MaterialId,
    pub flags: DrawFlags,
    pub outlined: bool,
}

/// Indices of one level of detail; `parts` are consecutive slices of `all`.
struct Lod {
    /// Size in model space of the detail this level lost.
    cell: f32,
    base_vertex: i32,
    all: Range<u32>,
    parts: Vec<(u32, Range<u32>)>,
}

/// Parts that share one draw call in the passes without shading.
struct Group {
    flags: DrawFlags,
    lods: Vec<Lod>,
    center: Vec3,
    radius: f32,
}

impl Group {
    /// Coarsest level whose lost detail stays under `error` metres in model space.
    fn level(&self, error: f32) -> usize {
        self.lods.iter().rposition(|l| l.cell <= error).unwrap_or(0)
    }
}

pub struct Model {
    groups: Range<usize>,
    pub joint_count: usize,
    center: Vec3,
    radius: f32,
    /// Bind-pose centre of the `Face` parts, w = 1 when there is one.
    face_center: Vec4,
}

/// Rows of an affine matrix: `world = vec4(p, 1) * m` in WGSL.
type Rows = [Vec4; 3];

fn rows(m: &Mat4) -> Rows {
    [m.row(0), m.row(1), m.row(2)]
}

/// Mirrors `struct Instance` in `mesh.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Instance {
    model: Rows,
    prev_model: Rows,
    /// wetness, dissolve, ghost, glow.
    fx: Vec4,
    /// rgb = flash, w = near fade.
    flash: Vec4,
    /// xyz = world forward of the head, w = per-instance random value.
    face_forward: Vec4,
    face_center: Vec4,
    /// First matrix of the current and the previous palette; z = 1 for anything that can move,
    /// whose textures must be projected in model space; w = bits of the share of hero light.
    palette: UVec4,
}

impl Instance {
    fn new(model: Rows, prev_model: Rows, fx: &Fx, seed: f32) -> Self {
        Self {
            model,
            prev_model,
            fx: Vec4::new(fx.wetness, fx.dissolve, fx.ghost, fx.glow),
            flash: Vec4::new(fx.flash[0], fx.flash[1], fx.flash[2], fx.near_fade),
            face_forward: Vec3::NEG_Z.extend(seed),
            face_center: Vec4::ZERO,
            palette: UVec4::new(0, 0, 0, fx.hero.to_bits()),
        }
    }
}

/// One instanced draw call.
#[derive(Clone, Copy, Debug)]
pub struct Draw {
    pub flags: DrawFlags,
    pub material: MaterialId,
    pub base_vertex: i32,
    pub first_index: u32,
    pub index_count: u32,
    /// Range inside the instance id stream.
    pub first: u32,
    pub count: u32,
    /// Distance to the camera, for front-to-back depth passes.
    distance: f32,
}

/// Draw calls of one frame.
#[derive(Default)]
pub struct DrawLists {
    /// Instance ids referenced by every list below.
    pub ids: Vec<u32>,
    /// Solid geometry seen by the camera, sorted front to back.
    pub depth: Vec<Draw>,
    /// The same draws sorted by pipeline and material.
    pub opaque: Vec<Draw>,
    /// Translucent aether holograms.
    pub ghosts: Vec<Draw>,
    pub shadows: Vec<Vec<Draw>>,
}

struct StaticGroup {
    group: u32,
    mirrored: bool,
    first_instance: u32,
    /// World-space bounding sphere and largest scale of every placement.
    places: Vec<(Vec4, f32)>,
}

/// Error of simplified casters in shadow texels; the soft filter is wider than that.
const CASTER_DETAIL: f32 = 2.0;

/// Volume of a shadow cascade that is redrawn this frame.
#[derive(Clone, Copy, Debug)]
pub struct Caster {
    pub volume: LightVolume,
    /// World size of one shadow texel.
    pub texel: f32,
    /// Finer cascade: whatever only casts shadows inside it is not needed here.
    pub inner: Option<LightVolume>,
}

impl Caster {
    fn needs(&self, center: Vec3, radius: f32) -> bool {
        self.volume.intersects_sphere(center, radius)
            && self.inner.is_none_or(|v| !v.owns_shadow_of(center, radius))
    }
}

struct Dynamic {
    model: u32,
    mirrored: bool,
    instance: u32,
    center: Vec3,
    radius: f32,
    scale: f32,
    fx: Fx,
}

pub struct Scene {
    pub layout: wgpu::BindGroupLayout,
    pub models: Vec<Model>,
    pub parts: Vec<Part>,
    groups: Vec<Group>,
    static_groups: Vec<StaticGroup>,
    static_instances: Vec<Instance>,
    dynamics: Vec<Dynamic>,
    /// Dynamic part of the instance buffer, rebuilt every frame.
    instances: Vec<Instance>,
    palettes: Vec<Rows>,
    previous_rigid: HashMap<(u32, u32), Mat4>,
    previous_palettes: HashMap<u64, Vec<Rows>>,
    instance_buffer: wgpu::Buffer,
    palette_buffer: wgpu::Buffer,
    id_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    pub lists: DrawLists,
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    usage: wgpu::BufferUsages,
    size: u64,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size.next_multiple_of(256),
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    instances: &wgpu::Buffer,
    palettes: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("instances"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: instances.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: palettes.as_entire_binding(),
            },
        ],
    })
}

fn sphere(points: impl Iterator<Item = [f32; 3]> + Clone) -> (Vec3, f32) {
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in points.clone().map(Vec3::from) {
        min = min.min(p);
        max = max.max(p);
    }
    if min.x > max.x {
        return (Vec3::ZERO, 0.0);
    }
    let center = (min + max) * 0.5;
    (
        center,
        points
            .map(|p| Vec3::from(p).distance(center))
            .fold(0.0, f32::max),
    )
}

fn largest_scale(m: &Mat4) -> f32 {
    m.x_axis
        .length()
        .max(m.y_axis.length())
        .max(m.z_axis.length())
}

fn world_sphere(m: &Mat4, center: Vec3, radius: f32) -> Vec4 {
    m.transform_point3(center).extend(radius * largest_scale(m))
}

/// Splits the drawable parts of a model into groups: `(depth flags, part indices)`.
///
/// Alpha tested parts read their own texture in every pass and stay alone.
fn partition(materials: &[&Material], skinned: bool) -> Vec<(DrawFlags, Vec<usize>)> {
    let mut groups: Vec<(DrawFlags, Vec<usize>)> = Vec::new();
    for (i, material) in materials.iter().enumerate() {
        let flags = MeshPass::Depth.normalise(part_flags(material, skinned));
        let known = groups
            .iter_mut()
            .find(|(f, _)| *f == flags && !flags.has(DrawFlags::DISCARD));
        match known {
            Some((_, parts)) => parts.push(i),
            None => groups.push((flags, vec![i])),
        }
    }
    groups
}

/// Rigid model split into groups, each with its levels of detail. Slow part of loading a model.
struct Prepared {
    groups: Vec<(DrawFlags, Vec<usize>, Vec<Level<Vertex>>)>,
    parts: Vec<usize>,
}

fn prepare(model: &ModelData) -> Prepared {
    let parts: Vec<usize> = (0..model.parts.len())
        .filter(|&i| !model.parts[i].indices.is_empty())
        .collect();
    let materials: Vec<&Material> = parts.iter().map(|&i| &model.parts[i].material).collect();
    let groups = partition(&materials, false)
        .into_iter()
        .map(|(flags, members)| {
            let meshes: Vec<_> = members.iter().map(|&m| &model.parts[parts[m]]).collect();
            // Leaves are loose cards: merging their vertices would dissolve the canopy.
            let leaves = flags.shading() == FOLIAGE || flags.has(DrawFlags::DISCARD);
            let radius = if leaves { 0.0 } else { model.bounds().1 };
            (flags, members, lod::rigid(&meshes, radius))
        })
        .collect();
    Prepared { groups, parts }
}

fn part_flags(material: &Material, skinned: bool) -> DrawFlags {
    let mut flags = DrawFlags::new(material.shading);
    if skinned {
        flags = flags.with(DrawFlags::SKINNED);
    }
    if material.double_sided || material.shading == Shading::Foliage {
        flags = flags.with(DrawFlags::DOUBLE_SIDED);
    }
    if material.alpha_cutoff > 0.0 {
        flags = flags.with(DrawFlags::DISCARD);
    }
    flags
}

impl Scene {
    pub fn new(gpu: &Gpu) -> Self {
        use wgpu::BufferUsages as U;
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("instances"),
                entries: &[storage(0), storage(1)],
            });
        let instance_buffer = buffer(&gpu.device, "instances", U::STORAGE, 64 << 10);
        let palette_buffer = buffer(&gpu.device, "palettes", U::STORAGE, 64 << 10);
        let id_buffer = buffer(&gpu.device, "instance ids", U::VERTEX, 64 << 10);
        let bind_group = bind(&gpu.device, &layout, &instance_buffer, &palette_buffer);
        Self {
            layout,
            models: Vec::new(),
            parts: Vec::new(),
            groups: Vec::new(),
            static_groups: Vec::new(),
            static_instances: Vec::new(),
            dynamics: Vec::new(),
            instances: Vec::new(),
            palettes: Vec::new(),
            previous_rigid: HashMap::new(),
            previous_palettes: HashMap::new(),
            instance_buffer,
            palette_buffer,
            id_buffer,
            bind_group,
            lists: DrawLists::default(),
        }
    }

    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    pub fn ids(&self) -> wgpu::BufferSlice<'_> {
        self.id_buffer.slice(..)
    }

    pub fn add_model(
        &mut self,
        gpu: &Gpu,
        geometry: &mut Geometry,
        materials: &mut Materials,
        model: &ModelData,
    ) -> ModelId {
        self.add_prepared(gpu, geometry, materials, model, prepare(model))
    }

    fn add_prepared(
        &mut self,
        gpu: &Gpu,
        geometry: &mut Geometry,
        materials: &mut Materials,
        model: &ModelData,
        prepared: Prepared,
    ) -> ModelId {
        let first_part = self.parts.len();
        for &i in &prepared.parts {
            let material = &model.parts[i].material;
            self.parts.push(Part {
                material: materials.add(gpu, material),
                flags: part_flags(material, false),
                outlined: false,
            });
        }
        let first_group = self.groups.len();
        for (flags, members, levels) in prepared.groups {
            let lods = levels
                .iter()
                .map(|level| {
                    let base = geometry.add_rigid(gpu, &level.vertices);
                    upload_level(gpu, geometry, level, base, first_part, &members)
                })
                .collect();
            self.push_group(flags, lods, levels[0].vertices.iter().map(|v| v.position));
        }
        let (center, radius) = model.bounds();
        self.push_model(Model {
            groups: first_group..self.groups.len(),
            joint_count: 0,
            center,
            radius,
            face_center: Vec4::ZERO,
        })
    }

    pub fn add_skinned_model(
        &mut self,
        gpu: &Gpu,
        geometry: &mut Geometry,
        materials: &mut Materials,
        model: &SkinnedModelData,
    ) -> ModelId {
        let first_part = self.parts.len();
        let first_group = self.groups.len();
        let parts: Vec<_> = model
            .parts
            .iter()
            .filter(|p| !p.indices.is_empty())
            .collect();
        for part in &parts {
            self.parts.push(Part {
                material: materials.add(gpu, &part.material),
                flags: part_flags(&part.material, true),
                outlined: part.material.outline > 0.0,
            });
        }
        let positions = || {
            parts
                .iter()
                .flat_map(|p| p.vertices.iter().map(|v| v.position))
        };
        let (center, radius) = sphere(positions());
        let described: Vec<&Material> = parts.iter().map(|p| &p.material).collect();
        for (flags, members) in partition(&described, true) {
            let meshes: Vec<_> = members.iter().map(|&m| parts[m]).collect();
            let levels = lod::skinned(
                &meshes,
                if flags.has(DrawFlags::DISCARD) {
                    0.0
                } else {
                    radius
                },
            );
            let lods = levels
                .iter()
                .map(|level| {
                    let all: Vec<u32> = level.indices.concat();
                    let base = geometry.add_skinned(gpu, &level.vertices, &all);
                    upload_level(gpu, geometry, level, base, first_part, &members)
                })
                .collect();
            self.push_group(flags, lods, levels[0].vertices.iter().map(|v| v.position));
        }
        let faces = parts.iter().filter(|p| p.material.shading == Shading::Face);
        let (face, face_radius) = sphere(faces.flat_map(|p| p.vertices.iter().map(|v| v.position)));
        self.push_model(Model {
            groups: first_group..self.groups.len(),
            joint_count: model.joint_count,
            center,
            radius,
            face_center: face.extend(if face_radius > 0.0 { 1.0 } else { 0.0 }),
        })
    }

    fn push_group(
        &mut self,
        flags: DrawFlags,
        lods: Vec<Lod>,
        positions: impl Iterator<Item = [f32; 3]> + Clone,
    ) {
        let (center, radius) = sphere(positions);
        self.groups.push(Group {
            flags,
            lods,
            center,
            radius,
        });
    }

    fn push_model(&mut self, model: Model) -> ModelId {
        self.models.push(model);
        ModelId(self.models.len() as u32 - 1)
    }

    /// Replaces the static placements. Models of a previous level stay uploaded but unused.
    pub fn load_static(
        &mut self,
        gpu: &Gpu,
        geometry: &mut Geometry,
        materials: &mut Materials,
        scene: &StaticScene,
    ) {
        self.static_groups.clear();
        self.static_instances.clear();
        let prepared: Vec<Prepared> = scene.models.par_iter().map(|(m, _)| prepare(m)).collect();
        for ((model, placements), prepared) in scene.models.iter().zip(prepared) {
            if placements.is_empty() {
                continue;
            }
            let id = self.add_prepared(gpu, geometry, materials, model, prepared);
            let first_instance = self.static_instances.len() as u32;
            for (i, m) in placements.iter().enumerate() {
                let r = rows(m);
                let seed = (i as f32 * 0.618_034 + id.0 as f32 * 0.317).fract();
                self.static_instances.push(Instance::new(
                    r,
                    r,
                    &Fx {
                        near_fade: 0.0,
                        ..Fx::default()
                    },
                    seed,
                ));
            }
            let mirrored = placements.iter().any(|m| m.determinant() < 0.0);
            for index in self.models[id.0 as usize].groups.clone() {
                let Group { center, radius, .. } = self.groups[index];
                let places = placements
                    .iter()
                    .map(|m| (world_sphere(m, center, radius), largest_scale(m)))
                    .collect();
                self.static_groups.push(StaticGroup {
                    group: index as u32,
                    mirrored,
                    first_instance,
                    places,
                });
            }
        }
    }

    /// Collects this frame's instances and uploads them.
    pub fn update(&mut self, gpu: &Gpu, frame: &SceneFrame) {
        self.dynamics.clear();
        self.instances.clear();
        self.palettes.clear();
        let static_count = self.static_instances.len() as u32;

        let mut ordinals: HashMap<u32, u32> = HashMap::new();
        let mut rigid_now = HashMap::with_capacity(frame.rigid.len());
        for item in &frame.rigid {
            let id = item.model.0;
            let Some(model) = self.models.get(id as usize) else {
                continue;
            };
            // Rigid instances carry no key: the n-th instance of a model is assumed to be the
            // same object as last frame unless it jumped.
            let ordinal = ordinals.entry(id).or_default();
            let key = (id, *ordinal);
            *ordinal += 1;
            let previous = self
                .previous_rigid
                .get(&key)
                .filter(|p| p.w_axis.distance(item.transform.w_axis) < 3.0)
                .unwrap_or(&item.transform);
            let seed = (key.1 as f32 * 0.618_034 + id as f32 * 0.317).fract();
            let bounds = world_sphere(&item.transform, model.center, model.radius);
            self.dynamics.push(Dynamic {
                model: id,
                mirrored: item.transform.determinant() < 0.0,
                instance: static_count + self.instances.len() as u32,
                center: bounds.truncate(),
                radius: bounds.w,
                scale: largest_scale(&item.transform),
                fx: item.fx,
            });
            let mut instance = Instance::new(rows(&item.transform), rows(previous), &item.fx, seed);
            instance.palette.z = 1;
            self.instances.push(instance);
            rigid_now.insert(key, item.transform);
        }
        self.previous_rigid = rigid_now;

        let mut palettes_now = HashMap::with_capacity(frame.skinned.len());
        for item in &frame.skinned {
            let Some(model) = self.models.get(item.model.0 as usize) else {
                continue;
            };
            if item.palette.len() < model.joint_count.max(1) {
                log::error!(
                    "skinned instance {} has {} matrices, its model needs {}",
                    item.key,
                    item.palette.len(),
                    model.joint_count
                );
                continue;
            }
            let palette: Vec<Rows> = item.palette.iter().map(rows).collect();
            let current = self.palettes.len() as u32;
            self.palettes.extend_from_slice(&palette);
            let previous = match self.previous_palettes.get(&item.key) {
                Some(old) if old.len() == palette.len() => {
                    self.palettes.extend_from_slice(old);
                    current + palette.len() as u32
                }
                _ => current,
            };
            self.dynamics.push(Dynamic {
                model: item.model.0,
                mirrored: false,
                instance: static_count + self.instances.len() as u32,
                center: item.center,
                radius: item.radius,
                scale: 1.0,
                fx: item.fx,
            });
            let identity = rows(&Mat4::IDENTITY);
            let mut instance =
                Instance::new(identity, identity, &item.fx, (item.key % 97) as f32 / 97.0);
            instance.face_forward = item
                .face_forward
                .normalize_or(Vec3::NEG_Z)
                .extend(instance.face_forward.w);
            instance.face_center = model.face_center;
            instance.palette = UVec4::new(current, previous, 1, item.fx.hero.to_bits());
            self.instances.push(instance);
            palettes_now.insert(item.key, palette);
        }
        self.previous_palettes = palettes_now;
        self.upload(gpu);
    }

    fn upload(&mut self, gpu: &Gpu) {
        use wgpu::BufferUsages as U;
        let stride = size_of::<Instance>() as u64;
        let instance_bytes = (self.static_instances.len() + self.instances.len()) as u64 * stride;
        let palette_bytes = self.palettes.len() as u64 * size_of::<Rows>() as u64;
        let mut rebind = false;
        if instance_bytes > self.instance_buffer.size() {
            self.instance_buffer =
                buffer(&gpu.device, "instances", U::STORAGE, instance_bytes * 3 / 2);
            rebind = true;
        }
        if palette_bytes > self.palette_buffer.size() {
            self.palette_buffer =
                buffer(&gpu.device, "palettes", U::STORAGE, palette_bytes * 3 / 2);
            rebind = true;
        }
        if rebind {
            self.bind_group = bind(
                &gpu.device,
                &self.layout,
                &self.instance_buffer,
                &self.palette_buffer,
            );
            self.upload_static(gpu);
        }
        let offset = self.static_instances.len() as u64 * stride;
        gpu.queue.write_buffer(
            &self.instance_buffer,
            offset,
            bytemuck::cast_slice(&self.instances),
        );
        gpu.queue.write_buffer(
            &self.palette_buffer,
            0,
            bytemuck::cast_slice(&self.palettes),
        );
    }

    /// Static instances live at the start of the buffer and are only written when they change.
    pub fn upload_static(&mut self, gpu: &Gpu) {
        let bytes: &[u8] = bytemuck::cast_slice(&self.static_instances);
        if bytes.len() as u64 > self.instance_buffer.size() {
            let size = bytes.len() as u64 + (64 << 10);
            self.instance_buffer =
                buffer(&gpu.device, "instances", wgpu::BufferUsages::STORAGE, size);
            self.bind_group = bind(
                &gpu.device,
                &self.layout,
                &self.instance_buffer,
                &self.palette_buffer,
            );
        }
        gpu.queue.write_buffer(&self.instance_buffer, 0, bytes);
    }

    /// Culls every instance against the camera and the shadow cascades and builds the lists.
    ///
    /// `pixels` is the size in pixels of one metre at one metre distance. `detail` is the error in
    /// pixels a level of detail may have. `cascades` holds `None` for cascades that keep their
    /// contents this frame.
    pub fn cull(
        &mut self,
        gpu: &Gpu,
        camera: &Camera,
        pixels: f32,
        detail: f32,
        cascades: &[Option<Caster>],
        outlines: bool,
    ) {
        let frustum = Frustum::from_view_proj(&camera.view_proj());
        let lists = &mut self.lists;
        lists.ids.clear();
        lists.depth.clear();
        lists.opaque.clear();
        lists.ghosts.clear();
        lists.shadows.resize_with(cascades.len(), Vec::new);
        lists.shadows.iter_mut().for_each(Vec::clear);
        let parts = &self.parts;
        let camera_level = |group: &Group, distance: f32, scale: f32| {
            // Haze washes out the contrast of whatever is hundreds of metres away.
            let distance = distance.max(0.0) * (1.0 + distance.max(0.0) / 400.0);
            group.level(distance * detail / (pixels * scale.max(1e-3)))
        };

        // Level of detail of every placement, `u8::MAX` when it is culled.
        let mut levels: Vec<u8> = Vec::new();
        for item in &self.static_groups {
            let group = &self.groups[item.group as usize];
            let first_part = group.lods[0].parts[0].0 as usize;
            let flags = group.flags.mirrored(item.mirrored);
            let runs = |levels: &[u8], ids: &mut Vec<u32>, emit: &mut dyn FnMut(&Lod, Draw)| {
                for (index, lod) in group.lods.iter().enumerate() {
                    let first = ids.len() as u32;
                    let mut distance = f32::MAX;
                    for (i, &level) in levels.iter().enumerate() {
                        if level as usize == index {
                            ids.push(item.first_instance + i as u32);
                            let sphere = item.places[i].0;
                            distance = distance
                                .min(sphere.truncate().distance(camera.position) - sphere.w);
                        }
                    }
                    let count = ids.len() as u32 - first;
                    if count > 0 && !lod.all.is_empty() {
                        emit(
                            lod,
                            lod.draw(flags, parts[first_part].material, first, count, distance),
                        );
                    }
                }
            };
            levels.clear();
            levels.extend(item.places.iter().map(|&(s, scale)| {
                let distance = s.truncate().distance(camera.position).max(0.1);
                let visible =
                    s.w * pixels > 0.8 * distance && frustum.intersects_sphere(s.truncate(), s.w);
                if visible {
                    camera_level(group, distance - s.w, scale) as u8
                } else {
                    u8::MAX
                }
            }));
            runs(&levels, &mut lists.ids, &mut |lod, draw| {
                lists.depth.push(draw);
                lists.opaque.extend(lod.shaded(&draw, parts, item.mirrored));
            });
            for (cascade, list) in cascades.iter().zip(&mut lists.shadows) {
                let Some(caster) = cascade else {
                    continue;
                };
                levels.clear();
                levels.extend(item.places.iter().map(|&(s, scale)| {
                    if s.w > caster.texel * 2.0 && caster.needs(s.truncate(), s.w) {
                        group.level(caster.texel * CASTER_DETAIL / scale.max(1e-3)) as u8
                    } else {
                        u8::MAX
                    }
                }));
                runs(&levels, &mut lists.ids, &mut |_, draw| list.push(draw));
            }
        }

        for item in &self.dynamics {
            let model = &self.models[item.model as usize];
            if item.fx.dissolve >= 1.0 {
                continue;
            }
            let first = lists.ids.len() as u32;
            lists.ids.push(item.instance);
            let distance = item.center.distance(camera.position);
            let ghost = item.fx.ghost > 0.001;
            let fades =
                item.fx.dissolve > 0.0 || (item.fx.near_fade > 0.0 && distance < item.radius + 1.0);
            let visible = frustum.intersects_sphere(item.center, item.radius);
            // Outline hulls of distant figures are thinner than a pixel.
            let outlined = outlines && item.radius * pixels > 24.0 * distance;
            for group in &self.groups[model.groups.clone()] {
                let mut flags = group.flags.mirrored(item.mirrored);
                if fades {
                    flags = flags.with(DrawFlags::DISCARD);
                }
                let material = parts[group.lods[0].parts[0].0 as usize].material;
                if visible {
                    let level = camera_level(group, distance - item.radius, item.scale);
                    let lod = &group.lods[level];
                    let draw = lod.draw(flags, material, first, 1, distance);
                    let shaded = lod.shaded(&draw, parts, item.mirrored);
                    if ghost {
                        lists.ghosts.extend(shaded.map(|d| Draw {
                            flags: d.flags.with(DrawFlags::GHOST),
                            ..d
                        }));
                    } else {
                        lists.depth.push(draw);
                        lists.opaque.extend(shaded);
                        if outlined {
                            for hull in lod.outlines(&draw, parts) {
                                lists.depth.push(hull);
                                lists.opaque.push(hull);
                            }
                        }
                    }
                }
                if ghost {
                    continue;
                }
                for (cascade, list) in cascades.iter().zip(&mut lists.shadows) {
                    if let Some(caster) = cascade
                        && caster.needs(item.center, item.radius)
                    {
                        let level =
                            group.level(caster.texel * CASTER_DETAIL / item.scale.max(1e-3));
                        list.push(group.lods[level].draw(flags, material, first, 1, distance));
                    }
                }
            }
        }

        lists
            .opaque
            .sort_by_key(|d| (d.flags, d.material, d.first_index));
        for list in &mut lists.shadows {
            list.sort_by_key(|d| (d.flags, d.first_index));
        }
        lists.depth.sort_by(|a, b| {
            let key = |d: &Draw| d.flags.has(DrawFlags::DISCARD);
            key(a).cmp(&key(b)).then(a.distance.total_cmp(&b.distance))
        });
        lists
            .ghosts
            .sort_by(|a, b| b.distance.total_cmp(&a.distance));

        let bytes: &[u8] = bytemuck::cast_slice(&lists.ids);
        if bytes.len() as u64 > self.id_buffer.size() {
            self.id_buffer = buffer(
                &gpu.device,
                "instance ids",
                wgpu::BufferUsages::VERTEX,
                bytes.len() as u64 * 3 / 2,
            );
        }
        gpu.queue.write_buffer(&self.id_buffer, 0, bytes);
    }
}

fn upload_level<V>(
    gpu: &Gpu,
    geometry: &mut Geometry,
    level: &Level<V>,
    base_vertex: i32,
    first_part: usize,
    members: &[usize],
) -> Lod {
    let all = geometry.add_indices(gpu, &level.indices.concat());
    let mut start = all.start;
    let parts = members
        .iter()
        .zip(&level.indices)
        .map(|(&member, list)| {
            let range = start..start + list.len() as u32;
            start = range.end;
            ((first_part + member) as u32, range)
        })
        .collect();
    Lod {
        cell: level.cell,
        base_vertex,
        all,
        parts,
    }
}

impl Lod {
    fn draw(
        &self,
        flags: DrawFlags,
        material: MaterialId,
        first: u32,
        count: u32,
        distance: f32,
    ) -> Draw {
        Draw {
            flags,
            material,
            base_vertex: self.base_vertex,
            first_index: self.all.start,
            index_count: self.all.end - self.all.start,
            first,
            count,
            distance,
        }
    }

    /// One draw per material with the same instances as `draw`.
    fn shaded<'a>(
        &'a self,
        draw: &Draw,
        parts: &'a [Part],
        mirrored: bool,
    ) -> impl Iterator<Item = Draw> + 'a {
        let draw = *draw;
        self.parts
            .iter()
            .filter(|(_, range)| !range.is_empty())
            .map(move |(part, range)| {
                let part = parts[*part as usize];
                let mut flags = part.flags.mirrored(mirrored);
                if draw.flags.has(DrawFlags::DISCARD) {
                    flags = flags.with(DrawFlags::DISCARD);
                }
                Draw {
                    flags,
                    material: part.material,
                    first_index: range.start,
                    index_count: range.end - range.start,
                    ..draw
                }
            })
    }

    fn outlines<'a>(&'a self, draw: &Draw, parts: &'a [Part]) -> impl Iterator<Item = Draw> + 'a {
        let ids = self
            .parts
            .iter()
            .map(|(part, _)| parts[*part as usize].outlined);
        let outlined: Vec<bool> = ids.collect();
        let shaded = self.shaded(draw, parts, false);
        // Empty parts are skipped by `shaded`; skip their flags as well.
        let filled = self
            .parts
            .iter()
            .zip(outlined)
            .filter(|((_, r), _)| !r.is_empty());
        shaded
            .zip(filled)
            .filter(|(_, (_, outlined))| *outlined)
            .map(|(d, _)| Draw {
                flags: d.flags.with(DrawFlags::OUTLINE),
                ..d
            })
    }
}
