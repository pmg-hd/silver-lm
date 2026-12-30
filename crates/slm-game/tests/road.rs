use glam::Vec3;
use slm_core::input::{Buttons, InputFrame};
use slm_game::{
    Game,
    bot::Road,
    enemies::{Encounter, Status},
    journey::{Progress, Stage},
};
use slm_level::{
    CheckpointId,
    road::{BOARD, KEEPER, LENS, PRISM},
};

fn start() -> Game {
    let mut game = Game::new(Default::default(), Default::default());
    game.begin();
    game.debug_teleport(CheckpointId::Aqueduct);
    game
}
fn press(g: &mut Game, b: Buttons) {
    g.update(
        &InputFrame {
            pressed: b,
            held: b,
            ..Default::default()
        },
        1. / 30.,
    );
    g.update(&InputFrame::default(), 1. / 30.);
}
fn place(g: &mut Game, p: Vec3) {
    g.debug_place(p + Vec3::Z * 1.5, 0.);
    press(g, Buttons::empty());
}
fn open(g: &mut Game, p: Vec3) {
    place(g, p);
    press(g, Buttons::INTERACT);
    assert!(g.sim().journey.open(), "{:?}", g.sim().player.pos);
}

#[test]
fn board_referral_choices_checklist_and_one_time_payment() {
    let mut g = start();
    open(&mut g, BOARD);
    let ok = Buttons::UI_ACCEPT | Buttons::JUMP;
    let cancel = Buttons::UI_BACK | Buttons::DODGE;
    press(&mut g, Buttons::UI_DOWN | Buttons::INTERACT);
    assert_eq!(g.view().hud.conversation.as_ref().unwrap().selected, 1);
    press(&mut g, ok);
    press(&mut g, ok);
    assert!(g.sim().player.ground.is_some());
    assert_eq!(g.sim().journey.progress.lamp, Stage::Referred);
    assert_eq!(g.view().hud.quests[0].goals[0].label, "job.ask");
    open(&mut g, KEEPER);
    press(&mut g, Buttons::UI_DOWN);
    press(&mut g, ok);
    assert_eq!(
        g.view().hud.conversation.as_ref().unwrap().line,
        "iria.history"
    );
    press(&mut g, cancel);
    assert!(!g.sim().journey.open());
    open(&mut g, KEEPER);
    press(&mut g, ok);
    press(&mut g, ok);
    assert_eq!(g.sim().journey.progress.lamp, Stage::Active);
    assert_eq!(g.view().hud.quests[0].goals.len(), 2);
    place(&mut g, PRISM);
    press(&mut g, Buttons::INTERACT);
    assert_eq!(g.view().hud.quests[0].goals[1].count, 1);
    assert_eq!(g.view().hud.quests[0].goals[0].count, 0);
    let p = g.sim().journey.progress;
    let mut g = start();
    g.continue_from(CheckpointId::Quarry, p, 0);
    place(&mut g, LENS);
    press(&mut g, Buttons::INTERACT);
    assert_eq!(g.view().hud.quests[0].goals[2].label, "job.return");
    open(&mut g, KEEPER);
    press(&mut g, ok);
    assert_eq!(g.sim().player.vials, 1);
    assert!(g.view().hud.quests.is_empty());
    press(&mut g, cancel);
    open(&mut g, KEEPER);
    press(&mut g, ok);
    assert_eq!(g.sim().player.vials, 1);
}

#[test]
fn bounty_works_after_victory_and_survives_continue() {
    let mut g = start();
    g.continue_from(
        CheckpointId::Quarry,
        Progress {
            cleared: true,
            ..Default::default()
        },
        1,
    );
    open(&mut g, BOARD);
    for _ in 0..2 {
        press(&mut g, Buttons::UI_ACCEPT);
    }
    assert_eq!(g.view().hud.quests[0].goals[0].count, 7);
    open(&mut g, KEEPER);
    press(&mut g, Buttons::UI_ACCEPT);
    assert_eq!(g.sim().player.vials, 3);
    assert_eq!(g.sim().journey.progress.bounty, Stage::Paid);
    g.restart_checkpoint();
    assert!(!g.sim().journey.open());
    assert_eq!(g.sim().enemies.status(Encounter::Quarry), Status::Defeated);
}

#[test]
fn walk_from_the_aqueduct_and_fight_both_groups() {
    let mut g = start();
    g.debug_flags().immortal = true;
    let mut bot = Road::new(1, false);
    let mut arrived = false;
    let mut second = false;
    let mut cleared = false;
    for _ in 0..30 * 150 {
        let frame = bot.input(&g, 1. / 30.);
        g.update(&frame, 1. / 30.);
        let sim = g.sim();
        let live = sim.enemies.alive(Encounter::Quarry);
        if !arrived && live > 0 {
            assert_eq!(sim.level.checkpoint, CheckpointId::Quarry);
            assert_eq!(live, 3);
            arrived = true;
        }
        second |= live >= 4;
        if sim.journey.progress.cleared && !cleared {
            assert_eq!(g.view().hud.quests.len(), 2);
            assert_eq!(g.view().hud.quests[0].goals[0].count, 7);
            cleared = true;
        }
        if sim.journey.progress.lamp == Stage::Paid {
            break;
        }
    }
    assert_eq!(g.sim().level.checkpoint, CheckpointId::Aqueduct);
    assert!(arrived && second && cleared);
    assert_eq!(g.sim().journey.progress.bounty, Stage::Paid);
    assert_eq!(g.sim().journey.progress.lamp, Stage::Paid);
    assert!(g.view().hud.quests.is_empty());
    assert!(g.sim().player.vials >= 3);
}

#[test]
fn holding_the_stick_through_multiple_render_frames_moves_only_one_row() {
    let mut g = start();
    open(&mut g, BOARD);
    for _ in 0..30 {
        g.update(
            &InputFrame {
                move_axis: glam::Vec2::NEG_Y,
                ..Default::default()
            },
            1. / 30.,
        );
    }
    assert_eq!(g.view().hud.conversation.as_ref().unwrap().selected, 1);
    press(&mut g, Buttons::empty());
    g.update(
        &InputFrame {
            move_axis: glam::Vec2::NEG_Y,
            ..Default::default()
        },
        1. / 30.,
    );
    assert_eq!(g.view().hud.conversation.as_ref().unwrap().selected, 2);
}
