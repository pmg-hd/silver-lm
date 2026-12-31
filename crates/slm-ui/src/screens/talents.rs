//! Three small constellations. The game validates every transaction, even
//! when a button was enabled on the frame just before it was pressed.
use crate::{
    UiCommand,
    draw::{Align, Color, Rect, Shape},
    glyphs,
    theme::*,
    widgets::{self, Cx, Hint},
};
use glam::Vec2;
use slm_core::{
    audio::UiSound,
    input::InputDevice,
    talents::{Action, PRICES, Palette, TREE, Talent},
};
use std::f32::consts::TAU;

const COLORS: [Color; 3] = [LAVENDER, AETHER, GOLD];
const STANCES: [&str; 3] = ["combat.unarmed", "combat.sword", "combat.pistols"];
const TABS: [&str; 3] = ["tal.title", "tal.gear", "tal.shop"];

#[derive(Default)]
pub struct Panel {
    tab: usize,
    branch: usize,
    node: usize,
    row: usize,
    confirm: bool,
}

pub fn binding(device: InputDevice, i: usize) -> &'static str {
    match device {
        InputDevice::KeyboardMouse => ["Z", "X", "V"][i],
        InputDevice::XboxPad => ["View + X", "View + Y", "↑"][i],
        InputDevice::PlayStationPad => ["Create + □", "Create + △", "↑"][i],
    }
}

fn button(cx: &mut Cx<'_>, p: Vec2, w: f32, s: &str, focus: bool, on: bool) -> bool {
    let rect = Rect::centered(p, Vec2::new(w, 62.));
    let hover = cx.hover(rect);
    let bright = on && focus;
    let rim = if bright {
        GOLD
    } else if hover && on {
        AETHER_PALE
    } else if focus {
        SILVER
    } else {
        MUTED.fade(0.42)
    };
    cx.canvas.add(
        Shape::cut(rect, 13., [1.; 4])
            .gradient(if bright { GOLD.fade(0.26) } else { GLASS }, INK, Vec2::Y)
            .border(if focus { 2. } else { 1. }, rim),
    );
    if bright {
        for s in [-1., 1.] {
            cx.canvas
                .add(Shape::star(p + Vec2::X * w * 0.5 * s, Vec2::new(8., 14.)).fill(PEARL));
        }
    }
    cx.canvas.text_fit(
        s,
        VALUE,
        p,
        Align::Center,
        if on { PEARL } else { MUTED },
        w - 40.,
    );
    hover && on && cx.intent.click
}

