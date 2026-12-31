//! The same rhythm runs from the ferry court to the oculus. A bay is
//! drawn looking into the hall (+Z), then fitted to the solid in the plan.
use super::*;
use crate::aurelia::{beam, panel};
use slm_core::scene::PointLight;

const SCONCE: Vec3 = Vec3::new(0., 3.35, 1.14);

fn frame(p: Vec3, a: f32, h: Vec3) -> Mat4 {
    at_yaw(p, a + 2. * FRAC_PI_2) * Mat4::from_scale(Vec3::new(h.x / 2.3, h.y / 5., 1.))
}
pub fn lamps() -> impl Iterator<Item = PointLight> {
    plan::bays().map(|(p, a, h)| PointLight {
        position: frame(p, a, h).transform_point3(SCONCE + Vec3::Z * 0.35),
        radius: 5.2,
        color: Vec3::new(3.8, 1.85, 0.62),
    })
}

fn niche() -> Canvas {
    let mut c = Canvas::default();
    let mut slab = |m, p, h, tint| beam(&mut c, m, at(p), h, tint);
    slab(
        Mat::Ashlar,
        Vec3::new(0., 4.6, -0.03),
        Vec3::new(2.34, 5.5, 0.56),
        STONE * 0.78,
    );
    // Worn plinth, lintel and two narrow inlaid courses.
    for (y, h, z, m, tint) in [
        (0.28, 0.33, 0.83, Mat::Trim, STONE),
        (0.66, 0.05, 0.84, Mat::Gold, BRASS),
        (0.94, 0.22, 0.71, Mat::Stone, JADE),
        (1.23, 0.09, 0.77, Mat::Trim, STONE),
        (7.72, 0.24, 0.91, Mat::Trim, STONE),
        (8.04, 0.08, 0.94, Mat::Gold, BRASS),
        (9.55, 0.46, 0.97, Mat::Sculpted, JADE),
    ] {
        slab(m, Vec3::Y * y, Vec3::new(2.28, h, z), tint);
    }
    for i in -4..=4 {
        let x = i as f32 * 0.48;
        slab(
            Mat::Stone,
            Vec3::new(x, 8.59, 0.63),
            Vec3::new(0.21, 0.45, 0.21),
            if i % 2 == 0 { STONE } else { JADE },
        );
    }
    // Narrow recessed ribs catch the grazing light around each lamp.
    for i in -3..=3 {
        let x = i as f32 * 0.38;
        let h = 2.2 - 0.19 * x * x;
        slab(
            Mat::Sculpted,
            Vec3::new(x, h + 1.28, 0.52),
            Vec3::new(0.17, h, 0.09),
            JADE * 0.47,
        );
    }
    for s in [-1., 1.] {
        for j in 0..6 {
            slab(
                Mat::Stone,
                Vec3::new(1.65 * s, 1.61 + j as f32 * 0.58, 0.65),
                Vec3::new(0.28, 0.28, 0.26),
                STONE * (1. - 0.06 * (j % 3) as f32),
            );
        }
    }
    // Radiating voussoirs. Each has a separate soffit, face and joint.
    for j in 0..13 {
        let t = FRAC_PI_2 * 2. / 13.;
        let a = (j as f32 + 0.5) * t;
        let apex = j == 6;
        let p = |u: f32, r: f32, z: f32| Vec3::new(u.cos() * r, 4.8 + u.sin() * r, z);
        let corners = |z| {
            [
                p(a - 0.49 * t, 1.36, z),
                p(a - 0.49 * t, 2., z),
                p(a + 0.49 * t, 2., z),
                p(a + 0.49 * t, 1.36, z),
            ]
        };
        let front = corners(if apex { 1.08 } else { 0.91 });
        let back = corners(0.48);
        panel(
            &mut c,
            if apex { Mat::Gold } else { Mat::Stone },
            front,
            if apex { BRASS } else { STONE },
        );
        for k in 0..4 {
            let l = (k + 1) % 4;
            panel(
                &mut c,
                Mat::Stone,
                [front[l], front[k], back[k], back[l]],
                STONE * 0.85,
            );
        }
    }
    turn(
        &mut c,
        Mat::Trim,
        at(SCONCE),
        &[
            (0.04, -1.86),
            (0.23, -0.84),
            (0.57, -0.42),
            (0.56, -0.3),
            (0.01, -0.3),
        ],
        10,
        JADE,
    );
    turn(
        &mut c,
        Mat::Lantern,
        at(SCONCE),
        &[(0.19, -0.32), (0.36, 0.01), (0.13, 0.62), (0.01, 0.78)],
        8,
        Vec3::ONE,
    );
    turn(
        &mut c,
        Mat::Gold,
        at(SCONCE),
        &[(0.41, -0.54), (0.6, -0.37), (0.6, -0.31)],
        10,
        BRASS,
    );
    c
}

