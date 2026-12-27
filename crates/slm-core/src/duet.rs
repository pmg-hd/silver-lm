//! Moves two bodies make together: a counter, a throw.
//!
//! A duet is written by hand in `assets/anims/duets/<id>.ron` and read once. The simulation takes
//! from it where both bodies stand ([`Duet::root`], [`Duet::place`]) and when things happen
//! ([`Duet::mark`]); the animation takes their poses ([`Duet::posture`]) and which hand is where
//! ([`Duet::contacts`]). Both read the same clock, the one of Silver, so they cannot drift apart.
//!
//! The pair frame has its origin at the anchor and -Z towards the partner. Turning that frame while
//! the duet runs turns both bodies as one: that is how a throw ends in the direction of the aim.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use anyhow::{Context, Result, ensure};
use glam::{Quat, Vec3};
use serde::Deserialize;

use crate::math::smoothstep;
use crate::view::Side;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum DuetId {
    /// A blow from behind: she turns under it and answers.
    CounterBack,
    /// He is carried round her by his own rush and let go.
    ThrowWhirl,
    /// The same towards the other side, from the same file. A counter has no mirror: the sword is
    /// in the right hand.
    ThrowWhirlMirrored,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum DuetRole {
    /// Silver. The clock is hers.
    Lead,
    Partner,
}

/// Moments the simulation waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum Mark {
    /// The blow that is being countered lands.
    Contact,
    /// Her blade answers.
    Answer,
    /// Her hand closes around him: from here on he is part of the duet.
    Grip,
    /// She has stepped past him.
    Past,
    /// His feet leave the floor.
    Lift,
    /// She lets go of him.
    Release,
    /// Any other move may take over.
    Free,
}

impl DuetId {
    pub const ALL: [DuetId; 3] = [
        DuetId::CounterBack,
        DuetId::ThrowWhirl,
        DuetId::ThrowWhirlMirrored,
    ];

    /// File, and the same text compiled into the program.
    fn source(self) -> (&'static str, &'static str) {
        match self {
            Self::CounterBack => (
                "anims/duets/counter_back.ron",
                include_str!("../../../assets/anims/duets/counter_back.ron"),
            ),
            Self::ThrowWhirl | Self::ThrowWhirlMirrored => (
                "anims/duets/throw_whirl.ron",
                include_str!("../../../assets/anims/duets/throw_whirl.ron"),
            ),
        }
    }

    /// The name the file carries.
    fn written_as(self) -> Self {
        match self {
            Self::ThrowWhirlMirrored => Self::ThrowWhirl,
            other => other,
        }
    }

    /// Marks its move cannot do without, in order.
    pub fn marks(self) -> &'static [Mark] {
        match self {
            Self::CounterBack => &[Mark::Contact, Mark::Answer, Mark::Free],
            Self::ThrowWhirl | Self::ThrowWhirlMirrored => &[
                Mark::Grip,
                Mark::Past,
                Mark::Lift,
                Mark::Release,
                Mark::Free,
            ],
        }
    }
}

/// The duet of an id. A file that is missing or broken costs the changes in it, never the move.
pub fn duet(id: DuetId) -> &'static Duet {
    static DUETS: [OnceLock<Duet>; DuetId::ALL.len()] = [const { OnceLock::new() }; _];
    DUETS[id as usize].get_or_init(|| {
        let (file, embedded) = id.source();
        let read = crate::assets::read_text(file).and_then(|text| Duet::parse(id, &text));
        read.unwrap_or_else(|e| {
            log::warn!("{file}: {e:#}; using the one compiled into the program");
            Duet::parse(id, embedded).expect("a test reads every duet")
        })
    })
}

// --- The file -----------------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Script {
    id: DuetId,
    length: f32,
    marks: Vec<(Mark, f32)>,
    lead: PartScript,
    partner: PartScript,
    #[serde(default)]
    contacts: Vec<Contact>,
    #[serde(default)]
    plants: Vec<Plant>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PartScript {
    /// Seconds, feet and heading in the pair frame. It is still moving at the last one.
    root: Vec<(f32, Vec3, f32)>,
    keys: Vec<Key>,
}

