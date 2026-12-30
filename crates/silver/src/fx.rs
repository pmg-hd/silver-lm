//! Translates simulation events into particles, transient lights and pad rumble.

use glam::Vec3;
use slm_core::events::{self, Footfall, GameEvent, PropSound, Rub, Slider, SurfaceKind, Thing};
use slm_core::scene::{FxBurst, FxKind, PointLight};
use slm_core::view::ActorKind;

const AETHER: Vec3 = Vec3::new(0.35, 1.5, 3.2);
const UNSTABLE: Vec3 = Vec3::new(3.4, 0.5, 0.25);
const FIRE: Vec3 = Vec3::new(6.0, 2.6, 0.8);
/// Seconds between two puffs of whatever slides.
const RUB_EVERY: f32 = 0.045;
/// Parries closer together than this belong to one exchange, in seconds.
const PARRY_CHAIN: f32 = 1.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rumble {
    pub low: f32,
    pub high: f32,
    pub seconds: f32,
}

struct FlashLight {
    light: PointLight,
    age: f32,
    life: f32,
}

/// Particle bursts to spawn this frame plus lights that outlive the event that created them.
#[derive(Default)]
pub struct EffectQueue {
    pub bursts: Vec<FxBurst>,
    flashes: Vec<FlashLight>,
    /// Until sliding things raise something again.
    wait: f32,
    /// Seconds since the last parry.
    since_parry: f32,
}

impl EffectQueue {
    pub fn begin_frame(&mut self, dt: f32) {
        self.bursts.clear();
        self.since_parry += dt;
        for f in &mut self.flashes {
            f.age += dt;
        }
        self.flashes.retain(|f| f.age < f.life);
    }