// One sixteenth of the stepped canopy, with a gilded rib along the
// seam. The upper surface matters too: it is visible from the crown.
fn shell() -> Canvas {
    let mut c = Canvas::default();
    let step = TAU / 16.;
    let profile = [
        (12.6, 9.9),
        (10.2, 9.9),
        (9.5, 10.4),
        (9.4, 11.),
        (8.4, 11.),
        (7.8, 11.9),
        (6.7, 12.25),
        (6.6, 12.7),
        (5.3, 13.2),
        (4.7, 13.2),
        (4.5, 13.45),
        (4.45, 14.2),
        (5.4, 14.2),
        (8.6, 12.6),
        (10.8, 11.2),
        (12.6, 10.7),
        (12.6, 9.9),
    ];
    let pos = |i: usize, a: f32| rad(a) * profile[i].0 + Vec3::Y * profile[i].1;
    for i in 0..profile.len() - 1 {
        let (m, t) = match i {
            3 | 7 | 10 | 14 => (Mat::Trim, JADE),
            2 | 6 | 9 | 11 => (Mat::Gold, BRASS),
            _ => (Mat::Stone, STONE),
        };
        for k in 0..3 {
            let a = k as f32 * step / 3.;
            let b = (k + 1) as f32 * step / 3.;
            panel(
                &mut c,
                m,
                [pos(i, a), pos(i + 1, a), pos(i + 1, b), pos(i, b)],
                t,
            );
        }
    }
    let rib = [
        (11., 9.87),
        (9.2, 10.72),
        (7.6, 11.73),
        (5.4, 12.97),
        (4.6, 13.1),
    ]
    .map(|(r, y)| Vec3::new(0., y, r));
    cord(&mut c, Mat::Trim, &rib, 0.24);
    cord(&mut c, Mat::Gold, &rib.map(|p| p - Vec3::Y * 0.2), 0.08);
    c
}

fn dress_gallery(art: &mut Vec<Grove>) {
    // +Z in this frame points out of the wall. Keep the path flush from
    // takeoff to release; deep carvings are above and below the runner.
    let xf = at_yaw(plan::GALLERY, FRAC_PI_2);
    let mut panel_mesh = Canvas::default();
    beam(
        &mut panel_mesh,
        Mat::Ashlar,
        at(Vec3::new(0., 0., -0.722)),
        Vec3::new(1.5, 1., 0.67),
        STONE * 0.8,
    );
    for i in 0..3 {
        for j in 0..2 {
            let p = Vec3::new(1.49 * (j as f32 - 0.5), (i as f32 - 1.) * 0.665, -0.065);
            beam(
                &mut panel_mesh,
                Mat::Stone,
                at(p),
                Vec3::new(0.735, 0.322, 0.06),
                STONE * (1.08 - 0.06 * ((i + j) % 3) as f32),
            );
        }
    }
    let mut plates = vec![];
    for x in 0..6 {
        for y in 0..19 {
            let p = Vec3::new((x as f32 - 2.5) * 3., -13. + 2. * y as f32, 0.);
            plates.push(xf * at(p) * Mat4::from_rotation_z(((x + y) % 2) as f32 * 2. * FRAC_PI_2));
        }
    }
    art.push(("rain_tablets", panel_mesh, plates));

    // Carry the carved profile around the short return visible from the
    // court. The masonry above the pivot tapers to a stepped crest.
    let mut crown = Canvas::default();
    for (y, w, m, t) in [
        (0., 2.84, Mat::Stone, STONE),
        (0.44, 2.61, Mat::Trim, JADE),
        (0.88, 2.17, Mat::Stone, STONE),
        (1.32, 1.61, Mat::Gold, BRASS),
        (1.76, 0.94, Mat::Trim, JADE),
    ] {
        beam(&mut crown, m, at(Vec3::Y * y), Vec3::new(w, 0.225, 0.83), t);
    }
    turn(
        &mut crown,
        Mat::Sculpted,
        at(Vec3::Y * 1.96),
        &[(0.81, -0.08), (0.68, 0.42), (0.28, 0.66), (0.01, 1.63)],
        8,
        STONE,
    );
    art.push((
        "rain_crenels",
        crown,
        (-1..=1)
            .map(|i| {
                xf * at(Vec3::new(i as f32 * 6., 24., -0.69))
                    * scale(1., if i == 0 { 1.61 } else { 0.74 })
            })
            .collect(),
    ));
    let mut cap = Canvas::default();
    for (y, z, h, m, tint) in [
        (-0.36, 0.27, 0.16, Mat::Stone, STONE),
        (0., 0.45, 0.2, Mat::Trim, JADE),
        (0.24, 0.47, 0.04, Mat::Gold, BRASS),
        (0.46, 0.34, 0.16, Mat::Stone, STONE),
    ] {
        beam(&mut cap, m, at(Vec3::Y * y), Vec3::new(1.5, h, z), tint);
    }
    let mut cornices = vec![];
    for y in [-6., 4.6, 14.1, 23.6] {
        for i in 0..6 {
            cornices.push(xf * at(Vec3::new(3. * i as f32 - 7.5, y, 0.)));
        }
    }
    art.push(("rain_lintels", cap, cornices));
    let mut trail = Canvas::default();
    beam(
        &mut trail,
        Mat::Trim,
        Mat4::IDENTITY,
        Vec3::new(0.31, 0.103, 0.024),
        JADE,
    );
    beam(
        &mut trail,
        Mat::Gold,
        at(Vec3::Z * 0.03),
        Vec3::new(0.31, 0.032, 0.014),
        BRASS,
    );
    let mut steps = vec![];
    for i in -14..=14 {
        let x = i as f32 * 0.61;
        let y = 6.98 + 0.054 * x * x;
        let base = xf * at(Vec3::new(x, y, 0.008)) * Mat4::from_rotation_z((0.108 * x).atan());
        steps.push(base);
        if i % 3 == 0 {
            steps.push(
                base * at(Vec3::Y * 0.41)
                    * Mat4::from_rotation_z(FRAC_PI_2 * 0.5)
                    * scale(0.48, 1.45),
            );
        }
    }
    art.push(("rain_arc", trail, steps));
    let mut hub = Canvas::default();
    let axis = Mat4::from_rotation_x(FRAC_PI_2);
    turn(
        &mut hub,
        Mat::Sculpted,
        axis,
        &[
            (2.38, -0.2),
            (2.28, 0.19),
            (1.95, 0.32),
            (1.68, 0.15),
            (0.01, 0.16),
        ],
        32,
        JADE,
    );
    turn(
        &mut hub,
        Mat::Gold,
        axis,
        &[(1.7, 0.2), (1.56, 0.33), (1.48, 0.3), (1.42, 0.17)],
        32,
        BRASS,
    );
    art.push((
        "rain_pivot",
        hub,
        vec![xf * at(Vec3::Y * plan::HOOKS[1].position.y)],
    ));

    // A shallow frond relief in the spandrels follows the cable arc.
    let mut frond = Canvas::default();
    beam(
        &mut frond,
        Mat::Gold,
        at(Vec3::Y * 0.86),
        Vec3::new(0.035, 0.86, 0.04),
        BRASS,
    );
    for j in 0..3 {
        for s in [-1., 1.] {
            let mid = Vec3::new(s * (0.31 - j as f32 * 0.04), 0.54 + j as f32 * 0.46, 0.);
            let leaf = at(mid) * Mat4::from_rotation_z(-s * (0.83 - j as f32 * 0.12));
            beam(
                &mut frond,
                Mat::Trim,
                leaf,
                Vec3::new(0.111, 0.42, 0.05),
                JADE,
            );
            beam(
                &mut frond,
                Mat::Gold,
                leaf * at(Vec3::Z * 0.054),
                Vec3::new(0.018, 0.31, 0.012),
                BRASS,
            );
        }
    }
    let mut border = vec![];
    for i in -5..=5 {
        let x = i as f32 * 1.55;
        border.push(
            xf * at(Vec3::new(x, 13.48, 0.013))
                * Mat4::from_rotation_z(2. * FRAC_PI_2)
                * scale(1., 1.31 - x * x * 0.013),
        );
        border.push(xf * at(Vec3::new(x, 5.24, 0.013)) * scale(1., 0.52 + x * x * 0.02));
    }
    art.push(("rain_fronds", frond, border));
}

