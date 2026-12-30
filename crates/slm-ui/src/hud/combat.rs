//! Markers of a fight: enemies, reticle, lock-on, grapple, boss, pain and blows from out of sight.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use glam::{Vec2, Vec3};
use slm_core::ui_model::{EnemyBar, Warning};

use super::HudCx;
use crate::anim::{Feel, Spring, lerp, smooth};
use crate::draw::{Align, Color, Ink, Rect, Shape};
use crate::text::{Family, Style};
use crate::theme::*;

struct Enemy {
    bar: EnemyBar,
    shown: Spring,
    targeted: Spring,
    fill: Spring,
    trail: f32,
    /// Last awareness, so the eye can fade after it closes.
    awareness: f32,
    eye: Spring,
    present: bool,
}

/// An optional marker with a spring for its visibility.
struct Fade<T> {
    value: Option<T>,
    shown: Spring,
}

impl<T> Default for Fade<T> {
    fn default() -> Self {
        Self {
            value: None,
            shown: Spring::default(),
        }
    }
}

impl<T: Copy> Fade<T> {
    /// Keeps the last value while it fades out.
    fn step(&mut self, value: Option<T>, feel: Feel, dt: f32) -> Option<(T, f32)> {
        self.value = value.or(self.value);
        let shown = self
            .shown
            .step(f32::from(u8::from(value.is_some())), feel, dt);
        self.value.filter(|_| shown > 0.01).map(|v| (v, shown))
    }
}

#[derive(Default)]
pub struct Combat {
    enemies: HashMap<u32, Enemy>,
    boss: Fade<slm_core::ui_model::BossBar>,
    boss_fill: Spring,
    boss_trail: f32,
    boss_hit: f32,
    reticle: Fade<slm_core::ui_model::Reticle>,
    on_enemy: Spring,
    grapple: Fade<slm_core::ui_model::GrappleMarker>,
    ready: Spring,
    lock: Fade<Vec3>,
    pain: f32,
}

/// Enemy health is warm, everything that belongs to Silver is cold.
const ENEMY: Color = Color::hex(0xFF9C85);
const ENEMY_DEEP: Color = Color::hex(0xEE5B4E);

/// Shared with the button shown during the parry lesson.
pub(super) const PARRY: Color = Color::hex(0xFFDC66);

impl Combat {
    pub fn low_health(&mut self, cx: &mut HudCx<'_>) {
        let target = smooth(0.38, 0.08, cx.model.health);
        self.pain += (target - self.pain) * (cx.dt * 5.0).min(1.0);
        if self.pain < 0.01 {
            return;
        }
        // Two quick beats and a rest, like a heart.
        let t = (cx.time * 1.15).fract();
        let beat =
            (-((t - 0.10) / 0.07).powi(2)).exp() + 0.6 * (-((t - 0.32) / 0.08).powi(2)).exp();
        let alpha = self.pain * (0.40 + 0.26 * beat);
        let screen = cx.canvas.screen().grow(2.0);
        // Darkness carries it over a bright sky, red inside a dark hall.
        for (tone, strength) in [(INK, 0.9), (Color::hex(0x8E1220), 0.55)] {
            cx.canvas
                .add(Shape::vignette(screen, 0.62, 1.36).fill(tone.fade(alpha * strength)));
        }
    }

    pub fn world_markers(&mut self, cx: &mut HudCx<'_>) {
        self.draw_enemies(cx);
        self.draw_grapple(cx);
        self.draw_lock(cx);
        self.draw_reticle(cx);
        draw_threats(cx);
        // These are live input cues. Never animate them with the health bars.
        for bar in &cx.model.enemies {
            if let Some(warning) = bar.attack {
                let place = cx.view.project(bar.position);
                if place.visible {
                    draw_cue(cx, place.at - Vec2::Y * 43.0, warning.unblockable);
                } else {
                    draw_alarm(cx, &warning);
                }
            }
        }
        for warning in &cx.model.warnings {
            draw_alarm(cx, warning);
        }
    }

