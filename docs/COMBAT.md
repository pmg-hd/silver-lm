# Combat

## Direction (set by the author; the rest of this document must serve it, keep this section)

Silver is a Valkyrie. Fighting as her must feel special: grace, speed and supernatural power, almost a
dance. Batman conveys weight and intimidation; she conveys lightness and precision.

* **She outclasses ordinary people, and the first levels show it.** Common enemies never match her
  agility. They are slower to turn, lose sight of her for a moment when she passes over them, hesitate
  and give ground after a long chain.
* **That is not a stroll.** Challenge comes from numbers, mixed enemies, position and timing, never
  from enemies that soak damage or from taking control away. Careless play is punished.
* **Agility is reserved for special rivals.** When somebody keeps up with her, by landing where she
  lands, countering a chain or following her into the air, the player knows at once that this is
  trouble. Soren is the first; nobody in the prologue may spoil it earlier.
* **Dodges are acrobatics with composure**: her head stays on the threat, her line stays long, her
  hands stay ready. Different dodges for different directions and heights of the blow.
* **The air is hers.** Blade, pistols and grapple chain without touching the ground, within limits
  that keep the ground relevant.
* **The grapple extends her movement**: it pulls enemies in, and pulls her to them, around them and
  between them.
* **Landings are part of the move**: soft, on the balls of the feet, never a heavy stomp unless the
  move is a blow.
* **Endings.** After the last enemy she recovers according to how the fight ended (a throw, an air
  chain, a finisher, a hard fight at low health): she settles the sword, regains her posture, and her
  hair and skirts come to rest. Any input cuts it at once; it never costs the player time.

Exploration and the quests that start in the city are the other half of the game: combat has to leave
room for them, so encounters are short, distinct and spaced.

## How to read this plan

`sg/` is `crates/slm-game/src/`; other paths are relative to `crates/`. Line numbers were read on
2026-12-27 and drift; names do not. Numbers marked (t) are starting values to tune by eye and belong in
`sg/combat/tuning.rs`. **M1 has been built** (sections 2 to 10); section 10 ends with what differs and what is still
weak. The prologue now uses these moves in the temple forecourt (M3, section 12).
Directional dodges with a locked target are in place. The rest of M2 remains a plan.

| Milestone | Content | Ends with |
| --- | --- | --- |
| M1 | An arena on the command line and three polished moves: **leap between enemies, counter to a blow from behind, grab and throw** | Videos for the author. **Stop until he approves** |
| M2 | The other moves, dodges, endings, options | The same |
| M3 | The prologue gets a group fight, "the relief" | The whole prologue plays as before, plus that beat |

## 1. Player experience and controls

No new button. The stick (or WASD) says *who*, the button says *what*.

| Input | In a crowd | M |
| --- | --- | --- |
| Stick + light attack | She travels to the enemy in that direction and arrives cutting | 1 |
| Parry when the glint comes | A blow from behind: she turns under it and answers. Later the sides, the front and two at once | 1, 2 |
| F, enemy far | The beam pulls him in, as today; keep it held and he arrives in her hands | 1 |
| F, enemy close | She seizes him and throws him where the stick points, or where the camera looks | 1 |
| F held after seizing | He is her shield. Space vaults over him, light attack strikes him, releasing F throws | 2 |
| F on a heavy or a drone, or on anybody while she is in the air | The beam pulls *her*: to him, or around him with the stick to a side | 2 |
| Light + heavy together, after a long chain | Group finisher | 2 |

* **The chain** counts blows, counters and throws. It ends when she is hurt, respawns or the fight ends.
  Blocks and dodges keep it. No number on screen: the blade glows with it (`Loadout::blade_charge`).
* **Reward and risk.** A longer chain lengthens the leap (7 to 9 m from 5 links) and makes soldiers
  hesitate from 8. She is untouchable only between take-off and landing and between grip and release.
  Drives, reaches, recoveries and missed grabs can be hit, and a hit costs the chain.
* **Duels stay as they are.** Leaps need at least 2 hostile foes within 12 m. With one foe, every position
  must equal today's (test in section 9), with four intended exceptions: the shorter yank, F close, a counter
  to a blow from behind, and cuts on `Hauled` or `Floored` foes. The recorded script avoids those four.
* **Stealth stays as it is.** A grab ignores a soldier who has not noticed her: he belongs to the takedown.

## 2. State machine

New states in `sg/player/mod.rs:68`. The matches in `sg/player/body.rs:56,97,162,224,239,295` need arms, and
so do `is_invulnerable` (`mod.rs:345`), `cancels` (`:358`), `step` (`:470`), `on_rails` (`:511`) and
`exertion_step` (`:572`). Invulnerable: `Leap` in flight, `Hold` from grip to release. `Counter` keeps the grace
that `State::Deflect` gives today (`DEFLECT_GRACE` 0.38, `sg/player/guard.rs:73`) until its answer has landed.

| State | From | Phases (s) | Cancels | To |
| --- | --- | --- | --- | --- |
| `Leap(Leap)` | Light, in a crowd, gap > 2.4 m | drive, flight, contact, settle 0.22 | dodge, parry in the drive; all from 0.12 after contact | `Attack` chain step or another leap |
| `Counter(Counter)` | `Guard`, light melee owner, `Quarter::Back`, perfect timing (0.34 s x `timing_assist`) | contact 0, answer 0.16, end 0.55 | all from 0.28 | `Ground` |
| `Hold(Hold)` | F close, or the end of a yank with F held | reach, step past, whirl, recover 0.25 | dodge, parry in the reach; all from 0.10 after release | `Ground` |

**Leap.** The direction is latched in world space *at the press*, in `sg/input.rs`; today `wish` is only
the live stick. Styles by gap between bodies:

| Style | Gap | Ground drive | Flight | Contact after the press |
| --- | --- | --- | --- | --- |
| `Spin` | 2.4 to 3.8 m | 0.08 to 0.12 | 0.24 | 0.34 |
| `Flip` | 3.8 to 7 m (9 from 5 links) | 0.10 to 0.14 | 0.46 | 0.58 |
| `Over` (M2) | A body on the way | 0.10 | hands on his shoulders | 0.58, with the poses of `Flip` until M2 |

* Target: score = angle to the latched direction + 0.06 per metre; -0.25 if he is winding up; +0.35 for
  the one just hit; +0.6 if floored. Nobody beyond 1.05 rad. No stick: the nearest in view. A locked foe
  wins unless the stick points more than 0.9 rad away. Extends `aim::for_sword` (`sg/combat/aim.rs:92`).
  Only living foes on the ground and `level_with` her (`aim.rs:67`); never a drone. She must be grounded and
  not in deep water.
