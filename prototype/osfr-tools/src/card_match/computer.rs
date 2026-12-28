//! A computer player at a card table. It sits in a seat like anybody, has no window, and is told
//! only what its seat may choose now ([`Game::options`](super::Game::options)). It plays by chance.
use super::{Options, Seed};
use crate::card_rules::table::Dice;
use std::collections::BTreeSet;

/// (R) It waits this long before each choice, so that a person can follow.
const PAUSE_MS: std::ops::Range<u64> = 1_000..2_000;
/// (R) Cards and abilities it uses in one turn at most; then it only ends and passes.
const MOST_PLAYS: usize = 40;

pub(crate) struct Computer {
    pub(crate) deck: Vec<i32>,
    /// Not the match's own dice: what it chooses must say nothing about the cards to come.
    dice: Dice,
    turn: u32,
    /// What it used in this turn. Some abilities are free, and could be used without end.
    used: BTreeSet<(i32, i32)>,
    /// When it makes the choice the game waits for.
    pub(crate) due_ms: Option<u64>,
}

impl Computer {
    pub(crate) fn new(deck: Vec<i32>, seed: Seed) -> Self {
        let dice = Dice::new(seed.map(|byte| !byte));
        Self { deck, dice, turn: 0, used: BTreeSet::new(), due_ms: None }
    }

    /// When it chooses, if the game waits for it since `now_ms` or longer.
    pub(crate) fn due(&mut self, now_ms: u64) -> u64 {
        let pause = PAUSE_MS.start + self.dice.below((PAUSE_MS.end - PAUSE_MS.start) as usize) as u64;
        *self.due_ms.get_or_insert(now_ms + pause)
    }

    /// One of the options: a card or an ability if it can use one, else whatever there is.
    pub(crate) fn choose(&mut self, options: Options) -> Option<Vec<u8>> {
        self.due_ms = None;
        if self.turn != options.turn {
            (self.turn, self.used) = (options.turn, BTreeSet::new());
        }
        let (mut plays, mut rest): (Vec<_>, Vec<_>) = options.all.into_iter().partition(|one| one.uses.is_some());
        plays.retain(|one| one.uses.is_some_and(|uses| !self.used.contains(&uses)));
        let from = if plays.is_empty() || self.used.len() >= MOST_PLAYS { &mut rest } else { &mut plays };
        if from.is_empty() {
            return None;
        }
        let one = from.swap_remove(self.dice.below(from.len()));
        self.used.extend(one.uses);
        Some(one.body)
    }
}
