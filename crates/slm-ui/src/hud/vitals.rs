//! Health, aether, vials, combat style and oxygen.

use glam::Vec2;
use slm_core::input::{Buttons, InputDevice};
use slm_core::view::CombatStyle;

use super::HudCx;
use crate::anim::{Feel, Spring, lerp, smooth};
use crate::draw::{Align, Ink, Rect, Shape};
use crate::glyphs;
use crate::theme::*;

/// A value that shows itself only when it matters.
#[derive(Default)]
struct Meter {
    known: Option<f32>,
    fill: Spring,
    /// Lags behind the fill to show what was just lost.
    trail: f32,
    trail_hold: f32,
    /// Seconds left on screen.
    linger: f32,
    shown: Spring,
}

const LINGER: f32 = 2.6;

impl Meter {
    /// Returns (visibility, fill, trail).
    fn step(&mut self, value: f32, wanted: bool, dt: f32) -> (f32, f32, f32) {
        let value = value.clamp(0.0, 1.0);
        let known = *self.known.get_or_insert_with(|| {
            self.fill = Spring::at(value);
            self.trail = value;
            value
        });
        if (value - known).abs() > 1e-3 {
            self.linger = LINGER;
            if value < known {
                self.trail_hold = 0.45;
            }
            self.known = Some(value);
        }
        self.linger -= dt;
        self.trail_hold -= dt;
        let fill = self
            .fill
            .step(
                value,
                Feel {
                    frequency: 3.2,
                    damping: 1.0,
                },
                dt,
            )
            .clamp(0.0, 1.0);
        if self.trail_hold <= 0.0 {
            self.trail = (self.trail - dt * 0.55).max(fill);
        }
        self.trail = self.trail.max(fill);
        let target = wanted || self.linger > 0.0;
        // Quick to arrive, slow to leave.
        let feel = if target {
            Feel::ENTER
        } else {
            Feel {
                frequency: 0.55,
                damping: 1.0,
            }
        };
        let shown = self
            .shown
            .step(f32::from(u8::from(target)), feel, dt)
            .max(0.0);
        (shown, fill, self.trail)
    }
}

#[derive(Default)]
pub struct Vitals {
    health: Meter,
    aether: Meter,
    stamina: Meter,
    coins: Option<u16>,
    coin_flash: f32,
    vials: Option<u8>,
    vial_flash: f32,
    oxygen: Spring,
    last_oxygen: f32,
    style: Option<CombatStyle>,
    style_linger: f32,
    /// Hidden by a cinematic moment.
    hidden: Spring,
}

const HEALTH_WIDTH: f32 = 340.0;
const AETHER_WIDTH: f32 = 252.0;

