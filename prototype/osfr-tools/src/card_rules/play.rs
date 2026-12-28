//! One match as the server runs it. Both windows work the game out for themselves, step by step
//! with the server. They wait for it only where chance or a hidden card comes in, and tell it what
//! their player chooses. So the server deals and draws, passes a choice on once it is that
//! player's to make, and says what a card is only to the player who may know.
//!
//! The order of the messages is the original's own: its practice games run the same engine as a
//! server inside `FreeRealmsTCG.dll`, and were watched doing so. [`super::replay`] holds whole games
//! of it against this one.
use super::{
    known,
    run::{CHOOSING, DRAWING, FIRST_BUTTON, Input, Kept, Run, SECOND_BUTTON, Stop, WATCHER, player},
    script::{Scripts, Value},
    table::{Dice, Table},
    world::{NO_EVENT, World, prop},
};
use crate::{
    card_match::{
        Choice, Feats, Game, Options, Rules, Seed, Step,
        wire::{self, Place},
    },
    card_service::{class_id, put_headers},
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
};

/// The avatar card's key 91329.
const FIRST_HAND: usize = 6;
/// A match that has not ended by then has no winner.
const LAST_TURN: u32 = 200;
/// (R) More choices than any turn can need. Who played more cards in such a turn loses the match.
const MAX_CHOICES: usize = 500;

/// The part of the game before the first turn, and the event of the first hand.
const BEFORE_PLAY: i32 = 41;
const FIRST_HAND_SHOWN: i32 = 90_421;

/// The original rules, for matches between two players.
pub struct Duels {
    scripts: Arc<Scripts>,
    /// The cards that can be played as their scripts say. Every other card is refused by name.
    known: BTreeSet<i32>,
}

impl Duels {
    pub fn new(scripts: Scripts) -> Self {
        Self { known: known::known(&scripts), scripts: Arc::new(scripts) }
    }

    #[cfg(test)]
    pub(super) fn unplayable_cards(&self, deck: &[i32]) -> BTreeSet<i32> {
        deck.iter().filter(|card| !self.known.contains(card)).copied().collect()
    }
}

impl Rules for Duels {
    fn unplayable(&self, deck: &[i32]) -> Vec<String> {
        let unknown: BTreeSet<i32> =
            deck.iter().filter(|card| !self.known.contains(card)).copied().collect();
        let name = |card| known::name(&self.scripts, card).unwrap_or_else(|| format!("card {card}"));
        unknown.into_iter().map(name).collect()
    }

    fn sphere(&self, deck: &[i32]) -> i32 {
        let sphere = |card: &i32| match self.scripts.cards.get(card)?.props.get(&prop::SPHERE)? {
            Value::Int(sphere) => Some(*sphere),
            _ => None,
        };
        crate::card_events::deck_sphere(deck.iter().map(|card| sphere(card).unwrap_or(0)))
    }