    fn draw_enemies(&mut self, cx: &mut HudCx<'_>) {
        for enemy in self.enemies.values_mut() {
            enemy.present = false;
        }
        for bar in &cx.model.enemies {
            let enemy = self.enemies.entry(bar.id).or_insert_with(|| Enemy {
                bar: *bar,
                shown: Spring::default(),
                targeted: Spring::default(),
                fill: Spring::at(bar.health),
                trail: bar.health,
                awareness: 0.0,
                eye: Spring::default(),
                present: true,
            });
            enemy.bar = *bar;
            enemy.present = true;
        }
        let mut order: Vec<&mut Enemy> = self.enemies.values_mut().collect();
        order.sort_by_key(|e| (e.bar.targeted, e.bar.id));
        for enemy in order {
            let bar = enemy.bar;
            let place = cx.view.project(bar.position);
            let suspicious = enemy.present && (bar.awareness.is_some() || bar.alert_flash > 0.78);
            let fighting = enemy.present && !suspicious && place.visible;
            let shown = enemy
                .shown
                .step(f32::from(u8::from(fighting)), Feel::ENTER, cx.dt);
            let eye = enemy
                .eye
                .step(f32::from(u8::from(suspicious)), Feel::ENTER, cx.dt);
            let on = enemy
                .targeted
                .step(f32::from(u8::from(bar.targeted)), Feel::SNAP, cx.dt);
            let fill = enemy.fill.step(
                bar.health,
                Feel {
                    frequency: 3.5,
                    damping: 1.0,
                },
                cx.dt,
            );
            enemy.trail = (enemy.trail - cx.dt * 0.5).max(fill);
            if enemy.present {
                enemy.awareness = bar.awareness.unwrap_or(1.0);
            }
            if eye > 0.01 {
                let (at, _) = cx.view.clamp(place, Vec2::new(110.0, 90.0));
                draw_eye(cx, at, enemy.awareness, eye);
            }
            if enemy.present && place.visible && bar.alert_flash > 0.0 && bar.alert_flash <= 0.78 {
                draw_alert(cx, place.at, bar.alert_flash);
            }
            if shown > 0.01 {
                draw_enemy(cx, place.at, bar, fill, enemy.trail, on.max(0.0), shown);
            }
        }
        self.enemies
            .retain(|_, e| e.present || e.shown.value.max(e.eye.value) > 0.01);
    }

    fn draw_grapple(&mut self, cx: &mut HudCx<'_>) {
        let Some((marker, shown)) = self.grapple.step(cx.model.grapple, Feel::ENTER, cx.dt) else {
            self.ready = Spring::default();
            return;
        };
        let place = cx.view.project(marker.position);
        let ready = self
            .ready
            .step(marker.ready.clamp(0.0, 1.0), Feel::SNAP, cx.dt);
        if !place.visible {
            return;
        }
        let open = ready.max(0.0);
        let saved = cx.canvas.push(place.at, shown);
        let color = SILVER.fade(0.75).mix(PEARL, open);
        cx.canvas.add(
            Shape::circle(Vec2::ZERO, 20.0)
                .soft(16.0)
                .fill(INK.fade(0.34)),
        );
        // Four corners of a diamond that move apart when the beam can reach.
        let size = 14.0;
        let apart = lerp(0.0, 11.0, open);
        let turn = (cx.time * 1.8).sin() * 0.05 * open;
        for i in 0..4 {
            let angle = i as f32 * FRAC_PI_2 + turn;
            let out = Vec2::from_angle(angle);
            let tip = out * (size + apart);
            for side in [-1.0, 1.0] {
                let leg = Vec2::from_angle(angle + PI - side * FRAC_PI_4)
                    * size
                    * lerp(1.41, 0.62, open.min(1.0));
                cx.canvas
                    .add(Shape::line(tip, tip + leg, 4.6).fill(INK.fade(0.35)));
                cx.canvas.add(Shape::line(tip, tip + leg, 2.4).fill(color));
            }
        }
        let core = Vec2::splat(lerp(3.0, 8.5, open));
        cx.canvas.add(
            Shape::circle(Vec2::ZERO, 10.0)
                .soft(14.0)
                .fill(AETHER.fade(0.55 * open.min(1.0)))
                .glow(),
        );
        cx.canvas
            .add(Shape::diamond(Vec2::ZERO, core).gradient(AETHER_PALE, AETHER, Vec2::Y));
        cx.canvas.pop(saved);
    }

