//! Every number of the fight in one place.
//!
//! Seconds, metres and radians. Silver's health is 0..1; enemies have hit points.

use std::f32::consts::{FRAC_PI_2, PI};

// --- Defence ------------------------------------------------------------------------------------

/// Time from a parryable glint to contact. A press on the glint must count.
pub const PARRY_LEAD: f32 = 0.32;
/// Raising the guard this long before contact is a perfect parry. Scaled by the timing assist.
pub const PARRY_WINDOW: f32 = 0.34;
/// A second tap within this time of lowering the guard only blocks: mashing is not reading.
pub const PARRY_REST: f32 = 0.16;
/// A tap outside the perfect window can still block.
pub const GUARD_MIN: f32 = 0.45;
/// After a perfect parry everything else arriving within this time is deflected too (bursts).
pub const DEFLECT_GRACE: f32 = 0.38;
pub const DEFLECT_TIME: f32 = 0.42;
/// Damage that goes through a late block.
pub const BLOCK_LEAK: f32 = 0.2;
/// Share of the stagger of a perfect parry that a late block is worth.
pub const BLOCK_STAGGER: f32 = 0.4;
/// Time to answer a perfect parry with the strongest cut.
pub const RIPOSTE_TIME: f32 = 0.9;
pub const RIPOSTE_BONUS: f32 = 1.8;
/// Dodging this long before contact is a perfect dodge. Scaled by the timing assist.
pub const DODGE_WINDOW: f32 = 0.18;

/// Seconds the world stays slow after a perfect dodge, as lived by the player.
pub const FOCUS_TIME: f32 = 1.1;
pub const FOCUS_SCALE: f32 = 0.28;
/// How much faster than the slowed world Silver moves.
pub const FOCUS_HASTE: f32 = 2.4;
/// The world almost stops on impact.
pub const HITSTOP_SCALE: f32 = 0.04;

pub const HURT_TIME: f32 = 0.34;
pub const FLOORED_TIME: f32 = 1.15;
/// Nothing hurts her again this soon after a hit.
pub const MERCY: f32 = 0.7;
/// Seconds on the ground before the veil takes her back to the checkpoint.
pub const DOWN_TIME: f32 = 0.95;
/// Seconds without trouble before health comes back, and how fast.
pub const REGEN_DELAY: f32 = 3.0;
pub const REGEN_RATE: f32 = 0.14;

pub const VIAL_HEALTH: f32 = 0.55;
pub const DRINK_TIME: f32 = 1.1;
/// Moment of [`DRINK_TIME`] at which the vial works. Interrupted earlier, it is not spent.
pub const DRINK_WORKS: f32 = 0.55;
/// A press of the vial waits this long for the end of a cut or a dodge.
pub const HEAL_BUFFER: f32 = 0.6;

// --- Silver's sword -----------------------------------------------------------------------------

/// One swing of Silver's sword.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub duration: f32,
    /// Blade meets the target.
    pub contact: f32,
    /// The next attack may start.
    pub chain: f32,
    /// Moving the stick ends it.
    pub free: f32,
    pub damage: f32,
    /// Fraction of a light enemy's guard; heavy ones resist it.
    pub stagger: f32,
    /// From her centre to the skin of the enemy.
    pub reach: f32,
    pub half_arc: f32,
    pub hitstop: f32,
    pub push: f32,
}

/// Hold the opening cut at the top of its wind-up, then release automatically.
pub const SWORD_CHARGE: f32 = 0.56;
pub const CHARGED: Cut = Cut {
    damage: 64.0,
    stagger: 0.85,
    reach: 2.6,
    half_arc: 1.55,
    push: 9.0,
    hitstop: 0.13,
    ..LIGHT[3]
};

/// Seconds the blade stays dangerous.
pub const CUT_WINDOW: f32 = 0.07;

