//! Card matches between two players on this server: tells `osfr_tools::card_match` which windows are
//! open and who sits behind them, passes their commands on and sends the answers. Who a player is,
//! their name, decks, friends and ignores and whether the account is a child's all come from the
//! server, never from the window.
use super::{
    Server, SessionId, card_listener::CardListener, contain, friends_routing::{OfflineIndex, OfflineStore},
    save, wrap_application,
};
use osfr_tools::{
    card_events::{self, Events, wire as events},
    chat,
    card_game::{Lobby, StarterCard, collection_with},
    card_match::{Duelist, Matches, Rules},
    card_rules::{play::Duels, script::{self, Scripts}},
    card_service::{
        CASUAL_GROUP, CardWindow, JOIN, account_id, class_id, join_request, random_bytes, starter_deck,
    },
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Bound,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// (R) What all matches together may take of each [`SHARE_MS`]: the world's own tick is that long.
const WORK: Duration = Duration::from_millis(10);
const SHARE_MS: u64 = 50;
/// (R) What of that all computer players together may take; people's commands go first.
const COMPUTERS_WORK: Duration = Duration::from_millis(1);
/// (R) Seconds between two looks for players whose prize waits, and tries to write the events' book.
const PRIZES_EVERY: i64 = 5;
/// (R) How soon a new name, a ban or a deletion reaches the events' book.
const PEOPLE_EVERY_MS: u64 = 60_000;
/// (R) Prizes tried in one look, each with a character save; the rest follows a second later.
const PRIZES_AT_ONCE: usize = 3;
/// The events' book, beside the character save.
const BOOK: &str = "card_events.json";
/// (R) A window's line and the player's own word that they closed the game (39/6) take different ways.
/// The word counts this long after the line; a player who closes a dead window later may come back.
const CLOSING_MS: u64 = 5_000;

#[derive(Default)]
pub(super) struct CardMatches {
    matches: Matches,
    /// The window each player is known to have open.
    here: BTreeMap<i32, CardWindow>,
    /// Windows whose line just went: when, and the game session they belonged to.
    gone: BTreeMap<i32, (u64, SessionId)>,
    /// When the running share of work began, and how much of it is used up.
    share_ms: u64,
    worked: Duration,
    computers_worked: Duration,
    /// The tournaments and where their book is kept; none without a timetable.
    events: Option<(Events, PathBuf)>,
    next_prizes: i64,
    /// The last account a prize was tried for; the next look goes on after it.
    last_prize: i32,
    /// Whose collection had no room for a pack. It is tried again when they open their cards anew.
    no_room: BTreeSet<i32>,
    /// Whose event coins were refused; they wait like those packs.
    refused: BTreeSet<i32>,
}

impl CardMatches {
    pub(super) fn new(lobby: &Lobby, state: &Path) -> Self {
        // Without rules every attempt to make a match is refused with a sentence that says so.
        let named = std::env::var_os(SCRIPTS).map(PathBuf::from);
        let rules = rules(named.as_deref().or(script::client_folder()));
        let events = lobby.events.clone().and_then(|settings| {
            let (mut events, book) = (Events::new(settings), state.with_file_name(BOOK));
            // A book that cannot be read is left as it is: no events, rather than lost prizes.
            match events.load(&book) {
                Ok(()) => Some((events, book)),
                Err(error) => {
                    println!("{}", json!({"event":"card_events_unavailable","reason":error.to_string()}));
                    None
                }
            }
        });
        let mut matches = Matches::new(rules, lobby.matches, CASUAL_GROUP);
        let left_out = matches.offer(lobby.computers.clone());
        if left_out > 0 {
            println!("{}", json!({"event":"card_computers_left_out","count":left_out}));
        }
        Self { matches, events, ..Self::default() }
    }

    /// Whether this command was for the events alone. `name` is the player's.
    fn for_events(&mut self, now: i64, account: i32, name: &str, body: &[u8]) -> bool {
        let Some((events, _)) = &mut self.events else {
            return false;
        };
        let group = match class_id(body) {
            Ok(JOIN) => join_request(body).ok().map(|(group, _)| group),
            _ => None,
        };
        if group == Some(events::GROUP) {
            events.enter(now, account, name);
            if let Some(reason) = self.matches.keeps_out(account) {
                events.rest(account);
                self.matches.refuse(account, reason);
            }
            return true;
        }
        let leaves = card_events::leaves_lobby(body);
        // A window may leave the lobby for the match it was paired for.
        if (leaves || group.is_some_and(|group| group <= CASUAL_GROUP)) && !self.matches.is_seated(account) {
            events.leave(account);
        }
        let asks = class_id(body).is_ok_and(|id| events::is_request(id) && id != events::DONT_PLAY);
        if asks {
            events.command(now, account, body);
        }
        // The root group is no lobby of matches.
        leaves || asks || group.is_some_and(|group| group < CASUAL_GROUP)
    }

    fn run_events(&mut self, now: i64, now_ms: u64) {
        let Some((events, _)) = &mut self.events else {
            return;
        };
        events.tick(now);
        // Before the pairing, or the two who brought no deck meet again at once.
        for account in self.matches.absent() {
            events.rest(account);
        }
        let matches = &self.matches;
        let pairs = events.pairs(now, |one| matches.is_free(one), |one, two| matches.may_meet(one, two));
        for pair in pairs {
            if let Some(id) = self.matches.pair(now_ms, pair, events.deck_seconds()) {
                events.started(now, id, pair);
                println!("{}", json!({"event":"card_event_match","match":id,"players":pair}));
            }
        }
    }
}

/// The next few in `here` who are owed a prize, going round from the account after `last`: saves that
/// fail hold up nobody else.
fn next_owed<T: Copy>(here: &BTreeMap<i32, T>, last: i32, owed: impl Fn(i32) -> bool) -> Vec<(i32, T)> {
    let round = here.range((Bound::Excluded(last), Bound::Unbounded)).chain(here.range(..=last));
    round.filter(|(account, _)| owed(**account)).map(|(account, it)| (*account, *it)).take(PRIZES_AT_ONCE).collect()
}

/// Every character of this server as the events know them, with the name their boards may show. The
/// index leaves out a name no social list takes. Such a character has no card window either (`duelist`),
/// so none is taken for deleted while the events still know it.
pub(super) fn people(index: &OfflineIndex, now: u64) -> BTreeMap<i32, Option<String>> {
    index.identities.keys().map(|guid| (account_id(*guid), index.name_on_a_board(*guid, "", now))).collect()
}

/// The last comparison of the events' book with the accounts.
#[derive(Default)]
pub(super) struct PeopleLook {
    at_ms: Option<u64>,
    /// The log names a failure once, until a look succeeds again.
    reported: bool,
}

/// Brings the events' book in line with the accounts. Without `events` (no timetable, no card game, or a
/// book that could not be read at the start) only deleted characters are taken out of the file.
pub(super) fn follow_accounts(
    events: Option<&mut Events>,
    book: &Path,
    accounts: Option<&mut OfflineStore>,
) -> std::io::Result<()> {
    if events.is_none() && !book.exists() {
        return Ok(());
    }
    // Accounts that can't be read now leave the book as it was.
    let Some(index) = accounts.and_then(OfflineStore::index) else {
        return Ok(());
    };
    let people = people(&index, osfr_tools::moderation::unix_now());
    match events {
        Some(events) => events.follow(&people),
        None => card_events::forget(book, &people)?,
    }
    Ok(())
}

fn unix_seconds() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(0)
}

