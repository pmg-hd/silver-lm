//! Fighting several enemies at once, and the promise that a duel with one stays what it was.
//!
//! The duels were recorded before the crowd moves existed. A script that answers what it sees
//! plays them again and every position has to match. `SLM_RECORD=1` writes the recordings anew:
//! only after a change of the duels that was meant.

mod common;

use std::fmt::Write;
use std::path::PathBuf;

use common::{Pad, sim_with};
use glam::{Vec2, Vec3};
use slm_core::events::GameEvent;
use slm_core::input::Buttons;
use slm_core::math::{Rng, flat, wrap_angle, yaw_of};
use slm_core::settings::{ControlSettings, GameplaySettings};
use slm_core::view::{ActorId, ActorKind, CombatStyle};
use slm_game::bot::Showcase;
use slm_game::combat::{aim, tuning as t};
use slm_game::enemies::{Act, Encounter};
use slm_game::grapple::Beam;
use slm_game::player::{FAct, State, f_act};
use slm_game::scenario::{Drill, Scenario};
use slm_game::sim::Sim;
use slm_game::{Game, STEP};
use slm_level::terrain;

/// Pictures per second of the script, which also spends the hitstop.
const FRAME: f32 = 1.0 / 60.0;
/// Pictures between two lines of a recording.
const EVERY: u32 = 9;
/// Metres, radians or shares of health that count as the same.
const SAME: f32 = 2e-3;

const DUELS: [(&str, Encounter, f32); 4] = [
    ("guardian", Encounter::Guardian, 30.0),
    ("warden", Encounter::Warden, 45.0),
    ("trooper", Encounter::Camp, 15.0),
    ("drone", Encounter::Drones, 15.0),
];
const SEEDS: u64 = 3;

/// Silver in front of the only enemy of an encounter, who is already awake.
fn duel(encounter: Encounter) -> (Pad, ActorId) {
    let layout = slm_level::layout();
    let feet = match encounter {
        Encounter::Guardian => terrain::point(0.0, layout.guardian.z + 9.0),
        Encounter::Warden => layout.warden + Vec3::Z * 9.0,
        Encounter::Camp => layout.troopers[0].points[0] + Vec3::Z * 9.0,
        _ => terrain::point(0.0, -136.0),
    };
    let mut sim = sim_with(feet, 0.0, &[encounter]);
    if encounter == Encounter::Drones {
        sim.enemies.spawn(encounter, &mut sim.physics);
    }
    let id = encounter.first_id();
    sim.enemies.keep_only(encounter, id, &mut sim.physics);
    sim.enemies.wake(encounter, &mut sim.events);
    (Pad::new(sim), id)
}

/// What the script presses. It never does any of the four things that are meant to change: a yank
/// of a light foe, F close to somebody, a parry with her back to the blow, a cut on somebody hauled
/// or on the floor. Seed 0 defends in time, seed 1 blocks late or early, seed 2 lets blows through
/// and waits for soldiers to come close.
fn answer(pad: &Pad, id: ActorId, rng: &mut Rng, beat: u32, seed: u64) -> (Buttons, Vec2) {
    let sim = &pad.sim;
    let nothing = Buttons::empty();
    let Some(foe) = sim.enemies.get(id) else {
        return (nothing, Vec2::ZERO);
    };
    let to = flat(foe.pos - sim.player.pos);
    let gap = to.length();
    let ahead = wrap_angle(yaw_of(to) - sim.player.yaw).abs() < 0.6;
    // Seed 1 presses before the glint, outside the perfect window but inside a tap guard.
    let lead = if seed == 1 { 0.40 } else { 0.12 };
    let careless = seed == 2 && beat % 400 < 200;
    if let Some(left) = foe.contact_in().filter(|s| *s < 0.45 && !careless) {
        let unblockable = matches!(foe.act, Act::Swing(s) if s.unblockable);
        let (button, stick) = if unblockable {
            (Buttons::DODGE, Vec2::X)
        } else {
            (Buttons::PARRY, Vec2::ZERO)
        };
        let press = left < if unblockable { 0.12 } else { lead } && ahead;
        return (if press { button } else { nothing }, stick);
    }
    // Presses last a few pictures and need a release in between.
    let tap = |button: Buttons| if beat % 11 < 4 { button } else { nothing };
    let forward = if gap > 2.0 { Vec2::Y } else { Vec2::ZERO };
    let floor = terrain::height(foe.pos.x, foe.pos.z);
    // Down or about to be: she waits until he is up again.
    let sinking = foe.is_juggled() && foe.vel.y < 1.5 && foe.pos.y - floor < 2.1;
    if foe.kind != ActorKind::Drone && (matches!(foe.act, Act::Floored { .. }) || sinking) {
        return (nothing, Vec2::ZERO);
    }
    if !sim.player.grounded() && foe.is_juggled() {
        return (tap(Buttons::LIGHT), Vec2::ZERO);
    }
    if foe.kind == ActorKind::Drone {
        let side = if beat % 240 < 120 {
            Vec2::X
        } else {
            Vec2::NEG_X
        };
        let act = if foe.is_open() && gap < 3.0 {
            tap(Buttons::LIGHT)
        } else {
            Buttons::AIM | Buttons::FIRE
        };
        return (act, side * 0.6);
    }
    if foe.kind == ActorKind::Trooper && seed == 2 && beat < 720 {
        return (nothing, forward);
    }
    if foe.shield && !foe.is_open() {
        return if gap > 5.0 {
            (tap(Buttons::GRAPPLE), Vec2::ZERO)
        } else {
            (nothing, Vec2::NEG_Y)
        };
    }
    if foe.kind == ActorKind::Guardian && gap > 6.0 {
        return (tap(Buttons::GRAPPLE), Vec2::ZERO);
    }
    if gap > 7.0 && beat % 131 < 60 {
        return (Buttons::AIM | Buttons::FIRE, forward);
    }
    let again = foe.is_juggled() && !sim.controls.held(Buttons::HEAVY);
    if beat % 121 > 90 && gap < 2.6 && !again {
        // Held, so that she goes up with whoever the launcher throws.
        return (Buttons::HEAVY, Vec2::ZERO);
    }
    let plunge = beat % 301 > 240;
    if plunge {
        let up = beat % 301 < 262;
        return (if up { Buttons::JUMP } else { Buttons::HEAVY }, forward);
    }
    let dodge = beat % 77 > 70 && gap < 4.0;
    let stick = if rng.unit() < 0.02 { Vec2::X } else { forward };
    let button = if dodge {
        Buttons::DODGE
    } else {
        Buttons::LIGHT
    };
    (tap(button), stick)
}

