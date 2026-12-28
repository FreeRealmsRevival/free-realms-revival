//! Card matches between two players: who sits where, the clocks, lost lines and giving up. The
//! server alone decides. A player's window is only told what that player may know, and nothing it
//! claims is taken: the account comes from its login, the deck from the server's own copy.
//!
//! This holds no rules. A [`Rules`] deals and judges the game, and hands back each player's
//! messages apart, so a hidden card cannot reach the other one by way of this file. Without one, no
//! match can be made.
//!
//! Read in the client's own copy of the server's code (`FreeRealmsTCG.dll`, see
//! `notes/Research/TCG Player Matches.md`): a player's total time runs only while the game waits
//! for them and at its end they lose (`100fe130`); a player who does nothing is warned two minutes
//! before they lose (`100fdcd0`); giving up loses (`10102ef0`). The client names no prize for a
//! match outside events, so none is paid.
use crate::card_game::{BuiltDeck, MIN_DECK_CARDS};
use crate::card_events::{self, wire as events};
use crate::card_service::{ADD_GROUPS, JOIN, class_id, join_request, member_join};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

pub(crate) mod computer;
pub mod wire;

use computer::Computer;
pub use computer::Opponent;

/// The first match's group id, above the lobbies' ([`crate::card_service::CASUAL_GROUP`]).
const FIRST_MATCH: i32 = 1_000;
/// "Timed" in the client's dialog: 30 minutes for each player (`1043dda0`).
const TIMED_MINUTES: i32 = 30;
/// The client's own warning says two minutes.
const WARNING_MS: u64 = 120_000;
/// (R) The most one look at the clocks may add: when the server itself stood still, nobody loses.
const LONGEST_STEP_MS: u64 = 10_000;
/// (R) Refused moves in a row before a window is closed. The client itself offers its player only
/// what the rules allow, and each refusal costs the server as much work as a move.
const MAX_REFUSED: u32 = 32;

const NO_RULES: &str = "Card duels between two players aren't available on this realm yet.";
const NOT_ALLOWED: &str = "This account can't play cards with other players.";
const BUSY: &str = "You're already in a match.";
const GONE: &str = "That match is over.";
const NO_WATCHING: &str = "You can't watch this match right now. If it says Play, click that again to join it.";
const NO_LONGER_WATCHING: &str = "You can't watch this match anymore.";
const ENOUGH_WATCHERS: &str = "This match already has as many watchers as it can take.";
const TOO_MANY_REFUSED: &str = "Your card window closed because it sent too many moves that aren't allowed. Open your cards again to continue the match.";
const BROKEN: &str = "The match ended because of a server problem. Nobody won.";
/// (R) "Cancel" names no match. One that comes this soon after an event's match was made was meant for
/// the match before; if not, the time for the deck ends this one.
const CANCEL_AFTER_MS: u64 = 2_000;
const NO_COMPUTER: &str = "The computer players are all busy. Try again in a few minutes.";
/// (R) How a computer player's name begins, and the first of its numbers, above any account's; the match's own is added.
/// The lobby shows two short lines of a name: with a third word before it, the deck is not seen there.
const COMPUTER: &str = "Computer";
const COMPUTER_ACCOUNT: i32 = 2_000_000_000;
const NO_PASSWORDS: &str = "You can't set a password for matches. Choose friends only instead.";

/// The waits that end a match, tunable in `card_game.json` (`launch.matches`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// (R) The original's number was a setting of its servers. The warning comes two minutes before.
    pub idle_seconds: u32,
    /// (R) How long a player's line may be gone, added up over the match.
    pub lost_line_seconds: u32,
    /// (R) From when on, of those seconds, an event's game is won by the one who stops waiting. Before
    /// that nobody wins it.
    pub event_away_seconds: u32,
    /// (R) How many may watch one match; 0: nobody.
    pub watchers: usize,
    /// (R) How many matches against a computer player may run at once. Measured with the original
    /// cards: 0.3 ms for most of a computer's choices, 1.5 ms for the longest. Ten computers that
    /// choose every 1.5 seconds have 3 ms each, so a computer half as fast still keeps their pace.
    pub computers: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { idle_seconds: 300, lost_line_seconds: 180, event_away_seconds: 60, watchers: 20, computers: 10 }
    }
}

impl Limits {
    pub fn valid(&self) -> bool {
        (180..=3_600).contains(&self.idle_seconds) && (30..=3_600).contains(&self.lost_line_seconds)
            && self.event_away_seconds <= 3_600
            && self.watchers <= 200
            && self.computers <= 200
    }
}

/// Why a player lost, with the client's numbers (267).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    GaveUp = 1,
    OutOfTime = 2,
}

/// The place of those who only watch in what a game says, after the two seats.
pub const WATCHER: usize = 2;

/// What a game answers. Messages are kept apart per seat, and the last are for the watchers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub to: [Vec<Vec<u8>>; 3],
    /// Whose word the game waits for now.
    pub waiting: [bool; 2],
    /// The winner's seat, once the rules end the game (`Some(None)`: a draw).
    pub result: Option<Option<usize>>,
    /// The server ended the game, not the rules: the windows do not know it by themselves.
    pub cut_short: bool,
}

/// A match's secret, from the system's own source. Everything drawn in the match follows from it.
pub type Seed = [u8; 32];

/// The rules engine as a match sees it.
pub trait Rules: Send + Sync {
    /// The names of the cards in `deck` that cannot be played yet. A deck with one is refused.
    fn unplayable(&self, deck: &[i32]) -> Vec<String>;
    /// The sphere more than half of `deck` belongs to, as its cards name it; 0 for none.
    fn sphere(&self, _deck: &[i32]) -> i32 {
        0
    }
    fn deal(
        &self,
        decks: [Vec<i32>; 2],
        accounts: [i32; 2],
        game_id: i32,
        seed: Seed,
    ) -> Box<dyn Game>;
}

/// One thing a player may do now: the command its window would send, and for a card or an ability
/// which one that is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub body: Vec<u8>,
    pub uses: Option<(i32, i32)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub turn: u32,
    pub all: Vec<Choice>,
}

/// What one player did in one match: how often or how much, by its achievement counter.
pub type Feats = BTreeMap<&'static str, u32>;

pub trait Game: Send {
    /// The first messages, after both windows have made their empty game.
    fn open(&mut self) -> Step;
    /// Whether the window in `seat`, back from a lost line, only tells again what it chose before.
    /// Ask this first: such a command is not for [`Game::act`].
    fn said_again(&mut self, _seat: usize, _body: &[u8]) -> bool {
        false
    }
    /// One command from the window in `seat`. `None`: not theirs to send now, nothing changed.
    fn act(&mut self, seat: usize, body: &[u8]) -> Option<Step>;
    /// What `seat` needs to take the game up again after a lost line, or a new [`WATCHER`] to see
    /// it. `None`: this engine cannot.
    fn resume(&mut self, seat: usize) -> Option<Vec<Vec<u8>>>;
    /// All that `seat` may choose now, from what that seat may know.
    fn options(&self, _seat: usize) -> Options {
        Options::default()
    }
    /// What each seat has done so far.
    fn feats(&self) -> [Feats; 2] {
        Default::default()
    }
}

