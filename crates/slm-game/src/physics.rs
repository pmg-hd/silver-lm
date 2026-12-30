//! Collision world: static level geometry, moving solids and spatial queries.
//!
//! Characters are kinematic and never take part in the solver; they move with [`crate::motor`],
//! which is built on the queries below.

use glam::Vec3;
use rapier3d::math::Pose;
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::parry::shape::Shape as QueryShape;
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, Group, InteractionGroups, InteractionTestMode, PhysicsWorld,
    QueryFilter, Ray, RigidBodyBuilder, RigidBodyHandle,
};
use slm_core::events::SurfaceKind;
use slm_level::{DynamicId, Look, Shape, terrain};

/// Collision groups. Queries take a mask made of these.
pub mod group {
    use rapier3d::prelude::Group;

    /// Architecture and terrain.
    pub const STATIC: Group = Group::GROUP_1;
    /// Gate, crates and bridge slabs.
    pub const MOVING: Group = Group::GROUP_2;
    /// Aether curtains: they stop bodies, not the camera nor the grapple.
    pub const BARRIER: Group = Group::GROUP_3;
    /// Characters other than the one asking.
    pub const BODY: Group = Group::GROUP_4;

    /// Loose pieces. No query asks for them.
    pub const DEBRIS: Group = Group::GROUP_5;
    /// The part of Silver that shoves them.
    pub const SHINS: Group = Group::GROUP_6;

    /// What stops a walking character.
    pub const WALKABLE: Group = STATIC.union(MOVING).union(BARRIER);
    /// What blocks sight, the camera and the energy beam.
    pub const OPAQUE: Group = STATIC.union(MOVING);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColliderKind {
    Solid(Look),
    Terrain,
    /// Vertical skirt under the rim of the island.
    Rim,
    Dynamic(DynamicId),
    /// Anything owned by an entity (enemies, crates).
    Entity,
}

#[derive(Clone, Copy, Debug)]
pub struct ColliderInfo {
    pub kind: ColliderKind,
    pub surface: SurfaceKind,
    /// Flat and tall enough to run along.
    pub runnable: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub distance: f32,
    pub point: Vec3,
    /// Outward normal of the surface that was hit.
    pub normal: Vec3,
    pub collider: ColliderHandle,
}

/// Entry of `Physics::info` shared by everything loose.
const LOOSE: u128 = 0;
/// Depth of the skirt below the rim of the island.
const RIM_DEPTH: f32 = 7.0;

pub struct Physics {
    pub world: PhysicsWorld,
    /// Indexed by the collider's `user_data`.
    info: Vec<ColliderInfo>,
}

impl Physics {
    /// Builds colliders for every static solid and the terrain.
    pub fn new() -> Self {
        let mut physics = Self {
            world: PhysicsWorld::new(),
            info: vec![ColliderInfo {
                kind: ColliderKind::Entity,
                surface: SurfaceKind::Stone,
                runnable: false,
            }],
        };
        physics.world.integration_parameters.dt = crate::STEP;
        for solid in slm_level::layout().solids.iter() {
            // Crates can be destroyed, so the level state owns them.
            if solid.look == Look::Crate {
                continue;
            }
            let shape = match solid.shape {
                Shape::Box(h) => ColliderBuilder::cuboid(h.x, h.y, h.z),
                Shape::Cylinder(r, h) => ColliderBuilder::cylinder(h, r),
            };
            let runnable = matches!(solid.shape, Shape::Box(h) if h.y > 1.4)
                && matches!(solid.look, Look::Wall | Look::GlyphWall | Look::Facade);
            let info = ColliderInfo {
                kind: ColliderKind::Solid(solid.look),
                surface: solid.surface,
                runnable,
            };
            let pose = Pose::from_parts(solid.position, solid.rotation);
            physics.add(shape.position(pose), group::STATIC, info);
        }
        physics.add_terrain();
        physics.step();
        physics
    }

