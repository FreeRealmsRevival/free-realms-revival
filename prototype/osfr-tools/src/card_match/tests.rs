//! A match from the first click to the end, over a toy game: each seat is dealt a secret, and a
//! move by the seat on turn passes the turn. The third move wins.
use super::*;
use crate::card_service::{Reader, put_int, put_string, sync_command};

const ANNA: i32 = 11;
const BEN: i32 = 22;
const KIM: i32 = 33;
const BAD_CARD: i32 = 666;
const MOVE: i32 = 62;
const BROKEN_MOVE: i32 = 60;
/// The server ends the game for it, and the mover loses.
const ENDLESS_MOVE: i32 = 61;

struct Toy;

struct ToyGame {
    accounts: [i32; 2],
    decks: [Vec<i32>; 2],
    id: i32,
    turn: usize,
    moves: u32,
}

impl ToyGame {
    fn waiting(&self) -> [bool; 2] {
        [self.turn == 0, self.turn == 1]
    }

    /// The first card of each deck stands for a hidden hand; a watcher is told of none.
    fn hand(&self, seat: usize) -> Vec<u8> {
        let account = self.accounts.get(seat).copied().unwrap_or(0);
        let mut body = wire::game_command(68, 2, account, self.id);
        put_int(&mut body, self.decks.get(seat).map_or(0, |deck| deck[0]));
        body
    }
}

const SEED: Seed = [1; 32];

impl Rules for Toy {
    fn unplayable(&self, deck: &[i32]) -> Vec<String> {
        deck.iter().filter(|card| **card == BAD_CARD).map(|_| "Odd Card".to_owned()).collect()
    }

    fn deal(&self, decks: [Vec<i32>; 2], accounts: [i32; 2], id: i32, _: Seed) -> Box<dyn Game> {
        Box::new(ToyGame { accounts, decks, id, turn: 0, moves: 0 })
    }
}

impl Game for ToyGame {
    fn open(&mut self) -> Step {
        let to = [vec![self.hand(0)], vec![self.hand(1)], vec![self.hand(WATCHER)]];
        Step { to, waiting: self.waiting(), ..Step::default() }
    }

    fn act(&mut self, seat: usize, body: &[u8]) -> Option<Step> {
        assert_ne!(class_id(body).unwrap(), BROKEN_MOVE, "a fault of the engine, for a test");
        if seat != self.turn {
            return None;
        }
        if class_id(body).unwrap() == ENDLESS_MOVE {
            return Some(Step { result: Some(Some(1 - seat)), cut_short: true, ..Step::default() });
        }
        self.moves += 1;
        self.turn = 1 - self.turn;
        let result = (self.moves == 3).then_some(Some(seat));
        Some(Step { waiting: self.waiting(), result, ..Step::default() })
    }

    fn options(&self, seat: usize) -> Options {
        let body = wire::game_command(MOVE, 3, self.accounts[seat], self.id);
        let all = if seat == self.turn { vec![Choice { body, uses: None }] } else { Vec::new() };
        Options { turn: self.moves, all }
    }

    fn resume(&mut self, seat: usize) -> Option<Vec<Vec<u8>>> {
        assert_ne!(self.moves, 2, "a fault of the engine, for a test");
        Some(vec![self.hand(seat)])
    }
}

/// Anna's cards are 501, Ben's 502, so either is easy to find in what the other is sent.
fn duelist(account: i32, name: &str, card: i32) -> Duelist {
    let deck = |id: &str, card| BuiltDeck { id: id.into(), name: id.into(), cards: vec![card; 40] };
    Duelist {
        account,
        name: name.into(),
        decks: vec![deck("Good", card), deck("Odd", BAD_CARD)],
        ..Duelist::default()
    }
}

fn lobby() -> Matches {
    let mut matches = Matches::new(Some(Arc::new(Toy)), Limits::default(), 2);
    matches.enter(0, duelist(ANNA, "Anna", 501));
    matches.enter(0, duelist(BEN, "Ben", 502));
    matches
}

/// The client's 94, as `1043dda0` fills it.
fn new_match(deck: &str, friends_only: bool) -> Vec<u8> {
    new_match_with(deck, if friends_only { &[1, 3] } else { &[3] })
}

/// `restrictions`: 1 for friends only, 3 for "Allow Observers".
fn new_match_with(deck: &str, restrictions: &[i32]) -> Vec<u8> {
    let mut body = sync_command(ADD_GROUPS, 1, [0, 1, 104, 3, 104, 3, 0, 23, 1, 3]);
    for value in [0xFB1, 22, 4, 1, 1, 1, 0xFA5, 22, 4, 6, 1] {
        put_int(&mut body, value);
    }
    put_int(&mut body, restrictions.len() as i32);
    for value in restrictions {
        put_int(&mut body, *value);
    }
    for value in [0xFB0, 22, 4, 3, 1] {
        put_int(&mut body, value);
    }
    put_string(&mut body, deck);
    for value in [1, 1, 1, 1] {
        put_int(&mut body, value);
    }
    body
}