/// Jab, cross and spinning kick. Close fast enough to reach the opponent with a fist.
#[rustfmt::skip]
pub const MELEE: [Cut; 3] = [
    Cut { duration: 0.38, contact: 0.11, chain: 0.19, free: 0.23, damage: 9.0, stagger: 0.12, reach: 0.95, half_arc: 0.80, hitstop: 0.035, push: 1.0 },
    Cut { duration: 0.41, contact: 0.13, chain: 0.21, free: 0.26, damage: 11.0, stagger: 0.15, reach: 1.04, half_arc: 0.95, hitstop: 0.045, push: 1.4 },
    Cut { duration: 0.56, contact: 0.22, chain: 0.34, free: 0.39, damage: 14.0, stagger: 0.24, reach: 1.47, half_arc: PI, hitstop: 0.065, push: 6.0 },
];

#[rustfmt::skip]
pub const LIGHT: [Cut; 4] = [
    Cut { duration: 0.46, contact: 0.13, chain: 0.25, free: 0.30, damage: 10.0, stagger: 0.12, reach: 1.9, half_arc: 1.15, hitstop: 0.045, push: 1.6 },
    Cut { duration: 0.46, contact: 0.13, chain: 0.25, free: 0.30, damage: 10.0, stagger: 0.12, reach: 1.9, half_arc: 1.3, hitstop: 0.045, push: 1.6 },
    Cut { duration: 0.54, contact: 0.20, chain: 0.33, free: 0.38, damage: 12.0, stagger: 0.16, reach: 2.0, half_arc: PI, hitstop: 0.05, push: 2.0 },
    Cut { duration: 0.76, contact: 0.30, chain: 0.48, free: 0.54, damage: 20.0, stagger: 0.30, reach: 2.2, half_arc: 1.0, hitstop: 0.10, push: 6.0 },
];
#[rustfmt::skip]
pub const LAUNCHER: Cut =
    Cut { duration: 0.60, contact: 0.18, chain: 0.34, free: 0.42, damage: 12.0, stagger: 0.26, reach: 2.0, half_arc: 1.1, hitstop: 0.08, push: 0.0 };
#[rustfmt::skip]
pub const AIR_LIGHT: [Cut; 3] = [
    Cut { duration: 0.38, contact: 0.13, chain: 0.23, free: 0.38, damage: 9.0, stagger: 0.10, reach: 2.0, half_arc: 1.4, hitstop: 0.045, push: 0.0 },
    Cut { duration: 0.38, contact: 0.13, chain: 0.23, free: 0.38, damage: 9.0, stagger: 0.10, reach: 2.0, half_arc: 1.4, hitstop: 0.045, push: 0.0 },
    Cut { duration: 0.52, contact: 0.22, chain: 0.36, free: 0.52, damage: 16.0, stagger: 0.24, reach: 2.1, half_arc: PI, hitstop: 0.09, push: 3.0 },
];
/// The shock of a plunge reaches all around.
#[rustfmt::skip]
pub const PLUNGE: Cut =
    Cut { duration: 0.42, contact: 0.0, chain: 0.16, free: 0.24, damage: 22.0, stagger: 0.35, reach: 2.4, half_arc: PI, hitstop: 0.09, push: 5.0 };

// The numbers from here to the pistols, and those of the brawler, are first guesses: they are to be
// tuned by eye.

/// The cut at the end of a leap. `contact` counts from the landing.
#[rustfmt::skip]
pub const LEAP: Cut =
    Cut { duration: 0.22, contact: 0.0, chain: 0.12, free: 0.12, damage: 18.0, stagger: 0.30, reach: 1.9, half_arc: 1.0, hitstop: 0.04, push: 2.4 };
/// The answer to a countered blow. When it lands is written in the duet.
#[rustfmt::skip]
pub const COUNTER: Cut =
    Cut { duration: 0.55, contact: 0.16, chain: 0.28, free: 0.28, damage: 24.0, stagger: 0.60, reach: 2.2, half_arc: PI, hitstop: 0.0, push: 5.0 };