impl Vitals {
    pub fn run(&mut self, cx: &mut HudCx<'_>) {
        let model = cx.model;
        let low = model.health < 0.35;
        let book = model.talents.book;
        let count = if book.mana_key {
            book.flasks
        } else {
            model.vials
        };
        let vials_changed = self.vials.replace(count).is_some_and(|v| v != count);
        if self
            .coins
            .replace(book.coins)
            .is_some_and(|v| v < book.coins)
        {
            self.coin_flash = LINGER;
        } else {
            self.coin_flash = (self.coin_flash - cx.dt).max(0.);
        }
        self.vial_flash = if vials_changed {
            1.0
        } else {
            (self.vial_flash - cx.dt * 0.8).max(0.0)
        };
        if vials_changed {
            self.health.linger = LINGER;
        }
        let (shown, fill, trail) = self
            .health
            .step(model.health, model.in_combat || low, cx.dt);
        let (aether_shown, aether, spent) = self.aether.step(model.aether, model.in_combat, cx.dt);

        // Cinematic framing and the last title card clear the stage.
        let staged = model.letterbox > 0.01 || model.card.is_some_and(super::story::is_final);
        let hidden = self
            .hidden
            .step(f32::from(u8::from(staged)), Feel::ENTER, cx.dt);
        let (shown, aether_shown) = (shown * (1.0 - hidden), aether_shown * (1.0 - hidden));

        // Wide screens keep the bars near the action instead of in a far corner.
        let left = 76.0 + ((cx.canvas.size.x - 2200.0) * 0.5).max(0.0);
        let bottom = cx.canvas.size.y - 74.0;

        // Changing style gives immediate feedback even when the meters are hidden.
        if model.style != self.style || model.in_combat || model.reload.is_some() {
            self.style = model.style;
            self.style_linger = LINGER;
        } else {
            self.style_linger = (self.style_linger - cx.dt).max(0.0);
        }
        if let Some(style) = self.style
            && self.style_linger > 0.0
            && model.letterbox == 0.0
            && model.card.is_none()
            && model.subtitle.is_none()
        {
            let saved = cx.canvas.push(
                Vec2::new(left, bottom - 66.0),
                smooth(0.0, 0.35, self.style_linger),
            );
            draw_style(cx, style);
            cx.canvas.pop(saved);
        }

        if shown > 0.01 {
            let saved = cx
                .canvas
                .push(Vec2::new(lerp(-46.0, 0.0, shown), 0.0), shown);
            let at = Vec2::new(left, bottom - 22.0);
            let beat = if low {
                (cx.time * 7.0).sin() * 0.5 + 0.5
            } else {
                0.0
            };
            let calm = [PEARL, SILVER];
            let [from, to] = calm.map(|c| c.mix(CORAL, if low { 0.55 + 0.45 * beat } else { 0.0 }));
            bar(cx, at, HEALTH_WIDTH, 7.0, fill, trail, (from, to));
            self.draw_vials(cx, at + Vec2::new(HEALTH_WIDTH + 34.0, 0.0));
            // The crystal both bars grow from.
            let gem = Vec2::new(left - 20.0, bottom - 14.0);
            cx.canvas.add(
                Shape::diamond(gem, Vec2::new(9.0, 16.0))
                    .gradient(AETHER_PALE, AETHER, Vec2::Y)
                    .border(1.4, PEARL),
            );
            cx.canvas.pop(saved);
        }
        if aether_shown > 0.01 {
            let saved = cx
                .canvas
                .push(Vec2::new(lerp(-46.0, 0.0, aether_shown), 0.0), aether_shown);
            let at = Vec2::new(left, bottom - 6.0);
            bar(
                cx,
                at,
                AETHER_WIDTH,
                4.5,
                aether,
                spent,
                (AETHER, AETHER_PALE),
            );
            cx.canvas.pop(saved);
        }
        let (vis, fill, _) =
            self.stamina
                .step(model.stamina.unwrap_or(1.0), model.stamina.is_some(), cx.dt);
        if vis > 0.01 {
            let saved = cx.canvas.push(Vec2::ZERO, vis * (1.0 - hidden));
            let color = if fill < 0.30 { CORAL } else { GOLD };
            bar(
                cx,
                Vec2::new(left, bottom + 12.0),
                220.0,
                6.0,
                fill,
                fill,
                (color, PEARL),
            );
            cx.canvas.pop(saved);
        }
        self.draw_oxygen(cx);
        if !staged && model.card.is_none() {
            self.draw_magic(cx, left, bottom);
        }
    }