/// Whatever a key does not mention passes through it untouched.
///
/// Turns are `(pitch, yaw, roll)` in radians, positive back, left and to her left; they are never
/// wrapped, so a somersault is a pitch of -6.283. Every part is written relative to the one that
/// carries it: the chest to the hips, head and arms to the chest, a leg in the air to the hips.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Key {
    at: f32,
    ease: Ease,
    /// Where the hips are, away from where they rest, in leg lengths. In the air the same for the
    /// centre of mass, which is what flies along a parabola there.
    hips: Option<Vec3>,
    /// Turn of the hips, and the whole body with them.
    turn: Option<Vec3>,
    chest: Option<Vec3>,
    head: Option<Vec3>,
    arm_l: ArmKey,
    arm_r: ArmKey,
    step_l: Option<StepKey>,
    step_r: Option<StepKey>,
    leg_l: Option<LegKey>,
    leg_r: Option<LegKey>,
    /// Angles by joint of the skeleton, on top of everything else.
    joints: BTreeMap<String, Vec3>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum Ease {
    /// Goes through the key without stopping.
    #[default]
    Flow,
    /// Comes to rest in it.
    Rest,
}

/// An arm in the frame of the chest.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct ArmKey {
    /// Shoulder to wrist, in arm lengths.
    at: Option<Vec3>,
    /// Where the elbow points.
    elbow: Option<Vec3>,
    /// Where the palm looks. The fingers continue the forearm.
    palm: Option<Vec3>,
    /// Where whatever the hand holds points. Wins over the palm.
    blade: Option<Vec3>,
    /// 0 open, 1 fist.
    grip: Option<f32>,
}

/// A foot on the floor, or on its way over it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StepKey {
    /// The ball of the foot, from the feet of the body, in leg lengths. Ahead is where the hips
    /// look.
    at: Vec3,
    /// How far the heel is up, turning around the ball, in radians.
    #[serde(default)]
    heel: f32,
    /// How far the toes point outwards, in radians.
    #[serde(default)]
    out: f32,
}

/// A leg in the air, in the frame of the hips.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegKey {
    /// Hip to ankle, in leg lengths.
    at: Vec3,
    /// Where the knee points.
    #[serde(default = "ahead")]
    knee: Vec3,
    /// 0 a flat foot, 1 the toes of a dancer.
    #[serde(default = "pointed")]
    point: f32,
}

fn ahead() -> Vec3 {
    Vec3::NEG_Z
}

fn pointed() -> f32 {
    0.8
}

/// A palm that stays on the other body.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub from: f32,
    pub to: f32,
    pub who: DuetRole,
    pub hand: Side,
    /// Whose joint it holds, which one, and where on it, in metres along the axes of the joint.
    pub on: (DuetRole, String, Vec3),
    /// Where both meet, by second: metres from the feet of `who`; ahead is where the hips look. The
    /// arm that is held goes there; without a path it is wherever its own keys leave it.
    #[serde(default)]
    pub path: Vec<(f32, Vec3)>,
}

/// How long a hand takes to close on what it holds and to leave it.
const CLOSING: f32 = 0.07;
const OPENING: f32 = 0.05;

impl Contact {
    /// 0 free, 1 holding: closes until `from` and opens after `to`.
    pub fn weight(&self, clock: f32) -> f32 {
        smoothstep(self.from - CLOSING, self.from, clock)
            * (1.0 - smoothstep(self.to, self.to + OPENING, clock))
    }

    /// Where both meet at `clock`, if that is written.
    pub fn meeting(&self, clock: f32) -> Option<Vec3> {
        let knots = self
            .path
            .iter()
            .map(|(at, p)| (*at, (*p).into(), Ease::Flow));
        let track = Track::new(knots.collect()).ok()?;
        Some(track.at(clock).into())
    }
}

/// A foot that stays on the floor and carries the turn on its ball.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plant {
    pub from: f32,
    pub to: f32,
    pub who: DuetRole,
    pub foot: Side,
}

// --- The duet -----------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Duet {
    pub id: DuetId,
    /// Seconds until nothing of it is left.
    pub length: f32,
    marks: Vec<(Mark, f32)>,
    lead: Part,
    partner: Part,
    contacts: Vec<Contact>,
    plants: Vec<Plant>,
}