/// Plays a duel and writes where both of them are, how healthy, and how fast time runs.
fn play(encounter: Encounter, seconds: f32, seed: u64) -> String {
    let (mut pad, id) = duel(encounter);
    pad.sim.player.vials = 0;
    let mut rng = Rng::new(seed);
    let mut out = String::new();
    let mut time = 0.0;
    let mut events = 0;
    for beat in 0..(seconds / FRAME) as u32 {
        pad.look_at_enemies();
        let (mut held, stick) = answer(&pad, id, &mut rng, beat + 13 * seed as u32, seed);
        // Replay the same attacks, drawing whichever weapon the next action needs.
        let style = pad.sim.player.style;
        if held.contains(Buttons::FIRE) && style != CombatStyle::Pistols {
            held |= Buttons::PISTOLS;
        } else if held.intersects(Buttons::LIGHT | Buttons::HEAVY | Buttons::PARRY)
            && style != CombatStyle::Sword
        {
            held |= Buttons::SWORD;
        }
        time += pad.sim.combat.tempo.spend(FRAME);
        while time >= STEP {
            time -= STEP;
            let was = pad.sim.enemies.get(id).map(|e| (e.act, e.health));
            pad.step(held, stick);
            let now = pad.sim.enemies.get(id).map(|e| e.health);
            if let (Some((Act::Floored { .. } | Act::Hauled { .. }, before)), Some(after)) =
                (was, now)
            {
                assert!(
                    after == before,
                    "the script must not cut somebody on the floor"
                );
            }
        }
        // Counted, not listed: a new kind of event for one enemy would be a change as well.
        events += pad.sim.events.drain(..).filter(audible).count();
        let sim = &pad.sim;
        let foe = sim.enemies.get(id).filter(|e| e.alive());
        let over = foe.is_none() || matches!(sim.player.state, State::Fallen);
        if beat % EVERY == 0 || over {
            let p = &sim.player;
            let mut line = vec![p.pos.x, p.pos.y, p.pos.z, p.yaw, p.health];
            if let Some(e) = foe {
                line.extend([e.pos.x, e.pos.y, e.pos.z, e.yaw]);
                line.extend([e.health / e.max_health(), e.stagger]);
            }
            line.push(sim.combat.tempo.scale());
            let line: Vec<String> = line.iter().map(|v| format!("{v:.3}")).collect();
            writeln!(out, "{beat} {} {events}", line.join(" ")).unwrap();
        }
        if over {
            break;
        }
    }
    out
}

/// Blows, parries and everything else a duel is made of; not dust and stones.
fn audible(event: &GameEvent) -> bool {
    !matches!(event, GameEvent::Impact { .. })
}

/// The first line that differs, if any.
fn compare(name: &str, was: &str, is: &str) -> Result<(), String> {
    let (was, is): (Vec<_>, Vec<_>) = (was.lines().collect(), is.lines().collect());
    for (a, b) in was.iter().zip(&is) {
        let numbers =
            |line: &str| -> Vec<f32> { line.split(' ').map(|n| n.parse().unwrap()).collect() };
        let (x, y) = (numbers(a), numbers(b));
        let same = x.len() == y.len() && x.iter().zip(&y).all(|(p, q)| (p - q).abs() <= SAME);
        if !same {
            return Err(format!("{name} went another way:\n  was {a}\n  is  {b}"));
        }
    }
    if was.len() != is.len() {
        return Err(format!("{name}: {} lines, were {}", is.len(), was.len()));
    }
    Ok(())
}