/// The host's setting: a client's `tcg/data/archetypes`. The card rules are the client's own scripts,
/// which the server does not bring. Without it they are taken from the client `--client-locale` names.
const SCRIPTS: &str = "FREEREALMS_CARD_SCRIPTS";

fn rules(folder: Option<&Path>) -> Option<Arc<dyn Rules>> {
    let none = || std::io::Error::other(format!("no game client is known; {SCRIPTS} names its card scripts"));
    match folder.ok_or_else(none).and_then(Scripts::load) {
        Ok(scripts) => {
            println!("{}", json!({"event":"card_rules_loaded","cards":scripts.cards.len()}));
            Some(Arc::new(Duels::new(scripts)))
        }
        Err(error) => {
            println!("{}", json!({"event":"card_rules_unavailable","reason":error.to_string()}));
            None
        }
    }
}

impl Server {
    /// Once a minute, whether or not this server has a card game now.
    pub(super) fn poll_card_people(&mut self, now_ms: u64) {
        // Another copy of the world has the book in its memory.
        if !osfr_tools::playing::is_first() || self.card_people.at_ms.is_some_and(|at| now_ms.saturating_sub(at) < PEOPLE_EVERY_MS) {
            return;
        }
        self.card_people.at_ms = Some(now_ms);
        let events = self.card.as_mut().and_then(|card| card.matches.events.as_mut()).map(|(events, _)| events);
        let book = self.options.state.with_file_name(BOOK);
        let accounts = self.world.friend_store.as_mut();
        // A fault here must not take the game server along.
        let done = contain(|| Ok(follow_accounts(events, &book, accounts)?));
        let failed = done.is_err();
        if let Err(error) = done
            && !self.card_people.reported
        {
            println!("{}", json!({"event":"card_events_not_cleaned","reason":error.to_string()}));
        }
        self.card_people.reported = failed;
    }