fn choose(id: i32, deck: &str) -> Vec<u8> {
    let mut body = sync_command(wire::SELECT_DECK, 2, [wire::SELECT_DECK, 2, 0, id]);
    put_string(&mut body, deck);
    for value in [0, 1] {
        put_int(&mut body, value);
    }
    body
}

fn join(id: i32) -> Vec<u8> {
    member_join(0, id, wire::PLAYER_ROLE, "")
}

fn classes(said: &[Said], to: i32) -> Vec<i32> {
    said.iter().filter(|said| said.to == to).map(|said| class_id(&said.body).unwrap()).collect()
}

/// The text of the refusals sent to `to`.
fn refusals(said: &[Said], to: i32) -> String {
    let texts = said.iter().filter(|said| said.to == to).filter_map(|said| {
        let mut reader = Reader::new(&said.body);
        let id = reader.int().ok()?;
        for _ in 0..3 {
            reader.int().ok()?;
        }
        (id == 107).then(|| reader.string().ok()).flatten()
    });
    texts.collect::<Vec<_>>().join("|")
}

/// Both at a table and ready, everything said so far included; the seat on turn first.
fn started(matches: &mut Matches) -> (i32, [i32; 2], Vec<Said>) {
    assert!(is_about_a_match(&join(FIRST_MATCH)) && !is_about_a_match(&join(2)));
    matches.command(0, ANNA, &new_match("Good", false), SEED);
    let id = matches.last_id;
    matches.command(0, BEN, &join(id), SEED);
    matches.command(0, BEN, &choose(id, "Good"), SEED);
    matches.command(0, ANNA, &wire::set_ready(0, id, true), SEED);
    matches.command(0, BEN, &wire::set_ready(0, id, true), SEED);
    let order: [i32; 2] = matches.tables[&id].accounts().try_into().unwrap();
    (id, order, matches.drain().0)
}

/// Lets time pass as the server does, in small steps.
fn wait(matches: &mut Matches, from_ms: u64, seconds: u64) -> u64 {
    for second in 1..=seconds {
        matches.tick(from_ms + second * 1_000);
    }
    from_ms + seconds * 1_000
}

#[test]
fn two_players_meet_play_and_never_see_the_others_cards() {
    let mut matches = lobby();
    let (id, [first, second], said) = started(&mut matches);
    for account in [ANNA, BEN] {
        let classes = classes(&said, account);
        assert!(classes.ends_with(&[124, 90008, 90007, 68]), "{classes:?}");
    }
    let mut foreign = Vec::new();
    put_int(&mut foreign, 502);
    let to_anna = said.iter().filter(|said| said.to == ANNA);
    for said in to_anna {
        assert!(!said.body.windows(foreign.len()).any(|part| part == foreign), "{said:?}");
    }

    let play = |player| wire::game_command(MOVE, 3, player, id);
    // Out of turn, and in the other player's name: the seat comes from the login.
    matches.command(1, second, &play(first), SEED);
    assert!(matches.finished.is_empty());
    for player in [first, second, first] {
        matches.command(1, player, &play(player), SEED);
    }
    let (_, finished) = matches.drain();
    assert_eq!(finished.len(), 1);
    assert_eq!((finished[0].winner, finished[0].loss), (Some(first), None));
}

