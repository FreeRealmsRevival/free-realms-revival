use super::*;
use crate::card_service::Reader;

const ANNA: i32 = 11;
const BEN: i32 = 22;
const KIM: i32 = 33;
/// 2026-12-27, 4:00 AM PST.
const MORNING: i64 = 1_798_372_800;
const HOUR: i64 = 3_600;

fn settings() -> Settings {
    Settings {
        utc_offset_minutes: -480,
        first_start_minutes: 240,
        length_minutes: 180,
        pause_minutes: 15,
        per_day: 7,
        pairing_seconds: 10,
        deck_seconds: 60,
        place_coins: vec![500, 300],
        taking_part_coins: 50,
        winner_pack: 55_340,
        short_game_seconds: 300,
    }
}

/// Events in which the first one from [`start`] on has this kind.
fn start_of(kind: impl Fn(Kind) -> bool) -> i64 {
    let settings = settings();
    let first = i64::from(settings.at(MORNING).id);
    (first..first + 12).map(|id| settings.session(id)).find(|session| kind(session.kind)).unwrap().start
}

fn lobby(now: i64, names: &[(i32, &str)]) -> Events {
    let mut events = Events::new(settings());
    events.tick(now);
    for (account, name) in names {
        events.enter(now, *account, name);
    }
    events
}

fn play(events: &mut Events, now: i64, id: i32, players: [i32; 2], winner: i32, spheres: [i32; 2]) {
    events.started(now, id, players);
    let over = Outcome { match_id: id, players, spheres, winner: Some(winner), played: true, broken: false };
    events.finished(now, &over);
}

fn ask(id: i32, values: &[i32]) -> Vec<u8> {
    wire::event_command(id, 1, [0].into_iter().chain(values.iter().copied()))
}

#[test]
fn seven_events_fill_the_day_the_rules_name() {
    let settings = settings();
    assert!(settings.valid());
    let first = settings.at(MORNING);
    assert_eq!((first.start, first.end), (MORNING, MORNING + 3 * HOUR));
    assert_eq!(settings.at(MORNING - 1).id, first.id - 1, "the last event of the day before");
    let last = settings.session(i64::from(first.id) + 6);
    assert_eq!(last.end, MORNING + 22 * HOUR + HOUR / 2, "2:30 AM");
    assert_eq!(settings.at(last.end + 60), last);
    assert!(!last.runs(last.end) && last.runs(last.start));
    let ids: Vec<i32> = (0..7).map(|slot| first.id + slot).collect();
    assert_eq!(settings.on_day([2026, 12, 27]), ids);
    for no_day in [[2026, 13, 1], [0, 1, 1], [i32::MAX, 1, 1], [2026, 1, -4]] {
        assert!(settings.on_day(no_day).is_empty(), "{no_day:?}");
    }
    assert_eq!(days_since_1970(1970, 1, 1), Some(0));
    assert_eq!(days_since_1970(2000, 3, 1), Some(11_017));
}

#[test]
fn a_timetable_that_does_not_fit_a_day_is_refused() {
    assert!(!Settings { per_day: 8, ..settings() }.valid());
    assert!(!Settings { per_day: 0, ..settings() }.valid());
    assert!(!Settings { length_minutes: 0, ..settings() }.valid());
}

#[test]
fn everybody_in_the_lobby_is_paired_again_and_again_but_not_with_the_same_one() {
    let now = MORNING;
    let mut events = lobby(now, &[(ANNA, "Anna"), (BEN, "Ben"), (KIM, "Kim")]);
    let all = |events: &mut Events, now| events.pairs(now, |_| true, |_, _| true);
    let first = all(&mut events, now);
    assert_eq!(first.len(), 1);
    assert!(all(&mut events, now + 1).is_empty(), "the next look is ten seconds later");
    events.started(now, 1_000, first[0]);
    let second = all(&mut events, now + 10);
    assert_eq!(second.len(), 1);
    assert_ne!(BTreeSet::from(second[0]), BTreeSet::from(first[0]));

    events.command(now, ANNA, &ask(479, &[0]));
    assert!(events.pairs(now + 20, |_| true, |one, two| one != ANNA && two != ANNA).len() == 1);
    events.leave(KIM);
    assert!(all(&mut events, now + 30).is_empty(), "Anna is not ready");
    events.command(now, ANNA, &ask(479, &[1]));
    assert_eq!(all(&mut events, now + 40).len(), 1);
    assert!(events.pairs(now + 50, |account| account != BEN, |_, _| true).is_empty(), "Ben still plays");
    assert!(events.pairs(now + 60, |_| true, |_, _| false).is_empty(), "they ignore each other");
    assert!(all(&mut events, now + 3 * HOUR).is_empty(), "between two events nobody is paired");
}

