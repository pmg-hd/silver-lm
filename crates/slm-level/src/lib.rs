//! Blockout of the prologue level, *The Temple of Dawn*.
//!
//! This crate is the single source of truth for **where things are**. `slm-game` turns it into
//! colliders, triggers and spawns; `slm-world` dresses the very same primitives with final art.
//! Walkable surfaces of the art must stay within 5 cm of these solids.
//!
//! The level runs along -Z. Sections, in order:
//! 1. **Sanctum** — Silver wakes in a stasis pod. Look, move, first obstacle.
//! 2. **Causeway** — broken bridge over the sky. Jump, slide, wall run, climb.
//! 3. **Chasm** — swing across with the energy grapple.
//! 4. **Garden** — shrine with the weapons, guardian duel, drones, Syndicate camp (stealth or
//!    open combat), lake with a sunken relic, a brawl in the forecourt, temple gate.
//! 5. **Temple** — the Dawn Warden and Soren Halberg.
//! 6. **Fracture** — the bridge collapses: every move learnt, at speed, up to the final vista.

pub mod metrics;
pub mod terrain;
pub mod road;
pub mod river;
pub mod aurelia;
pub mod canopy;

/// Z coordinates shared by the causeway, its lights and the two runners (bot and echo).
pub mod causeway {
    pub const TAKEOFF: f32 = -56.0;
    pub const LANDING: f32 = -65.0;
    pub const LEDGE: f32 = -72.0;
}

/// The Syndicate's loading yard. Both tent mouths feed the fight, leaving the path north clear.
pub mod forecourt {
    use super::terrain;
    use glam::{Vec2, Vec3};

    pub const MARK: Vec2 = Vec2::new(0.0, -173.5);
    pub const ENTRY: f32 = -168.0;
    pub const EXIT: f32 = -186.0;
    pub const WEST: [f32; 2] = [-11.0, -171.6];
    pub const EAST: [f32; 2] = [8.6, -177.2];
    pub const APPROACH: [[f32; 2]; 3] = [[-10.8, -170.6], [-10.2, -175.8], [8.6, -174.6]];
    pub const POSTS: [[f32; 2]; 3] = [[-4.0, -175.0], [0.0, -177.0], [4.0, -175.0]];
    pub const FLANKS: [[f32; 2]; 10] = [
        WEST,
        EAST,
        [11.5, -174.0],
        [-7.0, -179.0],
        [10.0, -170.0],
        [-9.0, -166.0],
        [5.0, -180.0],
        [-12.0, -177.0],
        [12.5, -178.5],
        [-13.8, -172.0],
    ];

    pub fn center() -> Vec3 {
        terrain::point(MARK.x, MARK.y)
    }
}

use std::sync::OnceLock;

use glam::{Quat, Vec2, Vec3};
use slm_core::events::SurfaceKind;
use slm_core::scene::{WaterBody, Waterfall};

/// What the art team should build around a solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    /// Paved slab; its side faces show broken masonry and hanging roots.
    Floor,
    /// Round paved floor with inlaid rings.
    RoundFloor,
    /// Ashlar wall with trim.
    Wall,
    /// Wall covered in glowing aether glyph bands: visual language for "run on me".
    GlyphWall,
    /// Tilted fallen slab with a readable gap underneath: visual language for "slide".
    LeaningSlab,
    /// Fallen debris block, vaultable.
    Rubble,
    /// Waist-high wall for cover.
    LowWall,
    Column,
    /// Stepped base of the pod, altar or a column.
    Dais,
    /// Rough cliff mass.
    RockCliff,
    /// Facade of the temple around the gate.
    Facade,
    /// Horizontal beam over an opening.
    Lintel,
    /// Syndicate cargo crate.
    Crate,
    /// Syndicate extraction drill body.
    Machine,
    /// Balustrade.
    Railing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Half extents.
    Box(Vec3),
    /// Vertical cylinder: radius, half height.
    Cylinder(f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub name: &'static str,
    pub look: Look,
    pub shape: Shape,
    /// Centre of the shape.
    pub position: Vec3,
    pub rotation: Quat,
    pub surface: SurfaceKind,
}

impl Solid {
    /// Height of the top face for unrotated solids.
    pub fn top(&self) -> f32 {
        self.position.y
            + match self.shape {
                Shape::Box(h) => h.y,
                Shape::Cylinder(_, h) => h,
            }
    }
}

/// Plane where the hall meets the arena's entrance curtain.
pub const ARENA_ENTRY_Z: f32 = -195.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Seal { Vanguard, Patrol, Sword, Guardian, Shield, Pistols, Airfield }

/// Solids that appear, move or fall at runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DynamicId {
    /// Slab that closes the temple; slides up by `GATE_TRAVEL`.
    TempleGate,
    /// Aether curtain behind the player when the Warden wakes.
    ArenaEntry,
    /// Aether curtain over the north exit until the Warden falls.
    ArenaExit,
    /// Curtain across a walkway, released by the preceding encounter or altar.
    Seal(Seal),
    /// Collapsing bridge slab.
    Bridge(u8),
}

#[derive(Clone, Debug, PartialEq)]
pub struct DynamicSolid {
    pub id: DynamicId,
    pub half: Vec3,
    pub position: Vec3,
}

/// Height of the grip of the sword over the top of the altar.
pub const ALTAR_GRIP: f32 = 0.5;

pub const GATE_TRAVEL: f32 = 6.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub min: Vec3,
    pub max: Vec3,
}

impl Zone {
    pub fn new(min: Vec3, max: Vec3) -> Self {
        Self { min, max }
    }

    pub fn contains(&self, p: Vec3) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }

    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
}

/// A move the player has to discover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lesson {
    Look,
    Move,
    Vault,
    Jump,
    Slide,
    WallRun,
    Climb,
    Swing,
    TakeWeapons,
    LightCombo,
    Parry,
    Dodge,
    Launcher,
    Pistols,
    Stealth,
    Pull,
    Dive,
    Heal,
    Zip,
}

