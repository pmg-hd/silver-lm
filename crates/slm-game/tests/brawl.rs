//! A group of soldiers around her: whose turn it is, who is announced, who loses sight of her.

mod common;

use std::collections::BTreeMap;

use common::{Pad, sim_with};
use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::{Buttons, InputFrame};
use slm_core::math::{Rng, flat, wrap_angle, yaw_forward, yaw_of};
use slm_core::view::ActorId;
use slm_game::STEP;
use slm_game::combat::tuning as t;
use slm_game::enemies::{Act, Encounter, Enemy, Status};
use slm_game::player::ViewDir;
use slm_game::scenario::Drill;
use slm_game::sim::Sim;

const ARENA: Encounter = Encounter::Arena;

fn arena(drill: Drill) -> Pad {
    let mut sim = sim_with(slm_level::layout().arena_center, 0.0, &[]);
    sim.enter_arena(drill);
    sim.debug.immortal = true;
    Pad::new(sim)
}

/// The same limits as the picture and the arcs of the HUD.
fn seen(view: &ViewDir, e: &Enemy) -> bool {
    let to = e.center() - view.eye;
    let right = yaw_forward(view.yaw - std::f32::consts::FRAC_PI_2);
    let deep = to.dot(view.forward);
    deep > 0.6 && to.dot(right).abs() < deep * 0.78
}

/// Runs about, turns the view, dodges and cuts, as somebody would who does not think much.
struct Restless {
    rng: Rng,
    stick: Vec2,
    turn: f32,
    left: f32,
    button: Buttons,
    pause: f32,
}

impl Restless {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            stick: Vec2::ZERO,
            turn: 0.0,
            left: 0.0,
            button: Buttons::empty(),
            pause: 0.0,
        }
    }

    fn step(&mut self, pad: &mut Pad) {
        self.left -= STEP;
        self.pause -= STEP;
        if self.left <= 0.0 {
            self.left = self.rng.range(0.2, 1.1);
            let still = self.rng.unit() < 0.4;
            let angle = self.rng.range(0.0, std::f32::consts::TAU);
            self.stick = if still {
                Vec2::ZERO
            } else {
                Vec2::from_angle(angle)
            };
            self.turn = self.rng.range(-1.6, 1.6);
        }
        if self.pause <= 0.0 {
            self.pause = self.rng.range(0.15, 0.7);
            self.button = match (self.rng.unit() * 8.0) as u32 {
                0..=2 => Buttons::LIGHT,
                3 => Buttons::DODGE,
                4 => Buttons::PARRY,
                5 => Buttons::JUMP,
                _ => Buttons::empty(),
            };
        }
        let held = if self.pause > 0.08 {
            self.button
        } else {
            Buttons::empty()
        };
        pad.sim.controls.frame(&InputFrame {
            held,
            move_axis: self.stick,
            ..Default::default()
        });
        pad.sim.camera.look(self.turn * STEP, 0.0);
        pad.sim.step();
        pad.acts |= pad.sim.combat.acts;
    }
}

/// One blow as it is seen from outside.
#[derive(Default)]
struct Watched {
    glint: Option<f32>,
    breath: Option<f32>,
    hidden_early: bool,
}