pub(super) fn dress(art: &mut Vec<Grove>) {
    let mut bays = vec![];
    let mut roofs = vec![];
    let mut masks = vec![];
    let mut ivy = vec![];
    for (i, (p, a, h)) in plan::bays().enumerate() {
        let base = frame(p, a, h);
        bays.push(base);
        if i % 3 != 0 && p.distance(plan::WELL + Vec3::NEG_Z * 11.) > 3. {
            masks.push(base * at(Vec3::new(0., 6.98, 0.99)) * scale(0.51, 0.51));
        }
        if i % 2 == 1 {
            ivy.push(base * at(Vec3::new(-1., 9.2, 1.02)) * scale(0.76, 0.62));
        }
    }
    for (o, h) in [(plan::COURT, 7.), (plan::WELL, 10.), (plan::CROWN, 14.)] {
        for i in 0..16 {
            if o != plan::WELL && matches!(i, 0 | 7 | 8 | 15) {
                continue;
            }
            roofs.push(at_yaw(o + Vec3::Y * (h - 10.), i as f32 * TAU / 16.));
        }
    }
    let wall = at_yaw(plan::GALLERY, FRAC_PI_2);
    for i in -2..=2 {
        let x = i as f32 * 3.55;
        if i != 0 {
            masks.push(wall * at(Vec3::new(x, 16.95, 0.36)) * scale(1.12, 1.12));
            ivy.push(wall * at(Vec3::new(x, 23.7, 0.52)) * scale(1., 0.85));
        }
        ivy.push(wall * at(Vec3::new(x, 4.62, 0.49)) * scale(1.2, 1.8));
    }
    for (name, _, instances) in art.iter_mut() {
        match *name {
            "rain_spout" => instances.append(&mut masks),
            "rain_vines" => instances.append(&mut ivy),
            _ => (),
        }
    }
    art.push(("rain_niche", niche(), bays));
    art.push(("rain_vault", shell(), roofs));
    dress_gallery(art);
}