* Path: landing point on a ring of `STANDOFF` around him, at 0, then ±35°, then ±70° (5 candidates); arc
  sampled at 6 points against `WALKABLE`, plus **every other body**: `WALKABLE` leaves bodies out, and with
  gravity 22 a flight of 0.46 s rises only 0.58 m (0.16 m in a spin), so she cannot clear a man of 1.82 m. A
  path that passes within 0.7 m of another body's axis is rejected. None fits: the body in the way becomes the
  target if it lies within the 1.05 rad, else today's lunge (`sg/player/strike.rs:276`).
* The takedown must not steal the chain. `try_attack` tries it first (`strike.rs:114`), and below a gap of 0.8 m
  it ignores direction (`:450`), while `STANDOFF` is 0.75. In a crowd with the stick tilted, it needs its victim
  within 0.6 rad of the stick.
* He moves: re-aim until 0.12 s before landing, at most 0.8 m. He dies: she still lands well.
* Dodge, parry or the next leap pressed in flight comes out on landing. The normal buffer (0.15 s,
  `sg/input.rs:9`; 0.24 for attacks) is shorter than the flight, so `Leap` stores the press itself. The
  direction is latched at the press for light attack, parry and F alike.

**Counter.** `Guard { fresh, met }` gains `against: Option<Threat>`, filled at the press with the soonest
**light melee** contact at most 0.45 s away. `Enemies::next_contact` (`sg/enemies/mod.rs:290`) is not enough: it
returns only the earliest blow, gunshots included, so a bullet would hide the club. `Foe::contact` (section 3) is
used instead. Two cases:

* A fresh press within `PARRY_WINDOW * timing_assist` (0.34 s) gives a perfect parry. She
  keeps her heading, `face_threat` is skipped (`sg/player/guard.rs:161`) and the duet starts at once.
* An earlier press can still block. She turns towards `against` and stays in guard.

The result is still judged at contact in `receive` (`guard.rs:58`), so windows and timing tests do not change.
There, a counter must not run `face_now(-hit.dir)` (`:77`) nor enter `Deflect`: her heading comes from
`Duet::root`, whose turning side is authored, because at half a turn the shortest side is arbitrary. The duet's
clock maps the 0.22 s authored before contact onto the time really left, at most 2x faster; a later press ends
the turn within 0.08 s after contact. If the blow never arrives, she eases back to `Guard`. The attacker is never
slowed to fit. Heavies keep deflect and riposte. A fresh timed guard reflects a bullet at the
shooter. In sword style a sustained guard also stops subsequent rounds from the front. Each
produces a metal impact without granting a new riposte or restarting hit stop.

### Combat styles

Silver starts with Iris. The entry gallery unlocks two punches and a spinning kick before the
first patrol. A perfect unarmed guard against a brawler in front or to the side starts a
short counterattack. Kicks, counters and finishers can throw a body into others.

The shrine unlocks Athena (1 or D-pad left). The twin altar unlocks Artemis (2 or D-pad
right). Press the active weapon's button to return to Iris. Press the other button to swap
directly. Each press preserves the current attack, combo memory and target lock. Sword
attacks use a four-cut chain. With pistols, the primary button fires from the hip and the
aim button raises both guns for a precise shot. The same button with the sword guards
against frontal fire, including the usual timed reflection. The two pistols alternate for
six shots each, then reload together for 1.05 s from an infinite reserve. Heavy reloads
early. Holstering interrupts the reload and preserves the remaining rounds.

On the ground in combat, crouch triggers an evasive roll or a sword slide. Both accept
directional input during attack recovery, default to a sidestep away from a frontal blow,
and share the perfect dodge and two-dodge limit with the existing quickstep. The slide
starts at 9.6 m/s with 0.25 s of protection versus 12.8 m/s and 0.30 s for the roll.

A single signed draw value runs from pistols in hand through empty hands to sword in hand.
The reach uses the arms while the legs keep moving. A normal draw takes 0.22 s, or 0.16 s
per weapon near an alert enemy. An attack can shorten the reach to 0.05 s per weapon.
Defensive inputs take priority. Swimming, climbing and grappling temporarily free the hands.

With an alert opponent nearby, a primary attack within 0.38 s of switching can turn the
motion into an attack. Iris to Athena rises through the target. Artemis to Athena closes
the gap. Athena to Iris finishes with a spinning kick. Iris to Artemis fires on the descent
of a backward somersault. Aiming, obstructions or a drop behind Silver keep the shot on
the ground. A weapon button alone never starts an attack.

In sword style, holding an opening light cut pauses its wind-up after 0.10 s. Release early
to finish the original slash. After another 0.56 s the blade automatically delivers a
64-damage swing before resistance. It breaks the second knight's shield on a direct hit.
Guard and dodge still cancel the wind-up. Sword guard halves melee chip damage and reduces
the delay before another perfect parry. Unarmed strikes lose half their force against
armoured knights. The Warden retains the beam and damage thresholds for its own shield.

Right mouse raises the guard with fists or sword. A timed unarmed guard answers a
soldier with a counter. Holding through a later blow only blocks it. With pistols
drawn, right mouse aims and Q parries. Q also works with fists. On a pad, LB/L1
parries in every style and LT/L2 can also guard with the sword.

Two hostile opponents within 12 m form a crowd. Defeating a member restores
1.5% of Silver's maximum health. This includes the last survivor and each foe
caught in a single sweep. A temporary knockdown has no effect on health.
The bonus cannot revive Silver and consumes no vial.

**Grab.** One pure function decides what F does and also feeds the marker on the HUD, so what is shown is
what happens:

```rust
pub enum FAct { Release, PullShield(ActorId), Grab(ActorId), Spring(ActorId), Hook(HookTarget), Nothing }
pub fn f_act(player: &Player, foes: &[Foe], marker: Option<&Marker>, view: &View) -> FAct
```

