//! Who is speaking right now. Lines never block anything: they overlap with play and each other's
//! importance decides who gives way.

use std::collections::VecDeque;

use slm_core::events::GameEvent;
use slm_core::math::Rng;
use slm_core::ui_model::Subtitle;

use super::script::{Cue, Exchange, Pick, Priority, ScriptLine, script};

/// Silence between two exchanges.
const BREATH: f32 = 0.35;
/// How long a comment waits for its turn before it is no longer worth saying.
const COMMENT_PATIENCE: f32 = 6.0;
/// The same for a piece of advice she needs right now.
const ADVICE_PATIENCE: f32 = 20.0;
/// Barks keep this distance from anything said before.
const BARK_REST: f32 = 2.5;

/// An exchange being performed or waiting for it.
struct Turn {
    exchange: &'static Exchange,
    /// Lines still to be said, first one next.
    lines: VecDeque<&'static ScriptLine>,
    /// Seconds until the next line; runs only on stage.
    pause: f32,
    waited: f32,
}

struct Spoken {
    line: &'static ScriptLine,
    time: f32,
}

/// Advice for a fight goes before everything that was waiting.
fn is_advice(cue: Cue) -> bool {
    use slm_level::Lesson::{Dodge, Parry};
    matches!(
        cue,
        Cue::Echo(Parry) | Cue::Stuck(Parry | Dodge) | Cue::StuckOnShield
    )
}

pub struct Voice {
    current: Option<Turn>,
    waiting: Vec<Turn>,
    line: Option<Spoken>,
    /// Exchanges already heard, and the last pick of those that choose one line.
    heard: Vec<Cue>,
    last_pick: Vec<(Cue, usize)>,
    /// Seconds until cues with a rhythm of their own may be used again.
    resting: Vec<(Cue, f32)>,
    silence: f32,
    rng: Rng,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            current: None,
            waiting: Vec::new(),
            line: None,
            heard: Vec::new(),
            last_pick: Vec::new(),
            resting: Vec::new(),
            silence: BARK_REST,
            rng: Rng::new(0x51_7E12),
        }
    }
}

impl Voice {
    /// Something happened. Returns whether anybody will talk about it.
    pub fn cue(&mut self, cue: Cue) -> bool {
        let Some(exchange) = script().iter().find(|e| e.on == cue) else {
            return false;
        };
        let resting = self.resting.iter().any(|(c, _)| *c == cue);
        if resting || exchange.once && self.heard.contains(&cue) {
            return false;
        }
        let busy = self.current.as_ref().map(|t| t.exchange.priority);
        let bark = exchange.priority == Priority::Bark;
        if bark && (busy.is_some() || self.silence < BARK_REST) {
            return false;
        }
        self.heard.push(cue);
        if exchange.every > 0.0 {
            self.resting.push((cue, exchange.every));
        }
        let lines = match exchange.pick {
            Pick::All => exchange.lines.iter().collect(),
            Pick::One => VecDeque::from([&exchange.lines[self.pick(exchange)]]),
        };
        let turn = Turn {
            exchange,
            pause: exchange.lines[0].delay,
            lines,
            waited: 0.0,
        };
        if busy.is_none_or(|b| b < exchange.priority) {
            // The sentence on screen is finished first; the rest of a comment is dropped.
            self.current = Some(turn);
        } else {
            self.waiting.push(turn);
        }
        true
    }

    fn pick(&mut self, exchange: &Exchange) -> usize {
        let count = exchange.lines.len();
        let last = self.last_pick.iter().position(|(c, _)| *c == exchange.on);
        let mut index = (self.rng.unit() * count as f32) as usize % count;
        if let Some(slot) = last {
            if index == self.last_pick[slot].1 {
                index = (index + 1) % count;
            }
            self.last_pick[slot].1 = index;
        } else {
            self.last_pick.push((exchange.on, index));
        }
        index
    }

    /// Slips one line of `cue` into the conversation going on, right after the current sentence.
    pub fn interject(&mut self, cue: Cue) {
        let Some(exchange) = script().iter().find(|e| e.on == cue) else {
            return;
        };
        if self.heard.contains(&cue) {
            return;
        }
        let index = self.pick(exchange);
        if let Some(turn) = &mut self.current {
            self.heard.push(cue);
            turn.lines.push_front(&exchange.lines[index]);
        }
    }

    /// Gets to the point: only the last line of the conversation is left.
    pub fn hurry(&mut self, cue: Cue) {
        if let Some(turn) = self.current.as_mut().filter(|t| t.exchange.on == cue) {
            let skipped = turn.lines.len().saturating_sub(1);
            turn.lines.drain(..skipped);
        }
    }

    /// The moment of `cue` has passed: what was left of it is not said any more. The sentence on
    /// screen is finished.
    pub fn drop_rest(&mut self, cue: Cue) {
        self.waiting.retain(|t| t.exchange.on != cue);
        self.current.take_if(|t| t.exchange.on == cue);
    }

    /// Something much bigger happens: not even the sentence on screen matters.
    pub fn cut(&mut self, cue: Cue) {
        self.drop_rest(cue);
        self.line.take_if(|s| {
            script()
                .iter()
                .any(|e| e.on == cue && e.lines.iter().any(|l| std::ptr::eq(l, s.line)))
        });
    }

    /// Seconds without anybody speaking; zero while a conversation is under way.
    pub fn quiet_for(&self) -> f32 {
        match self.current.is_some() || !self.waiting.is_empty() {
            true => 0.0,
            false => self.silence,
        }
    }

