//! Turns every solid of the blockout into architecture according to its [`Look`].

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::math::{Rng, smoothstep};
use slm_level::{Look, Shape, Solid, layout, terrain};

use crate::kit::noise::{fbm2, noise2, seed_at};
use crate::kit::poly::{NX, PX};
use crate::kit::{
    Canvas, Mat, Moulding, Poly, RowUv, Skin, Tag, arc_path, at, basis, lathe, moulding,
};
use crate::masonry::{
    Arch, ColumnSpec, Facing, Opening, RISER_DEPTH, Wall, collar, column, debris, pave_disc,
    pave_rect, riser, stone_tint,
};
use crate::organic::{
    Rocks, boulder, circle, drip, hanging_rock, ivy_curtain, ivy_patch, root, rune, stroke,
};
use crate::{SUN, camp, temple};

/// Only tall columns retain their capitals. The instancer uses the same
/// proportion as the individual mesh builder to preserve broken silhouettes.
pub fn intact_column(shape: Shape) -> bool {
    matches!(shape, Shape::Cylinder(radius, half) if half * 2.0 > radius * 10.5)
}

/// Art of one solid in world space.
pub fn dress(solid: &Solid) -> Canvas {
    let mut canvas = Canvas::default();
    let r = &mut Rng::new(seed_at(solid.position, 11));
    match (solid.look, solid.shape) {
        (Look::Floor, Shape::Box(h)) => floor(&mut canvas, solid, h, r),
        (Look::RoundFloor, Shape::Cylinder(radius, h)) => {
            round_floor(&mut canvas, solid, radius, h, r)
        }
        (Look::Wall, Shape::Box(h)) => wall(&mut canvas, solid, h, r),
        (Look::GlyphWall, Shape::Box(h)) => glyph_wall(&mut canvas, solid, h, r),
        (Look::LeaningSlab, Shape::Box(h)) => leaning_slab(&mut canvas, solid, h, r),
        (Look::Rubble, Shape::Box(h)) => rubble(&mut canvas, solid, h, r),
        (Look::LowWall, Shape::Box(h)) => low_wall(&mut canvas, solid, h, r),
        (Look::Column, Shape::Cylinder(radius, h)) => {
            let height = h * 2.0;
            let base = solid.position - Vec3::Y * h;
            let whole = intact_column(solid.shape);
            let band = (seed_at(solid.position, 5) % 4) as u32;
            column(
                &mut canvas,
                base,
                ColumnSpec {
                    radius,
                    height,
                    whole,
                    band,
                    remote: false,
                },
                r,
            );
        }
        (Look::Dais, Shape::Cylinder(radius, h)) => dais(&mut canvas, solid, radius, h, r),
        (Look::Dais, Shape::Box(h)) => altar(&mut canvas, solid, h, r),
        (Look::RockCliff, Shape::Box(h)) => rock_cliff(&mut canvas, solid, h, r),
        (Look::Facade, Shape::Box(h)) => temple::facade(&mut canvas, solid, h, r),
        (Look::Lintel, Shape::Box(h)) => temple::lintel(&mut canvas, solid, h, r),
        (Look::Crate, Shape::Box(h)) => {
            let xf = Mat4::from_rotation_translation(solid.rotation, solid.position);
            canvas.place(&camp::crate_model(h.x, seed_at(solid.position, 2)), xf);
        }
        (Look::Machine, Shape::Cylinder(radius, h)) => {
            camp::drill_body(&mut canvas, solid.position - Vec3::Y * h, radius, h * 2.0)
        }
        (Look::Railing, Shape::Box(h)) => railing(&mut canvas, solid, h, r),
        (look, shape) => unreachable!("{look:?} never uses {shape:?}"),
    }
    canvas
}

fn frame_of(solid: &Solid) -> Mat4 {
    Mat4::from_rotation_translation(solid.rotation, solid.position)
}

/// Height above the base of a wall at which people walk next to it.
fn floor_beside(solid: &Solid, h: Vec3) -> f32 {
    let base = solid.position.y - h.y;
    let reach = h.x.max(h.z) + 0.8;
    layout()
        .solids
        .iter()
        .filter(|s| matches!(s.look, Look::Floor | Look::RoundFloor))
        .filter(|s| {
            let d = (solid.position - s.position).abs();
            let half = match s.shape {
                Shape::Box(b) => Vec2::new(b.x, b.z),
                Shape::Cylinder(radius, _) => Vec2::splat(radius),
            };
            d.x < half.x + reach.min(1.6) && d.z < half.y + reach
        })
        .map(|s| s.top() - base)
        .filter(|t| *t < h.y)
        .fold(0.0, f32::max)
}

// --- Floors ---------------------------------------------------------------------------------

/// Edge stones, broken side courses and whatever hangs below a rectangular slab.
fn floor(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let c = solid.position;
    // Floors that run under a round one lie a hair lower, or both would flicker.
    let top = solid.top()
        - if matches!(solid.name, "corridor_floor" | "hall_floor" | "exit_passage") {
            0.006
        } else {
            0.0
        };
    let (min, max) = (
        Vec2::new(c.x - h.x, c.z - h.z),
        Vec2::new(c.x + h.x, c.z + h.z),
    );
    deck(canvas, min, max, top, h.y * 2.0, r);
    if solid.name == "slab_slide" {
        // Seen almost end-on after the slide, the wall borrows the paving for its first signs.
        let frame = at(Vec3::new(c.x, top + 0.012, min.y)) * Mat4::from_rotation_x(-FRAC_PI_2);
        let mesh = canvas.on(Mat::Glyph);
        for (x, z) in [(-0.2, -6.8), (0.6, -4.1), (1.45, -1.6)] {
            for (offset, size) in [(0.0, 0.70), (0.44, 0.48)] {
                let tip = Vec2::new(x, z + offset);
                let left = tip - Vec2::new(1.1, 0.44) * size;
                let right = tip + Vec2::new(0.84, -0.9) * size;
                stroke(mesh, frame, &[left, tip, right], 0.11, false);
            }
        }
    }
    match solid.name {
        "soren_balcony" | "hall_floor" | "tower_balcony" | "aqueduct" => {}
        "corridor_floor" | "upper_terrace" => {
            let extent = move |a: f32| {
                let d = Vec2::from_angle(a).abs();
                (h.x / d.x.max(1e-3))
                    .min(h.z / d.y.max(1e-3))
                    .min(h.x.max(h.z))
                    * 0.96
            };
            let base = Vec3::new(c.x, top - h.y * 2.0 + 0.5, c.z);
            let depth = if h.x > 4.0 { 17.0 } else { 9.0 };
            hanging_rock(
                canvas,
                base,
                &extent,
                depth,
                (h.x * h.z * 1.0) as usize + 14,
                r,
            );
            dangling(canvas, min, max, base.y - 0.3, r);
        }
        _ => {
            viaduct(canvas, min, max, top - h.y * 2.0, r);
            dangling(canvas, min, max, top - h.y * 2.0, r);
        }
    }
}