/// Seconds after the landing of a leap in which she settles, and when any move may cut it.
pub const LEAP_SETTLE: f32 = 0.22;
pub const LEAP_FREE: f32 = 0.12;
/// Gaps between bodies at which a leap begins, at which it becomes a somersault, and the farthest
/// one: at first and with a chain of [`LEAP_LINKS`].
pub const LEAP_FROM: f32 = 2.4;
pub const LEAP_FLIP: f32 = 3.8;
pub const LEAP_RANGE: [f32; 2] = [7.0, 9.0];
pub const LEAP_LINKS: u32 = 5;
/// This many hostile foes this close make a crowd. With fewer a fight is a duel.
pub const CROWD: usize = 2;
pub const CROWD_RANGE: f32 = 12.0;
/// Fraction of maximum health restored on defeating one member of a crowd.
pub const CROWD_RECOVERY: f32 = 0.015;

/// A raised guard remembers light blows that land within this time.
pub const COUNTER_SIGHT: f32 = 0.45;
/// The stop when a countered blow lands, instead of the one of a parry.
pub const COUNTER_HITSTOP: f32 = 0.05;

/// Seconds somebody light flies along the beam, and how far from her he arrives.
pub const HAUL_TIME: f32 = 0.28;
pub const HAULED_TO: f32 = 1.45;
/// Gap at which she can seize somebody.
pub const GRAB_RANGE: f32 = 2.4;
pub const RELEASE_HITSTOP: f32 = 0.04;
pub const THROWN_GRAVITY: f32 = 18.0;
/// Seconds an enemy stays down after a throw. [`FLOORED_TIME`] is hers, and theirs after a juggle.
pub const ENEMY_FLOORED: f32 = 1.5;
/// A soldier who dies of a blow that pushes this hard flies back instead of folding up.
pub const SWEEPS: f32 = 5.0;
/// Share of a blow that a body on the floor feels.
pub const FLOORED_HURT: f32 = 0.7;
/// What a flying body and whatever it meets cost each other.
pub const BODY_ON_BODY: f32 = 14.0;
pub const BODY_ON_HEAVY: f32 = 18.0;
pub const BODY_ON_CRATE: f32 = 10.0;
pub const BODY_ON_WALL: f32 = 22.0;
pub const BODY_ON_FLOOR: f32 = 8.0;
/// Share of his speed left after a body and after a crate.
pub const BODY_SLOWED: f32 = 0.45;
pub const CRATE_SLOWED: f32 = 0.6;
/// Slower than this against a wall nothing happens, metres per second.
pub const WALL_SPEED: f32 = 5.0;
/// Whoever she throws can knock over somebody, he the next, and he the last.
pub const DOMINO: u8 = 3;
/// Fastest somebody slides over the floor after a flight.
pub const THROWN_SKID: f32 = 3.6;
/// A body against something heavy: share of its guard, and how long it reels.
pub const RAMMED_STAGGER: f32 = 0.4;
pub const RAMMED_TIME: f32 = 0.5;
pub const BODY_HITSTOP: f32 = 0.05;
pub const WALL_HITSTOP: f32 = 0.07;
/// In a crowd time stops for no more than this in any [`STOP_WINDOW`]: she keeps dancing.
pub const STOP_BUDGET: f32 = 0.18;
pub const STOP_WINDOW: f32 = 1.5;
/// The last of a crowd falls slowly: speed of time, for how long, and how often at most.
pub const FINALE_SCALE: f32 = 0.35;
pub const FINALE_TIME: f32 = 0.55;
pub const FINALE_REST: f32 = 6.0;

/// Seconds she hangs in the air before a plunge falls, and how fast it does.
pub const PLUNGE_HANG: f32 = 0.12;
pub const PLUNGE_SPEED: f32 = 27.0;
/// Presses of an attack are remembered longer than others: combos are mashed.
pub const ATTACK_BUFFER: f32 = 0.24;
/// Pausing longer than this starts the combo again.
pub const COMBO_MEMORY: f32 = 0.75;
/// Silver follows the enemy she launched if the button is still down.
pub const FOLLOW_SPEED: f32 = 9.6;
/// Farthest enemy a cut is drawn to and top speed of the lunge.
pub const MAGNET_RANGE: f32 = 5.6;
pub const LUNGE_SPEED: f32 = 14.0;
/// Longest time a cut holds its wind-up while she dashes to somebody far away.
pub const DASH_TIME: f32 = 0.2;
/// Gap she leaves between both bodies.
pub const STANDOFF: f32 = 0.75;