#[test]
fn a_computer_player_takes_its_time_and_only_the_time_it_is_given() {
    let limits = Limits { computers: 1, ..Limits::default() };
    let mut matches = Matches::new(Some(Arc::new(Toy)), limits, 2);
    let decks = [(vec![503; 40], false), (vec![BAD_CARD; 40], false), ((1..=40).chain([BAD_CARD]).collect(), true)];
    let on_offer = decks.map(|(cards, drawn)| Opponent { cards, drawn });
    assert_eq!(matches.offer(on_offer.into()), 1, "one has a card nobody can play");
    let tables = |matches: &Matches, guest| -> Vec<i32> {
        let theirs = |table: &Table| table.computer().is_some() && table.invited == Some(guest) && !table.started();
        matches.tables.iter().filter(|(_, table)| theirs(table)).map(|(id, _)| *id).collect()
    };
    let sit = |matches: &mut Matches, who, id| {
        matches.command(0, who, &join(id), SEED);
        matches.command(0, who, &choose(id, "Good"), SEED);
        matches.command(0, who, &wire::set_ready(0, id, true), SEED);
    };
    matches.enter(0, duelist(ANNA, "Anna", 501));
    matches.enter(0, duelist(BEN, "Ben", 502));
    let (hers, his) = (tables(&matches, ANNA), tables(&matches, BEN));
    assert_eq!((hers.len(), his.len()), (2, 2));
    let names: Vec<_> = hers.iter().map(|id| matches.tables[id].seats[0].name.as_str()).collect();
    assert_eq!(names, ["Computer Player (Mixed)", "Computer Player (Random)"]);
    assert!(matches.tables[&hers[0]].shown.iter().eq([&ANNA]), "Ben has his own");
    matches.command(0, BEN, &join(hers[0]), SEED);
    assert!(!matches.is_seated(BEN));

    let id = hers[0];
    sit(&mut matches, ANNA, id);
    let computer = COMPUTER_ACCOUNT + id;
    assert_eq!(matches.tables[&id].accounts(), [ANNA, computer]);
    matches.drain();
    sit(&mut matches, BEN, his[1]);
    assert_eq!(refusals(&matches.drain().0, BEN), NO_COMPUTER, "one at a time here");
    matches.walk_out(0, his[1], BEN);
    assert_eq!(tables(&matches, BEN), his, "the table waits for him");

    let waits_for = |matches: &Matches| matches.tables[&id].game.as_ref().map(|game| game.waiting);
    let hers_to_move = Some([true, false]);
    assert_eq!(waits_for(&matches), hers_to_move);
    matches.command(0, ANNA, &wire::game_command(MOVE, 3, ANNA, id), SEED);
    matches.computers_play(0, || true);
    matches.computers_play(999, || true);
    assert_eq!(waits_for(&matches), Some([false, true]), "a person could not follow");
    matches.computers_play(2_000, || false);
    assert_eq!(waits_for(&matches), Some([false, true]), "no time is left");
    matches.computers_play(2_000, || true);
    assert_eq!(waits_for(&matches), hers_to_move);
    matches.command(2_000, ANNA, &wire::game_command(MOVE, 3, ANNA, id), SEED);
    let (_, finished) = matches.drain();
    assert_eq!((finished[0].players, finished[0].winner, finished[0].computer), ([ANNA, computer], Some(ANNA), true));
    matches.walk_out(3_000, id, ANNA);
    matches.tick(3_000);
    assert!(!matches.tables.contains_key(&id));
    assert_eq!(tables(&matches, ANNA).len(), 2, "there is a new one");
    matches.leave(3_000, ANNA);
    assert!(tables(&matches, ANNA).is_empty());
    sit(&mut matches, BEN, his[1]);
    let drawn = matches.tables[&his[1]].seats.iter().find_map(|seat| seat.computer.as_ref()).unwrap().deck.clone();
    assert_eq!(drawn.len(), 40);
    assert!(drawn.iter().all(|card| drawn.iter().filter(|other| *other == card).count() == 2));
}

#[test]
fn a_server_that_allows_no_computer_matches_offers_no_tables() {
    let mut matches = Matches::new(Some(Arc::new(Toy)), Limits { computers: 0, ..Limits::default() }, 2);
    assert_eq!(matches.offer(vec![Opponent { cards: vec![503; 40], drawn: false }]), 0);
    matches.enter(0, duelist(ANNA, "Anna", 501));
    assert!(matches.tables.is_empty());
}

/// Its pauses come from the match's secret alone, however often it is asked.
#[test]
fn a_computer_players_pauses_do_not_depend_on_how_often_it_is_asked() {
    let pauses = |asked: usize| -> Vec<u64> {
        let mut one = Computer::new(0, Opponent { cards: vec![503; 40], drawn: false });
        one.begin(SEED);
        let next = |one: &mut Computer| {
            let due = (0..asked).map(|_| one.due(0)).last().unwrap();
            one.due_ms = None;
            due
        };
        (0..5).map(|_| next(&mut one)).collect()
    };
    assert_eq!(pauses(1), pauses(7));
}