/// A player with an open card window, as the server knows them.
#[derive(Clone, Debug, Default)]
pub struct Duelist {
    pub account: i32,
    pub name: String,
    /// The account's own flag; such a player never sees or meets another one here.
    pub underage: bool,
    pub friends: Vec<i32>,
    /// Players this one ignores.
    pub ignores: Vec<i32>,
    /// Decks checked against the collection, the starter deck among them.
    pub decks: Vec<BuiltDeck>,
}

/// A message for one player's window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub to: i32,
    pub body: Vec<u8>,
}

/// A match that is over. `winner` is `None` for a draw, when both ran out of time or for a fault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finished {
    pub match_id: i32,
    pub players: [i32; 2],
    pub winner: Option<i32>,
    pub loss: Option<Loss>,
    /// The engine failed; the panic itself is in the log.
    pub broken: bool,
    /// In a match of an event: the spheres of the two decks.
    pub event: Option<[i32; 2]>,
    /// One of the players was a computer.
    pub computer: bool,
    /// What each of `players` did.
    pub feats: [Feats; 2],
}

struct Seat {
    account: i32,
    name: String,
    /// The chosen deck's id; empty until one is accepted.
    deck: String,
    /// The sphere of the deck it plays with.
    sphere: i32,
    ready: bool,
    /// The card window is closed.
    gone: bool,
    /// Time the game waited for this player, time without a move, and time away.
    used_ms: u64,
    idle_ms: u64,
    away_ms: u64,
    warned: bool,
    /// Refused moves since the last one that was taken.
    refused: u32,
    computer: Option<Computer>,
}

impl Seat {
    fn new(player: &Duelist) -> Self {
        Self {
            account: player.account,
            name: player.name.clone(),
            deck: String::new(),
            sphere: 0,
            ready: false,
            gone: false,
            used_ms: 0,
            idle_ms: 0,
            away_ms: 0,
            warned: false,
            refused: 0,
            computer: None,
        }
    }
}

struct Running {
    game: Box<dyn Game>,
    waiting: [bool; 2],
    seen_ms: u64,
}

struct Table {
    /// Each player's total time; 0 for none.
    minutes: i32,
    friends_only: bool,
    /// "Allow Observers", as the maker chose.
    watchable: bool,
    /// Made for one player, who alone sees it.
    invited: Option<i32>,
    /// A match of an event, which nobody else sees: until when its players may choose a deck.
    event: Option<u64>,
    /// When an event made this match.
    paired_ms: u64,
    /// The maker first. Once the game runs: in playing order.
    seats: Vec<Seat>,
    game: Option<Running>,
    /// The game is over; the table stays until its players leave it.
    over: bool,
    /// The windows that have this match in their list.
    shown: BTreeSet<i32>,
    watchers: BTreeSet<i32>,
}

impl Table {
    /// Nobody but its maker sits here yet.
    fn new(maker: Seat, invited: Option<i32>) -> Self {
        Self {
            minutes: 0,
            friends_only: false,
            watchable: false,
            invited,
            event: None,
            paired_ms: 0,
            seats: vec![maker],
            game: None,
            over: false,
            shown: BTreeSet::new(),
            watchers: BTreeSet::new(),
        }
    }

    fn seat(&self, account: i32) -> Option<usize> {
        self.seats.iter().position(|seat| seat.account == account)
    }

    /// The place of the computer player, if there is one.
    fn computer(&self) -> Option<usize> {
        self.seats.iter().position(|seat| seat.computer.is_some())
    }

    fn started(&self) -> bool {
        self.over || self.game.is_some()
    }

    /// The one player who may sit down, at a computer player's table where nobody sat down yet.
    fn awaits(&self) -> Option<i32> {
        self.invited.filter(|_| self.seats.len() == 1 && !self.started() && self.computer().is_some())
    }

    fn accounts(&self) -> Vec<i32> {
        self.seats.iter().map(|seat| seat.account).collect()
    }

    /// The players and the watchers.
    fn everyone(&self) -> Vec<i32> {
        self.accounts().into_iter().chain(self.watchers.iter().copied()).collect()
    }

    fn other(&self, account: i32) -> Option<i32> {
        self.accounts().into_iter().find(|other| *other != account)
    }
}

/// Every match of the server, and the card windows that are open.
#[derive(Default)]
pub struct Matches {
    rules: Option<Arc<dyn Rules>>,
    /// The computer players on offer, by name.
    computers: Vec<(String, Opponent)>,
    limits: Limits,
    container: i32,
    here: BTreeMap<i32, Duelist>,
    tables: BTreeMap<i32, Table>,
    last_id: i32,
    said: Vec<Said>,
    finished: Vec<Finished>,
    /// Windows to close, once they have been sent what is in `said`.
    closing: Vec<i32>,
    /// Players who did not take up an event's match.
    absent: Vec<i32>,
    /// The last match an event made for each player here.
    paired: BTreeMap<i32, i32>,
}

/// Runs a match's engine. `None`: it panicked, and nothing it holds may be used again. That ends
/// this one match; the others and the server go on.
fn unharmed<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

impl Matches {
    /// `container` is the lobby group the matches are listed in.
    pub fn new(rules: Option<Arc<dyn Rules>>, limits: Limits, container: i32) -> Self {
        Self { rules, limits, container, last_id: FIRST_MATCH - 1, ..Self::default() }
    }

    /// The messages and results since the last call.
    pub fn drain(&mut self) -> (Vec<Said>, Vec<Finished>) {
        (std::mem::take(&mut self.said), std::mem::take(&mut self.finished))
    }