#[test]
fn a_duel_with_one_foe_is_what_it_was() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/duels");
    let record = std::env::var_os("SLM_RECORD").is_some();
    let mut wrong = Vec::new();
    for (name, encounter, seconds) in DUELS {
        let played: String = (0..SEEDS)
            .map(|seed| play(encounter, seconds, seed))
            .collect();
        let file = folder.join(format!("{name}.txt"));
        if record {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(&file, played).unwrap();
            continue;
        }
        let was = std::fs::read_to_string(&file).expect("the recording is in the repository");
        wrong.extend(compare(name, &was, &played).err());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// --- The dance ----------------------------------------------------------------------------------

/// What makes the pictures flow, measured in the fights of the videos: time hardly ever stops, she
/// never jumps from one place to another, and nobody hangs in her hands for ever.
#[test]
fn a_fight_of_the_showcase_never_loses_its_rhythm() {
    for drill in Drill::ALL {
        let mut game = Game::with_scenario(
            GameplaySettings::default(),
            ControlSettings::default(),
            Scenario::Arena(drill),
        );
        let mut bot = Showcase::new(drill, 1);
        let (mut stopped, mut seconds, mut held) = (0.0, 0.0, 0.0f32);
        let mut before = game.sim().player.pos;
        while !bot.done() && seconds < 40.0 {
            let input = bot.input(&game, FRAME);
            game.update(&input, FRAME);
            seconds += FRAME;
            let sim = game.sim();
            if sim.combat.tempo.scale() == t::HITSTOP_SCALE {
                stopped += FRAME;
            }
            let step = sim.player.pos.distance(before) / sim.combat.tempo.haste();
            assert!(step < 0.5, "{}: {step} m at {seconds:.2}", drill.name());
            before = sim.player.pos;
            let hanging = sim.enemies.iter().any(|e| e.in_her_hands());
            held = if hanging { held + FRAME } else { 0.0 };
            assert!(held < 3.0, "{}: held at {seconds:.2}", drill.name());
        }
        let share = stopped / seconds;
        assert!(share <= 0.12, "{}: {share} of the time", drill.name());
    }
}

/// The marker over an enemy or a hook is a promise. Ten thousand moments of a fight, each played on
/// for one step with the button and thrown away.
#[test]
fn the_marker_never_lies() {
    let mut rng = Rng::new(41);
    let (mut checked, mut grabs, mut ties, mut wrong) = (0, 0, 0, Vec::new());
    let mut seed = 0;
    while checked < 10_000 {
        seed += 1;
        let mut sim = sim_with(slm_level::layout().arena_center, 0.0, &[]);
        sim.enter_arena(Drill::Waves);
        sim.debug.immortal = true;
        let mut pad = Pad::new(sim);
        let (mut held, mut stick) = (Buttons::empty(), Vec2::ZERO);
        for i in 0..(30.0 / STEP) as u32 {
            if i % 17 == 0 {
                let moves = [
                    Buttons::LIGHT,
                    Buttons::PARRY,
                    Buttons::GRAPPLE,
                    Buttons::DODGE,
                ];
                held = if rng.unit() < 0.5 {
                    moves[(rng.unit() * 4.0) as usize % 4]
                } else {
                    Buttons::empty()
                };
                stick = rng.in_circle(1.0);
                pad.sim.camera.look(rng.range(-0.5, 0.5), 0.0);
            }
            // Only a fresh press from a free stance is a promise to keep.
            let sim = &pad.sim;
            let free = i % 17 > 1
                && matches!(sim.player.state, State::Ground)
                && !held.contains(Buttons::GRAPPLE)
                && matches!(sim.player.grapple.beam, Beam::Idle);
            if free {
                let foes = aim::foes(&sim.enemies, None);
                let (player, view) = (&sim.player, sim.camera.direction());
                let shown = f_act(player, &foes, player.grapple.marker.as_ref(), view);
                pad.sim.events.clear();
                pad.step(Buttons::GRAPPLE, stick);
                checked += 1;
                if let FAct::Grab(id) = shown {
                    grabs += 1;
                    let shows = |sim: &Sim| {
                        let (player, foes) = (&sim.player, aim::foes(&sim.enemies, None));
                        let marker = player.grapple.marker;
                        f_act(player, &foes, marker.as_ref(), sim.camera.direction())
                    };
                    match pad.sim.player.state {
                        State::Hold(h) if h.foe == id => {}
                        // Two of them equally close, and one took a step.
                        State::Hold(_) => ties += 1,
                        // He left her reach in that very step: then the marker is gone too.
                        State::Ground if shows(&pad.sim) != shown => ties += 1,
                        // An earlier press came first, or a blow.
                        State::Attack(_) | State::Dodge(_) | State::Hurt => ties += 1,
                        _ => wrong.push(format!("{seed}/{i}: {shown:?}")),
                    }
                }
                pad.step(Buttons::empty(), stick);
            } else {
                pad.step(held, stick);
            }
        }
    }
    assert!(
        grabs > 100 && ties * 20 < grabs,
        "{grabs} grabs, {ties} ties"
    );
    assert!(
        wrong.is_empty(),
        "{} of {checked}: {}",
        wrong.len(),
        wrong.join("\n")
    );
}
