//! Snapshots of the simulation and their interpolation into a [`GameView`].

use glam::{Mat4, Vec3};
use slm_core::audio::{AudioState, MusicArea};
use slm_core::events::Rub;
use slm_core::math::wrap_angle;
use slm_core::ui_model::HudModel;
use slm_core::view::{
    ActorKind, ActorView, Atmosphere, BeamView, Fx, GameView, Motion, ProjectileView, PropKind,
    PropView,
};

use crate::combat::shots::Bullet;
use crate::combat::tuning::{BULLET_SPEED, SHOT_SPEED};
use crate::enemies::{Enemy, Soren};
use crate::level::{Place, Prop};
use crate::sim::Sim;

/// Displacements above this between two steps are teleports, not motion.
const JUMP_CUT: f32 = 1.5;

/// Glow of the blade at the end of a long chain, against 1 for a full charge.
const CHAIN_GLOW: f32 = 0.7;

/// State of everything drawable right after a step.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    time: f64,
    actors: Vec<ActorView>,
    /// Keyed so that entities can come and go between snapshots.
    props: Vec<(u64, PropView)>,
    projectiles: Vec<ProjectileView>,
    beams: Vec<BeamView>,
    atmosphere: Atmosphere,
    hud: HudModel,
    audio: AudioState,
    rubs: Vec<Rub>,
}

impl Snapshot {
    pub fn capture(sim: &Sim) -> Self {
        let player = &sim.player;
        let camera = sim.camera.direction();
        let mut unique = Vec::new();
        sim.level.props(&mut unique);
        sim.combat.props(&mut unique);
        let mut props: Vec<(u64, PropView)> = unique
            .into_iter()
            .enumerate()
            .map(|(i, p)| (i as u64, p))
            .collect();
        for (entity, place, prop) in sim.world.query::<(hecs::Entity, &Place, &Prop)>().iter() {
            let transform = prop_transform(place, prop, sim.level.time);
            let view = PropView {
                kind: prop.kind,
                transform,
                state: prop.state,
                fx: Fx::default(),
            };
            props.push((entity.to_bits().get(), view));
        }
        sim.debris.props(&sim.physics, &mut props);
        let layout = slm_level::layout();
        let mut silver = player.view(camera.forward);
        if sim.sanctuary.riding.is_some() {
            silver.body.motion = Motion::Swing;
            silver.body.grounded = false;
            use slm_level::canopy::{CABLE_HEIGHT, HANDLE_DROP};
            silver.body.reach = Some(player.pos + Vec3::Y * (CABLE_HEIGHT - HANDLE_DROP));
        }
        if sim.finale.is_some() && sim.story.departure.is_none() {
            silver.body.look_at = Some(layout.aurelia);
        }
        // The blade glows with the chain, and more while a heavy cut is held.
        let charge = &mut silver.loadout.blade_charge;
        *charge = charge.max(CHAIN_GLOW * sim.combat.glow);
        let mut actors = vec![silver];
        actors.extend(sim.enemies.iter().map(|e| {
            let mut actor = e.view();
            if e.chill > 0. {
                actor.fx.flash = [0.01, 0.22, 0.45];
            }
            actor
        }));
        actors.extend(sim.soren.iter().map(Soren::view));
        actors.extend(sim.director.actors(player.pos));
        actors.extend(sim.story.actors(player.pos));
        let beams = player.beam_view().into_iter().chain(sim.director.beams());
        let mut hud = crate::hud::model(sim);
        hud.talents = sim.palette();
        sim.magic.present(sim, &mut actors, &mut props);
        crate::combat::fill_hud(sim, &mut hud);
        if sim.sanctuary.active {
            sim.sanctuary.present(sim, &mut hud, &mut props);
        } else if sim.level.checkpoint.on_road() && sim.finale.is_none() && !sim.scenario.is_arena()
        {
            sim.journey.present(sim, &mut hud, &mut actors, &mut props);
        }
        let mut rubs: Vec<Rub> = player.rub(&sim.physics).into_iter().collect();
        rubs.extend(sim.combat.rub(&sim.physics));
        sim.debris.rubs(&sim.physics, &mut rubs);
        Self {
            rubs,
            time: sim.time,
            actors,
            props,
            projectiles: sim.combat.bullets.iter().map(Bullet::view).collect(),
            beams: beams.collect(),
            atmosphere: sim.atmosphere,
            hud,
            audio: AudioState {
                area: music_area(sim),
                threat: sim.combat.threat,
                stealth: sim.combat.stealth,
                boss_phase: boss_phase(sim),
                underwater: sim.underwater,
                health: player.health,
                time_scale: sim.atmosphere.time_scale,
                wind: sim.wind_level(),
                waterfall_pos: layout.waterfall.bottom,
                core_pos: layout.core,
                ..AudioState::default()
            },
        }
    }
}

/// Phase of the Warden while it fights.
fn boss_phase(sim: &Sim) -> u8 {
    let warden = |e: &&Enemy| e.kind == ActorKind::Warden && e.hostile();
    sim.enemies.iter().find(warden).map_or(0, |e| e.phase)
}

fn music_area(sim: &Sim) -> MusicArea {
    let z = sim.player.pos.z;
    if !sim.has_begun() {
        MusicArea::Title
    } else if sim.finale.is_some() || sim.finished() {
        MusicArea::Resolution
    } else if sim.level.escape_time().is_some() {
        MusicArea::Escape
    } else if z > -21.0 {
        MusicArea::Ruins
    } else if z > -184.0 {
        MusicArea::Garden
    } else {
        MusicArea::Temple
    }
}

