//! How hard the fights are, measured with players of different skill.

mod common;

use common::{Pad, sim_with};
use glam::{Vec2, Vec3};
use slm_core::input::Buttons;
use slm_core::math::{Rng, flat};
use slm_core::view::{ActorKind, CombatStyle};
use slm_game::STEP;
use slm_game::combat::tuning as t;
use slm_game::enemies::{Act, Encounter, Status};
use slm_game::player::State;
use slm_game::scenario::Drill;
use slm_level::terrain;

/// Somebody at the controls. Everything a person does is a press with a reaction time.
struct Fighter {
    /// Share of the attacks that are answered in time.
    defence: f32,
    /// Knows about the shield, the core and takedowns.
    clever: bool,
}

const COMPETENT: Fighter = Fighter {
    defence: 0.85,
    clever: true,
};
const SLOPPY: Fighter = Fighter {
    defence: 0.5,
    clever: true,
};
const MASHER: Fighter = Fighter {
    defence: 0.0,
    clever: false,
};

#[derive(Debug)]
struct Result {
    won: bool,
    seconds: f32,
    health: f32,
    vials: u32,
    /// Seconds in each phase of the enemy that has them.
    phases: [f32; 4],
}

fn fight(who: &Fighter, encounter: Encounter, seed: u64) -> Result {
    let layout = slm_level::layout();
    let feet = match encounter {
        Encounter::Guardian => terrain::point(0.0, layout.guardian.z + 6.0),
        Encounter::Drones => terrain::point(0.0, -136.0),
        Encounter::Camp => layout.troopers[0].points[0] + Vec3::Z * 12.0,
        Encounter::Patrol | Encounter::Shield | Encounter::Vanguard => Vec3::new(0.,0.,-25.),
        Encounter::Mill => slm_level::aurelia::MILL,
        Encounter::Canopy => slm_level::canopy::REST[1],
        Encounter::Quarry => slm_level::road::YARD,
        Encounter::Relief => slm_level::forecourt::center(),
        Encounter::Warden | Encounter::Arena => layout.warden + Vec3::Z * 9.0,
    };
    let mut sim = if encounter == Encounter::Arena {
        let mut sim = sim_with(layout.arena_center, 0.0, &[]);
        sim.enter_arena(Drill::Waves);
        // One life, as everywhere else in here.
        sim.debug.immortal = false;
        sim
    } else {
        sim_with(feet, 0.0, &[encounter])
    };
    if matches!(encounter, Encounter::Drones | Encounter::Quarry | Encounter::Mill) {
        sim.enemies.spawn(encounter, &mut sim.physics);
    }
    sim.enemies.wake(encounter, &mut sim.events);
    sim.player.vials = 2;
    let mut pad = Pad::new(sim);
    let mut rng = Rng::new(seed);
    // The attack being answered: who, whether in time, and what was pressed.
    let mut answer: Option<(u32, bool)> = None;
    let mut time = 0.0;
    let mut press = 0.0f32;
    let mut phases = [0.0; 4];
    while time < 240.0 {
        time += STEP;
        press += STEP;
        pad.sim.events.clear();
        pad.look_at_enemies();
        let sim = &pad.sim;
        if matches!(sim.player.state, State::Fallen) {
            break;
        }
        // A wave is not the fight.
        if sim.enemies.status(encounter) == Status::Defeated && time > 1.0 {
            break;
        }
        let feet = sim.player.pos;
        let Some(foe) = sim
            .enemies
            .iter()
            .filter(|e| e.alive())
            .min_by(|a, b| a.pos.distance(feet).total_cmp(&b.pos.distance(feet)))
        else {
            pad.step(Buttons::empty(), Vec2::ZERO);
            continue;
        };
        let distance = flat(foe.pos - feet).length();
        phases[usize::from(foe.phase.min(3))] += STEP;
        let contact = sim.enemies.next_contact().filter(|(_, left)| *left < 0.4);
        match (contact, answer) {
            (Some((id, _)), None) => answer = Some((id, rng.range(0.0, 1.0) < who.defence)),
            (None, _) => answer = None,
            _ => {}
        }
        // Presses last a few steps and need a release in between.
        let tapping = press % 0.16 < 0.06;
        let tap = |b: Buttons| if tapping { b } else { Buttons::empty() };
        let forward = Vec2::new(0.0, 1.0);
        let (held, stick) = if let (Some((id, left)), Some((_, true))) = (contact, answer)
            && left < 0.09
        {
            let slam = sim
                .enemies
                .get(id)
                .is_some_and(|e| matches!(e.act, Act::Swing(s) if s.unblockable));
            (if slam { Buttons::DODGE } else { Buttons::PARRY }, Vec2::X)
        } else if contact.is_some() && answer.is_some_and(|a| a.1) {
            // Waiting for the right moment.
            (Buttons::empty(), Vec2::ZERO)
        } else if sim.player.health < 0.4 && sim.player.vials > 0 && who.clever {
            (tap(Buttons::HEAL), Vec2::NEG_Y)
        } else if who.clever && foe.shield && !foe.is_open() && distance > 4.5 {
            (tap(Buttons::GRAPPLE), Vec2::ZERO)
        } else if who.clever && foe.shield && !foe.is_open() {
            (Buttons::empty(), Vec2::NEG_Y)
        } else if foe.is_open() && distance < 3.0 {
            (tap(Buttons::LIGHT), Vec2::ZERO)
        } else if distance > 5.0 {
            let shoot = foe.kind == ActorKind::Drone || (who.clever && distance > 7.0);
            let guns = if shoot {
                Buttons::AIM | Buttons::FIRE
            } else {
                Buttons::empty()
            };
            (guns, forward)
        } else if foe.kind == ActorKind::Drone {
            (Buttons::AIM | Buttons::FIRE, Vec2::ZERO)
        } else {
            (
                tap(Buttons::LIGHT),
                if distance > 2.5 { forward } else { Vec2::ZERO },
            )
        };
        // Shoot at range and fight up close with the sword. A second press
        // would put the selected weapon away, so only tap on a change.
        let draw = match (held.contains(Buttons::AIM), sim.player.style) {
            (true, CombatStyle::Pistols) | (false, CombatStyle::Sword) => Buttons::empty(),
            (true, _) => Buttons::PISTOLS,
            (false, _) => Buttons::SWORD,
        };
        pad.step(held | draw, stick);
    }
    Result {
        won: pad.sim.enemies.status(encounter) == Status::Defeated,
        seconds: time,
        health: pad.sim.player.health,
        vials: pad.sim.player.vials as u32,
        phases,
    }
}