// Draw the same sigils on the tree, equipped seals and shop inventory.
fn seal(cx: &mut Cx<'_>, p: Vec2, r: f32, index: usize, ink: Color) {
    let u = Vec2::X * r;
    let v = Vec2::Y * r;
    let c = &mut cx.canvas;
    match index {
        0 | 1 => {
            for s in [-1., 1.] {
                let center = p + u * s * 0.32;
                c.add(Shape::ring(center - v * 0.27, r * 0.245, 2.6).fill(ink));
                c.add(
                    Shape::arc(center + v * 0.44, r * 0.36, 3., TAU * 0.54, TAU * 0.42).fill(ink),
                );
            }
            if index == 1 {
                c.add(Shape::star(p - v * 0.75, Vec2::splat(r * 0.31)).fill(ink));
            }
        }
        2 => {
            for j in 0..3 {
                let a = p + v * (j as f32 - 1.) * 0.39;
                c.add(Shape::line(a - u * 0.69, a + u * (0.49 - j as f32 * 0.21), 3.).fill(ink));
                c.add(
                    Shape::arc(
                        a + u * (0.49 - j as f32 * 0.21) - v * 0.17,
                        r * 0.17,
                        3.,
                        -TAU * 0.36,
                        TAU * 0.62,
                    )
                    .fill(ink),
                );
            }
        }
        3 | 4 => {
            for i in 0..6 {
                let d = Vec2::from_angle(TAU * i as f32 / 6.) * r;
                c.add(Shape::line(p, p + d * 0.82, 2.6).fill(ink));
                for side in [-1., 1.] {
                    c.add(
                        Shape::line(p + d * 0.39, p + d * 0.6 + d.perp() * 0.19 * side, 2.4)
                            .fill(ink),
                    );
                }
            }
            if index == 4 {
                c.add(Shape::ring(p, r * 0.95, 1.8).fill(ink));
            }
        }
        5 => {
            for a in [-0.63f32, 0.63] {
                let d = Vec2::from_angle(a) * r;
                c.add(
                    Shape::diamond(p - d.perp() * 0.22, Vec2::new(r * 0.11, r * 0.67))
                        .rotate(a)
                        .fill(ink),
                );
                c.add(
                    Shape::line(
                        p + d.perp() * 0.34 - d * 0.29,
                        p + d.perp() * 0.34 + d * 0.29,
                        3.,
                    )
                    .fill(ink),
                );
                c.add(Shape::line(p + d.perp() * 0.28, p + d.perp() * 0.78, 3.).fill(ink));
            }
        }
        6 | 7 => {
            let n = if index == 6 { 3 } else { 5 };
            for j in 0..n {
                let a = (j as f32 - (n - 1) as f32 * 0.5) * 0.43;
                let d = Vec2::from_angle(a).perp() * r;
                c.add(Shape::line(p + v * 0.72, p + v * 0.72 - d * 1.22, 2.4).fill(ink));
                c.add(
                    Shape::diamond(p + v * 0.72 - d * 1.37, Vec2::new(0.11 * r, 0.29 * r))
                        .rotate(a)
                        .fill(ink),
                );
            }
        }
        8 => {
            c.add(Shape::ring(p, r * 0.62, 2.6).fill(ink));
            for d in [u, v, -u, -v] {
                c.add(Shape::line(p + d * 0.47, p + d * 0.87, 2.6).fill(ink));
            }
            c.add(Shape::circle(p, 0.14 * r).fill(ink));
        }
        9 | 10 => {
            c.add(
                Shape::circle(p + v * 0.18, r * 0.5)
                    .gradient(ink.fade(0.1), ink, Vec2::Y)
                    .border(2., PEARL),
            );
            for s in [-1., 1.] {
                c.add(
                    Shape::line(p - v * 0.32 + u * s * 0.16, p - v * 0.67 + u * s * 0.16, 3.)
                        .fill(ink),
                );
            }
            c.add(Shape::line(p - v * 0.67 - u * 0.23, p - v * 0.67 + u * 0.23, 5.).fill(GOLD));
            c.add(Shape::star(p + v * 0.18, Vec2::splat(r * 0.24)).fill(PEARL));
        }
        _ => {
            c.add(
                Shape::diamond(p, Vec2::new(r * 0.43, r * 0.8))
                    .gradient(PEARL, ink, Vec2::X)
                    .border(2., GOLD),
            );
            c.add(Shape::star(p + u * 0.32 - v * 0.38, Vec2::splat(r * 0.3)).fill(PEARL));
        }
    }
}

fn medallion(
    cx: &mut Cx<'_>,
    p: Vec2,
    r: f32,
    index: usize,
    tint: Color,
    owned: bool,
    selected: bool,
) {
    let color = if owned { tint } else { MUTED };
    let pulse = (cx.time * 2.6).sin();
    if selected || owned {
        cx.canvas.add(
            Shape::circle(p, r * 1.05)
                .soft(r * 0.82)
                .fill(tint.fade(if selected { 0.29 } else { 0.13 }))
                .glow(),
        );
    }
    cx.canvas.add(
        Shape::circle(p, r)
            .gradient(
                INK,
                color.mix(INK, if owned { 0.65 } else { 0.88 }),
                Vec2::Y,
            )
            .border(1.7, color),
    );
    cx.canvas
        .add(Shape::ring(p, r - 6., 1.).fill(color.fade(0.48)));
    if selected {
        for j in 0..4 {
            let a = j as f32 * TAU * 0.25;
            cx.canvas
                .add(Shape::arc(p, r + 7., 2., a + 0.17, 1.23).fill(GOLD));
            let d = p + Vec2::from_angle(a) * (r + 8.);
            cx.canvas
                .add(Shape::star(d, Vec2::splat(8. + pulse * 1.7)).fill(PEARL));
        }
    }
    seal(
        cx,
        p,
        r * 0.72,
        index,
        if selected && !owned { PEARL } else { color },
    );
}