1. Holding somebody: `Release`. 2. The Warden's shield in view: as today. 3. A light or unbalanced foe
with a gap of at most 2.4 m (2.6 in a crowd), who has noticed her, within 1.1 rad of stick
or facing and not behind a column (`Player::look_for_walls`): `Grab`. 4. A balanced heavy at that distance: `Spring` (M2; in M1, `Nothing` and he shrugs her
off). 5. The marked hook.
A ring of the level beats 3 only within 0.12 rad of the view centre and with nobody closer than 1.2 m. A
grab press is remembered 0.25 s, like the hook (`sg/player/beam.rs:82`). In the air F is unchanged in M1.
The hook needs 2.5 m from the bracer (`sg/grapple.rs:62`), about 2.75 m between axes; a gap of 2.4 m is 2.72, so no
distance is left where F does nothing. A grab consumes the press and clears `pending`, which otherwise lives as
long as F is down (`beam.rs:105`) and would fire the hook after the throw.
The yank (`YANK_TIME`, `beam.rs:38`) goes from 0.45 to 0.30 (t) for light foes. A *tap* still leaves him in
front of her (`tests/combat.rs:645,665` must pass; they hold F for 0.2 s); still down when the
yank ends, it flows into `Hold`. In M1 a close F throws whether tapped or held.

**Throw, M1: `ThrowWhirl`,** a whirl, not a shoulder throw: she must look like she dances with him, not like she
lifts him. She takes his wrist, steps past him and turns, his own rush carries him round her, her second hand
guides his shoulder, and she lets go as the arm opens. Reach 0.16, step past 0.12, whirl 0.24 to 0.36 (between
half a turn and a whole one, so that the release points at the aim, read until 0.10 s before it), release: F to
release 0.52 to 0.64 s when close. His feet leave the floor in the second half; her heels never stamp.
From far, the beam, the yank (0.30) and the haul (0.28, `sg/enemies/body.rs:27`) come first: about 1.2 s or
more, unless the yank flows straight into the whirl, which is the goal: he arrives already moving.
The pair needs a free circle of about 1.5 m, since held bodies are not solid: she turns to the free side, and
the release point is swept from her chest so that he never starts inside a wall. With less room she uses half a
turn. The balance is hers and his together: she leans away from him as much as he pulls. A shoulder throw may
join in M2 for variety.

## 3. Contracts between crates (written by WP0, frozen)

Written, compiled and called from their place; the code is the reference, this is the map.

```rust
// slm-core/src/view.rs
pub enum Quarter { Front, Back, Left, Right }    // Quarter::of(yaw, toward): around a body that faces yaw
impl Side { pub fn other(self) -> Self }         // "L" and "R" in the RON files
pub enum LeapStyle { Spin, Flip, Over }
pub enum Motion { /* + */ Leap { style: LeapStyle }, Duet { id: DuetId, role: DuetRole }, Thrown }
pub struct DuetView { pub id: DuetId, pub role: DuetRole, pub partner: ActorId,
                      pub anchor: Vec3, pub yaw: f32, pub clock: f32 /* authored seconds */ }
// BodyState + duet: Option<DuetView>;  Loadout + disarmed: bool (the rifle is not drawn)

// slm-core/src/ui_model.rs. HudModel.threats is pain already received: leave it.
pub struct Warning { pub pos: Vec3, pub left: f32, pub unblockable: bool }
// HudModel + warnings: Vec<Warning>, flow: u32, finisher_ready: bool

// slm-core/src/events.rs   GameEvent +  (no sound and no picture yet: E)
BlowComing { pos }, Leap { pos, dir }, Seize { pos }, Throw { pos, velocity }

// slm-core/src/duet.rs
pub enum DuetId { CounterBack, ThrowWhirl, ThrowWhirlMirrored }   // the last from the file of the second
pub enum DuetRole { Lead, Partner }
pub enum Mark { Contact, Answer, Grip, Past, Lift, Release, Free }
pub fn duet(id: DuetId) -> &'static Duet;        // the file, or the copy compiled into the program
impl Duet { pub length; fn root(role, clock) -> (Vec3, f32);        // pair frame
            fn place(role, clock, anchor, yaw) -> (Vec3, f32);      // world
            fn mark(Mark) -> f32; fn posture(role, clock) -> Posture;
            fn contacts(role, clock); fn planted(role, clock) -> [bool; 2] }

// slm-anim   AnimEnv + partner: Option<FindJoint>  (fn(&str) -> Option<Mat4>, his final joints in the world)

// sg/combat/mod.rs   PlayerActs: u64 + CHAIN 27, COUNTER, COUNTER_DOUBLE, GRAB, THROW, THROW_HIT, VAULT_OVER, FINISHER 34
//                    StrikeKind + Leap, Counter(ActorId): the answer only touches whoever struck
// sg/combat/aim.rs   Foe + contact: Option<f32> (melee only), unblockable, light, reeling; Foe::toward(from)
// sg/enemies/mod.rs  Prey + committed: Option<Committed>, links: u32;  Scene + crowd: &Crowd
pub enum Committed { Leap { lands_in: f32 /* world seconds */ }, Holding }
// sg/enemies/body.rs Act + Held { duet, anchor, yaw, clock }, Thrown { serial, depth, struck, bounced };
//                    Floored { seconds };  Source + Counter, Body;  Enemy::disarmed, is_light(), in_her_hands(), blow_in()
// sg/camera.rs       CameraAsk + group: Option<Group { center, radius, count, threat }>
// sg/player          State + Leap(Leap), Counter(Counter), Hold(Hold);  Guard + against: Option<Threat>
//                    Player + flow: Flow;  grabbed: Option<Grip>;  Incoming + striker: Option<ActorId>
pub enum Grip { Seize { id, facing }, Hold { id, duet, anchor, yaw, clock }, Hurl { id, velocity, serial } }
// Answer + Countered { quarter }
// sg/scenario.rs
pub enum Scenario { Prologue, Arena(Drill) }  pub enum Drill { Leap, Counter, Throw, Waves }
// Game::with_scenario, Sim::enter_arena, Enemies::open_arena, bot::Showcase
```

* **Where the stubs are.** `Player::try_leap`, `try_counter`, `try_hold` and `f_act` (called, always say no);
  `combat::bodies::step`; `Crowd::step`; `Waves` (one group per drill); `Brawler` (walks up, circles, swings);
  `combat::hud::warnings`; `CameraAsk.group` is always `None`; `Showcase` is the fighter of the prologue bot.
* **Holding is asked anew in every step.** Player sets `grabbed = Some(Grip::Hold { .. })`; `resolve::beam` calls
  `Enemy::hold`, which puts him where `Duet::place` says, in the same step and before he moves. An enemy that is
  not asked for falls out of the duet by himself (`Floored`), so no retry, blow or bug can leave somebody `Held`. One
  slot only: a hold for two needs another.
* **Counter.** `receive` answers `Countered` once, for the melee blow of `against.owner` while the state is `Counter`; other
  parryable blows and bullets glance off until `Mark::Answer`. A counter sets `PARRY_OK | PARRY_PERFECT | COUNTER`
  **and** pushes `GameEvent::Parry { perfect: true }`, which is what the barks listen to, with its own hitstop instead of the
  parry's. Player code has to push `CHAIN` itself.
