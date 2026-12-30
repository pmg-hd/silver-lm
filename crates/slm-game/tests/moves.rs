//! The moves of a crowd as the player's thumbs know them: who is meant, how soon she answers, and
//! that no press gets lost on the way.

mod common;

use common::{Pad, sim_with};
use glam::{Quat, Vec2, Vec3};
use slm_core::duet::{DuetRole, Mark, duet};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{Rng, flat, wrap_angle, yaw_forward, yaw_of};
use slm_core::view::{ActorId, ActorKind, Motion};
use slm_game::STEP;
use slm_game::combat::aim::{self, Foe};
use slm_game::combat::{PlayerActs, tuning as t};
use slm_game::enemies::{Act, Encounter};
use slm_game::player::{FAct, State, f_act};
use slm_game::scenario::Drill;

/// Soldiers in the hall of the Warden, where the floor is flat and nothing else is near, at these
/// places around her. They stand still unless a test lets them go.
struct Ring {
    pad: Pad,
    ids: Vec<ActorId>,
    still: bool,
}

/// `out` metres away, `turn` radians to the left of where she looks.
fn at(turn: f32, out: f32) -> Vec3 {
    yaw_forward(turn) * out
}

/// The stick that points `turn` radians to the left of the view.
fn stick(turn: f32) -> Vec2 {
    Vec2::new(-turn.sin(), turn.cos())
}

impl Ring {
    fn new(places: &[Vec3]) -> Self {
        let center = slm_level::layout().arena_center;
        let mut sim = sim_with(center, 0.0, &[]);
        let camera = sim.camera.direction().yaw;
        assert!(wrap_angle(camera).abs() < 0.05, "she looks ahead: {camera}");
        sim.enemies.open_arena(Drill::Leap, &mut sim.physics);
        let ids: Vec<_> = sim.enemies.iter().map(|e| e.id).collect();
        assert!(ids.len() >= places.len(), "the drill has {}", ids.len());
        for (i, id) in ids.iter().enumerate() {
            let foe = sim.enemies.get_mut(*id).unwrap();
            match places.get(i) {
                Some(place) => {
                    foe.pos = center + *place;
                    foe.yaw = yaw_of(-*place);
                }
                None => {
                    foe.pos = center + Vec3::Z * 15.0;
                    foe.act = Act::Dead;
                }
            }
        }
        let mut ring = Self {
            pad: Pad::new(sim),
            ids: ids[..places.len()].to_vec(),
            still: true,
        };
        ring.step(Buttons::empty(), Vec2::ZERO);
        ring.pad.sim.events.clear();
        ring.pad.acts = PlayerActs::empty();
        ring
    }

    fn step(&mut self, held: Buttons, stick: Vec2) {
        if self.still {
            for id in &self.ids {
                if let Some(foe) = self.pad.sim.enemies.get_mut(*id)
                    && foe.alive()
                    && !foe.in_her_hands()
                    && !matches!(
                        foe.act,
                        Act::Hauled { .. } | Act::Floored { .. } | Act::Juggled | Act::Open
                    )
                {
                    foe.act = Act::Reel { seconds: 1e6 };
                    foe.vel = Vec3::ZERO;
                }
            }
        }
        self.pad.step(held, stick);
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round() as u32 {
            self.step(Buttons::empty(), Vec2::ZERO);
        }
    }

    fn health(&self, i: usize) -> f32 {
        let foe = self.pad.sim.enemies.get(self.ids[i]);
        foe.map_or(0.0, |e| e.health.max(0.0))
    }

    /// Starts a light blow that lands in `left` seconds.
    fn swing(&mut self, i: usize, left: f32) {
        let foe = self.pad.sim.enemies.get_mut(self.ids[i]).unwrap();
        let swing = t::BRAWLER_SWINGS[0];
        foe.act = Act::Swing(swing);
        foe.time = swing.contact - left;
    }

    fn hit_ahead(&mut self) {
        let next = self.pad.sim.player.flow.links() + 1;
        self.step(Buttons::LIGHT, stick(0.0));
        self.pad
            .until(0.8, "combo hit", |sim| sim.player.flow.links() == next);
    }

    fn state(&self) -> &State {
        &self.pad.sim.player.state
    }

    fn feet(&self) -> Vec3 {
        self.pad.sim.player.pos
    }

    fn foes(&self) -> Vec<Foe> {
        aim::foes(&self.pad.sim.enemies, None)
    }
}

/// Places around her that leave room between bodies.
fn scattered(rng: &mut Rng, count: usize, near: f32, far: f32) -> Vec<Vec3> {
    let mut places: Vec<Vec3> = Vec::new();
    while places.len() < count {
        let place = at(rng.range(-3.1, 3.1), rng.range(near, far));
        if places.iter().all(|p| p.distance(place) > 1.5) {
            places.push(place);
        }
    }
    places
}

// --- Who is meant -------------------------------------------------------------------------------

#[test]
fn the_stick_says_who() {
    let ring = Ring::new(&[at(0.0, 4.0), at(1.0, 4.0)]);
    let model = ring.foes()[0];
    let feet = ring.feet();
    let mut rng = Rng::new(5);
    let (mut right, mut all) = (0, 0);
    for _ in 0..10_000 {
        let count = 3 + (rng.unit() * 5.0) as usize;
        let foes: Vec<Foe> = scattered(&mut rng, count, 1.2, 7.0)
            .into_iter()
            .enumerate()
            .map(|(i, place)| Foe {
                id: i as ActorId,
                feet: feet + place,
                center: feet + place + Vec3::Y,
                ..model
            })
            .collect();
        // A thumb is not exact: up to 35 degrees off, but still closest to the one it means.
        let meant = foes[(rng.unit() * count as f32) as usize % count];
        let off = rng.range(-0.61, 0.61);
        let points = Quat::from_rotation_y(off) * meant.toward(feet);
        let angle = |f: &Foe| f.toward(feet).angle_between(points);
        // Two of them in about the same direction is a question of distance, not of aim.
        if foes
            .iter()
            .any(|f| f.id != meant.id && angle(f) < off.abs() + 0.35)
        {
            continue;
        }
        all += 1;
        let found = aim::for_crowd(&foes, feet, points, Vec3::NEG_Z, 7.0, None);
        right += u32::from(found.is_some_and(|f| f.id == meant.id));
    }
    assert!(all > 1500, "{all}");
    assert!(right * 100 >= all * 95, "{right} of {all}");
}