/// "Watch" in the list of matches: who may, what they are told, and that they change nothing.
#[test]
fn a_running_match_can_be_watched_without_a_hidden_card() {
    let watch = |id| member_join(0, id, wire::WATCHER_ROLE, "");
    let mut matches = lobby();
    matches.enter(0, duelist(KIM, "Kim", 503));
    matches.enter(0, Duelist { ignores: vec![ANNA], ..duelist(44, "Lee", 504) });
    let (id, [first, second], said) = started(&mut matches);
    assert!(classes(&said, KIM).ends_with(&[94, 124]), "the entry says Watch");
    assert!(!classes(&said, 44).ends_with(&[94, 124]), "not to one who ignores a player");
    matches.command(0, 44, &watch(id), SEED);
    assert_eq!(refusals(&matches.drain().0, 44), NO_WATCHING);

    matches.command(0, KIM, &watch(id), SEED);
    let said = matches.drain().0;
    assert_eq!(classes(&said, KIM), [92, 124, 90008, 66, 90007, 364, 68, 364]);
    let mode = said.iter().find(|said| said.to == KIM && class_id(&said.body).unwrap() == 66).unwrap();
    assert_eq!(wire::played(66, &mode.body).unwrap(), [1, KIM], "on, for this account");
    assert_eq!((classes(&said, ANNA), classes(&said, BEN)), (vec![92], vec![92]));
    for card in [501, 502] {
        let mut hidden = Vec::new();
        put_int(&mut hidden, card);
        let mut to_kim = said.iter().filter(|said| said.to == KIM);
        assert!(!to_kim.any(|said| said.body.windows(hidden.len()).any(|part| part == hidden)));
    }
    // Who is ignored from now on has to go, without a word to them about why.
    matches.enter(0, Duelist { ignores: vec![KIM], ..duelist(ANNA, "Anna", 501) });
    let said = matches.drain().0;
    assert_eq!(refusals(&said, KIM), NO_LONGER_WATCHING);
    assert!(classes(&said, KIM).contains(&wire::LEAVE) && matches.tables[&id].watchers.is_empty());
    matches.enter(0, duelist(ANNA, "Anna", 501));
    matches.command(0, KIM, &watch(id), SEED);
    matches.drain();
    // Whatever a watcher sends for the game is nobody's: no answer, and no clock starts or stops.
    let play = |player| wire::game_command(MOVE, 3, player, id);
    let clocks = |matches: &Matches| {
        let seats = matches.tables[&id].seats.iter();
        seats.map(|seat| (seat.used_ms, seat.idle_ms, seat.ready, seat.deck.clone())).collect::<Vec<_>>()
    };
    matches.tick(5_000);
    matches.drain();
    let before = clocks(&matches);
    for body in [
        // Its window says so by itself, as a player's does.
        wire::game_command(wire::READY_FOR_START, 2, 3, id),
        play(first),
        play(second),
        wire::game_command(wire::PLAY_CARD, 3, first, id),
        wire::game_command(BROKEN_MOVE, 3, first, id),
        wire::game_command(wire::CONCEDE_GAME, 1, first, id),
        wire::draw(first, id),
        sync_command(wire::CONCEDE_MATCH, 1, [first, id]),
        choose(id, "Good"),
        wire::set_ready(first, id, false),
        cancel(),
    ] {
        matches.command(5_000, KIM, &body, SEED);
        let said = matches.drain().0;
        assert!(said.is_empty(), "{body:?}: {said:?}");
    }
    assert_eq!(clocks(&matches), before);
    // A watcher whose line is cut holds nobody up: the players only hear that they are gone.
    matches.leave(5_000, KIM);
    let said = matches.drain().0;
    assert_eq!((classes(&said, first), classes(&said, second)), (vec![wire::LEAVE], vec![wire::LEAVE]));
    assert_eq!(clocks(&matches), before);
    matches.enter(5_000, duelist(KIM, "Kim", 503));
    matches.command(5_000, KIM, &watch(id), SEED);
    assert!(matches.tables[&id].game.is_some());
    // The players have left the end of the match before the watcher does.
    for player in [first, second, first] {
        matches.command(5_000, player, &play(player), SEED);
    }
    for player in [first, second] {
        matches.command(5_000, player, &wire::left(player, id), SEED);
    }
    assert!(matches.tables.contains_key(&id));
    matches.command(5_000, KIM, &wire::left(KIM, id), SEED);
    assert!(matches.tables.is_empty());
}

#[test]
fn a_match_between_friends_is_watched_by_friends_and_only_so_many() {
    let watch = |id| member_join(0, id, wire::WATCHER_ROLE, "");
    let mut matches = lobby();
    matches.limits.watchers = 1;
    let (id, _, _) = started(&mut matches);
    matches.tables.get_mut(&id).unwrap().friends_only = true;
    for (account, friends) in [(KIM, vec![ANNA]), (44, vec![ANNA]), (55, vec![])] {
        matches.enter(0, Duelist { friends, ..duelist(account, "One", 503) });
    }
    let anna = duelist(ANNA, "Anna", 501);
    matches.enter(0, Duelist { friends: vec![KIM, 44], ..anna });
    matches.drain();
    for account in [KIM, 44, 55] {
        matches.command(0, account, &watch(id), SEED);
    }
    let said = matches.drain().0;
    assert_eq!(refusals(&said, KIM), "");
    assert_eq!(refusals(&said, 44), ENOUGH_WATCHERS);
    assert_eq!(refusals(&said, 55), NO_WATCHING);
    // A closed window frees the place.
    matches.leave(0, KIM);
    matches.command(0, 44, &watch(id), SEED);
    assert_eq!(refusals(&matches.drain().0, 44), "");
}

#[test]
fn a_match_made_without_allow_observers_is_watched_by_nobody() {
    let lists: [(&[i32], bool); 4] = [(&[3], true), (&[1, 3], true), (&[1], false), (&[], false)];
    for (restrictions, watchable) in lists {
        let asked = wire::new_match(&new_match_with("Good", restrictions)).unwrap();
        assert_eq!(asked.watchable, watchable, "{restrictions:?}");
    }

    let mut matches = lobby();
    let (id, _, _) = started(&mut matches);
    matches.tables.get_mut(&id).unwrap().watchable = false;
    matches.enter(0, duelist(KIM, "Kim", 503));
    assert!(!classes(&matches.drain().0, KIM).contains(&94), "it is not in the list");
    matches.command(0, KIM, &member_join(0, id, wire::WATCHER_ROLE, ""), SEED);
    assert_eq!(refusals(&matches.drain().0, KIM), NO_WATCHING);
}