pub const TAKEDOWN_TIME: f32 = 1.05;
/// Fraction of the takedown at which the blade goes in.
pub const TAKEDOWN_CONTACT: f32 = 0.42;
pub const TAKEDOWN_RANGE: f32 = 2.6;
pub const TAKEDOWN_DAMAGE: f32 = 70.0;

// --- Pistols ------------------------------------------------------------------------------------

/// Seconds between shots; hands alternate by themselves.
pub const SHOT_INTERVAL: f32 = 0.125;
pub const RELOAD_TIME: f32 = 1.05;
pub const SHOT_SPEED: f32 = 95.0;
pub const SHOT_DAMAGE: f32 = 2.8;
pub const SHOT_STAGGER: f32 = 0.035;
pub const SHOT_RANGE: f32 = 60.0;
/// Extra radius around an enemy in which a shot at it still connects.
pub const SHOT_FORGIVENESS: f32 = 0.18;
/// Half angle of the soft aim around the centre of the view.
pub const SOFT_AIM: f32 = 0.16;
/// Extra angle that keeps the current target.
pub const SOFT_AIM_STICKY: f32 = 0.07;
/// Pistols fired without aiming stay up this long.
pub const HIP_TIME: f32 = 0.7;
pub const AIM_WALK_SPEED: f32 = 3.5;
/// Fraction of gravity while shooting in the air, and for how long per flight.
pub const AIR_AIM_GRAVITY: f32 = 0.22;
pub const AIR_AIM_TIME: f32 = 1.3;
pub const WEAK_POINT_BONUS: f32 = 2.0;

// --- Enemies in general -------------------------------------------------------------------------

/// At most this many enemies attack at once.
pub const ATTACK_TOKENS: usize = 2;
/// Seconds between the start of two attacks of different enemies.
pub const TOKEN_REST: f32 = 0.55;
/// Fraction of an enemy attack animation at which it connects.
pub const ENEMY_CONTACT: f32 = 0.62;
/// Enemies thrown by the launcher fall slowly enough to be hit again.
pub const JUGGLE_GRAVITY: f32 = 15.0;
pub const LAUNCH_SPEED: f32 = 9.4;
/// Every bullet and every air cut holds a juggled enemy up.
pub const JUGGLE_BULLET_LIFT: f32 = 1.5;
pub const JUGGLE_CUT_LIFT: f32 = 2.6;
/// Nobody floats for ever.
pub const JUGGLE_LIMIT: f32 = 5.0;
pub const SLAM_SPEED: f32 = 16.0;
/// Share of blade damage through the shrine guardian's guard.
pub const GUARDED: f32 = 0.3;
/// Extra damage while an enemy cannot defend itself.
pub const OPEN_BONUS: f32 = 1.4;
/// Guard regained per second when left alone for a moment.
pub const STAGGER_RECOVERY: f32 = 0.09;
pub const STAGGER_REST: f32 = 2.0;
/// Metres at which others notice somebody thrown to the floor.
pub const JUGGLED_NOISE: f32 = 4.32;
/// Seconds a corpse stays before it dissolves, and the dissolve itself.
pub const CORPSE_TIME: f32 = 1.6;
pub const DISSOLVE_TIME: f32 = 1.3;
/// Combat music and bars stay this long after the last enemy lost her.
pub const COMBAT_TAIL: f32 = 2.5;

/// One melee attack of an enemy.
#[derive(Clone, Copy, Debug)]
pub struct Swing {
    /// Clip, see `Motion::EnemyAttack`.
    pub variant: u8,
    /// Seconds from the start to contact.
    pub contact: f32,
    /// The glint, sound and HUD warning start this many seconds before contact.
    pub warning: f32,
    /// Seconds from contact until it can act again: the opening for Silver.
    pub recovery: f32,
    pub damage: f32,
    /// From its centre.
    pub reach: f32,
    pub half_arc: f32,
    /// Farthest it advances on her during the wind-up.
    pub lunge: f32,
    pub unblockable: bool,
    /// Throws Silver to the floor.
    pub knocks: bool,
    /// Another attack follows without going back to guard.
    pub chain: bool,
}

