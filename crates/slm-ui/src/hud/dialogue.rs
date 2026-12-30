//! Conversations use a side panel. Public notices use the same controls on paper.
use super::HudCx;
use crate::{
    draw::{Align, Color, Ink, Rect, Shape},
    glyphs,
    text::{Family, Style},
    theme::*,
};
use glam::Vec2;

pub fn draw(cx: &mut HudCx<'_>) {
    let m = cx.model.conversation.as_ref().unwrap();
    let c = &mut *cx.canvas;
    let paper = m.notice;
    let size = c.size;
    let w = if paper {
        814.
    } else {
        (size.x * 0.45).clamp(660., 812.)
    }
    .min(size.x - 80.);
    let x = if paper {
        (size.x - w) * 0.5
    } else {
        size.x - w - size.x * 0.045
    };
    let text = Style::new(Family::Body, 31.).leading(1.35);
    let block = c.layout(cx.text.get(m.line), text, w - 118.);
    let h = 294. + block.height + 73. * m.choices.len() as f32;
    let y = (size.y - h) * 0.5;
    let frame = Rect::new(x, y, w, h);
    let at = |dx, dy| Vec2::new(x + dx, y + dy);
    let umber = Color::hex(0x46281d);
    let accent = if paper { Color::hex(0x904328) } else { GOLD };
    let ink = if paper { umber } else { PEARL };
    if paper {
        c.add(Shape::rect(Rect::new(0., 0., size.x, size.y)).fill(INK.fade(0.68)));
        for (dx, dy) in [(-11., 10.), (9., 6.)] {
            c.add(
                Shape::rect(Rect::new(x + dx, y + dy, w, h))
                    .fill(Color::hex(0xb69162))
                    .border(2., umber),
            );
        }
        c.add(Shape::rect(frame).gradient(Color::hex(0xfff2cf), Color::hex(0xe5c697), Vec2::Y));
        let seal = at(w * 0.5, 2.);
        c.add(Shape::ring(seal, 33., 33.).fill(Color::hex(0x902d20)));
        c.add(Shape::ring(seal, 26., 2.).fill(GOLD));
        c.add(Shape::star(seal, Vec2::new(15., 21.)).fill(GOLD));
    } else {
        c.add(Shape::rect(Rect::new(0., 0., size.x, size.y)).gradient(
            INK.fade(0.),
            INK.fade(0.6),
            Vec2::X,
        ));
        c.add(
            Shape::round(frame, 12.)
                .gradient(GLASS.fade(0.98), INK.fade(0.96), Vec2::Y)
                .border(1.5, GOLD.fade(0.62)),
        );
    }
    c.add(
        Shape::round(Rect::new(x + 12., y + 12., w - 24., h - 24.), 5.)
            .border(1., accent.fade(0.48)),
    );
    for dx in [12., w - 12.] {
        for dy in [12., h - 12.] {
            c.add(Shape::diamond(at(dx, dy), Vec2::splat(5.)).fill(accent));
        }
    }
    let label = if paper { "job.guild" } else { "iria.role" };
    c.text(
        cx.text.get(label),
        SECTION,
        at(55., 61.),
        Align::Left,
        accent,
    );
    c.text_fit(
        cx.text.get(m.title),
        HEADING,
        at(54., 108.),
        Align::Left,
        ink,
        w - 110.,
    );
    c.add(Shape::line(at(57., 151.), at(w - 57., 151.), 1.).fill(accent.fade(0.6)));
    c.add(Shape::star(at(59., 151.), Vec2::new(12., 7.)).fill(accent));
    c.block(&block, at(57., 174.), Align::Left, Ink::from(ink), |_| {
        (Vec2::ZERO, 1.)
    });
    for (i, key) in m.choices.iter().enumerate() {
        let cy = 234. + block.height + 73. * i as f32;
        let selected = i == m.selected;
        let tone = if selected && paper {
            PEARL
        } else if selected {
            GOLD
        } else {
            ink
        };
        if selected {
            c.add(
                Shape::round(Rect::new(x + 41., y + cy - 31., w - 82., 62.), 5.)
                    .gradient(
                        if paper { umber } else { GOLD.fade(0.2) },
                        if paper { accent } else { GOLD.fade(0.045) },
                        Vec2::X,
                    )
                    .border(1.4, accent.fade(0.8)),
            );
        }
        c.add(Shape::diamond(at(73., cy), Vec2::splat(10.)).border(1.6, tone.fade(0.82)));
        if selected {
            c.add(Shape::diamond(at(73., cy), Vec2::splat(5.)).fill(tone));
        }
        c.text_fit(
            cx.text.get(key),
            Style::new(Family::Strong, 26.),
            at(103., cy),
            Align::Left,
            tone,
            w - 164.,
        );
    }
    for (dx, g, key) in [
        (73., glyphs::accept(cx.device), "job.select"),
        (w * 0.54, glyphs::back(cx.device), "job.exit"),
    ] {
        glyphs::draw(c, g, cx.device, at(dx, h - 53.), 34.);
        c.text(
            cx.text.get(key),
            LABEL,
            at(dx + 36., h - 53.),
            Align::Left,
            ink,
        );
    }
}