#[derive(Clone, Debug)]
struct Part {
    /// `[x, y, z, yaw]`.
    root: Track<4>,
    score: Score,
}

/// Everything one body does, whoever moves it from place to place.
#[derive(Clone, Debug)]
struct Score {
    hips: Option<Track<3>>,
    turn: Option<Track<3>>,
    chest: Option<Track<3>>,
    head: Option<Track<3>>,
    arms: [ArmScore; 2],
    /// `[x, y, z, heel, out]`.
    steps: [Option<Track<5>>; 2],
    /// `[x, y, z]`, knee and point.
    legs: [Option<Track<7>>; 2],
    /// 0 while the foot belongs to the floor, 1 while it hangs from the hips.
    aloft: [Track<1>; 2],
    joints: Vec<(String, Track<3>)>,
}

#[derive(Clone, Debug)]
struct ArmScore {
    at: Option<Track<3>>,
    elbow: Option<Track<3>>,
    palm: Option<Track<3>>,
    blade: Option<Track<3>>,
    grip: Option<Track<1>>,
}

/// One body at a moment. See [`Key`] for frames and units; pairs are `[left, right]`.
#[derive(Clone, Debug)]
pub struct Posture<'a> {
    pub hips: Vec3,
    pub turn: Vec3,
    pub chest: Vec3,
    pub head: Vec3,
    pub arms: [ArmPosture; 2],
    pub legs: [LegPosture; 2],
    pub joints: Vec<(&'a str, Vec3)>,
}

#[derive(Clone, Copy, Debug)]
pub struct ArmPosture {
    pub at: Vec3,
    pub elbow: Vec3,
    pub palm: Vec3,
    pub blade: Option<Vec3>,
    pub grip: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct LegPosture {
    /// 0 on the floor, 1 hanging from the hips.
    pub aloft: f32,
    /// The ball of the foot over the floor, how far the heel is up and the toes out.
    pub ball: Vec3,
    pub heel: f32,
    pub out: f32,
    /// Hip to ankle, knee and toes in the air.
    pub hang: Vec3,
    pub knee: Vec3,
    pub point: f32,
}

/// The body moves from the hips outwards: chest and arms do what is written a little later. This is
/// what tells a dancer from a mannequin.
const CHEST_LAG: f32 = 0.015;
const ARM_LAG: f32 = 0.030;
/// The blade closes the chain.
const BLADE_LAG: f32 = 0.040;

impl Duet {
    fn parse(id: DuetId, text: &str) -> Result<Self> {
        let mut script: Script = reader().from_str(text)?;
        ensure!(script.id == id.written_as(), "it is {:?}", script.id);
        if id != script.id {
            script.mirror();
        }
        script.check(id)?;
        Ok(Self {
            id,
            length: script.length,
            marks: script.marks,
            lead: Part::new(&script.lead).context("lead")?,
            partner: Part::new(&script.partner).context("partner")?,
            contacts: script.contacts,
            plants: script.plants,
        })
    }

    fn part(&self, role: DuetRole) -> &Part {
        match role {
            DuetRole::Lead => &self.lead,
            DuetRole::Partner => &self.partner,
        }
    }

    /// Feet and heading in the pair frame. The heading of a whole turn is not wrapped.
    pub fn root(&self, role: DuetRole, clock: f32) -> (Vec3, f32) {
        let [x, y, z, yaw] = self.part(role).root.at(clock);
        (Vec3::new(x, y, z), yaw)
    }

    /// The same in the world, for a pair frame at `anchor` that looks along `yaw`.
    pub fn place(&self, role: DuetRole, clock: f32, anchor: Vec3, yaw: f32) -> (Vec3, f32) {
        let (feet, turn) = self.root(role, clock);
        (anchor + Quat::from_rotation_y(yaw) * feet, yaw + turn)
    }

    /// Second of a mark; the end for a mark this duet does not have.
    pub fn mark(&self, mark: Mark) -> f32 {
        let found = self.marks.iter().find(|(m, _)| *m == mark);
        found.map_or(self.length, |(_, at)| *at)
    }

