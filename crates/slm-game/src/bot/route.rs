//! The way through the level, obstacle by obstacle.
//!
//! Every step says when it is over from what the world looks like, and most know when they are
//! pointless, so a section can be started again from anywhere after a fall or a defeat.

use glam::Vec3;
use slm_core::input::Buttons;
use slm_core::view::Motion as Pose;
use slm_level::{
    causeway::{LANDING, LEDGE, TAKEOFF},
    terrain,
};

use super::{Gait, Section, Step, Until};
use crate::Game;
use crate::enemies::{Encounter, Status};
use crate::level::Pickup;

/// The whole prologue.
pub fn prologue() -> Vec<Section> {
    let mut route = ruins();
    route.extend(garden(true));
    route.extend(temple());
    route.extend(escape());
    route
}

/// Sanctum, corridor, causeway and chasm.
pub fn ruins() -> Vec<Section> {
    use Gait::*;
    use Until::*;
    let anchor = slm_level::layout().grapples[0].position;
    vec![
        Section {
            name: "sanctum",
            from_z: 120.,
            steps: vec![
                Step::to("wake", [0., 0., 92.], Motion(|m| m != Pose::Wake)),
                Step::listen("come to", [0.4, 0., 93.], [0.7, 1.6, 80.]),
                Step::to("leave the sanctum", [0.5, 0., 87.], PastZ(90.)),
                Step::to("walk through the arcade", [0., 0., 68.], PastZ(72.)).gait(Walk),
                Step::to("approach the watch", [0., 0., 54.], PastZ(59.)),
                Step::fight(Encounter::Vanguard),
                Step::to("processional walk", [0., 0., 34.], Near(1.)),
            ],
        },
        Section {
            name: "lower court",
            from_z: 32.,
            steps: vec![
                Step::to("through the colonnade", [0., 0., 14.], PastZ(17.)),
                Step::fight(Encounter::Patrol),
                Step::to("leave the court", [0., 0., -8.], Near(1.)),
                Step::to("walk to the vista", [0., 0., -20.], PastZ(-16.5)),
            ],
        },
        Section {
            name: "terrace",
            from_z: -16.5,
            steps: vec![
                // Not on the spot where standing still means not daring to jump.
                Step::to("look at the sky", [0.8, 0.0, -25.0], PastZ(-22.0))
                    .gait(Walk)
                    .look([9.0, 13.0, -90.0]),
                Step::listen("under the Meridian", [1.2, 0.0, -24.0], [9.0, 13.0, -90.0]),
                Step::to("step into the court", [0.0, 0.0, -28.0], PastZ(-26.0)).gait(Walk),
                Step::to("line up", [1.4, 0.0, -29.5], Near(0.65)),
                Step::to("run-up", [1.4, 0.0, -40.0], PastZ(-33.4)),
                Step::to("jump", [1.4, -0.3, -42.0], LandedPastZ(-37.2))
                    .tap(Buttons::JUMP)
                    .hold(Buttons::JUMP),
            ],
        },
        Section {
            name: "slide slab",
            from_z: -37.0,
            steps: vec![
                Step::to("sprint", [1.2, -0.3, -46.0], PastZ(-40.2)).gait(Sprint),
                Step::to("slide", [1.2, -0.3, -46.0], PastZ(-43.3)).tap(Buttons::CROUCH),
                Step::to(
                    "to the wall",
                    [1.9, -0.3, TAKEOFF - 1.0],
                    PastZ(TAKEOFF + 0.8),
                ),
                Step::to(
                    "jump to the wall",
                    [2.0, -0.3, LANDING - 0.6],
                    Motion(is_wall_run),
                )
                .hold(Buttons::JUMP)
                .timeout(2.0),
                Step::to(
                    "wall run",
                    [1.6, -0.3, LEDGE + 2.0],
                    LandedPastZ(LANDING + 0.2),
                ),
            ],
        },
        Section {
            name: "climb",
            from_z: LANDING + 0.2,
            steps: vec![
                Step::to("to the ledge", [1.4, -0.3, LEDGE - 1.0], PastZ(LEDGE + 1.7)),
                Step::to(
                    "jump and climb",
                    [1.4, 2.9, LEDGE - 4.0],
                    LandedPastZ(LEDGE - 0.2),
                )
                .hold(Buttons::JUMP),
            ],
        },
        Section {
            name: "chasm",
            from_z: LEDGE - 0.2,
            steps: vec![
                Step::listen(
                    "the first vista",
                    [0.6, 2.9, LEDGE - 3.0],
                    [6.0, 6.0, -130.0],
                ),
                Step::to("to the edge", [0.4, 2.9, -84.0], PastZ(-79.3)).gait(Sprint),
                Step::to("leap", [0.0, 2.9, -94.0], Time(0.25)).hold(Buttons::JUMP),
                Step::to("aim", [0.0, 2.9, -94.0], HookReady).look(anchor),
                Step::to("catch the ring", [0.0, 2.1, -112.0], Motion(is_swing))
                    .hold(Buttons::GRAPPLE),
                Step::to("swing", [0.0, 2.1, -112.0], Motion(|m| !is_swing(m)))
                    .hold(Buttons::GRAPPLE),
                Step::to("land", [0.0, 2.1, -130.0], LandedPastZ(-105.5)),
            ],
        },
    ]
}