    pub fn lights(&self) -> impl Iterator<Item = PointLight> + '_ {
        self.flashes.iter().map(|f| {
            let k = 1.0 - f.age / f.life;
            PointLight { color: f.light.color * k * k, ..f.light }
        })
    }

    fn burst(&mut self, kind: FxKind, position: Vec3, direction: Vec3, scale: f32) {
        self.bursts.push(FxBurst { kind, position, direction, scale });
    }

    fn flash(&mut self, position: Vec3, color: Vec3, radius: f32, life: f32) {
        self.flashes.push(FlashLight { light: PointLight { position, radius, color }, age: 0.0, life });
    }

    pub fn impact(&mut self, position: Vec3, normal: Vec3, surface: SurfaceKind, scale: f32) {
        let kind = match surface {
            SurfaceKind::Stone | SurfaceKind::Dirt => FxKind::StoneChips,
            SurfaceKind::Grass => FxKind::GrassClippings,
            SurfaceKind::Water => FxKind::WaterSplash,
            SurfaceKind::Metal => FxKind::MetalSparks,
            SurfaceKind::Crystal => FxKind::AetherBurst,
        };
        self.burst(kind, position, normal, scale);
    }

    /// What a foot raises where it comes down.
    pub fn footfall(&mut self, step: &Footfall) {
        match step.surface {
            SurfaceKind::Water => self.burst(FxKind::WaterSplash, step.pos, Vec3::Y, 0.35),
            _ if step.force < 0.6 => {}
            SurfaceKind::Grass => self.burst(FxKind::GrassClippings, step.pos, Vec3::Y, 0.35),
            _ => self.burst(FxKind::FootDust, step.pos, Vec3::Y, step.force * 0.7),
        }
    }

    /// What things raise while they slide.
    pub fn rub(&mut self, rubs: &[Rub], dt: f32) {
        self.wait = (self.wait - dt).max(0.0);
        if self.wait > 0.0 {
            return;
        }
        for rub in rubs {
            let speed = rub.velocity.length();
            let back = -rub.velocity.normalize_or_zero();
            let force = (speed / 7.0).min(1.3);
            let up = (Vec3::Y + back * 0.6).normalize();
            let hard = matches!(rub.surface, SurfaceKind::Stone | SurfaceKind::Metal | SurfaceKind::Crystal);
            match (rub.what, rub.surface) {
                (Slider::Hand | Slider::Piece(_), _) => continue,
                _ if speed < 1.0 => continue,
                (Slider::Boots | Slider::Shield, SurfaceKind::Water) => {
                    self.burst(FxKind::WaterSplash, rub.pos, up, 0.35 * force);
                }
                (Slider::Boots | Slider::Shield, SurfaceKind::Grass) => {
                    self.burst(FxKind::GrassClippings, rub.pos, up, 0.4 * force);
                }
                (Slider::Boots, _) => self.burst(FxKind::FootDust, rub.pos, up, 0.6 * force),
                (Slider::Shield, _) => {
                    self.burst(FxKind::FootDust, rub.pos, up, force);
                    if hard {
                        self.burst(FxKind::MetalSparks, rub.pos, back, 0.7 * force);
                    }
                }
                (Slider::Blade, _) => self.burst(FxKind::MetalSparks, rub.pos, back, 0.35 * force),
            }
            self.wait = RUB_EVERY;
        }
    }

    /// Something heavy coming down raises dust, and sparks if it is made of metal.
    pub fn crash(&mut self, hit: &events::Impact) {
        if let Thing::Piece(piece) = hit.thing {
            let size = piece.half().length();
            return match hit.surface {
                SurfaceKind::Water => self.burst(FxKind::WaterSplash, hit.pos, Vec3::Y, 0.2 + size),
                // Only what is big enough to raise some dust.
                _ if size > 0.12 && hit.speed > 2.0 => {
                    self.burst(FxKind::FootDust, hit.pos, Vec3::Y, 0.3 + size);
                }
                _ => {}
            };
        }
        let force = (hit.speed / 6.0).clamp(0.0, 1.5);
        let (size, metal) = match hit.thing {
            Thing::Shield => (1.3, true),
            Thing::Warden => (1.8, false),
            Thing::Guardian => (1.0, false),
            Thing::Trooper => (0.75, false),
            Thing::Drone => (0.7, true),
            Thing::Blade => (0.5, true),
            Thing::Piece(_) => unreachable!("handled above"),
        };
        match hit.surface {
            SurfaceKind::Water => self.burst(FxKind::WaterSplash, hit.pos, Vec3::Y, 0.6 + size * force),
            SurfaceKind::Grass => {
                self.burst(FxKind::GrassClippings, hit.pos, Vec3::Y, 0.4 + size * force * 0.6);
                self.burst(FxKind::LandDust, hit.pos, Vec3::Y, 0.2 + size * force * 0.4);
            }
            _ => {
                self.burst(FxKind::LandDust, hit.pos, Vec3::Y, 0.2 + size * force * 0.8);
                if metal && hit.surface != SurfaceKind::Dirt {
                    self.burst(FxKind::MetalSparks, hit.pos, Vec3::Y, size * force);
                }
            }
        }
    }

    /// Queues the effects of one event and returns the rumble it deserves.
    pub fn event(&mut self, event: &GameEvent) -> Option<Rumble> {
        use GameEvent::*;
        let rumble = |low: f32, high: f32, seconds: f32| Some(Rumble { low, high, seconds });
        match *event {
            Jump { pos, .. } => {
                self.burst(FxKind::FootDust, pos, Vec3::Y, 0.9);
                None
            }
            // A soft landing stirs the dust, it does not raise it.
            Land { pos, surface, impact } if impact <= 0.06 && surface != SurfaceKind::Water => {
                self.burst(FxKind::FootDust, pos, Vec3::Y, 0.6);
                None
            }
            Land { pos, surface, impact } => {
                match surface {
                    SurfaceKind::Water => self.burst(FxKind::WaterSplash, pos, Vec3::Y, 0.6 + impact),
                    SurfaceKind::Grass => {
                        self.burst(FxKind::GrassClippings, pos, Vec3::Y, 0.5 + impact);
                        self.burst(FxKind::LandDust, pos, Vec3::Y, 0.3 + impact * 0.5);
                    }
                    _ => self.burst(FxKind::LandDust, pos, Vec3::Y, 0.4 + impact),
                }
                (impact > 0.35).then_some(Rumble { low: impact * 0.7, high: impact * 0.3, seconds: 0.14 })
            }
            SlideStart { pos } => {
                self.burst(FxKind::SlideDust, pos, Vec3::Y, 1.0);
                rumble(0.15, 0.25, 0.25)
            }
            WallRunStart { pos } => {
                self.burst(FxKind::FootDust, pos, Vec3::Y, 0.8);
                None
            }
            LedgeGrab { pos } => {
                self.burst(FxKind::FootDust, pos, Vec3::NEG_Y, 0.5);
                rumble(0.3, 0.2, 0.1)
            }
            GrappleAttach { pos } => {
                self.burst(FxKind::GrappleSpark, pos, Vec3::NEG_Y, 1.0);
                self.flash(pos, AETHER, 7.0, 0.35);
                rumble(0.2, 0.6, 0.1)
            }
            GrappleRelease { pos } => {
                self.burst(FxKind::GrappleSpark, pos, Vec3::Y, 0.5);
                None
            }
            WaterEnter { pos, speed } => {
                let scale = (speed / 8.0).clamp(0.4, 1.8);
                self.burst(FxKind::WaterSplash, pos, Vec3::Y, scale);
                self.burst(FxKind::WaterRing, pos, Vec3::Y, scale);
                rumble(0.3 * scale, 0.1, 0.2)
            }
            WaterExit { pos } => {
                self.burst(FxKind::WaterRing, pos, Vec3::Y, 0.6);
                self.burst(FxKind::Drips, pos + Vec3::Y * 0.9, Vec3::NEG_Y, 1.2);
                None
            }
            SwimStroke { pos } => {
                self.burst(FxKind::WaterRing, pos, Vec3::Y, 0.45);
                None
            }
            GrassRustle { pos, intensity } => {
                self.burst(FxKind::GrassClippings, pos + Vec3::Y * 0.6, Vec3::Y, 0.25 * intensity);
                None
            }
            SwordDraw { pos } | PistolDraw { pos } => {
                self.burst(FxKind::AetherBurst, pos, Vec3::ZERO, 0.35);
                None
            }
            SwordHit { pos, dir, surface, heavy } => {
                let scale = if heavy { 1.6 } else { 1.0 };
                self.impact(pos, dir, surface, scale);
                self.burst(FxKind::AetherBurst, pos, dir, 0.7 * scale);
                self.flash(pos, AETHER * 0.6, 4.5 * scale, 0.16);
                rumble(0.35 * scale, 0.5, 0.1)
            }
            MeleeHit { pos, dir, heavy } => {
                let scale = if heavy { 1.4 } else { 0.8 };
                self.burst(FxKind::MetalSparks, pos, dir, scale);
                self.flash(pos, Vec3::new(1.0, 0.7, 0.4), 3.2 * scale, 0.08);
                rumble(0.45 * scale, 0.25, 0.08)
            }
            PistolReload { pos } => {
                self.burst(FxKind::AetherBurst, pos, Vec3::ZERO, 0.15);
                rumble(0.08, 0.12, 0.06)
            }
            PistolShot { muzzle, dir, .. } => {
                self.burst(FxKind::MuzzleFlashBlue, muzzle, dir, 1.0);
                self.flash(muzzle, AETHER, 5.0, 0.08);
                rumble(0.05, 0.45, 0.06)
            }
            EnemyShot { muzzle, dir } => {
                self.burst(FxKind::MuzzleFlashRed, muzzle, dir, 1.0);
                self.flash(muzzle, UNSTABLE, 5.0, 0.1);
                None
            }
            BulletImpact { pos, normal, surface } => {
                self.impact(pos, normal, surface, 0.5);
                None
            }
            EnemyTelegraph { pos, unblockable } => {
                self.burst(FxKind::TelegraphGlint, pos, Vec3::ZERO, if unblockable { -1.0 } else { 1.0 });
                None
            }
            Parry { pos, dir, perfect, turned } => {
                self.burst(FxKind::MetalSparks, pos, dir, if perfect { 1.6 } else { 0.8 });
                let again = std::mem::replace(&mut self.since_parry, 0.0) < PARRY_CHAIN;
                if perfect && (again || turned) {
                    // Among several, one answer follows another: her move is the picture, not the flash.
                    self.burst(FxKind::GrappleSpark, pos, dir, 0.9);
                    self.flash(pos, Vec3::new(1.5, 2.5, 4.0), 6.0, 0.16);
                    rumble(0.6, 0.9, 0.14)
                } else if perfect {
                    self.burst(FxKind::ParryFlash, pos, dir, 1.0);
                    self.flash(pos, Vec3::new(3.0, 5.0, 8.0), 9.0, 0.22);
                    rumble(0.7, 1.0, 0.18)
                } else {
                    rumble(0.5, 0.3, 0.14)
                }
            }
            Dodge { pos, perfect } => {
                self.burst(FxKind::DodgeAfterimage, pos + Vec3::Y, Vec3::ZERO, if perfect { 1.5 } else { 0.7 });
                if perfect { rumble(0.2, 0.8, 0.2) } else { None }
            }
            PlayerHurt { amount, .. } => rumble(0.4 + amount, 0.4, 0.22),
            PlayerDown { pos } | PlayerRespawn { pos } => {
                self.burst(FxKind::AetherBurst, pos + Vec3::Y, Vec3::Y, 1.6);
                self.flash(pos + Vec3::Y, AETHER, 7.0, 0.5);
                None
            }
            Heal { pos } => {
                self.burst(FxKind::HealMotes, pos + Vec3::Y, Vec3::Y, 1.0);
                self.flash(pos + Vec3::Y, Vec3::new(0.5, 2.2, 1.6), 4.0, 0.5);
                None
            }
            // A man does not explode, and smoke would hide the others.
            EnemyDeath { pos, kind: ActorKind::Trooper } => {
                self.burst(FxKind::AetherBurst, pos + Vec3::Y, Vec3::Y, 1.1);
                self.burst(FxKind::MetalSparks, pos + Vec3::Y, Vec3::Y, 0.8);
                self.flash(pos + Vec3::Y, AETHER * 0.5, 5.0, 0.2);
                rumble(0.3, 0.2, 0.14)
            }
            EnemyDeath { pos, .. } => {
                self.burst(FxKind::Explosion, pos + Vec3::Y, Vec3::Y, 0.5);
                self.burst(FxKind::StoneChips, pos + Vec3::Y, Vec3::Y, 1.6);
                self.flash(pos + Vec3::Y, FIRE * 0.6, 7.0, 0.3);
                rumble(0.4, 0.2, 0.2)
            }
            ShieldTorn { pos } => {
                self.burst(FxKind::MetalSparks, pos, Vec3::Y, 2.0);
                self.burst(FxKind::StoneChips, pos, Vec3::Y, 2.0);
                rumble(0.8, 0.6, 0.35)
            }
            Impact { hit, .. } => {
                self.crash(&hit);
                let shakes = matches!(hit.thing, Thing::Shield);
                shakes.then_some(Rumble { low: 0.5, high: 0.35, seconds: 0.16 })
            }
            CrateBreak { pos } => {
                self.burst(FxKind::MetalSparks, pos, Vec3::Y, 1.4);
                self.burst(FxKind::LandDust, pos, Vec3::Y, 0.9);
                rumble(0.45, 0.4, 0.14)
            }
            Takedown { pos } => {
                self.burst(FxKind::AetherBurst, pos + Vec3::Y, Vec3::Y, 1.2);
                rumble(0.6, 0.4, 0.2)
            }
            // The opening for a takedown has to be seen and felt, not only heard.
            EnemyStagger { pos } => {
                self.burst(FxKind::AetherBurst, pos, Vec3::Y, 1.3);
                self.burst(FxKind::StoneChips, pos, Vec3::Y, 0.8);
                self.flash(pos, AETHER, 6.0, 0.3);
                rumble(0.6, 0.5, 0.22)
            }
            Prop { pos, sound } => match sound {
                PropSound::ChargeExplosion => {
                    self.burst(FxKind::Explosion, pos, Vec3::Y, 2.2);
                    self.burst(FxKind::Collapse, pos, Vec3::NEG_Y, 1.0);
                    self.flash(pos, FIRE, 22.0, 0.7);
                    rumble(1.0, 0.7, 0.5)
                }
                PropSound::PodOpen | PropSound::AltarRelease => {
                    self.burst(FxKind::AetherBurst, pos, Vec3::Y, 2.0);
                    self.flash(pos, AETHER, 9.0, 0.8);
                    rumble(0.2, 0.3, 0.3)
                }
                PropSound::StatueAwaken => {
                    self.burst(FxKind::LandDust, pos, Vec3::Y, 1.8);
                    self.burst(FxKind::StoneChips, pos + Vec3::Y, Vec3::Y, 1.2);
                    rumble(0.6, 0.1, 0.5)
                }
                PropSound::GateThud => {
                    self.burst(FxKind::LandDust, pos, Vec3::Y, 2.0);
                    rumble(0.7, 0.2, 0.3)
                }
                PropSound::ChargeBeep => {
                    self.flash(pos, UNSTABLE, 5.0, 0.15);
                    None
                }
                _ => None,
            },
            Checkpoint | CombatStart | CombatEnd | PrologueComplete | Submerge | Surface => None,
            PickupVial { pos } => {
                self.burst(FxKind::HealMotes, pos, Vec3::Y, 0.6);
                None
            }
            PickupRelic { pos } | EchoFulfilled { pos } => {
                self.burst(FxKind::AetherBurst, pos + Vec3::Y, Vec3::Y, 2.0);
                self.flash(pos + Vec3::Y, AETHER, 8.0, 0.7);
                None
            }
            Quake { strength, seconds } => rumble(strength, strength * 0.3, seconds.min(1.5)),
            Collapse { pos, size } => {
                self.burst(FxKind::Collapse, pos, Vec3::NEG_Y, size);
                rumble(0.6, 0.3, 0.3)
            }
            SlideEnd { .. } | Climb { .. } | GrappleFire { .. } | SwordSwing { .. } | EnemyAlert { .. }
            | MeleeSwing { .. } | CatchBreath
            | Line { .. }
            | Footstep { .. }
            | BlowComing { .. } => None,
            Leap { pos, dir } => {
                // Light on the floor, and a few threads of light along her way.
                self.burst(FxKind::FootDust, pos, -dir, 0.6);
                self.burst(FxKind::DodgeAfterimage, pos + Vec3::Y, dir, 0.6);
                rumble(0.0, 0.18, 0.08)
            }
            Seize { .. } => rumble(0.25, 0.3, 0.08),
            Throw { pos, velocity } => {
                let way = velocity.normalize_or_zero();
                self.burst(FxKind::DodgeAfterimage, pos, way, 0.8);
                rumble(0.5, 0.3, 0.14)
            }
        }
    }
}

/// Bubbles leaving Silver's mouth while she dives.
pub fn breath(position: Vec3) -> FxBurst {
    FxBurst { kind: FxKind::Bubbles, position, direction: Vec3::Y, scale: 1.0 }
}