    pub fn posture(&self, role: DuetRole, clock: f32) -> Posture<'_> {
        self.part(role).score.at(clock)
    }

    /// Hands of `role` that hold the other body, close on it or leave it at `clock`.
    pub fn contacts(&self, role: DuetRole, clock: f32) -> impl Iterator<Item = &Contact> {
        self.contacts
            .iter()
            .filter(move |c| c.who == role && c.weight(clock) > 0.0)
    }

    /// Which way the partner is moving at a mark, in the pair frame, and how fast. Letting go of him
    /// at [`Mark::Release`] in any other direction would break his flight in two.
    pub fn departure(&self, mark: Mark) -> Vec3 {
        const H: f32 = 0.01;
        let at = self.mark(mark);
        let feet = |clock| self.root(DuetRole::Partner, clock).0;
        (feet(at) - feet(at - H)) / H
    }

    /// Whether the `[left, right]` foot of `role` stands still at `clock`.
    pub fn planted(&self, role: DuetRole, clock: f32) -> [bool; 2] {
        [Side::Left, Side::Right].map(|foot| {
            self.plants
                .iter()
                .any(|p| p.who == role && p.foot == foot && (p.from..=p.to).contains(&clock))
        })
    }
}

impl Script {
    /// Left and right change places.
    fn mirror(&mut self) {
        let flip = |v: &mut Vec3| v.x = -v.x;
        for part in [&mut self.lead, &mut self.partner] {
            for (_, feet, yaw) in &mut part.root {
                flip(feet);
                *yaw = -*yaw;
            }
            part.keys.iter_mut().for_each(Key::mirror);
        }
        for contact in &mut self.contacts {
            contact.hand = contact.hand.other();
            contact.on.1 = other_side(&contact.on.1);
            flip(&mut contact.on.2);
            contact.path.iter_mut().for_each(|(_, p)| flip(p));
        }
        for plant in &mut self.plants {
            plant.foot = plant.foot.other();
        }
    }

    fn check(&self, id: DuetId) -> Result<()> {
        let length = self.length;
        ensure!(length.is_finite() && length > 0.0, "length {length}");
        let within = |t: f32| (0.0..=length).contains(&t);
        let marks: Vec<Mark> = self.marks.iter().map(|(m, _)| *m).collect();
        ensure!(marks == id.marks(), "marks {marks:?}, not {:?}", id.marks());
        ensure!(
            self.marks.windows(2).all(|w| w[0].1 < w[1].1)
                && self.marks.iter().all(|(_, t)| within(*t)),
            "marks out of order"
        );
        for part in [&self.lead, &self.partner] {
            ensure!(part.root.iter().all(|r| within(r.0)), "a root outside");
            ensure!(part.keys.iter().all(|k| within(k.at)), "a key outside");
        }
        let spans = self.contacts.iter().map(|c| (c.from, c.to));
        for (from, to) in spans.chain(self.plants.iter().map(|p| (p.from, p.to))) {
            ensure!(within(from) && within(to) && from < to, "{from} to {to}");
        }
        ensure!(
            self.contacts.iter().all(|c| c.who != c.on.0),
            "a hand on its own body"
        );
        ensure!(
            self.contacts
                .iter()
                .all(|c| c.path.is_empty() || c.meeting(c.from).is_some()),
            "a path out of order"
        );
        Ok(())
    }
}

impl Key {
    /// Left and right change places.
    fn mirror(&mut self) {
        let flip = |v: &mut Vec3| v.x = -v.x;
        // Pitch stays, yaw and roll change sides.
        let turn = |v: &mut Vec3| *v = Vec3::new(v.x, -v.y, -v.z);
        self.hips.iter_mut().for_each(flip);
        let turns = [&mut self.turn, &mut self.chest, &mut self.head];
        turns.into_iter().flatten().for_each(turn);
        for arm in [&mut self.arm_l, &mut self.arm_r] {
            let ways = [&mut arm.at, &mut arm.elbow, &mut arm.palm, &mut arm.blade];
            ways.into_iter().flatten().for_each(flip);
        }
        for step in [&mut self.step_l, &mut self.step_r].into_iter().flatten() {
            flip(&mut step.at);
        }
        for leg in [&mut self.leg_l, &mut self.leg_r].into_iter().flatten() {
            flip(&mut leg.at);
            flip(&mut leg.knee);
        }
        std::mem::swap(&mut self.arm_l, &mut self.arm_r);
        std::mem::swap(&mut self.step_l, &mut self.step_r);
        std::mem::swap(&mut self.leg_l, &mut self.leg_r);
        self.joints = std::mem::take(&mut self.joints)
            .into_iter()
            .map(|(name, mut angles)| {
                turn(&mut angles);
                (other_side(&name), angles)
            })
            .collect();
    }
}