fn won(game: &Game, encounter: Encounter) -> bool {
    game.sim().enemies.status(encounter) == Status::Defeated
}

/// They already know, or cannot any more.
fn camp_met(game: &Game) -> bool {
    game.sim().enemies.status(Encounter::Camp) != Status::Unaware
}

/// It is awake or gone: no time for vials.
fn warden_met(game: &Game) -> bool {
    game.sim().enemies.status(Encounter::Warden) != Status::Unaware
}

fn armed(game: &Game) -> bool {
    game.sim().player.arms.sword
}

/// Nothing left to dive for, or already on the way back.
fn lake_done(game: &Game) -> bool {
    let sim = game.sim();
    !sim.world
        .query::<&Pickup>()
        .iter()
        .any(|p| *p == Pickup::Relic)
}

fn fleeing(game: &Game) -> bool {
    game.sim().level.escape_time().is_some()
}

/// From the shrine to the temple gate, with everybody who stands in between.
pub fn garden(with_lake: bool) -> Vec<Section> {
    use Gait::*;
    use Until::*;
    let layout = slm_level::layout();
    let ring = layout.gate_ring;
    let altar = layout.altar;
    let on = |x: f32, z: f32| terrain::point(x, z).to_array();
    let mut duel = vec![
        Step::to("cross the western gallery", [-62., 3., -123.5], Near(1.))
            .timeout(25.)
            .unless(|g| g.sim().player.pos.x < -67.),
        Step::to("enter the dawn court", [-63., 3., -136.], Near(2.))
            .unless(|g| won(g, Encounter::Guardian)),
        Step::fight(Encounter::Guardian),
        Step::to("take the rampart", [-72., 3., -141.5], Near(1.))
            .unless(|g| won(g, Encounter::Shield)),
        Step::to("approach the shield bearer", [-95., 3., -141.5], Near(1.))
            .unless(|g| won(g, Encounter::Shield)),
        Step::fight(Encounter::Shield),
        Step::to("leave the shield court", [-118., 3., -141.5], Near(1.))
            .unless(|g| g.sim().player.pos.x < -135. || g.sim().player.arms.pistols),
        Step::to("enter the armoury", [-146., 3., -141.5], Near(1.))
            .unless(|g| g.sim().player.arms.pistols),
        Step::to("approach the twin altar", [-146., 3.3, -158.7], Near(0.45))
            .unless(|g| g.sim().player.arms.pistols),
        Step::to(
            "lift the pistols",
            [-146., 3.3, -159.],
            Check(|g| g.sim().player.arms.pistols),
        )
        .gait(Still)
        .tap(Buttons::INTERACT),
        Step::to(
            "holster the pair",
            [-146., 3.3, -159.],
            Motion(|m| m != Pose::TakePistols),
        )
        .gait(Still),
        Step::to("round the altar", [-143., 3., -158.], Near(0.7)),
        Step::to("south gallery", [-143., 3., -180.], Near(1.)),
        Step::to("to the flight deck", [-113., 3., -180.], Near(1.)),
        Step::fight(Encounter::Drones),
        Step::to("leave the flight deck", [-70., 3., -180.], Near(1.)),
        Step::to("east bridge", [-44., 3., -180.], Near(1.)),
        Step::to("return to the gardens", [-44., 3., -140.], Near(1.)),
        Step::to("cross the garden rim", [-14., 3., -140.], Near(1.)),
        Step::listen(
            "nothing else in the sky",
            on(1.5, -138.0),
            layout.waterfall.bottom,
        ),
    ];
    if with_lake {
        // In and out of the water where the patrol does not see her.
        duel.push(Step::to("to the shore", on(5.0, -135.0), Near(1.5)).unless(lake_done));
        for section in lake() {
            duel.extend(section.steps);
        }
    }
    vec![
        Section {
            name: "shrine",
            from_z: -105.5,
            steps: vec![
                Step::listen("over the garden", [1.2, 2.1, -108.5], [14.0, 2.0, -140.0]),
                Step::to("into the garden", on(1.6, -113.5), Near(1.2)),
                Step::to("up to the voices", [0.6, 3.0, -118.6], Near(0.9))
                    .gait(Walk)
                    .look(altar)
                    .unless(armed),
                Step::listen("the voices", [0.0, 3.0, -119.0], altar).unless(armed),
                Step::to("to the altar", [0.0, 3.0, -121.6], Near(0.7))
                    .gait(Walk)
                    .look(altar)
                    .unless(armed),
                Step::to("take the sword", [0.0, 3.0, -122.5], Check(armed))
                    .gait(Still)
                    .look(altar)
                    .tap(Buttons::INTERACT),
                Step::to(
                    "admire it",
                    [0.0, 3.0, -122.5],
                    Motion(|m| m != Pose::TakeSword),
                )
                .gait(Still)
                .look(altar),
                Step::to("vial", [2.0, 3.0, -122.0], Near(0.8)),
                Step::to("past the altar", [2.4, 3.0, -124.5], Near(1.0)),
                Step::listen("weigh the sword", [2.0, 3.0, -124.8], layout.guardian)
                    .unless(|g| won(g, Encounter::Guardian)),
                Step::to("out of the shrine", [-3.5, 3., -124.], Near(0.7)),
            ],
        },
        Section {
            name: "duel",
            from_z: -126.0,
            steps: duel,
        },
        Section {
            name: "camp",
            from_z: -142.8,
            steps: vec![
                // Out of their sight until she is in the grass.
                Step::to("keep away", on(-1.0, -132.5), Near(2.0)).unless(camp_met),
                Step::to("around the camp", on(-12.0, -134.5), Near(1.5)).unless(camp_met),
                Step::to("into the grass", on(-14.0, -143.0), Near(1.2))
                    .hold(Buttons::CROUCH)
                    .unless(camp_met),
                Step::listen("scout the camp", on(-13.0, -144.0), layout.drill + Vec3::Y)
                    .hold(Buttons::CROUCH)
                    .unless(camp_met),
                Step::fight(Encounter::Camp),
                Step::listen(
                    "by the drill",
                    on(-1.5, -157.5),
                    layout.drill + Vec3::Y * 2.0,
                ),
                Step::to("around the drill", on(-4.2, -161.5), Near(1.5)),
                Step::to("spare vial", on(-7.5, -166.5), Near(0.9)),
            ],
        },
        Section {
            name: "gate",
            from_z: -167.5,
            steps: vec![
                Step::fight(Encounter::Relief).unless(gate_open),
                Step::listen("read the gate", on(-7.0, -169.2), ring).unless(gate_open),
                Step::to("take a stand", [2.4, 4.0, -175.0], Near(0.8)).unless(gate_open),
                Step::to("look at the ring", [2.4, 4.0, -175.0], HookReady)
                    .gait(Still)
                    .look(ring)
                    .unless(gate_open),
                Step::to("pull", [2.4, 4.0, -175.0], Motion(|m| m == Pose::Pull))
                    .gait(Still)
                    .look(ring)
                    .hold(Buttons::GRAPPLE)
                    .unless(gate_open),
                Step::to("let it rise", [2.4, 4.0, -175.0], Check(gate_open)).gait(Still),
                Step::to("line up", [0.0, 4.0, -179.0], Near(0.8)),
                Step::to("enter", [0.0, 4.0, -188.0], PastZ(-186.0)),
            ],
        },
    ]
}

