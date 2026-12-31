//! Sanctuary of the Rain Seed. Local +Z points back downriver.
use super::*;

pub const FERRY: Vec3 = Vec3::new(-4., aurelia::Y, -706.);
pub const fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(1900. + x, y, z - 500.)
}
pub const DOCK: Vec3 = at(0., 0., 0.);
pub const CABLE_HEIGHT: f32 = 2.14;
pub const HANDLE_DROP: f32 = 0.19;
pub const COURT: Vec3 = at(0., 3., -31.);
pub const NEST: Vec3 = at(0., 8., -54.);
pub const WELL: Vec3 = at(0., 7., -86.);
/// The inner face of the west gallery, also the plane of the running lane.
pub const GALLERY: Vec3 = at(-3.55, 0., -67.);
pub const GALLERY_HALF: f32 = 9.;
pub const CROWN: Vec3 = at(29., 16., -62.);
pub const EXIT: Vec3 = at(29., 16., -51.9);
pub const LAND: Vec3 = at(29., 0., 0.);
pub const RELIC: Vec3 = at(29., 16., -60.);
pub const PADS: [(Vec3, f32); 13] = [
    (DOCK, 7.),
    (at(-2., 0.9, -11.), 2.45),
    (at(2., 1.8, -17.), 2.6),
    (COURT, 10.),
    (NEST, 5.5),
    (WELL, 11.),
    (at(27., 14., -86.), 5.),
    (at(29., 14.9, -77.), 2.7),
    (CROWN, 11.),
    (LAND, 6.),
    (at(21., 0., 0.), 2.6),
    (at(15., 0., 1.), 2.6),
    (at(9., 0., 0.), 2.6),
];
pub const BELLS: [Vec3; 3] = [at(-7., 7., -43.), at(0., 10., -46.), at(7., 7., -43.)];
pub const ALTARS: [Vec3; 3] = [at(-6., 7., -90.), at(0., 7., -93.), at(6., 7., -90.)];
pub const SONG: [usize; 3] = [2, 0, 1];
pub const REST: [Vec3; 7] = [
    DOCK,
    at(0., 3., -24.),
    at(0., 8., -52.),
    at(0., 7., -78.),
    at(27., 14., -86.),
    at(29., 16., -70.),
    LAND,
];
pub const HOOKS: [GrapplePoint; 3] = [
    GrapplePoint {
        kind: GrappleKind::Zip,
        position: at(0., 11., -48.),
        landing: Some(REST[2]),
    },
    GrapplePoint {
        kind: GrappleKind::Swing,
        position: at(-3.07, 21., -67.),
        landing: None,
    },
    GrapplePoint {
        kind: GrappleKind::Zip,
        position: at(21., 17., -86.),
        landing: Some(REST[4]),
    },
];
pub fn pillars() -> impl Iterator<Item = (Vec3, f32)> {
    [(COURT, 9.4, 7.), (WELL, 10.4, 10.), (CROWN, 10.4, 14.)]
        .into_iter()
        .flat_map(|(o, r, h)| {
            (0..16).filter_map(move |i| {
                if [0, 1, 7, 8, 9, 15].contains(&i) || (o == WELL && (3..=5).contains(&i)) {
                    return None;
                }
                let a = i as f32 * PI / 8.;
                Some((
                    o + Vec3::new(a.sin(), 0., a.cos()) * r,
                    if i % 5 == 0 { h * 0.38 } else { h },
                ))
            })
        })
}
/// Radial bays in the three halls. Leave the ferry axis open and the
/// eastern transept of the well clear up to the pull ring.
pub fn bays() -> impl Iterator<Item = (Vec3, f32, Vec3)> {
    [(COURT, 10.65, 7.), (WELL, 11.65, 10.), (CROWN, 11.65, 14.)]
        .into_iter()
        .flat_map(|(o, r, h)| {
            (0..16).filter_map(move |i| {
                let built = if o == WELL {
                    i == 2 || (5..=13).contains(&i)
                } else if o == COURT {
                    matches!(i,2..=5|10..=13)
                } else {
                    matches!(i, 1..=2 | 5..=6 | 9..=10 | 13..=14)
                };
                // The piers sit at the joints, between the lamp alcoves.
                let a = (i as f32 + 0.5) * PI / 8.;
                built.then(|| {
                    (
                        o + Vec3::new(a.sin(), 0., a.cos()) * r,
                        a,
                        Vec3::new(r * (PI / 16.).tan(), h * 0.5, 0.55),
                    )
                })
            })
        })
}
pub(super) fn build(b: &mut Builder) {
    for (p, a, half) in bays() {
        b.push(
            "rain_hall",
            Look::Wall,
            Shape::Box(half),
            p + Vec3::Y * half.y,
            Quat::from_rotation_y(a),
        );
    }
    b.aabb(
        "rain_gallery",
        Look::GlyphWall,
        [GALLERY.x - 1.4, GALLERY.x],
        [-14., 24.],
        [GALLERY.z - GALLERY_HALF, GALLERY.z + GALLERY_HALF],
    );
    for (p, r) in PADS {
        b.drum(
            "rain_terrace",
            Look::RoundFloor,
            p.with_y(-16.),
            r,
            p.y + 16.,
        );
    }
    for (p, h) in pillars() {
        b.drum("rain_pier", Look::Column, p, 0.64, h);
    }
    for p in ALTARS {
        b.drum("rain_dial", Look::Column, p, 0.56, 1.4);
    }
}
/// The cable and the suspended player's trajectory use the same catenary approximation.
pub fn ride(t: f32) -> Vec3 {
    EXIT.lerp(LAND, t) - Vec3::Y * (6. * t * (1. - t))
}