/// `hand_l` for `hand_r` and the other way round.
fn other_side(name: &str) -> String {
    match name.rsplit_once('_') {
        Some((stem, "l")) => format!("{stem}_r"),
        Some((stem, "r")) => format!("{stem}_l"),
        _ => name.to_owned(),
    }
}

impl Part {
    fn new(script: &PartScript) -> Result<Self> {
        let root = script
            .root
            .iter()
            .map(|(at, p, yaw)| (*at, [p.x, p.y, p.z, *yaw], Ease::Flow));
        Ok(Self {
            root: Track::new(root.collect()).context("root")?,
            score: Score::new(&script.keys)?,
        })
    }
}

impl Score {
    fn new(keys: &[Key]) -> Result<Self> {
        /// The track of whatever some keys mention, or nothing if none does.
        fn track<const N: usize>(
            keys: &[Key],
            what: &str,
            read: impl Fn(&Key) -> Option<[f32; N]>,
        ) -> Result<Option<Track<N>>> {
            let knots: Vec<Knot<N>> = keys
                .iter()
                .filter_map(|key| Some((key.at, read(key)?, key.ease)))
                .collect();
            if knots.is_empty() {
                return Ok(None);
            }
            Track::new(knots).context(what.to_owned()).map(Some)
        }
        let step = |key: &Key, side: usize| [key.step_l, key.step_r][side];
        let leg = |key: &Key, side: usize| [key.leg_l, key.leg_r][side];
        let arm = |side: usize| -> Result<ArmScore> {
            let of = |key: &Key| [key.arm_l, key.arm_r][side];
            Ok(ArmScore {
                at: track(keys, "arm", |k| of(k).at.map(Into::into))?,
                elbow: track(keys, "elbow", |k| of(k).elbow.map(Into::into))?,
                palm: track(keys, "palm", |k| of(k).palm.map(Into::into))?,
                blade: track(keys, "blade", |k| of(k).blade.map(Into::into))?,
                grip: track(keys, "grip", |k| of(k).grip.map(|g| [g]))?,
            })
        };
        let steps = |side: usize| {
            track(keys, "step", |k| {
                let s = step(k, side)?;
                Some([s.at.x, s.at.y, s.at.z, s.heel, s.out])
            })
        };
        let legs = |side: usize| {
            track(keys, "leg", |k| {
                let l = leg(k, side)?;
                let (at, knee) = (l.at, l.knee);
                Some([at.x, at.y, at.z, knee.x, knee.y, knee.z, l.point])
            })
        };
        let aloft = |side: usize| {
            let found = track(keys, "leg", |k| match (step(k, side), leg(k, side)) {
                (None, None) => None,
                (_, leg) => Some([if leg.is_some() { 1.0 } else { 0.0 }]),
            })?;
            anyhow::Ok(found.unwrap_or(Track::constant([0.0])))
        };
        let mut names: Vec<&String> = keys.iter().flat_map(|k| k.joints.keys()).collect();
        names.sort();
        names.dedup();
        let joints = names
            .into_iter()
            .map(|name| {
                let track = track(keys, name, |k| k.joints.get(name).map(|v| (*v).into()))?;
                Ok((name.clone(), track.context("mentioned somewhere")?))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            hips: track(keys, "hips", |k| k.hips.map(Into::into))?,
            turn: track(keys, "turn", |k| k.turn.map(Into::into))?,
            chest: track(keys, "chest", |k| k.chest.map(Into::into))?,
            head: track(keys, "head", |k| k.head.map(Into::into))?,
            arms: [arm(0)?, arm(1)?],
            steps: [steps(0)?, steps(1)?],
            legs: [legs(0)?, legs(1)?],
            aloft: [aloft(0)?, aloft(1)?],
            joints,
        })
    }