    fn deal(&self, decks: [Vec<i32>; 2], _: [i32; 2], game_id: i32, seed: Seed) -> Box<dyn Game> {
        Box::new(Duel::new(Arc::clone(&self.scripts), decks, game_id, seed))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Now {
    /// Which windows have said that their empty game stands.
    Opening([bool; 2]),
    /// This seat keeps its first hand or changes it.
    FirstHand(usize),
    /// `seat`'s turn, waiting for a choice of `asked`.
    Turn { seat: usize, asked: usize },
    Over(Option<usize>),
}

pub(super) struct Duel {
    id: i32,
    /// The match as it stood when the turn began.
    pub(super) start: Run,
    /// The choices made since, and how much of what they brought about has been sent.
    chosen: Vec<(usize, Input)>,
    sent: usize,
    /// The places the turn went through so far, to go on from.
    trail: Vec<Arc<Kept>>,
    /// The match as it waits for the next choice.
    waiting: Option<Run>,
    now: Now,
    /// Choices a turn may have; one with more is ended by the server.
    most: usize,
    cut_short: bool,
    feats: [Feats; 2],
    /// All that each window was sent (the last is [`WATCHER`]'s), and among it that window's own
    /// choices with how often it must be told them. A window that comes back after a lost line
    /// plays the match again from this.
    history: [Vec<(Option<usize>, Vec<u8>)>; 3],
    /// The same number for the last choice.
    last: usize,
    /// While it does, it says its own choices again: these are still to come.
    repeats: [VecDeque<Vec<u8>>; 2],
}

type Bodies = [Vec<Vec<u8>>; 3];

impl Duel {
    pub(super) fn new(scripts: Arc<Scripts>, decks: [Vec<i32>; 2], id: i32, seed: Seed) -> Self {
        let mut dice = Dice::new(seed);
        let table = Table::new(decks, 0, &mut dice);
        let world = World {
            scripts,
            table,
            set: BTreeMap::new(),
            grants: Vec::new(),
            taken: Vec::new(),
            modifiers: Vec::new(),
            revealed: Vec::new(),
            turn: 0,
            active: 0,
        };
        Self {
            id,
            start: Run::new(world, dice, id),
            chosen: Vec::new(),
            sent: 0,
            trail: Vec::new(),
            waiting: None,
            now: Now::Opening([false; 2]),
            most: MAX_CHOICES,
            cut_short: false,
            feats: Default::default(),
            history: Default::default(),
            last: 1,
            repeats: Default::default(),
        }
    }

    /// The match as it stands, or as it ended.
    #[cfg(test)]
    pub(super) fn here(&self) -> Run {
        let mut run = self.start.clone();
        let seat = match self.now {
            Now::Turn { seat, .. } => Some(seat),
            // Its last turn; the seats take turns from the first one on.
            Now::Over(_) if run.world.turn < LAST_TURN => Some(run.world.turn as usize % 2),
            _ => None,
        };
        if let Some(seat) = seat {
            let _ = run.turn(seat, &self.chosen);
        }
        run
    }

    /// The next choice plays its whole turn from the start.
    #[cfg(test)]
    pub(super) fn forget(&mut self) {
        self.trail.clear();
    }

    #[cfg(test)]
    pub(super) fn over(&self) -> bool {
        matches!(self.now, Now::Over(_))
    }

    /// Every answer ends here, so that a step always says whom the game waits for.
    fn step(&self, to: Bodies) -> Step {
        let waiting = match self.now {
            Now::Opening(ready) => ready.map(|ready| !ready),
            Now::FirstHand(seat) | Now::Turn { asked: seat, .. } => [0, 1].map(|each| each == seat),
            Now::Over(_) => [false; 2],
        };
        let result = match self.now {
            Now::Over(winner) => Some(winner),
            _ => None,
        };
        Step { to, waiting, result, cut_short: self.cut_short }
    }

    fn first_hand(&mut self, seat: usize, event: i32, to: &mut Bodies) {
        let place = Place { state: DRAWING, part: BEFORE_PLAY, event };
        let start = self.start.said.len();
        self.start.deal(seat, FIRST_HAND, place);
        for (window, body) in self.start.said.drain(start..) {
            to[window].push(body);
        }
    }

    fn ask_first_hand(&mut self, seat: usize, to: &mut Bodies) {
        self.now = Now::FirstHand(seat);
        let place = Place { state: CHOOSING, part: BEFORE_PLAY, event: FIRST_HAND_SHOWN };
        for window in to {
            window.push(wire::choice(player(seat), self.id, place));
        }
    }

    fn deal(&mut self) -> Bodies {
        let mut to = Bodies::default();
        for (window, messages) in to.iter_mut().enumerate() {
            for seat in 0..2 {
                let cards = self.start.world.table.deck_list(seat, window);
                messages.push(wire::deck_for(player(seat), self.id, &cards));
            }
        }
        for seat in 0..2 {
            self.first_hand(seat, NO_EVENT, &mut to);
        }
        self.ask_first_hand(0, &mut to);
        to
    }

    fn start_turn(&mut self, seat: usize, to: &mut Bodies) {
        self.chosen.clear();
        self.trail.clear();
        self.sent = 0;
        self.now = Now::Turn { seat, asked: seat };
        if self.start.world.turn >= LAST_TURN {
            self.now = Now::Over(None);
        } else {
            self.go_on(seat, to);
        }
    }

    /// Plays `seat`'s turn as far as the choices go. False if the last one was not to be made;
    /// then nothing has changed.
    fn go_on(&mut self, seat: usize, to: &mut Bodies) -> bool {
        let mut run = self.start.clone();
        run.trail = self.trail.clone();
        let end = run.turn(seat, &self.chosen);
        if end == Err(Stop::Refused) {
            return false;
        }
        self.trail = std::mem::take(&mut run.trail);
        self.waiting = None;
        if !self.chosen.is_empty() {
            self.last = run.repeats;
        }
        self.feats = run.feats_so_far(if let Err(Stop::Won(winner)) = end { Some(winner) } else { None });
        let old = self.sent.saturating_sub(run.left_out).min(run.said.len());
        for (window, body) in run.said.drain(old..) {
            to[window].push(body);
            self.sent += 1;
        }
        match end {
            Ok(()) => {
                self.start = run;
                self.start_turn(1 - seat, to);
            }
            Err(Stop::Wait(asked)) => (self.now, self.waiting) = (Now::Turn { seat, asked }, Some(run)),
            Err(Stop::Won(winner)) => self.now = Now::Over(Some(winner)),
            Err(Stop::Refused) => return false,
        }
        true
    }

    /// The seat with fewer cards played in this turn; `None` if both played as many. Passing does
    /// not count: whoever makes a turn long also makes the other one answer each time.
    fn who_played_less(&self) -> Option<usize> {
        let [one, two] = [0, 1].map(|seat| {
            let played = |(by, input): &&(usize, Input)| *by == seat && matches!(input, Input::Play { .. });
            self.chosen.iter().filter(played).count()
        });
        (one != two).then_some(usize::from(two < one))
    }

    /// `seat` answers whether to keep the first hand.
    fn keep_or_change(&mut self, seat: usize, input: Input, to: &mut Bodies) -> bool {
        let Input::Button { button, state: CHOOSING, .. } = input else {
            return false;
        };
        if !matches!(button, FIRST_BUTTON | SECOND_BUTTON) {
            return false;
        }
        for other in [1 - seat, WATCHER] {
            to[other].push(wire::button(player(seat), self.id, [button, 0, CHOOSING]));
        }
        if button == FIRST_BUTTON {
            self.start.world.table.hand_to_deck(seat, &mut self.start.dice);
            self.first_hand(seat, FIRST_HAND_SHOWN, to);
        }
        if seat == 0 {
            self.ask_first_hand(1, to);
        } else {
            self.start_turn(0, to);
        }
        true
    }
}

impl Game for Duel {
    fn open(&mut self) -> Step {
        self.step(Bodies::default())
    }

    /// A choice from before the line was lost is not made a second time. The window says all of
    /// them before its player can do anything, so the first other one is new.
    fn said_again(&mut self, seat: usize, body: &[u8]) -> bool {
        let choices = [wire::PLAY_CARD, wire::CARD_PICKED, wire::BUTTON_PRESSED];
        if !class_id(body).is_ok_and(|class| choices.contains(&class)) {
            return false;
        }
        let repeats = &mut self.repeats[seat];
        match repeats.iter().position(|old| old == body) {
            Some(at) => {
                repeats.drain(..=at);
                true
            }
            None => {
                repeats.clear();
                false
            }
        }
    }

    fn act(&mut self, seat: usize, body: &[u8]) -> Option<Step> {
        let class = class_id(body).ok()?;
        let mut to = Bodies::default();
        self.last = 1;
        let done = match self.now {
            Now::Opening(mut ready) if class == wire::READY_FOR_START => {
                ready[seat] = true;
                self.now = Now::Opening(ready);
                if ready == [true; 2] {
                    to = self.deal();
                }
                true
            }
            Now::FirstHand(asked) if asked == seat => {
                self.keep_or_change(seat, Input::read(class, body)?, &mut to)
            }
            Now::Turn { seat: active, asked } if asked == seat => {
                self.chosen.push((seat, Input::read(class, body)?));
                let done = self.go_on(active, &mut to);
                if !done {
                    self.chosen.pop();
                } else if self.chosen.len() >= self.most && !matches!(self.now, Now::Over(_)) {
                    (self.now, self.cut_short) = (Now::Over(self.who_played_less()), true);
                }
                done
            }
            _ => false,
        };
        if !done {
            return None;
        }
        if class != wire::READY_FOR_START {
            self.history[seat].push((Some(self.last), body.to_vec()));
        }
        for (history, new) in self.history.iter_mut().zip(&to) {
            history.extend(new.iter().map(|body| (None, body.clone())));
        }
        Some(self.step(to))
    }

    fn options(&self, seat: usize) -> Options {
        let one = |body| Choice { body, uses: None };
        let press = |button| one(wire::button(player(seat), self.id, [button, 0, CHOOSING]));
        let all = match self.now {
            Now::Opening(ready) if !ready[seat] => {
                let mut body = Vec::new();
                put_headers(&mut body, wire::READY_FOR_START, 2);
                vec![one(body)]
            }
            Now::FirstHand(asked) if asked == seat => vec![press(FIRST_BUTTON), press(SECOND_BUTTON)],
            Now::Turn { asked, .. } if asked == seat => {
                self.waiting.as_ref().map(|run| run.options(seat)).unwrap_or_default()
            }
            _ => Vec::new(),
        };
        Options { turn: self.waiting.as_ref().map_or(0, |run| run.world.turn), all }
    }

    fn feats(&self) -> [Feats; 2] {
        self.feats.clone()
    }

    fn resume(&mut self, seat: usize) -> Option<Vec<Vec<u8>>> {
        let history = self.history.get(seat)?;
        if let Some(repeats) = self.repeats.get_mut(seat) {
            let own = history.iter().filter(|(own, _)| own.is_some());
            *repeats = own.map(|(_, body)| body.clone()).collect();
        }
        Some(history.iter().flat_map(|(own, body)| vec![body.clone(); own.unwrap_or(1)]).collect())
    }
}

/// Two computer players play the match to its end; all that was chosen. A choice that is refused
/// is a fault. `whole` is the same match, and plays the whole turn again at each choice.
#[cfg(test)]
pub(super) fn play_out(duel: &mut Duel, whole: &mut Duel, seed: Seed) -> Vec<Vec<u8>> {
    use crate::card_match::computer::Computer;
    let mut players = [seed, seed.map(|byte| byte ^ 0x55)].map(|seed| Computer::new(Vec::new(), seed));
    let (mut step, mut made) = (duel.open(), Vec::new());
    assert_eq!(step, whole.open());
    while step.result.is_none() {
        let seat = step.waiting.iter().position(|waits| *waits).unwrap();
        let body = players[seat].choose(duel.options(seat)).expect("nothing to do");
        step = duel.act(seat, &body).unwrap_or_else(|| panic!("refused after {} choices: {body:?}", made.len()));
        whole.forget();
        assert_eq!(Some(&step), whole.act(seat, &body).as_ref(), "after {} choices", made.len());
        made.push(body);
    }
    assert!(!step.cut_short);
    made
}

#[cfg(test)]
mod tests {
    use super::super::{
        run::{self, key},
        script::{Action, Card, Map, Math, Node, Op, Value},
        world::{READY, at, kind, prop},
    };
    use super::*;
    use crate::card_service::Reader;

    const PLAYING: i32 = 247;
    const ENDS_A_TURN: usize = 3;
    /// Our own way into the inventory, and its rule.
    const HIDE: i32 = 77;

    const DECKS: [i32; 2] = [100_000_000, 200_000_000];

    /// Scripts of our own with the shape of the original's: a turn that draws and lets its player
    /// act three times, and cards that can only go face down into the inventory.
    fn scripts() -> Scripts {
        let node = |op| Node { keys: Map::new(), filters: Map::new(), left: None, right: None, op };
        let act = |target, key, value| {
            let op = Op::Action { target, event: 0, phase: 0, force: false, prop: 0 };
            Node { keys: Map::from([(key, value)]), ..node(op) }
        };
        let of = |prop, area| {
            node(Op::Value { prop, node_prop: 0, area: 0, value: Value::Nothing, extra: [0, area] })
        };
        let act_now = || Value::Node(Box::new(act(run::DO_STEP, 34, Value::Int(run::PLAYING))));
        let first = Node {
            left: Some(Box::new(Node {
                left: Some(Box::new(of(prop::TURN, at::THIS))),
                right: Some(Box::new(node(Op::Value {
                    prop: 0,
                    node_prop: 0,
                    area: 0,
                    value: Value::Int(1),
                    extra: [0; 2],
                }))),
                ..node(Op::Math(Math::Gt))
            })),
            right: Some(Box::new(act(run::DRAW, 49, Value::Int(2)))),
            ..node(Op::IfThen { condition: None })
        };
        let to_avatar = Node {
            keys: Map::from([(47, Value::Node(Box::new(of(prop::NUMBER, at::OWN_AVATAR))))]),
            ..node(Op::SetEnvironment { area: 1, text: String::new(), extra: [0; 2] })
        };
        let mut scripts = Scripts::default();
        scripts.rules.insert(1_000_113, Some(first));
        scripts.rules.insert(1_000_114, Some(act(run::IN_ORDER, 28, Value::List(vec![act_now(), act_now()]))));
        scripts.rules.insert(1_000_115, Some(act(run::DO_STEP, 34, Value::Int(run::PLAYING))));
        scripts.rules.insert(HIDE, Some(to_avatar));
        let set = [(key::SORT, 1), (key::PART, 90_066), (key::EVENT, 27), (key::CONDITION, HIDE), (key::GROUP, run::TO_INVENTORY)];
        let props = set.map(|(key, value)| (key, Value::Int(value))).into();
        scripts.actions.insert(HIDE, Action { id: HIDE, props, ..Action::default() });
        for id in DECKS.into_iter().flat_map(|first| first..first + 45) {
            let props = Map::from([
                (prop::KIND, Value::Int(kind::CREATURE)),
                (prop::PLAYS, Value::Ints(vec![HIDE])),
            ]);
            scripts.cards.insert(id, Card { id, props, ..Card::default() });
        }
        scripts
    }

    fn duel() -> Duel {
        duel_with(scripts())
    }

    fn duel_with(scripts: Scripts) -> Duel {
        let decks = DECKS.map(|first| (first..first + 45).collect());
        Duel::new(Arc::new(scripts), decks, 1, [7; 32])
    }

    /// One action as a rule.
    fn acts(target: i32, name: i32, keys: Vec<(i32, Value)>) -> Node {
        let op = Op::Action { target, event: 0, phase: 0, force: false, prop: name };
        Node { keys: keys.into_iter().collect(), filters: Map::new(), left: None, right: None, op }
    }

    fn ready() -> Vec<u8> {
        let mut body = Vec::new();
        put_headers(&mut body, wire::READY_FOR_START, 2);
        body
    }

    fn press(button: i32, turn: i32, state: i32) -> Vec<u8> {
        wire::button(1, 1, [button, turn, state])
    }

    fn ints(body: &[u8]) -> Vec<i32> {
        let mut reader = Reader::new(body);
        std::iter::from_fn(|| (!reader.finished()).then(|| reader.int().unwrap())).collect()
    }

    /// Plays from the start through `turns` turns and gives everything each window was sent.
    fn play(duel: &mut Duel, turns: usize) -> Bodies {
        let mut sent = Bodies::default();
        let mut act = |duel: &mut Duel, seat: usize, body: Vec<u8>| {
            let step = duel.act(seat, &body).unwrap();
            for (all, new) in sent.iter_mut().zip(step.to) {
                all.extend(new);
            }
            step.waiting
        };
        act(duel, 1, ready());
        assert_eq!(act(duel, 0, ready()), [true, false]);
        assert_eq!(act(duel, 0, press(FIRST_BUTTON, 0, CHOOSING)), [false, true]);
        assert_eq!(act(duel, 1, press(SECOND_BUTTON, 0, CHOOSING)), [true, false]);
        for turn in 0..turns {
            let card = duel.start.world.hand(turn % 2)[0];
            act(duel, turn % 2, wire::play(1, 1, card, 0, None, HIDE));
            for _ in 0..ENDS_A_TURN {
                let end = press(FIRST_BUTTON, turn as i32 + 1, PLAYING);
                act(duel, turn % 2, end);
            }
        }
        sent
    }

    #[test]
    fn a_card_window_never_learns_the_other_players_cards() {
        let mut duel = duel();
        let sent = play(&mut duel, 6);
        for (seat, bodies) in sent.iter().take(2).enumerate() {
            let own = DECKS[seat]..DECKS[seat] + 45;
            let other = DECKS[1 - seat]..DECKS[1 - seat] + 45;
            let all: Vec<i32> = bodies.iter().flat_map(|body| ints(body)).collect();
            assert!(all.iter().any(|value| own.contains(value)));
            assert!(!all.iter().any(|value| other.contains(value)));
        }
        // Who only watches sees neither, but every choice.
        let all: Vec<i32> = sent[WATCHER].iter().flat_map(|body| ints(body)).collect();
        assert!(!all.iter().any(|value| DECKS.iter().any(|first| (*first..first + 45).contains(value))));
        let choices = |bodies: &Vec<Vec<u8>>| bodies.iter().filter(|body| [59, 60, 62].contains(&class_id(body).unwrap())).count();
        assert_eq!(choices(&sent[WATCHER]), choices(&sent[0]) + choices(&sent[1]));
        assert_eq!(duel.resume(WATCHER).unwrap(), sent[WATCHER], "who comes later learns no more");
        // The third turn is player 1's; the other window is told the turn, not the player.
        assert!(sent[1].contains(&wire::button(1, 1, [FIRST_BUTTON, 3, PLAYING])));
    }

    #[test]
    fn a_card_command_out_of_turn_changes_nothing() {
        let mut duel = duel();
        assert!(duel.act(0, &press(SECOND_BUTTON, 0, CHOOSING)).is_none(), "nothing was dealt yet");
        play(&mut duel, 1);
        let state = |duel: &Duel| {
            let left = [0, 1].map(|seat| duel.start.world.table.left_in_deck(seat));
            (duel.now, duel.start.world.turn, duel.chosen.len(), left)
        };
        let before = state(&duel);
        let hand = |duel: &Duel, seat| duel.start.world.hand(seat)[0];
        let theirs = hand(&duel, 0);
        let deck = duel.start.world.table.places(1).deck;
        let in_deck = *duel.start.world.table.inside(deck).last().unwrap();
        for (seat, body) in [
            (0, press(FIRST_BUTTON, 2, PLAYING)),
            (1, press(FIRST_BUTTON, 1, PLAYING)),
            (1, press(SECOND_BUTTON, 2, PLAYING)),
            (1, press(FIRST_BUTTON, 0, CHOOSING)),
            (1, ready()),
            (1, wire::play(2, 1, theirs, 0, None, HIDE)),
            (1, wire::play(2, 1, in_deck, 0, None, HIDE)),
            (1, wire::picked(2, 1, theirs, 0, 1)),
            (1, press(FIRST_BUTTON, 2, PLAYING)[..9].to_vec()),
        ] {
            assert!(duel.act(seat, &body).is_none());
        }
        assert_eq!(before, state(&duel));
    }

    /// Seen in the client: it plays its history again and sends its own choices in it.
    #[test]
    fn a_window_that_comes_back_does_not_make_its_choices_twice() {
        let mut duel = duel();
        play(&mut duel, 1);
        let end = press(FIRST_BUTTON, 2, PLAYING);
        assert!(duel.act(1, &end).is_some());
        let history = duel.resume(1).unwrap();
        assert!(history.contains(&end));
        assert!(duel.said_again(1, &press(SECOND_BUTTON, 0, CHOOSING)));
        assert!(duel.said_again(1, &end), "the turn waits for just such a choice");
        assert!(!duel.said_again(1, &end) && duel.act(1, &end).is_some(), "but only a new one makes it");
    }

    #[test]
    fn a_losing_player_cannot_make_a_draw_with_a_turn_that_never_ends() {
        let end = |cards: usize| {
            let mut duel = duel();
            play(&mut duel, 1);
            duel.most = 2;
            let card = duel.start.world.hand(1)[0];
            let pass = press(FIRST_BUTTON, 2, PLAYING);
            let first = if cards == 1 { wire::play(2, 1, card, 0, None, HIDE) } else { pass.clone() };
            assert_eq!(duel.act(1, &first).unwrap().result, None);
            let step = duel.act(1, &pass).unwrap();
            assert!(step.cut_short);
            step.result
        };
        assert_eq!(end(1), Some(Some(0)), "who made the turn long loses");
        assert_eq!(end(0), Some(None), "neither did more");
    }

    const ASKS: i32 = 78;
    const TELLS: i32 = 79;

    /// Abilities that make both players choose, within each other.
    fn asking() -> Scripts {
        let mut scripts = scripts();
        let nothing = || acts(run::IN_ORDER, 0, vec![]);
        let tell = || {
            let who = Map::from([(0, at::THIS), (1, at::THIS), (2, run::event::MOVED)].map(|(key, value)| (key, Value::Int(value))));
            acts(run::TELL, 0, vec![(0, Value::Map(who))])
        };
        let list = [tell(), nothing()].map(|node| Value::Node(Box::new(node))).into();
        scripts.rules.insert(ASKS, Some(acts(run::YES_OR_NO, 0, vec![(28, Value::List(list))])));
        scripts.rules.insert(TELLS, Some(tell()));
        for (id, event) in [(ASKS, run::event::MOVED), (TELLS, NO_EVENT)] {
            let props = [(key::SORT, 4), (key::EVENT, event), (key::USES, 1), (key::EFFECT, id)];
            let props = props.map(|(key, value)| (key, Value::Int(value))).into();
            scripts.actions.insert(id, Action { id, props, ..Action::default() });
        }
        let one = duel();
        let avatar = |seat| one.start.world.table.archetype(one.start.world.avatar(seat)).unwrap();
        for id in [avatar(0), avatar(1)] {
            let props = Map::from([(prop::ABILITIES, Value::Ints(vec![ASKS, TELLS]))]);
            scripts.cards.insert(id, Card { id, props, ..Card::default() });
        }
        scripts
    }

    /// Matches of chance, with choices within choices: going on from a kept place says to the byte
    /// what the whole turn played again says, and refuses the same.
    #[test]
    fn a_turn_goes_on_as_if_it_had_been_played_from_its_start() {
        let scripts = asking();
        let (mut made, mut refused, mut deepest) = (0, 0, 0);
        for seed in 0..5 {
            let mut dice = Dice::new([seed; 32]);
            let [mut going_on, mut whole] = [(); 2].map(|()| duel_with(scripts.clone()));
            for duel in [&mut going_on, &mut whole] {
                play(duel, 0);
            }
            for _ in 0..150 {
                let Now::Turn { asked, .. } = going_on.now else { break };
                let world = &going_on.start.world;
                let (me, turn) = (player(asked), world.turn as i32 + 1);
                let mut tries: Vec<Vec<u8>> = [PLAYING, CHOOSING, 90_023, 250]
                    .iter()
                    .flat_map(|state| [1, 2].map(|button| wire::button(me, 1, [button, turn, *state])))
                    .collect();
                tries.extend([ASKS, TELLS].map(|way| wire::play(me, 1, world.avatar(asked), 0, None, way)));
                tries.extend(world.hand(asked).iter().map(|card| wire::play(me, 1, *card, 0, None, HIDE)));
                dice.shuffle(&mut tries);
                let took = tries.iter().any(|body| {
                    whole.forget();
                    let step = going_on.act(asked, body);
                    assert_eq!(step, whole.act(asked, body), "seed {seed} after {made} choices");
                    refused += usize::from(step.is_none());
                    step.is_some()
                });
                assert!(took, "seed {seed}: nothing to do after {made} choices");
                made += 1;
                deepest = deepest.max(going_on.trail.len());
            }
            assert_eq!(going_on.history, whole.history);
        }
        assert!(made > 500 && refused > 1000 && deepest > 3, "{made} made, {refused} refused, {deepest} deep");
    }

    #[test]
    fn two_computer_players_play_every_match_to_its_end() {
        let scripts = asking();
        let play = |seed| {
            let [mut duel, mut whole] = [(); 2].map(|()| duel_with(scripts.clone()));
            for duel in [&mut duel, &mut whole] {
                duel.start.world.turn = LAST_TURN - 30;
            }
            play_out(&mut duel, &mut whole, [seed; 32])
        };
        for seed in 0..40 {
            assert!(play(seed).len() > 100);
        }
        assert!(play(1) == play(1), "the same seed, another match");
    }

    /// The other window drops an answer that names another turn, and is out of step from then on.
    #[test]
    fn a_yes_or_no_that_names_another_turn_is_refused() {
        let mut scripts = scripts();
        let nothing = || Value::Node(Box::new(acts(run::IN_ORDER, 0, vec![])));
        let ask = acts(run::YES_OR_NO, 0, vec![(28, Value::List(vec![nothing(), nothing()]))]);
        scripts.rules.insert(1_000_113, Some(ask));
        let mut duel = duel_with(scripts);
        play(&mut duel, 0);
        for turn in [0, 2, -1] {
            assert!(duel.act(0, &press(SECOND_BUTTON, turn, CHOOSING)).is_none());
        }
        let step = duel.act(0, &press(SECOND_BUTTON, 1, CHOOSING)).unwrap();
        assert_eq!(step.to[1][0], press(SECOND_BUTTON, 1, CHOOSING));
    }

    /// An ability that causes what it answers. The stack is that of a Windows program's main thread.
    #[test]
    fn card_effects_without_end_are_a_panic_and_not_the_end_of_the_server() {
        let mut scripts = scripts();
        let ready = || acts(at::OWN_AVATAR, prop::STATE, vec![(run::SET, Value::Int(READY))]);
        const AGAIN: i32 = 78;
        scripts.rules.insert(AGAIN, Some(ready()));
        scripts.rules.insert(1_000_113, Some(ready()));
        let set = [(key::SORT, 4), (key::AUTOMATIC, 1), (key::EVENT, run::event::EACH), (key::EFFECT, AGAIN)];
        let props = set.map(|(key, value)| (key, Value::Int(value))).into();
        scripts.actions.insert(AGAIN, Action { id: AGAIN, props, ..Action::default() });
        let avatar = duel().start.world.table.archetype(duel().start.world.avatar(0)).unwrap();
        let props = Map::from([(prop::ABILITIES, Value::Ints(vec![AGAIN]))]);
        scripts.cards.insert(avatar, Card { id: avatar, props, ..Card::default() });
        let run = move || play(&mut duel_with(scripts), 0);
        let thread = std::thread::Builder::new().stack_size(1 << 20).spawn(run).unwrap();
        let fault = thread.join().unwrap_err();
        assert!(fault.downcast_ref::<String>().unwrap().starts_with("card effects without end"));
    }

    /// Bytes the original engine wrote in its own practice game (number 1).
    #[test]
    fn card_play_messages_are_the_originals() {
        let hex = |body: Vec<u8>| body.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let place = Place { state: DRAWING, part: BEFORE_PLAY, event: NO_EVENT };
        let cards = [1_000_012, 1_000_040, 1_000_009, 1_000_010, 1_000_036, 1_000_020];
        assert_eq!(
            hex(wire::introduce(2, 1, 2_000_039, 100_010_193)),
            "280302280302280302020100000201000200674ae801618d605f00"
        );
        let drawn = hex(wire::drawn(1, 1, 6, &cards, place));
        assert!(drawn.starts_with("2f03032f03032f0303010100000201000200002601040d01020006010000260104060106"), "{drawn}");
        assert!(drawn.ends_with("49fa1529022b01"), "{drawn}");
        let choice = Place { state: CHOOSING, part: BEFORE_PLAY, event: FIRST_HAND_SHOWN };
        assert_eq!(
            hex(wire::choice(1, 1, choice)),
            "2f03032f03032f0303010100000201000200002601040201000026010402010022102902451316"
        );
        assert_eq!(
            hex(wire::button(1, 1, [2, 0, CHOOSING])),
            "2e03032e03032e030301010000020100020002002210"
        );
        assert_eq!(
            hex(wire::play(1, 1, 1_000_011, 100_009_946, Some((1_000_055, 100_008_463)), 62_443_520)),
            "2b03032b03032b03030101000002010002004b24f46a7d605f004727f46f20605f00010000000060008d3b0100"
        );
        assert_eq!(
            hex(wire::picked(1, 1, 2_000_015, 100_009_951, 2)),
            "2c03032c03032c03030101000002010002006f48e8016f7d605f000200"
        );
        assert_eq!(
            hex(wire::answer(2, 1, 90_067, Place { state: 90_023, part: 90_067, event: 90_423 })),
            "2f03032f03032f03030201000002010002000026010402010100260104020143fd1547fa1543fd15471316"
        );
        let point = Place { state: 90_028, part: 90_067, event: NO_EVENT };
        assert_eq!(
            hex(wire::turned_up(1, 1, &[1_000_050], point)),
            "2f03032f03032f0303010100000201000200002601040601014227f4014cfa1543fd152b01"
        );
        let deck = hex(wire::deck_for(2, 1, &[100_010_010]));
        assert_eq!(
            deck,
            concat!(
                "2a03022a03022a030202010000020100020000000042f9150d42f9150d000000000000000000",
                "016a81605f00",
                "0000000000000001",
                "44fa150744fa150700000101000000",
            )
        );
    }
}
