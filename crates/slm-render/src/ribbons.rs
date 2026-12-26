//! Builds the strips behind blades, along the grapple beam and behind projectiles.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};
use slm_core::math::smoothstep;
use slm_core::scene::{Ribbon, RibbonKind};

/// Mirrors the struct in `ribbon.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct RibbonVertex {
    position: Vec3,
    kind: f32,
    uv: Vec2,
    life: f32,
    level: f32,
    color: Vec4,
}

const TRAIL: f32 = 0.0;
const BEAM: f32 = 1.0;
const STRAND: f32 = 2.0;
const TRACER: f32 = 3.0;

const HELIX_RADIUS: f32 = 0.11;
const HELIX_PITCH: f32 = 1.05;
/// Turns per second at which the double helix winds towards the anchor.
const HELIX_SPIN: f32 = 2.6;
const HELIX_STEPS_PER_TURN: f32 = 14.0;
const MAX_HELIX_STEPS: usize = 420;

/// Cross-section of a strip: both rims and what the shader needs to know there.
struct Section {
    rims: [Vec3; 2],
    along: f32,
    life: f32,
    level: f32,
}

fn strip(
    kind: f32,
    color: Vec3,
    across: [f32; 2],
    sections: &[Section],
    out: &mut Vec<RibbonVertex>,
) {
    for pair in sections.windows(2) {
        let corner = |section: usize, rim: usize| RibbonVertex {
            position: pair[section].rims[rim],
            kind,
            uv: Vec2::new(pair[section].along, across[rim]),
            life: pair[section].life,
            level: pair[section].level,
            color: color.extend(1.0),
        };
        out.extend([
            corner(0, 0),
            corner(0, 1),
            corner(1, 1),
            corner(0, 0),
            corner(1, 1),
            corner(1, 0),
        ]);
    }
}

/// Offset to the rim of a strip that turns its flat side to the camera.
fn sideways(tangent: Vec3, at: Vec3, eye: Vec3, half_width: f32) -> Vec3 {
    tangent.cross(eye - at).normalize_or(Vec3::Y) * half_width
}

pub fn build(ribbons: &[Ribbon], eye: Vec3, time: f32, out: &mut Vec<RibbonVertex>) {
    out.clear();
    for ribbon in ribbons {
        let finite = ribbon
            .points
            .iter()
            .all(|p| p.0.is_finite() && p.1.is_finite());
        if ribbon.points.len() < 2 || !finite {
            continue;
        }
        match ribbon.kind {
            RibbonKind::SwordTrail => trail(ribbon, out),
            RibbonKind::EnergyBeam => beam(ribbon, eye, time, out),
            RibbonKind::Tracer => tracer(ribbon, eye, out),
        }
    }
}

fn trail(ribbon: &Ribbon, out: &mut Vec<RibbonVertex>) {
    let mut along = 0.0;
    let mut previous = ribbon.points[0].1;
    let sections: Vec<Section> = ribbon
        .points
        .iter()
        .map(|&(hand, tip, life)| {
            along += tip.distance(previous);
            previous = tip;
            Section {
                rims: [hand, tip],
                along,
                life,
                level: 1.0,
            }
        })
        .collect();
    strip(TRAIL, ribbon.color, [0.0, 1.0], &sections, out);
}

/// Point and direction at a distance from the start of a polyline.
struct Path {
    points: Vec<Vec3>,
    lengths: Vec<f32>,
}

impl Path {
    fn new(points: Vec<Vec3>) -> Self {
        let mut total = 0.0;
        let mut lengths = vec![0.0];
        for pair in points.windows(2) {
            total += pair[0].distance(pair[1]);
            lengths.push(total);
        }
        Self { points, lengths }
    }

    fn length(&self) -> f32 {
        self.lengths.last().copied().unwrap_or(0.0)
    }