* **`Floored` has its own length**: `FLOORED_TIME` after a juggle, as before, `ENEMY_FLOORED` after a throw.
* `Encounter::Arena` is last in `Encounter::ALL`, numbered from 100 (the others stay 10, 20, 30, 40; Soren is 50, the relief will be
  200). `Status` says `Fighting` while a group has still to come. Loops over `ALL` are safe: nothing spawns there unless asked.
* In an arena, `Sim` steps neither director nor story and never reaches a checkpoint; the window neither loads progress nor offers
  to continue, and has no title screen: *Back to title* starts the drill again.
* `mix_actor` (`sg/view.rs`) mixes the clock and the frame of a duet when id, role and partner match, else takes the new one.
* Damage, ranges and windows live in `tuning.rs`; poses and times inside a duet live in its RON file. `COUNTER.contact`
  appears in both (0.38 - 0.22 = 0.16): a test should compare them once C uses it.

## 4. Paired moves

Written by hand as data in `assets/anims/duets/<id>.ron`. No new clips and no Blender step: both bodies must
be solved against each other, and it has to be retunable in seconds.

```ron
(id: ThrowWhirl, length: 1.05,
 marks: [(Grip, 0.16), (Past, 0.28), (Lift, 0.42), (Release, 0.60), (Free, 0.72)],
 // Pair frame: anchor = her feet at Grip, -Z = towards him, metres, radians. Yaw keeps growing: a turn is not wrapped.
 lead:    (root: [(0.16, (0, 0, 0), 0.0), (0.60, (-0.01, 0, -0.07), 4.66), /* ... */], keys: [/* ... */]),
 partner: (root: [/* ... */], keys: [/* ... */]),
 contacts: [(from: 0.24, to: 0.60, who: Lead, hand: L, on: (Partner, "lowerarm_r", (0, 0.19, 0)),
             path: [(0.24, (-0.07, 1.24, -0.36)), /* ... */])], // where both hands meet, seen from her hips
 plants:   [(from: 0.26, to: 0.80, who: Lead, foot: L)]) // the ball of this foot is the pivot
```

* A key is `(at: 0.28, ease: Rest, hips: .., turn: .., chest: .., head: .., arm_l: (at: .., elbow: .., palm: .., blade: ..,
  grip: ..), step_l: (at: .., heel: .., out: ..), leg_l: (at: .., knee: .., point: ..), joints: {..})`; everything but `at`
  may be left out, and passes through the key untouched. `turn` is the whole body from the hips, `chest` is relative to it,
  arms and head to the chest; `step` is a foot on the floor and `leg` one in the air. Angles are `(pitch, yaw, roll)`, lengths
  shares of the arm or the leg, so one duet fits every soldier. `ease` is `Flow` (default) or `Rest`. Between keys: cubic with
  monotone tangents, so nothing overshoots. Chest, arms and blade lag by themselves. The fields are described in
  `slm-core/src/duet.rs`.
* **Leaps and the flight of a thrown body** are written in the same notation in `assets/anims/solos/{spin,flip,thrown}.ron`, with
  `takeoff` and `landing` instead of marks. Between those two, `hips` moves the centre of mass and not the hips.
* **He leaves along her heading.** The simulation throws him where her root looks at `Release`, so his root has to be
  moving that way then (`Duet::departure`; `duet_check` measures it). Her hips are still half a radian behind it.
* **Retuning needs no build:** the files are read at start. `pose_sheet --only throw --from 0.1 --to 0.8 --views
  side,front,quarter,top,game` shows both bodies; scenes: `leap spin`, `leap flip`, `counter`, `throw`, `throw mirrored`, `thrown away`.
* **Who moves whom.** The simulation owns both roots (`Duet::root`) and the anchor; slm-anim never moves an
  actor. The partner is posed first; her hands are then solved on his *final* pose.
* **One clock, hers.** Her time is multiplied by `haste`, up to 2.4 after a perfect dodge (`sg/sim.rs:138,163`), and
  theirs is not. The partner never counts his own: she steps first, and he copies clock, anchor and yaw every
  step. Landing times given to enemies are divided by `haste`.
* **A counter has a partner only from contact on.** Until then he is still in his own swing, so no contact on his
  body may be authored before it. He arrives at varying distances (his lunge stops at 0.6 of his reach,
  `sg/enemies/melee.rs:45`): his root blends from where he is to the duet over 0.12 s.
* Rest measures in metres, hips / shoulder / arm / leg: Silver 0.93 / 1.35 / 0.46 / 0.81, trooper 0.96 /
  1.43 / 0.53 / 0.86. Their centres stay 0.55 apart at the grip and open to about 0.95 at the release, capsules off between them.
* The sword dissolves at the reach and re-forms after the release (`sword_out`). His rifle drops at the
  grip: `disarmed`. In M1 it simply dissolves: `Piece` (`slm-core/src/view.rs:277`) has no rifle, so a loose one that
  falls and sounds is M2 work.

**What makes it look like her** (from the direction above):

* *Line:* one long curve from heel to crown at take-off and at release. Tuck only in the middle of a flip.
* *Head:* on the next threat until the turn hides it, and the first thing to come back.
* *Spin:* from angular momentum, `omega = L / I`: tucked is fast, open is slow, at most 18 rad/s tucked. A
  whole turn in 0.46 s averages 13.7, so the lean at take-off and landing covers about 0.7 rad of it. The centre
  of mass follows the parabola of the simulation.
* *Landing:* ball of the foot, then heel; knees take 0.12 to 0.18 s; the next move starts from that bend.
* *Overlap:* pelvis, then chest 0.03 s, arm 0.05 s, sword 0.07 s later. Hair and skirts last.
* *He is heavy, she is not:* his body sags and trails; hers leads.

**Animation engine work first** (WP-F). Each is a defect the new moves would show:

| # | Today | Change |
| --- | --- | --- |
| G1 | The heading is applied raw after inertia (`slm-anim/src/animator.rs:672`), so a quick turn pops | `Inertia::rebase(delta)`: a turn becomes an offset and decays. Only for turns faster than `turn_rate` explains: today's `face_now` attacks go through it too and must be looked at again |
| G2 | `Footing::Clip` drops foot pins (`feet.rs:14`) | `Footing::Plant { feet }` pins the feet named by the duet |
| G3 | Puppets are updated in one pass, in view order (`silver/src/stage.rs:218`) | Two passes, partners first; `AnimEnv::partner` gives his final joints |
| G4 | Hair follows the body by 0.5 to 0.6 (`springs.rs:44,818`) and lags wrongly in a flip | Fade `carry` to 0.1 while airborne in `Leap` |
| G5 | The hair floor is only looked for close to the feet | Look down 2 m |
| G6 | The rifle is always held | Respect `disarmed` |