    fn at(&self, clock: f32) -> Posture<'_> {
        let vector = |track: &Option<Track<3>>, clock: f32, rest: Vec3| {
            track.as_ref().map_or(rest, |t| t.at(clock).into())
        };
        let outwards = [-1.0, 1.0];
        let arms = std::array::from_fn(|side| {
            let (arm, out) = (&self.arms[side], outwards[side]);
            let clock = clock - ARM_LAG;
            ArmPosture {
                at: vector(&arm.at, clock, Vec3::new(0.25 * out, -0.93, -0.10)),
                elbow: vector(&arm.elbow, clock, Vec3::new(0.6 * out, -0.4, 1.0)),
                palm: vector(&arm.palm, clock, Vec3::new(-out, 0.0, 0.3)),
                blade: arm
                    .blade
                    .as_ref()
                    .map(|t| t.at(clock + ARM_LAG - BLADE_LAG).into()),
                grip: arm.grip.as_ref().map_or(0.0, |t| t.at(clock)[0]),
            }
        });
        let legs = std::array::from_fn(|side| {
            let stand = [0.11 * outwards[side], 0.0, -0.13, 0.0, 0.2];
            let step = self.steps[side].as_ref().map_or(stand, |t| t.at(clock));
            let hang = [0.05 * outwards[side], -0.98, 0.0, 0.0, 0.0, -1.0, 0.8];
            let hang = self.legs[side].as_ref().map_or(hang, |t| t.at(clock));
            LegPosture {
                aloft: self.aloft[side].at(clock)[0],
                ball: Vec3::new(step[0], step[1], step[2]),
                heel: step[3],
                out: step[4],
                hang: Vec3::new(hang[0], hang[1], hang[2]),
                knee: Vec3::new(hang[3], hang[4], hang[5]),
                point: hang[6],
            }
        });
        Posture {
            hips: vector(&self.hips, clock, Vec3::ZERO),
            turn: vector(&self.turn, clock, Vec3::ZERO),
            chest: vector(&self.chest, clock - CHEST_LAG, Vec3::ZERO),
            head: vector(&self.head, clock, Vec3::ZERO),
            arms,
            legs,
            joints: self
                .joints
                .iter()
                .map(|(name, track)| (name.as_str(), track.at(clock).into()))
                .collect(),
        }
    }
}

// --- One body alone -----------------------------------------------------------------------------

/// Moves of one body written the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum SoloId {
    /// A turn in the air on the way to somebody near.
    Spin,
    /// A somersault to somebody far.
    Flip,
    /// Somebody flying out of her hands.
    Thrown,
}

impl SoloId {
    pub const ALL: [SoloId; 3] = [SoloId::Spin, SoloId::Flip, SoloId::Thrown];

    fn source(self) -> (&'static str, &'static str) {
        match self {
            Self::Spin => (
                "anims/solos/spin.ron",
                include_str!("../../../assets/anims/solos/spin.ron"),
            ),
            Self::Flip => (
                "anims/solos/flip.ron",
                include_str!("../../../assets/anims/solos/flip.ron"),
            ),
            Self::Thrown => (
                "anims/solos/thrown.ron",
                include_str!("../../../assets/anims/solos/thrown.ron"),
            ),
        }
    }
}

/// A leap as it was written. The simulation decides how long each part really takes.
#[derive(Clone, Debug)]
pub struct Solo {
    pub length: f32,
    /// Seconds at which she leaves the floor and touches it again, which is when the blade lands.
    pub takeoff: f32,
    pub landing: f32,
    score: Score,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SoloScript {
    id: SoloId,
    length: f32,
    takeoff: f32,
    landing: f32,
    keys: Vec<Key>,
}

impl Solo {
    fn parse(id: SoloId, text: &str) -> Result<Self> {
        let script: SoloScript = reader().from_str(text)?;
        ensure!(script.id == id, "it is {:?}", script.id);
        let (takeoff, landing, length) = (script.takeoff, script.landing, script.length);
        ensure!(
            0.0 <= takeoff && takeoff < landing && landing <= length && length.is_finite(),
            "moments out of order"
        );
        Ok(Self {
            length,
            takeoff,
            landing,
            score: Score::new(&script.keys)?,
        })
    }