#[test]
fn two_who_just_played_meet_again_when_nobody_else_is_there() {
    let mut events = lobby(MORNING, &[(ANNA, "Anna"), (BEN, "Ben")]);
    for round in 0..3 {
        let pairs = events.pairs(MORNING + round * 10, |_| true, |_, _| true);
        assert_eq!(pairs.len(), 1, "round {round}");
        events.started(MORNING, 1_000 + round as i32, pairs[0]);
    }
}

#[test]
fn each_kind_counts_its_own_points() {
    // Anna wins two, loses one, wins one.
    let games = [ANNA, ANNA, BEN, ANNA];
    let points = |start: i64, spheres: [i32; 2]| {
        let mut events = lobby(start, &[(ANNA, "Anna"), (BEN, "Ben")]);
        for (at, winner) in games.into_iter().enumerate() {
            play(&mut events, start + 60, 1_000 + at as i32, [ANNA, BEN], winner, spheres);
        }
        [ANNA, BEN].map(|account| events.book.scores[&account].points)
    };
    assert_eq!(points(start_of(|kind| kind == Kind::HotStreak), [0, 0]), [2, 1]);
    assert_eq!(points(start_of(|kind| kind == Kind::Wins), [0, 0]), [3, 1]);
    let start = start_of(|kind| matches!(kind, Kind::Sphere(_)));
    let Kind::Sphere(sphere) = settings().at(start).kind else { panic!("a sphere event") };
    assert_eq!(points(start, [sphere, 0]), [9, 1], "three points with a deck of the sphere");
}

#[test]
fn a_deck_belongs_to_a_sphere_with_more_than_half_of_its_cards() {
    let deck = |chaos: usize| (0..40).map(move |at| if at < chaos { 90_006 } else { 90_002 + at as i32 % 2 });
    assert_eq!(deck_sphere(deck(21).collect::<Vec<_>>().into_iter()), 90_006);
    assert_eq!(deck_sphere(deck(20).collect::<Vec<_>>().into_iter()), 0);
    assert_eq!(deck_sphere(Vec::new().into_iter()), 0);
}

#[test]
fn two_with_the_same_points_are_ordered_by_who_beat_whom() {
    let start = start_of(|kind| kind == Kind::Wins);
    let mut events = lobby(start, &[(ANNA, "Anna"), (BEN, "Ben"), (KIM, "Kim")]);
    // One win and one loss for Anna and Ben, and Ben beat Anna.
    play(&mut events, start, 1_000, [ANNA, BEN], BEN, [0; 2]);
    play(&mut events, start, 1_001, [ANNA, KIM], ANNA, [0; 2]);
    play(&mut events, start, 1_002, [BEN, KIM], KIM, [0; 2]);
    play(&mut events, start, 1_003, [KIM, 44], KIM, [0; 2]);
    assert_eq!(events.book.ranking(&events.hidden), [KIM, BEN, ANNA, 44]);
}