/// Paved top with a coping of bigger stones and two or three ragged courses on every side.
pub fn deck(canvas: &mut Canvas, min: Vec2, max: Vec2, top: f32, thickness: f32, r: &mut Rng) {
    let edge = 0.62;
    pave_rect(canvas, min + edge, max - edge, top, r);
    let sides = [
        (Vec2::new(min.x, max.y), Vec2::new(max.x, max.y), Vec3::Z),
        (Vec2::new(max.x, max.y), Vec2::new(max.x, min.y), Vec3::X),
        (
            Vec2::new(max.x, min.y),
            Vec2::new(min.x, min.y),
            Vec3::NEG_Z,
        ),
        (
            Vec2::new(min.x, min.y),
            Vec2::new(min.x, max.y),
            Vec3::NEG_X,
        ),
    ];
    for (from, to, out) in sides {
        let length = from.distance(to);
        let along = (to - from) / length;
        let right = Vec3::new(along.x, 0.0, along.y);
        let frame = |y: f32| {
            Mat4::from_cols(
                right.extend(0.0),
                Vec3::Y.extend(0.0),
                out.extend(0.0),
                Vec3::new(from.x, y, from.y).extend(1.0),
            )
        };
        // Coping: the stones people step on at the very edge.
        let lip = 0.34;
        let mut x = 0.0;
        while x < length - 0.01 {
            let mut end = x + r.range(1.0, 1.9);
            if length - end < 0.6 {
                end = length;
            }
            let drop = r.range(0.0, 0.022);
            let mut p = Poly::span(
                Vec3::new(x + 0.008, -lip, -edge + 0.01),
                Vec3::new(end - 0.008, -drop, r.range(-0.015, 0.02)),
            );
            // Mitre at the corners so neighbouring runs do not overlap.
            if x == 0.0 {
                p.clip_tagged(Vec3::new(-1.0, 0.0, -1.0).normalize(), -0.006, Tag::Skin);
            }
            if end == length {
                p.clip_tagged(
                    Vec3::new(1.0, 0.0, -1.0).normalize(),
                    length / 2f32.sqrt() - 0.006,
                    Tag::Skin,
                );
            }
            if r.unit() < 0.55 {
                // Broken outer edge: bites stay below 5 cm on the walkable face.
                let (at_x, side) = if r.unit() < 0.5 {
                    (x, -1.0)
                } else {
                    (end, 1.0)
                };
                let bite = Vec3::new(side * r.range(0.0, 0.7), r.range(0.25, 0.6), 1.0).normalize();
                let corner = Vec3::new(at_x, 0.0, 0.0);
                p.clip(bite, bite.dot(corner) - r.range(0.0, 0.10));
            }
            let skin = Skin {
                wear: 0.05,
                ..Skin::tinted(stone_tint(r) * 1.02, 0.035)
            }
            .shuffled(r);
            p.emit(canvas.on(Mat::Slab), frame(top), &skin);
            x = end;
        }
        // Courses below, ragged along their lower edge.
        let depth = (thickness - lip).max(0.3);
        let seed = (r.next_u64() & 0xffff) as u32;
        let ragged = move |x: f32| {
            let n = noise2(Vec2::new(x * 0.8, 0.0), seed) * 0.5 + 0.5;
            (depth * 0.75 * smoothstep(0.45, 0.95, n), depth)
        };
        Facing {
            frame: frame(top - thickness) * at(Vec3::Z * 0.07),
            size: Vec2::new(length, depth),
            course: 0.46,
            block: (0.7, 1.5),
            depth: 0.7,
            relief: 0.24,
            missing: 0.06,
            span: &ragged,
            openings: &[],
            tint: Vec3::splat(0.93),
            thick: true,
        }
        .build(canvas, r);
        for _ in 0..(length * 0.28) as usize {
            let x = r.range(0.3, length - 0.3);
            let p = frame(top - lip * r.range(0.7, 1.0)).transform_point3(Vec3::new(x, 0.0, 0.06));
            ivy_curtain(canvas, p, out, r.range(0.8, 1.6), r.range(0.9, 2.6), r);
        }
    }
    let core = Poly::span(
        Vec3::new(min.x + 0.35, top - thickness + 0.12, min.y + 0.35),
        Vec3::new(max.x - 0.35, top - 0.12, max.y - 0.35),
    );
    core.emit(
        canvas.on(Mat::Ashlar),
        Mat4::IDENTITY,
        &Skin::tinted(Vec3::splat(0.55), 0.0),
    );
}

/// Roots under a platform.
fn dangling(canvas: &mut Canvas, min: Vec2, max: Vec2, y: f32, r: &mut Rng) {
    let size = max - min;
    let count = ((size.x + size.y) * 0.9) as usize;
    for _ in 0..count {
        let t = Vec2::new(r.unit(), r.unit());
        let p = min + size * (Vec2::splat(0.06) + t * 0.88);
        let out = (p - (min + max) * 0.5) / size;
        let start = Vec3::new(p.x, y + 0.25, p.y);
        root(
            canvas,
            start,
            Vec3::new(out.x, -1.2, out.y),
            r.range(1.4, 4.2),
            r.range(0.03, 0.10),
            r,
        );
    }
}

/// Pier and springing arches that once carried the causeway. The deck ends where they broke.
pub fn viaduct(canvas: &mut Canvas, min: Vec2, max: Vec2, underside: f32, r: &mut Rng) {
    let (half_w, length) = ((max.x - min.x) * 0.5, max.y - min.y);
    let center = (min + max) * 0.5;
    let pier = (length * 0.36).clamp(1.8, 4.2);
    let reach = (length - pier) * 0.5;
    let ring = 0.55;
    let spring = underside - reach - ring;
    let width = half_w * 0.88;
    // Side elevation: +X of these frames runs along Z.
    for side in [1.0f32, -1.0] {
        let out = Vec3::X * side;
        let right = Vec3::Y.cross(out);
        let origin = Vec3::new(center.x, spring, center.y) + out * width - right * length * 0.5;
        let frame = Mat4::from_cols(
            right.extend(0.0),
            Vec3::Y.extend(0.0),
            out.extend(0.0),
            origin.extend(1.0),
        );
        let openings = [0.0, length].map(|x| Opening {
            center: Vec2::new(x, 0.0),
            radius: reach + ring * 0.92,
            bottom: -1.0,
        });
        let height = underside - spring + 0.15;
        Facing {
            frame,
            size: Vec2::new(length, height),
            course: 0.5,
            block: (0.7, 1.25),
            depth: 0.4,
            relief: 0.08,
            missing: 0.02,
            span: &|_| (0.0, height),
            openings: &openings,
            tint: Vec3::splat(0.95),
            thick: false,
        }
        .build(canvas, r);
    }
    let ribs = (width / 1.3).round().max(2.0) as usize;
    for end in [1.0f32, -1.0] {
        // In this frame +X points along `end` Z, so the quarter starts at the pier (PI).
        let right = Vec3::Z * end;
        let frame = Mat4::from_cols(
            right.extend(0.0),
            Vec3::Y.extend(0.0),
            right.cross(Vec3::Y).extend(0.0),
            Vec3::new(center.x, spring, center.y + end * length * 0.5).extend(1.0),
        );
        for k in 0..ribs {
            let z = |i: usize| -width + 2.0 * width * i as f32 / ribs as f32;
            // Outer ribs reach a stone further than the others: a torn, not a cut, end.
            let from = FRAC_PI_2 - r.range(-0.10, 0.22);
            Arch::full(frame, reach, ring, (z(k) + 0.01, z(k + 1) - 0.01))
                .broken(from, PI)
                .build(canvas, r);
        }
    }
    let foot = -31.0;
    pier_shaft(
        canvas,
        Vec3::new(center.x, spring, center.y),
        Vec2::new(width, pier * 0.5),
        foot,
        r,
    );
}