#[test]
fn turns_are_given_by_the_moment_a_blow_lands() {
    let mut blows = 0;
    let mut hidden = 0;
    for seed in 0..6 {
        let mut pad = arena(Drill::Waves);
        let mut player = Restless::new(seed);
        let mut open: BTreeMap<ActorId, Watched> = BTreeMap::new();
        for _ in 0..(40.0 / STEP) as u32 {
            let view = pad.sim.camera.direction();
            pad.sim.events.clear();
            player.step(&mut pad);
            let coming: Vec<(&Enemy, f32)> = pad
                .sim
                .enemies
                .of(ARENA)
                .filter_map(|e| Some((e, e.blow_in()?.0)))
                .collect();
            assert!(coming.len() <= t::ATTACK_TOKENS);
            for (i, a) in coming.iter().enumerate() {
                assert!(!a.0.blow_in().unwrap().1, "nothing unblockable in a crowd");
                for b in &coming[i + 1..] {
                    let apart = (a.1 - b.1).abs();
                    assert!(apart > t::CONTACT_SPACING - 1e-3, "{apart}");
                }
            }
            open.retain(|id, _| coming.iter().any(|(e, _)| e.id == *id));
            for (e, left) in &coming {
                let new = !open.contains_key(&e.id);
                let blow = open.entry(e.id).or_default();
                blows += u32::from(new);
                let near = |pos: Vec3, reach: f32| pos.distance(e.center()) < reach;
                for event in &pad.sim.events {
                    match *event {
                        GameEvent::BlowComing { pos } if near(pos, 0.3) => {
                            blow.breath = Some(*left);
                        }
                        GameEvent::EnemyTelegraph { pos, .. } if near(pos, 1.3) => {
                            // Two can stand close together: his own is the one that is due.
                            if (left - t::PARRY_LEAD).abs() < 0.05 {
                                blow.glint = Some(*left);
                            }
                        }
                        _ => {}
                    }
                }
                if (left - t::BREATH_LEAD).abs() < STEP && !seen(&view, e) {
                    blow.hidden_early = true;
                }
                if *left < t::PARRY_LEAD - 0.05 {
                    let glint = blow.glint.expect("every blow glints");
                    assert!((glint - t::PARRY_LEAD).abs() <= STEP + 1e-4, "{glint}");
                    if std::mem::take(&mut blow.hidden_early) {
                        hidden += 1;
                        assert!(blow.breath.is_some_and(|b| b >= 0.75), "{:?}", blow.breath);
                    }
                }
            }
        }
    }
    assert!(blows > 80 && hidden > 5, "{blows} blows, {hidden} hidden");
}

#[test]
fn at_most_one_strikes_from_out_of_the_picture() {
    for seed in 0..4 {
        let mut pad = arena(Drill::Counter);
        let mut player = Restless::new(seed);
        let mut before: Vec<ActorId> = Vec::new();
        for _ in 0..(25.0 / STEP) as u32 {
            let view = pad.sim.camera.direction();
            player.step(&mut pad);
            let coming: Vec<_> = pad
                .sim
                .enemies
                .of(ARENA)
                .filter(|e| e.blow_in().is_some())
                .collect();
            for e in &coming {
                let fresh = !before.contains(&e.id);
                let others = coming
                    .iter()
                    .filter(|o| o.id != e.id && !seen(&view, o))
                    .count();
                assert!(!fresh || seen(&view, e) || others == 0);
            }
            before = coming.iter().map(|e| e.id).collect();
        }
    }
}

#[test]
fn the_counter_drill_always_has_somebody_behind() {
    let mut pad = arena(Drill::Counter);
    pad.wait(7.0);
    let (mut behind, mut from_behind) = (0, 0);
    let steps = (20.0 / STEP) as u32;
    for _ in 0..steps {
        pad.sim.events.clear();
        pad.wait(STEP);
        let view = pad.sim.camera.direction();
        let feet = pad.sim.player.pos;
        let there = |e: &Enemy| {
            let to = flat(e.pos - feet);
            to.length() < 4.0 && wrap_angle(yaw_of(to) - view.yaw).abs() > 1.7
        };
        behind += u32::from(pad.sim.enemies.of(ARENA).any(there));
        from_behind += pad.count(|e| matches!(e, GameEvent::BlowComing { .. }));
    }
    assert!(behind as f32 > 0.8 * steps as f32, "{behind} of {steps}");
    assert!(from_behind >= 4, "{from_behind}");
}

#[test]
fn two_rings_that_never_stand_still() {
    let mut pad = arena(Drill::Waves);
    // The second group, with whoever is left of the first.
    fell_all(&mut pad, 1);
    pad.until(2.0, "the next group", |sim| sim.enemies.alive(ARENA) > 1);
    pad.wait(6.0);
    let feet = pad.sim.player.pos;
    let gaps: Vec<f32> = pad
        .sim
        .enemies
        .of(ARENA)
        .filter(|e| e.alive())
        .map(|e| flat(e.pos - feet).length())
        .collect();
    let inner = gaps.iter().filter(|g| **g < 3.8).count();
    assert!((2..=t::INNER_PLACES + 1).contains(&inner), "{gaps:?}");
    // Within a few seconds everybody has gone somewhere.
    let mut travelled: BTreeMap<ActorId, f32> = BTreeMap::new();
    for _ in 0..(4.0 / STEP) as u32 {
        let was: Vec<_> = pad.sim.enemies.of(ARENA).map(|e| (e.id, e.pos)).collect();
        pad.wait(STEP);
        for (id, pos) in was {
            if let Some(e) = pad.sim.enemies.get(id) {
                *travelled.entry(id).or_default() += e.pos.distance(pos);
            }
        }
    }
    assert!(travelled.values().all(|m| *m > 0.8), "{travelled:?}");
}