    fn draw_lock(&mut self, cx: &mut HudCx<'_>) {
        let Some((target, shown)) = self.lock.step(cx.model.lock_on, Feel::SNAP, cx.dt) else {
            return;
        };
        let place = cx.view.project(target);
        if !place.visible {
            return;
        }
        let saved = cx.canvas.push(place.at, shown);
        let distance = lerp(56.0, 24.0, shown);
        for i in 0..4 {
            let angle = i as f32 * FRAC_PI_2 + FRAC_PI_4 + (1.0 - shown) * 0.9;
            let out = Vec2::from_angle(angle);
            // Tips point at the target.
            let blade = |half| Shape::triangle(out * distance, half).rotate(angle - FRAC_PI_2);
            cx.canvas
                .add(blade(Vec2::new(8.5, 12.5)).soft(4.0).fill(INK.fade(0.6)));
            cx.canvas.add(blade(Vec2::new(5.0, 9.0)).fill(PEARL));
        }
        cx.canvas.add(
            Shape::circle(Vec2::ZERO, 3.2)
                .fill(AETHER_PALE)
                .border(1.2, INK.fade(0.6)),
        );
        cx.canvas.pop(saved);
    }

    fn draw_reticle(&mut self, cx: &mut HudCx<'_>) {
        let Some((reticle, shown)) = self.reticle.step(cx.model.reticle, Feel::SNAP, cx.dt) else {
            return;
        };
        let place = cx.view.project(reticle.target);
        let at = if place.visible {
            place.at
        } else {
            cx.canvas.size * 0.5
        };
        let on = self
            .on_enemy
            .step(f32::from(u8::from(reticle.on_enemy)), Feel::SNAP, cx.dt);
        let color = PEARL.mix(ENEMY, on);
        let saved = cx.canvas.push(at, shown);
        let gap = lerp(34.0, 10.0, shown) + reticle.spread.clamp(0.0, 1.0) * 22.0 - 2.0 * on;
        for i in 0..4 {
            let out = Vec2::from_angle(i as f32 * FRAC_PI_2 + on * FRAC_PI_4);
            let (a, b) = (out * gap, out * (gap + 9.0));
            cx.canvas.add(Shape::line(a, b, 5.0).fill(INK.fade(0.4)));
            cx.canvas.add(Shape::line(a, b, 2.4).fill(color));
        }
        cx.canvas
            .add(Shape::circle(Vec2::ZERO, 3.6).fill(INK.fade(0.4)));
        cx.canvas.add(Shape::circle(Vec2::ZERO, 2.0).fill(color));
        cx.canvas.pop(saved);
    }