    fn add_terrain(&mut self) {
        for (vertices, indices) in [
            slm_level::road::mesh(),
            slm_level::aurelia::mesh(),
            slm_level::river::mesh(),
        ] {
            self.add(
                ColliderBuilder::trimesh(vertices, indices).expect("road mesh"),
                group::STATIC,
                ColliderInfo {
                    kind: ColliderKind::Terrain,
                    surface: SurfaceKind::Dirt,
                    runnable: false,
                },
            );
        }
        self.river_limits();
        let (vertices, indices) = terrain::mesh();
        let (skirt_vertices, skirt_indices) = skirt(&vertices, &indices);
        for (kind, vertices, indices) in [
            (ColliderKind::Terrain, vertices, indices),
            (ColliderKind::Rim, skirt_vertices, skirt_indices),
        ] {
            let shape = ColliderBuilder::trimesh(vertices, indices).expect("terrain mesh is valid");
            let info = ColliderInfo {
                kind,
                surface: SurfaceKind::Grass,
                runnable: false,
            };
            self.add(shape, group::STATIC, info);
        }
    }

    fn river_limits(&mut self) {
        use slm_level::river::{BED, HALF, NORTH, SOUTH};
        let stone = ColliderInfo {
            kind: ColliderKind::Rim,
            surface: SurfaceKind::Stone,
            runnable: false,
        };
        // Match the four openings of skyline::landing. Leave room to swim
        // across the river underneath the aqueduct.
        for i in 0..=4 {
            let z = SOUTH - i as f32 * 14.;
            let a = (z - 1.6).max(slm_level::road::SLUICE);
            let b = (z + 1.6).min(SOUTH);
            self.add(
                ColliderBuilder::cuboid(3.2, 12.5, (b - a) * 0.5)
                    .translation(Vec3::new(0., -21.65, (a + b) * 0.5)),
                group::STATIC,
                stone,
            );
        }
        // Backstops inside the steep banks catch leaps and fast dives.
        // The city closes the north end. Leave its streets and the deck clear.
        let z = (NORTH + SOUTH) * 0.5;
        for x in [-HALF, HALF] {
            self.add(
                ColliderBuilder::cuboid(0.2, 17., (SOUTH - NORTH) * 0.5)
                    .translation(Vec3::new(x, BED + 12., z)),
                group::BARRIER,
                stone,
            );
        }
        self.add(
            ColliderBuilder::cuboid(HALF, 10., 0.25)
                .translation(Vec3::new(0., BED + 3., SOUTH)),
            group::BARRIER,
            stone,
        );
    }

    pub fn add(
        &mut self,
        shape: ColliderBuilder,
        membership: Group,
        info: ColliderInfo,
    ) -> ColliderHandle {
        self.info.push(info);
        let groups = InteractionGroups::new(membership, Group::ALL, InteractionTestMode::And);
        let collider = shape
            .collision_groups(groups)
            .user_data(self.info.len() as u128 - 1)
            .build();
        self.world.insert_collider(collider, None)
    }

    /// Adds a body that takes part in the solver. It meets the groups in `touches`.
    pub fn add_body(
        &mut self,
        body: RigidBodyBuilder,
        shape: ColliderBuilder,
        membership: Group,
        touches: Group,
    ) -> RigidBodyHandle {
        let groups = InteractionGroups::new(membership, touches, InteractionTestMode::And);
        let shape = shape.collision_groups(groups).user_data(LOOSE);
        let (body, _) = self.world.insert(body, shape);
        body
    }

    pub fn remove(&mut self, handle: ColliderHandle) {
        self.world.remove_collider(handle);
    }