/// Tapering pier that sinks into the sea of clouds, banded with string courses.
pub fn pier_shaft(canvas: &mut Canvas, top: Vec3, half: Vec2, foot: f32, r: &mut Rng) {
    let stages = ((top.y - foot) / 6.5).ceil() as usize;
    let mut y1 = top.y + 0.02;
    for s in 0..stages {
        let y0 = (y1 - 6.5).max(foot);
        let grow = 1.0 + 0.07 * s as f32;
        let hw = half * grow;
        // Only the first stages are close enough to deserve real blocks.
        if s < 2 {
            for (out, w, d) in [
                (Vec3::X, hw.y, hw.x),
                (Vec3::NEG_X, hw.y, hw.x),
                (Vec3::Z, hw.x, hw.y),
                (Vec3::NEG_Z, hw.x, hw.y),
            ] {
                let right = Vec3::Y.cross(out);
                let origin = Vec3::new(top.x, y0, top.z) + out * d - right * w;
                let frame = Mat4::from_cols(
                    right.extend(0.0),
                    Vec3::Y.extend(0.0),
                    out.extend(0.0),
                    origin.extend(1.0),
                );
                let height = y1 - y0;
                Facing {
                    frame,
                    size: Vec2::new(w * 2.0, height),
                    course: 0.62,
                    block: (0.8, 1.5),
                    depth: 0.35,
                    relief: 0.07,
                    missing: 0.03,
                    span: &|_| (0.0, height),
                    openings: &[],
                    tint: Vec3::splat(0.94 - 0.06 * s as f32),
                    thick: false,
                }
                .build(canvas, r);
            }
        }
        let inset = if s < 2 { 0.15 } else { 0.0 };
        let core = Poly::span(
            Vec3::new(top.x - hw.x + inset, y0, top.z - hw.y + inset),
            Vec3::new(top.x + hw.x - inset, y1 + 0.3, top.z + hw.y - inset),
        );
        core.emit(
            canvas.on(Mat::Ashlar),
            Mat4::IDENTITY,
            &Skin::tinted(Vec3::splat(if s < 2 { 0.6 } else { 0.88 }), 0.0),
        );
        // String course.
        let b = Vec3::new(hw.x + 0.16, 0.16, hw.y + 0.16);
        Poly::span(
            Vec3::new(top.x, y0, top.z) - b,
            Vec3::new(top.x, y0, top.z) + b,
        )
        .emit(
            canvas.on(Mat::Stone),
            Mat4::IDENTITY,
            &Skin::tinted(stone_tint(r), 0.05).shuffled(r),
        );
        y1 = y0;
        if y0 <= foot {
            break;
        }
    }
    for _ in 0..4 {
        let side = if r.unit() < 0.5 { -1.0 } else { 1.0 };
        let p = Vec3::new(
            top.x + side * half.x,
            top.y - r.range(0.5, 4.0),
            top.z + r.range(-0.8, 0.8) * half.y,
        );
        ivy_patch(canvas, p, Vec3::X * side, r.range(1.4, 2.6), r);
    }
}

fn round_floor(canvas: &mut Canvas, solid: &Solid, radius: f32, h: f32, r: &mut Rng) {
    let c = solid.position;
    let top = solid.top();
    let center = Vec2::new(c.x, c.z);
    let inner = radius - 0.02;
    if solid.name == "arena_floor" {
        pave_disc(
            canvas,
            center,
            inner,
            false,
            top,
            &[(3.6, 4.3, 3), (8.6, 9.5, 0), (14.6, 15.3, 1)],
            r,
        );
        temple::arena_inlay(canvas, Vec3::new(c.x, top, c.z));
    } else {
        pave_disc(
            canvas,
            center,
            inner,
            false,
            top,
            &[(2.35, 2.85, 3), (6.3, 6.9, 0)],
            r,
        );
        sanctum_inlay(canvas, Vec3::new(c.x, top, c.z));
    }
    riser(
        canvas,
        Vec3::new(c.x, top - 0.55, c.z),
        radius + 0.02,
        0.50,
        r,
    );
    let depth = if radius > 12.0 { 27.0 } else { 19.0 };
    let extent =
        move |a: f32| radius * (1.0 + 0.10 * (a * 3.0).sin() + 0.06 * (a * 7.0 + 1.0).sin());
    let mut rocks = Rocks::default();
    rocks.hang(
        Vec3::new(c.x, top - 0.7, c.z),
        &extent,
        depth,
        (radius * radius * 0.32) as usize + 16,
        r,
    );
    // Rim crags stand proud of the masonry so the island reads as torn from the ground.
    let rim = (radius * 2.4) as usize;
    for i in 0..rim {
        let a = (i as f32 + r.range(-0.3, 0.3)) / rim as f32 * TAU;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let size = r.range(1.3, 2.4);
        let p = Vec3::new(c.x, top - r.range(0.9, 2.2), c.z) + d * (radius + r.range(-0.4, 0.6));
        rocks.crag(p, Vec3::new(size, r.range(2.5, 6.0), size), -d * 1.6, r);
    }
    rocks.emit(canvas);
    for i in 0..(radius * 2.2) as usize {
        let a = i as f32 * 2.4;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let start = Vec3::new(c.x, top - h * 1.4, c.z) + d * radius * r.range(0.75, 1.02);
        root(
            canvas,
            start,
            d * 0.6 - Vec3::Y,
            r.range(2.0, 6.0),
            r.range(0.05, 0.16),
            r,
        );
    }
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU + 0.5;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let p = Vec3::new(c.x, top - 6.2, c.z) + d * (radius * 0.98);
        floating_tablet(canvas, p, d, 3.6, i, r);
    }
}

/// Crag with a dressed face that carries a glowing rune and leaks aether.
pub fn floating_tablet(
    canvas: &mut Canvas,
    p: Vec3,
    out: Vec3,
    size: f32,
    kind: usize,
    r: &mut Rng,
) {
    let frame = basis(p, out, Vec3::Y);
    let mut slab = Poly::cuboid(Vec3::new(size * 0.52, size * 0.72, size * 0.35));
    slab.chip(5, size * 0.30, r);
    let skin = Skin {
        tint: Vec3::new(0.92, 0.94, 0.98),
        bevel: size * 0.05,
        wear: 0.08,
        ..Skin::default()
    };
    slab.emit(
        canvas.on(Mat::Rock),
        frame * at(Vec3::Z * -size * 0.35),
        &skin,
    );
    rune(
        canvas.on(Mat::Aether),
        frame * at(Vec3::Z * 0.03),
        size * 0.82,
        kind,
    );
    let foot = frame.transform_point3(Vec3::new(0.0, -size * 0.55, 0.08));
    drip(
        canvas.on(Mat::Aether),
        foot,
        size * r.range(1.0, 1.9),
        size * 0.030,
        r,
    );
}

/// Thin aether lines set into the sanctum floor: they lead from the pod to the door.
fn sanctum_inlay(canvas: &mut Canvas, c: Vec3) {
    let frame = Mat4::from_cols(
        Vec3::X.extend(0.0),
        Vec3::NEG_Z.extend(0.0),
        Vec3::Y.extend(0.0),
        (c + Vec3::Y * 0.012).extend(1.0),
    );
    let mesh = canvas.on(Mat::Glyph);
    stroke(mesh, frame, &circle(Vec2::ZERO, 2.22, 72), 0.035, true);
    for x in [-0.32f32, 0.32] {
        stroke(
            mesh,
            frame,
            &[Vec2::new(x, 2.95), Vec2::new(x, 6.2)],
            0.035,
            false,
        );
        stroke(
            mesh,
            frame,
            &[Vec2::new(x, 7.0), Vec2::new(x, 9.3)],
            0.035,
            false,
        );
    }
}

// --- Walls ----------------------------------------------------------------------------------