fn prop_transform(place: &Place, prop: &Prop, time: f32) -> Mat4 {
    let phase = place.position.x + place.position.z;
    let (lift, spin) = match prop.kind {
        PropKind::Vial => (0.45 + 0.05 * (time * 1.7 + phase).sin(), time * 0.9),
        PropKind::Relic => (0.06 * (time * 0.8).sin(), time * 0.3),
        _ => (0.0, 0.0),
    };
    let turn = glam::Quat::from_rotation_y(place.yaw + spin);
    Mat4::from_rotation_translation(turn, place.position + Vec3::Y * lift)
}

/// Fills `out` with the picture `alpha` of the way from `prev` to `now`. Camera and events are the
/// caller's business.
pub fn interpolate(prev: &Snapshot, now: &Snapshot, alpha: f32, out: &mut GameView) {
    out.time = prev.time + (now.time - prev.time) * alpha as f64;
    out.actors.clear();
    out.actors.extend(now.actors.iter().map(|actor| {
        match prev.actors.iter().find(|a| a.id == actor.id) {
            Some(before) => mix_actor(before, actor, alpha),
            None => actor.clone(),
        }
    }));
    out.props.clear();
    out.props
        .extend(now.props.iter().enumerate().map(|(i, (key, prop))| {
            let same = prev.props.get(i).filter(|(k, _)| k == key);
            match same.or_else(|| prev.props.iter().find(|(k, _)| k == key)) {
                Some((_, before)) => mix_prop(before, prop, alpha),
                None => prop.clone(),
            }
        }));
    // Bullets fly straight: going back along the way they came is the interpolation.
    out.projectiles.clear();
    out.projectiles.extend(now.projectiles.iter().map(|p| {
        let back = (1.0 - alpha) * crate::STEP * if p.hostile { BULLET_SPEED } else { SHOT_SPEED };
        ProjectileView {
            position: p.position - p.direction * back,
            ..*p
        }
    }));
    out.beams.clone_from(&now.beams);
    out.atmosphere = now.atmosphere;
    out.atmosphere.fade = mix(prev.atmosphere.fade, now.atmosphere.fade, alpha);
    out.hud.clone_from(&now.hud);
    out.hud.player_anchor = mix_point(prev.hud.player_anchor, now.hud.player_anchor, alpha);
    out.audio = now.audio;
    out.rubs.clone_from(&now.rubs);
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix_point(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    if a.distance_squared(b) > JUMP_CUT * JUMP_CUT {
        b
    } else {
        a.lerp(b, t)
    }
}

fn mix_actor(a: &ActorView, b: &ActorView, t: f32) -> ActorView {
    let mut out = b.clone();
    if a.position.distance_squared(b.position) > JUMP_CUT * JUMP_CUT {
        return out;
    }
    out.position = a.position.lerp(b.position, t);
    out.rotation = a.rotation.slerp(b.rotation, t);
    out.fx.wetness = mix(a.fx.wetness, b.fx.wetness, t);
    out.fx.dissolve = mix(a.fx.dissolve, b.fx.dissolve, t);
    let (x, y, body) = (&a.body, &b.body, &mut out.body);
    body.velocity = x.velocity.lerp(y.velocity, t);
    body.turn_rate = mix(x.turn_rate, y.turn_rate, t);
    let continues = x.motion == y.motion && y.time >= x.time;
    if continues {
        body.time = mix(x.time, y.time, t);
    }
    let swimming = |motion| matches!(motion, Motion::Swim | Motion::Dive);
    if swimming(x.motion) && swimming(y.motion) {
        // One continuous stroke across the waterline. Interpolate the last
        // fraction of a cycle forwards through zero, including at high FPS.
        let advance = (y.progress - x.progress).rem_euclid(1.0);
        body.progress = (x.progress + advance * t).fract();
    } else if continues {
        body.progress = mix(x.progress, y.progress, t);
    }
    let points = |p: Option<Vec3>, q: Option<Vec3>| match (p, q) {
        (Some(p), Some(q)) => Some(mix_point(p, q, t)),
        _ => q,
    };
    body.reach = points(x.reach, y.reach);
    body.look_at = points(x.look_at, y.look_at);
    body.aim = points(x.aim, y.aim);
    if let (Some(p), Some(q), Some(duet)) = (x.duet, y.duet, &mut body.duet)
        && (p.id, p.role, p.partner) == (q.id, q.role, q.partner)
        && q.clock >= p.clock
    {
        duet.clock = mix(p.clock, q.clock, t);
        // The frame turns with the aim.
        duet.anchor = mix_point(p.anchor, q.anchor, t);
        duet.yaw = p.yaw + wrap_angle(q.yaw - p.yaw) * t;
    }
    if let (Some(p), Some(q)) = (x.hand_holds, y.hand_holds) {
        body.hand_holds = Some([mix_point(p[0], q[0], t), mix_point(p[1], q[1], t)]);
    }
    out
}

fn mix_prop(a: &PropView, b: &PropView, t: f32) -> PropView {
    let mut out = b.clone();
    out.state = mix(a.state, b.state, t);
    if a.transform == b.transform {
        return out;
    }
    let (_, ra, pa) = a.transform.to_scale_rotation_translation();
    let (scale, rb, pb) = b.transform.to_scale_rotation_translation();
    if pa.distance_squared(pb) < JUMP_CUT * JUMP_CUT {
        out.transform =
            Mat4::from_scale_rotation_translation(scale, ra.slerp(rb, t), pa.lerp(pb, t));
    }
    out
}