/// The same with real leaps, and everything a leap promises on the way.
#[test]
fn only_the_attacker_within_reach_gets_a_windup_mark() {
    let mut ring = Ring::new(&[at(0.0, 1.9), at(0.6, 6.5), at(-0.8, 2.8)]);
    ring.swing(0, 0.33);
    ring.swing(1, 0.33);
    let mut hud = slm_core::ui_model::HudModel::default();
    slm_game::combat::fill_hud(&ring.pad.sim, &mut hud);
    assert!(hud.enemies.iter().all(|e| e.attack.is_none()));
    ring.swing(0, 0.30);
    ring.swing(1, 0.30);
    let mut hud = slm_core::ui_model::HudModel::default();
    slm_game::combat::fill_hud(&ring.pad.sim, &mut hud);
    assert!(hud.warnings.is_empty());
    let marked: Vec<_> = hud.enemies.iter().filter(|e| e.attack.is_some()).collect();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].id, ring.ids[0]);
    let warning = marked[0].attack.unwrap();
    assert!((warning.left - 0.30).abs() < 0.001 && !warning.unblockable);
    ring.wait(0.05);
    let mut hud = slm_core::ui_model::HudModel::default();
    slm_game::combat::fill_hud(&ring.pad.sim, &mut hud);
    assert!(hud.enemies.iter().all(|e| e.attack.is_none()));
}

#[test]
fn a_leaping_riposte_is_committed_before_the_window_closes() {
    for (time, bonus) in [(0.0, 1.0), (0.09, t::RIPOSTE_BONUS)] {
        let mut ring = Ring::new(&[at(0.0, 5.5), at(2.0, 4.0)]);
        let full = ring.health(0);
        ring.pad.sim.player.combo.riposte = time;
        ring.step(Buttons::LIGHT, stick(0.0));
        assert!(matches!(ring.state(), State::Leap(_)));
        assert_eq!(ring.pad.sim.player.combo.riposte, 0.0);
        ring.wait(0.20);
        let glow = ring.pad.sim.player.view(Vec3::NEG_Z).loadout.blade_charge;
        assert_eq!(glow > 0.7, bonus > 1.0);
        ring.wait(0.60);
        let damage = full - ring.health(0);
        assert!((damage - t::LEAP.damage * bonus).abs() < 0.01, "{damage}");
    }
}

#[test]
fn a_leap_reaches_the_one_it_is_for_and_touches_nobody_else() {
    let mut rng = Rng::new(11);
    let (mut leaps, mut right, mut all) = (0, 0, 0);
    let mut contacts = Vec::new();
    for _ in 0..160 {
        let places = scattered(&mut rng, 5, 1.6, 6.8);
        let meant = (rng.unit() * 5.0) as usize % 5;
        let turn = wrap_angle(yaw_of(places[meant]) + rng.range(-0.3, 0.3));
        let alone = places.iter().enumerate().all(|(i, p)| {
            i == meant
                || wrap_angle(yaw_of(*p) - turn).abs()
                    > wrap_angle(yaw_of(places[meant]) - turn).abs() + 0.35
        });
        if !alone {
            continue;
        }
        all += 1;
        let mut ring = Ring::new(&places);
        let from = ring.feet();
        let full: Vec<f32> = (0..5).map(|i| ring.health(i)).collect();
        let mut last = from;
        let mut hit = None;
        for i in 0..(0.9 / STEP) as u32 {
            let held = if i < 6 {
                Buttons::LIGHT
            } else {
                Buttons::empty()
            };
            ring.step(held, if i < 12 { stick(turn) } else { Vec2::ZERO });
            let feet = ring.feet();
            assert!(feet.distance(last) < 0.25, "{}", feet.distance(last));
            last = feet;
            if i == 5 {
                let player = &ring.pad.sim.player;
                assert!(
                    player.speed() > 1.5,
                    "seen within 50 ms: {}",
                    player.speed()
                );
            }
            if let State::Leap(leap) = ring.state()
                && leap.airborne(ring.pad.sim.player.time)
            {
                for foe in ring.foes().iter().filter(|f| f.id != leap.target) {
                    let gap = flat(foe.center - feet).length();
                    assert!(gap > 0.6, "{gap}");
                }
            }
            let hurt = (0..5).find(|i| ring.health(*i) < full[*i]);
            if hit.is_none() && hurt.is_some() {
                hit = hurt;
                if ring.pad.motion() != (Motion::Light { step: 0 }) {
                    leaps += 1;
                    contacts.push(i as f32 * STEP);
                }
                assert!(ring.pad.acts.contains(PlayerActs::CHAIN));
                break;
            }
        }
        right += u32::from(hit == Some(meant));
    }
    let slowest = contacts.iter().copied().fold(0.0, f32::max);
    println!("{right} of {all}, {leaps} leaps, slowest {slowest}");
    assert!(all > 40 && leaps * 2 > all, "{leaps} leaps of {all}");
    assert!(right * 100 >= all * 90, "{right} of {all}");
    assert!(slowest < 0.66, "{slowest}");
}

/// Without a direction it is the closest one in view, and with one foe there is no leap at all.
#[test]
fn a_leap_needs_a_crowd() {
    let mut ring = Ring::new(&[at(0.3, 5.0), at(-0.4, 4.0), at(3.0, 3.0)]);
    ring.step(Buttons::LIGHT, Vec2::ZERO);
    ring.step(Buttons::LIGHT, Vec2::ZERO);
    let State::Leap(leap) = ring.state() else {
        panic!("{:?}", ring.state());
    };
    assert_eq!(leap.target, ring.ids[1]);
    let mut ring = Ring::new(&[at(0.3, 5.0)]);
    ring.step(Buttons::LIGHT, stick(0.3));
    assert!(matches!(ring.state(), State::Attack(_)));
}