## 5. Bodies in flight

Kinematic, not solver bodies: the same `motion::slide` that already moves characters, so it stays
deterministic. New `sg/combat/bodies.rs`, called right after `Enemies::step` and before the blows are
resolved in `combat::step` (`sg/combat/mod.rs:177`).

* Release at 1.15 m. Aimed: 9 to 14 m/s, solved with gravity 18 to land on the aim. Unaimed: 11 forward, 3
  up. Magnetism: a foe within 0.30 rad and 7 m, then a crate, then a wall.
* `Enemy::fly` (`sg/enemies/body.rs:720`) only reports the floor today. It must also report walls, crates
  and bodies, with normal and speed.

| He hits | He | It | Sound |
| --- | --- | --- | --- |
| Another light foe | 14 damage, slows to 45 % | 14 damage, `Thrown`, depth + 1 | `Impact` on a body, his speed |
| A heavy | 18 damage, floored | Reels 0.5 s, 40 % of his guard | The same, on his surface |
| A crate | 10 damage, keeps 60 % | Breaks (`resolve::dent`, `:90`, made `pub(super)`) | `CrateBreak` |
| A wall or column, over 5 m/s | 22 damage, slides down, floored | Dust | `Impact` on that surface, once |
| The floor | 8 damage, tumbles, floored 1.5 s | Dust | `crash` (`body.rs:751`) |
| Below `kill_height`, or deep water | Dies within 3 s | | None |

* Domino depth at most 3, never the same foe twice per throw (`serial`), order by id. Thrown and held
  bodies are not solid (`sync`, `body.rs:789`), nor targets of bullets, of the sword (`aim::foes`) or of the beam
  (`Enemy::hook`, `:471`).
* `ENEMY_FLOORED = 1.5` is new; `FLOORED_TIME` (`tuning.rs:40`) is shared with Silver and stays.
* Fixes on the way in `take` (`body.rs:824`): a cut on a `Hauled` foe leaves him `Juggled`; a cut on a
  `Floored` one leaves him there and does 0.7 of the damage. In `die` (`:1056`), a body killed in flight
  keeps its momentum.
* **Blows are seen.** `BodyState::blow` and `since_blow` tell the animator where the last blow came from; `motions::flinch`
  bends a soldier that way on top of whatever he does, so that even one who cannot be stopped any more reacts. A brawler
  who dies of a blow of at least `SWEEPS` flies back instead of folding up at her feet, where the next man has to stand.
* Impacts use the existing `GameEvent::Impact` and its synthesis. No new sample.

## 6. The crowd

A new role with the same body: `ActorKind::Trooper` with `Brain::Brawler`, the rifle used as a club (M2 may
give him his own baton). `max_health`, the brain and `go_home` depend only on the kind today (`body.rs:215,286,399`):
the brain has to be passed to `Enemy::new`, and `max_health` has to ask it.

| | Brawler (t) |
| --- | --- |
| Health, run, turn | 48, 5.2 m/s, 4.5 rad/s |
| Blows, contact after the start | 0.85, 0.95, 1.05 s, damage 0.13 to 0.17. In the last 0.62 s a plain cut hurts him but does not stop him |
| Inner ring | 3.0 m, 4 places: closer, and no gap would be wide enough for a leap |
| Outer ring | 4.2 to 5.5 m, 8 places between those of the inner one, always drifting, never a frozen audience |
| Without his rifle | Fists: 0.10, reach 1.7 m. A rifleman picks his rifle up again |

* **She outclasses them.** When she passes over or behind somebody he loses her for 0.45 s: he does not
  turn, starts nothing and looks where she was. From 8 links the inner ring backs off 0.8 m and the rest
  between attacks grows by 0.4 s, for 2.5 s. No brawler ever leaps, dodges or counters.
* **It is not a stroll.** 48 health is four plain cuts (10, 10, 12, 20), or three once a leap (18, t), a
  counter (24, t) or a throw is among them: danger comes from how many, from where and
  when. A miss, a blind grab or mashing without a direction gets punished.
* **Turns.** `ATTACK_TOKENS` stays 2. Contacts are at least 0.45 s apart (planned doubles, M2: at most 0.08).
  `crowd.rs` schedules them by *contact*: `TOKEN_REST` (0.55) spaces only the starts, and with blows of 0.85 to
  1.05 s that can leave 0.35 s.
  Nobody starts a blow that would land between her take-off and landing or while she holds somebody
  (`Prey.committed`); a blow already under way continues.
* **From behind.** At most one attacker off screen, never unblockable. A low breath can
  precede the swing. Whoever stands between her and the camera counts as off screen too.
  The glint, its sound and the arc cue the parry at `PARRY_LEAD` = 0.32 s before contact.
* **Waves** (`sg/enemies/waves.rs`): the next comes when at most 1 is left, within 2 s. `status()`
  (`sg/enemies/mod.rs:276`) counts bodies as a victory the moment the last one falls, so it must answer
  `Fighting` while waves are pending. Arena: 3, 5, 7; at most 8 alive.

## 7. Camera, HUD, feel

* **Framing.** At least two hostile ground enemies within 9 m open the view over 0.45 s. The arm
  extends from 4.7 to 5.8 m with group radius. The pivot starts at 1.8 m high and moves 20 % towards
  the group, capped at 0.85 m. Resting pitch is −0.36 rad and shoulder offset is 0.35 m.
  The field of view widens by up to 0.08 rad. The camera checks both its arm and the line from Silver's
  chest to the eye so that a column near the edge of the ring cannot hide her behind the moving pivot.
* **Lock-on.** Keep the wide view but follow the chosen target. A horizontal flick moves to its
  neighbour on screen. Rest or reverse to switch again. A locked walk or dodge keeps Silver facing
  the target, with a separate backstep and a bank into the sidestep. Sprint lets her turn away.
* **Reading attacks.** In a crowd, a fixed mark above the attacker's bar means the player can
  answer immediately. An unblockable attack has a red cross. Attacks out
  of sight keep the directional arcs. A perfect parry's damage and stagger bonus carries through
  a leaping reply, even if the window would expire before she lands.
* **It never fights the player.** Added yaw at most 0.6 rad/s, and 0 while he looks and 0.8 s after. No roll.
  It follows at most 0.25 m of a leap's height. Enemies fade only as
  today, within 0.85 m of the camera; nobody winding up a blow may fade more. A wider fade is M2, if videos ask.
