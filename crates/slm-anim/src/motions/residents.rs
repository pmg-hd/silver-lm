//! Arm choreography for the tools sewn into the Aurelia costumes.
use super::*;
use slm_core::view::Resident;

pub(super) fn pose(shot: &Shot, rig: &mut Rig, gesture: f32) {
    let ActorKind::Resident(who) = shot.actor.kind else {
        return;
    };
    let h = shot.h;
    if who == Resident::Alba {
        // Carry the bowl level as the locomotion clip pitches the torso.
        // Remove tilt around the horizontal axes, preserving the turn and
        // the small amount of sway of a normal stance. Solve hands afterwards.
        let chest = h.spine[2];
        let up = rig.rotation(chest) * layers::rest_rotation(rig, chest).inverse() * Vec3::Y;
        let level = Quat::from_rotation_arc(up.normalize(), Vec3::Y);
        let weight = smoothstep(0.18, 2.3, flat(shot.velocity).length());
        layers::bend_spine(rig, h, Quat::IDENTITY.slerp(level, weight * 0.95));
        layers::face_direction(rig, h, Vec3::NEG_Z, 0.0, weight * 0.75);
    }
    // Follow the bone that carries the prop. Targets are in engine bind
    // coordinates, with the same stature scale as the dressed vertices.
    let bind = |i: usize| {
        rig.skeleton.joints[i]
            .inverse_bind
            .inverse()
            .w_axis
            .truncate()
    };
    let height = bind(h.pelvis).y / 0.915;
    let bone = if who == Resident::Alba {
        h.spine[2]
    } else {
        h.pelvis
    };
    let origin = bind(bone);
    let follow = rig.rotation(bone) * layers::rest_rotation(rig, bone).inverse();
    let hold = |rig: &mut Rig, side, wrist: Vec3, fingers: Vec3, palm: Vec3, grip: Grip| {
        let target = rig.position(bone) + follow * (wrist * height - origin);
        ik::arm(
            rig,
            h,
            side,
            &Reach {
                target,
                pole: Some(mirrored(side, Vec3::new(0.78, -0.55, 0.64))),
                rotation: Some(hand_with_palm(side, follow * fingers, follow * palm)),
                weight: 1.0,
            },
        );
        grip.apply(rig, h, side, 1.0);
    };
    let (free, opening, lift) = match who {
        Resident::Iria => return,
        Resident::Mara => {
            hold(
                rig,
                RIGHT,
                Vec3::new(0.510, 1.200, -0.193),
                Vec3::NEG_Z,
                Vec3::NEG_X,
                Grip::HILT,
            );
            (LEFT, 0.24, -0.38)
        }
        Resident::Ines => {
            hold(
                rig,
                LEFT,
                Vec3::new(-0.251, 0.932, -0.275),
                Vec3::new(0.88, -0.34, -0.42),
                Vec3::new(0.44, 0.13, 0.87),
                Grip {
                    index: 0.20,
                    others: 0.26,
                    thumb: 0.22,
                },
            );
            (RIGHT, 0.04, -0.22)
        }
        Resident::Teo => {
            hold(
                rig,
                LEFT,
                Vec3::new(-0.232, 1.038, 0.028),
                Vec3::new(0.25, -0.50, -0.88),
                Vec3::new(0.92, -0.1, 0.35),
                Grip::RELAXED,
            );
            (RIGHT, 0.22, -0.46)
        }
        Resident::Alba => {
            // Open the thumbs along the handles and spread the fingers over
            // the convex glaze. A closed grip puts the tips inside the soup.
            for side in [LEFT, RIGHT] {
                hold(
                    rig,
                    side,
                    mirrored(side, Vec3::new(0.186, 1.115, -0.321)),
                    mirrored(side, Vec3::new(-0.75, 0.22, -0.81)),
                    mirrored(side, Vec3::new(-0.66, 0.58, 0.47)),
                    Grip {
                        index: 0.18,
                        others: 0.27,
                        thumb: -0.14,
                    },
                );
            }
            return;
        }
    };
    let mut arm = ArmPose::relaxed(free);
    arm.hand = Vec3::new(0.33, -0.91, -0.17);
    if who == Resident::Ines {
        // Let the free wrist clear the swinging pleats as her stride opens.
        arm.hand.x += 0.067 * smoothstep(1.6, 3.8, flat(shot.velocity).length());
    }
    arm.apply(rig, h, free, 1.0);
    Grip::RELAXED.apply(rig, h, free, 1.0);
    if gesture > 0.0 {
        Grip::FLAT.apply(rig, h, free, 0.7 * gesture);
        let beat = (shot.clock * 3.1).sin();
        ArmPose {
            hand: Vec3::new(opening + 0.075 * beat, lift + 0.05 * beat, -0.58),
            elbow: Vec3::new(0.75, -1.0, 0.36),
            rotation: hand_with_palm(
                free,
                mirrored(free, Vec3::new(-0.23, 0.15, -0.85)),
                mirrored(free, Vec3::new(-0.45, 0.85, -0.2)),
            ),
        }
        .apply(rig, h, free, gesture);
    }
}
