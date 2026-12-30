//! Every sound effect: what it is called, how it behaves in the mix, and the bank that holds the
//! rendered variants.

mod ambience;
mod combat;
mod interface;
mod movement;
mod recipe;
mod silver;
mod world;

use std::sync::OnceLock;

use rayon::prelude::*;

use crate::clip::Clip;
use crate::physical::Bodies;
use recipe::{Fx, Vary};

/// Where a sound lives in the mix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    /// Heard from its place in the world; slows down with time and is muffled under water.
    World,
    /// Belongs to the player's head: unaffected by slow motion and water.
    Mind,
    /// One performer at natural pitch, with a separate trim within Effects.
    Voice,
    /// Menus.
    Interface,
}

enum Source {
    Synth(fn(&mut Vary) -> Fx),
    Takes(&'static [&'static [u8]]),
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub variants: u8,
    /// Loudest 50 ms in dB below full scale at default volumes, frequency weighted.
    pub level: f32,
    /// Higher survives when voices run out.
    pub priority: u8,
    /// Simultaneous instances allowed.
    pub max: u8,
    /// Distance in metres up to which the sound is at full level.
    pub reach: f32,
    /// How much of it excites the room.
    pub send: f32,
    pub bus: Bus,
    /// Held until released, instead of ending by itself.
    pub looped: bool,
}