/// Averages over a few fights.
#[derive(Debug)]
struct Survey {
    wins: usize,
    seconds: f32,
    health: f32,
    /// Health at the end plus what the remaining vials are worth: a vial drunk is health lost.
    left: f32,
}

const RUNS: usize = 8;

fn survey(who: &Fighter, encounter: Encounter) -> Survey {
    let runs: Vec<Result> = (0..RUNS)
        .map(|seed| fight(who, encounter, 100 + seed as u64))
        .collect();
    let mean = |f: fn(&Result) -> f32| runs.iter().map(f).sum::<f32>() / RUNS as f32;
    let survey = Survey {
        wins: runs.iter().filter(|r| r.won).count(),
        seconds: mean(|r| r.seconds),
        health: mean(|r| r.health),
        left: mean(|r| r.health + r.vials as f32 * t::VIAL_HEALTH),
    };
    println!(
        "{encounter:?}: {survey:?}, vials {:.1}, phases {:?}",
        mean(|r| r.vials as f32),
        runs[0].phases
    );
    survey
}

/// The first duel can be won by anybody, but defending pays.
#[test]
fn the_guardian_teaches_to_defend() {
    let competent = survey(&COMPETENT, Encounter::Guardian);
    let sloppy = survey(&SLOPPY, Encounter::Guardian);
    let masher = survey(&MASHER, Encounter::Guardian);
    assert_eq!([competent.wins, sloppy.wins], [RUNS; 2]);
    assert!(competent.health > 0.8 && sloppy.health > 0.5);
    assert!(masher.wins > 0 && masher.health < 0.55);
    assert!((10.0..30.0).contains(&competent.seconds));
    assert!(
        competent.seconds < masher.seconds,
        "defending is also faster"
    );
}

/// Attacking alone wears down the shield, but surviving the later phases takes defence.
#[test]
fn a_swordswoman_can_beat_the_warden_without_the_beam() {
    let sword = Fighter {
        defence: 1.0,
        clever: false,
    };
    let run = fight(&sword, Encounter::Warden, 100);
    assert!(
        run.won && run.phases[1..].iter().all(|s| *s > 0.0),
        "{run:?}"
    );
}

#[test]
fn the_warden_asks_for_everything() {
    let competent = survey(&COMPETENT, Encounter::Warden);
    let sloppy = survey(&SLOPPY, Encounter::Warden);
    let masher = survey(&MASHER, Encounter::Warden);
    assert_eq!(competent.wins, RUNS);
    assert!((RUNS / 2..=RUNS).contains(&sloppy.wins), "{sloppy:?}");
    assert_eq!(masher.wins, 0);
    assert!((35.0..90.0).contains(&competent.seconds));
    assert!(competent.left > sloppy.left + 0.4);
}

/// A crowd is won by answering its blows. Whoever only attacks is worn down.
#[test]
fn the_hall_is_no_stroll_and_no_wall() {
    let competent = survey(&COMPETENT, Encounter::Arena);
    let masher = survey(&MASHER, Encounter::Arena);
    assert_eq!(competent.wins, RUNS);
    assert!(competent.health > 0.6, "{competent:?}");
    assert!(masher.wins * 2 <= RUNS, "{masher:?}");
}

#[test]
fn drones_and_the_camp_are_an_interlude() {
    for encounter in [Encounter::Drones, Encounter::Camp] {
        let sloppy = survey(&SLOPPY, encounter);
        assert_eq!(sloppy.wins, RUNS);
        assert!((3.0..30.0).contains(&sloppy.seconds) && sloppy.health > 0.6);
    }
}