/// The thumb often comes a moment after the finger.
#[test]
fn a_stick_that_comes_late_still_counts() {
    let mut ring = Ring::new(&[at(0.0, 4.0), at(1.6, 4.0), at(-1.6, 4.0)]);
    for i in 0..10 {
        let tilt = if i < 5 { Vec2::ZERO } else { stick(1.6) };
        ring.step(Buttons::LIGHT, tilt);
    }
    let State::Leap(leap) = ring.state() else {
        panic!("{:?}", ring.state());
    };
    assert_eq!(leap.target, ring.ids[1]);
}

/// Somebody stands in the way: she meets him instead.
#[test]
fn whoever_is_in_the_way_is_met_first() {
    let mut ring = Ring::new(&[at(0.0, 6.5), at(0.02, 3.9), at(3.0, 4.0)]);
    ring.step(Buttons::LIGHT, stick(0.0));
    ring.wait(0.7);
    assert!(ring.health(1) < t::BRAWLER_HEALTH);
    assert_eq!(ring.health(0), t::BRAWLER_HEALTH);
}

/// He walks on while she flies: she still lands next to him.
#[test]
fn she_follows_him_while_he_walks() {
    for side in [-1.0, 1.0] {
        let mut ring = Ring::new(&[at(0.0, 5.0), at(3.0, 5.0)]);
        ring.step(Buttons::LIGHT, stick(0.0));
        for _ in 0..90 {
            let id = ring.ids[0];
            let foe = ring.pad.sim.enemies.get_mut(id).unwrap();
            if foe.health == t::BRAWLER_HEALTH {
                foe.pos.x += side * 1.5 * STEP;
            }
            ring.step(Buttons::empty(), Vec2::ZERO);
        }
        assert!(ring.health(0) < t::BRAWLER_HEALTH, "to {side}");
    }
}

// --- No press is lost ---------------------------------------------------------------------------

#[test]
fn what_is_pressed_in_flight_comes_out_on_landing() {
    // A leap of 0.58 s; the buffer of a press is 0.15 s.
    for early in [0.02, 0.15, 0.3, 0.45, 0.55] {
        for button in [
            Buttons::DODGE,
            Buttons::PARRY,
            Buttons::LIGHT,
            Buttons::JUMP,
        ] {
            let mut ring = Ring::new(&[at(0.0, 6.0), at(1.8, 5.0), at(-1.8, 5.0)]);
            ring.step(Buttons::LIGHT, stick(0.0));
            ring.wait(early);
            // The one to the left of her as she started; the stick is let go at once.
            let to = if button == Buttons::LIGHT {
                stick(0.5)
            } else {
                Vec2::ZERO
            };
            ring.step(button, to);
            let defence = early < 0.1 && (button == Buttons::DODGE || button == Buttons::PARRY);
            let came = |ring: &Ring| match ring.state() {
                State::Dodge(_) => button == Buttons::DODGE,
                State::Guard { .. } => button == Buttons::PARRY,
                State::Air(_) => button == Buttons::JUMP,
                State::Attack(_) => button == Buttons::LIGHT,
                State::Leap(leap) => button == Buttons::LIGHT && leap.target != ring.ids[0],
                _ => false,
            };
            let limit = if defence { 0.05 } else { 0.58 + 0.16 - early };
            let mut waited = 0.0;
            while !came(&ring) {
                ring.step(Buttons::empty(), Vec2::ZERO);
                waited += STEP;
                assert!(waited < limit, "{button:?} at {early}: {:?}", ring.state());
            }
        }
    }
}

/// The dance itself: a press a beat, each towards another one. Nobody waits for her to stop.
#[test]
fn one_move_runs_into_the_next() {
    let places: Vec<_> = (0..5)
        .map(|i| at(i as f32 * std::f32::consts::TAU / 5.0, 3.6))
        .collect();
    let mut ring = Ring::new(&places);
    let start = ring.feet();
    let order = [0usize, 2, 4, 1, 3];
    let (mut blows, mut idle, mut longest) = (Vec::new(), 0.0f32, 0.0f32);
    let mut next = 0;
    let mut time = 0.0;
    let mut healths: Vec<f32> = (0..5).map(|i| ring.health(i)).collect();
    while next < 5 && time < 8.0 {
        // The player presses as soon as the last blow has landed.
        let to = start + places[order[next]] - ring.feet();
        let pressed = (time / STEP) as u32 % 14 < 5;
        let held = if pressed {
            Buttons::LIGHT
        } else {
            Buttons::empty()
        };
        ring.step(held, stick(yaw_of(to)));
        time += STEP;
        let now: Vec<f32> = (0..5).map(|i| ring.health(i)).collect();
        if now[order[next]] < healths[order[next]] {
            blows.push(time);
            next += 1;
        }
        healths = now;
        let moving = ring.pad.sim.player.speed() > 0.5;
        let cutting = ring.pad.sim.player.view(Vec3::NEG_Z).loadout.blade_trail > 0.0;
        idle = if moving || cutting { 0.0 } else { idle + STEP };
        longest = longest.max(idle);
    }
    println!("blows at {blows:?}, longest rest {longest}");
    assert_eq!(next, 5, "{blows:?}");
    assert!(longest < 0.12, "she stood still for {longest} s");
    let beat = (blows[4] - blows[0]) / 4.0;
    assert!(beat < 0.75, "{beat} s between two blows");
    assert!(ring.pad.sim.player.flow.links() >= 5);
}