* **Built:** `combat::gather` finds the group and `Camera::attend` turns towards it. Whoever stands between the camera
  and her makes it walk round slowly (`Group::veil`). `CameraAsk::landing` and the measured turn of the view let the
  arm shorten early in front of columns, only as fast as it takes to be there in time. `tests/eye.rs` plays
  every drill and checks that each attacker is in the picture or announced.
* **Hitstop** (`sg/combat/tempo.rs`), per event and not per victim: leap 0.04, release 0.04, body on body 0.05,
  counter 0.07, wall 0.07, double 0.09, finisher 0.14. Budget: 0.18 s in any 1.5 s, or the dance
  stutters; only in a crowd, so duels keep their weight.
  Slow motion only for the last enemy of a fight, at most once every 6 s, and **never to teach**.
* **Her eyes.** In a crowd her head stays on the threat (`Player::threat`): whoever strikes next, else whoever is
  close and in front.
* The trail of her blade is a brush stroke: it thins out towards the edge as it ages, or it would hide her in a flip.
* Camera shake obeys `GameplaySettings::camera_shake`, and `timing_assist` widens counters like parries.

## 8. The arena

In the Warden's hall: centre (0, 4, -212), radius 17, walls of 7 m, 8 columns (`slm-level/src/lib.rs:416-424`).
Flat, closed, with something to throw people at.

* `silver --arena [leap|counter|throw|waves]` (default `waves`), windowed and with `--headless`. Options are
  matched by hand in `silver/src/main.rs:65-95`, where a value is always the next argument: peek, so that
  `--arena --headless` works. Headless defaults to 1280x720 at 30 fps, so videos need
  `--size 1920x1080 --fps 60`; `--speed 0.5` films at half speed.
* `cargo run --release -p silver --example reel -- throw --video throw.mp4 --check --trace` films a drill without the renderer:
  poses, camera and bot of the game, painted in software at about 10 pictures a second. `--view side|front|top`
  looks from elsewhere, `--check` lists joints that jump, soles that slide and trunks inside each other, `--trace` every
  change of motion. Its hall has crates but no columns.
* `Enemies::new` puts the statue, the camp and the Warden in the world: the arena starts without them.
* `leap`: 5 brawlers that rarely attack. `counter`: 3, always one behind. `throw`: 4, crates and columns near.
  The next group comes by itself. `waves`: the real thing.
* Story encounters are skipped, both barriers up, both weapons available and stowed, director and story not stepped.
  Six crates through a `spawn_crate` taken out of `populate` (`sg/level.rs:176`), removed and respawned with
  each retry. `retry_spot` (`sg/sim.rs:344`) already handles this hall.
* **It must never touch saved progress**: no `GameEvent::Checkpoint` (`sg/sim.rs:254`, saved in
  `silver/src/window.rs:215`) and no `clear_progress` (`:241`), and *Continue* is neither offered nor changed.
* The hall has no edge; falling into the void is tested at the rim of the garden.
* `bot/showcase.rs` plays each drill from a seed for the videos, with inputs only. `headless.rs:70` always
  builds the prologue bot today.

## 9. Tests and quality checks

All in `crates/slm-game/tests/`: `crowd.rs` (one foe only, hitstop, travel, `f_act`), `moves.rs` (stick, leap paths, retry, one
clock, F held, counter contact), `brawl.rs` (turns, glint, same seed), `eye.rs` (off-screen blows), `bodies.rs` (thrown bodies),
`arena.rs` (contracts).

| Test | Limit |
| --- | --- |
| The enemy meant by the stick is the one hit | 95 % within 35°, over 10 000 random set-ups |
| Attackers at once; glint before contact | at most 2; 0.32 s, always |
| Off-screen blows announced | 100 %, at least 0.75 s ahead |
| Silver's travel in 1/60 s | under 0.5 m, no teleports (times `haste` after a perfect dodge) |
| Share of a fight spent in hitstop | at most 12 % |
| `f_act` marker equals what F does | 10 000 random moments of a fight; an earlier press, a blow, or a foe who leaves her reach in that very step are ties, under 5 % of the grabs |
| Retry during leap, counter and hold | nobody stays `Held`, not solid or invulnerable |
| Thrown bodies | end inside the hall; the void kills within 3 s |
| One foe only | the same positions, health and speed of time as before the change, within 2 mm every 0.15 s: 4 kinds of foe, 3 scripted players (`tests/duels/`, recorded before any change; `SLM_RECORD=1` overwrites them, only for an intended change; exceptions in section 1) |
| Same seed twice | identical |
| Leap paths | never within 0.6 m of the axis of a body that is not the target |
| Pair during a perfect dodge's `haste` | both clocks equal at every step |
| F held through a close throw | no hook fires afterwards |

* `balance.rs` plays the waves too: competent wins 8/8 with health above 0.6 (0.88 today), masher
  loses at least half (all of them today). `chaos` (`combat.rs`) also runs in the arena.
* `duet_check` (slm-anim, at 30, 60, 120 and 144 Hz): palm on its contact within 1 cm in 95 % of frames and
  2 cm always; asked reach at most 0.965 of the arm; planted feet slide at most 3 cm; soles sink at most 1.5
  cm; bodies overlap at most 2.5 cm (4 on contacts); centre of mass off the parabola at most 1.5 cm; something visibly
  moves within 50 ms of the press. Not measured yet: drift of the angular momentum, and speeds on entering and leaving. New motions join `testing::motions()` (`slm-anim/src/testing.rs:140`), so
  `changing_motion_never_teleports_a_limb` covers them.
* `pose_sheet` gets pair scenes: front, side, *and the game camera*, as strips. **Whoever makes a move looks
  at the strips and at a half-speed video before calling it done.** Checks find errors, not beauty.

## 10. M1 work packages

A file has one owner. If you need a change in a file that is not yours, stub it on your side and report it.
WP0 goes alone and first, after the work on residents (`slm_anim::people`) has landed: both touch
`slm-core/src/lib.rs`, `slm-anim/src/lib.rs` and `slm-anim/src/springs.rs`. A to G then run in parallel, H closes.

