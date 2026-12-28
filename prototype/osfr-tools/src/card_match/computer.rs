//! A computer player at a card table. It sits in a seat like anybody, has no window, and is told
//! only what its seat may choose now ([`Game::options`](super::Game::options)). It plays by chance.
use super::{Options, Seed};
use crate::{card_game::MIN_DECK_CARDS, card_rules::table::Dice};
use std::collections::BTreeSet;

/// (R) It waits this long before each choice, so that a person can follow.
const PAUSE_MS: std::ops::Range<u64> = 1_000..2_000;
/// (R) Cards and abilities it uses in one turn at most; then it only ends and passes.
const MOST_PLAYS: usize = 40;

/// What a computer player plays with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opponent {
    pub cards: Vec<i32>,
    /// `cards` is no deck: each match draws one of them, two copies of a card as in the starter decks.
    pub drawn: bool,
}

pub(crate) struct Computer {
    /// Which of those on offer it is.
    pub(crate) which: usize,
    plays: Opponent,
    /// The deck of its match.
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
    pub(crate) fn new(which: usize, plays: Opponent) -> Self {
        Self { which, plays, deck: Vec::new(), dice: Dice::new(Seed::default()), turn: 0, used: BTreeSet::new(), due_ms: None }
    }

    /// Gets ready for the match with this secret: all its chances follow from it.
    pub(crate) fn begin(&mut self, seed: Seed) {
        self.dice = Dice::new(seed.map(|byte| !byte));
        self.deck = self.plays.cards.clone();
        if self.plays.drawn {
            self.dice.shuffle(&mut self.deck);
            self.deck.truncate(MIN_DECK_CARDS / 2);
            self.deck.extend_from_within(..);
        }
    }

    /// When it chooses, if the game waits for it since `now_ms` or longer.
    pub(crate) fn due(&mut self, now_ms: u64) -> u64 {
        if let Some(due_ms) = self.due_ms {
            return due_ms;
        }
        let pause = PAUSE_MS.start + self.dice.below((PAUSE_MS.end - PAUSE_MS.start) as usize) as u64;
        *self.due_ms.insert(now_ms + pause)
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