/// Against soldiers who walk, circle and strike: how often the way to the one she means is free,
/// and that a player who looks where he presses is hardly ever hit.
#[test]
fn a_dance_among_soldiers_who_fight_back() {
    let (mut blocks, mut behind) = (0, 0);
    let (mut asked, mut leaps, mut hurt, mut counters, mut throws, mut kills) = (0, 0, 0, 0, 0, 0);
    let mut time = 0.0;
    for seed in 0..12 {
        let mut rng = Rng::new(100 + seed);
        let mut ring = Ring::new(&scattered(&mut rng, 5, 3.0, 7.0));
        ring.still = false;
        let mut goal: Option<ActorId> = None;
        let mut since = 0.0;
        for _ in 0..(30.0 / STEP) as u32 {
            let foes = ring.foes();
            if !aim::crowded(&foes, ring.feet()) {
                break;
            }
            time += STEP;
            since += STEP;
            let feet = ring.feet();
            let soonest = foes
                .iter()
                .filter(|f| f.gap(feet) < 1.6)
                .filter_map(|f| f.contact)
                .fold(9.0, f32::min);
            let (held, tilt) = if soonest < 0.14 {
                (Buttons::PARRY, Vec2::ZERO)
            } else if since > 0.4 && soonest > 0.3 {
                since = 0.0;
                let k = (rng.unit() * foes.len() as f32) as usize % foes.len();
                goal = Some(foes[k].id);
                let button = if foes[k].gap(feet) < 2.4 && rng.unit() < 0.3 {
                    Buttons::GRAPPLE
                } else {
                    Buttons::LIGHT
                };
                asked += u32::from(foes[k].gap(feet) > t::LEAP_FROM && button == Buttons::LIGHT);
                (button, stick(yaw_of(foes[k].toward(feet))))
            } else {
                let to = foes.iter().find(|f| Some(f.id) == goal);
                let tilt = to.map_or(Vec2::ZERO, |f| stick(yaw_of(f.toward(feet))));
                (
                    Buttons::empty(),
                    if since < 0.1 { tilt } else { Vec2::ZERO },
                )
            };
            ring.step(held, tilt);
            let acts = ring.pad.sim.combat.acts;
            hurt += u32::from(acts.contains(PlayerActs::HURT));
            counters += u32::from(acts.contains(PlayerActs::COUNTER));
            let guarded = PlayerActs::PARRY_OK | PlayerActs::PARRY_PERFECT;
            blocks += u32::from(acts.intersects(guarded));
            behind += u32::from(
                held == Buttons::PARRY && {
                    let yaw = ring.pad.sim.player.yaw;
                    foes.iter().any(|f| {
                        f.contact.is_some_and(|c| c < 0.14)
                            && f.gap(feet) < 1.6
                            && wrap_angle(yaw_of(f.toward(feet)) - yaw).abs() > 2.3
                    })
                },
            );
            throws += u32::from(acts.contains(PlayerActs::THROW));
            kills += u32::from(acts.contains(PlayerActs::KILL));
        }
        leaps += ring.pad.count(|e| matches!(e, GameEvent::Leap { .. })) as u32;
    }
    println!(
        "{time:.0} s: {asked} far presses, {leaps} leaps, {counters} counters, {blocks} parries, \
         {behind} steps with a blow from behind, {throws} throws, \
         {kills} kills, hurt {hurt} times"
    );
    assert!(leaps * 2 > asked, "{leaps} leaps of {asked} presses");
    // The angles and timing of counters have their own tests below.
    assert!(throws > 3, "{throws} throws");
    assert!(hurt < kills, "hurt {hurt} times for {kills} kills");
}

// --- Counter ------------------------------------------------------------------------------------

#[test]
fn right_mouse_guards_with_fists_and_only_a_timed_press_strikes_back() {
    for timed in [false, true] {
        let mut ring = Ring::new(&[at(0.0, 1.6)]);
        if !timed {
            ring.pad.hold(Buttons::AIM, t::GUARD_MIN + 0.12);
        }
        ring.still = false;
        ring.swing(0, 0.12);
        ring.pad.hold(Buttons::AIM, 0.42);
        let acts = ring.pad.acts;
        assert!(acts.contains(PlayerActs::GUARD | PlayerActs::PARRY_OK));
        assert_eq!(acts.contains(PlayerActs::COUNTER), timed);
        assert_eq!(acts.contains(PlayerActs::PARRY_PERFECT), timed);
        assert_eq!(ring.pad.sim.player.health == 1.0, timed);
        assert_eq!(ring.health(0) < t::BRAWLER_HEALTH, timed);
        assert!(!ring.pad.sim.player.guns.aiming);
    }
}

#[test]
fn one_hand_parry_answers_the_attacker_at_contact() {
    for (turn, lead) in [(0.0, t::PARRY_LEAD), (1.6, 0.10), (-1.6, 0.03)] {
        let mut ring = Ring::new(&[at(turn, 1.7), at(2.7, 4.5)]);
        ring.step(Buttons::empty(), Vec2::ZERO);
        ring.still = false;
        ring.swing(0, lead);
        ring.step(Buttons::PARRY, Vec2::ZERO);
        ring.wait(lead);
        let State::Attack(a) = *ring.state() else {
            panic!("no return for {turn} at {lead}: {:?}", ring.state());
        };
        assert!(a.is_riposte() && a.unarmed && a.target == Some(ring.ids[0]));
        assert!(
            ring.pad
                .acts
                .contains(PlayerActs::COUNTER | PlayerActs::PARRY_PERFECT)
        );
        assert_eq!(ring.pad.sim.player.combo.riposte, 0.0);
        ring.wait(0.06);
        assert_eq!(ring.pad.motion(), Motion::Melee { step: 1 });
        assert_eq!(ring.health(0), t::BRAWLER_HEALTH);
        ring.wait(0.12);
        let enemy = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
        assert!(matches!(enemy.act, Act::Thrown { .. }));
        assert_eq!(ring.health(0), t::BRAWLER_HEALTH - t::COUNTER.damage);
        assert_eq!(
            ring.pad
                .count(|e| matches!(e, GameEvent::MeleeHit { heavy: true, .. })),
            1
        );
        assert_eq!(
            ring.pad.count(|e| matches!(e, GameEvent::SwordHit { .. })),
            0
        );
        assert_eq!(ring.pad.sim.player.health, 1.0);
        assert_eq!(ring.pad.sim.player.flow.links(), 1);
        assert_eq!(ring.pad.sim.player.flow.last(), Some(ring.ids[0]));
    }
}