    pub fn posture(&self, clock: f32) -> Posture<'_> {
        self.score.at(clock)
    }
}

/// The solo of an id, like [`duet`].
pub fn solo(id: SoloId) -> &'static Solo {
    static SOLOS: [OnceLock<Solo>; SoloId::ALL.len()] = [const { OnceLock::new() }; _];
    SOLOS[id as usize].get_or_init(|| {
        let (file, embedded) = id.source();
        let read = crate::assets::read_text(file).and_then(|text| Solo::parse(id, &text));
        read.unwrap_or_else(|e| {
            log::warn!("{file}: {e:#}; using the one compiled into the program");
            Solo::parse(id, embedded).expect("a test reads every solo")
        })
    })
}

fn reader() -> ron::Options {
    ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
}

// --- Tracks -------------------------------------------------------------------------------------

type Knot<const N: usize> = (f32, [f32; N], Ease);

/// Values over time. Cubic between the knots, never beyond them, and at rest outside.
#[derive(Clone, Debug)]
struct Track<const N: usize> {
    /// Second, value and slope.
    knots: Vec<(f32, [f32; N], [f32; N])>,
}

impl<const N: usize> Track<N> {
    fn constant(value: [f32; N]) -> Self {
        Self {
            knots: vec![(0.0, value, [0.0; N])],
        }
    }

    fn new(knots: Vec<Knot<N>>) -> Result<Self> {
        ensure!(!knots.is_empty(), "nothing in it");
        ensure!(
            knots.windows(2).all(|w| w[0].0 < w[1].0),
            "times out of order"
        );
        ensure!(
            knots.iter().all(|k| k.1.iter().all(|v| v.is_finite())),
            "a value that is no number"
        );
        let slope = |i: usize, axis: usize| {
            if knots[i].2 == Ease::Rest || i == 0 {
                return 0.0;
            }
            let secant = |a: usize| {
                let (from, to) = (&knots[a], &knots[a + 1]);
                (to.1[axis] - from.1[axis]) / (to.0 - from.0)
            };
            if i + 1 == knots.len() {
                // Whoever is let go of is still moving.
                return secant(i - 1);
            }
            let (before, after) = (secant(i - 1), secant(i));
            // A turning point is a rest. Elsewhere the harmonic mean keeps the curve between its
            // knots (Fritsch and Butland).
            if before * after <= 0.0 {
                return 0.0;
            }
            let (short, long) = (knots[i].0 - knots[i - 1].0, knots[i + 1].0 - knots[i].0);
            let (p, q) = (2.0 * long + short, long + 2.0 * short);
            (p + q) / (p / before + q / after)
        };
        let slopes: Vec<[f32; N]> = (0..knots.len())
            .map(|i| std::array::from_fn(|axis| slope(i, axis)))
            .collect();
        Ok(Self {
            knots: knots
                .into_iter()
                .zip(slopes)
                .map(|((at, value, _), slope)| (at, value, slope))
                .collect(),
        })
    }