    fn draw_magic(&self, cx: &mut HudCx<'_>, left: f32, bottom: f32) {
        use crate::screens::talents::binding;
        use slm_core::talents::Talent;
        let p = cx.model.talents;
        let b = p.book;
        let mid = cx.canvas.size.x * 0.5;
        let lit = |c| Ink::from(c).halo(0.9);
        if let Some((t, progress)) = p.channel {
            let y = bottom - if cx.model.subtitle.is_some() { 245. } else { 65. };
            cx.canvas.add(
                Shape::round(Rect::centered(Vec2::new(mid, y + 11.), Vec2::new(310., 66.)), 26.)
                    .soft(29.)
                    .fill(INK.fade(0.66)),
            );
            cx.canvas.text(
                cx.text.get(t.label()),
                VALUE,
                Vec2::new(mid, y),
                Align::Center,
                lit(PEARL),
            );
            bar(
                cx,
                Vec2::new(mid - 130., y + 26.),
                260.,
                7.,
                progress,
                progress,
                (LAVENDER, PEARL),
            );
        } else if let Some(key) = p.notice {
            cx.canvas.text(
                cx.text.get(key),
                VALUE,
                Vec2::new(mid, 254.),
                Align::Center,
                lit(GOLD),
            );
        }
        if self.coin_flash > 0. {
            let at = Vec2::new(left, bottom - 120.);
            cx.canvas
                .add(Shape::diamond(at, Vec2::new(7., 11.)).gradient(PEARL, GOLD, Vec2::Y));
            cx.canvas.text(
                &format!("{}  {}", b.coins, cx.text.get("tal.coins")),
                VALUE,
                at + Vec2::X * 20.,
                Align::Left,
                lit(GOLD),
            );
        }
        if cx.model.subtitle.is_some()
            || !(cx.model.in_combat
                || self.style_linger > 0.
                || p.channel.is_some()
                || p.companion > 0.
                || self.vial_flash > 0.)
        {
            return;
        }
        if b.slots.iter().any(Option::is_some) || b.mana_key {
            let at = Vec2::new(left, bottom + 36.);
            let fill = f32::from(b.mana) / 100.;
            cx.canvas.add(
                Shape::round(Rect::new(left - 15., at.y - 20., 382., 40.), 18.)
                    .soft(20.)
                    .fill(INK.fade(0.51)),
            );
            bar(cx, at, 220., 6., fill, fill, (LAVENDER, AETHER));
            cx.canvas.text(
                &format!("{}  {}", b.mana, cx.text.get("tal.mana")),
                SMALL,
                at + Vec2::X * 235.,
                Align::Left,
                lit(AETHER_PALE),
            );
        }
        for i in 0..3 {
            let (key, amount, tint) = if i == 2 {
                if b.mana_key {
                    ("tal.blue", b.flasks.to_string(), AETHER_PALE)
                } else if p.vials > 0 {
                    ("tal.red", p.vials.to_string(), PEARL)
                } else {
                    continue;
                }
            } else if let Some(t) = b.slots[i] {
                if t == Talent::Echo && p.companion > 0. {
                    (t.label(), format!("{:.0} s", p.companion.ceil()), LAVENDER)
                } else {
                    (
                        t.label(),
                        t.cost().to_string(),
                        if b.mana >= t.cost() { PEARL } else { MUTED },
                    )
                }
            } else {
                continue;
            };
            let at = Vec2::new(2. * mid - left, bottom - 47. + 39. * i as f32);
            cx.canvas.add(
                Shape::rect(Rect::new(at.x - 425., at.y - 20., 445., 40.))
                    .soft(10.)
                    .gradient(INK.fade(0.01), INK.fade(0.77), Vec2::X),
            );
            let label = format!(
                "[ {} ]   {}    {}",
                binding(cx.device, i),
                cx.text.get(key),
                amount
            );
            cx.canvas
                .text_fit(&label, VALUE, at, Align::Right, lit(tint), 396.);
        }
    }

    fn draw_vials(&self, cx: &mut HudCx<'_>, at: Vec2) {
        let count = self.vials.unwrap_or(0);
        let drawn = count.min(5);
        for i in 0..drawn {
            let pop = if i + 1 == drawn { self.vial_flash } else { 0.0 };
            let center = at + Vec2::new(19.0 * f32::from(i), 0.0);
            let half = Vec2::new(5.5, 9.5) * (1.0 + 0.5 * pop);
            cx.canvas.add(
                Shape::diamond(center, half)
                    .gradient(AETHER_PALE.mix(PEARL, pop), AETHER.fade(0.55), Vec2::Y)
                    .border(1.2, PEARL.fade(0.9)),
            );
        }
        if count > 5 {
            let label = format!("+{}", count - 5);
            let place = at + Vec2::new(19.0 * 5.0, 0.0);
            cx.canvas.text(
                &label,
                SMALL,
                place,
                Align::Left,
                Ink::from(PEARL).halo(0.8),
            );
        }
    }