#[test]
fn a_silent_player_is_warned_then_loses_and_a_lost_line_waits_first() {
    let mut matches = lobby();
    let (_, [first, second], _) = started(&mut matches);
    let now = wait(&mut matches, 0, 180);
    let (said, finished) = matches.drain();
    assert!(finished.is_empty());
    assert_eq!((classes(&said, first), classes(&said, second)), (vec![296], vec![296]));
    wait(&mut matches, now, 120);
    assert_eq!(matches.drain().1[0].winner, Some(second));

    let mut matches = lobby();
    let (_, [first, second], _) = started(&mut matches);
    matches.leave(0, second);
    let now = wait(&mut matches, 0, 100);
    let name = if second == ANNA { ("Anna", 501) } else { ("Ben", 502) };
    matches.enter(now, duelist(second, name.0, name.1));
    let (said, finished) = matches.drain();
    assert!(finished.is_empty());
    assert!(classes(&said, second).ends_with(&[94, 364, 124, 90008, 90007, 68, 364]));
    // The wait is one sum over the match: leaving again does not start it anew.
    matches.leave(now, second);
    wait(&mut matches, now, 80);
    let finished = matches.drain().1;
    assert_eq!((finished[0].winner, finished[0].loss), (Some(first), Some(Loss::OutOfTime)));
}

/// "Leave", giving up and a closed window do the same while the other player's line is gone.
#[test]
fn who_stops_waiting_for_a_lost_line_has_not_lost() {
    for (event, waited, wins) in [(false, 100, false), (true, 59, false), (true, 60, true)] {
        for way in ["leave", "give up", "close"] {
            let mut matches = lobby();
            let (id, [first, second], _) = started(&mut matches);
            if event {
                matches.tables.get_mut(&id).unwrap().event = Some(0);
            }
            matches.tick(0);
            matches.leave(0, first);
            for passed in 1..=waited {
                matches.tick(passed * 1_000);
            }
            assert!(matches.drain().1.is_empty(), "a lost line waits");
            let now = waited * 1_000;
            match way {
                "leave" => matches.command(now, second, &wire::left(0, id), SEED),
                "give up" => {
                    matches.command(now, second, &wire::game_command(wire::CONCEDE_GAME, 1, second, id), SEED);
                }
                _ => matches.left(now, second),
            }
            let finished = matches.drain().1;
            assert_eq!(finished.len(), 1);
            assert_eq!(finished[0].winner, wins.then_some(second), "event {event}, {waited} s, {way}");
            assert!(!finished[0].broken);
            assert_eq!((finished[0].event.is_some(), matches.table_of(first)), (event, None));
        }
    }
    // Back in time: from then on leaving loses again.
    let mut matches = lobby();
    let (id, [first, second], _) = started(&mut matches);
    matches.leave(1, first);
    let name = if first == ANNA { ("Anna", 501) } else { ("Ben", 502) };
    matches.enter(2, duelist(first, name.0, name.1));
    matches.command(3, second, &wire::left(0, id), SEED);
    let finished = matches.drain().1;
    assert_eq!((finished[0].winner, finished[0].loss), (Some(first), Some(Loss::GaveUp)));
}

#[test]
fn a_window_that_only_sends_refused_moves_is_closed_with_a_sentence() {
    let mut matches = lobby();
    let (id, [first, second], _) = started(&mut matches);
    let mut play = |player: i32, times: u32| {
        for _ in 0..times {
            matches.command(1, player, &wire::game_command(MOVE, 3, player, id), SEED);
        }
        (refusals(&matches.drain().0, player), matches.unwelcome())
    };
    assert_eq!(play(second, MAX_REFUSED - 1), (String::new(), vec![]));
    // A move that is taken in between starts the count anew.
    play(first, 1);
    play(second, 1);
    assert_eq!(play(second, MAX_REFUSED - 1), (String::new(), vec![]));
    assert_eq!(play(second, 3), (TOO_MANY_REFUSED.to_owned(), vec![second]));
    assert!(matches.tables[&id].game.is_some(), "the match waits for the window to come back");
}

