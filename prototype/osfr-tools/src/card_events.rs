//! The card game's tournaments, which its window calls "Events": a timetable of three-hour events,
//! who is ready in their lobby, who plays whom, the points and the places. The matches themselves
//! are [`crate::card_match`]'s; this only asks for them and counts what comes out.
//!
//! From the client's own rules text: the event day runs from 4:00 AM to 2:30 AM PST, each event
//! lasts about three hours, everybody in the lobby is ready until they say otherwise and is paired
//! again after each game, and leaving a game or choosing no deck loses it. There are three kinds:
//! Hot Streak, Wins and Sphere. The Top Duelist board counts the first three games of a day. The
//! timetable between those hours, the order of the kinds and the prizes are not in the client (R).
use crate::{
    card_match::wire::{LEAVE, group_of},
    card_service::class_id,
};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
};

pub mod wire;

const DAY: i64 = 86_400;
/// "over a two week period" for the Top Duelist board.
const SEASON_DAYS: i64 = 14;
/// Top Duelist: games of a day that earn rating points, three for a win and one for a loss.
const RATED_GAMES: u32 = 3;
const RATED_WIN: u32 = 3;
const RATED_LOSS: u32 = 1;
/// A win with a deck of more than half the event's sphere.
const SPHERE_WIN: u32 = 3;
/// (R) Seconds after which no old game holds up the prizes of its event: both clocks and then some.
const LONGEST_GAME: i64 = 2 * 3_600;
/// (R) Rows of a board; the client gives no number.
const MAX_ROWS: usize = 100;
/// (R) Prizes that wait for one player; the oldest go first.
const MAX_OWED: usize = 50;
/// The spheres as cards name them, in the order the client lists them.
const SPHERES: [(i32, &str); 4] =
    [(90_006, "Chaos"), (90_007, "Machine"), (90_002, "Nature"), (90_008, "Order")];

/// The timetable and the prizes, tunable in `card_game.json` (`launch.lobby.events`). Without that
/// block the window has no Events button.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The clock the event day follows, in minutes from UTC: -480 is PST.
    pub utc_offset_minutes: i32,
    /// When the day's first event starts on that clock.
    pub first_start_minutes: u32,
    pub length_minutes: u32,
    pub pause_minutes: u32,
    pub per_day: u32,
    /// How often waiting players are paired.
    pub pairing_seconds: u32,
    /// How long a paired player may choose a deck.
    pub deck_seconds: u32,
    /// Coins for the first places, in order, and for everybody else who won a game.
    pub place_coins: Vec<u32>,
    pub taking_part_coins: u32,
    /// The card pack the first place opens; 0 for none.
    pub winner_pack: i32,
    /// (R) A game given up sooner than this was not really played: over the same opponent such a win
    /// counts once an event.
    #[serde(default = "short_game_seconds")]
    pub short_game_seconds: u32,
}

fn short_game_seconds() -> u32 {
    300
}

impl Settings {
    pub fn valid(&self) -> bool {
        let day = u64::from(self.per_day) * u64::from(self.length_minutes + self.pause_minutes);
        (-720..=840).contains(&self.utc_offset_minutes)
            && self.first_start_minutes < 1_440
            && (10..=1_440).contains(&self.length_minutes)
            && self.pause_minutes <= 1_440
            && (1..=48).contains(&self.per_day)
            && day <= 1_440
            && (1..=600).contains(&self.pairing_seconds)
            && (15..=600).contains(&self.deck_seconds)
            && self.place_coins.len() <= 100
            && self.place_coins.iter().chain([&self.taking_part_coins]).all(|coins| *coins <= 100_000)
            && self.winner_pack >= 0
            && self.short_game_seconds <= 3_600
    }

    fn slot_seconds(&self) -> i64 {
        i64::from(self.length_minutes + self.pause_minutes) * 60
    }

    /// The event that runs at `now` (Unix seconds), or the one that ended last.
    fn at(&self, now: i64) -> Session {
        let local = now + (i64::from(self.utc_offset_minutes) - i64::from(self.first_start_minutes)) * 60;
        let slot = (local.rem_euclid(DAY) / self.slot_seconds()).min(i64::from(self.per_day) - 1);
        self.session(local.div_euclid(DAY) * i64::from(self.per_day) + slot + 1)
    }