const SWING: Swing = Swing {
    variant: 0,
    contact: 1.0,
    warning: PARRY_LEAD,
    recovery: 1.0,
    damage: 0.18,
    reach: 3.0,
    half_arc: 0.8,
    lunge: 1.8,
    unblockable: false,
    knocks: false,
    chain: false,
};

pub const GUARDIAN_HEALTH: f32 = 430.0;
/// At the crown Silver has the entire kit, including the pistols.
pub const KEEPER_HEALTH: f32 = 660.0;
/// Fraction of Silver's stagger that gets through stone.
pub const GUARDIAN_POISE: f32 = 0.5;
pub const GUARDIAN_PARRIED: f32 = 0.42;
pub const GUARDIAN_STAGGER_TIME: f32 = 2.6;
pub const GUARDIAN_WALK: f32 = 1.9;
/// Bullets chip stone.
pub const GUARDIAN_BULLETS: f32 = 0.45;
/// Seconds it watches her between attacks, `[min, max]`.
pub const GUARDIAN_PATIENCE: [f32; 2] = [0.9, 1.6];
/// Slow overhead chop, wide slash, and a leaping slam that cannot be parried: here, against one
/// slow opponent, is where the red glint is met for the first time.
#[rustfmt::skip]
pub const GUARDIAN_SWINGS: [Swing; 3] = [
    Swing { contact: 1.15, recovery: 1.15, damage: 0.22, half_arc: 0.6, ..SWING },
    Swing { variant: 1, contact: 0.95, recovery: 1.0, damage: 0.19, half_arc: 1.5, ..SWING },
    Swing { variant: 2, contact: 1.2, recovery: 1.35, damage: 0.2, reach: 3.2, half_arc: 1.0, lunge: 5.0, unblockable: true, knocks: true, ..SWING },
];

pub const WARDEN_HEALTH: f32 = 2800.0;
/// Health fractions at which the second and the third phase begin.
pub const WARDEN_PHASES: [f32; 2] = [0.80, 0.40];
/// A cut through the shield deals base damage. Getting around it or tearing it off pays more.
pub const WARDEN_UNSHIELDED: f32 = 1.2;
pub const WARDEN_POISE: f32 = 0.13;
pub const WARDEN_PARRIED: f32 = 0.2;
/// A takedown on the boss is worth this many ordinary ones: few of them, and each one counts.
pub const WARDEN_TAKEDOWN: f32 = 2.6;
pub const WARDEN_STAGGER_TIME: f32 = 3.0;
pub const WARDEN_WALK: [f32; 3] = [1.7, 2.3, 3.1];
pub const WARDEN_PATIENCE: [[f32; 2]; 3] = [[1.0, 1.7], [0.9, 1.5], [0.45, 0.9]];
/// Bullets on armour and on the exposed core.
pub const WARDEN_BULLETS: f32 = 1.0;
pub const WARDEN_CORE_BONUS: f32 = 2.2;
/// Pulls of the beam that tear the shield off, and how long it stumbles after the others.
pub const WARDEN_GRIP: u8 = 2;
pub const WARDEN_DRAGGED: f32 = 1.5;
/// Phase one: behind the shield, slow. The charge asks for a dodge or a parry.
#[rustfmt::skip]
pub const WARDEN_SHIELD_SWINGS: [Swing; 2] = [
    Swing { variant: 3, contact: 1.15, recovery: 1.4, damage: 0.22, reach: 3.0, half_arc: 0.8, lunge: 7.0, knocks: true, ..SWING },
    Swing { variant: 0, contact: 1.2, recovery: 1.25, damage: 0.22, reach: 3.7, half_arc: 0.6, ..SWING },
];
/// Phase two: wide blows with long recoveries that leave the core open to the pistols.
#[rustfmt::skip]
pub const WARDEN_CORE_SWINGS: [Swing; 3] = [
    Swing { variant: 1, contact: 1.0, recovery: 1.5, damage: 0.18, reach: 3.7, half_arc: 1.6, ..SWING },
    Swing { variant: 2, contact: 1.25, recovery: 1.7, damage: 0.26, reach: 3.7, half_arc: PI, lunge: 7.0, knocks: true, ..SWING },
    Swing { variant: 0, contact: 1.05, recovery: 1.3, damage: 0.2, reach: 3.7, half_arc: 0.6, ..SWING },
];
/// Phase three: strings to be parried one by one, and a slam that only a dodge answers.
#[rustfmt::skip]
pub const WARDEN_STRING: [Swing; 3] = [
    Swing { variant: 1, contact: 0.85, recovery: 0.28, damage: 0.15, reach: 3.6, half_arc: 1.5, lunge: 3.0, chain: true, ..SWING },
    Swing { variant: 0, contact: 0.62, recovery: 0.28, damage: 0.15, reach: 3.6, half_arc: 0.8, lunge: 2.2, chain: true, ..SWING },
    Swing { variant: 1, contact: 0.72, recovery: 1.35, damage: 0.2, reach: 3.7, half_arc: 1.6, lunge: 2.6, ..SWING },
];
/// The circular slam has to be dodged. Give the player 120 ms more to
/// recognise the red flash without changing the wind-up or the recovery.
#[rustfmt::skip]
pub const WARDEN_SLAM: Swing =
    Swing { variant: 2, contact: 1.2, warning: 0.44, recovery: 1.7, damage: 0.32, reach: 4.4, half_arc: PI, lunge: 7.0, unblockable: true, knocks: true, ..SWING };