    /// True while the exchange of `cue` is being performed or still waiting.
    pub fn pending(&self, cue: Cue) -> bool {
        self.current
            .iter()
            .chain(&self.waiting)
            .any(|t| t.exchange.on == cue)
    }

    /// True once the exchange of `cue` has been performed to the end.
    pub fn has_told(&self, cue: Cue) -> bool {
        self.heard.contains(&cue) && !self.pending(cue)
    }

    /// Whatever was being said no longer matters.
    pub fn hush(&mut self) {
        self.current = None;
        self.line = None;
        self.waiting.clear();
    }

    pub fn step(&mut self, events: &mut Vec<GameEvent>, dt: f32) {
        for turn in &mut self.waiting {
            turn.waited += dt;
        }
        self.resting.retain_mut(|(_, left)| {
            *left -= dt;
            *left > 0.0
        });
        self.waiting.retain(|t| {
            let patience = match is_advice(t.exchange.on) {
                true => ADVICE_PATIENCE,
                false => COMMENT_PATIENCE,
            };
            t.exchange.priority == Priority::Story || t.waited < patience
        });

        if let Some(spoken) = &mut self.line {
            spoken.time += dt;
            self.silence = 0.0;
            if spoken.time < spoken.line.duration {
                return;
            }
            self.line = None;
            if let Some(next) = self.current.as_ref().and_then(|t| t.lines.front()) {
                let pause = next.delay;
                self.current.iter_mut().for_each(|t| t.pause = pause);
            }
        } else {
            self.silence += dt;
        }

        if self.current.as_ref().is_some_and(|t| t.lines.is_empty()) {
            self.current = None;
        }
        if self.current.is_none() && self.silence >= BREATH {
            // The most important first, then the one that has waited longest.
            let next = self
                .waiting
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| {
                    let rank = |t: &Turn| (is_advice(t.exchange.on), t.exchange.priority, t.waited);
                    rank(a).partial_cmp(&rank(b)).expect("times are finite")
                })
                .map(|(i, _)| i);
            self.current = next.map(|i| self.waiting.remove(i));
        }
        let Some(turn) = &mut self.current else {
            return;
        };
        turn.pause -= dt;
        if turn.pause > 0.0 {
            return;
        }
        let line = turn.lines.pop_front().expect("empty turns were dropped");
        self.line = Some(Spoken { line, time: 0.0 });
        events.push(GameEvent::Line {
            key: &line.key,
            speaker: line.speaker,
        });
    }

    pub fn subtitle(&self) -> Option<Subtitle> {
        self.line.as_ref().map(|s| Subtitle {
            speaker: s.line.speaker,
            key: &s.line.key,
            time: s.time,
            duration: s.line.duration,
        })
    }

    pub fn speaker(&self) -> Option<slm_core::ui_model::Speaker> {
        self.line.as_ref().map(|s| s.line.speaker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STEP;

    /// Runs until the voice is silent; returns `(start time, key)` of everything said.
    fn listen(voice: &mut Voice, seconds: f32) -> Vec<(f32, &'static str)> {
        let mut said = Vec::new();
        let mut events = Vec::new();
        for i in 0..(seconds / STEP) as usize {
            voice.step(&mut events, STEP);
            for event in events.drain(..) {
                if let GameEvent::Line { key, .. } = event {
                    said.push((i as f32 * STEP, key));
                }
            }
        }
        said
    }

    fn exchange(cue: Cue) -> &'static Exchange {
        script()
            .iter()
            .find(|e| e.on == cue)
            .expect("cue is scripted")
    }

    #[test]
    fn conversations_keep_order_and_never_overlap() {
        let mut voice = Voice::default();
        assert!(voice.cue(Cue::Soren));
        let said = listen(&mut voice, 90.0);
        let lines = &exchange(Cue::Soren).lines;
        assert_eq!(said.len(), lines.len());
        for (i, line) in lines.iter().enumerate() {
            assert_eq!(said[i].1, line.key);
            if i > 0 {
                assert!(said[i].0 - said[i - 1].0 >= lines[i - 1].duration);
            }
        }
        assert!(!voice.pending(Cue::Soren) && voice.subtitle().is_none());
        assert!(!voice.cue(Cue::Soren), "told only once");
    }

    #[test]
    fn story_goes_first_and_barks_give_way() {
        let mut voice = Voice::default();
        assert!(voice.cue(Cue::Garden));
        listen(&mut voice, exchange(Cue::Garden).lines[0].delay + 0.5);
        assert!(voice.subtitle().is_some());
        assert!(!voice.cue(Cue::TrooperAlert), "nobody barks over a line");
        assert!(voice.cue(Cue::Soren));
        assert!(voice.pending(Cue::Soren) && !voice.pending(Cue::Garden));
        // The sentence she had started is not cut.
        assert_eq!(
            voice.subtitle().unwrap().key,
            exchange(Cue::Garden).lines[0].key
        );
        assert_eq!(
            listen(&mut voice, 6.0)[0].1,
            exchange(Cue::Soren).lines[0].key
        );
    }

    #[test]
    fn barks_vary() {
        let mut voice = Voice::default();
        let mut last = "";
        for _ in 0..8 {
            assert!(voice.cue(Cue::TrooperAlert));
            let said = listen(&mut voice, 12.0);
            assert_eq!(said.len(), 1);
            assert_ne!(said[0].1, last);
            last = said[0].1;
        }
    }
}