#[test]
fn a_fault_in_one_match_ends_that_match_only() {
    const LEO: i32 = 44;
    let mut matches = lobby();
    let (id, [first, second], _) = started(&mut matches);
    matches.enter(0, duelist(KIM, "Kim", 503));
    matches.enter(0, duelist(LEO, "Leo", 504));
    matches.command(0, KIM, &new_match("Good", false), SEED);
    let other = matches.last_id;
    matches.command(0, LEO, &join(other), SEED);
    matches.command(0, LEO, &choose(other, "Good"), SEED);
    matches.command(0, KIM, &wire::set_ready(0, other, true), SEED);
    matches.command(0, LEO, &wire::set_ready(0, other, true), SEED);
    matches.drain();

    matches.command(1, first, &wire::game_command(BROKEN_MOVE, 3, first, id), SEED);
    let (said, finished) = matches.drain();
    assert_eq!((finished.len(), finished[0].winner, finished[0].broken), (1, None, true));
    for account in [first, second] {
        assert_eq!((refusals(&said, account), classes(&said, account)), (BROKEN.to_owned(), vec![107, 161]));
    }
    // The others only lose the match they could have watched from their list.
    for account in [KIM, LEO] {
        let heard: Vec<_> = said.iter().filter(|said| said.to == account).map(|said| &said.body).collect();
        assert_eq!(heard, [&wire::unlist(account, id)]);
    }
    let turn = matches.tables[&other].accounts()[0];
    matches.command(2, turn, &wire::game_command(MOVE, 3, turn, other), SEED);
    assert_eq!(matches.tables[&other].game.as_ref().unwrap().waiting, [false, true]);
}

#[test]
fn a_fault_while_a_player_comes_back_leaves_nobody_at_the_table() {
    let mut matches = lobby();
    let (id, [first, second], _) = started(&mut matches);
    for player in [first, second] {
        matches.command(1, player, &wire::game_command(MOVE, 3, player, id), SEED);
    }
    matches.leave(1, second);
    let name = if second == ANNA { ("Anna", 501) } else { ("Ben", 502) };
    matches.enter(2, duelist(second, name.0, name.1));
    let (said, finished) = matches.drain();
    assert_eq!((finished.len(), finished[0].broken), (1, true));
    assert_eq!((refusals(&said, first), refusals(&said, second)), (BROKEN.to_owned(), BROKEN.to_owned()));
    assert_eq!(matches.table_of(second), None);
    matches.command(3, second, &new_match("Good", false), SEED);
    assert!(refusals(&matches.drain().0, second).is_empty(), "they can play again at once");
}

#[test]
fn a_match_the_server_cuts_short_names_its_loser_in_both_windows() {
    let mut matches = lobby();
    let (id, [first, second], _) = started(&mut matches);
    matches.command(1, first, &wire::game_command(ENDLESS_MOVE, 3, first, id), SEED);
    let (said, finished) = matches.drain();
    assert_eq!((finished.len(), finished[0].winner), (1, Some(second)));
    for to in [first, second] {
        let last = said.iter().rfind(|said| said.to == to).unwrap();
        assert_eq!(last.body, wire::remove_player(first, id, Loss::OutOfTime as i32));
    }
}

#[test]
fn a_match_nobody_wins_ends_in_both_windows() {
    let mut matches = lobby();
    let (id, _, _) = started(&mut matches);
    matches.tables.get_mut(&id).unwrap().game.as_mut().unwrap().waiting = [true; 2];
    wait(&mut matches, 0, 300);
    let (said, finished) = matches.drain();
    assert_eq!((finished[0].winner, finished[0].loss), (None, Some(Loss::OutOfTime)));
    for account in [ANNA, BEN] {
        assert_eq!(classes(&said, account).last(), Some(&161));
    }
}

#[test]
fn a_player_who_leaves_loses() {
    let mut matches = lobby();
    let (id, [first, second], _) = started(&mut matches);
    matches.command(1, first, &wire::left(first, id), SEED);
    let (said, finished) = matches.drain();
    assert_eq!((finished[0].winner, finished[0].loss), (Some(second), Some(Loss::GaveUp)));
    assert!(classes(&said, second).contains(&267));
    // The table is free again for both.
    matches.command(2, second, &wire::left(second, id), SEED);
    assert!(matches.tables.is_empty());
}

#[test]
fn closing_the_card_game_is_giving_up_also_after_the_line_went() {
    for line_first in [false, true] {
        let mut matches = lobby();
        let (_, [first, second], _) = started(&mut matches);
        if line_first {
            matches.leave(1, first);
            assert!(matches.drain().1.is_empty(), "a lost line waits");
        }
        matches.left(2, first);
        let (said, finished) = matches.drain();
        assert_eq!((finished[0].winner, finished[0].loss), (Some(second), Some(Loss::GaveUp)));
        assert!(classes(&said, second).contains(&267));
        assert_eq!(matches.table_of(first), None);
    }
}