    /// What a body of the solver touches among the groups in `mask`.
    pub fn touching(&self, handle: ColliderHandle, mask: Group) -> Option<ColliderHandle> {
        self.world
            .contact_pairs_with(handle)
            .filter(|pair| pair.has_any_active_contact())
            .map(|pair| {
                if pair.collider1 == handle {
                    pair.collider2
                } else {
                    pair.collider1
                }
            })
            .find(|other| {
                // Pairs outlive a collider that was removed until the solver runs again.
                let collider = self.world.colliders.get(*other);
                collider.is_some_and(|c| c.collision_groups().memberships.intersects(mask))
            })
    }

    /// Runs the solver and refreshes the acceleration structure used by the queries.
    pub fn step(&mut self) {
        self.world.step();
    }

    /// Moves a collider; queries see it after the next [`Self::step`].
    pub fn place(&mut self, handle: ColliderHandle, pose: Pose) {
        if let Some(collider) = self.world.colliders.get_mut(handle) {
            collider.set_position(pose);
        }
    }

    pub fn set_enabled(&mut self, handle: ColliderHandle, enabled: bool) {
        if let Some(collider) = self.world.colliders.get_mut(handle)
            && collider.is_enabled() != enabled
        {
            collider.set_enabled(enabled);
        }
    }

    pub fn info(&self, handle: ColliderHandle) -> ColliderInfo {
        let known = self.world.colliders.get(handle);
        // A crate can break under her feet: what was hit in the last step may be gone.
        known.map_or(
            ColliderInfo {
                kind: ColliderKind::Entity,
                surface: SurfaceKind::Stone,
                runnable: false,
            },
            |c| self.info[c.user_data as usize],
        )
    }

    /// Material under a character standing at `point`; the terrain mixes grass and dirt.
    pub fn surface(&self, handle: ColliderHandle, point: Vec3) -> SurfaceKind {
        let info = self.info(handle);
        if info.kind != ColliderKind::Terrain {
            return info.surface;
        }
        if point.z <= slm_level::road::SLUICE {
            let track = if point.z < slm_level::road::END { slm_level::aurelia::trail(point.z) } else { slm_level::road::trail(point.z) };
            let path = (point.x - track).abs() < 3.;
            let yard = (point.z - slm_level::road::YARD.z).abs() < 16.;
            return if path || yard { SurfaceKind::Dirt } else { SurfaceKind::Grass };
        }
        let worn = terrain::FLATS
            .iter()
            .any(|&(x, z, radius, _)| (point.x - x).hypot(point.z - z) < radius * 0.55);
        if worn || terrain::path(point.x, point.z) > 0.5 {
            SurfaceKind::Dirt
        } else {
            SurfaceKind::Grass
        }
    }

    pub fn ray(&self, origin: Vec3, dir: Vec3, max: f32, mask: Group) -> Option<Hit> {
        let ray = Ray::new(origin, dir);
        let (collider, hit) = self
            .world
            .query_pipeline_with_filter(filter(mask))
            .cast_ray_and_get_normal(&ray, max, true)?;
        // Triangle meshes are thin shells: report the side the ray came from.
        let normal = if hit.normal.dot(dir) > 0.0 {
            -hit.normal
        } else {
            hit.normal
        };
        Some(Hit {
            distance: hit.time_of_impact,
            point: origin + dir * hit.time_of_impact,
            normal,
            collider,
        })
    }

    pub fn clear(&self, from: Vec3, to: Vec3, mask: Group) -> bool {
        let delta = to - from;
        let distance = delta.length();
        distance < 1e-4 || self.ray(from, delta / distance, distance, mask).is_none()
    }

