//! Local street life. Keep each loop clear of stalls and conversation marks.
//! Only the named residents are quest contacts.
use glam::{Quat, Vec3};
use slm_core::{
    math::yaw_of,
    view::{ActorKind, ActorView, BodyState, Motion, Passerby},
};
use slm_level::aurelia::Y;

/// Two straight walks and two semicircles, at constant speed even in turns.
fn circuit(distance: f32, half: f32, radius: f32) -> (Vec3, Vec3) {
    let arc = std::f32::consts::PI * radius;
    let leg = 2. * half + arc;
    let d = distance.rem_euclid(leg * 2.);
    let sign = if d < leg { 1. } else { -1. };
    let t = d % leg;
    if t < 2. * half {
        return (sign * Vec3::new(t - half, 0., -radius), sign * Vec3::X);
    }
    let (sin, cos) = ((t - 2. * half) / radius).sin_cos();
    (
        sign * Vec3::new(half + radius * sin, 0., -radius * cos),
        sign * Vec3::new(cos, 0., sin),
    )
}

pub(super) fn present(time: f32, player: Vec3, actors: &mut Vec<ActorView>) {
    use Passerby::*;
    for (i, (role, x, z, half, radius, speed)) in [
        (Shopper, -24.5, -708.5, 4.5, 2.35, 1.25),
        (Porter, 18., -720., 5., 2.8, 1.48),
        (Scholar, 0., -750., 0., 5.8, 1.08),
        (Porter, -31., -819.2, 7., 1.55, 1.24),
        (Shopper, 37., -813.9, 6., 1.22, 1.16),
    ]
    .into_iter()
    .enumerate()
    {
        let floor = if z < slm_level::aurelia::NORTH {
            slm_level::aurelia::heights::TOP
        } else {
            Y
        };
        let center = Vec3::new(x, floor, z);
        if center.distance_squared(player) > 85. * 85. {
            continue;
        }
        let (offset, tangent) = circuit(speed * time, half, radius);
        actors.push(ActorView {
            id: 5100 + i as u32,
            kind: ActorKind::Passerby(role),
            position: center + offset,
            rotation: Quat::from_rotation_y(yaw_of(tangent)),
            body: BodyState {
                motion: Motion::Ground,
                grounded: true,
                time,
                face: slm_core::view::Expression {
                    smile: match role {
                        Shopper => 0.42,
                        Porter => 0.23,
                        Scholar => 0.15,
                    },
                    ..Default::default()
                },
                velocity: tangent * speed,
                ..Default::default()
            },
            loadout: Default::default(),
            fx: Default::default(),
        });
    }
}