#[test]
fn who_may_not_play_is_refused() {
    let mut matches = lobby();
    matches.enter(0, Duelist { underage: true, ..duelist(KIM, "Kim", 503) });
    matches.command(0, ANNA, &new_match("Odd", true), SEED);
    let id = matches.last_id;
    let (said, _) = matches.drain();
    assert!(refusals(&said, ANNA).contains("Odd Card"));
    assert!(classes(&said, KIM).is_empty() && classes(&said, BEN).is_empty());

    // Without a good deck the ready button does nothing; Ben is no friend, Kim is a child.
    matches.command(0, ANNA, &wire::set_ready(0, id, true), SEED);
    assert!(!matches.tables[&id].seats[0].ready);
    matches.command(0, BEN, &join(id), SEED);
    matches.command(0, KIM, &join(id), SEED);
    matches.command(0, KIM, &new_match("Good", false), SEED);
    let (said, _) = matches.drain();
    assert_eq!(matches.tables[&id].accounts(), [ANNA]);
    assert_eq!(refusals(&said, BEN), GONE);
    assert_eq!(refusals(&said, KIM), format!("{NOT_ALLOWED}|{NOT_ALLOWED}"));
    assert_eq!(matches.tables.len(), 1);

    // No rules engine: no match.
    let mut matches = Matches::new(None, Limits::default(), 2);
    matches.enter(0, duelist(ANNA, "Anna", 501));
    matches.command(0, ANNA, &new_match("Good", false), SEED);
    assert_eq!(refusals(&matches.drain().0, ANNA), NO_RULES);
}

#[test]
fn an_invitation_is_for_one_player_who_may_decline() {
    let mut matches = lobby();
    matches.enter(0, duelist(KIM, "Kim", 503));
    let id = matches.invite(ANNA, BEN).unwrap();
    let (said, _) = matches.drain();
    assert_eq!((classes(&said, BEN), classes(&said, KIM)), (vec![94], vec![]));
    matches.decline(KIM, id);
    assert!(matches.tables.contains_key(&id));
    matches.decline(BEN, id);
    assert!(matches.tables.is_empty());
    assert!(classes(&matches.drain().0, BEN).contains(&wire::REMOVE_GROUPS));
}

#[test]
fn damaged_commands_change_nothing() {
    let mut matches = lobby();
    let bodies = [new_match("Good", true), choose(FIRST_MATCH, "Good"), join(FIRST_MATCH)];
    for body in &bodies {
        for length in 0..body.len() {
            matches.command(0, ANNA, &body[..length], SEED);
            let mut damaged = body.clone();
            damaged[length] ^= 0xFF;
            matches.command(0, BEN, &damaged, SEED);
        }
    }
    // Whatever a damaged byte still meant, each player holds at most one seat.
    assert!(matches.tables.len() <= 2);
}

/// "Cancel" at the question for a deck. It names no match.
fn cancel() -> Vec<u8> {
    events::event_command(events::DONT_PLAY, 1, [0])
}

fn paired(matches: &mut Matches) -> i32 {
    matches.enter(0, duelist(KIM, "Kim", 503));
    matches.pair(0, [ANNA, BEN], 60).unwrap()
}

#[test]
fn an_events_match_starts_as_soon_as_both_have_a_deck() {
    let mut matches = lobby();
    let id = paired(&mut matches);
    let (said, _) = matches.drain();
    for account in [ANNA, BEN] {
        let classes = classes(&said, account);
        assert_eq!((classes[0], classes.last()), (94, Some(&521)), "the match, then the question for a deck");
        assert!(classes.contains(&JOIN));
    }
    assert!(classes(&said, KIM).is_empty(), "nobody else sees it");
    assert!(matches.pair(0, [ANNA, KIM], 60).is_none(), "Anna is taken");
    // Each window says it is ready before it has asked for a deck; that is no bad deck.
    matches.command(1, ANNA, &wire::set_ready(ANNA, id, true), SEED);
    assert!(!classes(&matches.drain().0, ANNA).contains(&107));

    matches.command(1, ANNA, &choose(id, "Odd"), SEED);
    assert_eq!(classes(&matches.drain().0, ANNA).last(), Some(&521), "asked again after a bad deck");
    for account in [ANNA, BEN] {
        matches.command(2, account, &choose(id, "Good"), SEED);
    }
    assert!(classes(&matches.drain().0, KIM).is_empty());
    let [first, second]: [i32; 2] = matches.tables[&id].accounts().try_into().unwrap();
    // The time for the deck is over and does not matter any more.
    matches.tick(61_000);
    for player in [first, second, first] {
        matches.command(61_000, player, &wire::game_command(MOVE, 3, player, id), SEED);
    }
    let finished = matches.drain().1;
    assert_eq!((finished[0].winner, finished[0].event), (Some(first), Some([0, 0])));
    assert!(matches.absent().is_empty());
    assert!(!matches.is_free(first), "still looking at the end of the game");
    matches.command(61_001, first, &wire::left(0, id), SEED);
    assert!(matches.is_free(first));
}