| WP | Owns | Delivers | Done when |
| --- | --- | --- | --- |
| **0 Contracts** | `slm-core/src/{view,ui_model,duet,lib}.rs`, `sg/combat/tuning.rs`, first stubs anywhere | Section 3; every new module declared and *called* from its place (`mod` lines, `State` and `Act` variants, `combat::step`, `mix_actor`); stub RON; new arms in every match named in sections 2 and 3; `Loadout` literals in `pose_sheet`; the one-foe recording | All builds, all tests pass, nothing looks different |
| **A Arena** | `sg/{scenario,sim,lib,level,view}.rs`, `sg/bot/{mod,showcase}.rs`, `silver/src/{main,headless,window}.rs` | Section 8 | Opens windowed and headless; saved progress untouched |
| **B Crowd** | `sg/enemies/{mod,melee,trooper,brawler,crowd,waves}.rs` | Section 6 | Its rows of section 9 pass with a scripted Silver |
| **C Moves** | `sg/player/*`, `sg/input.rs`, `sg/combat/aim.rs`, `sg/grapple.rs` | Section 2, `flow.rs` | All three work with stub poses |
| **D Bodies** | `sg/enemies/body.rs`, `sg/combat/{resolve,bodies,tempo}.rs` | Section 5, hitstop budget | Table of section 5 as tests |
| **E Eye and ear** | `sg/{camera,hud}.rs`, `sg/combat/{mod,hud}.rs`, `slm-ui/src/hud/combat.rs`, `silver/src/fx.rs`, `slm-audio/src/*` | Section 7, warnings, leap wind, soft landings | `CameraAsk` tests; no whip above 0.2 rad |
| **F Animation engine** | `slm-anim/src/{animator,inertia,feet,springs,duet}.rs`, `silver/src/stage.rs` | G1 to G6, duet player | Existing slm-anim tests plus one per G |
| **G Move data** | `assets/anims/duets/*.ron`, `slm-anim/src/{motions,testing,duet_check}.rs`, `slm-anim/examples/pose_sheet/*` | `CounterBack`, `ThrowWhirl`, `Spin`, `Flip`, `Thrown`; checker | `duet_check` passes *and* the strips look right |
| **H Integration** | `slm-game/tests/*`, then any file, alone | Section 9, tuning, videos | Below |

* Nobody owns `sg/debris.rs`, `sg/director/*`, `sg/story/*`, `sg/enemies/{senses,drone,warden,soren}.rs` or
  `sg/combat/{shots,shield}.rs` in M1: WP0 adds the arms they need, and later needs are reported to H.
* C and D meet in three calls that WP0 declares: `Enemy::hold(duet, anchor, yaw, clock)`, `Enemy::hurl(velocity, serial)`
  and `Enemy::countered(quarter, events)`, called on a new `Answer::Countered` (`sg/player/guard.rs:27`). C asks
  through `player.grabbed` (`sg/player/mod.rs:196`), and D resolves in
  `resolve::beam` (`:214`) and `resolve::blow` (`:257`). C never edits an enemy; D never edits Silver.
* G can start before F using single bodies in `pose_sheet`; contacts need G3.

**What differs from the plan, or is weak:**

* A brawler without his rifle still swings as if he held it: his fists need a motion of their own.
* A rifle that is let go dissolves, and `Over` uses the poses of `Flip` (both M2).
* Counters depend on who strikes from behind, so among the waves they are rarer than leaps and throws.
* The spinning cut (light, third step) turns her legs at up to 30 m/s, the clip as it is; a flash of the beam moves
  her hand half a metre in one picture. `reel --check` lists both.
* The guard answers only blows that will reach her: `Foe::blow_range` is the reach of the blow with what is left of
  its lunge. Before, she could start to turn under a blow that fell short.
* Once she stands, hair that a turn threw over her head comes down at once (`SpringEnv::settling`).
* `tests/harsh.rs` plays the waves badly at 30, 60 and 144 fps, next to walls and columns.
* Rarely (once in 21 minutes of the bots) a column between her and the camera still makes a cut in the picture.
* Out of the whirl, men leave at 7 m/s in the pose and at 9 to 14 in the world: it reads as a snap of the arm.

**M1 ends** with one video per drill and one of `waves`, 1080p at 60 fps with sound, plus the three moves
at half speed. Ask the author three things: does it feel like her, is anything slow, is anything unreadable.

## 11. M2

* **Counters:** front and both sides; double when two contacts are at most 0.08 s apart.
* **Dodges as acrobatics:** the existing `Motion::Dodge { dir }`, with a style chosen from direction and from
  `Blow::height`: high = under it, low = aerial cartwheel, thrust = a quarter turn beside it, long back = a
  hands-free back flip. Same time, distance and invulnerability; only the picture changes.
* **Beam as movement:** `Spring` over a balanced heavy; to a foe from the air; half a turn around him.
  Limits: one pull per foe until she lands, and `JUGGLE_LIMIT` stays.
* **Hold:** at most 3 s, 2.2 m/s. Blows within 60° of her front hit him. `Over` vaults off him.
* **Heavies** are thrown only unbalanced. Guardian `Open` or reeling after a parry: a 3 m hip throw. Warden only
  `Open`: he topples, 90 damage, shock of 3.5 m. A drone caught by the beam becomes a bomb.
* **Finisher:** 12 links, at least 3 foes within 5.5 m, both buttons within 0.10 s; 0.95 s with impact at
  0.45. Being hurt before it is spent loses it.
* **Endings.** When the last one falls and there is no input for 0.35 s, `Motion::Coda { style }`, by how it
  ended: throw, air, finisher, badly hurt, plain. 1.2 to 2.2 s: she settles the sword, finds her posture and
  lets hair and skirts come to rest. It is a picture over `State::Ground`, never a state, so it cannot delay an
  input. Not twice within 20 s, and not while the story speaks through her.
* Options, in three languages: *Combat camera* (Full, Gentle, Off), *Attack warnings* (Off screen, Always, Off).

## 12. M3: "the relief", a new beat in the prologue

### Playable version

`Encounter::Relief` brings three, four and six brawlers into the forecourt between the camp and
the gate. The drill ring, tents and crates give each approach a different line. The first patrol
can be surprised after a silent camp. All thirteen soldiers have an actor ID and a post from
level load. The wave counter issues orders to the next squad on the flanks as each group thins
out. Only the practice arena creates new actors between waves.
The hook above the gate remains usable, and crossing into the hall ends the pursuit.

The director uses the same grab choice as the HUD and only suggests a throw when the player can
actually grab someone. It can also suggest aiming a light attack at the next soldier or answering a
blow from behind. The fight runs at normal speed while these hints appear. The prologue bot uses
ordinary controls. `tests/relief.rs` exercises the encounter separately from the practice drills.

### Original design proposal

The following notes record the original plan, including the carrier drones and the smaller waves
that were considered during design. See the playable version above and `docs/PROLOGUE.md` for current behaviour.