    fn at(&self, distance: f32) -> Vec3 {
        let next = self
            .lengths
            .partition_point(|&l| l < distance)
            .clamp(1, self.points.len() - 1);
        let (from, to) = (self.lengths[next - 1], self.lengths[next]);
        let t = ((distance - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
        self.points[next - 1].lerp(self.points[next], t)
    }
}

fn beam(ribbon: &Ribbon, eye: Vec3, time: f32, out: &mut Vec<RibbonVertex>) {
    let path = Path::new(ribbon.points.iter().map(|p| (p.0 + p.1) * 0.5).collect());
    let length = path.length();
    if length < 0.02 {
        return;
    }
    let steps = ((length / HELIX_PITCH * HELIX_STEPS_PER_TURN) as usize).clamp(8, MAX_HELIX_STEPS);
    let step = length / steps as f32;
    let samples: Vec<(Vec3, Vec3, f32)> = (0..=steps)
        .map(|i| {
            let d = i as f32 * step;
            // Wide enough to hide the corners of the coarse centre line.
            let reach = (length * 0.02).max(0.05);
            let tangent =
                (path.at(d + reach) - path.at((d - reach).max(0.0))).normalize_or(Vec3::Y);
            (path.at(d), tangent, d)
        })
        .collect();

    let core: Vec<Section> = samples
        .iter()
        .map(|&(p, tangent, d)| {
            let side = sideways(tangent, p, eye, 0.26);
            let level = smoothstep(0.0, 0.10, d);
            Section {
                rims: [p - side, p + side],
                along: d,
                life: d / length,
                level,
            }
        })
        .collect();
    strip(BEAM, ribbon.color, [-1.0, 1.0], &core, out);

    for strand in 0..2 {
        let mut centers = Vec::with_capacity(samples.len());
        for &(p, tangent, d) in &samples {
            let helper = if tangent.y.abs() > 0.95 {
                Vec3::X
            } else {
                Vec3::Y
            };
            let u = tangent.cross(helper).normalize_or(Vec3::X);
            let v = tangent.cross(u);
            let turns = d / HELIX_PITCH - time * HELIX_SPIN + 0.5 * strand as f32;
            let (sin, cos) = (turns.fract() * std::f32::consts::TAU).sin_cos();
            // Both strands grow out of the bracer and close in on the anchor.
            let open = smoothstep(0.0, 0.45, d) * smoothstep(0.0, 0.45, length - d);
            centers.push(p + (u * cos + v * sin) * HELIX_RADIUS * (0.15 + 0.85 * open));
        }
        let sections: Vec<Section> = centers
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let before = centers[i.saturating_sub(1)];
                let after = centers[(i + 1).min(centers.len() - 1)];
                let side = sideways((after - before).normalize_or(Vec3::Y), c, eye, 0.030);
                // The strand in front is brighter, which makes the winding readable.
                let (p, _, d) = samples[i];
                let front = (c - p).dot((eye - p).normalize_or(Vec3::Y)) / HELIX_RADIUS;
                Section {
                    rims: [c - side, c + side],
                    along: d,
                    life: d / length,
                    level: 0.75 + 0.50 * front,
                }
            })
            .collect();
        strip(STRAND, ribbon.color, [-1.0, 1.0], &sections, out);
    }
}

fn tracer(ribbon: &Ribbon, eye: Vec3, out: &mut Vec<RibbonVertex>) {
    const HALF_WIDTH: f32 = 0.045;
    let last = ribbon.points.len() - 1;
    let mut along = 0.0;
    let sections: Vec<Section> = (0..=last)
        .map(|i| {
            let (p, _, life) = ribbon.points[i];
            let ahead = ribbon.points[(i + 1).min(last)].0;
            let behind = ribbon.points[i.saturating_sub(1)].0;
            along += p.distance(behind);
            // Seen from the front the streak has no length; the width keeps it visible.
            let distance = p.distance(eye);
            let side = sideways(
                (ahead - behind).normalize_or(Vec3::Y),
                p,
                eye,
                HALF_WIDTH.max(distance * 0.0016),
            );
            Section {
                rims: [p - side, p + side],
                along,
                life,
                level: 1.0,
            }
        })
        .collect();
    strip(TRACER, ribbon.color, [-1.0, 1.0], &sections, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_are_finite_and_stay_near_their_points() {
        let line: Vec<_> = (0..20)
            .map(|i| {
                let p = Vec3::new(i as f32, (i as f32 * 0.3).sin(), 0.0);
                (p, p, 0.0)
            })
            .collect();
        let swing: Vec<_> = (0..9)
            .map(|i| {
                (
                    Vec3::X * i as f32,
                    Vec3::new(i as f32, 1.0, 0.0),
                    i as f32 / 8.0,
                )
            })
            .collect();
        let ribbon = |kind, points| Ribbon {
            kind,
            points,
            color: Vec3::ONE,
        };
        let ribbons = [
            ribbon(RibbonKind::EnergyBeam, line.clone()),
            ribbon(RibbonKind::SwordTrail, swing),
            ribbon(RibbonKind::Tracer, line[..2].to_vec()),
            // Degenerate input must not produce anything broken.
            ribbon(RibbonKind::EnergyBeam, vec![(Vec3::ONE, Vec3::ONE, 0.0); 5]),
            ribbon(RibbonKind::Tracer, vec![(Vec3::ZERO, Vec3::ZERO, 0.0); 2]),
            ribbon(
                RibbonKind::SwordTrail,
                vec![(Vec3::NAN, Vec3::ZERO, 0.0); 3],
            ),
            ribbon(RibbonKind::SwordTrail, vec![]),
        ];
        let mut out = Vec::new();
        build(&ribbons, Vec3::new(5.0, 2.0, 8.0), 3.7, &mut out);
        assert!(out.len() > 1000 && out.len() % 6 == 0);
        for v in &out {
            assert!(v.position.is_finite() && v.uv.is_finite() && v.level.is_finite());
            assert!(v.position.x > -1.0 && v.position.x < 20.0 && v.position.y.abs() < 1.6);
        }
    }
}