    pub fn boss(&mut self, cx: &mut HudCx<'_>) {
        if self.boss.shown.value < 0.02 && cx.model.boss.is_some() {
            // The bar fills up as it enters.
            self.boss_fill = Spring::at(0.0);
            self.boss_trail = 0.0;
            self.boss_hit = 0.0;
        } else if let (Some(last), Some(now)) = (self.boss.value, cx.model.boss)
            && now.health < last.health
        {
            // Keep the lost segment bright through the hitstop and between successive cuts.
            self.boss_hit = 0.32;
            self.boss_trail = self.boss_trail.max(last.health);
            self.boss_fill = Spring::at(now.health);
        }
        let Some((boss, shown)) = self.boss.step(
            cx.model.boss,
            Feel {
                frequency: 1.3,
                damping: 1.0,
            },
            cx.dt,
        ) else {
            return;
        };
        let fill = self.boss_fill.step(
            boss.health.clamp(0.0, 1.0),
            Feel {
                frequency: 1.8,
                damping: 1.0,
            },
            cx.dt,
        );
        self.boss_hit = (self.boss_hit - cx.dt).max(0.0);
        if self.boss_hit == 0.0 {
            self.boss_trail = (self.boss_trail - cx.dt * 0.22).max(fill);
        }
        let center = Vec2::new(cx.canvas.size.x * 0.5, 66.0 + super::bar_height(cx));
        let saved = cx
            .canvas
            .push(Vec2::new(0.0, lerp(-26.0, 0.0, shown)), shown);
        let style = Style::new(Family::Display, 29.0).tracking(0.12);
        let name = cx.text.get(boss.name_key);
        let shade = Rect::centered(center + Vec2::new(0.0, 14.0), Vec2::new(560.0, 30.0));
        cx.canvas
            .add(Shape::round(shade, 15.0).soft(90.0).fill(INK.fade(0.45)));
        cx.canvas.text(
            name,
            style,
            center,
            Align::Center,
            Ink::from(PEARL).to(SILVER).halo(0.8),
        );

        let width = 780.0 * lerp(0.35, 1.0, shown);
        let bar = Rect::centered(center + Vec2::new(0.0, 38.0), Vec2::new(width, 9.0));
        let shape = |r: Rect| Shape::cut(r, 4.5, [1.0; 4]);
        cx.canvas
            .add(shape(bar.grow(1.0)).soft(7.0).fill(BLACK.fade(0.45)));
        cx.canvas.add(
            shape(bar)
                .fill(INK.fade(0.66))
                .border(1.2, SILVER.fade(0.55)),
        );
        let part = |t: f32| Rect::new(bar.min.x, bar.min.y, width * t.clamp(0.0, 1.0), 9.0);
        if self.boss_trail > fill + 0.0005 {
            cx.canvas
                .add(shape(part(self.boss_trail)).fill(PEARL.fade(0.8)));
        }
        if fill > 0.003 {
            cx.canvas
                .add(shape(part(fill)).gradient(ENEMY_DEEP, ENEMY, Vec2::X));
        }
        for side in [-1.0, 1.0] {
            let at = bar.center() + Vec2::new(side * (width * 0.5 + 15.0), 0.0);
            cx.canvas
                .add(Shape::star(at, Vec2::splat(11.0)).fill(PEARL));
        }
        stagger_line(
            cx,
            bar.center() + Vec2::new(0.0, 14.0),
            width * 0.62,
            3.6,
            boss.stagger,
        );
        cx.canvas.pop(saved);
    }
}

/// Grows from the middle; full means the next hit breaks the guard.
fn stagger_line(cx: &mut HudCx<'_>, at: Vec2, width: f32, height: f32, value: f32) {
    let value = value.clamp(0.0, 1.0);
    if value < 0.01 {
        return;
    }
    let almost = smooth(0.8, 1.0, value) * (0.6 + 0.4 * (cx.time * 12.0).sin());
    let half = Vec2::new(width * 0.5 * value, height * 0.5);
    let rect = Rect {
        min: at - half,
        max: at + half,
    };
    cx.canvas
        .add(Shape::round(rect.grow(1.2), height).fill(INK.fade(0.5)));
    cx.canvas
        .add(Shape::round(rect, height * 0.5).fill(GOLD.mix(PEARL, almost)));
}