#[test]
fn a_hand_counter_can_be_steered_straight_into_the_next_target() {
    let mut ring = Ring::new(&[at(0.0, 1.5), at(1.4, 5.0), at(-1.0, 4.0)]);
    ring.step(Buttons::empty(), Vec2::ZERO);
    ring.still = false;
    ring.swing(0, 0.09);
    ring.step(Buttons::PARRY, Vec2::ZERO);
    ring.wait(0.12);
    // One press during the return, with the thumb already off the stick when it lands.
    ring.step(Buttons::LIGHT, stick(1.4));
    ring.wait(0.18);
    assert!(matches!(ring.state(), State::Leap(l) if l.target == ring.ids[1]));
    ring.wait(0.63);
    assert_eq!(ring.pad.sim.player.flow.links(), 2);
    assert_eq!(ring.pad.sim.player.flow.last(), Some(ring.ids[1]));
}

#[test]
fn a_hand_counter_cannot_hit_someone_who_left_its_reach() {
    let mut ring = Ring::new(&[at(0.0, 1.5), at(1.4, 1.5)]);
    ring.step(Buttons::empty(), Vec2::ZERO);
    ring.still = false;
    ring.swing(0, 0.09);
    ring.step(Buttons::PARRY, Vec2::ZERO);
    ring.wait(0.12);
    assert!(matches!(ring.state(), State::Attack(a) if a.is_riposte()));
    // A second throw can carry him out of reach between parry and contact.
    ring.pad.sim.enemies.get_mut(ring.ids[0]).unwrap().pos += at(0.0, 8.0);
    ring.wait(0.75);
    assert_eq!(ring.health(0), t::BRAWLER_HEALTH);
    assert_eq!(ring.health(1), t::BRAWLER_HEALTH);
    assert_eq!(ring.pad.sim.player.flow.links(), 0);
}

#[test]
fn only_a_fresh_perfect_hand_parry_can_start_the_return() {
    for (style, lead) in [
        (Buttons::SWORD, 0.12),
        (Buttons::PISTOLS, 0.12),
        (Buttons::empty(), t::PARRY_WINDOW + 0.04),
    ] {
        let mut ring = Ring::new(&[at(0.0, 1.5), at(2.2, 4.0)]);
        ring.step(style, Vec2::ZERO);
        ring.still = false;
        ring.swing(0, lead);
        ring.step(Buttons::PARRY, Vec2::ZERO);
        ring.wait(lead + 0.28);
        assert!(ring.pad.acts.contains(PlayerActs::PARRY_OK));
        assert!(
            !ring
                .pad
                .acts
                .intersects(PlayerActs::COUNTER | PlayerActs::HIT)
        );
        assert_eq!(ring.health(0), t::BRAWLER_HEALTH);
    }
    let mut ring = Ring::new(&[at(0.0, 1.6), at(-1.6, 1.7)]);
    ring.step(Buttons::empty(), Vec2::ZERO);
    ring.still = false;
    ring.swing(0, 0.08);
    ring.swing(1, 0.14);
    ring.step(Buttons::PARRY, Vec2::ZERO);
    ring.wait(0.34);
    assert_eq!(ring.pad.sim.player.health, 1.0);
    assert_eq!(ring.health(0), t::BRAWLER_HEALTH - t::COUNTER.damage);
    assert_eq!(
        ring.health(1),
        t::BRAWLER_HEALTH,
        "grace cannot buy a second hit"
    );
    assert_eq!(ring.pad.sim.player.flow.links(), 1);
}

#[test]
fn a_lethal_hand_counter_can_still_knock_over_a_second_attacker() {
    let mut ring = Ring::new(&[at(0.0, 1.4), Vec3::new(1.0, 0.0, -4.2)]);
    ring.step(Buttons::empty(), Vec2::ZERO);
    ring.still = false;
    ring.pad.sim.enemies.get_mut(ring.ids[0]).unwrap().health = 5.0;
    ring.swing(0, 0.1);
    ring.step(Buttons::PARRY, Vec2::ZERO);
    ring.wait(0.25);
    let attacker = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
    assert!(!attacker.alive() && matches!(attacker.act, Act::Thrown { .. }));
    assert_eq!(ring.pad.sim.enemies.alive(Encounter::Arena), 1);
    ring.wait(0.35);
    assert!(
        ring.pad
            .acts
            .contains(PlayerActs::KILL | PlayerActs::THROW_HIT)
    );
    assert_eq!(ring.health(1), t::BRAWLER_HEALTH - t::BODY_ON_BODY);
    ring.wait(0.8);
    assert!(matches!(
        ring.pad.sim.enemies.get(ring.ids[0]).unwrap().act,
        Act::Dead
    ));
    assert_eq!(
        ring.pad
            .count(|e| matches!(e, GameEvent::EnemyDeath { .. })),
        1
    );
}

#[test]
fn the_spinning_kick_and_sword_finisher_launch_a_brawler() {
    for (style, blows) in [(Buttons::empty(), 3), (Buttons::SWORD, 4)] {
        let mut ring = Ring::new(&[at(0.0, 1.35), at(2.0, 5.0)]);
        ring.step(style, Vec2::ZERO);
        ring.still = false;
        for hit in 1..=blows {
            ring.hit_ahead();
            let foe = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
            assert_eq!(
                matches!(foe.act, Act::Thrown { .. }),
                hit == blows,
                "{style:?} hit {hit}"
            );
        }
        assert!(ring.pad.sim.enemies.get(ring.ids[0]).unwrap().vel.y > 2.0);
    }
}

#[test]
fn only_the_soldier_in_the_direction_of_the_kick_takes_its_weight() {
    let mut ring = Ring::new(&[at(0.0, 1.35), at(1.7, 1.1)]);
    ring.step(Buttons::empty(), Vec2::ZERO);
    ring.still = false;
    for _ in 0..3 {
        ring.hit_ahead();
    }
    let target = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
    let other = ring.pad.sim.enemies.get(ring.ids[1]).unwrap();
    assert!(matches!(target.act, Act::Thrown { .. }));
    assert!(flat(target.vel).normalize().dot(at(0.0, 1.0)) > 0.90);
    assert!(other.health < t::BRAWLER_HEALTH, "the spin caught both");
    assert!(!matches!(other.act, Act::Thrown { .. }));
}