#[test]
fn who_brings_no_deck_to_an_events_match_has_lost_it() {
    // Too late, "Cancel", and a closed window.
    let ways: [fn(&mut Matches); 3] = [
        |matches| matches.tick(60_000),
        |matches| matches.command(59_999, ANNA, &cancel(), SEED),
        |matches| matches.leave(1, ANNA),
    ];
    for (way, quit) in ways.into_iter().enumerate() {
        let mut matches = lobby();
        let id = paired(&mut matches);
        matches.command(1, BEN, &choose(id, "Good"), SEED);
        matches.tick(59_999);
        assert!(matches.drain().1.is_empty(), "{way}");
        quit(&mut matches);
        let (said, finished) = matches.drain();
        assert_eq!((finished.len(), finished[0].winner), (1, Some(BEN)), "{way}");
        assert_eq!(matches.absent(), [ANNA], "{way}");
        let told = events::match_ended(BEN, id, BEN, ANNA);
        assert!(said.iter().any(|said| said.to == BEN && said.body == told), "{way}");
        assert!(matches.is_free(BEN) && matches.tables.is_empty(), "{way}");
    }
    // Neither has one: nobody wins.
    let mut matches = lobby();
    paired(&mut matches);
    matches.tick(60_000);
    assert_eq!((matches.drain().1[0].winner, matches.absent()), (None, vec![ANNA, BEN]));
}

#[test]
fn a_late_cancel_does_not_lose_the_next_event_match() {
    let mut matches = lobby();
    paired(&mut matches);
    matches.command(9_990, ANNA, &cancel(), SEED);
    // The next pairing comes before Ben's own cancel of the same match does.
    let next = matches.pair(10_000, [BEN, KIM], 60).unwrap();
    matches.drain();
    matches.command(10_050, BEN, &cancel(), SEED);
    assert!(matches.tables.contains_key(&next) && matches.drain().1.is_empty());
    matches.command(12_000, BEN, &cancel(), SEED);
    let finished = matches.drain().1;
    assert_eq!((finished.len(), finished[0].match_id, finished[0].winner), (1, next, Some(KIM)));
}

#[test]
fn a_deck_for_a_match_that_is_gone_gets_an_answer() {
    // An event's match whose other player never brought a deck: told at once, and again at the deck.
    let mut matches = lobby();
    let id = paired(&mut matches);
    matches.command(2_000, ANNA, &cancel(), SEED);
    assert!(classes(&matches.drain().0, BEN).contains(&events::MATCH_ENDED));
    matches.command(2_001, BEN, &choose(id, "Good"), SEED);
    let answers = |matches: &mut Matches| {
        let said = matches.drain().0;
        said.iter().filter(|said| said.to == BEN && said.body == wire::error(0, GONE)).count()
    };
    assert_eq!(answers(&mut matches), 1);
    // Any other match, whose maker left while the deck was chosen: the window sends the join and the
    // deck together, and is told once.
    matches.command(3, ANNA, &new_match("Good", false), SEED);
    let id = matches.last_id;
    matches.leave(3, ANNA);
    assert!(matches.tables.is_empty());
    matches.command(4, BEN, &join(id), SEED);
    matches.command(4, BEN, &choose(id, "Good"), SEED);
    assert!(answers(&mut matches) == 1 && matches.is_free(BEN));
    // The maker leaves between the join and the deck: the window hears that the match is gone, so the
    // deck needs no answer, and the player can go on at once.
    matches.enter(5, duelist(ANNA, "Anna", 501));
    matches.command(5, ANNA, &new_match("Good", false), SEED);
    let id = matches.last_id;
    matches.command(5, BEN, &join(id), SEED);
    matches.drain();
    matches.command(6, ANNA, &wire::left(ANNA, id), SEED);
    matches.command(6, BEN, &choose(id, "Good"), SEED);
    let said = matches.drain().0;
    assert_eq!(classes(&said, BEN), [wire::LEAVE, wire::REMOVE_GROUPS]);
    assert!(matches.tables.is_empty());
    matches.command(7, ANNA, &new_match("Good", false), SEED);
    let id = matches.last_id;
    matches.command(7, BEN, &join(id), SEED);
    assert_eq!(matches.table_of(BEN), Some(id));
    matches.command(8, BEN, &wire::left(BEN, id), SEED);
    matches.command(8, BEN, &new_match("Good", false), SEED);
    assert!(matches.last_id > id && matches.table_of(BEN) == Some(matches.last_id));
}

#[test]
fn an_event_pairs_only_those_who_may_play_together() {
    let mut matches = lobby();
    matches.enter(0, Duelist { underage: true, ..duelist(KIM, "Kim", 503) });
    matches.enter(0, Duelist { ignores: vec![ANNA], ..duelist(44, "Lee", 504) });
    assert_eq!((matches.keeps_out(KIM), matches.keeps_out(ANNA)), (Some(NOT_ALLOWED), None));
    assert!(!matches.is_free(KIM) && !matches.may_meet(ANNA, 44) && matches.may_meet(BEN, 44));
    assert!(matches.pair(0, [ANNA, 44], 60).is_none());
}