pub const TROOPER_HEALTH: f32 = 62.0;
pub const TROOPER_WALK: f32 = 1.4;
pub const TROOPER_RUN: f32 = 4.2;
pub const TROOPER_STAGGER_TIME: f32 = 2.2;
/// Pulled in by the beam: off balance for a moment, half way to a broken guard. The rest is work
/// for the sword.
pub const TROOPER_DRAGGED: f32 = 0.8;
pub const TROOPER_DRAGGED_STAGGER: f32 = 0.5;
/// Rifle up, barrel glowing, before the first round.
pub const TROOPER_WINDUP: f32 = 0.75;
pub const TROOPER_BURST: u8 = 3;
pub const TROOPER_BURST_GAP: f32 = 0.13;
pub const TROOPER_LOWER: f32 = 0.45;
/// Seconds between bursts, `[min, max]`.
pub const TROOPER_PATIENCE: [f32; 2] = [1.3, 2.4];
pub const TROOPER_RANGE: f32 = 26.0;
pub const TROOPER_SPREAD: f32 = 0.022;
#[rustfmt::skip]
pub const TROOPER_BATON: Swing =
    Swing { variant: 4, contact: 0.72, recovery: 0.75, damage: 0.1, reach: 1.9, half_arc: 0.9, lunge: 1.4, ..SWING };