/// Kills everybody but `leave`.
fn fell_all(pad: &mut Pad, leave: usize) {
    let ids: Vec<_> = pad
        .sim
        .enemies
        .of(ARENA)
        .filter(|e| e.alive())
        .map(|e| e.id)
        .collect();
    let mut events = Vec::new();
    for id in ids.into_iter().skip(leave) {
        let foe = pad.sim.enemies.get_mut(id).unwrap();
        foe.take(
            &slm_game::enemies::Wound {
                source: slm_game::enemies::Source::Blade,
                damage: 1000.0,
                stagger: 0.0,
                dir: Vec3::X,
                push: 0.0,
                lift: slm_game::enemies::Lift::None,
                point: Vec3::ZERO,
            },
            &mut events,
        );
    }
}

#[test]
fn each_crowd_defeat_restores_a_little_health_once_including_the_last() {
    let mut pad = arena(Drill::Waves);
    pad.sim.place(slm_level::layout().arena_center, 0.0);
    pad.sim.debug.immortal = false;
    pad.sim.player.health = 0.5;
    let vials = pad.sim.player.vials;
    pad.wait(STEP);
    assert_eq!(
        pad.sim
            .enemies
            .of(ARENA)
            .filter(|e| e.hostile() && e.pos.distance(pad.sim.player.pos) < t::CROWD_RANGE)
            .count(),
        3
    );
    fell_all(&mut pad, 1);
    pad.wait(STEP);
    assert!((pad.sim.player.health - (0.5 + 2.0 * t::CROWD_RECOVERY)).abs() < 1e-5);
    pad.wait(0.1);
    assert!((pad.sim.player.health - (0.5 + 2.0 * t::CROWD_RECOVERY)).abs() < 1e-5);
    pad.sim.player.health = 0.99;
    fell_all(&mut pad, 0);
    pad.wait(STEP);
    assert_eq!(pad.sim.player.health, 1.0);
    assert_eq!(pad.sim.player.vials, vials);
    assert_eq!(
        pad.sim
            .events
            .iter()
            .filter(|e| matches!(e, GameEvent::Heal { .. }))
            .count(),
        2
    );
}

#[test]
fn a_lone_opponent_does_not_grant_crowd_recovery() {
    let mut pad = arena(Drill::Waves);
    pad.sim.place(slm_level::layout().arena_center, 0.0);
    pad.sim.debug.immortal = false;
    fell_all(&mut pad, 1);
    pad.sim.player.health = 0.5;
    pad.wait(STEP);
    fell_all(&mut pad, 0);
    pad.wait(STEP);
    assert_eq!(pad.sim.player.health, 0.5);
}

#[test]
fn waves_come_by_themselves_and_never_too_many() {
    let mut pad = arena(Drill::Waves);
    for (size, left) in [(3, 1), (5, 1), (7, 0)] {
        let alive = pad.sim.enemies.alive(ARENA);
        assert!((size..=8).contains(&alive), "{alive} instead of {size}");
        fell_all(&mut pad, left);
        assert_eq!(
            pad.sim.enemies.status(ARENA) == Status::Fighting,
            size != 7,
            "after {size}"
        );
        if size != 7 {
            pad.until(2.0, "the next group", |sim| sim.enemies.alive(ARENA) > left);
            // They come from the edge and need a moment to arrive.
            let feet = pad.sim.player.pos;
            let near = pad.sim.enemies.of(ARENA).filter(|e| e.alive());
            assert!(near.filter(|e| e.pos.distance(feet) < 6.9).count() <= left);
        }
    }
    pad.wait(3.0);
    assert_eq!(pad.sim.enemies.alive(ARENA), 0);
    assert_eq!(pad.sim.enemies.status(ARENA), Status::Defeated);
}