    /// Events are numbered through all days, from 1 on the first day of 1970.
    fn session(&self, number: i64) -> Session {
        let (day, slot) =
            ((number - 1).div_euclid(i64::from(self.per_day)), (number - 1).rem_euclid(i64::from(self.per_day)));
        let first = i64::from(self.first_start_minutes) - i64::from(self.utc_offset_minutes);
        let start = day * DAY + first * 60 + slot * self.slot_seconds();
        Session {
            id: i32::try_from(number).unwrap_or(0),
            day,
            start,
            end: start + i64::from(self.length_minutes) * 60,
            kind: Kind::of(number),
        }
    }

    /// The numbers of the events that start on this day of the calendar.
    fn on_day(&self, [year, month, day]: [i32; 3]) -> Vec<i32> {
        let Some(day) = days_since_1970(year, month, day) else {
            return Vec::new();
        };
        let per_day = i64::from(self.per_day);
        (1..=per_day).filter_map(|slot| i32::try_from(day * per_day + slot).ok()).filter(|id| *id > 0).collect()
    }
}

/// `None` for what is no date the calendar can show.
fn days_since_1970(year: i32, month: i32, day: i32) -> Option<i64> {
    if !(1970..=2200).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Years that begin in March, so that the leap day comes last.
    let (month, day) = (i64::from(month), i64::from(day));
    let year = i64::from(year) - i64::from(month <= 2);
    let in_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    Some(year * 365 + year / 4 - year / 100 + year / 400 + in_year - 719_468)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    HotStreak,
    Wins,
    /// The sphere's number on the cards.
    Sphere(i32),
}

impl Kind {
    /// (R) The kinds take turns, and so do the spheres.
    fn of(number: i64) -> Self {
        match (number - 1).rem_euclid(3) {
            0 => Self::HotStreak,
            1 => Self::Wins,
            _ => Self::Sphere(SPHERES[((number - 1).div_euclid(3)).rem_euclid(4) as usize].0),
        }
    }

    fn name(self) -> String {
        match self {
            Self::HotStreak => "Hot Streak Event".to_owned(),
            Self::Wins => "Wins Event".to_owned(),
            Self::Sphere(sphere) => format!("{} Sphere Event", sphere_name(sphere)),
        }
    }

    fn rules(self) -> String {
        let points = match self {
            Self::HotStreak => "Win as many games in a row as you can.".to_owned(),
            Self::Wins => "Win as many games as you can. Each win is worth 1 point.".to_owned(),
            Self::Sphere(sphere) => format!(
                "Each win is worth 1 point, or {SPHERE_WIN} points if more than half of your deck is {} cards.",
                sphere_name(sphere)
            ),
        };
        format!("{points} Beating the same opponent again only counts if you really played. If your connection is lost for a while and your opponent leaves, you lose that game.")
    }
}

pub(crate) fn sphere_name(sphere: i32) -> &'static str {
    SPHERES.iter().find(|(id, _)| *id == sphere).map_or("", |(_, name)| name)
}

/// The sphere more than half of the cards belong to, or 0 (the client's own test, `102f8430`).
pub fn deck_sphere(cards: impl ExactSizeIterator<Item = i32>) -> i32 {
    let half = cards.len() / 2;
    let mut counts = [0; SPHERES.len()];
    for card in cards {
        if let Some(at) = SPHERES.iter().position(|(sphere, _)| *sphere == card) {
            counts[at] += 1;
        }
    }
    SPHERES.iter().zip(counts).find(|(_, count)| *count > half).map_or(0, |((sphere, _), _)| *sphere)
}

/// One event of the timetable; the times are Unix seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: i32,
    day: i64,
    start: i64,
    end: i64,
    kind: Kind,
}

impl Session {
    fn runs(&self, now: i64) -> bool {
        (self.start..self.end).contains(&now)
    }
}

/// What a player did in the running event.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
struct Score {
    name: String,
    points: u32,
    wins: u32,
    games: u32,
    /// Wins in a row up to now.
    streak: u32,
    /// Every opponent met, and those beaten; one entry a game.
    met: Vec<i32>,
    beaten: Vec<i32>,
}