fn gate_open(game: &Game) -> bool {
    game.sim().level.gate_opening() > 0.8
}

/// The hall, the Dawn Warden and a conversation.
pub fn temple() -> Vec<Section> {
    use Gait::*;
    use Until::*;
    let layout = slm_level::layout();
    // Beside him: she stands in the middle of the picture and would hide him.
    let balcony = layout.soren + Vec3::new(-4.6, 0.6, 0.0);
    vec![Section {
        name: "temple",
        from_z: -185.5,
        steps: vec![
            Step::to("spare vial", [-4.6, 4.0, -193.8], Near(0.9)).unless(warden_met),
            Step::listen(
                "the hall",
                [0.0, 4.0, -193.0],
                layout.warden + Vec3::Y * 2.0,
            )
            .unless(warden_met),
            Step::to("into the arena", [0.0, 4.0, -201.0], Near(1.0))
                .gait(Walk)
                .unless(warden_met),
            Step::fight(Encounter::Warden),
            Step::to(
                "catch her breath",
                [2.6, 4.0, -210.5],
                Check(|g| g.sim().soren.is_some()),
            )
            .gait(Walk)
            .timeout(20.0)
            .unless(fleeing),
            Step::to("listen", [2.6, 4.0, -212.5], Time(12.0))
                .gait(Walk)
                .look(balcony)
                .timeout(20.0)
                .unless(fleeing),
            Step::to("try his shield", [2.6, 4.0, -212.5], Time(0.9))
                .gait(Still)
                .look(layout.soren + Vec3::Y * 1.2)
                .hold(Buttons::AIM | Buttons::FIRE)
                .unless(fleeing),
            Step::to(
                "listen on",
                [-1.6, 4.0, -214.5],
                Check(|g| g.sim().level.charges_armed),
            )
            .gait(Walk)
            .look(balcony)
            .timeout(60.0)
            .unless(fleeing),
            Step::to("run", [0.0, 4.0, -231.0], PastZ(-228.0)).gait(Sprint),
            Step::to("exit", [0.0, 4.0, -240.0], PastZ(-233.0)).gait(Sprint),
        ],
    }]
}