fn wall(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let base = solid.position - Vec3::Y * h.y;
    let (length, thickness, turn) = if h.x >= h.z {
        (h.x, h.z, 0.0)
    } else {
        (h.z, h.x, FRAC_PI_2)
    };
    let frame = Mat4::from_rotation_translation(solid.rotation * Quat::from_rotation_y(turn), base);
    // The garden wall is founded deep in the hillside. Its socle belongs at the
    // surface beside the shrine, above the buried foundation courses.
    let floor = if solid.name == "garden_divide" {
        terrain::height(base.x, base.z) - base.y
    } else {
        floor_beside(solid, h)
    };
    // The visible top never looks reachable: it stays above the highest ledge Silver can grab.
    let spare = (h.y * 2.0 - floor - slm_level::metrics::LEDGE_REACH - 0.4).max(0.0);
    // Carry the sculpted order on the occupied side. On the backs of the
    // galleries and rotundas only the stone courses are seen, from afar.
    let gallery = |spacing| {
        if base.x < 0.0 {
            [Some(spacing), None]
        } else {
            [None, Some(spacing)]
        }
    };
    let (ruin, bays) = match solid.name {
        "sanctum_wall" => {
            // Keep a full bearing course under every surviving sector of the dome.
            let a = base.x.atan2(base.z - slm_level::SANCTUM_Z);
            let loss = 1.0 - crate::sanctum::dome_stands(a, 0.05);
            (spare.min(2.8) * loss, [Some(length * 2.0), None])
        }
        "corridor_wall_w" | "corridor_wall_e" => (spare.min(1.1), gallery(3.25)),
        "arena_wall" => (spare.min(2.4), [Some(length * 2.0), None]),
        "hall_wall_w" | "hall_wall_e" => (spare.min(2.0), gallery(3.8)),
        "exit_wall_w" | "exit_wall_e" => (spare.min(1.3), gallery(3.0)),
        "exit_shoulder_w" | "exit_shoulder_e" => (0.0, [None, None]),
        _ => (spare.min(1.3), [Some(3.0), Some(3.0)]),
    };
    // The sun breaks into the sanctum over a collapsed stretch behind the pod.
    let sun = Vec2::new(SUN.x, SUN.z).normalize();
    let breach = move |p: Vec3| {
        if solid.name == "sanctum_wall" {
            let d = Vec2::new(p.x, p.z - slm_level::SANCTUM_Z);
            smoothstep(0.80, 0.97, d.normalize_or_zero().dot(sun))
        } else {
            0.0
        }
    };
    let ring = matches!(solid.name, "sanctum_wall" | "arena_wall");
    let wall = Wall {
        frame,
        // Straight walls end just inside the arches they run into; those of the rings overlap.
        length: length * 2.0 - if ring { 0.0 } else { 0.12 },
        shared_end: [1.0, -1.0].map(|side| {
            // Leave a capital on each side of the doors, but only one at
            // the overlapping ends of two sectors of the same ring.
            let offset = Vec3::X * (side * length);
            let end = solid.position + solid.rotation * offset;
            ring && layout().solids.iter().any(|other| {
                other.name == solid.name
                    && end.distance_squared(other.position - other.rotation * offset) < 1.0
            })
        }),
        height: h.y * 2.0,
        thickness: thickness * 2.0,
        floor,
        ruin,
        collapse: &breach,
        bays,
        frieze: match solid.name {
            "sanctum_wall" => 0,
            "arena_wall" => 3,
            "hall_wall_w" | "hall_wall_e" => 2,
            _ => 1,
        },
        openings: &[],
        seed: 91,
    };
    wall.build(canvas, r);
    // Ivy on the outside and in a few inner corners.
    for _ in 0..(length * 0.9) as usize {
        let side = if r.unit() < 0.72 { -1.0 } else { 1.0 };
        let p = frame.transform_point3(Vec3::new(
            r.range(-0.9, 0.9) * length,
            floor + r.range(0.6, (h.y * 2.0 - floor) * 0.75),
            side * (thickness - 0.02),
        ));
        ivy_patch(
            canvas,
            p,
            frame.transform_vector3(Vec3::Z * side),
            r.range(1.0, 2.2),
            r,
        );
    }
}

/// Smooth wall whose glyph bands race in the direction of the run (-Z).
fn glyph_wall(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let c = solid.position;
    let inner = if c.x > 0.0 { -1.0 } else { 1.0 };
    let floor = if solid.name == "glyph_wall" {
        -0.3
    } else {
        4.0
    };
    let bottom = c.y - h.y;
    let height = h.y * 2.0;
    let length = h.z * 2.0;
    for side in [inner, -inner] {
        let out = Vec3::X * side;
        let right = Vec3::Y.cross(out);
        let origin = Vec3::new(c.x + side * h.x, bottom, c.z) - right * h.z;
        let frame = Mat4::from_cols(
            right.extend(0.0),
            Vec3::Y.extend(0.0),
            out.extend(0.0),
            origin.extend(1.0),
        );
        let run = side == inner;
        let seed = if run { 41 } else { 42 };
        let drop = floor - bottom;
        let span = move |x: f32| {
            let low = noise2(Vec2::new(x * 0.55, 3.0), seed) * 0.5 + 0.5;
            let end = smoothstep(1.6, 0.0, x.min(length - x));
            let high = fbm2(Vec2::new(x * 0.5, 9.0), seed, 2) * 0.5 + 0.5;
            (
                (drop - 0.5) * smoothstep(0.35, 0.85, low + end * 0.5),
                height - 0.9 * smoothstep(0.5, 0.8, high),
            )
        };
        Facing {
            frame,
            size: Vec2::new(length, height),
            course: if run { 0.90 } else { 0.56 },
            block: if run { (1.6, 2.7) } else { (0.8, 1.4) },
            depth: 0.48,
            relief: if run { 0.012 } else { 0.14 },
            missing: if run { 0.0 } else { 0.03 },
            span: &span,
            openings: &[],
            tint: if run {
                Vec3::new(0.93, 0.95, 1.0)
            } else {
                Vec3::splat(0.95)
            },
            thick: true,
        }
        .build(canvas, r);
        if run {
            glyph_bands(canvas, frame, floor - bottom, length, side);
        } else {
            for _ in 0..12 {
                let p = frame.transform_point3(Vec3::new(
                    r.range(1.0, length - 1.0),
                    r.range(drop, height - 1.0),
                    0.0,
                ));
                ivy_patch(canvas, p, out, r.range(1.2, 2.4), r);
            }
        }
    }
    // Ends and broken crest.
    for end in [1.0f32, -1.0] {
        let mut y = bottom + (floor - bottom) * 0.5;
        while y < c.y + h.y - 0.5 {
            let mut p = Poly::span(
                Vec3::new(c.x - h.x + 0.02, y, c.z + end * h.z - 0.3),
                Vec3::new(c.x + h.x - 0.02, y + 0.88, c.z + end * h.z + 0.3),
            );
            p.chip(3, 0.28, r);
            // Ragged beyond the collider only along the run, where it reads as a torn edge.
            p.shift(Vec3::Z * -end * r.range(0.28, 0.5));
            p.emit(
                canvas.on(Mat::Stone),
                Mat4::IDENTITY,
                &Skin::tinted(stone_tint(r), 0.035).shuffled(r),
            );
            y += 0.9;
        }
    }
    // Piers hold the wall from outside, away from the run.
    let foot = Vec3::new(c.x + -inner * 0.55, bottom + 1.6, c.z);
    let mut rocks = Rocks::default();
    for dz in [-0.62, 0.0, 0.62] {
        let p = foot + Vec3::Z * dz * h.z;
        rocks.crag(
            p,
            Vec3::new(1.0, r.range(4.0, 7.5), 1.5),
            Vec3::new(0.0, 0.0, r.range(-1.0, 1.0)),
            r,
        );
    }
    rocks.emit(canvas);
    for _ in 0..9 {
        let p = Vec3::new(
            c.x + r.range(-0.4, 0.4),
            bottom + 0.9,
            c.z + r.range(-0.9, 0.9) * h.z,
        );
        root(
            canvas,
            p,
            Vec3::new(-inner * 0.3, -1.0, 0.0),
            r.range(1.6, 4.0),
            r.range(0.03, 0.09),
            r,
        );
    }
}