#[test]
fn a_kick_is_no_substitute_for_parrying_a_committed_blow() {
    let mut ring = Ring::new(&[at(0.0, 1.35), at(2.0, 5.0)]);
    ring.step(Buttons::empty(), Vec2::ZERO);
    ring.still = false;
    ring.hit_ahead();
    ring.hit_ahead();
    ring.step(Buttons::LIGHT, stick(0.0));
    ring.swing(0, 0.46);
    ring.pad
        .until(0.8, "kick", |sim| sim.player.flow.links() == 3);
    let foe = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
    assert!(foe.blow_in().is_some());
    assert_eq!(
        ring.health(0),
        t::BRAWLER_HEALTH - t::MELEE.iter().map(|m| m.damage).sum::<f32>()
    );
    ring.wait(0.3);
    assert!(ring.pad.sim.player.health < 1.0);
}

/// He stands right behind her, at the distance at which his blow ends.
fn from_behind() -> Ring {
    let mut ring = Ring::new(&[at(std::f32::consts::PI, 1.3), at(0.0, 5.0)]);
    ring.still = false;
    let other = ring.pad.sim.enemies.get_mut(ring.ids[1]).unwrap();
    other.act = Act::Reel { seconds: 1e6 };
    ring
}

#[test]
fn a_blow_from_behind_is_turned_against_him() {
    for press in [0.21, 0.15, 0.1, 0.05, 0.02] {
        let mut ring = from_behind();
        ring.swing(0, 0.35);
        ring.wait(0.35 - press);
        let health = ring.pad.sim.player.health;
        let yaw = ring.pad.sim.player.yaw;
        ring.step(Buttons::PARRY, Vec2::ZERO);
        assert!(matches!(ring.state(), State::Counter(_)), "{press}");
        for _ in 0..5 {
            ring.step(Buttons::empty(), Vec2::ZERO);
        }
        let turned = wrap_angle(ring.pad.sim.player.yaw - yaw);
        assert!(turned.abs() > 0.1, "50 ms after the press: {turned}");
        let mut held = 0;
        let mut last = ring.pad.sim.player.yaw;
        for _ in 0..(0.7 / STEP) as u32 {
            ring.step(Buttons::empty(), Vec2::ZERO);
            let now = ring.pad.sim.player.yaw;
            let step = wrap_angle(now - last).abs();
            assert!(step < 0.42, "{press}: she turned {step} in one step");
            last = now;
            let foe = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
            held += u32::from(matches!(foe.act, Act::Held { .. }));
        }
        let acts = ring.pad.acts;
        let all = PlayerActs::COUNTER | PlayerActs::PARRY_PERFECT | PlayerActs::CHAIN;
        assert!(acts.contains(all), "{press}: {acts:?}");
        assert_eq!(ring.pad.sim.player.health, health);
        assert!(
            ring.health(0) <= t::BRAWLER_HEALTH - t::COUNTER.damage,
            "{press}"
        );
        assert!(held > 8, "{press}: {held}");
        let to_him = {
            let foe = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
            yaw_of(foe.pos - ring.feet())
        };
        assert!(wrap_angle(ring.pad.sim.player.yaw - to_him).abs() < 0.5);
    }
}

/// Before the glint, the guard still turns and blocks.
#[test]
fn an_early_guard_turns_to_whoever_strikes() {
    let mut ring = from_behind();
    ring.swing(0, 0.5);
    ring.wait(0.08);
    ring.step(Buttons::PARRY, Vec2::ZERO);
    assert!(matches!(ring.state(), State::Guard { .. }));
    ring.wait(0.3);
    let foe = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
    let off = wrap_angle(yaw_of(foe.pos - ring.feet()) - ring.pad.sim.player.yaw);
    assert!(off.abs() < 0.3, "{off}");
    ring.wait(0.2);
    assert!(ring.pad.acts.contains(PlayerActs::PARRY_OK));
    assert!(!ring.pad.acts.contains(PlayerActs::COUNTER));
}

#[test]
fn a_blow_that_falls_short_does_not_turn_her_round() {
    // The brawler's reach is 2 m; so close to its end nothing of the lunge is left.
    let mut ring = Ring::new(&[at(std::f32::consts::PI, 3.0)]);
    ring.swing(0, 0.10);
    ring.step(Buttons::PARRY, Vec2::ZERO);
    assert!(
        matches!(ring.state(), State::Guard { .. }),
        "{:?}",
        ring.state()
    );
}

#[test]
fn a_blow_that_never_comes_leaves_her_on_guard() {
    let mut ring = from_behind();
    ring.swing(0, 0.18);
    ring.step(Buttons::PARRY, Vec2::ZERO);
    ring.wait(0.05);
    ring.pad.sim.enemies.get_mut(ring.ids[0]).unwrap().act = Act::Reel { seconds: 1.0 };
    ring.step(Buttons::empty(), Vec2::ZERO);
    ring.step(Buttons::empty(), Vec2::ZERO);
    assert!(matches!(ring.state(), State::Guard { .. }));
    ring.wait(0.6);
    assert!(matches!(ring.state(), State::Ground));
}

// --- Grab and throw -----------------------------------------------------------------------------