    /// The windows to close since the last call, after the messages of [`Self::drain`].
    pub fn unwelcome(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.closing)
    }

    /// Who was paired in an event since the last call and did not play.
    pub fn absent(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.absent)
    }

    fn say(&mut self, to: i32, body: Vec<u8>) {
        if self.here.contains_key(&to) {
            self.said.push(Said { to, body });
        }
    }

    /// Tells `to` why something cannot be.
    pub fn refuse(&mut self, to: i32, text: &str) {
        self.say(to, wire::error(0, text));
    }

    /// The match an account sits in, over or not.
    fn table_of(&self, account: i32) -> Option<i32> {
        self.tables.iter().find(|(_, table)| table.seat(account).is_some()).map(|(id, _)| *id)
    }

    /// A card window logged in or came back, or its player's decks, friends or ignores changed.
    pub fn enter(&mut self, now_ms: u64, player: Duelist) {
        let account = player.account;
        let arrived = self.here.insert(account, player).is_none();
        // The list first: what follows is about a match in it.
        self.publish();
        if arrived && let Some(id) = self.table_of(account) {
            self.come_back(now_ms, id, account);
        }
        self.send_ignored_watchers_away(account);
        self.publish();
    }

    /// A card window closed. A match that has not started loses the player; a running one waits.
    pub fn leave(&mut self, now_ms: u64, account: i32) {
        if self.here.remove(&account).is_none() {
            return;
        }
        self.paired.remove(&account);
        for table in self.tables.values_mut() {
            table.shown.remove(&account);
        }
        self.stop_watching(account);
        if let Some(id) = self.table_of(account) {
            self.run_clocks(now_ms, id);
            self.lose_line(id, account);
        }
        self.publish();
    }

    /// The player closed the card game: unlike a lost line, that is giving up.
    pub fn left(&mut self, now_ms: u64, account: i32) {
        self.leave(now_ms, account);
        if let Some(id) = self.table_of(account) {
            self.walk_out(now_ms, id, account);
        }
        self.publish();
    }

    fn lose_line(&mut self, id: i32, account: i32) {
        let limit_ms = u64::from(self.limits.lost_line_seconds) * 1_000;
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        if table.game.is_none() {
            return self.stand_up(id, account);
        }
        let other = table.other(account);
        let Some(seat) = table.seats.iter_mut().find(|seat| seat.account == account) else {
            return;
        };
        seat.gone = true;
        let left = limit_ms.saturating_sub(seat.away_ms).div_ceil(60_000);
        let minutes = i32::try_from(left).unwrap_or(i32::MAX);
        if let Some(other) = other {
            self.say(other, wire::info(other, wire::LINE_LOST, [Some(account), Some(minutes)]));
        }
    }

    fn come_back(&mut self, now_ms: u64, id: i32, account: i32) {
        self.run_clocks(now_ms, id);
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        let Some(seat) = table.seat(account) else {
            return;
        };
        let Some(running) = table.game.as_mut() else {
            return self.stand_up(id, account);
        };
        // An engine that cannot bring the window up to date leaves the seat empty: the wait goes on.
        let bodies = match unharmed(|| running.game.resume(seat)) {
            Some(Some(bodies)) => bodies,
            Some(None) => {
                return self.refuse(account, "You can't rejoin your match.");
            }
            None => {
                self.break_off(id);
                // The new window does not know the table, so it could not leave it.
                return self.stand_up(id, account);
            }
        };
        (table.seats[seat].gone, table.seats[seat].refused) = (false, 0);
        let other = table.other(account);
        self.say(account, wire::catching_up(account, true));
        for body in self.start_messages(id, seat).into_iter().chain(bodies) {
            self.say(account, body);
        }
        self.say(account, wire::catching_up(account, false));
        if let Some(other) = other {
            self.say(other, wire::info(other, wire::REJOINED, [Some(account), None]));
        }
    }

    /// One command from a logged-in window ([`is_about_a_match`]). `seed` is fresh randomness from
    /// the system. An unreadable or untimely command changes nothing; the clocks deal with a window
    /// that sends nothing else.
    pub fn command(&mut self, now_ms: u64, account: i32, body: &[u8], seed: Seed) {
        let Ok(id) = class_id(body) else {
            return;
        };
        let read: io::Result<()> = match id {
            JOIN => join_request(body).map(|(group, role)| match role {
                _ if group == self.container => self.list_again(account),
                // Another lobby; its lists are not these.
                _ if group < FIRST_MATCH => {}
                wire::PLAYER_ROLE => self.join(account, group),
                wire::WATCHER_ROLE => self.watch(account, group),
                _ => self.refuse(account, NO_WATCHING),
            }),
            wire::LEAVE => {
                wire::group_of(id, body).map(|group| self.walk_out(now_ms, group, account))
            }
            ADD_GROUPS => wire::new_match(body).map(|wanted| self.make(account, &wanted)),
            events::DONT_PLAY => {
                let meant = |table: &Table| now_ms >= table.paired_ms.saturating_add(CANCEL_AFTER_MS);
                if let Some(id) = self.table_of(account)
                    && self.tables.get(&id).is_some_and(meant)
                {
                    self.no_show(id, &[account]);
                }
                Ok(())
            }
            wire::CONCEDE_MATCH => {
                wire::group_of(id, body).map(|group| self.give_up(now_ms, group, account))
            }
            wire::SELECT_DECK => {
                wire::select_deck(body).map(|(group, deck)| {
                    self.choose(group, account, &deck);
                    self.choose_for_event(now_ms, group, account, seed);
                })
            }
            wire::SET_READY => wire::ready(body)
                .map(|(group, ready)| self.ready(now_ms, group, account, ready, seed)),
            // The start position is the server's to draw.
            wire::SELECT_START_POSITION => Ok(()),
            _ if wire::is_game_command(id) => {
                wire::game_of(id, body).map(|game| self.play(now_ms, game, account, id, body))
            }
            _ => return,
        };
        if read.is_ok() {
            self.publish();
        }
    }

    /// Whether `account` may start or join a match now; tells them why not.
    fn may_sit(&mut self, account: i32) -> bool {
        let Some(player) = self.here.get(&account) else {
            return false;
        };
        let refusal = if player.underage {
            NOT_ALLOWED
        } else if self.rules.is_none() {
            NO_RULES
        } else if self.table_of(account).is_some() {
            BUSY
        } else {
            return true;
        };
        self.refuse(account, refusal);
        false
    }

    fn make(&mut self, account: i32, wanted: &wire::NewMatch) {
        if !self.may_sit(account) {
            return;
        }
        if wanted.password {
            return self.refuse(account, NO_PASSWORDS);
        }
        self.stop_watching(account);
        self.open(account, wanted, None);
    }

    /// The new match's id; `None` if the player isn't here.
    fn open(&mut self, account: i32, wanted: &wire::NewMatch, invited: Option<i32>) -> Option<i32> {
        let player = self.here.get(&account)?;
        let table = Table {
            minutes: if wanted.timed { TIMED_MINUTES } else { 0 },
            friends_only: wanted.friends_only,
            watchable: wanted.watchable,
            ..Table::new(Seat::new(player), invited)
        };
        let id = self.next_id();
        self.tables.insert(id, table);
        // A window can only join a match it has in its list.
        self.publish();
        self.welcome(id, account);
        if !wanted.deck.is_empty() {
            self.choose(id, account, &wanted.deck);
        }
        Some(id)
    }

    /// Asks one player to a match only they can see. They accept by joining it.
    pub fn invite(&mut self, from: i32, to: i32) -> Result<i32, &'static str> {
        let Some(host) = self.here.get(&from) else {
            return Err("Open your cards first.");
        };
        if host.underage {
            return Err(NOT_ALLOWED);
        }
        // One answer for all that is the other player's own business.
        let willing = self.here.get(&to).is_some_and(|guest| {
            from != to && !guest.underage && get_along(host, guest) && self.table_of(to).is_none()
        });
        if !willing {
            return Err("They can't play cards with you right now.");
        }
        if self.rules.is_none() {
            return Err(NO_RULES);
        }
        if self.table_of(from).is_some() {
            return Err(BUSY);
        }
        self.open(from, &wire::NewMatch { timed: true, ..Default::default() }, Some(to)).ok_or("Open your cards first.")
    }

    /// The computer players everybody here is offered. Those whose cards the rules can't play are
    /// left out; returns how many. With no computer matches allowed there are none.
    pub fn offer(&mut self, computers: Vec<Opponent>) -> usize {
        if self.limits.computers == 0 {
            return 0;
        }
        let Some(rules) = &self.rules else {
            return computers.len();
        };
        let all = computers.len();
        self.computers = (computers.into_iter())
            .filter_map(|mut one| {
                let playable = |card: &i32| rules.unplayable(&[*card]).is_empty();
                if one.drawn {
                    one.cards.retain(playable);
                    let kinds: BTreeSet<_> = one.cards.iter().copied().collect();
                    one.cards = kinds.into_iter().collect();
                }
                let enough = if one.drawn { MIN_DECK_CARDS / 2 } else { MIN_DECK_CARDS };
                let kind = match rules.sphere(&one.cards) {
                    _ if one.drawn => "Random",
                    0 => "Mixed",
                    sphere => card_events::sphere_name(sphere),
                };
                let good = one.cards.len() >= enough && one.cards.iter().all(playable);
                good.then(|| (format!("{COMPUTER} ({kind})"), one))
            })
            .collect();
        all - self.computers.len()
    }

    /// Everybody who could sit down finds one table of each computer player, which nobody else sees.
    fn set_computer_tables(&mut self) {
        if self.computers.is_empty() {
            return;
        }
        let seated: BTreeSet<i32> = self.tables.values().flat_map(Table::accounts).collect();
        let mut wanted = BTreeSet::new();
        for account in self.here.keys().filter(|one| !seated.contains(one) && self.keeps_out(**one).is_none()) {
            wanted.extend((0..self.computers.len()).map(|which| (*account, which)));
        }
        // Tables nobody sat down at, for somebody who left; the others stay.
        let mut left = Vec::new();
        for (id, table) in &self.tables {
            let Some(guest) = table.awaits() else {
                continue;
            };
            if !self.here.contains_key(&guest) {
                left.push(*id);
            } else if let Some(computer) = &table.seats[0].computer {
                wanted.remove(&(guest, computer.which));
            }
        }
        for id in left {
            self.drop_table(id);
        }
        for (guest, which) in wanted {
            let Some((name, plays)) = self.computers.get(which).cloned() else {
                continue;
            };
            let id = self.next_id();
            let player = Duelist { account: COMPUTER_ACCOUNT.saturating_add(id), name, ..Duelist::default() };
            let seat = Seat { ready: true, computer: Some(Computer::new(which, plays)), ..Seat::new(&player) };
            self.tables.insert(id, Table::new(seat, Some(guest)));
        }
    }

    fn next_id(&mut self) -> i32 {
        self.last_id = self.last_id.checked_add(1).unwrap_or(FIRST_MATCH);
        self.last_id
    }

    /// Lets the computer players choose whose time has come, the longest due first, as long as
    /// there is `time` for one more.
    pub fn computers_play(&mut self, now_ms: u64, mut time: impl FnMut() -> bool) {
        let mut due = Vec::new();
        for (id, table) in &mut self.tables {
            let (Some(running), Some(place)) = (&table.game, table.computer()) else {
                continue;
            };
            if running.waiting[place]
                && let Some(computer) = &mut table.seats[place].computer
            {
                due.push((computer.due(now_ms), *id, place));
            }
        }
        due.retain(|(due_ms, ..)| *due_ms <= now_ms);
        due.sort_unstable();
        for (_, id, place) in due {
            if !time() {
                break;
            }
            self.computer_plays(now_ms, id, place);
        }
    }

    fn computer_plays(&mut self, now_ms: u64, id: i32, place: usize) {
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        let Some(running) = &table.game else {
            return;
        };
        let Some(options) = unharmed(|| running.game.options(place)) else {
            return self.break_off(id);
        };
        let seat = &mut table.seats[place];
        let (account, body) = (seat.account, seat.computer.as_mut().and_then(|one| one.choose(options)));
        match body.as_deref().map(|body| (class_id(body), body)) {
            Some((Ok(class), body)) => self.play(now_ms, id, account, class, body),
            // Nothing it could do, so the match would wait for it in vain.
            _ => self.lose(id, place, Loss::GaveUp),
        }
    }

    /// Why `account` cannot be paired in an event, if there is a reason that lasts.
    pub fn keeps_out(&self, account: i32) -> Option<&'static str> {
        match self.here.get(&account) {
            Some(player) if player.underage => Some(NOT_ALLOWED),
            _ if self.rules.is_none() => Some(NO_RULES),
            _ => None,
        }
    }

    /// Whether `account` can be paired now.
    pub fn is_free(&self, account: i32) -> bool {
        self.here.contains_key(&account) && self.keeps_out(account).is_none() && !self.is_seated(account)
    }

    pub fn is_seated(&self, account: i32) -> bool {
        self.table_of(account).is_some()
    }

    pub fn may_meet(&self, one: i32, two: i32) -> bool {
        matches!((self.here.get(&one), self.here.get(&two)), (Some(one), Some(two)) if get_along(one, two))
    }

    /// Seats two players of an event and asks each for a deck. It starts once both have one; who has
    /// none after `seconds` has lost.
    pub fn pair(&mut self, now_ms: u64, pair: [i32; 2], seconds: u32) -> Option<i32> {
        if !pair.iter().all(|account| self.is_free(*account)) || !self.may_meet(pair[0], pair[1]) {
            return None;
        }
        let seats: Vec<Seat> = pair.iter().filter_map(|account| self.here.get(account)).map(Seat::new).collect();
        let names: Vec<String> = seats.iter().map(|seat| seat.name.clone()).collect();
        let table = Table {
            minutes: TIMED_MINUTES,
            friends_only: false,
            watchable: false,
            invited: None,
            event: Some(now_ms + u64::from(seconds) * 1_000),
            paired_ms: now_ms,
            seats,
            game: None,
            over: false,
            shown: BTreeSet::new(),
            watchers: BTreeSet::new(),
        };
        let id = self.next_id();
        self.tables.insert(id, table);
        self.publish();
        for account in pair {
            self.paired.insert(account, id);
            self.stop_watching(account);
            self.welcome(id, account);
        }
        for (account, opponent) in pair.into_iter().zip(names.iter().rev()) {
            self.say(account, events::request_deck(account, seconds as i32, id, opponent));
        }
        Some(id)
    }

    /// Those of an event match's players who chose no deck, or left before the game, have lost it.
    fn no_show(&mut self, id: i32, missing: &[i32]) {
        let waits = |table: &Table| table.event.is_some() && !table.started();
        if !self.tables.get(&id).is_some_and(waits) {
            return;
        }
        let Some(table) = self.tables.get(&id) else {
            return;
        };
        let players = table.accounts();
        self.absent.extend(missing);
        let mut present = players.iter().copied().filter(|account| !missing.contains(account));
        let winner = present.next().filter(|_| present.next().is_none());
        for to in &players {
            let loser = missing.first().copied().unwrap_or(0);
            self.say(*to, events::match_ended(*to, id, winner.unwrap_or(0), loser));
            for account in &players {
                self.say(*to, wire::left(*account, id));
            }
        }
        if let Ok(players) = <[i32; 2]>::try_from(players) {
            let event = self.event_spheres(id);
            let loss = Some(Loss::GaveUp);
            // Both had a deck and it still did not start: a fault, not a lost game.
            let broken = missing.is_empty();
            self.finished.push(Finished { match_id: id, players, winner, loss, broken, event, computer: false, feats: Default::default() });
        }
        self.drop_table(id);
    }

    fn event_spheres(&self, id: i32) -> Option<[i32; 2]> {
        let table = self.tables.get(&id).filter(|table| table.event.is_some())?;
        let spheres: Vec<i32> = table.seats.iter().map(|seat| seat.sphere).collect();
        spheres.try_into().ok()
    }

    /// The invited player says no: the match goes.
    pub fn decline(&mut self, account: i32, id: i32) {
        let Some(table) = self.tables.get(&id) else {
            return;
        };
        let [host] = table.seats.as_slice() else {
            return;
        };
        if table.invited != Some(account) || table.started() {
            return;
        }
        let host = host.account;
        self.refuse(host, "Your invitation was declined.");
        self.stand_up(id, host);
    }

    fn join(&mut self, account: i32, id: i32) {
        if self.table_of(account) == Some(id) || !self.may_sit(account) {
            return;
        }
        let visible = self.may_see(id, account);
        let (Some(player), Some(table)) = (self.here.get(&account), self.tables.get_mut(&id)) else {
            return self.refuse(account, GONE);
        };
        if !visible {
            // Full is no secret to a window that has the match in its list.
            let full = table.shown.contains(&account);
            let refusal = if full { wire::error(wire::MATCH_FULL, "") } else { wire::error(0, GONE) };
            return self.say(account, refusal);
        }
        table.seats.push(Seat::new(player));
        self.stop_watching(account);
        self.welcome(id, account);
    }

    /// "Watch" in the list: the window is told the whole game so far, as after a lost line, but only
    /// what both players may know.
    fn watch(&mut self, account: i32, id: i32) {
        if self.table_of(account).is_some() {
            return self.refuse(account, BUSY);
        }
        // Also for an open match: the list's hidden button for watching can be hit by a click on
        // "Play" while the entry is still being drawn.
        if !self.may_watch(id, account) {
            return self.refuse(account, NO_WATCHING);
        }
        let most = self.limits.watchers;
        let (Some(player), Some(table)) = (self.here.get(&account), self.tables.get_mut(&id)) else {
            return;
        };
        if table.watchers.contains(&account) {
            return;
        }
        if table.watchers.len() >= most {
            return self.refuse(account, ENOUGH_WATCHERS);
        }
        let name = player.name.clone();
        let Ok(players) = <[i32; 2]>::try_from(table.accounts()) else {
            return;
        };
        let minutes = table.minutes;
        let Some(running) = table.game.as_mut() else {
            return;
        };
        let bodies = match unharmed(|| running.game.resume(WATCHER)) {
            Some(Some(bodies)) => bodies,
            Some(None) => return self.refuse(account, NO_WATCHING),
            None => return self.break_off(id),
        };
        self.stop_watching(account);
        if let Some(table) = self.tables.get_mut(&id) {
            table.watchers.insert(account);
            for to in table.everyone() {
                self.say(to, member_join(account, id, wire::WATCHER_ROLE, &name));
            }
        }
        let start = [
            wire::match_state(account, id, wire::RUNNING),
            wire::launch(account, id),
            wire::only_watches(account, id),
            wire::setup(WATCHER, players, id, minutes * 60),
            wire::catching_up(account, true),
        ];
        for body in start.into_iter().chain(bodies).chain([wire::catching_up(account, false)]) {
            self.say(account, body);
        }
    }

    /// `account` may have begun to ignore a watcher of its match, or a player it watches.
    fn send_ignored_watchers_away(&mut self, account: i32) {
        let mut away = Vec::new();
        for table in self.tables.values() {
            for watcher in &table.watchers {
                let along = |seat: &Seat| match (self.here.get(&seat.account), self.here.get(watcher)) {
                    (Some(player), Some(viewer)) => get_along(player, viewer),
                    _ => true,
                };
                if (*watcher == account || table.seat(account).is_some()) && !table.seats.iter().all(along) {
                    away.push(*watcher);
                }
            }
        }
        for watcher in away {
            self.stop_watching(watcher);
            self.refuse(watcher, NO_LONGER_WATCHING);
        }
    }

    /// The account watches nothing any more.
    fn stop_watching(&mut self, account: i32) {
        let watched = |(id, table): (&i32, &Table)| table.watchers.contains(&account).then_some(*id);
        let Some(id) = self.tables.iter().find_map(watched) else {
            return;
        };
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        let told = table.everyone();
        table.watchers.remove(&account);
        let ends = table.seats.is_empty() && table.watchers.is_empty();
        for to in told {
            self.say(to, wire::left(account, id));
        }
        if ends {
            self.drop_table(id);
        }
    }

    /// Tells everybody at the table that `account` sat down, and them who is ready.
    fn welcome(&mut self, id: i32, account: i32) {
        let Some(table) = self.tables.get(&id) else {
            return;
        };
        let Some(new) = table.seat(account).map(|seat| table.seats[seat].name.as_str()) else {
            return;
        };
        let mut said = Vec::new();
        for seat in &table.seats {
            said.push((seat.account, member_join(account, id, wire::PLAYER_ROLE, new)));
            if seat.account != account {
                said.push((account, wire::set_ready(seat.account, id, seat.ready)));
            }
        }
        for (to, body) in said {
            self.say(to, body);
        }
    }

    /// The cards of a player's deck, or a refusal they are told.
    fn deck(&mut self, account: i32, name: &str) -> Option<Vec<i32>> {
        let seats = self.tables.values().flat_map(|table| &table.seats);
        if let Some(computer) = seats.filter(|seat| seat.account == account).find_map(|seat| seat.computer.as_ref()) {
            return Some(computer.deck.clone());
        }
        let decks = self.here.get(&account).map(|player| player.decks.as_slice());
        let cards = decks
            .unwrap_or_default()
            .iter()
            .find(|deck| !name.is_empty() && (deck.id == name || deck.name == name))
            .filter(|deck| deck.playable())
            .map(|deck| deck.cards.clone());
        let Some(cards) = cards else {
            self.say(account, wire::error(wire::BAD_DECK, ""));
            return None;
        };
        let unplayable = self.rules.as_ref()?.unplayable(&cards);
        if unplayable.is_empty() {
            return Some(cards);
        }
        let shown: Vec<&str> = unplayable.iter().take(5).map(String::as_str).collect();
        let more = match unplayable.len() - shown.len() {
            0 => String::new(),
            count => format!(" and {count} more"),
        };
        let text = format!(
            "You can't use this deck against another player yet. These cards don't work there: {}{more}.",
            shown.join(", ")
        );
        self.refuse(account, &text);
        None
    }

    fn choose(&mut self, id: i32, account: i32, name: &str) {
        let Some(table) = self.tables.get(&id).filter(|table| table.seat(account).is_some()) else {
            // The other player left while this one still chose. Outside events the deck comes with the
            // join, which has its own answer.
            if self.paired.get(&account) == Some(&id) {
                self.refuse(account, GONE);
            }
            return;
        };
        if table.started() {
            return;
        }
        let good = self.deck(account, name).is_some();
        self.set_ready(id, account, false);
        if let Some(table) = self.tables.get_mut(&id)
            && let Some(seat) = table.seat(account)
        {
            table.seats[seat].deck = if good { name.to_owned() } else { String::new() };
        }
    }

    /// In an event the deck is all the match waits for. A refused one can be chosen again.
    fn choose_for_event(&mut self, now_ms: u64, id: i32, account: i32, seed: Seed) {
        let Some(table) = self.tables.get(&id).filter(|table| !table.started()) else {
            return;
        };
        let (Some(until), Some(seat)) = (table.event, table.seat(account)) else {
            return;
        };
        if !table.seats[seat].deck.is_empty() {
            return self.ready(now_ms, id, account, true, seed);
        }
        let opponent = table.seats.get(1 - seat).map(|seat| seat.name.clone()).unwrap_or_default();
        let left = i32::try_from(until.saturating_sub(now_ms) / 1_000).unwrap_or(0);
        self.say(account, events::request_deck(account, left, id, &opponent));
    }

    fn set_ready(&mut self, id: i32, account: i32, ready: bool) {
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        if let Some(seat) = table.seat(account) {
            table.seats[seat].ready = ready;
        }
        for to in table.accounts() {
            self.say(to, wire::set_ready(account, id, ready));
        }
    }

    fn ready(&mut self, now_ms: u64, id: i32, account: i32, ready: bool, seed: Seed) {
        let Some(table) = self.tables.get(&id).filter(|table| !table.started()) else {
            return;
        };
        let Some(seat) = table.seat(account) else {
            return;
        };
        let deck = table.seats[seat].deck.clone();
        // In an event the window says it is ready as it sits down, before it asks for a deck.
        let early = table.event.is_some() && deck.is_empty();
        let ready = ready && !early && self.deck(account, &deck).is_some();
        self.set_ready(id, account, ready);
        let all = |table: &Table| table.seats.len() == 2 && table.seats.iter().all(|seat| seat.ready);
        if self.tables.get(&id).is_some_and(all) {
            self.start(now_ms, id, seed);
        }
    }

    fn start(&mut self, now_ms: u64, id: i32, seed: Seed) {
        let playing = |table: &&Table| table.game.is_some() && table.computer().is_some();
        let busy = self.tables.values().filter(playing).count() >= self.limits.computers;
        if let Some(table) = self.tables.get_mut(&id)
            && let Some(place) = table.computer()
        {
            if busy {
                let guest = table.other(table.seats[place].account).unwrap_or(0);
                self.refuse(guest, NO_COMPUTER);
                return self.set_ready(id, guest, false);
            }
            if let Some(computer) = &mut table.seats[place].computer {
                computer.begin(seed);
            }
        }
        let chosen: Vec<(i32, String)> = self
            .tables
            .get(&id)
            .map(|table| table.seats.iter().map(|seat| (seat.account, seat.deck.clone())).collect())
            .unwrap_or_default();
        let mut decks = Vec::with_capacity(2);
        for (account, deck) in chosen {
            // Looked at again: a player may have changed the deck since they were ready.
            let Some(cards) = self.deck(account, &deck) else {
                return self.set_ready(id, account, false);
            };
            let sphere = self.rules.as_ref().map_or(0, |rules| rules.sphere(&cards));
            if let Some(table) = self.tables.get_mut(&id)
                && let Some(seat) = table.seat(account)
            {
                table.seats[seat].sphere = sphere;
            }
            decks.push((account, cards));
        }
        // Who goes first is the server's draw.
        let swap = seed[0] & 1 == 1;
        if swap {
            decks.reverse();
        }
        let Ok([(first, one), (second, two)]) = <[(i32, Vec<i32>); 2]>::try_from(decks) else {
            return;
        };
        let (Some(rules), Some(table)) = (self.rules.as_ref(), self.tables.get_mut(&id)) else {
            return;
        };
        let dealt = unharmed(|| {
            let mut game = rules.deal([one, two], [first, second], id, seed);
            let step = game.open();
            (game, step)
        });
        let Some((game, step)) = dealt else {
            // A computer player stays ready, so the other one can try again.
            let people: Vec<i32> =
                table.seats.iter().filter(|seat| seat.computer.is_none()).map(|seat| seat.account).collect();
            for account in people {
                self.refuse(account, BROKEN);
                self.set_ready(id, account, false);
            }
            return;
        };
        if swap {
            table.seats.reverse();
        }
        table.game = Some(Running { game, waiting: [false; 2], seen_ms: now_ms });
        for (seat, account) in [first, second].into_iter().enumerate() {
            for body in self.start_messages(id, seat) {
                self.say(account, body);
            }
        }
        self.apply(id, step);
    }

    /// What takes the window in `seat` from the table into the game, before the game's messages.
    fn start_messages(&self, id: i32, seat: usize) -> Vec<Vec<u8>> {
        let Some(table) = self.tables.get(&id) else {
            return Vec::new();
        };
        let Ok(accounts) = <[i32; 2]>::try_from(table.accounts()) else {
            return Vec::new();
        };
        let account = accounts[seat % 2];
        vec![
            wire::match_state(account, id, wire::RUNNING),
            wire::launch(account, id),
            wire::setup(seat % 2, accounts, id, table.minutes * 60),
        ]
    }

    fn play(&mut self, now_ms: u64, id: i32, account: i32, class: i32, body: &[u8]) {
        if class == wire::CONCEDE_GAME {
            return self.give_up(now_ms, id, account);
        }
        self.run_clocks(now_ms, id);
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        let (Some(seat), Some(running)) = (table.seat(account), table.game.as_mut()) else {
            return;
        };
        let game = &mut running.game;
        let answer = unharmed(|| (!game.said_again(seat, body)).then(|| game.act(seat, body)));
        let sender = &mut table.seats[seat];
        match answer {
            None => self.break_off(id),
            Some(None) => {}
            Some(Some(Some(step))) => {
                // Only a move the game took counts as doing something.
                (sender.idle_ms, sender.warned, sender.refused) = (0, false, 0);
                self.apply(id, step);
            }
            Some(Some(None)) => {
                sender.refused += 1;
                if sender.refused == MAX_REFUSED {
                    self.refuse(account, TOO_MANY_REFUSED);
                    self.closing.push(account);
                }
            }
        }
    }

    /// The engine failed in this match.
    fn break_off(&mut self, id: i32) {
        for account in self.tables.get(&id).map(Table::everyone).unwrap_or_default() {
            self.refuse(account, BROKEN);
        }
        self.finish(id, None, None);
        if let Some(over) = self.finished.last_mut().filter(|over| over.match_id == id) {
            over.broken = true;
        }
    }

    fn apply(&mut self, id: i32, step: Step) {
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        let accounts = table.accounts();
        if let Some(running) = table.game.as_mut() {
            running.waiting = step.waiting;
        }
        for (seat, waiting) in table.seats.iter_mut().zip(step.waiting) {
            if !waiting {
                (seat.idle_ms, seat.warned) = (0, false);
            }
        }
        let watchers: Vec<i32> = table.watchers.iter().copied().collect();
        let [one, two, seen] = step.to;
        let seen = watchers.into_iter().map(|watcher| (watcher, seen.clone()));
        for (account, bodies) in accounts.into_iter().zip([one, two]).chain(seen) {
            for body in bodies {
                self.say(account, body);
            }
        }
        match step.result {
            // (R) The client has no number for a turn without end; this one is the nearest.
            Some(Some(winner)) if step.cut_short => self.lose(id, 1 - winner.min(1), Loss::OutOfTime),
            Some(winner) => self.finish(id, winner, None),
            None => {}
        }
    }

    fn finish(&mut self, id: i32, winner: Option<usize>, loss: Option<Loss>) {
        let event = self.event_spheres(id);
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        let Ok(players) = <[i32; 2]>::try_from(table.accounts()) else {
            return;
        };
        let computer = table.computer().is_some();
        let feats = table.game.take().map(|running| running.game.feats()).unwrap_or_default();
        table.over = true;
        if winner.is_none() {
            for to in table.everyone() {
                self.say(to, wire::draw(to, id));
            }
        }
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        // A player who is not here any more has nothing to look at.
        table.seats.retain(|seat| self.here.contains_key(&seat.account));
        let empty = table.seats.is_empty() && table.watchers.is_empty();
        let winner = winner.and_then(|seat| players.get(seat).copied());
        self.finished.push(Finished { match_id: id, players, winner, loss, broken: false, event, computer, feats });
        if empty {
            self.drop_table(id);
        }
    }

    /// `seat` loses the running game.
    fn lose(&mut self, id: i32, seat: usize, loss: Loss) {
        let Some(table) = self.tables.get(&id).filter(|table| table.game.is_some()) else {
            return;
        };
        let players = table.accounts();
        let Some(loser) = players.get(seat).copied() else {
            return;
        };
        for to in table.everyone() {
            self.say(to, wire::remove_player(loser, id, loss as i32));
        }
        self.finish(id, Some(1 - seat.min(1)), Some(loss));
    }

    fn give_up(&mut self, now_ms: u64, id: i32, account: i32) {
        self.run_clocks(now_ms, id);
        let Some(table) = self.tables.get(&id).filter(|table| table.game.is_some()) else {
            return;
        };
        let Some(seat) = table.seat(account) else {
            return;
        };
        let other = 1 - seat.min(1);
        // (R) Who is tired of waiting for a lost line has not lost: nobody wins, but an event's game goes
        // to the one who was there and waited long enough.
        let long = u64::from(self.limits.event_away_seconds) * 1_000;
        match table.seats.get(other).filter(|seat| seat.gone) {
            None => self.lose(id, seat, Loss::GaveUp),
            Some(away) if table.event.is_some() && away.away_ms >= long => self.lose(id, other, Loss::OutOfTime),
            Some(_) => self.finish(id, None, None),
        }
    }

    /// The player leaves the table; out of a running game that is giving up.
    fn walk_out(&mut self, now_ms: u64, id: i32, account: i32) {
        self.stop_watching(account);
        self.give_up(now_ms, id, account);
        self.stand_up(id, account);
    }

    /// Takes a player off a table where no game runs. The maker takes the match along, unless the
    /// other player is still looking at a finished game.
    fn stand_up(&mut self, id: i32, account: i32) {
        // Leaving before an event's game loses it, and the table is gone.
        self.no_show(id, &[account]);
        let Some(table) = self.tables.get_mut(&id).filter(|table| table.game.is_none()) else {
            return;
        };
        let Some(seat) = table.seat(account) else {
            return;
        };
        table.seats.remove(seat);
        let rest = table.everyone();
        let ends = rest.is_empty() || (seat == 0 && !table.over);
        for to in rest.into_iter().chain([account]) {
            self.say(to, wire::left(account, id));
        }
        if ends {
            self.drop_table(id);
        }
    }

    fn drop_table(&mut self, id: i32) {
        let Some(table) = self.tables.remove(&id) else {
            return;
        };
        for to in table.shown {
            self.say(to, wire::unlist(to, id));
        }
    }

    /// Call often. Runs every clock and ends the matches whose time is up.
    pub fn tick(&mut self, now_ms: u64) {
        let running = self.tables.iter().filter(|(_, table)| table.game.is_some());
        let ids: Vec<i32> = running.map(|(id, _)| *id).collect();
        for id in ids {
            self.run_clocks(now_ms, id);
        }
        let late = |table: &Table| !table.started() && table.event.is_some_and(|until| now_ms >= until);
        let late: Vec<(i32, Vec<i32>)> = (self.tables.iter().filter(|(_, table)| late(table)))
            .map(|(id, table)| {
                let missing = table.seats.iter().filter(|seat| !seat.ready).map(|seat| seat.account);
                (*id, missing.collect())
            })
            .collect();
        for (id, missing) in late {
            self.no_show(id, &missing);
        }
        self.publish();
    }

    fn run_clocks(&mut self, now_ms: u64, id: i32) {
        let idle_limit = u64::from(self.limits.idle_seconds) * 1_000;
        let away_limit = u64::from(self.limits.lost_line_seconds) * 1_000;
        let Some(table) = self.tables.get_mut(&id) else {
            return;
        };
        let Some(running) = table.game.as_mut() else {
            return;
        };
        let total = u64::try_from(table.minutes).unwrap_or(0) * 60_000;
        let passed = now_ms.saturating_sub(running.seen_ms).min(LONGEST_STEP_MS);
        running.seen_ms = now_ms;
        let mut out = [false; 2];
        let mut warned = [false; 2];
        for (place, seat) in table.seats.iter_mut().enumerate().take(2) {
            if running.waiting[place] {
                seat.used_ms = seat.used_ms.saturating_add(passed);
            }
            // A lost line has its own, shorter wait.
            if seat.gone {
                seat.away_ms = seat.away_ms.saturating_add(passed);
            } else if running.waiting[place] {
                seat.idle_ms = seat.idle_ms.saturating_add(passed);
            }
            out[place] = (total > 0 && seat.used_ms >= total)
                || seat.idle_ms >= idle_limit
                || seat.away_ms >= away_limit;
            if !seat.warned && seat.idle_ms + WARNING_MS >= idle_limit {
                (seat.warned, warned[place]) = (true, true);
            }
        }
        let accounts = table.accounts();
        match out {
            [true, true] => return self.finish(id, None, Some(Loss::OutOfTime)),
            [true, false] => return self.lose(id, 0, Loss::OutOfTime),
            [false, true] => return self.lose(id, 1, Loss::OutOfTime),
            [false, false] => {}
        }
        let idle = i32::try_from(idle_limit.saturating_sub(WARNING_MS) / 60_000).unwrap_or(0);
        for (place, account) in accounts.iter().enumerate().filter(|(place, _)| warned[*place]) {
            self.say(*account, wire::info(*account, wire::YOU_ARE_IDLE, [Some(idle), None]));
            if let Some(other) = accounts.get(1 - place) {
                let values = [Some(*account), Some(idle)];
                self.say(*other, wire::info(*other, wire::THEY_ARE_IDLE, values));
            }
        }
    }

    /// Whether `account` has the match `id` in its list: its players, and those who may join it.
    fn may_see(&self, id: i32, account: i32) -> bool {
        let (Some(table), Some(viewer)) = (self.tables.get(&id), self.here.get(&account)) else {
            return false;
        };
        if table.seat(account).is_some() || table.watchers.contains(&account) {
            return true;
        }
        if table.game.is_some() {
            return self.may_watch(id, account);
        }
        let [host] = table.seats.as_slice() else {
            return false;
        };
        if host.computer.is_some() {
            return !table.started() && !viewer.underage && table.invited == Some(account);
        }
        let Some(host) = self.here.get(&host.account).filter(|_| !table.started()) else {
            return false;
        };
        !viewer.underage
            && get_along(host, viewer)
            && match table.invited {
                Some(guest) => guest == account,
                None => !table.friends_only || host.friends.contains(&account),
            }
    }

    /// Whether `account` may look on: at a running match anybody could have joined, and between
    /// friends only as a friend of one of them (R).
    fn may_watch(&self, id: i32, account: i32) -> bool {
        let (Some(table), Some(viewer)) = (self.tables.get(&id), self.here.get(&account)) else {
            return false;
        };
        let players: Vec<&Duelist> =
            table.seats.iter().filter_map(|seat| self.here.get(&seat.account)).collect();
        self.limits.watchers > 0
            && table.game.is_some()
            && table.watchable
            && table.invited.is_none()
            && !viewer.underage
            // Both must be here, else nobody knows whom they ignore.
            && players.len() == 2
            && players.iter().all(|player| get_along(player, viewer))
            && (!table.friends_only || players.iter().any(|player| player.friends.contains(&account)))
    }

    /// A window that opens the lobby anew gets its whole list anew.
    fn list_again(&mut self, account: i32) {
        for table in self.tables.values_mut() {
            table.shown.remove(&account);
        }
    }

    /// Brings every window's list of matches up to date.
    fn publish(&mut self) {
        self.set_computer_tables();
        let mut changed = Vec::new();
        for (id, table) in &self.tables {
            // Nobody but its guest ever sees a computer player's table that waits.
            let whom = table.awaits().map_or(i32::MIN..=i32::MAX, |guest| guest..=guest);
            for (account, _) in self.here.range(whom) {
                let see = self.may_see(*id, *account);
                if see == table.shown.contains(account) {
                    continue;
                }
                // A player who comes back is told by `start_messages`, in the order of a start.
                let running = see && table.game.is_some() && table.seat(*account).is_none();
                let body = if see {
                    let players: Vec<(i32, String)> =
                        table.seats.iter().map(|seat| (seat.account, seat.name.clone())).collect();
                    let listing = wire::Listing {
                        match_id: *id,
                        container: if table.event.is_some() { events::GROUP } else { self.container },
                        players: &players,
                        minutes: table.minutes,
                        watchable: table.watchable,
                    };
                    wire::listing(*account, &listing)
                } else {
                    wire::unlist(*account, *id)
                };
                changed.push((*id, *account, see, body));
                if running {
                    // Only this makes the entry say "Watch" (`104b59c0`).
                    changed.push((*id, *account, see, wire::match_state(*account, *id, wire::RUNNING)));
                }
            }
        }
        for (id, account, see, body) in changed {
            if let Some(table) = self.tables.get_mut(&id) {
                if see {
                    table.shown.insert(account);
                } else {
                    table.shown.remove(&account);
                }
            }
            self.say(account, body);
        }
    }
}

/// Whether a window's command is for [`Matches::command`]. Joining or leaving a lobby is not.
pub fn is_about_a_match(body: &[u8]) -> bool {
    match class_id(body) {
        Ok(id @ (JOIN | wire::LEAVE)) => {
            wire::group_of(id, body).is_ok_and(|group| group >= FIRST_MATCH)
                || card_events::leaves_lobby(body)
        }
        Ok(
            ADD_GROUPS | wire::CONCEDE_MATCH | wire::SELECT_DECK | wire::SET_READY
            | wire::SELECT_START_POSITION,
        ) => true,
        Ok(id) => wire::is_game_command(id) || events::is_request(id),
        Err(_) => false,
    }
}

/// Neither ignores the other.
fn get_along(one: &Duelist, two: &Duelist) -> bool {
    !one.ignores.contains(&two.account) && !two.ignores.contains(&one.account)
}

#[cfg(test)]
#[path = "card_match/tests.rs"]
mod tests;