/// Bands of light: rails, chevrons that grow denser towards the exit and running signs.
/// `floor` is the height of the walkway over the origin of `frame`.
fn glyph_bands(canvas: &mut Canvas, frame: Mat4, floor: f32, length: f32, side: f32) {
    // Local x runs with the player when the wall stands on the left (`side` > 0), against otherwise.
    let to_local = |x: f32, y: f32| Vec2::new(if side > 0.0 { x } else { length - x }, y);
    let lift = frame * at(Vec3::Z * 0.014);
    let mesh = canvas.on(Mat::Glyph);
    let mut line = |points: &[Vec2], width: f32, closed: bool| {
        // Points are given along the run; keep the winding facing outwards after mirroring.
        let mapped: Vec<Vec2> = points.iter().map(|p| to_local(p.x, p.y)).collect();
        stroke(mesh, lift, &mapped, width, closed);
    };
    let (low, high) = (floor + 0.62, floor + 2.12);
    for (y, w) in [
        (low, 0.075),
        (low - 0.14, 0.025),
        (high, 0.075),
        (high + 0.14, 0.025),
    ] {
        let steps = (length / 1.0) as usize;
        let points: Vec<Vec2> = (0..=steps)
            .map(|i| Vec2::new(0.35 + (length - 0.7) * i as f32 / steps as f32, y))
            .collect();
        line(&points, w, false);
    }
    let mid = (low + high) * 0.5;
    let mut x = 1.0;
    let mut i = 0;
    while x < length - 0.9 {
        if i % 4 == 3 {
            // Winged eye between groups of arrows.
            line(&circle(Vec2::new(x, mid), 0.30, 24), 0.05, true);
            line(&circle(Vec2::new(x, mid), 0.10, 12), 0.05, true);
            line(
                &[
                    Vec2::new(x - 0.62, mid + 0.42),
                    Vec2::new(x - 0.36, mid + 0.12),
                ],
                0.04,
                false,
            );
            line(
                &[
                    Vec2::new(x - 0.62, mid - 0.42),
                    Vec2::new(x - 0.36, mid - 0.12),
                ],
                0.04,
                false,
            );
            x += 1.05;
        } else {
            for k in 0..2 {
                let (cx, s) = (x + k as f32 * 0.24, 0.52 - 0.16 * k as f32);
                line(
                    &[
                        Vec2::new(cx - s * 0.62, mid + s),
                        Vec2::new(cx, mid),
                        Vec2::new(cx - s * 0.62, mid - s),
                    ],
                    0.085,
                    false,
                );
            }
            x += 0.82;
        }
        i += 1;
    }
    // Footprint-high ticks below the lower rail.
    let mut x = 0.6;
    while x < length - 0.4 {
        line(
            &[Vec2::new(x, low - 0.24), Vec2::new(x + 0.16, low - 0.42)],
            0.03,
            false,
        );
        x += 0.42;
    }
}

/// Fallen lintel pinned between rubble: level underside, tilted wreckage on top.
fn leaning_slab(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let c = solid.position;
    let (low, high) = (c.y - h.y, c.y + h.y);
    let floor = if solid.name == "leaning_slab" {
        -0.3
    } else {
        4.0
    };
    // The lintel itself: one carved beam cracked in two, sagging at the crack.
    let beam = 1.02;
    let crack = r.range(-0.5, 0.5);
    for (x0, x1, sag) in [(-h.x, crack - 0.03, -1.0f32), (crack + 0.05, h.x, 1.0)] {
        let mut p = Poly::span(
            Vec3::new(x0, 0.0, -h.z * 0.92),
            Vec3::new(x1, beam, h.z * 0.92),
        );
        let inner = if sag < 0.0 { x1 } else { x0 };
        let n = Vec3::new(-sag, 0.22 * r.range(-1.0, 1.0), 0.18 * r.range(-1.0, 1.0)).normalize();
        p.clip(n, n.dot(Vec3::new(inner, beam * 0.5, 0.0)));
        p.chip(2, 0.30, r);
        // Lift the far end a finger: enough to look fallen, never enough to look passable.
        let tilt = Mat4::from_rotation_z(sag * 0.012);
        let xf = at(Vec3::new(c.x, low + 0.02, c.z)) * tilt;
        p.emit(
            canvas.on(Mat::Stone),
            xf,
            &Skin {
                wear: 0.07,
                ..Skin::tinted(Vec3::new(1.0, 0.96, 0.90), 0.05)
            }
            .shuffled(r),
        );
        for (z, out) in [(h.z * 0.92, Vec3::Z), (-h.z * 0.92, Vec3::NEG_Z)] {
            let (a, b) = (x0 + 0.35, x1 - 0.35);
            let path = [
                (
                    xf.transform_point3(Vec3::new(a, 0.24, z + z.signum() * 0.012)),
                    out,
                ),
                (
                    xf.transform_point3(Vec3::new(b, 0.24, z + z.signum() * 0.012)),
                    out,
                ),
            ];
            // Turn the frieze back into the lintel and catch light along both lips.
            let profile = [
                Vec2::new(-0.06, -0.05),
                Vec2::new(0.06, -0.05),
                Vec2::new(0.06, 0.0),
                Vec2::new(0.025, 0.035),
                Vec2::new(0.025, 0.525),
                Vec2::new(0.06, 0.56),
                Vec2::new(0.06, 0.61),
                Vec2::new(-0.06, 0.61),
            ];
            moulding(
                canvas.on(Mat::Trim),
                &Moulding {
                    path: &path,
                    profile: &profile,
                    up: xf.transform_vector3(Vec3::Y),
                    uv: RowUv::Frieze(2),
                    color: [1.0; 4],
                    caps: true,
                },
            );
        }
    }
    // Wreckage leaning on top of it: pieces of coursed wall at conflicting angles.
    let space = high - (low + beam);
    let pieces = [
        (-0.58f32, 0.23f32, 0.95f32, 0.80f32),
        (0.18, -0.30, 0.80, 0.95),
        (0.70, 0.12, 1.0, 0.55),
        (-0.12, 0.10, 0.52, 0.60),
    ];
    for (i, (x, roll, tall, wide)) in pieces.into_iter().enumerate() {
        let height = space * tall * 0.94;
        let half = Vec3::new(h.x * 0.36 * wide, height * 0.5, h.z * r.range(0.42, 0.62));
        let mut outline = Poly::cuboid(half);
        let cuts: Vec<(Vec3, f32)> = (0..3)
            .map(|_| {
                let n = Vec3::new(r.range(-1.0, 1.0), r.range(0.3, 1.0), r.range(-0.25, 0.25))
                    .normalize();
                (n, (n * half).length() * r.range(0.72, 0.95))
            })
            .collect();
        for (n, d) in &cuts {
            outline.clip(*n, *d);
        }
        let z = [0.12, -0.10, 0.05, -0.22][i] * h.z;
        let mut xf = at(Vec3::new(
            c.x + x * h.x,
            low + beam + height * 0.47,
            c.z + z,
        )) * Mat4::from_rotation_z(roll)
            * Mat4::from_rotation_x(r.range(-0.08, 0.08));
        // Keep every fragment inside the silhouette of the collider.
        let reach = outline
            .points
            .iter()
            .map(|q| xf.transform_point3(*q))
            .fold((0.0f32, 0.0f32), |a, q| {
                ((q.x - c.x).abs().max(a.0), q.y.max(a.1))
            });
        let side = (reach.0 - h.x).max(0.0) * -x.signum();
        xf = at(Vec3::new(side, -(reach.1 - high).max(0.0), 0.0)) * xf;
        wall_fragment(canvas, xf, half, &cuts, r);
    }
    // Cushions of rubble carry both ends, outside the sliding lane.
    for s in [-1.0f32, 1.0] {
        let x = c.x + s * (h.x - 0.32);
        // A corbel ties the broken masonry to the pier over the gap between
        // the deck and its outer supports. Leave the slide clearance intact.
        let mut seat = Poly::cuboid(Vec3::new(0.47, 0.76, h.z * 0.90));
        seat.clip(Vec3::new(-s, -0.62, 0.0).normalize(), 0.54);
        seat.emit(
            canvas.on(Mat::Stone),
            at(Vec3::new(c.x + s * (h.x - 0.08), floor + 0.40, c.z)),
            &Skin::tinted(Vec3::new(0.82, 0.78, 0.72), 0.045),
        );
        for k in 0..5 {
            let size = r.range(0.45, 0.75);
            let y = floor + (low - floor) * (k as f32 / 4.0) * 0.8 + 0.05;
            debris(
                canvas,
                Vec3::new(x + r.range(-0.12, 0.25) * s, y, c.z + r.range(-0.55, 0.55)),
                size,
                r,
            );
        }
        ivy_curtain(
            canvas,
            Vec3::new(c.x + s * h.x * 0.72, low + beam, c.z + h.z * 0.95),
            Vec3::Z,
            1.3,
            0.9,
            r,
        );
        // Pylons that hold the wreck from outside the walkway.
        pier_shaft(
            canvas,
            Vec3::new(c.x + s * (h.x + 0.75), low + beam * 0.4, c.z),
            Vec2::new(0.7, h.z * 1.15),
            -31.0,
            r,
        );
        let cap = Vec3::new(0.95, 0.35, h.z * 1.4);
        let p = Vec3::new(c.x + s * (h.x + 0.85), low + beam * 0.4 + 0.3, c.z);
        let mut detail = Rng::new(seed_at(p, 61));
        for side in [-1.0, 1.0] {
            let face = basis(p + Vec3::Z * cap.z * side, Vec3::Z * side, Vec3::Y);
            crate::masonry::rosette(canvas, face, 0.29);
        }
        // The same projecting drip survives on both of the broken supports.
        for (dy, reach) in [(0.39, 0.06), (0.48, 0.12)] {
            let mut lip = Poly::cuboid(Vec3::new(cap.x + reach, 0.05, cap.z + reach));
            lip.chip(3, 0.14, &mut detail);
            lip.emit(
                canvas.on(Mat::Stone),
                at(p + Vec3::Y * dy),
                &Skin::tinted(stone_tint(&mut detail), 0.018),
            );
        }
        let mut block = Poly::cuboid(cap);
        block.chip(3, 0.3, r);
        block.emit(
            canvas.on(Mat::Stone),
            at(p),
            &Skin::tinted(stone_tint(r), 0.05).shuffled(r),
        );
    }
    // A seam of aether under the beam marks the low passage from afar.
    let frame = Mat4::from_cols(
        Vec3::X.extend(0.0),
        Vec3::Z.extend(0.0),
        Vec3::NEG_Y.extend(0.0),
        Vec3::new(c.x, low + 0.012, c.z).extend(1.0),
    );
    let mesh = canvas.on(Mat::Glyph);
    for z in [-0.35f32, 0.35] {
        stroke(
            mesh,
            frame,
            &[Vec2::new(-2.4, z), Vec2::new(crack - 0.2, z)],
            0.05,
            false,
        );
        stroke(
            mesh,
            frame,
            &[Vec2::new(crack + 0.25, z), Vec2::new(2.4, z)],
            0.05,
            false,
        );
    }
}