#[test]
fn he_flies_where_the_stick_points() {
    for turn in [0.0, 0.8, 1.6, 2.4, 3.1, -2.4, -1.6, -0.8] {
        for gap in [0.5, 1.4, 2.3] {
            let far = at(3.1 + turn, 6.9);
            let mut ring = Ring::new(&[at(0.0, gap + 0.35), far]);
            let mut last = ring.feet();
            let mut released = None;
            for i in 0..(1.2 / STEP) as u32 {
                let held = if i < 60 {
                    Buttons::GRAPPLE
                } else {
                    Buttons::empty()
                };
                // First towards him, to say who; then where to.
                let tilt = if i < 6 { stick(0.0) } else { stick(turn) };
                ring.step(held, if released.is_none() { tilt } else { Vec2::ZERO });
                let feet = ring.feet();
                assert!(feet.distance(last) < 0.25);
                last = feet;
                if i == 5 {
                    assert!(matches!(ring.state(), State::Hold(_)));
                    let moved = feet.distance(slm_level::layout().arena_center);
                    assert!(moved > 0.04 || gap < 1.0, "{moved} within 50 ms");
                }
                let his = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
                if released.is_none() && matches!(his.act, Act::Thrown { .. }) {
                    released = Some((i as f32 * STEP, flat(his.vel)));
                }
            }
            let (when, velocity) = released.expect("she let go of him");
            let off = wrap_angle(yaw_of(velocity) - turn).abs();
            assert!(off < 0.32, "aim {turn}, gap {gap}: {off} away");
            assert!((0.5..0.70).contains(&when), "{when} s to the release");
            let all = PlayerActs::GRAB | PlayerActs::THROW | PlayerActs::CHAIN;
            assert!(ring.pad.acts.contains(all));
            // The button is still down, or was until a moment ago: no hook comes out of it.
            assert_eq!(
                ring.pad
                    .count(|e| matches!(e, GameEvent::GrappleFire { .. })),
                0
            );
        }
    }
}

/// Next to a wall the pair moves away from it instead of through it.
#[test]
fn a_whirl_next_to_a_wall_stays_in_the_hall() {
    let layout = slm_level::layout();
    for (turn, aim) in [(0.4, 0.0), (0.4, 1.6), (0.4, 3.0), (1.2, -1.6)] {
        let mut ring = Ring::new(&[at(turn, 2.0), at(0.0, 6.0)]);
        let spot = layout.arena_center + at(turn, layout.arena_radius - 1.2);
        ring.pad.sim.place(spot, turn + 0.5);
        let foe = ring.pad.sim.enemies.get_mut(ring.ids[0]).unwrap();
        foe.pos = spot - at(turn, 1.2);
        for _ in 0..120 {
            ring.step(Buttons::GRAPPLE, stick(aim));
            let foe = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
            let out = flat(foe.pos - layout.arena_center).length();
            assert!(out < layout.arena_radius, "{out}");
        }
    }
}

#[test]
fn unarmed_yank_has_a_cooldown_across_targets() {
    let mut ring = Ring::new(&[at(0.0, 9.0), at(1.2, 8.0), at(-1.2, 8.0)]);
    ring.pad.sim.player.style = slm_core::view::CombatStyle::Unarmed;
    ring.step(Buttons::GRAPPLE, Vec2::ZERO);
    ring.wait(1.5);
    assert!(ring.pad.acts.contains(PlayerActs::GRAPPLE_FOE));
    let player = &ring.pad.sim.player;
    let ahead = player.pos + yaw_forward(ring.pad.sim.camera.direction().yaw) * 8.0;
    ring.pad.sim.enemies.get_mut(ring.ids[1]).unwrap().pos = ahead;
    ring.wait(0.05);
    let marker = ring.pad.sim.player.grapple.marker.unwrap();
    assert!(marker.ready > 0.0 && marker.ready < 1.0);
    ring.pad.acts = PlayerActs::empty();
    for _ in 0..5 {
        ring.step(Buttons::GRAPPLE, Vec2::ZERO);
        ring.wait(0.15);
    }
    assert!(!ring.pad.acts.contains(PlayerActs::GRAPPLE_FOE));
    ring.wait(1.5);
    assert!(ring.pad.sim.player.grapple.usable().is_some());
    ring.step(Buttons::GRAPPLE, Vec2::ZERO);
    ring.wait(0.8);
    assert!(ring.pad.acts.contains(PlayerActs::GRAPPLE_FOE));
}

/// Held until he arrives, the beam ends in her hands and he never comes to a stop.
#[test]
fn the_beam_flows_into_the_whirl() {
    let mut ring = Ring::new(&[at(0.0, 9.0), at(2.8, 6.0)]);
    let (mut time, mut gripped, mut arrived) = (0.0, None, None);
    while !ring.pad.acts.contains(PlayerActs::THROW) {
        ring.step(Buttons::GRAPPLE, Vec2::ZERO);
        time += STEP;
        let foe = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
        let hauled = matches!(foe.act, Act::Hauled { .. });
        if hauled {
            arrived = Some(time);
        }
        if gripped.is_none() && ring.pad.acts.contains(PlayerActs::GRAB) {
            gripped = Some(time);
        }
        assert!(time < 2.0, "{:?} {:?}", ring.state(), ring.pad.acts);
    }
    let waited = gripped.unwrap() - arrived.unwrap();
    println!("release after {time}, {waited} between landing and grip");
    assert!(waited < 0.05, "{waited}");
    assert!(time < 1.35, "{time}");
}

/// Her clock is his, also while she is faster than the world.
#[test]
fn both_halves_share_one_clock_during_a_perfect_dodge() {
    let mut ring = Ring::new(&[at(0.0, 1.6), at(2.8, 6.0)]);
    ring.pad.sim.combat.tempo.start_focus();
    let mut together = 0;
    for _ in 0..90 {
        ring.step(Buttons::GRAPPLE, stick(1.0));
        let hers = ring.pad.sim.player.view(Vec3::NEG_Z).body.duet;
        let foe = ring.pad.sim.enemies.get(ring.ids[0]).unwrap();
        if let (Act::Held { .. }, Some(hers)) = (foe.act, hers) {
            let his = foe.view().body.duet.unwrap();
            assert_eq!(
                (his.clock, his.anchor, his.yaw),
                (hers.clock, hers.anchor, hers.yaw)
            );
            let (feet, _) = duet(his.id).place(DuetRole::Partner, his.clock, his.anchor, his.yaw);
            assert!(feet.distance(foe.pos) < 0.12);
            together += 1;
        }
    }
    assert!(together > 5);
}