    /// Thin ring beside Silver; warmer and restless as the air runs out.
    fn draw_oxygen(&mut self, cx: &mut HudCx<'_>) {
        let target = f32::from(u8::from(cx.model.oxygen.is_some()));
        let shown = self.oxygen.step(target, Feel::ENTER, cx.dt).clamp(0.0, 1.0);
        if let Some(oxygen) = cx.model.oxygen {
            self.last_oxygen = oxygen.clamp(0.0, 1.0);
        }
        if shown < 0.01 {
            return;
        }
        let left = self.last_oxygen;
        let danger = smooth(0.4, 0.15, left);
        let shake = (cx.time * 9.0).sin() * 0.5 + 0.5;
        let anchor = cx
            .view
            .project(cx.model.player_anchor + glam::Vec3::Y * 0.5);
        let (at, _) = cx.view.clamp(anchor, Vec2::splat(140.0));
        // Prompts live on her right, so the ring takes the left.
        let at = at + Vec2::new(-118.0, -36.0);
        let radius = 25.0 * lerp(0.6, 1.0, shown) * (1.0 + 0.07 * danger * shake);
        let color = AETHER_PALE.mix(CORAL, danger);
        let saved = cx.canvas.push(Vec2::ZERO, shown);
        cx.canvas
            .add(Shape::circle(at, radius).soft(9.0).fill(INK.fade(0.4)));
        cx.canvas
            .add(Shape::ring(at, radius, 3.4).fill(PEARL.fade(0.2)));
        let sweep = std::f32::consts::TAU * left;
        cx.canvas
            .add(Shape::arc(at, radius, 3.4, 0.0, sweep).fill(color));
        // Bubbles: two circles say "air" in every language.
        cx.canvas
            .add(Shape::circle(at + Vec2::new(-2.5, 2.5), 6.0).border(1.6, color));
        cx.canvas
            .add(Shape::circle(at + Vec2::new(6.0, -5.5), 3.0).border(1.4, color));
        cx.canvas.pop(saved);
    }
}

/// Iris is always available. Only the two weapons have buttons.
fn weapon_buttons(styles_unlocked: u8) -> &'static [(CombatStyle, Buttons)] {
    const WEAPONS: &[(CombatStyle, Buttons)] = &[
        (CombatStyle::Sword, Buttons::SWORD),
        (CombatStyle::Pistols, Buttons::PISTOLS),
    ];
    let count = usize::from(styles_unlocked.saturating_sub(1));
    &WEAPONS[..count.min(WEAPONS.len())]
}

fn draw_style(cx: &mut HudCx<'_>, selected: CombatStyle) {
    use CombatStyle::{Pistols, Sword, Unarmed};
    let label = cx.text.get(match selected {
        Unarmed => "combat.unarmed",
        Sword => "combat.sword",
        Pistols => "combat.pistols",
    });
    let caption;
    let label = if selected == Pistols {
        use slm_core::ui_model::PISTOL_CAPACITY;
        caption = if let Some(progress) = cx.model.reload {
            format!("{}  {:.0}%", cx.text.get("combat.reload"), progress * 100.0)
        } else {
            format!("{label}  {}/{PISTOL_CAPACITY}", cx.model.rounds)
        };
        caption.as_str()
    } else {
        label
    };
    let h = if cx.device == InputDevice::KeyboardMouse {
        36.0
    } else {
        40.0
    };
    let mut x = 0.0;
    for &(style, button) in weapon_buttons(cx.model.styles_unlocked) {
        let glyph = glyphs::for_button(button, cx.device);
        let w = glyphs::width(cx.canvas, glyph, cx.device, h);
        let center = Vec2::X * (x + w * 0.5);
        let active = selected == style;
        if active {
            let rim = Rect::centered(center, Vec2::new(w, h)).grow(2.0);
            cx.canvas.add(Shape::round(rim, 10.0).border(2.0, AETHER));
        }
        let saved = cx.canvas.push(Vec2::ZERO, if active { 1.0 } else { 0.6 });
        glyphs::draw(cx.canvas, glyph, cx.device, center, h);
        cx.canvas.pop(saved);
        x += w + 10.0;
    }
    let at = Vec2::X * (x + 4.0);
    let width = cx.canvas.measure(label, VALUE).min(HEALTH_WIDTH - at.x);
    let shade = Rect::centered(at + Vec2::X * width * 0.5, Vec2::new(width + 14.0, 26.0));
    cx.canvas
        .add(Shape::round(shade, 12.0).soft(16.0).fill(INK.fade(0.56)));
    cx.canvas.text_fit(
        label,
        VALUE,
        at,
        Align::Left,
        Ink::from(PEARL).halo(0.9),
        width,
    );
}

