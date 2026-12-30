//! Walkable terraces. Both entrances face south. All furniture uses room-local metres.
use super::{Builder, Look, NORTH, Structure, Y};
use glam::{Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

pub const TOP: f32 = Y + 8.;
pub const LANDING: f32 = NORTH - 24.;
pub const BACK: f32 = LANDING - 38.;
pub const WIDTH: f32 = 68.;
pub const INN: Vec3 = Vec3::new(-21., Y, -730.);
pub const LOOM: Vec3 = Vec3::new(-32., TOP, -831.);
pub const BOWER: Vec3 = Vec3::new(32., TOP, -824.);
pub const THREAD: Vec3 = Vec3::new(-33.23, TOP, -830.73);
pub const KITE: Vec3 = Vec3::new(34.5, TOP, -824.);
pub const FLIGHTS: [f32; 3] = [-22., 0., 22.];
pub const HALF: f32 = 4.;

pub(super) fn plan(add: &mut impl FnMut(Structure, Vec3, Vec3, f32)) {
    use Structure::*;
    let p = |x, z| Vec3::new(x, TOP, z);
    let house = Vec3::new(4., 3.55, 3.5);
    add(
        Paving,
        p(0., (BACK + LANDING) * 0.5) - Vec3::Y * 22.,
        Vec3::new(WIDTH, 11., 19.),
        0.,
    );
    add(Weaver, LOOM, house, 0.);
    add(Pergola, BOWER, Vec3::new(6., 2., 4.), 0.);
    for side in [-1., 1.] {
        add(Rail, p(WIDTH * side, -827.), Vec3::new(0.18, 0.48, 19.), 0.);
        for (a, b) in [(HALF, 18.), (26., WIDTH)] {
            let mid = (a + b) * 0.5;
            add(
                Rail,
                p(side * mid, LANDING - 0.16),
                Vec3::new(0.16, 0.49, (b - a) * 0.5),
                FRAC_PI_2,
            );
            let end = b.min(52.);
            add(
                Rail,
                Vec3::new(side * (a + end) * 0.5, Y, NORTH + 0.16),
                Vec3::new(0.16, 0.49, (end - a) * 0.5),
                FRAC_PI_2,
            );
        }
        for i in 0..5 {
            add(House, p(side * (8. + 12. * i as f32), -841.), house, 0.);
        }
        for x in [9., 51., 62.] {
            for z in [-813., -831.] {
                add(Tree, p(side * x, z), Vec3::new(0.32, 2., 0.32), 0.);
            }
        }
        for x in [5.4, 16.5, 46.] {
            add(Lamp, p(side * x, -812.), Vec3::new(0.2, 1.5, 0.2), 0.);
        }
    }
    add(
        Rail,
        p(0., BACK + 0.18),
        Vec3::new(0.18, 0.48, WIDTH),
        FRAC_PI_2,
    );
    for x in [-59., -46., -18.] {
        add(House, p(x, -829.), house, 0.);
    }
    for x in [-52., -41., -15.] {
        add(
            Stall,
            p(x, -816.),
            Vec3::new(2.3, 1.25, 1.2),
            std::f32::consts::PI,
        );
    }
    for x in [17., 23., 41., 49., 57.] {
        for z in [-816., -832.] {
            add(Tree, p(x, z), Vec3::new(0.33, 2., 0.33), 0.);
        }
    }
}

pub fn incline() -> (Quat, f32) {
    let angle = 8f32.atan2(24.);
    (Quat::from_rotation_x(angle), 24f32.hypot(8.) * 0.5)
}

pub fn center(x: f32) -> Vec3 {
    Vec3::new(x, (Y + TOP) * 0.5, (NORTH + LANDING) * 0.5)
}

pub const LINES: [f32; 3] = [-51., -32., -17.];
pub fn planters() -> impl Iterator<Item = Vec3> {
    [-1., 1.]
        .into_iter()
        .flat_map(|s| (0..9).map(move |i| Vec3::new(15. + 4.5 * i as f32, TOP, -824. + s * 5.9)))
}

pub(super) fn build(b: &mut Builder) {
    for p in planters() {
        b.drum("south_quarter", Look::Wall, p, 0.54, 0.8);
    }
    for x in LINES {
        for s in [-1., 1.] {
            b.drum(
                "south_quarter",
                Look::Wall,
                Vec3::new(x + 4.4 * s, TOP, -822.),
                0.075,
                4.92,
            );
        }
    }
    let (q, len) = incline();
    for x in FLIGHTS {
        b.push(
            "south_quarter",
            Look::Wall,
            crate::Shape::Box(Vec3::new(HALF, 0.35, len)),
            center(x) - q * Vec3::Y * 0.35,
            q,
        );
        for s in [-1., 1.] {
            b.push(
                "south_quarter",
                Look::Railing,
                crate::Shape::Box(Vec3::new(0.18, 0.51, len)),
                center(x) + Vec3::new(s * 3.82, 0.44, 0.),
                q,
            );
        }
    }
}

/// Collision uses the same walls and table dimensions as the visible rooms.
pub fn fixtures(kind: Structure) -> Vec<(Vec3, Vec3)> {
    let mut out = vec![];
    if kind == Structure::Pergola {
        for x in [-5., 0., 5.] {
            for z in [-3., 3.] {
                out.push((Vec3::new(x, 1.85, z), Vec3::new(0.18, 1.85, 0.18)));
            }
        }
        return out;
    }
    out.extend(walls());
    for side in [-1., 1.] {
        out.push((Vec3::new(2.9 * side, 1.5, 5.), Vec3::new(0.09, 1.5, 0.09)));
    }
    out.push((Vec3::new(0., 0.5, -2.35), Vec3::new(3., 0.5, 0.56)));
    if kind == Structure::Inn {
        out.extend(tables());
    } else {
        out.push((Vec3::new(-2.64, 1.18, 0.34), Vec3::new(0.73, 1.18, 1.23)));
    }
    out
}

pub fn tables() -> [(Vec3, Vec3); 2] {
    [-1., 1.].map(|side| {
        (
            Vec3::new(side * 2.64, 0.39, 0.85),
            Vec3::new(0.72, 0.39, 1.02),
        )
    })
}

pub fn walls() -> Vec<(Vec3, Vec3)> {
    let mut out = vec![];
    out.push((Vec3::new(0., 5.2, 0.), Vec3::new(4., 1.9, 3.5)));
    out.push((Vec3::new(0., 1.65, -3.36), Vec3::new(4., 1.65, 0.14)));
    for side in [-1., 1.] {
        out.push((Vec3::new(3.86 * side, 1.65, 0.), Vec3::new(0.14, 1.65, 3.3)));
        out.push((
            Vec3::new(2.63 * side, 1.65, 3.36),
            Vec3::new(1.37, 1.65, 0.14),
        ));
    }
    out
}