/// What the marker promises is what the button does.
#[test]
fn the_button_does_what_the_marker_shows() {
    let mut rng = Rng::new(23);
    let (mut grabs, mut hooks, mut wrong) = (0, 0, 0);
    for _ in 0..400 {
        let places = scattered(&mut rng, 4, 0.9, 7.0);
        let mut ring = Ring::new(&places);
        let tilt = if rng.unit() < 0.3 {
            Vec2::ZERO
        } else {
            stick(rng.range(-3.1, 3.1))
        };
        for _ in 0..3 {
            ring.step(Buttons::empty(), tilt);
        }
        let player = &ring.pad.sim.player;
        let marker = player.grapple.marker;
        let view = ring.pad.sim.camera.direction();
        let act = f_act(player, &ring.foes(), marker.as_ref(), view);
        ring.step(Buttons::GRAPPLE, tilt);
        let fired = ring
            .pad
            .count(|e| matches!(e, GameEvent::GrappleFire { .. }))
            > 0;
        let did = match ring.state() {
            State::Hold(hold) => FAct::Grab(hold.foe),
            _ if fired => match act {
                FAct::Hook(target) => FAct::Hook(target),
                _ => FAct::Release,
            },
            _ => FAct::Nothing,
        };
        grabs += u32::from(matches!(act, FAct::Grab(_)));
        hooks += u32::from(matches!(act, FAct::Hook(_)));
        // Something that comes into range in that very step is not wrong, only new.
        if did != act && act != FAct::Nothing {
            println!("shown {act:?}, done {did:?}, marker {marker:?}");
            wrong += 1;
        }
    }
    assert!(grabs > 40 && hooks > 40, "{grabs} grabs, {hooks} hooks");
    assert_eq!(wrong, 0);
}

/// Whoever has not noticed her is not grabbed: he belongs to the takedown.
#[test]
fn a_soldier_who_knows_nothing_is_left_to_the_takedown() {
    let place = slm_level::layout().troopers[0].points[0];
    let sim = sim_with(place + Vec3::Z * 1.8, 0.0, &[Encounter::Camp]);
    let foes = aim::foes(&sim.enemies, None);
    assert!(
        foes.iter()
            .any(|f| f.unaware && f.gap(sim.player.pos) < 2.4)
    );
    let act = f_act(&sim.player, &foes, None, sim.camera.direction());
    assert_eq!(act, FAct::Nothing);
}

// --- Interrupted --------------------------------------------------------------------------------

#[test]
fn a_retry_in_the_middle_of_a_move_leaves_nothing_behind() {
    for (button, after) in [
        (Buttons::LIGHT, 0.3),
        (Buttons::GRAPPLE, 0.35),
        (Buttons::GRAPPLE, 0.05),
        (Buttons::PARRY, 0.2),
    ] {
        let mut ring = from_behind();
        ring.still = button != Buttons::PARRY;
        let near = at(0.2, if button == Buttons::LIGHT { 5.0 } else { 1.6 });
        let center = ring.feet();
        if button == Buttons::PARRY {
            ring.swing(0, 0.1);
        } else {
            ring.pad.sim.enemies.get_mut(ring.ids[1]).unwrap().pos = center + near;
        }
        ring.step(button, Vec2::ZERO);
        ring.wait(after);
        assert!(
            matches!(
                ring.state(),
                State::Leap(_) | State::Hold(_) | State::Counter(_)
            ),
            "{:?}",
            ring.state()
        );
        ring.pad.sim.restart_checkpoint();
        ring.still = false;
        ring.pad.wait(0.1);
        let sim = &ring.pad.sim;
        assert!(matches!(sim.player.state, State::Ground));
        assert_eq!(sim.player.flow.links(), 0);
        ring.pad.wait(1.0);
        assert!(!ring.pad.sim.player.is_invulnerable());
        assert!(ring.pad.sim.enemies.iter().all(|e| !e.in_her_hands()));
    }
}

/// Anything at any moment in the hall: finite, inside the walls, and the same twice.
#[test]
fn random_presses_in_a_crowd_stay_sane() {
    let play = |seed: u64| {
        let mut rng = Rng::new(seed);
        let mut ring = Ring::new(&scattered(&mut rng, 5, 2.0, 8.0));
        ring.still = false;
        let layout = slm_level::layout();
        let (mut held, mut tilt) = (Buttons::empty(), Vec2::ZERO);
        let mut digest = 0u64;
        let mut seen = PlayerActs::empty();
        for i in 0..(25.0 / STEP) as u32 {
            if i % 9 == 0 {
                let moves = [
                    Buttons::LIGHT,
                    Buttons::LIGHT,
                    Buttons::LIGHT,
                    Buttons::GRAPPLE,
                    Buttons::GRAPPLE,
                    Buttons::PARRY,
                    Buttons::DODGE,
                    Buttons::JUMP,
                    Buttons::empty(),
                ];
                held = moves[(rng.unit() * moves.len() as f32) as usize % moves.len()];
                tilt = rng.in_circle(1.0);
            }
            let before = ring.feet();
            let haste = ring.pad.sim.combat.tempo.haste();
            ring.pad.sim.player.health = 1.0;
            ring.step(held, tilt);
            seen |= ring.pad.sim.combat.acts;
            let p = &ring.pad.sim.player;
            assert!(p.pos.is_finite() && p.vel.is_finite() && p.yaw.is_finite());
            let step = p.pos.distance(before) / haste;
            assert!(step < 0.3, "{step} in {:?}", p.state);
            assert!(flat(p.pos - layout.arena_center).length() < layout.arena_radius + 0.1);
            for e in ring.pad.sim.enemies.iter() {
                assert!(e.kind == ActorKind::Trooper && e.pos.is_finite());
                digest = digest.rotate_left(5) ^ u64::from(e.pos.x.to_bits() ^ e.health.to_bits());
            }
            digest = digest.rotate_left(9) ^ u64::from(p.pos.x.to_bits() ^ p.yaw.to_bits());
            ring.pad.sim.events.clear();
        }
        (digest, seen)
    };
    for seed in [1, 2, 3, 4] {
        let (one, seen) = play(seed);
        assert_eq!(one, play(seed).0);
        assert!(seen.contains(PlayerActs::CHAIN), "{seen:?}");
    }
}

#[test]
fn the_cut_of_a_counter_lands_when_the_duet_says_so() {
    let duet = duet(slm_core::duet::DuetId::CounterBack);
    let answer = duet.mark(Mark::Answer) - duet.mark(Mark::Contact);
    assert!((answer - t::COUNTER.contact).abs() < 1e-3);
}