impl Panel {
    pub fn new(shop: bool) -> Self {
        Self {
            tab: if shop { 2 } else { 0 },
            ..Default::default()
        }
    }
    pub fn run(&mut self, cx: &mut Cx<'_>, p: Palette) -> bool {
        let intent = cx.intent;
        let mid = cx.canvas.size * 0.5;
        let at = |x, y: f32| mid + Vec2::new(x, y - 540.);
        widgets::veil(cx.canvas, 0.86);
        // Slow parallax against the live, frosted scene.
        for i in 0..102 {
            let x = (i * 893 % 1597) as f32 - 800.;
            let y = (i * 347 % 811) as f32 + 121.;
            let t = i as f32 + cx.time * 0.65;
            let pt = at(x, y) + cx.parallax * 8. + Vec2::Y * 4. * t.sin();
            cx.canvas.add(
                Shape::star(pt, Vec2::splat(if i % 7 == 0 { 4. } else { 2. }))
                    .fill(AETHER_PALE.fade(0.24 + 0.18 * t.cos())),
            );
        }
        let prior = (self.tab, self.branch, self.node, self.row);
        if intent.previous_tab {
            self.tab = (self.tab + 2) % 3;
        }
        if intent.next_tab {
            self.tab = (self.tab + 1) % 3;
        }
        for (i, key) in TABS.into_iter().enumerate() {
            let pt = at((i as f32 - 1.) * 270., 82.);
            let hover = cx.hover(Rect::centered(pt, Vec2::new(258., 62.)));
            if hover && intent.click {
                self.tab = i;
            }
            let active = self.tab == i;
            cx.canvas.text_fit(
                cx.text.get(key),
                MENU,
                pt,
                Align::Center,
                if active {
                    PEARL
                } else if hover {
                    GOLD
                } else {
                    MUTED
                },
                242.,
            );
            if active {
                widgets::ornament(cx.canvas, pt + Vec2::Y * 33., 111., 1.);
            }
        }
        for (i, g) in widgets::tab_glyphs(cx.device).into_iter().enumerate() {
            glyphs::draw(
                cx.canvas,
                g,
                cx.device,
                at(if i == 0 { -450. } else { 450. }, 82.),
                36.,
            );
        }
        if prior.0 != self.tab {
            self.row = 0;
            self.confirm = false;
        }
        let b = p.book;
        for (x, key, n, col) in [
            (-733., "tal.points", b.points() as u16, LAVENDER),
            (514., "tal.coins", b.coins, GOLD),
        ] {
            cx.canvas
                .add(Shape::diamond(at(x, 83.), Vec2::new(8., 14.)).gradient(PEARL, col, Vec2::Y));
            cx.canvas.text_fit(
                &format!("{}   {}", cx.text.get(key), n),
                VALUE,
                at(x + 22., 83.),
                Align::Left,
                col,
                193.,
            );
        }
        cx.canvas.hairline(
            at(-748., 151.),
            1496.,
            1.,
            SILVER.fade(0.4),
            SILVER.fade(0.25),
        );
        let hint = widgets::hints(
            cx,
            at(731., 1010.),
            &[Hint::Adjust, Hint::Select, Hint::Back],
        );
        cx.intent.accept |= hint == Some(Hint::Select) && intent.click;
        match self.tab {
            0 => self.tree(cx, p, mid),
            1 => self.gear(cx, p, mid),
            _ => self.shop(cx, p, mid),
        }
        if prior != (self.tab, self.branch, self.node, self.row) {
            cx.sound(UiSound::Move);
        }
        cx.canvas.hairline(
            at(-748., 961.),
            1496.,
            1.,
            SILVER.fade(0.32),
            SILVER.fade(0.22),
        );
        let info = if !p.safe {
            "tal.unsafe"
        } else if p.rest {
            "tal.camp"
        } else {
            "tal.where"
        };
        cx.canvas.text_fit(
            cx.text.get(info),
            SMALL,
            at(-730., 1010.),
            Align::Left,
            SILVER,
            930.,
        );
        intent.back || (hint == Some(Hint::Back) && intent.click)
    }