    pub(super) fn poll_card_matches(&mut self, card: &mut CardListener, now_ms: u64) {
        let mut open = BTreeMap::new();
        for window in card.windows() {
            // A window whose session ended or opened another one no longer counts.
            // Its line would keep its place until it had been silent for long.
            if let Some(session) = self.card_session(window) {
                card.matches.gone.insert(account_id(window.character), (now_ms, session.id));
                open.insert(account_id(window.character), window);
            } else {
                card.close(window, "session_over");
            }
        }
        let known = std::mem::take(&mut card.matches.here);
        for (account, window) in known {
            if open.get(&account) == Some(&window) {
                card.matches.here.insert(account, window);
            } else {
                card.matches.matches.leave(now_ms, account);
                card.matches.no_room.remove(&account);
                card.matches.refused.remove(&account);
                if let Some((events, _)) = &mut card.matches.events {
                    events.leave(account);
                }
            }
        }
        card.matches.gone.retain(|account, (seen_ms, session)| {
            if open.contains_key(account) {
                return true;
            }
            let closed = self.sessions.values().find(|live| live.id == *session)
                .and_then(|live| live.gateway.gameplay())
                .is_some_and(|game| !game.card_game_open());
            if closed {
                card.matches.matches.left(now_ms, *account);
            }
            !closed && now_ms.saturating_sub(*seen_ms) < CLOSING_MS
        });
        for (account, window) in open {
            if !card.matches.here.contains_key(&account)
                && let Some(player) = self.duelist(window, card.starter())
            {
                card.matches.here.insert(account, window);
                card.matches.matches.enter(now_ms, player);
            }
        }
        if now_ms.saturating_sub(card.matches.share_ms) >= SHARE_MS {
            let passed_ms = now_ms.saturating_sub(card.matches.share_ms);
            card.matches.share_ms = now_ms;
            card.matches.worked = still_owed(card.matches.worked, WORK, passed_ms);
            card.matches.computers_worked = still_owed(card.matches.computers_worked, COMPUTERS_WORK, passed_ms);
        }
        let now = unix_seconds();
        let (began, before) = (Instant::now(), card.matches.worked);
        // One command is never cut short; what it took too long is taken from the next shares.
        while before + began.elapsed() < WORK
            && let Some((window, body)) = card.next_match_command()
        {
            let account = account_id(window.character);
            if card.matches.here.get(&account) != Some(&window) {
                continue;
            }
            // Fresh each time: decks, friends and ignores change while the window is open.
            let (Some(player), Ok(seed)) = (self.duelist(window, card.starter()), random_bytes())
            else {
                continue;
            };
            let name = player.name.clone();
            card.matches.matches.enter(now_ms, player);
            if !card.matches.for_events(now, account, &name, &body) {
                card.matches.matches.command(now_ms, account, &body, seed);
            }
        }
        let (theirs, owed) = (Instant::now(), card.matches.computers_worked);
        card.matches.matches.computers_play(now_ms, || {
            before + began.elapsed() < WORK && owed + theirs.elapsed() < COMPUTERS_WORK
        });
        card.matches.computers_worked = owed + theirs.elapsed();
        card.matches.worked = before + began.elapsed();
        card.matches.matches.tick(now_ms);
        card.matches.run_events(now, now_ms);
        let unwelcome = card.matches.matches.unwelcome();
        let (said, finished) = card.matches.matches.drain();
        for said in said {
            if let Some(window) = card.matches.here.get(&said.to).copied() {
                card.send(window, &said.body);
            }
        }
        for account in unwelcome {
            if let Some(window) = card.matches.here.get(&account).copied() {
                card.close(window, "too_many_refused_moves");
            }
        }
        for over in finished {
            if let (Some(spheres), Some((events, _))) = (over.event, &mut card.matches.events) {
                let (match_id, players, winner, broken) =
                    (over.match_id, over.players, over.winner, over.broken);
                let played = over.loss.is_none();
                let over = card_events::Outcome { match_id, players, spheres, winner, played, broken };
                events.finished(now, &over);
            }
            println!(
                "{}",
                json!({
                    "event":"card_match_over","match":over.match_id,"players":over.players,
                    "winner":over.winner,"loss":over.loss.map(|loss| loss as i32),
                    "broken":over.broken,"computer":over.computer
                })
            );
            for (account, feats) in over.players.into_iter().zip(&over.feats).filter(|_| !over.broken) {
                if let Some(window) = card.matches.here.get(&account).copied() {
                    // Beating a computer is no win: only what was done in the match counts.
                    let won = over.winner == Some(account) && over.loss.is_none() && !over.computer;
                    self.settle_card(window, |game| Ok(game.card_match_over(feats, won)));
                }
            }
        }
        let said = card.matches.events.as_mut().map(|(events, _)| events.drain()).unwrap_or_default();
        for (to, body) in said {
            if let Some(window) = card.matches.here.get(&to).copied() {
                card.send(window, &body);
            }
        }
        if now >= card.matches.next_prizes {
            card.matches.next_prizes = now + PRIZES_EVERY;
            self.settle_card_events(now, &mut card.matches);
        }
    }