    fn at(&self, time: f32) -> [f32; N] {
        let next = self.knots.partition_point(|k| k.0 <= time);
        if next == 0 {
            return self.knots[0].1;
        }
        let from = &self.knots[next - 1];
        let Some(to) = self.knots.get(next) else {
            return from.1;
        };
        let span = to.0 - from.0;
        let k = (time - from.0) / span;
        let (k2, k3) = (k * k, k * k * k);
        std::array::from_fn(|i| {
            from.1[i] * (2.0 * k3 - 3.0 * k2 + 1.0)
                + from.2[i] * span * (k3 - 2.0 * k2 + k)
                + to.1[i] * (3.0 * k2 - 2.0 * k3)
                + to.2[i] * span * (k3 - k2)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_duet_can_be_read_from_the_file_and_from_the_program() {
        for id in DuetId::ALL {
            let (file, embedded) = id.source();
            let text = crate::assets::read_text(file).unwrap();
            for text in [text.as_str(), embedded] {
                let duet = Duet::parse(id, text).unwrap_or_else(|e| panic!("{file}: {e:#}"));
                assert_eq!(duet.id, id);
            }
            assert_eq!(duet(id).id, id);
        }
        for id in SoloId::ALL {
            let (file, embedded) = id.source();
            let text = crate::assets::read_text(file).unwrap();
            for text in [text.as_str(), embedded] {
                Solo::parse(id, text).unwrap_or_else(|e| panic!("{file}: {e:#}"));
            }
        }
    }

    #[test]
    fn a_broken_file_is_refused() {
        let (_, text) = DuetId::ThrowWhirl.source();
        for (was, is) in [
            ("ThrowWhirl,", "CounterBack,"),
            ("(Lift, 0.42)", "(Lift, 0.12)"),
            ("(Past, 0.28), ", ""),
            ("length: 1.05", "length: 0.5"),
            ("contacts", "contact"),
        ] {
            assert!(text.contains(was));
            assert!(Duet::parse(DuetId::ThrowWhirl, &text.replacen(was, is, 1)).is_err());
        }
    }

    #[test]
    fn tracks_never_leave_the_room_between_two_knots() {
        let knots = [(0.0, 0.0), (0.1, 1.0), (0.5, 1.1), (0.6, 4.0), (0.9, 3.0)];
        let track = Track::new(knots.map(|(t, v)| (t, [v], Ease::Flow)).to_vec()).unwrap();
        for i in 0..=1000 {
            let time = i as f32 / 1000.0;
            let [value] = track.at(time);
            let pair = knots.windows(2).find(|w| (w[0].0..=w[1].0).contains(&time));
            let (a, b) = pair.map_or((3.0, 3.0), |w| (w[0].1, w[1].1));
            assert!((a.min(b) - 1e-4..=a.max(b) + 1e-4).contains(&value));
        }
        assert_eq!(track.at(-1.0), [0.0]);
    }

    #[test]
    fn a_mirrored_duet_is_the_same_on_the_other_side() {
        let (one, other) = (duet(DuetId::ThrowWhirl), duet(DuetId::ThrowWhirlMirrored));
        for clock in [0.0, 0.3, 0.47, 0.9] {
            for role in [DuetRole::Lead, DuetRole::Partner] {
                let ((p, a), (q, b)) = (one.root(role, clock), other.root(role, clock));
                assert!(p.distance(q * Vec3::new(-1.0, 1.0, 1.0)) < 1e-5 && (a + b).abs() < 1e-5);
            }
            let [left, right] = one.planted(DuetRole::Lead, clock);
            assert_eq!(other.planted(DuetRole::Lead, clock), [right, left]);
        }
        let hands = |d: &Duet| -> Vec<_> {
            let held = d.contacts(DuetRole::Lead, 0.3);
            held.map(|c| (c.hand, c.on.1.clone())).collect()
        };
        assert_eq!(hands(one)[0], (Side::Left, "lowerarm_r".to_owned()));
        assert_eq!(hands(other)[0], (Side::Right, "lowerarm_l".to_owned()));
    }

    /// The pair is one thing: turning its frame changes nothing between the two.
    #[test]
    fn both_bodies_turn_with_the_frame() {
        let duet = duet(DuetId::ThrowWhirl);
        let apart = |anchor: Vec3, yaw: f32| {
            let lead = duet.place(DuetRole::Lead, 0.5, anchor, yaw);
            let partner = duet.place(DuetRole::Partner, 0.5, anchor, yaw);
            (lead.0.distance(partner.0), partner.1 - lead.1)
        };
        let (still, turned) = (
            apart(Vec3::ZERO, 0.0),
            apart(Vec3::new(3.0, 1.0, -8.0), 2.1),
        );
        assert!((still.0 - turned.0).abs() < 1e-4 && (still.1 - turned.1).abs() < 1e-4);
        assert!((0.5..1.6).contains(&still.0), "{still:?}");
    }
}