type Fill = (crate::draw::Color, crate::draw::Color);

/// Slim bar with a slanted end. `at` is the middle of its left edge.
fn bar(cx: &mut HudCx<'_>, at: Vec2, width: f32, height: f32, fill: f32, trail: f32, colors: Fill) {
    let rect = Rect::new(at.x, at.y - height * 0.5, width, height);
    let shape = |r: Rect| Shape::cut(r, height * 0.95, [0.0, 0.0, 1.0, 0.0]);
    cx.canvas
        .add(shape(rect.grow(1.0)).soft(6.0).fill(BLACK.fade(0.42)));
    cx.canvas.add(
        shape(rect)
            .fill(INK.fade(0.6))
            .border(1.0, SILVER.fade(0.4)),
    );
    if trail > fill + 0.004 {
        let part = Rect::new(rect.min.x, rect.min.y, width * trail, height);
        cx.canvas.add(shape(part).fill(CORAL.fade(0.9)));
    }
    if fill > 0.004 {
        let part = Rect::new(rect.min.x, rect.min.y, width * fill, height);
        cx.canvas
            .add(shape(part).gradient(colors.0, colors.1, Vec2::X));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_style_indicator_only_offers_unlocked_weapons() {
        assert!(weapon_buttons(1).is_empty());
        assert_eq!(weapon_buttons(2), &[(CombatStyle::Sword, Buttons::SWORD)]);
        assert_eq!(
            weapon_buttons(3),
            &[
                (CombatStyle::Sword, Buttons::SWORD),
                (CombatStyle::Pistols, Buttons::PISTOLS)
            ]
        );
    }

    fn run(meter: &mut Meter, value: f32, wanted: bool, seconds: f32) -> f32 {
        let mut shown = 0.0;
        for _ in 0..(seconds * 60.0) as i32 {
            shown = meter.step(value, wanted, 1.0 / 60.0).0;
        }
        shown
    }

    #[test]
    fn meters_stay_hidden_until_something_happens() {
        let mut meter = Meter::default();
        assert!(
            run(&mut meter, 0.7, false, 1.0) < 0.01,
            "the first value is not news"
        );
        assert!(
            run(&mut meter, 0.6, false, 0.6) > 0.8,
            "a change shows the bar"
        );
        assert!(
            run(&mut meter, 0.6, false, 8.0) < 0.03,
            "and it leaves again"
        );
        assert!(run(&mut meter, 0.6, true, 1.0) > 0.9, "combat keeps it");
    }

    #[test]
    fn trail_lags_behind_losses_and_never_shows_gains() {
        let mut meter = Meter::default();
        run(&mut meter, 1.0, true, 0.5);
        let (_, fill, trail) = (0..20)
            .map(|_| meter.step(0.5, true, 1.0 / 60.0))
            .last()
            .unwrap();
        assert!(trail > fill + 0.2);
        run(&mut meter, 0.5, true, 2.0);
        let (_, fill, trail) = meter.step(0.9, true, 1.0 / 60.0);
        assert!(trail - fill < 0.01);
    }
}