fn draw_enemy(
    cx: &mut HudCx<'_>,
    at: Vec2,
    bar: EnemyBar,
    fill: f32,
    trail: f32,
    on: f32,
    shown: f32,
) {
    let width = lerp(88.0, 122.0, on);
    let height = lerp(4.5, 6.0, on);
    let saved = cx
        .canvas
        .push(at - Vec2::new(0.0, 14.0), shown * lerp(0.82, 1.0, on));
    let rect = Rect::centered(Vec2::ZERO, Vec2::new(width, height));
    let shape = |r: Rect| Shape::cut(r, height * 0.5, [1.0; 4]);
    cx.canvas
        .add(shape(rect.grow(1.0)).soft(5.0).fill(BLACK.fade(0.45)));
    cx.canvas.add(
        shape(rect)
            .fill(INK.fade(0.66))
            .border(1.0, SILVER.fade(0.35 + 0.4 * on)),
    );
    let part = |t: f32| Rect::new(rect.min.x, rect.min.y, width * t.clamp(0.0, 1.0), height);
    if trail > fill + 0.01 {
        cx.canvas.add(shape(part(trail)).fill(PEARL.fade(0.8)));
    }
    if fill > 0.01 {
        cx.canvas
            .add(shape(part(fill)).gradient(ENEMY_DEEP, ENEMY, Vec2::X));
    }
    stagger_line(
        cx,
        Vec2::new(0.0, height * 0.5 + 5.0),
        width * 0.86,
        3.0,
        bar.stagger,
    );
    cx.canvas.pop(saved);
}

/// The same mark above an attacker and on a directional arrow. The cross
/// distinguishes an unblockable attack even without colour.
fn draw_cue(cx: &mut HudCx<'_>, center: Vec2, unblockable: bool) {
    let half = Vec2::new(18.0, 22.0);
    let color = if unblockable { CORAL } else { PARRY };
    cx.canvas.add(
        Shape::diamond(center, half + Vec2::splat(7.0))
            .soft(8.0)
            .fill(color.fade(0.6))
            .glow(),
    );
    cx.canvas
        .add(Shape::diamond(center, half + Vec2::splat(3.0)).fill(INK));
    cx.canvas
        .add(Shape::diamond(center, half).fill(INK).border(2.8, color));
    if unblockable {
        for s in [-1.0, 1.0] {
            let d = Vec2::new(5.0, s * 6.0);
            cx.canvas
                .add(Shape::line(center - d, center + d, 4.0).fill(color));
        }
    } else {
        cx.canvas
            .add(Shape::diamond(center, half * 0.58).gradient(PEARL, color, Vec2::Y));
    }
}

fn draw_alert(cx: &mut HudCx<'_>, at: Vec2, remaining: f32) {
    let pop = smooth(0.0, 0.10, 0.78 - remaining);
    let saved = cx.canvas.push(
        at - Vec2::Y * (31.0 + 8.0 * pop),
        pop * smooth(0.0, 0.2, remaining),
    );
    cx.canvas.add(
        Shape::circle(Vec2::ZERO, 19.0)
            .soft(7.0)
            .fill(INK.fade(0.6)),
    );
    cx.canvas.add(
        Shape::circle(Vec2::ZERO, 16.0)
            .fill(ENEMY_DEEP)
            .border(1.7, PEARL),
    );
    let stem = Rect::centered(Vec2::new(0.0, -3.5), Vec2::new(5.0, 14.0));
    cx.canvas.add(Shape::round(stem, 2.5).fill(PEARL));
    cx.canvas
        .add(Shape::circle(Vec2::new(0.0, 8.0), 2.6).fill(PEARL));
    cx.canvas.pop(saved);
}