pub const BRAWLER_HEALTH: f32 = 48.0;
pub const BRAWLER_RUN: f32 = 5.2;
/// Seconds between his attacks, `[min, max]`.
pub const BRAWLER_PATIENCE: [f32; 2] = [0.8, 1.7];
/// Radians per second. She needs a quarter of a second to be behind him, he three times that to
/// have her in front again.
pub const BRAWLER_TURN: f32 = 4.5;
/// He starts a blow from no farther than this.
pub const BRAWLER_REACH: f32 = 3.4;
/// Around her: those who may strike, and those who wait for a place among them.
/// A leap needs a gap of [`LEAP_FROM`]: closer than this the crowd would leave her no room to dance.
pub const INNER_RING: f32 = 3.0;
pub const INNER_PLACES: usize = 4;
pub const OUTER_RING: [f32; 2] = [4.2, 5.5];
pub const OUTER_PLACES: usize = 8;
/// Two blows of a group never land closer together than this.
pub const CONTACT_SPACING: f32 = 0.45;
/// A blow from out of the picture is announced this long before it lands.
pub const BREATH_LEAD: f32 = 0.77;
/// She passed him, and for this long he does not know where she is.
pub const LOST_TIME: f32 = 0.45;
/// From this many links on they respect her: they step back and wait longer, for a while after
/// each new one.
pub const WARY_LINKS: u32 = 8;
pub const WARY_STEP: f32 = 0.8;
pub const WARY_REST: f32 = 0.4;
pub const WARY_TIME: f32 = 2.5;
/// Breath between one group of the arena and the next.
pub const WAVE_REST: f32 = 1.3;
/// This long before it lands, a plain cut no longer stops a soldier's blow.
pub const COMMITTED: f32 = 0.62;
/// Their patience runs out this many times faster while she is cutting somebody else.
pub const EAGER: f32 = 2.5;
#[rustfmt::skip]
pub const BRAWLER_SWINGS: [Swing; 3] = [
    Swing { variant: 4, contact: 0.85, recovery: 0.8, damage: 0.13, reach: 1.9, half_arc: 0.9, lunge: 1.8, ..SWING },
    Swing { variant: 4, contact: 0.95, recovery: 0.85, damage: 0.15, reach: 1.9, half_arc: 0.9, lunge: 2.0, ..SWING },
    Swing { variant: 4, contact: 1.05, recovery: 0.95, damage: 0.17, reach: 2.0, half_arc: 0.9, lunge: 2.4, ..SWING },
];
/// Without his rifle.
#[rustfmt::skip]
pub const BRAWLER_FIST: Swing =
    Swing { variant: 4, contact: 0.85, recovery: 0.85, damage: 0.10, reach: 1.7, half_arc: 0.8, lunge: 2.0, ..SWING };

pub const DRONE_HEALTH: f32 = 90.0;
pub const DRONE_SPEED: f32 = 4.6;
/// Height over Silver and distance it likes to keep.
pub const DRONE_HEIGHT: f32 = 3.1;
pub const DRONE_DISTANCE: f32 = 8.5;
pub const DRONE_WINDUP: f32 = 0.85;
pub const DRONE_PATIENCE: [f32; 2] = [1.6, 2.8];
/// Knocked out of balance: hangs low, within reach of the sword.
pub const DRONE_STUN_TIME: f32 = 2.4;

pub const BULLET_SPEED: f32 = 34.0;
pub const BULLET_DAMAGE: f32 = 0.09;
/// A drone fires a single, heavier bolt.
pub const BOLT_DAMAGE: f32 = 0.12;
/// Bullets sent back by a parry.
pub const REFLECTED_DAMAGE: f32 = 26.0;
pub const REFLECTED_STAGGER: f32 = 0.6;
pub const REFLECTED_SPEED: f32 = 60.0;

// --- Stealth ------------------------------------------------------------------------------------

pub const SIGHT_RANGE: f32 = 32.0;
pub const SIGHT_HALF_ANGLE: f32 = 1.15;
/// Out of the corner of the eye, only when close.
pub const PERIPHERAL_HALF_ANGLE: f32 = FRAC_PI_2 * 1.15;
pub const PERIPHERAL_RANGE: f32 = 6.0;
/// The same for a patrol the story keeps out of somebody else's fight.
pub const DISTRACTED_SIGHT: f32 = 4.0;
/// Seconds of plain sight to be recognised right in front and at the limit of sight.
pub const SEEN_NEAR: f32 = 0.4;
pub const SEEN_FAR: f32 = 3.2;
pub const CROUCH_VISIBILITY: f32 = 0.55;
/// Inside tall grass she is invisible beyond this distance.
pub const GRASS_SIGHT: f32 = 2.2;
/// Awareness lost per second after a moment without a clue.
pub const FORGET: f32 = 0.16;
pub const FORGET_DELAY: f32 = 1.2;
/// Awareness from which an enemy goes to look.
pub const SUSPICION: f32 = 0.4;
/// Seconds an alerted trooper needs to warn the others.
pub const CALL_DELAY: f32 = 0.22;
pub const CALL_RANGE: f32 = 17.0;
/// Enemies that lost her for this long give up.
pub const LOSE_TIME: f32 = 9.0;