impl Score {
    /// Points per game in millionths, the client's "PPG".
    fn average(&self) -> u64 {
        u64::from(self.points) * 1_000_000 / u64::from(self.games.max(1))
    }
}

/// A player's place on the Top Duelist board.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
struct Rating {
    name: String,
    /// The event day the count of rated games is for.
    day: i64,
    today: u32,
    points: u32,
    /// Wins after the day's rated games.
    extra: u32,
    wins: u32,
    games: u32,
}

/// What an event owes a player until their card window is open and they have been paid.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Prize {
    pub session: i32,
    pub place: u32,
    pub coins: u32,
    /// 0 for none.
    pub pack: i32,
}

/// Everything that outlives a restart.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields, default)]
struct Book {
    session: i32,
    scores: BTreeMap<i32, Score>,
    /// The prizes of `session` have been given out.
    closed: bool,
    season: i64,
    ratings: BTreeMap<i32, Rating>,
    owed: BTreeMap<i32, Vec<Prize>>,
}

impl Book {
    /// The players of the event, best first: points, games won, points per game, who beat the other,
    /// the strength of the opponents met, then the server's draw. Without those in `hidden`.
    fn ranking(&self, hidden: &BTreeSet<i32>) -> Vec<i32> {
        let scores = &self.scores;
        let strength = |score: &Score| {
            let met = score.met.iter().filter_map(|account| scores.get(account));
            met.map(Score::average).sum::<u64>() / score.met.len().max(1) as u64
        };
        let equal = |score: &Score| (score.points, score.wins, score.average());
        let draw = |account: i32| crate::hash::mix64(((self.session as u64) << 32) ^ account as u64);
        let shown = scores.iter().filter(|(account, _)| !hidden.contains(account));
        let mut order: Vec<(i32, &Score)> = shown.map(|(account, score)| (*account, score)).collect();
        order.sort_by_key(|(account, score)| Reverse((equal(score), strength(score), draw(*account))));
        // Who beat whom only orders two: among more it can go round in a circle.
        let mut from = 0;
        while from < order.len() {
            let tied = order[from..].iter().take_while(|(_, score)| equal(score) == equal(order[from].1)).count();
            if tied == 2 {
                let [(one, first), (two, second)] = [order[from], order[from + 1]];
                let wins = |score: &Score, over: i32| score.beaten.iter().filter(|beaten| **beaten == over).count();
                if wins(second, one) > wins(first, two) {
                    order.swap(from, from + 1);
                }
            }
            from += tied;
        }
        order.into_iter().map(|(account, _)| account).collect()
    }

    /// What the places of the event are worth.
    fn prizes(&self, settings: &Settings, hidden: &BTreeSet<i32>) -> Vec<(i32, Prize)> {
        let mut prizes = Vec::new();
        for (at, account) in self.ranking(hidden).into_iter().enumerate() {
            let won = self.scores.get(&account).is_some_and(|score| score.points > 0);
            let coins = settings.place_coins.get(at).copied().unwrap_or(settings.taking_part_coins);
            let pack = if at == 0 { settings.winner_pack } else { 0 };
            if won && (coins > 0 || pack != 0) {
                let place = u32::try_from(at + 1).unwrap_or(u32::MAX);
                prizes.push((account, Prize { session: self.session, place, coins, pack }));
            }
        }
        prizes
    }

    fn owe(&mut self, prizes: Vec<(i32, Prize)>) {
        for (account, prize) in prizes {
            let owed = self.owed.entry(account).or_default();
            owed.push(prize);
            if owed.len() > MAX_OWED {
                owed.remove(0);
            }
        }
    }

    /// [`Events::follow`] for one book.
    fn follow(&mut self, people: &BTreeMap<i32, Option<String>>) {
        self.forget(people);
        let scores = self.scores.iter_mut().map(|(account, score)| (account, &mut score.name));
        let ratings = self.ratings.iter_mut().map(|(account, rating)| (account, &mut rating.name));
        for (account, shown) in scores.chain(ratings) {
            if let Some(Some(name)) = people.get(account) {
                shown.clone_from(name);
            }
        }
    }