    /// Writes the events' book, then pays a few of those who are here one prize each. The
    /// character's own save keeps the last event paid, so a crash before the book is written again
    /// never pays twice.
    fn settle_card_events(&mut self, now: i64, matches: &mut CardMatches) {
        let Some((events, book)) = &mut matches.events else {
            return;
        };
        if let Err(error) = events.save(book) {
            println!("{}", json!({"event":"card_events_save_failed","reason":error.to_string()}));
            return;
        }
        let turn = next_owed(&matches.here, matches.last_prize, |account| {
            !matches.refused.contains(&account)
                && events.owed(account, matches.no_room.contains(&account)).is_some()
        });
        if turn.len() == PRIZES_AT_ONCE {
            matches.next_prizes = now + 1;
        }
        for (account, window) in turn {
            matches.last_prize = account;
            let Some(prize) = events.owed(account, matches.no_room.contains(&account)).cloned() else {
                continue;
            };
            match self.pay_card_event(window, &prize) {
                Some(true) => events.paid(account, &prize),
                Some(false) => {
                    let waiting = if prize.coins > 0 { &mut matches.refused } else { &mut matches.no_room };
                    waiting.insert(account);
                }
                None => {}
            }
        }
    }

    /// Pays one prize, staged like a duel's: whether the player could take it. `None` when it could not be
    /// saved; it is tried again.
    fn pay_card_event(&mut self, window: CardWindow, prize: &card_events::Prize) -> Option<bool> {
        let character = window.character;
        let session = self.card_session(window)?;
        let mut staged = session.gateway.clone();
        let out = match staged.gameplay_mut()?.pay_card_event(character, prize).ok()? {
            Ok(out) => out,
            Err(why) => {
                // The prize stays owed, whether or not this line arrives.
                let _ = session.queue_shared_message(&wrap_application(&chat::system(why)));
                return Some(false);
            }
        };
        if out.changed && save(&session.state_path, &staged.snapshot()).is_err() {
            println!("{}", json!({"event":"card_event_prize_save_failed","character":character}));
            return None;
        }
        session.gateway = staged;
        for reply in out.replies {
            if session.queue_shared_message(&wrap_application(&reply)).is_err() {
                break;
            }
        }
        println!(
            "{}",
            json!({
                "event":"card_event_prize","character":character,"session":prize.session,
                "place":prize.place,"coins":prize.coins,"pack":prize.pack
            })
        );
        Some(true)
    }

    /// The player behind a window, or `None` while the server does not know their character.
    fn duelist(&mut self, window: CardWindow, starter: &[StarterCard]) -> Option<Duelist> {
        let session = self.card_session(window)?;
        let underage = session.chat_permissions.is_underage();
        let game = session.gateway.gameplay()?;
        let owned = collection_with(starter, &game.earned_cards());
        let mut decks = game.built_decks();
        decks.retain(|deck| deck.storable(&owned));
        decks.push(starter_deck(starter));
        let social = self.world.social.profile(window.character)?;
        let accounts = |players: Vec<&u64>| players.into_iter().map(|guid| account_id(*guid)).collect();
        Some(Duelist {
            account: account_id(window.character),
            name: social.name.display(),
            underage,
            friends: accounts(social.friends.keys().collect()),
            ignores: accounts(social.ignored.keys().collect()),
            decks,
        })
    }
}