/// Optional detour: dives to the relic and comes back to the shore it left from.
pub fn lake() -> Vec<Section> {
    use Until::*;
    let relic = slm_level::layout().relic;
    let [x, y, z] = relic.to_array();
    vec![Section {
        name: "lake",
        from_z: 0.0,
        steps: vec![
            Step::to("wade in", [x, 2.0, z + 5.0], Motion(|m| m == Pose::Swim)).unless(lake_done),
            Step::to("swim out", [x, 2.0, z], Near(6.0)).unless(lake_done),
            Step::to("dive", [x, y, z], Touching(1.2))
                .tap(Buttons::CROUCH)
                .look(relic)
                .unless(lake_done),
            Step::to("up", [x - 4.0, 2.0, z + 3.0], Motion(|m| m != Pose::Dive))
                .hold(Buttons::JUMP),
            Step::to("back to the shore", [x - 14.5, 2.2, z + 6.5], Near(1.0)),
        ],
    }]
}

/// The collapsing bridge, at full speed.
pub fn escape() -> Vec<Section> {
    use Gait::*;
    use Until::*;
    let ring = slm_level::layout().grapples[2].position;
    let hook = slm_level::layout().grapples[3].position;
    vec![
        Section {
            name: "bridge",
            from_z: -230.0,
            steps: vec![
                Step::to("sprint", [0.0, 4.0, -252.0], PastZ(-247.3)).gait(Sprint),
                Step::to("jump", [-0.4, 4.0, -258.0], LandedPastZ(-251.4))
                    .gait(Sprint)
                    .hold(Buttons::JUMP),
                Step::to("beam", [-0.8, 4.0, -260.0], PastZ(-254.6)).gait(Sprint),
                Step::to("slide", [-0.9, 4.0, -262.0], PastZ(-260.0)).tap(Buttons::CROUCH),
                Step::to("run up", [-1.4, 4.0, -266.0], PastZ(-264.0)).gait(Sprint),
                Step::to("jump to the wall", [-1.9, 4.0, -270.0], Motion(is_wall_run))
                    .hold(Buttons::JUMP)
                    .timeout(2.0),
                Step::to("wall run", [-1.5, 4.0, -280.0], LandedPastZ(-274.8)),
            ],
        },
        Section {
            name: "second chasm",
            from_z: -274.8,
            steps: vec![
                Step::to("to the edge", [0.0, 4.0, -290.0], PastZ(-283.3)).gait(Sprint),
                Step::to("leap", [0.0, 4.0, -297.0], Time(0.2)).hold(Buttons::JUMP),
                Step::to("aim", [0.0, 4.0, -297.0], HookReady).look(ring),
                Step::to("catch the ring", [0.0, 4.5, -320.0], Motion(is_swing))
                    .hold(Buttons::GRAPPLE),
                Step::to("swing", [0.0, 4.5, -320.0], Motion(|m| !is_swing(m)))
                    .hold(Buttons::GRAPPLE),
                Step::to("land", [0.0, 4.5, -330.0], LandedPastZ(-310.8)),
            ],
        },
        Section {
            name: "tower",
            from_z: -310.8,
            steps: vec![
                Step::to("look up", [0.0, 4.5, -316.0], HookReady)
                    .gait(Walk)
                    .look(hook),
                Step::to("zip", [0.0, 4.5, -316.0], Motion(is_zip))
                    .gait(Walk)
                    .look(hook)
                    .hold(Buttons::GRAPPLE),
                Step::to("over the edge", [0.0, 12.0, -340.0], LandedPastZ(-333.5)),
                Step::to("balcony", [0.6, 12.0, -346.0], PastZ(-341.0)),
            ],
        },
    ]
}

fn is_wall_run(m: Pose) -> bool {
    matches!(m, Pose::WallRun { .. })
}

fn is_swing(m: Pose) -> bool {
    m == Pose::Swing
}

fn is_zip(m: Pose) -> bool {
    m == Pose::Zip
}