/// Piece torn out of a wall: coursed blocks that share the broken outline given by `cuts`.
fn wall_fragment(canvas: &mut Canvas, xf: Mat4, half: Vec3, cuts: &[(Vec3, f32)], r: &mut Rng) {
    let mut damage = Rng::new(seed_at(xf.w_axis.truncate(), 37));
    let rows = (half.y * 2.0 / 0.56).round().max(1.0) as usize;
    let course = half.y * 2.0 / rows as f32;
    for row in 0..rows {
        let y = -half.y + row as f32 * course;
        let mut x = -half.x - r.range(0.0, 0.7);
        while x < half.x - 0.05 {
            let end = x + r.range(0.75, 1.35);
            let (a, b) = (
                x.max(-half.x),
                if half.x - end < 0.3 { half.x } else { end },
            );
            x = b;
            if b - a < 0.15 {
                continue;
            }
            // The torn rim loses whole corners of its blocks.
            let bite = r.range(0.0, 0.10);
            let mut p = Poly::span(
                Vec3::new(a + 0.004, y + 0.004, -half.z + r.range(0.0, 0.05)),
                Vec3::new(b - 0.004, y + course - 0.004, half.z - r.range(0.0, 0.05)),
            );
            for (n, d) in cuts {
                p.clip(*n, d - bite);
            }
            // The fracture runs through individual stones near the torn edge.
            // Cut a few of those blocks all the way through at a steeper angle.
            if row + 2 >= rows || a == -half.x || b == half.x {
                p.chip(3, 0.24, &mut damage);
                if damage.unit() < 0.55 {
                    let tilt = damage.range(-0.65, 0.65);
                    let n = Vec3::new(tilt, 1.0, 0.1).normalize();
                    let d = n.dot(Vec3::new((a + b) * 0.5, y + course, 0.0));
                    p.clip(n, d - damage.range(0.02, 0.14));
                }
            }
            if !p.is_empty() {
                p.emit(
                    canvas.on(Mat::Stone),
                    xf,
                    &Skin {
                        wear: 0.05,
                        ..Skin::tinted(stone_tint(r) * 0.98, 0.026)
                    }
                    .shuffled(r),
                );
            }
        }
    }
    let mut core = Poly::cuboid(half - Vec3::new(0.10, 0.10, 0.12));
    for (n, d) in cuts {
        core.clip(*n, d - 0.16);
    }
    if !core.is_empty() {
        core.emit(
            canvas.on(Mat::Stone),
            xf,
            &Skin::tinted(Vec3::splat(0.5), 0.0),
        );
    }
}

/// Collapsed vault stones across a corridor: a broken row that reads as knee to waist high.
fn rubble(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let c = solid.position;
    let base = c.y - h.y;
    let mut x = -h.x;
    while x < h.x - 0.05 {
        let mut w = r.range(0.75, 1.25);
        if h.x - (x + w) < 0.5 {
            w = h.x - x;
        }
        // Lower stone, then a tilted one on top so the crest stays within a hand of the collider.
        let low = r.range(0.46, 0.60);
        let mut p = Poly::span(
            Vec3::new(x + 0.01, 0.0, -h.z * 0.95),
            Vec3::new(x + w - 0.01, low, h.z * r.range(0.8, 0.98)),
        );
        p.chip(2, 0.22, r);
        p.emit(
            canvas.on(Mat::Stone),
            at(Vec3::new(c.x, base, c.z)),
            &Skin {
                wear: 0.06,
                ..Skin::tinted(stone_tint(r), 0.045)
            }
            .shuffled(r),
        );
        let tall = h.y * 2.0 - low;
        let mut q = Poly::span(
            Vec3::new(x + 0.04, 0.0, -h.z * 0.80),
            Vec3::new(x + w - 0.04, tall - 0.01, h.z * 0.78),
        );
        let n = Vec3::new(r.range(-0.35, 0.35), 1.0, r.range(-0.18, 0.30)).normalize();
        q.clip(n, n.dot(Vec3::new(x + w * 0.5, tall - 0.03, 0.0)));
        q.chip(2, 0.18, r);
        q.emit(
            canvas.on(Mat::Stone),
            at(Vec3::new(c.x, base + low, c.z)),
            &Skin {
                wear: 0.06,
                ..Skin::tinted(stone_tint(r), 0.045)
            }
            .shuffled(r),
        );
        x += w;
    }
    // Pebbles at the foot, flat enough to step on.
    for _ in 0..16 {
        let side = if r.unit() < 0.5 { 1.0 } else { -1.0 };
        let p = Vec3::new(
            c.x + r.range(-1.0, 1.0) * h.x * 0.94,
            base - 0.02,
            c.z + side * (h.z + r.range(0.05, 0.5)),
        );
        debris(canvas, p, r.range(0.08, 0.16), r);
    }
}

