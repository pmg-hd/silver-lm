//! Shared rules for the pause menu, runtime and checkpoint data.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Talent {
    Echo,
    Bond,
    Breath,
    Frost,
    Winter,
    Edge,
    Volley,
    Barrage,
    Focus,
}
use Talent::*;

pub const TREE: [[Talent; 3]; 3] = [
    [Echo, Bond, Breath],
    [Frost, Winter, Edge],
    [Volley, Barrage, Focus],
];
pub const CAP: u8 = 100;
pub const TRADE: u8 = 50;
pub const PRICES: [u16; 3] = [16, 12, 100];
impl Talent {
    pub fn parent(self) -> Option<Self> {
        match self {
            Bond | Breath => Some(Echo),
            Winter | Edge => Some(Frost),
            Barrage | Focus => Some(Volley),
            _ => None,
        }
    }
    pub fn cost(self) -> u8 {
        match self {
            Echo => 45,
            Frost => 25,
            Volley => 30,
            _ => 0,
        }
    }
    pub fn seconds(self) -> f32 {
        match self {
            Echo => 1.,
            Frost => 1.4,
            Volley => 0.8,
            _ => 0.,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Echo => "tal.echo",
            Bond => "tal.bond",
            Breath => "tal.breath",
            Frost => "tal.frost",
            Winter => "tal.winter",
            Edge => "tal.edge",
            Volley => "tal.volley",
            Barrage => "tal.barrage",
            Focus => "tal.focus",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Echo => "tal.echo.info",
            Bond => "tal.bond.info",
            Breath => "tal.breath.info",
            Frost => "tal.frost.info",
            Winter => "tal.winter.info",
            Edge => "tal.edge.info",
            Volley => "tal.volley.info",
            Barrage => "tal.barrage.info",
            Focus => "tal.focus.info",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Talents {
    pub dawn: bool,
    pub monsoon: bool,
    learned: u16,
    pub slots: [Option<Talent>; 2],
    pub mana: u8,
    pub springs: u8,
    pub coins: u16,
    pub flasks: u8,
    pub mana_key: bool,
    pub bought: bool,
}
impl Default for Talents {
    fn default() -> Self {
        Self {
            dawn: false,
            monsoon: false,
            learned: 0,
            slots: [None; 2],
            mana: CAP,
            springs: 0,
            coins: 0,
            flasks: 0,
            mana_key: false,
            bought: false,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Learn(Talent),
    Slot(usize, Talent),
    Reset,
    Rest,
    Potion(bool),
    Buy(usize),
}

impl Talents {
    pub fn earned(self) -> u8 {
        3 * self.dawn as u8
            + 2 * self.monsoon as u8
            + (self.springs & 3).count_ones() as u8
            + self.bought as u8
    }
    pub fn points(self) -> u8 {
        self.earned()
            .saturating_sub(self.learned.count_ones() as u8)
    }
    pub fn has(self, t: Talent) -> bool {
        self.learned & (1 << t as u8) != 0
    }
    pub fn can_learn(self, t: Talent) -> bool {
        !self.has(t) && self.points() > 0 && t.parent().is_none_or(|p| self.has(p))
    }
    pub fn learn(&mut self, t: Talent) -> bool {
        if !self.can_learn(t) {
            return false;
        }
        self.learned |= 1 << t as u8;
        if t.cost() > 0
            && let Some(s) = self.slots.iter_mut().find(|s| s.is_none())
        {
            *s = Some(t);
        }
        true
    }
    /// Swap occupied slots instead of silently unequipping the other spell.
    pub fn assign(&mut self, i: usize, t: Talent) -> bool {
        if i >= 2 || !self.has(t) || t.cost() == 0 || self.slots[i] == Some(t) {
            return false;
        }
        if self.slots[1 - i] == Some(t) {
            self.slots.swap(0, 1)
        } else {
            self.slots[i] = Some(t)
        }
        true
    }
    pub fn reset(&mut self) {
        self.learned = 0;
        self.slots = [None; 2];
    }
    pub fn normalize(&mut self) {
        self.mana = self.mana.min(CAP);
        if self.learned.count_ones() > u32::from(self.earned())
            || self.learned >= 512
            || TREE
                .into_iter()
                .flatten()
                .any(|t| self.has(t) && t.parent().is_some_and(|p| !self.has(p)))
        {
            self.reset();
        }
        self.slots = self
            .slots
            .map(|s| s.filter(|t| t.cost() > 0 && self.has(*t)));
        if self.slots[0] == self.slots[1] {
            self.slots[1] = None;
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Palette {
    pub book: Talents,
    pub rest: bool,
    pub market: bool,
    pub open_shop: bool,
    pub vials: u8,
    pub safe: bool,
    pub channel: Option<(Talent, f32)>,
    pub companion: f32,
    pub notice: Option<&'static str>,
}