macro_rules! effects {
    ($($(#[$doc:meta])* $name:ident($variants:expr, $level:expr, $priority:expr, $max:expr, $reach:expr, $send:expr $(, $flag:ident)*) = $recipe:path;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u16)]
        pub enum Sfx { $($(#[$doc])* $name),* }

        impl Sfx {
            pub const ALL: &'static [Sfx] = &[$(Sfx::$name),*];

            pub const fn spec(self) -> Spec {
                match self {
                    $(Sfx::$name => {
                        #[allow(unused_mut)]
                        let mut spec = Spec {
                            variants: $variants,
                            level: $level,
                            priority: $priority,
                            max: $max,
                            reach: $reach,
                            send: $send,
                            bus: Bus::World,
                            looped: false,
                        };
                        $(effects!(@$flag spec);)*
                        spec
                    })*
                }
            }

            fn source(self) -> Source {
                match self { $(Sfx::$name => effects!(@source $recipe $(, $flag)*)),* }
            }
        }
    };
    (@looped $spec:ident) => { $spec.looped = true };
    (@mind $spec:ident) => { $spec.bus = Bus::Mind };
    (@voice $spec:ident) => { $spec.bus = Bus::Voice };
    (@interface $spec:ident) => { $spec.bus = Bus::Interface };
    (@source $recipe:path, voice) => { Source::Takes($recipe) };
    (@source $recipe:path $(, $flag:ident)*) => { Source::Synth($recipe) };
}

// name(variants, level, priority, max voices, reach, reverb send, flags) = recipe;
effects! {
    // --- Movement ---
    HeelStone(6, -33.0, 2, 6, 6.0, 0.30) = movement::heel_stone;
    HeelGrass(6, -36.0, 2, 6, 6.0, 0.05) = movement::heel_grass;
    HeelDirt(6, -34.5, 2, 6, 6.0, 0.12) = movement::heel_dirt;
    HeelWater(6, -32.0, 2, 6, 6.0, 0.20) = movement::heel_water;
    HeelMetal(5, -33.0, 2, 6, 6.0, 0.28) = movement::heel_metal;
    HeelCrystal(5, -34.0, 2, 6, 6.0, 0.45) = movement::heel_crystal;
    SoleStone(6, -38.0, 2, 6, 6.0, 0.25) = movement::sole_stone;
    SoleGrass(6, -37.0, 2, 6, 6.0, 0.04) = movement::sole_grass;
    SoleDirt(6, -37.0, 2, 6, 6.0, 0.10) = movement::sole_dirt;
    SoleWater(6, -35.0, 2, 6, 6.0, 0.20) = movement::sole_water;
    SoleMetal(5, -38.0, 2, 6, 6.0, 0.25) = movement::sole_metal;
    SoleCrystal(5, -38.0, 2, 6, 6.0, 0.45) = movement::sole_crystal;
    Sabaton(6, -34.5, 1, 4, 5.0, 0.20) = movement::sabaton;
    ColossusStep(5, -24.0, 4, 4, 11.0, 0.30) = movement::colossus_step;
    Cloth(5, -42.0, 1, 3, 5.0, 0.05) = movement::cloth;
    Gear(5, -42.0, 1, 3, 5.0, 0.15) = movement::gear;
    Jump(3, -33.0, 3, 2, 6.0, 0.15) = movement::jump;
    LandSoft(3, -30.0, 3, 2, 6.0, 0.25) = movement::land_soft;
    LandHard(3, -23.0, 4, 2, 8.0, 0.35) = movement::land_hard;
    SlideStart(2, -28.0, 3, 2, 6.0, 0.20) = movement::slide_start;
    SlideEnd(2, -33.0, 3, 1, 6.0, 0.20) = movement::slide_end;
    WallRun(3, -35.0, 3, 1, 6.0, 0.30) = movement::wall_run;
    LedgeGrab(3, -28.0, 3, 2, 6.0, 0.30) = movement::ledge_grab;
    Climb(3, -33.0, 3, 2, 6.0, 0.20) = movement::climb;
    GrappleFire(3, -22.0, 5, 2, 9.0, 0.35) = movement::grapple_fire;
    GrappleAttach(3, -21.0, 5, 2, 14.0, 0.55) = movement::grapple_attach;
    GrappleHum(1, -31.0, 4, 1, 8.0, 0.15, looped) = ambience::grapple_hum;
    GrappleRelease(2, -25.0, 4, 2, 9.0, 0.35) = movement::grapple_release;
    SplashSmall(3, -27.0, 4, 3, 7.0, 0.30) = movement::splash_small;
    SplashBig(3, -19.0, 5, 2, 10.0, 0.40) = movement::splash_big;
    WaterExit(3, -27.0, 4, 2, 7.0, 0.25) = movement::water_exit;
    Submerge(2, -21.0, 5, 1, 9.0, 0.10, mind) = movement::submerge;
    Emerge(2, -23.0, 5, 1, 9.0, 0.25, mind) = movement::emerge;
    SwimStroke(4, -30.0, 3, 2, 6.0, 0.20) = movement::swim_stroke;
    Grass(5, -38.0, 1, 3, 5.0, 0.03) = movement::grass;

    // --- Combat ---
    SwordDraw(2, -24.0, 5, 1, 7.0, 0.45) = combat::sword_draw;
    SwingFirst(4, -24.0, 5, 3, 7.0, 0.16) = combat::swing_first;
    SwingSecond(4, -23.5, 5, 3, 7.0, 0.16) = combat::swing_second;
    SwingThird(4, -23.0, 5, 3, 7.0, 0.18) = combat::swing_third;
    SwingLast(3, -20.5, 6, 2, 8.0, 0.25) = combat::swing_last;
    SwingHeavy(3, -20.0, 6, 2, 8.0, 0.28) = combat::swing_heavy;
    HitStone(4, -18.0, 7, 4, 9.0, 0.30) = combat::hit_stone;
    HitMetal(4, -18.0, 7, 4, 9.0, 0.35) = combat::hit_metal;
    HitCrystal(4, -18.5, 7, 4, 9.0, 0.45) = combat::hit_crystal;
    HitBody(4, -19.0, 7, 4, 9.0, 0.18) = combat::hit_body;
    HitWeight(3, -17.0, 7, 2, 10.0, 0.30) = combat::hit_weight;
    PistolDraw(2, -29.0, 4, 1, 6.0, 0.20) = combat::pistol_draw;
    PistolRight(4, -18.5, 6, 4, 9.0, 0.38) = combat::pistol_right;
    PistolLeft(4, -18.5, 6, 4, 9.0, 0.38) = combat::pistol_left;
    RifleShot(4, -19.0, 6, 5, 10.0, 0.40) = combat::rifle_shot;
    ImpactStone(4, -28.0, 3, 4, 7.0, 0.30) = combat::impact_stone;
    ImpactMetal(4, -27.0, 3, 4, 7.0, 0.35) = combat::impact_metal;
    ImpactCrystal(3, -27.0, 3, 4, 7.0, 0.50) = combat::impact_crystal;
    ImpactSoft(3, -30.0, 3, 4, 7.0, 0.08) = combat::impact_soft;
    ImpactWater(3, -28.0, 3, 4, 7.0, 0.20) = combat::impact_water;
    /// The parry cue. Always the same pitch and shape, because the player learns its timing.
    Telegraph(1, -20.0, 9, 3, 14.0, 0.18) = combat::telegraph;
    TelegraphDanger(1, -18.5, 9, 2, 14.0, 0.18) = combat::telegraph_danger;
    Parry(4, -18.0, 8, 2, 10.0, 0.40) = combat::parry;
    ParryPerfect(3, -14.5, 10, 2, 14.0, 0.45) = combat::parry_perfect;
    /// Tuned to D6 so that a chain of perfect parries can climb the theme.
    ParryRing(1, -18.5, 10, 3, 14.0, 0.85, mind) = combat::parry_ring;
    Dodge(4, -27.0, 5, 2, 6.0, 0.14) = combat::dodge;
    DodgePerfect(2, -18.0, 9, 1, 14.0, 0.50, mind) = combat::dodge_perfect;
    Hurt(4, -18.5, 8, 2, 10.0, 0.15) = combat::hurt;
    Down(1, -16.0, 10, 1, 14.0, 0.50, mind) = combat::down;
    Respawn(1, -21.0, 8, 1, 14.0, 0.60, mind) = combat::respawn;
    Heal(2, -23.0, 7, 1, 9.0, 0.45, mind) = combat::heal;
    Alert(2, -22.5, 7, 2, 12.0, 0.30) = combat::alert;
    Stagger(3, -20.0, 7, 3, 10.0, 0.30) = combat::stagger;
    DeathStone(3, -18.0, 7, 3, 12.0, 0.40) = combat::death_stone;
    DeathWarden(1, -13.5, 10, 1, 25.0, 0.50) = combat::death_warden;
    DeathTrooper(3, -22.0, 6, 3, 10.0, 0.25) = combat::death_trooper;
    DeathDrone(3, -17.5, 7, 3, 12.0, 0.40) = combat::death_drone;
    ShieldTorn(1, -14.5, 9, 1, 16.0, 0.45) = combat::shield_torn;
    Takedown(2, -23.0, 7, 1, 8.0, 0.12) = combat::takedown;

    // --- World and story ---
    PodOpen(1, -20.0, 8, 1, 12.0, 0.45) = world::pod_open;
    AltarRelease(1, -19.0, 8, 1, 12.0, 0.60) = world::altar_release;
    GateGrind(1, -18.0, 8, 1, 16.0, 0.35) = world::gate_grind;
    GateThud(2, -14.0, 9, 1, 20.0, 0.60) = world::gate_thud;
    StatueAwaken(2, -18.0, 8, 2, 14.0, 0.45) = world::statue_awaken;
    BarrierUp(1, -20.0, 7, 1, 14.0, 0.40) = world::barrier_up;
    BarrierDown(1, -20.0, 7, 1, 14.0, 0.50) = world::barrier_down;
    Mechanism(3, -25.0, 5, 2, 10.0, 0.40) = world::mechanism;
    CoreSurge(1, -18.0, 7, 1, 18.0, 0.45) = world::core_surge;
    ChargeBeep(1, -23.0, 8, 2, 14.0, 0.25) = world::charge_beep;
    ChargeBlast(2, -10.5, 10, 3, 28.0, 0.55) = world::charge_blast;
    CollapseSmall(3, -22.0, 6, 3, 9.0, 0.35) = world::collapse_small;
    CollapseBig(3, -14.0, 9, 3, 24.0, 0.45) = world::collapse_big;
    Quake(1, -26.0, 8, 2, 30.0, 0.10, looped) = ambience::quake;
    Vial(2, -26.0, 6, 1, 8.0, 0.40) = world::vial;
    RelicGlow(1, -24.0, 7, 1, 10.0, 0.80) = world::relic_glow;
    EchoFulfilled(3, -23.0, 7, 2, 14.0, 0.75) = world::echo_fulfilled;
    /// Colour of a voice about to be read: breath, whisper or radio.
    VoiceSilver(3, -41.0, 6, 1, 8.0, 0.10, mind) = world::voice_silver;
    VoiceEcho(3, -29.0, 6, 1, 10.0, 0.90, mind) = world::voice_echo;
    VoiceSoren(2, -32.0, 6, 1, 10.0, 0.15, mind) = world::voice_soren;
    VoiceTrooper(3, -31.0, 6, 1, 10.0, 0.12, mind) = world::voice_trooper;
    Heartbeat(2, -22.0, 9, 2, 10.0, 0.0, mind) = world::heartbeat;
    Drip(4, -40.0, 0, 3, 6.0, 0.95) = world::drip;
    Creak(3, -36.0, 0, 1, 9.0, 0.80) = world::creak;
    Bird(5, -40.0, 0, 2, 10.0, 0.25) = world::bird;

    // --- Interface ---
    UiMove(3, -34.0, 6, 2, 1.0, 0.0, interface) = interface::step;
    UiAccept(1, -27.0, 8, 2, 1.0, 0.0, interface) = interface::accept;
    UiBack(1, -29.0, 8, 2, 1.0, 0.0, interface) = interface::back;
    UiToggle(2, -30.0, 7, 2, 1.0, 0.0, interface) = interface::toggle;
    UiSlider(3, -36.0, 5, 2, 1.0, 0.0, interface) = interface::slider;
    UiStart(1, -19.0, 10, 1, 1.0, 0.0, interface) = interface::start;

    // --- Fighting several. At the end, because every sound takes its chance from its place here ---
    LeapWind(4, -25.0, 5, 2, 7.0, 0.22) = combat::leap_wind;
    /// Felt more than heard, and never mistaken for the glint that follows it.
    Behind(3, -23.0, 8, 2, 14.0, 0.10) = combat::behind;
    Grip(3, -25.0, 6, 2, 7.0, 0.12) = combat::grip;
    Hurl(3, -21.0, 6, 2, 8.0, 0.25) = combat::hurl;

    // --- Silver, ordered by priority when several actions coincide ---
    SilverBreath(silver::BREATH.len() as u8, -30.0, 4, 1, 1.0, 0.10, voice) = silver::BREATH;
    SilverEffort(silver::EFFORT.len() as u8, -25.0, 5, 1, 1.0, 0.16, voice) = silver::EFFORT;
    SilverGasp(silver::GASP.len() as u8, -25.0, 6, 1, 1.0, 0.12, voice) = silver::GASP;
    SilverCry(silver::CRY.len() as u8, -20.5, 7, 1, 1.0, 0.22, voice) = silver::CRY;
    SilverHurt(silver::HURT.len() as u8, -20.0, 8, 1, 1.0, 0.18, voice) = silver::HURT;
}

/// Endless beds, mixed by hand instead of through the voice pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Ambience {
    Wind,
    Underwater,
    /// Submarine drone in the key of the score; belongs to the music volume.
    Abyss,
    Waterfall,
    Core,
}

impl Ambience {
    pub const ALL: [Ambience; 5] = [
        Ambience::Wind,
        Ambience::Underwater,
        Ambience::Abyss,
        Ambience::Waterfall,
        Ambience::Core,
    ];
}

/// Rendered variants of every effect. Like the score, slots are filled in the background and read
/// by the audio thread; a sound asked for before it exists is skipped.
pub struct SfxBank {
    /// Rate the clips are rendered at.
    pub rate: u32,
    jobs: Vec<(Sfx, u8)>,
    /// Index of the first variant of every effect in `jobs` and `clips`.
    first: Vec<usize>,
    clips: Vec<OnceLock<Clip>>,
    ambience: [OnceLock<Clip>; Ambience::ALL.len()],
    /// Resonances for the impacts that are computed live. They fill a gap in some of the clips, so
    /// both are kept together. The rate is the one of the device, not the one of the clips.
    bodies: OnceLock<Bodies>,
    live_rate: u32,
}

impl SfxBank {
    pub fn new(rate: u32, live_rate: u32) -> Self {
        let mut first = Vec::with_capacity(Sfx::ALL.len());
        let mut jobs = Vec::new();
        for &sfx in Sfx::ALL {
            first.push(jobs.len());
            jobs.extend((0..sfx.spec().variants).map(|variant| (sfx, variant)));
        }
        let clips = jobs.iter().map(|_| OnceLock::new()).collect();
        Self {
            rate,
            jobs,
            first,
            clips,
            ambience: Default::default(),
            bodies: OnceLock::new(),
            live_rate,
        }
    }

    /// The menu also previews Silver's voice. Make both ready before the score.
    pub fn prepare_interface(&self) {
        self.prepare_where(
            |sfx| matches!(sfx.spec().bus, Bus::Interface | Bus::Voice),
            &|| false,
        );
    }

    /// Renders whatever is missing on the current rayon pool, until `stop` says otherwise.
    pub fn prepare_all(&self, stop: &(impl Fn() -> bool + Sync)) {
        self.bodies.get_or_init(|| Bodies::new(self.live_rate));
        rayon::join(
            || self.prepare_where(|_| true, stop),
            || {
                Ambience::ALL
                    .par_iter()
                    .with_max_len(1)
                    .filter(|_| !stop())
                    .for_each(|&bed| {
                        self.ambience[bed as usize]
                            .get_or_init(|| ambience::render(bed, self.rate));
                    });
            },
        );
    }

    fn prepare_where(
        &self,
        wanted: impl Fn(Sfx) -> bool + Sync,
        stop: &(impl Fn() -> bool + Sync),
    ) {
        let jobs = self.jobs.par_iter().zip(&self.clips).with_max_len(1);
        jobs.filter(|((sfx, _), _)| wanted(*sfx) && !stop())
            .for_each(|(&(sfx, variant), slot)| {
                slot.get_or_init(|| render_variant(sfx, variant, self.rate));
            });
    }

    pub fn clip(&self, sfx: Sfx, variant: u8) -> Option<&Clip> {
        let variant = variant.min(sfx.spec().variants - 1);
        self.clips[self.first[sfx as usize] + variant as usize].get()
    }

    /// Whether every effect has been rendered.
    pub fn complete(&self) -> bool {
        self.bodies().is_some() && self.clips.iter().all(|clip| clip.get().is_some())
    }

    pub(crate) fn bodies(&self) -> Option<&Bodies> {
        self.bodies.get()
    }

    pub fn ambience(&self, bed: Ambience) -> Option<&Clip> {
        self.ambience[bed as usize].get()
    }

    pub fn bytes(&self) -> usize {
        self.clips
            .iter()
            .chain(&self.ambience)
            .filter_map(OnceLock::get)
            .map(Clip::bytes)
            .sum()
    }
}

fn render_variant(sfx: Sfx, variant: u8, rate: u32) -> Clip {
    let spec = sfx.spec();
    let mut vary = Vary::new(sfx as u32, variant as u32);
    let (mut samples, tonal) = match sfx.source() {
        Source::Synth(recipe) => {
            let fx = recipe(&mut vary);
            let tonal = fx.tonal;
            (fx.render(rate, &mut vary), tonal)
        }
        Source::Takes(takes) => (silver::samples(takes[variant as usize], rate), false),
    };
    if spec.looped {
        ambience::close_loop(&mut samples, rate, tonal);
        let gain = db(spec.level) / average_level(&samples, rate);
        return Clip::mono(&samples, gain, true);
    }
    finish(&mut samples, rate);
    let gain = db(spec.level) / peak_level(&samples, rate);
    Clip::mono(&samples, gain, false)
}

pub(crate) fn db(level: f32) -> f32 {
    10f32.powf(level / 20.0)
}

/// Drops the inaudible end of a one-shot and rounds off both edges.
fn finish(samples: &mut Vec<f32>, rate: u32) {
    let peak = samples.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let audible = samples
        .iter()
        .rposition(|x| x.abs() > peak * 0.002)
        .unwrap_or(0);
    let release = ((rate as f32 * 0.08) as usize).min(audible / 4 + 1);
    samples.truncate((audible + release).min(samples.len()));
    let len = samples.len();
    let release = release.min(len);
    for (i, x) in samples[len - release..].iter_mut().enumerate() {
        *x *= 1.0 - (i + 1) as f32 / release as f32;
    }
    // A handful of frames keeps the snap of a transient without starting on a step.
    let attack = (rate as f32 * 0.0004) as usize;
    for (i, x) in samples.iter_mut().take(attack).enumerate() {
        *x *= i as f32 / attack as f32;
    }
}

/// Ears hear lows softer and the presence range louder; this weights samples accordingly.
fn weighted(samples: &[f32], rate: u32) -> impl Iterator<Item = f32> + '_ {
    let low = crate::dsp::pole(90.0, rate as f32);
    let high = crate::dsp::pole(1_500.0, rate as f32);
    let (mut bass, mut body) = (0.0, 0.0);
    samples.iter().map(move |&x| {
        bass += (x - bass) * low;
        let y = x - bass;
        body += (y - body) * high;
        body + (y - body) * 1.6
    })
}

/// RMS of the loudest 50 ms.
pub fn peak_level(samples: &[f32], rate: u32) -> f32 {
    let window = (rate as usize / 20).max(1);
    let squares: Vec<f64> = weighted(samples, rate)
        .map(|x| (x as f64).powi(2))
        .collect();
    let mut sum = 0.0f64;
    let mut loudest = 0.0f64;
    for i in 0..squares.len() {
        sum += squares[i];
        if i >= window {
            sum -= squares[i - window];
        }
        loudest = loudest.max(sum);
    }
    ((loudest / window as f64).sqrt() as f32).max(1e-5)
}

/// RMS over the whole length, for loops.
pub fn average_level(samples: &[f32], rate: u32) -> f32 {
    let sum: f64 = weighted(samples, rate).map(|x| (x as f64).powi(2)).sum();
    ((sum / samples.len().max(1) as f64).sqrt() as f32).max(1e-5)
}