#[test]
fn the_end_of_an_event_owes_its_prizes_once_and_they_outlive_a_restart() {
    let folder = std::env::temp_dir().join(format!("card-events-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let book = folder.join("card_events.json");
    let start = start_of(|kind| kind == Kind::Wins);
    let mut events = lobby(start, &[(ANNA, "Anna"), (BEN, "Ben"), (KIM, "Kim")]);
    play(&mut events, start, 1_000, [ANNA, BEN], ANNA, [0; 2]);
    play(&mut events, start, 1_001, [ANNA, KIM], ANNA, [0; 2]);
    play(&mut events, start, 1_002, [BEN, KIM], BEN, [0; 2]);
    events.started(start, 1_003, [ANNA, BEN]);
    let end = start + 3 * HOUR;
    events.tick(end);
    assert!(events.owed(ANNA, false).is_none(), "a game still runs");
    let over = Outcome { match_id: 1_003, players: [ANNA, BEN], spheres: [0; 2], winner: Some(BEN), played: true, broken: true };
    events.finished(end + 60, &over);
    events.tick(end + 61);
    events.tick(end + 62);
    let session = events.book.session;
    assert_eq!(events.owed(ANNA, false), Some(&Prize { session, place: 1, coins: 500, pack: 55_340 }));
    assert_eq!(events.owed(BEN, false), Some(&Prize { session, place: 2, coins: 300, pack: 0 }));
    assert_eq!(events.owed(KIM, false), None, "no game won");
    let prize = events.owed(ANNA, false).unwrap().clone();
    events.paid(ANNA, &prize);
    let pack = Prize { coins: 0, ..prize };
    assert_eq!(events.owed(ANNA, false), Some(&pack), "the pack is paid by itself");
    assert_eq!(events.owed(ANNA, true), None, "no room yet");
    let later = Prize { session: session + 1, place: 2, coins: 300, pack: 0 };
    events.book.owe(vec![(ANNA, later.clone())]);
    assert_eq!(events.owed(ANNA, true), Some(&later), "a pack that waits holds up no coins");
    events.paid(ANNA, &later);
    events.paid(ANNA, &pack);
    events.save(&book).unwrap();

    let mut again = Events::new(settings());
    again.load(&book).unwrap();
    again.tick(end + 100);
    assert!(again.owed(ANNA, false).is_none() && again.owed(BEN, false).is_some());
    assert_eq!(again.book, events.book);
    again.tick(end + 15 * 60);
    assert!(again.book.scores.is_empty(), "the next event begins anew");
    assert_eq!(again.book.owed[&BEN].len(), 1);
    std::fs::write(&book, "{").unwrap();
    assert!(again.load(&book).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(again.load(&book).is_ok(), "no book is an empty book");
}

#[test]
fn who_closed_the_window_before_the_end_of_the_game_is_named_on_the_boards() {
    let mut events = lobby(MORNING, &[(ANNA, "Anna"), (BEN, "Ben")]);
    events.started(MORNING, 1_000, [ANNA, BEN]);
    events.leave(ANNA);
    // The draw swapped the seats.
    let over = Outcome { match_id: 1_000, players: [BEN, ANNA], spheres: [0; 2], winner: Some(BEN), played: true, broken: false };
    events.finished(MORNING + 60, &over);
    for board in [events.standings(), events.duelists()] {
        assert_eq!(board.iter().map(|row| row.name).collect::<Vec<_>>(), ["Ben", "Anna"]);
    }
}

#[test]
fn a_game_nobody_won_counts_for_nobody() {
    let mut events = lobby(MORNING, &[(ANNA, "Anna"), (BEN, "Ben")]);
    events.started(MORNING, 1_000, [ANNA, BEN]);
    let over = Outcome { match_id: 1_000, players: [ANNA, BEN], spheres: [0; 2], winner: None, played: true, broken: false };
    events.finished(MORNING + 60, &over);
    assert!(events.book.scores.is_empty() && events.book.ratings.is_empty() && events.playing.is_empty());
}

#[test]
fn a_deleted_character_leaves_nothing_and_a_banned_one_is_hidden_until_the_ban_ends() {
    let start = start_of(|kind| kind == Kind::Wins);
    let mut events = lobby(start, &[(ANNA, "Anna"), (BEN, "Ben"), (KIM, "Kim")]);
    play(&mut events, start, 1_000, [ANNA, BEN], ANNA, [0; 2]);
    play(&mut events, start, 1_001, [ANNA, KIM], ANNA, [0; 2]);
    play(&mut events, start, 1_002, [BEN, KIM], BEN, [0; 2]);
    let old = Prize { session: 1, place: 1, coins: 500, pack: 0 };
    events.book.owed.insert(KIM, vec![old]);
    let names = |events: &Events| {
        let named = |rows: Vec<wire::Row<'_>>| rows.iter().map(|row| row.name.to_owned()).collect::<Vec<_>>();
        assert_eq!(named(events.standings()), named(events.duelists()));
        named(events.standings())
    };
    let name = |name: &str| Some(name.to_owned());
    let mut people = BTreeMap::from([(ANNA, None), (BEN, name("Benno")), (KIM, name("Kim"))]);
    events.follow(&people);
    assert_eq!(names(&events), ["Benno", "Kim"]);
    people.insert(ANNA, name("Anna"));
    events.follow(&people);
    assert_eq!(names(&events), ["Anna", "Benno", "Kim"]);

    events.unsaved = false;
    events.follow(&people);
    assert!(!events.unsaved, "nothing new");
    people.remove(&KIM);
    events.follow(&people);
    assert!(events.unsaved);
    let saved = serde_json::to_value(&events.book).unwrap();
    for part in ["scores", "ratings", "owed"] {
        assert!(saved[part].get(KIM.to_string()).is_none(), "{part}");
    }
    assert_eq!((&events.book.scores[&ANNA].met, &events.book.scores[&BEN].beaten), (&vec![BEN], &vec![]));

    // The place of a banned player goes to the next one.
    people.insert(ANNA, None);
    events.follow(&people);
    events.tick(start + 3 * HOUR);
    assert!(events.owed(ANNA, false).is_none());
    assert_eq!(events.owed(BEN, false).map(|prize| prize.place), Some(1));
}

#[test]
fn only_the_first_three_games_of_a_day_are_rated() {
    let start = MORNING;
    let mut events = lobby(start, &[(ANNA, "Anna"), (BEN, "Ben")]);
    for (at, winner) in [ANNA, BEN, ANNA, ANNA].into_iter().enumerate() {
        play(&mut events, start, 1_000 + at as i32, [ANNA, BEN], winner, [0; 2]);
    }
    let rating = &events.book.ratings[&ANNA];
    assert_eq!((rating.points, rating.extra, rating.wins, rating.games), (7, 1, 3, 4));
    events.tick(start + 24 * HOUR);
    play(&mut events, start + 24 * HOUR, 2_000, [ANNA, BEN], BEN, [0; 2]);
    assert_eq!(events.book.ratings[&ANNA].points, 8, "a new day, a new count");
    events.tick(start + 15 * 24 * HOUR);
    assert!(events.book.ratings.is_empty(), "two weeks later the board starts again");
}

#[test]
fn the_screen_gets_an_answer_to_each_question() {
    let mut events = lobby(MORNING, &[(ANNA, "Anna"), (BEN, "Ben")]);
    play(&mut events, MORNING, 1_000, [ANNA, BEN], ANNA, [0; 2]);
    events.drain();
    let session = settings().at(MORNING).id;
    for (question, values, answer) in [
        (479, &[1][..], 529),
        (515, &[1], 518),
        (515, &[3], 518),
        (516, &[session], 519),
        (517, &[], 520),
        (527, &[], 528),
        (532, &[], 533),
        (534, &[2026, 12, 27], 535),
    ] {
        events.command(MORNING, ANNA, &ask(question, values));
        let said = events.drain();
        // A day of the calendar brings its events along.
        let more = if answer == 535 { settings().per_day as usize } else { 0 };
        assert_eq!(said.len(), 1 + more, "{question}");
        assert!(said[1..].iter().all(|(to, body)| *to == ANNA && class_id(body).unwrap() == 519));
        assert_eq!((said[0].0, class_id(&said[0].1).unwrap()), (ANNA, answer));
        let mut reader = Reader::new(&said[0].1);
        reader.levels(wire::LEVELS, answer).unwrap();
        assert_eq!(reader.int().unwrap(), ANNA, "{answer}: the account follows the second header");
    }
    // A stranger, a damaged command and an event of no day are answered by silence.
    events.command(MORNING, 99, &ask(532, &[]));
    events.command(MORNING, ANNA, &ask(515, &[]));
    events.command(MORNING, ANNA, &ask(516, &[-1]));
    assert!(events.drain().is_empty());
}

fn bytes(hex: &str) -> Vec<u8> {
    let digits = hex.split_whitespace();
    digits.map(|byte| u8::from_str_radix(byte, 16).unwrap()).collect()
}

/// What the original window sent on 2026-12-27, without the frame around it. Not made with our own
/// writer: a wrong number of headers must not agree with itself. It never sent 517.
#[test]
fn the_original_windows_own_bytes_are_understood() {
    use wire::Request;
    for (sent, meant) in [
        ("2f 1d 01 2f 1d 01 02 00", Request::Ready(false)),
        ("2f 1d 01 2f 1d 01 02 01", Request::Ready(true)),
        ("23 20 01 23 20 01 06 01", Request::Board(wire::THIS_EVENT)),
        ("23 20 01 23 20 01 02 03", Request::Board(wire::TOP_DUELISTS)),
        ("24 20 01 24 20 01 06 45 92 23", Request::Session(145_701)),
        ("2f 20 00 2f 20 00 06", Request::Duelist),
        ("24 21 00 24 21 00 06", Request::Current),
        ("26 21 00 26 21 00 06 2a 7e 0c 2b 01", Request::Day([2026, 12, 27])),
    ] {
        assert_eq!(wire::request(&bytes(sent)).unwrap(), meant, "{sent}");
    }
    assert_eq!(class_id(&bytes("2a 20 01 2a 20 01 02")).unwrap(), wire::DONT_PLAY);
}

/// These bodies, with other accounts, were seen to work in the original window.
#[test]
fn the_answers_have_the_bytes_the_original_window_takes() {
    let state = wire::State { session: 145_701, players: 2, games: 0, runs: true };
    for (body, taken) in [
        (wire::ready_status(6, true), "21 21 01 21 21 01 06 01"),
        (wire::state(6, &state), "25 21 00 25 21 00 06 45 92 23 02 00 01 01"),
        (wire::duelist(6, 3), "20 21 01 20 21 01 06 00 03 00 00 00"),
        (wire::match_ended(2, 0, 2, 5), "23 21 02 23 21 02 02 00 02 05"),
        (wire::sessions_on(6, [2026, 12, 27], &[145_701]), "27 21 00 27 21 00 06 2a 7e 0c 2b 01 01 45 92 23"),
        (wire::request_deck(2, 60, 995, "Kim"), "29 20 01 29 20 01 02 2c 03 23 3e 03 4b 69 6d 00"),
    ] {
        assert_eq!(body, bytes(taken), "{taken}");
    }
}

/// The screen's "Games Remaining", and the "Losses" of its other board.
#[test]
fn a_player_sees_the_rated_games_left_today_and_the_losses() {
    let mut events = lobby(MORNING, &[(ANNA, "Anna"), (BEN, "Ben")]);
    events.drain();
    let left = |events: &mut Events, now| {
        events.command(now, ANNA, &ask(527, &[]));
        let said = events.drain();
        let mut reader = Reader::new(&said[0].1);
        reader.levels(wire::LEVELS, 528).unwrap();
        [(); 3].map(|()| reader.int().unwrap())[2]
    };
    let mut seen = vec![left(&mut events, MORNING)];
    for (at, winner) in [ANNA, BEN, ANNA, ANNA].into_iter().enumerate() {
        play(&mut events, MORNING, 1_000 + at as i32, [ANNA, BEN], winner, [0; 2]);
        events.drain();
        seen.push(left(&mut events, MORNING));
    }
    assert_eq!(seen, [3, 2, 1, 0, 0]);
    assert_eq!(left(&mut events, MORNING + 24 * HOUR), 3, "a new day");
    // Rating, wins, losses.
    assert_eq!(events.duelists().iter().map(|row| row.values).collect::<Vec<_>>(), [[7, 3, 1], [5, 1, 3]]);
}

/// 518 as the client's reader takes it: the kind, a list, the names, ten empty fields, and for each
/// name a table of numbers.
#[test]
fn a_board_names_its_columns_by_number() {
    let mut events = lobby(MORNING, &[(ANNA, "Anna"), (BEN, "Ben")]);
    play(&mut events, MORNING, 1_000, [ANNA, BEN], ANNA, [0; 2]);
    let body = wire::board(ANNA, wire::THIS_EVENT, &events.standings());
    let mut reader = Reader::new(&body);
    assert_eq!(reader.levels(wire::LEVELS, 518).unwrap(), 4);
    let ints = |reader: &mut Reader<'_>, count: usize| -> Vec<i32> {
        (0..count).map(|_| reader.int().unwrap()).collect()
    };
    assert_eq!(ints(&mut reader, 4), [ANNA, 1, 0, 2]);
    assert_eq!([reader.string().unwrap(), reader.string().unwrap()], ["Anna", "Ben"]);
    assert_eq!(ints(&mut reader, 10), [0; 10]);
    // Position 1, points 10, wins 4, games 3.
    assert_eq!(ints(&mut reader, 1), [2]);
    assert_eq!(ints(&mut reader, 9), [4, 1, 1, 10, 1, 4, 1, 3, 1]);
    assert_eq!(ints(&mut reader, 9), [4, 1, 2, 10, 0, 4, 0, 3, 1]);
    assert!(reader.finished());
}

#[test]
fn a_game_longer_than_the_pause_counts_for_the_event_it_began_in() {
    let folder = std::env::temp_dir().join(format!("card-events-late-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let book = folder.join("card_events.json");
    let start = start_of(|kind| kind == Kind::Wins);
    let mut events = lobby(start, &[(ANNA, "Anna"), (BEN, "Ben"), (KIM, "Kim")]);
    play(&mut events, start, 1_000, [ANNA, KIM], ANNA, [0; 2]);
    let old = events.book.session;
    events.started(start + 3 * HOUR - 1, 1_001, [ANNA, BEN]);
    let next = start + 3 * HOUR + 15 * 60;
    events.tick(next);
    assert_ne!(events.book.session, old);
    assert!(events.standings().is_empty() && events.owed(ANNA, false).is_none(), "the old one is still open");
    // The server stops here: that game is lost, what was won before it is not.
    events.save(&book).unwrap();
    let mut again = Events::new(settings());
    again.load(&book).unwrap();
    assert_eq!(again.owed(ANNA, false).map(|prize| (prize.session, prize.place)), Some((old, 1)));

    play(&mut events, next, 1_002, [BEN, KIM], KIM, [0; 2]);
    let over = Outcome {
        match_id: 1_001, players: [ANNA, BEN], spheres: [0; 2], winner: Some(BEN), played: true, broken: false,
    };
    events.finished(next + 60, &over);
    events.tick(next + 61);
    events.tick(next + 62);
    assert_eq!(events.book.owed[&ANNA].len(), 1);
    // One win each, but Ben needed only one game for it.
    assert_eq!(events.owed(BEN, false).map(|prize| (prize.session, prize.place)), Some((old, 1)));
    assert_eq!(events.owed(ANNA, false).map(|prize| (prize.session, prize.place)), Some((old, 2)));
    let names: Vec<&str> = events.standings().iter().map(|row| row.name).collect();
    assert_eq!(names, ["Kim", "Ben"], "the new event has only its own game");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_win_nobody_played_for_counts_once_per_opponent_and_event() {
    let start = start_of(|kind| kind == Kind::Wins);
    let mut events = lobby(start, &[(ANNA, "Anna"), (BEN, "Ben"), (KIM, "Kim")]);
    let given_up = |events: &mut Events, id: i32, loser: i32, seconds: i64| {
        events.started(start, id, [ANNA, loser]);
        let players = [ANNA, loser];
        let over = Outcome { match_id: id, players, spheres: [0; 2], winner: Some(ANNA), played: false, broken: false };
        events.finished(start + seconds, &over);
        events.book.scores[&ANNA].points
    };
    assert_eq!(given_up(&mut events, 1_000, BEN, 10), 1);
    assert_eq!(given_up(&mut events, 1_001, BEN, 10), 1, "the same opponent again");
    assert_eq!((events.book.scores[&ANNA].games, events.book.scores[&BEN].games), (1, 2));
    assert_eq!(given_up(&mut events, 1_002, KIM, 10), 2, "somebody else");
    assert_eq!(given_up(&mut events, 1_003, BEN, 300), 3, "given up after a real game");
    play(&mut events, start, 1_004, [ANNA, BEN], ANNA, [0; 2]);
    assert_eq!(events.book.scores[&ANNA].points, 4, "played to its end");
}

/// The player's save remembers the last prize only. A crash between any two writes pays nothing twice
/// and loses nothing.
#[test]
fn two_owed_events_are_each_paid_once_whatever_write_was_the_last() {
    let prize = |session| Prize { session, place: 1, coins: 500, pack: 55_340 };
    for crash in 0..12 {
        let mut events = lobby(MORNING, &[(ANNA, "Anna")]);
        events.book.owe(vec![(ANNA, prize(7)), (ANNA, prize(8))]);
        let (mut on_disk, mut save) = (events.book.clone(), crate::card_game::EarnedCards::default());
        let (mut writes, mut paid) = (0, Vec::new());
        loop {
            writes += 1;
            if writes == crash {
                events.book = on_disk.clone();
            } else {
                on_disk = events.book.clone();
            }
            let Some(one) = events.owed(ANNA, false).cloned() else {
                break;
            };
            if save.claim_event(one.session, one.coins == 0) {
                paid.push((one.session, one.coins == 0));
            }
            writes += 1;
            if writes == crash {
                events.book = on_disk.clone();
            } else {
                events.paid(ANNA, &one);
            }
        }
        assert_eq!(paid, [(7, false), (7, true), (8, false), (8, true)], "crash {crash}");
    }
}
