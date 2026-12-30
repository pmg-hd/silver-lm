//! Tracked objectives, contact labels and in-world guidance.
use super::HudCx;
use crate::{
    draw::{Align, Rect, Shape},
    glyphs,
    theme::*,
};
use glam::{Vec2, Vec3};
use slm_core::{input::Buttons, ui_model::ContactIcon};

pub fn draw(cx: &mut HudCx<'_>) {
    let c = &mut *cx.canvas;
    let size = c.size;
    let mut y = 94.;
    let w = 435.;
    let x = size.x - w - 54.;
    for quest in &cx.model.quests {
        let h = 74. + 39. * quest.goals.len() as f32;
        c.add(Shape::round(Rect::new(x, y, w, h), 6.).gradient(
            INK.fade(0.87),
            GLASS.fade(0.69),
            Vec2::X,
        ));
        let at = |dx, dy| Vec2::new(x + dx, y + dy);
        c.add(Shape::diamond(at(25., 32.), Vec2::new(9., 13.)).border(2., GOLD));
        c.add(Shape::star(at(25., 32.), Vec2::splat(5.)).fill(GOLD));
        c.text_fit(
            cx.text.get(quest.title),
            SPEAKER,
            at(49., 31.),
            Align::Left,
            GOLD,
            w - 147.,
        );
        c.text(
            &format!("{:.0} m", quest.distance),
            SMALL,
            at(w - 21., 32.),
            Align::Right,
            SILVER,
        );
        c.add(Shape::line(at(19., 55.), at(w - 19., 55.), 1.).fill(GOLD.fade(0.44)));
        for (row, goal) in quest.goals.iter().enumerate() {
            let done = goal.count >= goal.total;
            let ink = if done { AETHER_PALE } else { PEARL };
            let dy = 82. + row as f32 * 39.;
            c.add(
                Shape::round(Rect::new(x + 20., y + dy - 9., 18., 18.), 3.)
                    .border(1.6, ink.fade(0.8)),
            );
            if done {
                c.add(Shape::line(at(23., dy - 1.), at(29., dy + 5.), 3.).fill(AETHER));
                c.add(Shape::line(at(29., dy + 5.), at(41., dy - 11.), 3.).fill(AETHER));
            }
            c.text_fit(
                cx.text.get(goal.label),
                LABEL,
                at(54., dy),
                Align::Left,
                ink,
                w - 138.,
            );
            if goal.total > 1 {
                c.text(
                    &format!("{}/{}", goal.count, goal.total),
                    VALUE,
                    at(w - 20., dy),
                    Align::Right,
                    ink,
                );
            }
        }
        y += h + 11.;
    }
    // Keep projected contacts clear of the entire checklist, including when
    // a third goal appears on pickup. The centred interaction prompt stays fixed.
    let clear_tracker = |mut at: Vec2, half: Vec2| {
        if !cx.model.quests.is_empty()
            && at.x + half.x > x - 6.
            && at.y + half.y > 88.
            && at.y - half.y < y
        {
            at.y = y + half.y;
        }
        at
    };
    if let Some(quest) = cx
        .model
        .quests
        .iter()
        .filter(|q| q.distance > 18.)
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
    {
        let (at, _) = cx.view.clamp(
            cx.view.project(quest.target + Vec3::Y * 2.3),
            Vec2::splat(64.),
        );
        let at = clear_tracker(at, Vec2::new(13., 17.));
        c.add(
            Shape::diamond(at, Vec2::new(13., 17.))
                .fill(INK.fade(0.8))
                .border(2., GOLD),
        );
        c.add(Shape::star(at, Vec2::splat(8.)).fill(GOLD));
    }
    for contact in &cx.model.contacts {
        let p = cx.view.project(contact.at);
        if !p.visible && !contact.nearby {
            continue;
        }
        let at = if contact.nearby {
            Vec2::new(size.x * 0.5, size.y - 175.)
        } else {
            p.at
        };
        let label = cx.text.get(contact.label);
        let tone = match contact.icon {
            ContactIcon::Report => AETHER_PALE,
            ContactIcon::Idle => SILVER,
            _ => GOLD,
        };
        let w = c.measure(label, VALUE) + 87.;
        let at = if contact.nearby {
            at
        } else {
            let dx = w * 0.5 + 8.;
            clear_tracker(
                Vec2::new(at.x.clamp(dx, size.x - dx), at.y.clamp(32., size.y - 32.)),
                Vec2::new(w * 0.5, 24.),
            )
        };
        c.add(
            Shape::round(Rect::new(at.x - w * 0.5, at.y - 24., w, 48.), 9.)
                .fill(INK.fade(0.9))
                .border(1., tone.fade(0.6)),
        );
        let mark = at + Vec2::X * (28. - w * 0.5);
        if contact.nearby {
            glyphs::draw(
                c,
                glyphs::for_button(Buttons::INTERACT, cx.device),
                cx.device,
                mark,
                33.,
            );
        } else {
            c.add(Shape::diamond(mark, Vec2::new(12., 17.)).fill(tone));
            match contact.icon {
                ContactIcon::Offer | ContactIcon::Report => {
                    c.text(
                        if contact.icon == ContactIcon::Report {
                            "?"
                        } else {
                            "!"
                        },
                        VALUE,
                        mark,
                        Align::Center,
                        INK,
                    );
                }
                _ => c.add(Shape::star(mark, Vec2::new(7., 11.)).fill(INK)),
            }
        }
        c.text(label, VALUE, mark + Vec2::X * 26., Align::Left, PEARL);
    }
}