/// Garden wall used as cover: rough courses under a rounded coping.
fn low_wall(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let xf = frame_of(solid);
    let size = h * 2.0;
    let rows = [0.52, 0.42];
    let mut y = -h.y;
    for row in rows {
        let mut x = -h.x;
        while x < h.x - 0.02 {
            let mut end = x + r.range(0.55, 1.0);
            if h.x - end < 0.35 {
                end = h.x;
            }
            let mut p = Poly::span(
                Vec3::new(x + 0.006, y, -h.z + r.range(0.03, 0.07)),
                Vec3::new(end - 0.006, y + row, h.z - r.range(0.03, 0.07)),
            );
            if r.unit() < 0.35 {
                p.chip(1, 0.12, r);
            }
            p.emit(
                canvas.on(Mat::Stone),
                xf,
                &Skin::tinted(stone_tint(r) * 0.97, 0.035).shuffled(r),
            );
            x = end;
        }
        y += row;
    }
    let mut x = -h.x;
    while x < h.x - 0.02 {
        let mut end = x + r.range(0.9, 1.4);
        if h.x - end < 0.6 {
            end = h.x;
        }
        let mut p = Poly::span(
            Vec3::new(x + 0.006, y, -h.z),
            Vec3::new(end - 0.006, h.y - r.range(0.0, 0.02), h.z),
        );
        for z in [-1.0f32, 1.0] {
            let n = Vec3::new(0.0, 1.0, z * 1.1).normalize();
            p.clip_tagged(
                n,
                n.dot(Vec3::new(0.0, h.y - 0.015, z * h.z * 0.55)),
                Tag::Skin,
            );
        }
        p.chip((r.unit() < 0.5) as usize, 0.10, r);
        p.emit(
            canvas.on(Mat::Stone),
            xf,
            &Skin {
                wear: 0.05,
                ..Skin::tinted(stone_tint(r) * 1.02, 0.03)
            }
            .shuffled(r),
        );
        x = end;
    }
    for _ in 0..(size.x * 0.9) as usize {
        let side = if r.unit() < 0.5 { 1.0 } else { -1.0 };
        let p = xf.transform_point3(Vec3::new(
            r.range(-0.85, 0.85) * h.x,
            r.range(-0.1, 0.35) * h.y,
            side * h.z,
        ));
        ivy_patch(
            canvas,
            p,
            xf.transform_vector3(Vec3::Z * side),
            r.range(0.6, 1.0),
            r,
        );
    }
}

fn railing(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let c = solid.position;
    let (h, frame) = if h.z > h.x {
        (
            Vec3::new(h.z, h.y, h.x),
            at(c) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2) * at(-c),
        )
    } else {
        (h, Mat4::IDENTITY)
    };
    let (y0, y1) = (c.y - h.y, c.y + h.y);
    let skin = |r: &mut Rng| Skin::tinted(stone_tint(r) * 1.02, 0.025).shuffled(r);
    for (y, tall, deep) in [(y0, 0.16, 1.0), (y1 - 0.17, 0.17, 1.0)] {
        let count = (h.x * 2.0 / 1.9).round() as usize;
        for i in 0..count {
            let x = |k: usize| c.x - h.x + h.x * 2.0 * k as f32 / count as f32;
            let mut p = Poly::span(
                Vec3::new(x(i) + 0.005, y, c.z - h.z * deep),
                Vec3::new(x(i + 1) - 0.005, y + tall, c.z + h.z * deep),
            );
            p.chip((r.unit() < 0.4) as usize, 0.06, r);
            p.emit(canvas.on(Mat::Stone), frame, &skin(r));
        }
    }
    let (b0, b1) = (y0 + 0.16, y1 - 0.17);
    let tall = b1 - b0;
    let posts = (h.x * 2.0 / 2.4).round() as usize;
    for i in 0..=posts {
        let x = c.x - h.x + 0.2 + (h.x * 2.0 - 0.4) * i as f32 / posts as f32;
        let p = Poly::span(
            Vec3::new(x - 0.19, b0, c.z - h.z * 0.95),
            Vec3::new(x + 0.19, b1, c.z + h.z * 0.95),
        );
        p.emit(canvas.on(Mat::Stone), frame, &skin(r));
        if i == posts {
            break;
        }
        let step = (h.x * 2.0 - 0.4) / posts as f32;
        let balusters = 5;
        for k in 0..balusters {
            if r.unit() < 0.08 {
                continue;
            }
            let bx = x + step * (k as f32 + 1.0) / (balusters as f32 + 1.0);
            let profile = [
                (0.085, 0.0),
                (0.085, 0.08),
                (0.05, 0.12),
                (0.062, 0.26),
                (0.092, 0.42),
                (0.070, 0.60),
                (0.045, 0.78),
                (0.075, 0.90),
                (0.085, 1.0),
            ]
            .map(|(w, y): (f32, f32)| Vec2::new(w, y * tall));
            let tint = stone_tint(r);
            lathe(
                canvas.on(Mat::Stone),
                frame * at(Vec3::new(bx, b0, c.z)),
                &profile,
                8,
                RowUv::World,
                |_, _| 1.0,
                |_| [tint.x, tint.y, tint.z, 1.0],
            );
        }
    }
}

// --- Steps, altar, cliff --------------------------------------------------------------------

fn dais(canvas: &mut Canvas, solid: &Solid, radius: f32, h: f32, r: &mut Rng) {
    let c = solid.position;
    let top = solid.top();
    let base = Vec3::new(c.x, c.y - h, c.z);
    let center = Vec2::new(c.x, c.z);
    let bands: &[(f32, f32, u32)] = match solid.name {
        "shrine_top" => &[(1.7, 2.2, 2)],
        "pod_dais" => &[(1.55, 1.95, 3)],
        _ => &[],
    };
    pave_disc(
        canvas,
        center,
        radius - RISER_DEPTH - 0.01,
        true,
        top,
        bands,
        r,
    );
    let step = 0.24f32.min(h * 2.0);
    riser(canvas, Vec3::new(c.x, top - step, c.z), radius, step, r);
    if h * 2.0 - step > 0.05 {
        // Carved drum under the nosing.
        let height = h * 2.0 - step;
        let drum = [
            Vec2::new(radius - 0.07, 0.0),
            Vec2::new(radius - 0.07, height),
        ];
        lathe(
            canvas.on(Mat::Ashlar),
            at(base),
            &drum,
            48,
            RowUv::World,
            |_, _| 1.0,
            |_| [0.9, 0.88, 0.84, 1.0],
        );
        collar(
            canvas,
            Vec3::new(c.x, top - step - 0.30, c.z),
            radius - 0.055,
            0.28,
            0,
        );
    }
    if solid.name == "pod_dais" {
        collar(canvas, base + Vec3::Y * 0.01, radius + 0.004, 0.10, 1);
    }
}