/// What of `worked` is more than the time that `passed_ms` gave, a `share` for each [`SHARE_MS`].
/// At most 50 shares (2.5 s): a computer that stood still must not stop all matches for long.
fn still_owed(worked: Duration, share: Duration, passed_ms: u64) -> Duration {
    let shares = u32::try_from(passed_ms / SHARE_MS).unwrap_or(u32::MAX);
    worked.saturating_sub(share.saturating_mul(shares)).min(share * 50)
}

#[cfg(test)]
mod tests {
    use super::*;
    use osfr_tools::{card_match::{Game, Seed}, card_service::member_join};

    /// No game is dealt here.
    struct NoGame;
    impl Rules for NoGame {
        fn unplayable(&self, _: &[i32]) -> Vec<String> {
            Vec::new()
        }
        fn deal(&self, _: [Vec<i32>; 2], _: [i32; 2], _: i32, _: Seed) -> Box<dyn Game> {
            unreachable!()
        }
    }

    #[test]
    fn two_who_brought_no_deck_are_not_paired_again() {
        let timetable = serde_json::from_value(json!({
            "utc_offset_minutes": 0, "first_start_minutes": 0, "length_minutes": 1440, "pause_minutes": 0,
            "per_day": 1, "pairing_seconds": 1, "deck_seconds": 60, "place_coins": [], "taking_part_coins": 0,
            "winner_pack": 0
        }));
        let mut card = CardMatches {
            matches: Matches::new(Some(Arc::new(NoGame)), Default::default(), CASUAL_GROUP),
            events: Some((Events::new(timetable.unwrap()), PathBuf::new())),
            ..CardMatches::default()
        };
        const START: i64 = 1_798_329_600;
        for account in [1, 2] {
            card.matches.enter(0, Duelist { account, ..Duelist::default() });
            assert!(card.for_events(START, account, "", &member_join(0, events::GROUP, 1, "")));
        }
        for second in 0..=70 {
            card.matches.tick(second * 1_000);
            card.run_events(START + i64::try_from(second).unwrap(), second * 1_000);
            assert_eq!(card.matches.is_free(1), second >= 60, "{second}");
        }
    }

    #[test]
    fn prizes_go_round_so_that_failing_saves_hold_up_nobody() {
        let here: BTreeMap<i32, ()> = [1, 2, 3, 4, 5, i32::MAX].map(|account| (account, ())).into();
        let turn = |last, owed: &[i32]| -> Vec<i32> {
            next_owed(&here, last, |account| owed.contains(&account)).into_iter().map(|(account, ())| account).collect()
        };
        let all = [1, 2, 4, 5, i32::MAX];
        assert_eq!(turn(0, &all), [1, 2, 4]);
        assert_eq!(turn(4, &all), [5, i32::MAX, 1]);
        assert_eq!(turn(i32::MAX, &all), [1, 2, 4]);
        assert_eq!(turn(4, &[2]), [2]);
        assert!(turn(4, &[]).is_empty());
    }

    #[test]
    fn the_scripts_are_found_in_the_client_the_locale_belongs_to() {
        let client = super::super::tests::test_support::Scratch::new("card-scripts");
        let folder = script::beside(&client.path().join("locale"));
        assert!(folder.starts_with(client.path()) && rules(Some(&folder)).is_none() && rules(None).is_none());
        std::fs::create_dir_all(&folder).unwrap();
        for file in script::FILES {
            // An index with no objects.
            std::fs::write(folder.join(file), if file.ends_with("ndex.dat") { &[0; 2][..] } else { &[] }).unwrap();
        }
        assert!(rules(Some(&folder)).is_some());
    }

    #[test]
    fn long_commands_take_no_more_than_the_matches_share_of_the_time() {
        let long = Duration::from_millis(25);
        let (mut worked, mut all) = (Duration::ZERO, Duration::ZERO);
        for _ in 0..200 {
            worked = still_owed(worked, WORK, SHARE_MS);
            while worked < WORK {
                worked += long;
                all += long;
            }
        }
        assert!((WORK * 199..=WORK * 200 + long).contains(&all), "{all:?}");
        assert_eq!(still_owed(long, WORK, 0), long);
        assert_eq!(still_owed(long, WORK, u64::MAX), Duration::ZERO);
        assert_eq!(still_owed(Duration::from_secs(10), WORK, SHARE_MS), WORK * 50);
    }
}