/// An eye that opens and fills as an enemy grows suspicious.
fn draw_eye(cx: &mut HudCx<'_>, at: Vec2, awareness: f32, shown: f32) {
    let awareness = awareness.clamp(0.0, 1.0);
    let alarm = smooth(0.75, 1.0, awareness);
    let color = PEARL
        .mix(GOLD, smooth(0.2, 0.7, awareness))
        .mix(ENEMY_DEEP, alarm);
    let saved = cx.canvas.push(at - Vec2::new(0.0, 20.0), shown);
    let half = Vec2::new(22.0, lerp(4.5, 12.5, smooth(0.0, 0.8, awareness))) * (1.0 + 0.18 * alarm);
    let shade = Rect::centered(Vec2::ZERO, half * Vec2::new(1.7, 1.2));
    cx.canvas
        .add(Shape::round(shade, half.y).soft(14.0).fill(INK.fade(0.55)));
    cx.canvas
        .add(Shape::eye(Vec2::ZERO, half).fill(INK.fade(0.5)));
    // The level rises from the lower lid.
    let level = lerp(half.y, -half.y, awareness);
    let area = Rect {
        min: Vec2::new(-half.x, level),
        max: half,
    };
    let clip = cx.canvas.push_clip(area, 0.0);
    cx.canvas
        .add(Shape::eye(Vec2::ZERO, half).fill(color.fade(0.82)));
    cx.canvas.pop(clip);
    cx.canvas
        .add(Shape::eye(Vec2::ZERO, half).border(2.2, color));
    let pupil = (half.y * 0.5).min(5.0);
    cx.canvas
        .add(Shape::circle(Vec2::ZERO, pupil).fill(PEARL.mix(color, 0.3)));
    cx.canvas.pop(saved);
}

/// Arcs around the middle of the screen pointing at whoever just hurt Silver.
fn draw_threats(cx: &mut HudCx<'_>) {
    let center = cx.canvas.size * 0.5;
    for &(position, life) in &cx.model.threats {
        let life = life.clamp(0.0, 1.0);
        let mut direction = position - cx.model.player_anchor;
        direction.y = 0.0;
        if life <= 0.0 || direction.length_squared() < 1e-4 {
            continue;
        }
        let bearing = cx.view.bearing(direction);
        let sweep = lerp(0.34, 0.52, life);
        let radius = 236.0 + (1.0 - life) * 10.0;
        let alpha = smooth(0.0, 0.5, life);
        let start = (bearing - sweep * 0.5).rem_euclid(TAU);
        cx.canvas.add(
            Shape::arc(center, radius + 3.0, 13.0, start, sweep)
                .soft(6.0)
                .fill(BLACK.fade(0.35 * alpha)),
        );
        cx.canvas
            .add(Shape::arc(center, radius, 6.0, start, sweep).fill(ENEMY_DEEP.fade(0.95 * alpha)));
        let out = Vec2::new(bearing.sin(), -bearing.cos());
        let tip = |half| Shape::triangle(center + out * (radius + 17.0), half).rotate(bearing);
        cx.canvas.add(
            tip(Vec2::new(10.0, 14.0))
                .soft(5.0)
                .fill(BLACK.fade(0.35 * alpha)),
        );
        cx.canvas
            .add(tip(Vec2::new(7.0, 10.0)).fill(ENEMY_DEEP.fade(0.95 * alpha)));
    }
}

/// Point at the attacker, outside the pain arcs and above subtitles.
fn draw_alarm(cx: &mut HudCx<'_>, warning: &Warning) {
    let mut direction = warning.pos - cx.model.player_anchor;
    direction.y = 0.0;
    if direction.length_squared() < 1e-4 {
        return;
    }
    let bearing = cx.view.bearing(direction);
    let out = Vec2::new(bearing.sin(), -bearing.cos());
    let center = cx.canvas.size * 0.5 + out * 290.0;
    let tip = |half| Shape::triangle(center + out * 36.0, half).rotate(bearing);
    let color = if warning.unblockable { CORAL } else { PARRY };
    cx.canvas.add(tip(Vec2::new(17.0, 15.0)).fill(INK));
    cx.canvas.add(tip(Vec2::new(12.0, 10.0)).fill(color));
    draw_cue(cx, center, warning.unblockable);
}