#[test]
fn whoever_she_passes_loses_her_for_a_moment() {
    let mut pad = arena(Drill::Leap);
    fell_all(&mut pad, 1);
    let close = |sim: &Sim| {
        let feet = sim.player.pos;
        let mut there = sim.enemies.of(ARENA).filter(|e| {
            let near = e.alive() && matches!(e.act, Act::Free) && e.pos.distance(feet) < 2.8;
            near && flat(feet - e.pos).angle_between(e.facing()) < 0.5
        });
        there.next().map(|e| e.id)
    };
    pad.until(12.0, "somebody to come close", |sim| close(sim).is_some());
    let him = pad.sim.enemies.get(close(&pad.sim).unwrap()).unwrap();
    let (id, pos, facing, yaw) = (him.id, him.pos, him.facing(), him.yaw);
    // To his back in one bound.
    pad.sim.player.pos = pos - facing * 1.2;
    let mut turned = 0.0f32;
    let mut late = 0.0;
    for _ in 0..(1.4 / STEP) as u32 {
        pad.wait(STEP);
        late += STEP;
        let him = pad.sim.enemies.get(id).unwrap();
        turned = turned.max(wrap_angle(him.yaw - yaw).abs());
        if late < t::LOST_TIME - 0.02 {
            assert!(turned < 0.02, "he turns after {late} s");
            assert!(!him.is_attacking());
        }
        if late < 0.8 {
            // Never faster than his own feet allow.
            assert!(turned < (late - t::LOST_TIME + 0.05).max(0.01) * t::BRAWLER_TURN);
        }
    }
    assert!(turned > 1.5, "he finds her again: {turned}");
}

#[test]
fn a_long_chain_makes_them_give_ground() {
    let ring = |links: u32| {
        let mut pad = arena(Drill::Leap);
        pad.wait(5.0);
        let mut sum = 0.0;
        let mut count = 0;
        for i in 0..(5.0 / STEP) as u32 {
            // A chain is refreshed while she fights on.
            if i % 120 == 0 && links > 0 {
                while pad.sim.player.flow.links() < links + i / 120 {
                    pad.sim.player.flow.link();
                }
            }
            pad.wait(STEP);
            let feet = pad.sim.player.pos;
            for e in pad
                .sim
                .enemies
                .of(ARENA)
                .filter(|e| matches!(e.act, Act::Free))
            {
                let gap = flat(e.pos - feet).length();
                if gap < 4.0 {
                    sum += gap;
                    count += 1;
                }
            }
        }
        sum / count as f32
    };
    let (plain, chain) = (ring(0), ring(8));
    assert!(chain > plain + 0.4, "{plain} m, {chain} m after a chain");
}

#[test]
fn standing_still_is_punished_and_the_same_seed_is_the_same_fight() {
    let fight = |seed| {
        let mut pad = arena(Drill::Waves);
        pad.sim.debug.immortal = false;
        let mut player = Restless::new(seed);
        let mut trace = Vec::new();
        for i in 0..(20.0 / STEP) as u32 {
            player.step(&mut pad);
            if i % 60 == 0 {
                let p = pad.sim.player.pos;
                trace.push(p.to_array().map(f32::to_bits));
                trace.extend(
                    pad.sim
                        .enemies
                        .of(ARENA)
                        .map(|e| e.pos.to_array().map(f32::to_bits)),
                );
            }
        }
        trace
    };
    assert_eq!(fight(4), fight(4));

    let mut pad = arena(Drill::Waves);
    pad.sim.debug.immortal = false;
    let mut lowest = 1.0f32;
    for _ in 0..(30.0 / STEP) as u32 {
        pad.wait(STEP);
        lowest = lowest.min(pad.sim.player.health);
    }
    assert!(lowest < 0.4, "{lowest}");
}