/// Weapon altar: waisted block with carved sides and aether seams.
fn altar(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let xf = frame_of(solid);
    let skin = |r: &mut Rng| {
        Skin {
            wear: 0.05,
            ..Skin::tinted(Vec3::new(1.03, 1.01, 0.98), 0.03)
        }
        .shuffled(r)
    };
    let slab = |y0: f32, y1: f32, inset: f32| {
        Poly::span(
            Vec3::new(-h.x + inset, y0, -h.z + inset),
            Vec3::new(h.x - inset, y1, h.z - inset),
        )
    };
    let e = h.y;
    slab(-e, -e + 0.16, 0.0).emit(canvas.on(Mat::Stone), xf, &skin(r));
    slab(-e + 0.16, -e + 0.24, 0.06).emit(canvas.on(Mat::Stone), xf, &skin(r));
    slab(e - 0.24, e - 0.15, 0.06).emit(canvas.on(Mat::Stone), xf, &skin(r));
    slab(e - 0.15, e, 0.0).emit(canvas.on(Mat::Stone), xf, &skin(r));
    slab(-e + 0.24, e - 0.24, 0.13)
        .hide(&[PX, NX])
        .emit(canvas.on(Mat::Stone), xf, &skin(r));
    let i = 0.115;
    let corners = [
        Vec3::new(-h.x + i, 0.0, h.z - i),
        Vec3::new(h.x - i, 0.0, h.z - i),
        Vec3::new(h.x - i, 0.0, -h.z + i),
        Vec3::new(-h.x + i, 0.0, -h.z + i),
    ];
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let out = (b - a).cross(Vec3::Y).normalize();
        let lift = Vec3::Y * (-e + 0.24);
        let path = [
            (xf.transform_point3(a + lift), out),
            (xf.transform_point3(b + lift), out),
        ];
        let profile = [Vec2::ZERO, Vec2::new(0.0, e * 2.0 - 0.48)];
        moulding(
            canvas.on(Mat::Trim),
            &Moulding {
                path: &path,
                profile: &profile,
                up: Vec3::Y,
                uv: RowUv::Frieze(3),
                color: [1.05, 1.03, 1.0, 1.0],
                caps: false,
            },
        );
    }
    let frame = xf
        * Mat4::from_cols(
            Vec3::X.extend(0.0),
            Vec3::NEG_Z.extend(0.0),
            Vec3::Y.extend(0.0),
            (Vec3::Y * (e + 0.006)).extend(1.0),
        );
    let mesh = canvas.on(Mat::Glyph);
    let (w, d) = (h.x - 0.10, h.z - 0.10);
    stroke(
        mesh,
        frame,
        &[
            Vec2::new(-w, -d),
            Vec2::new(w, -d),
            Vec2::new(w, d),
            Vec2::new(-w, d),
        ],
        0.022,
        true,
    );
    stroke(mesh, frame, &circle(Vec2::ZERO, 0.17, 32), 0.022, true);
}

/// Cliff over the lake with a grassy crown. The collider is a box; crags lean out behind and below.
fn rock_cliff(canvas: &mut Canvas, solid: &Solid, h: Vec3, r: &mut Rng) {
    let c = solid.position;
    let top = c.y + h.y;
    let face = c.x - h.x;
    // Tall buttresses with uneven tops; the middle recedes where the water has eaten the rock.
    let mut rocks = Rocks::default();
    let count = 9;
    for i in 0..count {
        let z = c.z - h.z + h.z * 2.0 * (i as f32 + 0.5) / count as f32;
        let wide = r.range(1.3, 2.7);
        let half = Vec3::new(r.range(1.6, 2.8), h.y * r.range(0.86, 1.0) + 1.2, wide);
        let gully = 0.9 * smoothstep(3.6, 1.2, (z - c.z).abs());
        let sink = if (z - c.z).abs() > 3.0 {
            r.range(0.0, 3.4)
        } else {
            0.6
        };
        rocks.crag(
            Vec3::new(
                face + half.x + 0.05 + gully + r.range(0.0, 0.5),
                top - sink,
                z,
            ),
            half,
            Vec3::ZERO,
            r,
        );
    }
    // Slabs that have slipped halfway down, and scree standing in the water.
    for i in 0..15 {
        let z = c.z + r.range(-1.0, 1.0) * h.z;
        if (z - c.z).abs() < 3.0 {
            continue;
        }
        let tall = r.range(1.4, 4.6);
        let half = Vec3::new(r.range(0.7, 1.4), tall, r.range(0.8, 1.7));
        let foot = if i % 2 == 0 { 0.6 } else { r.range(2.0, 6.0) };
        rocks.crag(
            Vec3::new(face + half.x * 0.55, foot + tall * 1.2, z),
            half,
            Vec3::X * 0.7,
            r,
        );
    }
    for _ in 0..16 {
        let s = r.range(0.4, 1.3);
        let p = Vec3::new(
            face - r.range(-0.2, 1.8),
            1.7,
            c.z + r.range(-1.05, 1.05) * h.z,
        );
        if (p.z - c.z).abs() > 2.6 {
            boulder(canvas, p, Vec3::new(s, s * 0.8, s * 0.9), r);
        }
    }
    // Shoulders step down to the rim on both sides, outside the collider.
    let rim = terrain::CENTER.x + terrain::HALF.x * 0.95;
    for (side, steps) in [(-1.0f32, 4), (1.0, 4)] {
        for k in 0..steps {
            let f = k as f32;
            let half = Vec3::new(r.range(2.0, 3.0), 8.0, r.range(1.6, 2.4));
            // Swimmers reach the bank in front of them, so they stay on the rim.
            let p = Vec3::new(
                rim + half.x + r.range(0.0, 0.8) + 0.4 * f,
                top - 2.4 - 2.7 * f + r.range(-0.6, 0.6),
                c.z + side * (h.z + 0.9 + 1.7 * f),
            );
            rocks.crag(p, half, Vec3::X * 0.6, r);
            if k % 2 == 1 {
                crate::garden::turf(canvas, p + Vec3::Y * 0.05, 1.7, r);
            }
        }
    }
    for i in 0..26 {
        let t = i as f32 / 26.0;
        let half = Vec3::new(
            r.range(2.0, 3.2),
            h.y * r.range(0.8, 1.15),
            r.range(1.8, 3.0),
        );
        let p = Vec3::new(
            c.x + r.range(-0.4, 1.4) * h.x,
            top - r.range(-0.6, 2.6) * t,
            c.z + r.range(-1.05, 1.05) * h.z,
        );
        let p = p.with_x(p.x.max(face + half.x + 0.3));
        rocks.crag(p, half, Vec3::X * 0.8, r);
    }
    rocks.emit(canvas);
    // Turf on the crown.
    let path = arc_path(Vec3::ZERO, 1.0, 0.0, TAU, 14);
    for i in 0..22 {
        let o = Vec2::new(r.range(-0.75, 1.0) * h.x, r.range(-0.92, 0.92) * h.z);
        let radius = r.range(1.2, 2.3);
        let y = top - 0.25 + r.range(0.0, 0.35) + (i % 3) as f32 * 0.05;
        let mesh = canvas.on(Mat::Meadow);
        let hub = mesh.vertex(
            Vec3::new(c.x + o.x, y + radius * 0.22, c.z + o.y),
            Vec3::Y,
            o,
            [1.0, 1.0, 0.95, 1.0],
        );
        let rim: Vec<u32> = path
            .iter()
            .map(|(p, out)| {
                let k =
                    radius * (1.0 + 0.18 * noise2(Vec2::new(p.x * 2.0 + i as f32, p.z * 2.0), 6));
                let q = Vec3::new(
                    c.x + o.x + out.x * k,
                    y - radius * 0.28,
                    c.z + o.y + out.z * k,
                );
                mesh.vertex(
                    q,
                    (*out * 0.8 + Vec3::Y).normalize(),
                    Vec2::new(q.x, q.z),
                    [0.72, 0.78, 0.62, 0.8],
                )
            })
            .collect();
        for w in rim.windows(2) {
            mesh.triangle(hub, w[0], w[1]);
        }
    }
    for i in 0..9 {
        let z = c.z + (i as f32 / 8.0 - 0.5) * h.z * 1.8;
        if (z - c.z).abs() > 3.2 {
            ivy_curtain(
                canvas,
                Vec3::new(face + 0.35, top - 0.5, z),
                Vec3::NEG_X,
                r.range(1.4, 2.4),
                r.range(2.5, 5.5),
                r,
            );
        }
    }
}