    fn tree(&mut self, cx: &mut Cx<'_>, p: Palette, mid: Vec2) {
        let at = |x, y: f32| mid + Vec2::new(x, y - 540.);
        let b = p.book;
        let k = cx.intent;
        if k.up || k.down {
            self.node = usize::from(self.node == 0);
        }
        if k.left || k.right {
            let step = if k.left { 5 } else { 1 };
            if self.node == 0 {
                self.branch = (self.branch + step) % 3
            } else {
                let i = (self.branch * 2 + self.node - 1 + step) % 6;
                self.branch = i / 2;
                self.node = i % 2 + 1;
            }
        }
        for (i, branch) in TREE.iter().enumerate() {
            let x = (i as f32 - 1.) * 485.;
            let tint = COLORS[i];
            cx.canvas.text_fit(
                cx.text.get(STANCES[i]),
                TAB,
                at(x, 212.),
                Align::Center,
                tint,
                410.,
            );
            let root = at(x, 336.);
            let linked = b.has(branch[0]);
            for s in [-1., 1.] {
                let child = at(x + s * 111., 559.);
                let edge = if linked { tint } else { MUTED.fade(0.34) };
                let joint = at(x + s * 111., 393.);
                cx.canvas.add(Shape::line(root, joint, 1.5).fill(edge));
                cx.canvas.add(Shape::line(joint, child, 1.5).fill(edge));
                cx.canvas
                    .add(Shape::diamond(joint, Vec2::splat(4.)).fill(edge));
                cx.canvas
                    .add(Shape::star(joint.lerp(child, 0.44), Vec2::new(6., 11.)).fill(edge));
            }
            for (j, &t) in branch.iter().enumerate() {
                let pt = if j == 0 {
                    root
                } else {
                    at(x + if j == 1 { -111. } else { 111. }, 559.)
                };
                let r = if j == 0 { 60. } else { 45. };
                let hover = cx.hover(Rect::centered(
                    pt + Vec2::Y * 16.,
                    Vec2::new(213., r * 2. + 54.),
                ));
                if hover && k.click {
                    self.branch = i;
                    self.node = j;
                }
                let active = (i, j) == (self.branch, self.node);
                medallion(cx, pt, r, t as usize, tint, b.has(t), active);
                cx.canvas.text_fit(
                    cx.text.get(t.label()),
                    VALUE,
                    pt + Vec2::Y * (r + 36.),
                    Align::Center,
                    if active || hover {
                        PEARL
                    } else if b.has(t) {
                        tint
                    } else {
                        MUTED
                    },
                    if j == 0 { 350. } else { 209. },
                );
            }
        }
        let t = TREE[self.branch][self.node];
        let can = p.safe && b.can_learn(t);
        let key = if b.has(t) {
            "tal.known"
        } else if t.parent().is_some_and(|t| !b.has(t)) {
            "tal.parent"
        } else if b.points() == 0 {
            "tal.none"
        } else {
            "tal.learn"
        };
        cx.canvas.hairline(
            at(-733., 705.),
            1466.,
            1.,
            SILVER.fade(0.32),
            SILVER.fade(0.22),
        );
        cx.canvas.text(
            cx.text.get(t.label()),
            HEADING,
            at(-699., 772.),
            Align::Left,
            PEARL,
        );
        cx.canvas.paragraph(
            cx.text.get(t.description()),
            TEXT,
            at(-699., 812.),
            935.,
            Align::Left,
            SILVER,
        );
        let mut note = if t.cost() > 0 {
            format!(
                "{} {}   /   {:.1} s",
                t.cost(),
                cx.text.get("tal.mana"),
                t.seconds()
            )
        } else {
            cx.text.get("tal.passive").to_string()
        };
        if let Some(i) = b.slots.iter().position(|&v| v == Some(t)) {
            note += &format!("   [ {} ]", binding(cx.device, i));
        }
        cx.canvas.text_fit(
            &note,
            VALUE,
            at(505., 758.),
            Align::Center,
            COLORS[self.branch],
            420.,
        );
        let label = cx.text.get(key).to_string();
        if button(cx, at(505., 833.), 385., &label, can, can) || (can && k.accept) {
            cx.out.push(UiCommand::Talent(Action::Learn(t)));
        }
        cx.canvas.text_fit(
            cx.text.get("tal.sources"),
            SMALL,
            at(-699., 919.),
            Align::Left,
            MUTED,
            1330.,
        );
    }
    fn gear(&mut self, cx: &mut Cx<'_>, p: Palette, mid: Vec2) {
        let at = |x, y: f32| mid + Vec2::new(x, y - 540.);
        let b = p.book;
        let k = cx.intent;
        if k.up || k.down {
            self.row = (self.row + if k.down { 1 } else { 4 }) % 5;
            self.confirm = false;
        }
        cx.canvas.text(
            cx.text.get("tal.gear.info"),
            LABEL,
            at(0., 219.),
            Align::Center,
            SILVER,
        );
        let list: Vec<Talent> = TREE.iter().map(|a| a[0]).filter(|&t| b.has(t)).collect();
        for i in 0..5 {
            let y = 331. + i as f32 * 123.;
            let selected = self.row == i;
            let change = selected && (k.accept || k.left || k.right);
            let (key, on) = match i {
                0 | 1 => (
                    "tal.special",
                    p.safe && list.iter().any(|t| Some(*t) != b.slots[i]),
                ),
                2 => ("tal.potion", true),
                3 => ("tal.rest", p.rest && b.mana < 100),
                _ => ("tal.reset", p.rest && b.earned() > b.points()),
            };
            let mut name = cx.text.get(key).to_string();
            if i < 3 {
                name = format!("[ {} ]    {name}", binding(cx.device, i));
            }
            cx.canvas.text_fit(
                &name,
                LABEL,
                at(-557., y),
                Align::Left,
                if selected { GOLD } else { SILVER },
                393.,
            );
            let (text, index, tint) = match i {
                0 | 1 => match b.slots[i] {
                    Some(t) => (
                        cx.text.get(t.label()).to_owned(),
                        Some(t as usize),
                        COLORS[t as usize / 3],
                    ),
                    None => (cx.text.get("tal.blank").to_owned(), None, MUTED),
                },
                2 => {
                    if b.mana_key {
                        (
                            format!("{}   × {}", cx.text.get("tal.blue"), b.flasks),
                            Some(10),
                            AETHER,
                        )
                    } else {
                        (
                            format!("{}   × {}", cx.text.get("tal.red"), p.vials),
                            Some(9),
                            CORAL,
                        )
                    }
                }
                3 => (
                    format!("{}   {} / 100", cx.text.get("tal.mana"), b.mana),
                    None,
                    AETHER,
                ),
                _ => (
                    cx.text
                        .get(if self.confirm {
                            "tal.confirm"
                        } else {
                            "tal.refund"
                        })
                        .to_owned(),
                    None,
                    GOLD,
                ),
            };
            if let Some(j) = index {
                medallion(cx, at(-65., y), 39., j, tint, true, false);
            }
            let text = if i < 3 && on {
                format!("<    {text}    >")
            } else {
                text
            };
            let clicked = button(cx, at(295., y), 511., &text, selected, on);
            if on && (clicked || change) {
                if self.row != i {
                    self.confirm = false;
                    self.row = i;
                }
                let action = match i {
                    0 | 1 => {
                        let n = list.len();
                        let idx = list
                            .iter()
                            .position(|&t| Some(t) == b.slots[i])
                            .map_or(0, |j| (j + if k.left { n - 1 } else { 1 }) % n);
                        Action::Slot(i, list[idx])
                    }
                    2 => Action::Potion(!b.mana_key),
                    3 => Action::Rest,
                    _ if k.left || k.right => continue,
                    _ if !self.confirm => {
                        self.confirm = true;
                        continue;
                    }
                    _ => {
                        self.confirm = false;
                        Action::Reset
                    }
                };
                cx.out.push(UiCommand::Talent(action));
            }
            if i == 2 {
                cx.canvas.hairline(
                    at(-567., 637.),
                    1134.,
                    1.,
                    SILVER.fade(0.3),
                    SILVER.fade(0.2),
                );
            }
        }
        cx.canvas.text_fit(
            cx.text.get("tal.casting"),
            SMALL,
            at(0., 918.),
            Align::Center,
            SILVER,
            1360.,
        );
    }
    fn shop(&mut self, cx: &mut Cx<'_>, p: Palette, mid: Vec2) {
        let at = |x, y: f32| mid + Vec2::new(x, y - 540.);
        let k = cx.intent;
        let b = p.book;
        if k.left || k.right {
            self.row = (self.row + if k.left { 2 } else { 1 }) % 3;
        }
        cx.canvas.text(
            cx.text.get("tal.market"),
            HEADING,
            at(0., 246.),
            Align::Center,
            PEARL,
        );
        for (i, price) in PRICES.into_iter().enumerate() {
            let x = (i as f32 - 1.) * 462.;
            let key = ["tal.red", "tal.blue", "tal.shard"][i];
            let info = ["tal.red.info", "tal.blue.info", "tal.shard.info"][i];
            let count = [p.vials, b.flasks, b.bought as u8][i];
            let tint = [CORAL, AETHER, LAVENDER][i];
            let card = Rect::centered(at(x, 583.), Vec2::new(416., 534.));
            if cx.hover(card) && (k.moved || k.click) {
                self.row = i;
            }
            let active = self.row == i;
            cx.canvas.add(
                Shape::cut(card, 27., [1.; 4])
                    .gradient(tint.mix(INK, 0.86), INK, Vec2::Y)
                    .border(1.5, if active { GOLD } else { tint.fade(0.35) }),
            );
            medallion(cx, at(x, 435.), 72., i + 9, tint, true, active);
            cx.canvas.text_fit(
                cx.text.get(key),
                MENU,
                at(x, 573.),
                Align::Center,
                PEARL,
                378.,
            );
            cx.canvas.paragraph(
                cx.text.get(info),
                TEXT,
                at(x, 611.),
                366.,
                Align::Center,
                SILVER,
            );
            cx.canvas.text(
                &format!("{}   {}", cx.text.get("tal.have"), count),
                SMALL,
                at(x, 712.),
                Align::Center,
                tint,
            );
            let sold = if i == 2 { b.bought } else { count == u8::MAX };
            let can = !sold && b.coins >= price && p.safe && p.market;
            let label = if sold {
                cx.text.get("tal.sold").to_string()
            } else {
                format!(
                    "{}   /   {} {}",
                    cx.text.get("tal.buy"),
                    price,
                    cx.text.get("tal.coins")
                )
            };
            if button(cx, at(x, 784.), 348., &label, active, can) || (active && can && k.accept) {
                cx.out.push(UiCommand::Talent(Action::Buy(i)));
            }
        }
        cx.canvas.text_fit(
            cx.text
                .get(if p.market { "tal.income" } else { "tal.away" }),
            LABEL,
            at(0., 912.),
            Align::Center,
            if p.market { SILVER } else { GOLD },
            1400.,
        );
    }
}
