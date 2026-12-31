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
    assert_eq!(g.sim().journey.progress.talents.coins, 35);
    assert!(g.view().hud.quests.is_empty());
    press(&mut g, cancel);
    open(&mut g, KEEPER);
    press(&mut g, ok);
    assert_eq!(g.sim().player.vials, 1);
    assert_eq!(g.sim().journey.progress.talents.coins, 35);
}

#[test]
fn alba_opens_the_shop_once() {
    let mut g = start();
    g.debug_teleport(CheckpointId::Aurelia);
    open(&mut g, slm_level::aurelia::HOST);
    press(&mut g, Buttons::UI_UP);
    press(&mut g, Buttons::UI_UP);
    press(&mut g, Buttons::UI_ACCEPT);
    let palette = g.view().hud.talents;
    assert!(
        palette.open_shop && palette.safe && palette.market,
        "{palette:?}"
    );
    g.acknowledge_shop();
    assert!(!g.view().hud.talents.open_shop);
    press(&mut g, Buttons::empty());
    assert!(!g.sim().journey.open() && !g.view().hud.talents.open_shop);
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

#[test]
fn a_stranger_can_correct_mara_and_help_without_taking_a_bounty() {
    use slm_level::aurelia::{CLERK, HOST, LIGHTER};
    let mut g = start();
    g.debug_teleport(CheckpointId::Aurelia);
    open(&mut g, LIGHTER);
    let line = |g: &Game| g.view().hud.conversation.as_ref().unwrap().line;
    assert_eq!(line(&g), "mara.first");
    press(&mut g, Buttons::UI_ACCEPT);
    assert_eq!(line(&g), "mara.sorry");
    press(&mut g, Buttons::UI_DOWN);
    press(&mut g, Buttons::UI_DOWN);
    press(&mut g, Buttons::UI_ACCEPT);
    assert_eq!(line(&g), "mara.flame");
    assert!(
        g.view()
            .props
            .iter()
            .any(|p| p.kind == slm_core::view::PropKind::Wick)
    );
    press(&mut g, Buttons::UI_BACK);
    let p = g.sim().journey.progress;
    assert!(p.corrected && p.lit && p.mail == Stage::Available);
    let mut next = start();
    next.continue_from(CheckpointId::Aurelia, p, 0);
    open(&mut next, HOST);
    assert_eq!(line(&next), "alba.light");
    press(&mut next, Buttons::UI_BACK);
    open(&mut next, CLERK);
    assert_eq!(line(&next), "ines.first");
    assert!(!next.sim().journey.progress.registered);
}

#[test]
fn bridge_suppresses_attacks_and_still_allows_movement() {
    use slm_core::view::Motion;
    let mut g = start();
    g.debug_teleport(CheckpointId::Aurelia);
    let z = g.sim().player.pos.z;
    for _ in 0..40 {
        g.update(
            &InputFrame {
                held: Buttons::FIRE | Buttons::AIM | Buttons::HEAVY | Buttons::LIGHT,
                move_axis: glam::Vec2::Y,
                ..Default::default()
            },
            1. / 30.,
        );
        let silver = &g.view().actors[0];
        assert_eq!(silver.body.motion, Motion::Ground);
        assert_eq!(silver.loadout.sword_out, 0.);
        assert_eq!(silver.loadout.pistols_out, 0.);
    }
    assert!(g.sim().player.pos.z < z - 3.);
}

#[test]
fn courier_walks_from_the_mill_and_earns_a_reference() {
    use slm_game::bot::Arrival;
    let mut g = start();
    g.debug_flags().immortal = true;
    g.debug_teleport(CheckpointId::Mill);
    let mut route = Arrival::new(1);
    let mut visited = vec![];
    for _ in 0..30 * 165 {
        let f = route.input(&g, 1. / 30.);
        g.update(&f, 1. / 30.);
        let s = g.sim();
        if let Some(c) = &g.view().hud.conversation
            && visited.last() != Some(&c.line)
        {
            visited.push(c.line);
        }
        if s.journey.progress.registered {
            break;
        }
    }
    assert!(
        visited.contains(&"mara.first") && visited.contains(&"mara.clear"),
        "{visited:?}"
    );
    let p = g.sim().journey.progress;
    assert!(
        p.mill_clear && p.satchel && p.mail == Stage::Paid && p.registered,
        "{visited:?}"
    );
    assert_eq!(g.sim().level.checkpoint, CheckpointId::Aurelia);
    assert!(g.view().hud.quests.is_empty());
    let vials = g.sim().player.vials;
    assert!(vials >= 2);
    g.continue_from(CheckpointId::Aurelia, p, vials);
    open(&mut g, slm_level::aurelia::WRIGHT);
    assert_eq!(
        g.view().hud.conversation.as_ref().unwrap().line,
        "teo.after"
    );
    press(&mut g, Buttons::UI_ACCEPT);
    assert_eq!(g.sim().player.vials, vials);
}

#[test]
fn walk_from_the_sluice_to_the_registry_and_keep_all_three_jobs() {
    let mut g = start();
    g.debug_flags().immortal = true;
    let mut bot = Road::new(1, false);
    for _ in 0..30 * 320 {
        let frame = bot.input(&g, 1. / 30.);
        g.update(&frame, 1. / 30.);
        if g.sim().journey.progress.registered {
            break;
        }
    }
    let p = g.sim().journey.progress;
    assert!(p.registered, "{:?} {p:?}", g.sim().player.pos);
    assert_eq!([p.bounty, p.lamp, p.mail], [Stage::Paid; 3]);
}

#[test]
fn offering_help_at_once_gives_directions_and_both_goals() {
    let mut g = start();
    g.debug_teleport(CheckpointId::Aurelia);
    open(&mut g, slm_level::aurelia::LIGHTER);
    press(&mut g, Buttons::UI_DOWN);
    press(&mut g, Buttons::UI_DOWN);
    press(&mut g, Buttons::UI_ACCEPT);
    assert_eq!(
        g.view().hud.conversation.as_ref().unwrap().line,
        "mara.request"
    );
    press(&mut g, Buttons::UI_ACCEPT);
    assert!(!g.sim().journey.open());
    assert_eq!(g.sim().journey.progress.mail, Stage::Active);
    let goals = &g.view().hud.quests[0].goals;
    assert_eq!(goals.len(), 2);
    assert!(goals.iter().all(|g| g.count == 0));
    open(&mut g, slm_level::aurelia::CLERK);
    press(&mut g, Buttons::UI_ACCEPT);
    assert_eq!(
        g.view().hud.conversation.as_ref().unwrap().line,
        "ines.ledger"
    );
    assert!(!g.sim().journey.progress.registered);
}

#[test]
fn starting_from_town_can_recover_the_bag_before_alerting_the_patrol() {
    let mut g = start();
    g.debug_flags().immortal = true;
    g.debug_teleport(CheckpointId::Aurelia);
    let mut route = slm_game::bot::Arrival::new(1);
    let mut bag_first = false;
    for _ in 0..30 * 165 {
        let input = route.input(&g, 1. / 30.);
        g.update(&input, 1. / 30.);
        let p = g.sim().journey.progress;
        bag_first |= p.satchel && !p.mill_clear;
        if p.registered {
            break;
        }
    }
    let p = g.sim().journey.progress;
    assert!(
        bag_first && p.mill_clear && p.registered,
        "{:?} {p:?}",
        g.sim().player.pos
    );
}

#[test]
fn walk_through_the_inn_up_the_weavers_steps_and_back_via_the_gardens() {
    use slm_level::aurelia::{HOST, heights::TOP};
    let mut g = start();
    g.debug_flags().immortal = true;
    g.debug_teleport(CheckpointId::Aurelia);
    let mut route = slm_game::bot::Arrival::new(1);
    let mut vials = None;
    let mut saw_workshop = false;
    let mut saw_garden = false;
    for _ in 0..30 * 240 {
        let frame = route.input(&g, 1. / 30.);
        g.update(&frame, 1. / 30.);
        let sim = g.sim();
        let p = sim.journey.progress;
        if p.kite == Stage::Active {
            vials.get_or_insert(sim.player.vials);
            if p.thread && !p.fabric && !saw_workshop {
                assert!((sim.player.pos.y - TOP).abs() < 0.35);
                assert_eq!(g.view().hud.quests[0].goals[1].count, 1);
                saw_workshop = true;
            }
            if p.kite_ready() && !saw_garden {
                assert!((sim.player.pos.y - TOP).abs() < 0.35);
                assert_eq!(g.view().hud.quests[0].target, HOST);
                saw_garden = true;
            }
        }
        if p.kite == Stage::Paid {
            break;
        }
    }
    let saved = g.sim().journey.progress;
    assert_eq!(saved.kite, Stage::Paid, "{:?}", g.sim().player.pos);
    assert!(saw_workshop && saw_garden);
    let reward = vials.unwrap() + 1;
    assert_eq!(g.sim().player.vials, reward);
    assert!(g.view().hud.quests.is_empty());
    g.continue_from(CheckpointId::Aurelia, saved, reward);
    open(&mut g, HOST);
    assert_eq!(
        g.view().hud.conversation.as_ref().unwrap().line,
        "kite.after"
    );
    assert!(
        g.view()
            .props
            .iter()
            .any(|p| p.kind == slm_core::view::PropKind::Kite)
    );
}

#[test]
fn the_kite_can_be_found_first_and_the_thread_after_reloading() {
    use slm_level::aurelia::{
        HOST,
        heights::{KITE, THREAD},
    };
    let mut g = start();
    g.debug_teleport(CheckpointId::Aurelia);
    open(&mut g, HOST);
    press(&mut g, Buttons::UI_ACCEPT);
    press(&mut g, Buttons::UI_ACCEPT);
    place(&mut g, KITE);
    press(&mut g, Buttons::INTERACT);
    let p = g.sim().journey.progress;
    assert!(p.fabric && !p.thread);
    g.continue_from(CheckpointId::Aurelia, p, 0);
    place(&mut g, THREAD);
    press(&mut g, Buttons::INTERACT);
    assert!(g.sim().journey.progress.kite_ready());
    open(&mut g, HOST);
    press(&mut g, Buttons::UI_ACCEPT);
    assert_eq!(g.sim().player.vials, 1);
    press(&mut g, Buttons::UI_BACK);
    open(&mut g, HOST);
    press(&mut g, Buttons::UI_ACCEPT);
    assert_eq!(g.sim().player.vials, 1);
}