    /// Of a character who is not in `people` nothing stays, a prize that waits included.
    fn forget(&mut self, people: &BTreeMap<i32, Option<String>>) {
        self.scores.retain(|account, _| people.contains_key(account));
        self.ratings.retain(|account, _| people.contains_key(account));
        self.owed.retain(|account, _| people.contains_key(account));
        for score in self.scores.values_mut() {
            score.met.retain(|other| people.contains_key(other));
            score.beaten.retain(|other| people.contains_key(other));
        }
    }
}

/// Takes deleted characters out of a book that no timetable uses now, and changes nothing else.
pub fn forget(path: &Path, people: &BTreeMap<i32, Option<String>>) -> io::Result<()> {
    let old: Book = match std::fs::read(path) {
        Ok(text) => serde_json::from_slice(&text)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let mut book = old.clone();
    book.forget(people);
    if book != old {
        crate::character_store::replace_bytes(path, &serde_json::to_vec(&book)?)?;
    }
    Ok(())
}

struct Guest {
    name: String,
    ready: bool,
    last_opponent: i32,
}

/// A match that counts for an event: when it began and who plays it. A player whose window is closed
/// when it ends is on the boards too.
struct Playing {
    since: i64,
    players: [(i32, String); 2],
}

/// An event that is over while some of its games still run; they count until the last one ends. A
/// restart ends every game, so the file holds its prizes as they stand and not this.
struct Late {
    book: Book,
    playing: BTreeMap<i32, Playing>,
}

/// The events of this server.
pub struct Events {
    settings: Settings,
    book: Book,
    here: BTreeMap<i32, Guest>,
    /// The matches that count for the event of the book.
    playing: BTreeMap<i32, Playing>,
    late: Vec<Late>,
    /// Banned players: no board names them and no place goes to them while the ban lasts.
    hidden: BTreeSet<i32>,
    next_pairing: i64,
    /// The boards in the windows are out of date.
    stale: bool,
    unsaved: bool,
    said: Vec<(i32, Vec<u8>)>,
}

/// An event match that is over: who sat there with which sphere's deck, and who won.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub match_id: i32,
    pub players: [i32; 2],
    pub spheres: [i32; 2],
    pub winner: Option<i32>,
    /// The rules ended it. Otherwise somebody left, ran out of time or never brought a deck.
    pub played: bool,
    /// A fault of the server ended it: it counts for nobody.
    pub broken: bool,
}