    /// Sweeps `shape` from `center` along the unit vector `dir`, stopping `skin` metres before
    /// contact. Surfaces the shape is already leaving are ignored.
    pub fn sweep(
        &self,
        shape: &dyn QueryShape,
        center: Vec3,
        dir: Vec3,
        max: f32,
        skin: f32,
        mask: Group,
    ) -> Option<Hit> {
        let options = ShapeCastOptions {
            max_time_of_impact: max,
            target_distance: skin,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        let (collider, hit) = self
            .world
            .query_pipeline_with_filter(filter(mask))
            .cast_shape(&Pose::from_translation(center), dir, shape, options)?;
        let normal = hit.normal1.try_normalize()?;
        Some(Hit {
            distance: hit.time_of_impact,
            point: hit.witness1,
            normal,
            collider,
        })
    }

    pub fn overlaps(&self, shape: &dyn QueryShape, center: Vec3, mask: Group) -> bool {
        self.world
            .query_pipeline_with_filter(filter(mask))
            .intersect_shape(Pose::from_translation(center), shape)
            .next()
            .is_some()
    }

    /// Smallest translation found that takes `shape` out of everything it overlaps.
    pub fn depenetrate(&self, shape: &dyn QueryShape, center: Vec3, mask: Group) -> Vec3 {
        let queries = self.world.query_pipeline_with_filter(filter(mask));
        let mut correction = Vec3::ZERO;
        for _ in 0..4 {
            let pose = Pose::from_translation(center + correction);
            let mut push = Vec3::ZERO;
            for (_, collider) in queries.intersect_aabb_conservative(shape.compute_aabb(&pose)) {
                let relative = pose.inv_mul(collider.position());
                let contact = queries
                    .dispatcher
                    .contact(&relative, shape, collider.shape(), 0.0);
                if let Ok(Some(contact)) = contact
                    && contact.dist < -push.length()
                {
                    push = contact.normal1 * contact.dist;
                }
            }
            if push == Vec3::ZERO {
                break;
            }
            correction += push * 1.001;
        }
        correction
    }
}

impl Default for Physics {
    fn default() -> Self {
        Self::new()
    }
}

fn filter(mask: Group) -> QueryFilter<'static> {
    QueryFilter::from(InteractionGroups::new(
        Group::ALL,
        mask,
        InteractionTestMode::And,
    ))
}

/// Vertical walls hanging from the open edges of a mesh, so nobody can walk or fall under it and
/// the rim works as a ledge.
fn skirt(vertices: &[Vec3], indices: &[[u32; 3]]) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mut edges = std::collections::BTreeSet::new();
    for t in indices {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if !edges.remove(&(b, a)) {
                edges.insert((a, b));
            }
        }
    }
    let mut out = (Vec::new(), Vec::new());
    for (a, b) in edges {
        let (a, b) = (vertices[a as usize], vertices[b as usize]);
        let i = out.0.len() as u32;
        out.0
            .extend([a, b, b - Vec3::Y * RIM_DEPTH, a - Vec3::Y * RIM_DEPTH]);
        out.1.extend([[i, i + 2, i + 1], [i, i + 3, i + 2]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rapier3d::prelude::Ball;

    #[test]
    fn rays_find_floor_and_terrain() {
        let physics = Physics::new();
        let down = |x, y, z| physics.ray(Vec3::new(x, y, z), Vec3::NEG_Y, 50.0, group::WALKABLE);
        let floor = down(0.0, 3.0, -18.0).unwrap();
        assert!(floor.point.y.abs() < 1e-3 && floor.normal.y > 0.99);
        let ground = down(0.0, 9.0, -140.0).unwrap();
        assert!((ground.point.y - terrain::height(0.0, -140.0)).abs() < 0.05);
        assert_eq!(physics.info(ground.collider).kind, ColliderKind::Terrain);
        assert!(down(0.0, 3.0, -94.0).is_none(), "the chasm must be open");
    }

    #[test]
    fn depenetration_leaves_the_wall() {
        let physics = Physics::new();
        let ball = Ball::new(0.3);
        // Inside the east wall of the corridor by 20 cm.
        let start = Vec3::new(2.5, 1.5, 88.0);
        let out = start + physics.depenetrate(&ball, start, group::STATIC);
        assert!(
            out.x < 2.31 && !physics.overlaps(&Ball::new(0.29), out, group::STATIC),
            "{out}"
        );
    }
}