**Where.** At the camp, after it falls and before the gate. The camp itself stays: going through unseen must keep
its meaning (`stealthy_is_never_noticed`, `tests/playthrough.rs:165`). Hence `Encounter::Relief`, and not more
troopers in `Camp`, whose members `secrecy` counts by id (`sg/story/battles.rs:197`). The camp has crates,
low walls and the drill: things to throw people at.
Its ground is flattened over a disc of 10 m around (-1, -163) (`slm-level/src/terrain.rs:23`), blending over 4 m more.

**How it starts.** The noise brings them: 3 s after the last line of the camp if she was noticed, 6 s if she was
not (then the first wave has not seen her: a reward). Two carrier drones, story actors that cannot be hooked,
drop them from the north, with actor ids of their own (240 and up). Nobody is locked in: past z = -186 those left give up.

| Wave | Who and where | What it asks for |
| --- | --- | --- |
| 1 | Two in front, 90° apart, 5 m away | Going from one to the other: **chain** |
| 2 | One in front, one behind; the one behind attacks first | **Counter** |
| 3 | Three, near crates and drill; the first with his back to a crate | **Grab and throw** |

Expected 60 to 90 s (t). No finisher lesson, no elite: nobody here keeps up with her. Soren is the first.

**Lessons.** `slm_level::Lesson` and its mirror `LessonName` (`sg/story/script.rs:153`) gain `Chain`, `Counter`,
`Throw`, taught by the ladder of PROLOGUE.md with a sister echo beside her. Doing one anywhere earlier counts.

| Lesson | Its clock runs while | Echo / button / word | Words en, es, ja |
| --- | --- | --- | --- |
| Chain | 2 or more foes near and no change of target | 9 s / 14 s / 20 s | Next one, Al siguiente, 次の敵へ |
| Counter | A blow from outside her view is on its way (like `SLAM`, `sg/director/lessons.rs:58`) | 1.0 s / 2.5 s / two failures | Counter, Contraataca, 反撃 |
| Throw | A soldier is within 2.2 m in wave 3 | 2.5 s / 9 s / 18 s | Grab, Agarra, つかむ; Throw, Lanza, 投げる |

`need` returns early in a fight unless `duel.rs::fight` (`sg/director/duel.rs:51`) offers something, and `opponent`
(`:24`) knows only Guardian and Warden: teach both about the relief. Also `glyph` (`lessons.rs:154`), `ladder`
(`:64`), `watch` (`sg/director/mod.rs:266`), and echo poses for the three. A glyph takes one word, so Throw shows
*Grab* until somebody is held and *Throw* after. Also needed: the list in `every_hint_has_its_words`
(`script.rs:243`), a `Cue::Stuck` thought per lesson in the three languages (not written yet), and `is_advice` for
Counter. Lines must last at least 0.55 s + characters / 16 (/ 7.5 in Japanese).

**Dialogue** (new cues `ReliefArrives`, `ReliefFalls`). The Japanese needs a native reader.

| Cue | en | es | ja |
| --- | --- | --- | --- |
| Arrives | More of them. Good, I was getting stiff. | Vienen más. Bien, me estaba enfriando. | また来た。ちょうどいい、体がなまってたの。 |
| Falls | We used to call that dancing. | A eso lo llamábamos bailar. | 昔は、これを舞いと呼んだの。 |

**Story code.** `Moment::ReliefFalls` between `CampFalls` and `Gate` (`sg/story/mod.rs:38,69`). `GateSeen` (`:279`)
waits while the relief fights. A defeat restarts it from the Camp checkpoint with the camp still fallen.
On that retry the waves start again
from the first. `teleport` skips it past `Hall` (`sg/sim.rs:434`). `Moment::ALL` is a `[Moment; 17]`: it becomes 18.

**Bot and tests.** A step `Step::fight(Encounter::Relief)` after the camp (`sg/bot/route.rs:209`), its own because no
fight may reach 180 s; `meeting` in `sg/bot/fight.rs:297` and `balance.rs` need the arm. The bot chains, counters
and throws early, since `playthrough.rs:143` allows no glyph. Its other limits stay: 270 to 600 s and camera whip
under 0.2. If the expert passes 600 s, shorten the relief, not the limit. Stealthy players meet the relief
after the camp, so "never noticed" keeps looking at `Encounter::Camp` only. Add: `the_relief_can_be_left_behind`,
`a_silent_camp_gets_an_unaware_relief`, `gate_waits_for_the_relief`.

**Files,** one owner each: *story* `sg/story/*`, `assets/dialogue/prologue.ron`, `assets/locales/*`; *director*
`sg/director/*`, `slm-level/src/lib.rs`; *enemies* `sg/enemies/{mod,waves}.rs`, `sg/sim.rs`; *bot and tests*
`sg/bot/*`, `slm-game/tests/*`; *docs*.

**`docs/PROLOGUE.md` must say:**

1. Beats: row **7c**, Camp, "The noise brings the relief", introduces chain, counter, grab and throw, taught by
   three waves placed so that each move is the obvious answer.
2. Hint ladder: "three situations" becomes five, with Counter (only counts blows on their way) and Chain (a longer
   clock); the relief never pauses or slows time to teach.
3. Controls: F close to an enemy seizes and throws; stick + light attack chooses the enemy; parry answers a
   blow from any side.
4. Row 7: how the camp fell decides when the relief comes and whether it knows about her.
5. The three words of each lesson, the two new lines, and the new expected length.

`docs/ARCHITECTURE.md` gets duets, bodies in flight and `Scenario`; `docs/GDD.es.md` (hybrid combat, line 60 on)
gets the chain, the grabs and the rule that agility belongs to special rivals.

## 13. Open risks

* **Beauty without motion capture.** The largest one. Only the author's eye settles it; hence M1 and its stop.
* The whirl may look slow, or its foot may seem to skate: shorten the turn before speeding it up.
* Her shoulders may deform badly with the arms stretched across; seen in the first strips of G.
* Leaps also reach the three riflemen of the camp. If `balance.rs` moves, tune the leap's damage, not the camp.
* From far, F to release takes 1.2 s or more. Whether that flows is a question for the `throw` video.
* The camera at shoulder 0.35 (0.95 in a fight today) may let Silver hide the man in front of her: compare both.
* A path free of bodies may be rare among 5 to 8 of them, and the leap then falls back to a lunge: measure how often.
* F close to rings of the level; hitstop freezing the camera springs; crates spawned at run time in the hall,
  which nobody has drawn there yet.
* Up to 8 soldiers with outlines and springs on a modest machine: not measured.