/// Where a traversal lesson takes place. An echo performs the move from `from` to `to` in front
/// of the player while they stand in `zone` without having done it themselves.
#[derive(Clone, Debug, PartialEq)]
pub struct LessonSite {
    pub lesson: Lesson,
    pub zone: Zone,
    pub from: Vec3,
    pub to: Vec3,
    /// Once the player is past this `z` the lesson is over, learnt or not.
    pub done_z: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrappleKind {
    /// Pendulum anchor.
    Swing,
    /// Reels Silver in and drops her on `landing`.
    Zip,
    /// Pulls a mechanism towards her.
    Pull,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GrapplePoint {
    pub kind: GrappleKind,
    pub position: Vec3,
    /// Zip destination (feet).
    pub landing: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckpointId {
    Pod,
    Arcade,
    Causeway,
    SlideSlab,
    WallRunExit,
    UpperTerrace,
    GardenEdge,
    Shrine,
    Rampart,
    Armoury,
    Camp,
    Hall,
    EscapeStart,
    EscapeMiddle,
    EscapeSwing,
    Aqueduct,
    Quarry,
    Mill,
    Aurelia,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Checkpoint {
    pub id: CheckpointId,
    pub zone: Zone,
    pub spawn: Vec3,
    pub yaw: f32,
}

/// Tall or meadow grass patch: ellipse on the terrain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TallGrass {
    pub center: Vec2,
    pub radii: Vec2,
}

impl TallGrass {
    /// `1` in the core of the patch, fading to `0` at the rim, negative outside.
    pub fn cover(&self, x: f32, z: f32) -> f32 {
        1.0 - ((Vec2::new(x, z) - self.center) / self.radii).length()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Patrol {
    /// Feet positions; a single point means a stationary guard.
    pub points: Vec<Vec3>,
    /// Facing while standing on the last point.
    pub yaw: f32,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub solids: Vec<Solid>,
    pub dynamics: Vec<DynamicSolid>,
    pub lessons: Vec<LessonSite>,
    pub grapples: Vec<GrapplePoint>,
    pub checkpoints: Vec<Checkpoint>,
    pub tall_grass: Vec<TallGrass>,
    pub water: WaterBody,
    pub waterfall: Waterfall,

    /// Pod: feet position after waking up, and the pod itself.
    pub pod: Vec3,
    pub player_start: Vec3,
    pub player_yaw: f32,
    pub altar: Vec3,
    pub guardian: Vec3,
    pub guardian_yaw: f32,
    /// Fly-in start and hover positions of the drones.
    pub drones: Vec<(Vec3, Vec3)>,
    pub troopers: Vec<Patrol>,
    pub drill: Vec3,
    pub crates: Vec<Vec3>,
    pub relic: Vec3,
    pub vials: Vec<Vec3>,
    pub gate_ring: Vec3,
    pub warden: Vec3,
    pub arena_center: Vec3,
    pub arena_radius: f32,
    pub core: Vec3,
    pub soren: Vec3,
    /// Demolition charges on the temple exit.
    pub charges: Vec<Vec3>,
    /// Entering it ends the prologue.
    pub finale: Zone,
    /// Direction of the city of Aurelia as seen from the last balcony.
    pub aurelia: Vec3,
}

const PI: f32 = std::f32::consts::PI;

struct Builder {
    solids: Vec<Solid>,
}

impl Builder {
    fn push(&mut self, name: &'static str, look: Look, shape: Shape, position: Vec3, rotation: Quat) {
        let surface = match look {
            Look::Crate | Look::Machine => SurfaceKind::Metal,
            _ => SurfaceKind::Stone,
        };
        self.solids.push(Solid { name, look, shape, position, rotation, surface });
    }

    /// Axis aligned box from its extents.
    fn aabb(&mut self, name: &'static str, look: Look, x: [f32; 2], y: [f32; 2], z: [f32; 2]) {
        let min = Vec3::new(x[0].min(x[1]), y[0].min(y[1]), z[0].min(z[1]));
        let max = Vec3::new(x[0].max(x[1]), y[0].max(y[1]), z[0].max(z[1]));
        self.push(name, look, Shape::Box((max - min) * 0.5), (min + max) * 0.5, Quat::IDENTITY);
    }

    /// Paved platform: `top` is the walkable height.
    fn floor(&mut self, name: &'static str, x: [f32; 2], z: [f32; 2], top: f32, thickness: f32) {
        self.aabb(name, Look::Floor, x, [top - thickness, top], z);
    }

    /// Cylinder standing on `base`.
    fn drum(&mut self, name: &'static str, look: Look, base: Vec3, radius: f32, height: f32) {
        let center = base + Vec3::Y * height * 0.5;
        self.push(name, look, Shape::Cylinder(radius, height * 0.5), center, Quat::IDENTITY);
    }

    /// Ring of wall segments with openings centred on the given angles (0 = -Z).
    fn ring(
        &mut self,
        name: &'static str,
        center: Vec3,
        radius: f32,
        height: f32,
        segments: usize,
        openings: &[(f32, f32)],
    ) {
        let step = 2.0 * PI / segments as f32;
        for i in 0..segments {
            let angle = (i as f32 + 0.5) * step;
            let blocked = openings.iter().any(|&(at, half)| {
                slm_core::math::wrap_angle(angle - at).abs() < half
            });
            if blocked {
                continue;
            }
            let dir = Quat::from_rotation_y(angle) * Vec3::NEG_Z;
            let half = Vec3::new(radius * (step * 0.5).tan() + 0.35, height * 0.5, 0.5);
            let position = center + dir * (radius + 0.5) + Vec3::Y * height * 0.5;
            self.push(name, Look::Wall, Shape::Box(half), position, Quat::from_rotation_y(angle));
        }
    }
}

/// The level, built once.
pub fn layout() -> &'static Layout {
    static LAYOUT: OnceLock<Layout> = OnceLock::new();
    LAYOUT.get_or_init(build)
}

pub const SANCTUM_Z: f32 = 100.0;
pub const KNIGHT: Vec3 = Vec3::new(-107., 3., -141.5);
pub const PISTOL_ALTAR: Vec3 = Vec3::new(-146., 4.05, -160.);
pub const AIRFIELD: Vec3 = Vec3::new(-89., 3., -180.);

/// Floor footprints (name, X range, Z range) shared with the valley generator.
pub const WESTERN_CLOISTER: [(&str, [f32; 2], [f32; 2]); 11] = [
    ("west_walk", [-51., -8.], [-128., -119.]),
    ("dawn_court", [-76., -51.], [-154., -113.]),
    ("knight_walk", [-94., -76.], [-147., -136.]),
    ("shield_court", [-121., -94.], [-155., -128.]),
    ("sanctuary_walk", [-135., -121.], [-146., -137.]),
    ("armoury", [-157., -135.], [-191., -130.]),
    ("flight_bridge", [-135., -111.], [-185., -175.]),
    ("flight_deck", [-111., -66.], [-196., -164.]),
    ("garden_bridge", [-66., -40.], [-185., -175.]),
    ("east_turn", [-49., -38.], [-175., -136.]),
    ("return_walk", [-38., -17.], [-145., -136.]),
];

/// Trunk bases shared by the colonnade art and the collision world.
pub fn court_trees() -> impl Iterator<Item = (usize, Vec3, f32)> {
    [-1., 1.].into_iter().flat_map(|s| [
        (4, 10.5 * s, 0., 56., 0.83), (4, 10.5 * s, 0., 36., 0.83),
        (0, 11. * s, 0., -6., 0.76), (1, 11. * s, 0., 14., 0.75),
        (1, -63. + s * 9., 3., -116., 1.), (0, -63. + s * 9., 3., -151., 0.82),
        (4, -107. + s * 10., 3., -151., 1.15), (4, -107. + s * 10., 3., -132., 1.15),
        (0, -146. + s * 8., 3., -165., 1.), (1, -146. + s * 8., 3., -152., 0.88),
        (4, -146. + s * 8., 3., -188., 1.1),
    ]).map(|(kind, x, y, z, scale)| (kind, Vec3::new(x, y, z), scale))
}

fn build() -> Layout {
    use Look::*;
    use causeway::{LANDING, LEDGE, TAKEOFF};
    let mut b = Builder { solids: Vec::new() };

    // 1. Sanctum -----------------------------------------------------------------------------
    b.drum("sanctum_floor", RoundFloor, Vec3::new(0.0, -1.5, 0.0), 9.6, 1.5);
    b.drum("pod_dais", Dais, Vec3::new(0.0, 0.0, 3.6), 2.6, 0.35);
    b.ring("sanctum_wall", Vec3::ZERO, 9.0, 8.0, 16, &[(0.0, 0.34)]);
    b.floor("corridor_floor", [-2.6, 2.6], [-22.0, -8.6], 0.0, 1.5);
    b.aabb("corridor_wall_w", Wall, [-3.6, -2.6], [-1.5, 5.0], [-22.0, -8.9]);
    b.aabb("corridor_wall_e", Wall, [2.6, 3.6], [-1.5, 5.0], [-22.0, -8.9]);
    // The central aisle is clear. Only the broken side of the corridor invites a vault.
    b.aabb("corridor_rubble", Rubble, [-2.6, -1.1], [0.0, 1.0], [-15.3, -14.2]);

    for solid in &mut b.solids { solid.position.z += SANCTUM_Z; }
    // Entry gallery, two separate yards and an open belvedere before the broken causeway.
    for (name, width, lo, hi) in [
        ("entry_gallery", 4., 60., 78.), ("watch_court", 13., 32., 60.),
        ("processional_walk", 4.5, 18., 32.), ("lower_court", 14., -10., 18.),
        ("vista_walk", 3.5, -22., -10.),
    ] {
        b.floor(name, [-width,width], [lo,hi], 0., 1.8);
        for s in [-1.,1.] {
            let x = (width-0.25)*s;
            b.aabb("walk_rail", Railing, [x-0.2,x+0.2], [0.,1.2], [lo,hi]);
            if width > 10. {
                for z in [lo+0.3,hi-0.3] {
                    let a = (width+4.5)*0.5*s;
                    let h = (width-4.5)*0.5;
                    b.aabb("court_rail", Railing, [a-h,a+h], [0.,1.25], [z-0.2,z+0.2]);
                }
            }
            for z in [lo+1.5,(lo+hi)*0.5,hi-1.5] {
                b.drum("arcade_pillar", Column, Vec3::new(s*(width-0.85),-0.2,z),0.48,
                    if s < 0. || width < 6. {6.8} else {3.1});
            }
        }
    }
    // Optional vault on the final walk, with the centre clear.
    b.aabb("walk_rubble", Rubble, [-3.1,-1.1], [0.,1.], [-15.3,-14.2]);

    // 2. Causeway ----------------------------------------------------------------------------
    b.floor("vista_terrace", [-7.7, 7.7], [-34.0, -22.0], 0.0, 2.0);
    for side in [-1.0f32, 1.0] {
        let x = 7.38 * side;
        b.aabb("terrace_rail", Railing, [x - 0.21, x + 0.21], [0.0, 1.25], [-34.0, -22.0]);
        let x = 5.2 * side;
        for z in [-33.75, -22.25] {
            b.aabb("terrace_rail", Railing, [x - 2.0, x + 2.0], [0.0, 1.25], [z - 0.2, z + 0.2]);
        }
    }
    // Thirteen metres after the slab to finish sliding, see the glyphs and line up the jump.
    b.floor("slab_slide", [-3.0, 3.0], [TAKEOFF, -37.4], -0.3, 1.4);
    // Leaves 1.15 m of clearance: only a slide or a crouch fits.
    b.aabb("leaning_slab", LeaningSlab, [-3.6, 3.6], [0.85, 5.4], [-43.0, -41.8]);
    b.aabb("glyph_wall", GlyphWall, [2.3, 3.3], [-3.0, 5.2], [LANDING - 1.6, TAKEOFF + 1.0]);
    b.floor("slab_climb", [-3.2, 3.2], [LEDGE, LANDING], -0.3, 1.4);
    b.floor("upper_terrace", [-6.0, 6.0], [-80.0, LEDGE], 2.9, 5.0);

    // 4. Garden ------------------------------------------------------------------------------
    let ground = |x: f32, z: f32| terrain::point(x, z);
    b.drum("shrine_step", Dais, Vec3::new(0.0, 1.9, -122.0), 4.6, 0.85);
    b.drum("shrine_top", Dais, Vec3::new(0.0, 1.9, -122.0), 3.4, 1.1);
    b.aabb("altar", Dais, [-0.7, 0.7], [3.0, 3.75], [-122.9, -122.1]);
    for (i, angle) in [0.6f32, 1.3, 2.2, 2.9, 3.7, 5.1].into_iter().enumerate() {
        let p = Vec3::new(angle.sin() * 6.6, 0.0, -122.0 + angle.cos() * 6.6);
        let height = [5.2, 3.1, 5.2, 1.8, 4.4, 5.2][i];
        b.drum("shrine_column", Column, Vec3::new(p.x, terrain::height(p.x, p.z) - 0.3, p.z), 0.42, height);
    }
    // The old road has fallen. The western cloister leads out to two duelling
    // courts, then turns back along the flight deck, above the clouds.
    b.aabb("garden_divide", Wall, [-37.,37.], [-6.,8.], [-131.5,-130.]);
    for (name, x, z) in WESTERN_CLOISTER {
        b.floor(name,x,z,3.,2.);
        let along_x = x[1]-x[0] > z[1]-z[0];
        let span = (x[1]-x[0]).max(z[1]-z[0]);
        let count = (span/8.) as usize;
        for i in 0..count {
            let k = (i as f32+0.5)/count as f32;
            for side in [0,1] {
                let inset = if side == 0 {1.} else {-1.};
                let (px,pz) = if along_x {
                    (x[0]+k*span, z[side]+inset*0.85)
                } else {
                    (x[side]+inset*0.85,z[0]+k*span)
                };
                if name == "west_walk" && px > -36. {continue;}
                // Leave the transverse openings clear.
                if !along_x && ((pz+141.5).abs()<6. || (pz+123.5).abs()<5. || (pz+180.).abs()<6.) {continue;}
                b.drum("cloister_column", Column, Vec3::new(px,2.8,pz),0.52,
                    if i%3==2 {2.8} else {7.4});
            }
        }
    }
    for (lo,hi,z) in [(-51.,-9.,-119.),(-51.,-35.,-128.),(-76.,-51.,-154.),(-76.,-51.,-113.),
        (-94.,-76.,-147.),(-94.,-76.,-136.),(-121.,-94.,-128.),(-121.,-94.,-155.),
        (-135.,-121.,-137.),(-135.,-121.,-146.),(-157.,-135.,-130.),(-157.,-135.,-191.),
        (-135.,-111.,-185.),(-135.,-111.,-175.),(-111.,-66.,-196.),(-111.,-66.,-164.),
        (-66.,-40.,-185.),(-66.,-49.,-175.),(-49.,-35.,-136.),(-38.,-35.,-145.)] {
        b.aabb("cloister_rail", Railing,[lo,hi],[3.,4.3],[z-0.18,z+0.18]);
    }
    for (x,lo,hi) in [(-51.,-154.,-128.),(-76.,-136.,-113.),(-76.,-154.,-147.),
        (-94.,-155.,-147.),(-94.,-136.,-128.),(-121.,-155.,-146.),(-121.,-137.,-128.),
        (-157.,-191.,-130.),(-135.,-175.,-146.),(-135.,-191.,-185.),(-135.,-137.,-130.),
        (-111.,-196.,-185.),(-111.,-175.,-164.),(-66.,-196.,-185.),(-66.,-175.,-164.),
        (-49.,-175.,-136.),(-38.,-175.,-145.),(-40.,-185.,-175.)] {
        b.aabb("cloister_rail",Railing,[x-0.18,x+0.18],[3.,4.3],[lo,hi]);
    }
    for (_, base, scale) in court_trees() {
        b.drum("court_tree", Column, base, 0.34 * scale, 3.5 * scale);
    }
    for side in [-1., 1.] {
        b.drum("altar_crystal", Column, Vec3::new(-146.+2.28*side, 3.3, -160.72), 0.52, 2.5);
    }
    b.drum("armoury_dais",Dais,Vec3::new(-146.,2.9,-160.),3.4,0.4);
    b.aabb("twin_altar",Dais,[-147.,-145.],[3.3,4.05],[-160.4,-159.6]);
    for (x, z, half, yaw) in [
        (-4.5, -149.0, 2.0, 0.15f32),
        (4.8, -151.5, 1.8, -0.2),
        (0.4, -156.0, 1.6, 0.0),
        (-8.5, -160.5, 1.5, 1.2),
        (7.2, -161.0, 1.6, 1.45),
    ] {
        let p = ground(x, z);
        b.push(
            "camp_cover",
            LowWall,
            Shape::Box(Vec3::new(half, 0.62, 0.3)),
            p + Vec3::Y * 0.42,
            Quat::from_rotation_y(yaw),
        );
    }
    let drill = ground(-1.5, -165.5);
    b.drum("drill_body", Machine, drill, 1.5, 3.2);
    let crates: Vec<Vec3> = vec![
        ground(2.6, -164.2),
        ground(3.7, -164.9),
        ground(-5.4, -167.0),
        // Loose cargo just beyond the tent mouths. The central lane is clear for throws.
        ground(-7.9, -174.0),
        ground(6.2, -176.4),
        ground(6.1, -178.0),
    ];
    for (i, c) in crates.iter().enumerate() {
        b.push(
            "camp_crate",
            Crate,
            Shape::Box(Vec3::splat(0.55)),
            *c + Vec3::Y * 0.55,
            Quat::from_rotation_y(i as f32 * 0.5),
        );
    }
    b.aabb("east_cliff", RockCliff, [30.8, 37.0], [-4.0, 14.5], [-152.0, -132.0]);
    for (x, z, h) in [(14.0f32, -148.0f32, 5.2f32), (23.0, -136.0, 6.8), (24.0, -149.0, 4.0)] {
        b.drum("lake_column", Column, ground(x, z) - Vec3::Y * 0.3, 0.6, h);
    }

    // 5. Temple ------------------------------------------------------------------------------
    b.aabb("facade_w", Facade, [-17.0, -2.7], [0.0, 15.0], [-184.4, -182.0]);
    b.aabb("facade_e", Facade, [2.7, 17.0], [0.0, 15.0], [-184.4, -182.0]);
    b.aabb("facade_lintel", Lintel, [-2.7, 2.7], [10.4, 15.0], [-184.4, -182.0]);
    b.floor("hall_floor", [-6.6, 6.6], [-197.0, -181.0], 4.0, 3.0);
    b.aabb("hall_wall_w", Wall, [-7.6, -6.6], [1.0, 13.0], [ARENA_ENTRY_Z, -184.0]);
    b.aabb("hall_wall_e", Wall, [6.6, 7.6], [1.0, 13.0], [ARENA_ENTRY_Z, -184.0]);
    for z in [-187.0, -191.5] {
        for x in [-4.6, 4.6] {
            b.drum("hall_column", Column, Vec3::new(x, 4.0, z), 0.6, 9.0);
        }
    }
    let arena_center = Vec3::new(0.0, 4.0, -212.0);
    let arena_radius = 17.0;
    b.drum("arena_floor", RoundFloor, arena_center - Vec3::Y * 3.0, arena_radius + 0.8, 3.0);
    b.ring("arena_wall", arena_center, arena_radius, 7.0, 20, &[(0.0, 0.16), (PI, 0.32)]);
    for i in 0..8 {
        let a = (i as f32 + 0.5) * PI / 4.0;
        let p = arena_center + Vec3::new(a.sin(), 0.0, a.cos()) * 12.6;
        let height = [9.0, 3.4, 9.0, 9.0, 5.0, 9.0, 2.2, 9.0][i];
        b.drum("arena_column", Column, p, 0.85, height);
    }
    b.aabb("soren_balcony", Floor, [-5.0, 5.0], [9.2, 10.0], [-235.0, -230.4]);
    b.aabb("soren_balcony_rail", Railing, [-5.0, 5.0], [10.0, 10.9], [-230.7, -230.4]);

    // 6. Fracture ----------------------------------------------------------------------------
    b.floor("exit_passage", [-3.0, 3.0], [-240.0, -228.6], 4.0, 3.0);
    b.aabb("exit_wall_w", Wall, [-4.0, -3.0], [1.0, 9.2], [-238.5, -229.4]);
    b.aabb("exit_wall_e", Wall, [3.0, 4.0], [1.0, 9.2], [-238.5, -229.4]);
    // Close the arena wall on both sides of the exit.
    b.aabb("exit_shoulder_w", Wall, [-6.6, -3.0], [1.0, 11.0], [-229.9, -228.7]);
    b.aabb("exit_shoulder_e", Wall, [3.0, 6.6], [1.0, 11.0], [-229.9, -228.7]);
    b.aabb("escape_beam", LeaningSlab, [-3.2, 3.2], [5.15, 9.0], [-257.6, -256.4]);
    b.aabb("escape_glyph_wall", GlyphWall, [-3.3, -2.3], [0.5, 9.4], [-276.5, -262.6]);
    b.floor("tower_balcony", [-6.0, 6.0], [-348.0, -333.0], 12.0, 6.0);
    for x in [[-6.0, -1.4], [1.4, 6.0]] {
        b.aabb("tower_rail", Railing, x, [12.0, 12.95], [-348.0, -347.6]);
    }
    road::build(&mut b);
    aurelia::build(&mut b);
    canopy::build(&mut b);
    for x in [-5.0, 5.0] {
        for z in [-335.0, -346.0] {
            b.drum("tower_column", Column, Vec3::new(x, 12.0, z), 0.5, 6.5);
        }
    }

    let bridge = |i: u8, z: [f32; 2], top: f32| DynamicSolid {
        id: DynamicId::Bridge(i),
        half: Vec3::new(2.7, 0.45, (z[0] - z[1]).abs() * 0.5),
        position: Vec3::new(0.0, top - 0.45, (z[0] + z[1]) * 0.5),
    };
    let seal = |id, x, y:f32, z, width| DynamicSolid {
        id: DynamicId::Seal(id),
        half: if y == 0. { Vec3::new(width, 4., 0.15) } else { Vec3::new(0.15, 4., width) },
        position: Vec3::new(x, y + 4., z),
    };
    let dynamics = vec![
        seal(Seal::Vanguard, 0., 0., 31., 4.5),
        seal(Seal::Patrol, 0., 0., -11., 3.5),
        seal(Seal::Sword, -41., 3., -123.5, 4.5),
        seal(Seal::Guardian, -85., 3., -141.5, 5.5),
        seal(Seal::Shield, -128., 3., -141.5, 4.5),
        seal(Seal::Pistols, -126., 3., -180., 5.),
        seal(Seal::Airfield, -56., 3., -180., 5.),
        DynamicSolid {
            id: DynamicId::TempleGate,
            half: Vec3::new(2.7, 3.2, 0.4),
            position: Vec3::new(0.0, 7.2, -183.2),
        },
        DynamicSolid {
            id: DynamicId::ArenaEntry,
            half: Vec3::new(6.6, 4.0, 0.15),
            // Meet the ends of the hall walls. A combo along either jamb
            // should stop inside the circular arena even at the corners.
            position: Vec3::new(0.0, 8.0, ARENA_ENTRY_Z),
        },
        DynamicSolid {
            id: DynamicId::ArenaExit,
            half: Vec3::new(3.4, 3.0, 0.15),
            position: Vec3::new(0.0, 7.0, -229.2),
        },
        bridge(0, [-240.0, -244.0], 4.0),
        bridge(1, [-244.0, -248.0], 4.0),
        // After the beam there is room to finish the slide, stand up and run at the wall.
        bridge(2, [-251.6, -255.8], 4.0),
        bridge(3, [-255.8, -260.2], 4.0),
        bridge(4, [-260.2, -265.0], 4.0),
        bridge(5, [-275.0, -279.4], 4.0),
        bridge(6, [-279.4, -284.0], 4.0),
        bridge(7, [-311.0, -317.5], 4.5),
    ];

    let site = |lesson, min: [f32; 3], max: [f32; 3], from: [f32; 3], to: [f32; 3], done_z| LessonSite {
        lesson,
        zone: Zone::new(min.into(), max.into()),
        from: from.into(),
        to: to.into(),
        done_z,
    };
    let lessons = vec![
        site(Lesson::Vault, [-2.6, -1.0, -14.3], [-0.95, 4.0, -10.0], [-1.8, 0.0, -11.65], [-1.8, 0.0, -17.5], -15.4),
        site(Lesson::Jump, [-7.0, -1.0, -34.5], [7.0, 5.0, -26.0], [1.4, 0.0, -28.5], [1.4, -0.3, -39.0], -37.4),
        site(Lesson::Slide, [-3.5, -1.0, -41.9], [3.5, 4.0, -37.0], [1.2, -0.3, -37.8], [1.2, -0.3, -45.0], -43.2),
        site(Lesson::WallRun, [-3.5, -1.0, TAKEOFF - 0.6], [3.5, 5.0, -43.0], [1.0, -0.3, -46.0], [0.6, -0.3, LANDING - 2.1], LANDING - 0.2),
        site(Lesson::Climb, [-3.5, -1.0, LEDGE], [3.5, 3.0, LANDING + 0.4], [1.4, -0.3, LEDGE + 5.0], [1.4, 2.9, LEDGE - 2.0], LEDGE - 0.4),
        site(Lesson::Swing, [-6.5, 2.0, -80.5], [6.5, 7.0, -76.0], [1.2, 2.9, -76.0], [0.0, 2.1, -109.5], -106.5),
        site(Lesson::Pull, [-9.0, 2.0, -182.0], [9.0, 9.0, -170.0], [2.4, 4.0, -175.0], [2.4, 4.0, -175.0], -182.5),
    ];

    let mut grapples = vec![
        GrapplePoint { kind: GrappleKind::Swing, position: Vec3::new(0.0, 14.5, -94.0), landing: None },
        GrapplePoint { kind: GrappleKind::Pull, position: Vec3::new(-6.0, 10.5, -181.4), landing: None },
        GrapplePoint { kind: GrappleKind::Swing, position: Vec3::new(0.0, 15.5, -297.5), landing: None },
        GrapplePoint {
            kind: GrappleKind::Zip,
            position: Vec3::new(0.0, 14.5, -333.4),
            landing: Some(Vec3::new(0.0, 12.0, -334.6)),
        },
        GrapplePoint { kind: GrappleKind::Swing, position: AQUEDUCT_RING, landing: None },
    ];

    let slab = |z0: f32, z1: f32, y: f32| Zone::new(Vec3::new(-8.0, y - 1.0, z1), Vec3::new(8.0, y + 5.0, z0));
    // The garden has no single path: its checkpoints span the island, from the lake to the grass.
    let garden = |z0: f32, z1: f32| Zone::new(Vec3::new(-36.0, -8.0, z1), Vec3::new(36.0, 30.0, z0));
    let point = |id, zone, spawn: [f32; 3]| Checkpoint { id, zone, spawn: spawn.into(), yaw: 0.0 };
    let mut checkpoints = vec![
        point(CheckpointId::Pod, slab(106.0, 92.0, 0.0), [0.0, 0.35, 102.2]),
        point(CheckpointId::Arcade, slab(32.,18.,0.),[0.,0.,26.]),
        point(CheckpointId::Causeway, slab(-23.0, -34.0, 0.0), [0.0, 0.0, -25.0]),
        point(CheckpointId::SlideSlab, slab(-37.4, TAKEOFF, -0.3), [0.0, -0.3, -39.0]),
        point(CheckpointId::WallRunExit, slab(LANDING, LEDGE, -0.3), [0.0, -0.3, LANDING - 1.6]),
        point(CheckpointId::UpperTerrace, slab(LEDGE - 1.0, -80.0, 2.9), [0.0, 2.9, LEDGE - 3.0]),
        point(CheckpointId::GardenEdge, garden(-107.0, -119.0), [0.0, 2.1, -110.0]),
        point(CheckpointId::Shrine, garden(-119.0, -141.0), [0.0, 3.0, -120.6]),
        point(CheckpointId::Rampart,Zone::new(Vec3::new(-94.,2.,-147.),Vec3::new(-76.,7.,-136.)),[-83.,3.,-141.5]),
        point(CheckpointId::Armoury,Zone::new(Vec3::new(-157.,2.,-191.),Vec3::new(-135.,7.,-130.)),[-146.,3.,-148.]),
        point(CheckpointId::Camp, garden(-141.0, -184.0), [0.0, terrain::height(0.0, -143.0), -143.0]),
        point(CheckpointId::Hall, slab(-185.0, -193.0, 4.0), [0.0, 4.0, -187.0]),
        point(CheckpointId::EscapeStart, slab(-230.0, -239.0, 4.0), [0.0, 4.0, -234.0]),
        point(CheckpointId::EscapeMiddle, slab(-275.0, -280.0, 4.0), [0.0, 4.0, -276.5]),
        point(CheckpointId::EscapeSwing, slab(-311.0, -317.5, 4.5), [0.0, 4.5, -312.5]),
        point(CheckpointId::Aqueduct, slab(-376.0, -432.0, AQUEDUCT_Y), [0.0, AQUEDUCT_Y, -390.0]),
        road::checkpoint(),
    ];
    checkpoints.extend(aurelia::checkpoints());
    grapples.extend(canopy::HOOKS);

    Layout {
        solids: b.solids,
        dynamics,
        lessons,
        grapples,
        checkpoints,
        tall_grass: vec![
            TallGrass { center: Vec2::new(-15.5, -154.0), radii: Vec2::new(8.0, 14.0) },
            TallGrass { center: Vec2::new(9.5, -167.5), radii: Vec2::new(4.5, 6.0) },
            TallGrass { center: Vec2::new(-19.0, -128.0), radii: Vec2::new(6.0, 7.0) },
        ],
        water: WaterBody {
            center: terrain::LAKE_CENTER,
            half_extent: Vec2::new(12.6, 17.6),
            level: terrain::LAKE_LEVEL,
        },
        waterfall: Waterfall {
            top: Vec3::new(30.9, 14.4, -142.0),
            bottom: Vec3::new(29.8, terrain::LAKE_LEVEL, -142.0),
            width: 5.0,
        },
        pod: Vec3::new(0.0, 0.35, 104.2),
        player_start: Vec3::new(0.0, 0.35, 102.2),
        player_yaw: 0.0,
        altar: Vec3::new(0.0, 3.75, -122.5),
        guardian: Vec3::new(-63.,3.,-141.5),
        guardian_yaw: PI,
        drones: vec![
            (Vec3::new(-14.0, 22.0, -186.0), Vec3::new(-5.0, 7.2, -146.0)),
            (Vec3::new(14.0, 24.0, -186.0), Vec3::new(5.0, 8.2, -147.0)),
        ],
        troopers: vec![
            Patrol { points: vec![ground(-9.5, -151.0), ground(-3.0, -153.0)], yaw: PI },
            Patrol { points: vec![ground(0.8, -167.8)], yaw: 0.9 },
            Patrol { points: vec![ground(6.0, -156.0), ground(6.2, -169.5)], yaw: PI },
        ],
        drill,
        crates,
        relic: ground(19.0, -142.0) + Vec3::Y * 0.5,
        vials: vec![Vec3::new(2.0, 3.0, -122.0), ground(-7.5, -166.5), Vec3::new(-4.6, 4.0, -194.0)],
        gate_ring: Vec3::new(-6.0, 10.5, -181.4),
        warden: arena_center + Vec3::new(0.0, 0.0, -6.0),
        arena_center,
        arena_radius,
        core: arena_center + Vec3::new(0.0, 9.5, 0.0),
        soren: Vec3::new(0.0, 10.0, -231.6),
        charges: vec![
            Vec3::new(-2.8, 6.2, -230.4),
            Vec3::new(2.8, 6.2, -230.4),
            Vec3::new(-2.8, 5.0, -237.0),
            Vec3::new(2.8, 5.0, -237.0),
        ],
        finale: Zone::new(Vec3::new(-6.0, 11.0, -348.0), Vec3::new(6.0, 18.0, -337.0)),
        aurelia: Vec3::new(60.0, -68.0, -1150.0),
    }
}

pub const AQUEDUCT_Y: f32 = -8.0;
pub const AQUEDUCT_RING: Vec3 = Vec3::new(0.4, 6.5, -367.0);

/// Height under which a fall is a failure for a given `z`.
pub fn kill_height(z: f32) -> f32 {
    if z <= road::SLUICE { return -19.; }
    if (-184.0..=-104.0).contains(&z) { -9.0 } else { -13.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(name: &str) -> &'static Solid {
        layout().solids.iter().find(|s| s.name == name).unwrap()
    }

    fn z_range(s: &Solid) -> (f32, f32) {
        let Shape::Box(h) = s.shape else { panic!("{} is not a box", s.name) };
        (s.position.z + h.z, s.position.z - h.z)
    }

    fn bridge(i: u8) -> (f32, f32) {
        let d = layout().dynamics.iter().find(|d| d.id == DynamicId::Bridge(i)).unwrap();
        (d.position.z + d.half.z, d.position.z - d.half.z)
    }

    #[test]
    fn jump_gaps_are_comfortable_at_running_speed() {
        for gap in [z_range(solid("vista_terrace")).1 - z_range(solid("slab_slide")).0, bridge(1).1 - bridge(2).0] {
            assert!(gap > 2.5 && gap < metrics::run_jump_distance() * 0.95, "gap {gap}");
        }
    }

    #[test]
    fn wall_run_gaps_need_the_wall() {
        let reach = metrics::WALL_RUN_SPEED * metrics::WALL_RUN_TIME;
        for (gap, wall) in [
            (z_range(solid("slab_slide")).1 - z_range(solid("slab_climb")).0, solid("glyph_wall")),
            (bridge(4).1 - bridge(5).0, solid("escape_glyph_wall")),
        ] {
            assert!(gap > metrics::sprint_jump_distance() * 1.2, "gap {gap} is jumpable");
            assert!(gap < reach + metrics::run_jump_distance() * 0.6, "gap {gap} is too long");
            let (z0, z1) = z_range(wall);
            assert!(z0 - z1 > gap);
        }
    }

    #[test]
    fn slide_clearance_blocks_standing() {
        for (slab, floor) in [("leaning_slab", -0.3), ("escape_beam", 4.0)] {
            let s = solid(slab);
            let Shape::Box(h) = s.shape else { unreachable!() };
            let clearance = s.position.y - h.y - floor;
            assert!(clearance > metrics::PLAYER_LOW_HEIGHT + 0.1 && clearance < metrics::PLAYER_HEIGHT - 0.3);
        }
    }

    /// Coming out of a slide there is still ground to look up, run and jump at the wall.
    #[test]
    fn slides_leave_room_for_the_wall_run() {
        let runway = z_range(solid("leaning_slab")).1 - z_range(solid("slab_slide")).1;
        assert!(
            runway >= metrics::RUN_SPEED * 2.0,
            "{runway} m after the first slide"
        );
        let exit = z_range(solid("escape_beam")).1 - bridge(4).1;
        assert!(exit > metrics::SLIDE_SPEED * metrics::SLIDE_TIME * 0.5 + 3.0, "{exit} m after the beam");
        let entry = bridge(2).0 - z_range(solid("escape_beam")).0;
        assert!(entry > 4.0, "{entry} m before the beam");
    }

    #[test]
    fn climb_is_reachable() {
        let rise = solid("upper_terrace").top() - solid("slab_climb").top();
        assert!(rise > metrics::JUMP_HEIGHT + 0.5 && rise < metrics::LEDGE_REACH);
    }

    #[test]
    fn swings_are_in_range_and_clear_the_gap() {
        for (edge, anchor) in [(Vec3::new(0.0, 2.9 + 1.4, -79.5), 0), (Vec3::new(0.0, 4.0 + 1.4, -283.5), 2)] {
            let p = layout().grapples[anchor].position;
            assert!(edge.distance(p) < metrics::GRAPPLE_RANGE, "{}", edge.distance(p));
        }
        let zip = &layout().grapples[3];
        assert!(Vec3::new(0.0, 5.9, -316.0).distance(zip.position) < metrics::GRAPPLE_RANGE);
    }

    #[test]
    fn terrain_is_walkable_and_joins_the_temple() {
        assert!((terrain::height(0.0, -181.0) - 4.0).abs() < 0.05);
        assert!((terrain::height(0.0, -109.0) - 2.1).abs() < 0.05);
        for z in -180..-108 {
            let n = terrain::normal(terrain::path_center(z as f32), z as f32);
            assert!(n.y > 0.85, "path too steep at {z}: {n}");
        }
        let (v, i) = terrain::mesh();
        assert!(v.len() > 3000 && i.len() > 6000);
        let up = i.iter().all(|t| {
            let [a, b, c] = t.map(|k| v[k as usize]);
            (b - a).cross(c - a).y > 0.0
        });
        assert!(up, "terrain winding must face up");
    }

    #[test]
    fn lake_is_contained() {
        let w = layout().water;
        for k in -40..=40 {
            for i in -40..=40 {
                let x = w.center.x + w.half_extent.x * i as f32 / 40.0;
                let z = w.center.y + w.half_extent.y * k as f32 / 40.0;
                if terrain::lake(x, z) < -0.02 && terrain::inside(x, z) {
                    assert!(terrain::height(x, z) >= w.level, "leak at {x},{z}");
                }
            }
        }
        let bottom = terrain::height(w.center.x, w.center.y);
        assert!(w.level - bottom > 5.0);
    }

    #[test]
    fn no_way_through_the_garden_misses_its_checkpoints() {
        let l = layout();
        for (z, id) in [(-112.0, CheckpointId::GardenEdge), (-124.0, CheckpointId::Shrine), (-150.0, CheckpointId::Camp)] {
            let zone = &l.checkpoints.iter().find(|c| c.id == id).unwrap().zone;
            for x in -36..=36 {
                let x = x as f32;
                if terrain::inside(x, z) {
                    assert!(zone.contains(Vec3::new(x, terrain::height(x, z), z)), "{id:?} at {x}");
                }
            }
        }
    }

    #[test]
    fn spawns_stand_on_something() {
        let l = layout();
        for c in &l.checkpoints {
            let on_solid = l.solids.iter().any(|s| {
                let d = c.spawn - s.position;
                let inside = match s.shape {
                    Shape::Box(h) => d.x.abs() <= h.x && d.z.abs() <= h.z,
                    Shape::Cylinder(r, _) => d.x.hypot(d.z) <= r,
                };
                inside && (s.top() - c.spawn.y).abs() < 0.06
            });
            let on_bridge = l.dynamics.iter().any(|s| {
                let d = c.spawn - s.position;
                d.x.abs() <= s.half.x && d.z.abs() <= s.half.z && (s.position.y + s.half.y - c.spawn.y).abs() < 0.06
            });
            let on_ground = terrain::inside(c.spawn.x, c.spawn.z)
                && (terrain::height(c.spawn.x, c.spawn.z) - c.spawn.y).abs() < 0.06;
            let on_road = (road::END..=road::SLUICE).contains(&c.spawn.z)
                && c.spawn.x.abs() <= road::HALF
                && (road::height(c.spawn.x, c.spawn.z) - c.spawn.y).abs() < 0.06;
            let on_trail = (aurelia::BRIDGE..=road::END).contains(&c.spawn.z)
                && c.spawn.x.abs() <= road::HALF
                && (aurelia::height(c.spawn.x, c.spawn.z) - c.spawn.y).abs() < 0.06;
            assert!(on_solid || on_bridge || on_ground || on_road || on_trail, "{:?} floats", c.id);
        }
    }
}