impl Events {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            book: Book::default(),
            here: BTreeMap::new(),
            playing: BTreeMap::new(),
            late: Vec::new(),
            hidden: BTreeSet::new(),
            next_pairing: 0,
            stale: false,
            unsaved: false,
            said: Vec::new(),
        }
    }

    /// Takes up the book of the last run. No file is an empty book.
    pub fn load(&mut self, path: &Path) -> io::Result<()> {
        match std::fs::read(path) {
            Ok(text) => self.book = serde_json::from_slice(&text)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /// Writes the book if it changed. A failed write is tried again at the next call.
    pub fn save(&mut self, path: &Path) -> io::Result<()> {
        if self.unsaved {
            let mut book = self.book.clone();
            for late in &self.late {
                book.owe(late.book.prizes(&self.settings, &self.hidden));
            }
            crate::character_store::replace_bytes(path, &serde_json::to_vec(&book)?)?;
            self.unsaved = false;
        }
        Ok(())
    }

    /// Brings the book in line with the server's characters, given with the name a board may show, or
    /// none for a banned player's. Of a deleted character nothing stays, a prize that waits included.
    pub fn follow(&mut self, people: &BTreeMap<i32, Option<String>>) {
        let before = self.book.clone();
        self.book.follow(people);
        let hidden = people.iter().filter(|(_, name)| name.is_none()).map(|(account, _)| *account).collect();
        for late in &mut self.late {
            late.book.follow(people);
        }
        self.unsaved |= self.book != before || !self.late.is_empty();
        self.stale |= self.book != before || self.hidden != hidden;
        self.hidden = hidden;
    }

    /// The messages since the last call, with the account each one is for.
    pub fn drain(&mut self) -> Vec<(i32, Vec<u8>)> {
        std::mem::take(&mut self.said)
    }

    fn say(&mut self, to: i32, body: Vec<u8>) {
        self.said.push((to, body));
    }

    /// A window opened the events lobby; its player is ready at once, as the rules say.
    pub fn enter(&mut self, now: i64, account: i32, name: &str) {
        let guest = Guest { name: name.to_owned(), ready: true, last_opponent: 0 };
        self.here.entry(account).or_insert(guest).ready = true;
        self.say(account, wire::ready_status(account, true));
        self.tell_state(now, account);
    }

    /// The window closed or went elsewhere.
    pub fn leave(&mut self, account: i32) {
        self.here.remove(&account);
    }

    /// The player is not paired until they press "Ready" again.
    pub fn rest(&mut self, account: i32) {
        if let Some(guest) = self.here.get_mut(&account) {
            guest.ready = false;
            self.say(account, wire::ready_status(account, false));
        }
    }

    /// One command of the events screen. What cannot be read or answered changes nothing.
    pub fn command(&mut self, now: i64, account: i32, body: &[u8]) {
        if !self.here.contains_key(&account) {
            return;
        }
        let Ok(request) = wire::request(body) else {
            return;
        };
        match request {
            wire::Request::Ready(true) => {
                if let Some(guest) = self.here.get_mut(&account) {
                    guest.ready = true;
                }
                self.say(account, wire::ready_status(account, true));
            }
            wire::Request::Ready(false) => self.rest(account),
            wire::Request::Current => self.tell_state(now, account),
            wire::Request::TotalPlayers => {
                let players = self.players();
                self.say(account, wire::total_players(account, players));
            }
            wire::Request::Board(wire::TOP_DUELISTS) => {
                let board = wire::board(account, wire::TOP_DUELISTS, &self.duelists());
                self.say(account, board);
            }
            wire::Request::Board(_) => {
                let board = wire::board(account, wire::THIS_EVENT, &self.standings());
                self.say(account, board);
            }
            wire::Request::Session(id) if id > 0 => {
                let session = self.settings.session(i64::from(id));
                self.say(account, wire::session(account, now, &session));
            }
            wire::Request::Session(_) => {}
            wire::Request::Day(date) => {
                let ids = self.settings.on_day(date);
                self.say(account, wire::sessions_on(account, date, &ids));
                // The window shows "[Loading from Server...]" for those it does not know, and never asks.
                for id in ids {
                    self.say(account, wire::session(account, now, &self.settings.session(i64::from(id))));
                }
            }
            wire::Request::Duelist => {
                self.tell_games_left(now, account);
            }
        }
    }

    fn players(&self) -> usize {
        self.here.len()
    }

    fn tell_games_left(&mut self, now: i64, account: i32) {
        let day = self.settings.at(now).day;
        let rating = self.book.ratings.get(&account).filter(|rating| rating.day == day);
        let left = RATED_GAMES.saturating_sub(rating.map_or(0, |rating| rating.today));
        self.say(account, wire::duelist(account, left));
    }

    fn tell_state(&mut self, now: i64, account: i32) {
        let session = self.settings.at(now);
        let state = wire::State {
            session: session.id,
            players: self.players(),
            games: self.playing.len(),
            runs: session.runs(now),
        };
        self.say(account, wire::state(account, &state));
    }

    /// Keeps the timetable. Call it often; `now` is in Unix seconds.
    pub fn tick(&mut self, now: i64) {
        let session = self.settings.at(now);
        let season = session.day.div_euclid(SEASON_DAYS);
        if self.book.season != season {
            (self.book.season, self.unsaved) = (season, true);
            self.book.ratings.clear();
        }
        if self.book.session != session.id {
            if self.playing.is_empty() {
                self.close();
            } else {
                // Its last games still run and count for it; the new event does not wait for them.
                let scores = std::mem::take(&mut self.book.scores);
                let book = Book { session: self.book.session, scores, ..Book::default() };
                self.late.push(Late { book, playing: std::mem::take(&mut self.playing) });
            }
            (self.book.session, self.unsaved, self.stale) = (session.id, true, true);
            self.book.closed = false;
            self.book.scores.clear();
        } else if !session.runs(now) && self.playing.is_empty() {
            self.close();
        }
        for late in &mut self.late {
            late.playing.retain(|_, game| now.saturating_sub(game.since) < LONGEST_GAME);
        }
        let (over, late) = std::mem::take(&mut self.late).into_iter().partition(|late| late.playing.is_empty());
        self.late = late;
        for late in over {
            self.book.owe(late.book.prizes(&self.settings, &self.hidden));
            self.unsaved = true;
        }
    }

    /// Gives out the prizes of the event in the book, once.
    fn close(&mut self) {
        if !self.book.closed {
            (self.book.closed, self.unsaved, self.stale) = (true, true, true);
            self.book.owe(self.book.prizes(&self.settings, &self.hidden));
        }
    }

    /// The next prize of a player whose window is open. It stays until [`Self::paid`]. With `no_room`
    /// for card packs, those wait and hold up no coins.
    pub fn owed(&self, account: i32, no_room: bool) -> Option<&Prize> {
        self.book.owed.get(&account)?.iter().find(|prize| prize.coins > 0 || !no_room)
    }

    /// The coins are paid first and the pack by itself, as it may have to wait for room. Save the book
    /// before the next prize of the same player: their own save only remembers the last one.
    pub fn paid(&mut self, account: i32, prize: &Prize) {
        let Some(owed) = self.book.owed.get_mut(&account) else {
            return;
        };
        let Some(at) = owed.iter().position(|one| one == prize) else {
            return;
        };
        if prize.coins > 0 && prize.pack != 0 {
            owed[at].coins = 0;
        } else {
            owed.remove(at);
        }
        if owed.is_empty() {
            self.book.owed.remove(&account);
        }
        self.unsaved = true;
    }

    /// Who plays whom now. Neighbours on the board meet, and not the same two again while somebody
    /// else waits. `free` says who can sit down, `along` who may meet.
    pub fn pairs(
        &mut self,
        now: i64,
        free: impl Fn(i32) -> bool,
        along: impl Fn(i32, i32) -> bool,
    ) -> Vec<[i32; 2]> {
        if now < self.next_pairing {
            return Vec::new();
        }
        self.next_pairing = now + i64::from(self.settings.pairing_seconds);
        self.refresh(now);
        if !self.settings.at(now).runs(now) {
            return Vec::new();
        }
        let points = |account: &i32| self.book.scores.get(account).map_or(0, |score| score.points);
        let ready = self.here.iter().filter(|(account, guest)| guest.ready && free(**account));
        let mut waiting: Vec<i32> = ready.map(|(account, _)| *account).collect();
        waiting.sort_by_key(|account| Reverse(points(account)));
        let met = |one: i32, two: i32| self.here.get(&one).is_some_and(|guest| guest.last_opponent == two);
        let mut pairs = Vec::new();
        for again in [false, true] {
            let mut left = Vec::new();
            while !waiting.is_empty() {
                let one = waiting.remove(0);
                match waiting.iter().position(|two| along(one, *two) && (again || !met(one, *two))) {
                    Some(at) => pairs.push([one, waiting.remove(at)]),
                    None => left.push(one),
                }
            }
            waiting = left;
        }
        pairs
    }

    /// The pair sits at this match.
    pub fn started(&mut self, now: i64, match_id: i32, [one, two]: [i32; 2]) {
        let named = |account: i32| (account, self.here.get(&account).map(|guest| guest.name.clone()).unwrap_or_default());
        self.playing.insert(match_id, Playing { since: now, players: [named(one), named(two)] });
        self.stale = true;
        for (account, opponent) in [(one, two), (two, one)] {
            if let Some(guest) = self.here.get_mut(&account) {
                guest.last_opponent = opponent;
            }
        }
    }

    /// Counts a match for the event it began in. One that a fault ended is not counted, and (R) neither
    /// is one that nobody won.
    pub fn finished(&mut self, now: i64, over: &Outcome) {
        let mut game = self.playing.remove(&over.match_id);
        let late = self.late.iter_mut().find(|late| late.playing.contains_key(&over.match_id));
        let (session, scores) = match late {
            Some(late) => {
                game = late.playing.remove(&over.match_id);
                (late.book.session, &mut late.book.scores)
            }
            None => (self.book.session, &mut self.book.scores),
        };
        let Some(game) = game else {
            return;
        };
        self.stale = true;
        if over.broken || over.winner.is_none() {
            return;
        }
        self.unsaved = true;
        let day = self.settings.at(now).day;
        let kind = self.settings.session(i64::from(session)).kind;
        let long = now.saturating_sub(game.since) >= i64::from(self.settings.short_game_seconds);
        let [one, two] = over.players;
        for (seat, (account, opponent)) in [(one, two), (two, one)].into_iter().enumerate() {
            let won = over.winner == Some(account);
            // By account: the draw for who starts can swap the seats.
            let name = game.players.iter().find(|(who, name)| *who == account && !name.is_empty());
            let score = scores.entry(account).or_default();
            // Two who only give up to each other would have a point every few seconds.
            if won && !over.played && !long && score.beaten.contains(&opponent) {
                continue;
            }
            score.games += 1;
            score.met.push(opponent);
            score.streak = if won { score.streak + 1 } else { 0 };
            if won {
                score.wins += 1;
                score.beaten.push(opponent);
            }
            score.points = match kind {
                Kind::HotStreak => score.points.max(score.streak),
                Kind::Wins => score.wins,
                Kind::Sphere(sphere) if won && over.spheres[seat] == sphere => score.points + SPHERE_WIN,
                Kind::Sphere(_) => score.points + u32::from(won),
            };
            let rating = self.book.ratings.entry(account).or_default();
            if rating.day != day {
                (rating.day, rating.today) = (day, 0);
            }
            rating.today += 1;
            rating.games += 1;
            rating.wins += u32::from(won);
            if rating.today <= RATED_GAMES {
                rating.points += if won { RATED_WIN } else { RATED_LOSS };
            } else {
                rating.extra += u32::from(won);
            }
            if let Some((_, name)) = name {
                (score.name, rating.name) = (name.clone(), name.clone());
            }
        }
    }

    fn standings(&self) -> Vec<wire::Row<'_>> {
        let scores = self.book.ranking(&self.hidden).into_iter().filter_map(|account| self.book.scores.get(&account));
        let row = |score: &'_ Score| [score.points, score.wins, score.games];
        scores.take(MAX_ROWS).map(|score| wire::Row { name: &score.name, values: row(score) }).collect()
    }

    fn duelists(&self) -> Vec<wire::Row<'_>> {
        let shown = self.book.ratings.iter().filter(|(account, _)| !self.hidden.contains(account));
        let mut order: Vec<&Rating> = shown.map(|(_, rating)| rating).collect();
        order.sort_by_key(|rating| Reverse((rating.points, rating.extra, rating.wins)));
        let row = |rating: &'_ Rating| [rating.points, rating.wins, rating.games.saturating_sub(rating.wins)];
        order.into_iter().take(MAX_ROWS).map(|rating| wire::Row { name: &rating.name, values: row(rating) }).collect()
    }

    /// Brings the screens of the lobby up to date after a change, at most once a pairing.
    fn refresh(&mut self, now: i64) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        let rows = self.standings();
        let board = |account: &i32| (*account, wire::board(*account, wire::THIS_EVENT, &rows));
        let boards: Vec<(i32, Vec<u8>)> = self.here.keys().map(board).collect();
        for (account, board) in boards {
            self.say(account, board);
            self.tell_state(now, account);
            self.tell_games_left(now, account);
        }
    }

    pub fn deck_seconds(&self) -> u32 {
        self.settings.deck_seconds
    }
}

/// Whether a window's command says that it leaves the events lobby.
pub fn leaves_lobby(body: &[u8]) -> bool {
    class_id(body).is_ok_and(|id| id == LEAVE) && group_of(LEAVE, body).is_ok_and(|group| group == wire::GROUP)
}

#[cfg(test)]
#[path = "card_events/tests.rs"]
mod tests;