/// What a fight is made of. For tuning: `--ignored --nocapture`.
#[test]
#[ignore = "prints numbers, checks nothing"]
fn numbers_of_the_showcase() {
    use slm_core::settings::{ControlSettings, GameplaySettings};
    use slm_game::combat::PlayerActs;
    use slm_game::scenario::Scenario;
    for drill in Drill::ALL {
        for seed in 1..4 {
            let mut game = slm_game::Game::with_scenario(
                GameplaySettings::default(),
                ControlSettings::default(),
                Scenario::Arena(drill),
            );
            let mut bot = slm_game::bot::Showcase::new(drill, seed);
            let (mut seconds, mut blows, mut stopped) = (0.0, 0, 0.0);
            let mut before = Vec::new();
            let mut acts: BTreeMap<String, u32> = BTreeMap::new();
            let mut lowest = 1.0f32;
            let mut downs = 0;
            while !bot.done() && seconds < 150.0 {
                let input = bot.input(&game, 1.0 / 60.0);
                let events = game.update(&input, 1.0 / 60.0).events.clone();
                seconds += 1.0 / 60.0;
                let sim = game.sim();
                if sim.combat.tempo.scale() == t::HITSTOP_SCALE {
                    stopped += 1.0 / 60.0;
                }
                let now: Vec<_> = sim
                    .enemies
                    .of(ARENA)
                    .filter(|e| e.blow_in().is_some())
                    .map(|e| e.id)
                    .collect();
                blows += now.iter().filter(|id| !before.contains(*id)).count();
                before = now;
                for flag in sim.combat.acts.iter_names() {
                    if flag.1.intersects(PlayerActs::all()) {
                        *acts.entry(flag.0.to_owned()).or_default() += 1;
                    }
                }
                for event in &events {
                    let name = match event {
                        GameEvent::PlayerHurt { .. } => "hurt",
                        GameEvent::BlowComing { .. } => "breath",
                        GameEvent::Leap { .. } => "leap",
                        GameEvent::Throw { .. } => "throw",
                        GameEvent::EnemyDeath { .. } => "death",
                        GameEvent::Parry { perfect: true, .. } => "perfect",
                        GameEvent::PlayerDown { .. } => {
                            downs += 1;
                            "down"
                        }
                        _ => continue,
                    };
                    *acts.entry(format!("*{name}")).or_default() += 1;
                }
                lowest = lowest.min(sim.player.health);
            }
            println!(
                "{} {seed}: {seconds:.0} s, {blows} blows, stopped {:.0} %, lowest {lowest:.2}, {downs} downs, {:?}",
                drill.name(),
                stopped / seconds * 100.0,
                acts.iter()
                    .filter(|(k, _)| k.starts_with('*'))
                    .collect::<Vec<_>>()
            );
        }
    }
}

/// Somebody who only presses the attack towards the closest one, and never answers a blow. A
/// crowd must not be a stroll for him.
#[test]
fn whoever_only_mashes_pays_for_it() {
    let mut lost = 0;
    let mut full_bar_taken = 0;
    for seed in 0..12u32 {
        // Half of them push the stick at him as well.
        let stick = if seed < 6 { Vec2::ZERO } else { Vec2::Y * 0.8 };
        let mut pad = arena(Drill::Waves);
        pad.sim.debug.immortal = false;
        let (mut lowest, mut seconds) = (1.0f32, 0.0);
        let (mut downs, mut hurt) = (0, 0);
        let mut damage = 0.0;
        for i in 0..(60.0 / STEP) as u32 {
            pad.look_at_enemies();
            let held = if (i + seed * 5) % 24 < 8 {
                Buttons::LIGHT
            } else {
                Buttons::empty()
            };
            pad.step(held, stick);
            seconds += STEP;
            lowest = lowest.min(pad.sim.player.health);
            downs += pad.count(|e| matches!(e, GameEvent::PlayerDown { .. }));
            hurt += pad.count(|e| matches!(e, GameEvent::PlayerHurt { .. }));
            for event in &pad.sim.events {
                if let GameEvent::PlayerHurt { amount, .. } = event {
                    damage += *amount;
                }
            }
            pad.sim.events.clear();
            if downs > 0 || pad.sim.enemies.status(ARENA) == Status::Defeated {
                break;
            }
        }
        println!("masher {seed}: {seconds:.0} s, lowest {lowest:.2}, hurt {hurt}, {downs} downs");
        lost += downs;
        full_bar_taken += usize::from(damage >= 1.0 - 1e-5);
    }
    // Preserve the old pressure threshold independently of healing. The
    // recovery can now save a close fight even after a full bar of damage.
    assert!(full_bar_taken >= 6, "{full_bar_taken} of 12 took a full bar");
    assert!(lost >= 5, "{lost} of 12 lost");
    assert!(lost < full_bar_taken, "crowd recovery never saved a fight");
}
