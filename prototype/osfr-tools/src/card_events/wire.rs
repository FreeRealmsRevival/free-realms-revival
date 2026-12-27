//! The messages of the card window's events screen, both ways. All are read in `FreeRealmsTCG.dll`;
//! the address of a reader or handler stands at each. Every one begins with two headers, one fewer than
//! a lobby command, and the account.
use super::Session;
use crate::card_service::{Reader, put_int, put_levels, put_string};
use std::io;

/// The lobby group the client opens its events screen for (`1037c67b`): the number of the group or of
/// the one around it, not its type.
pub const GROUP: i32 = 8;

const SET_READY: i32 = 479;
const REQUEST_BOARD: i32 = 515;
const REQUEST_SESSION: i32 = 516;
const REQUEST_TOTAL_PLAYERS: i32 = 517;
const BOARD: i32 = 518;
const SESSION: i32 = 519;
const TOTAL_PLAYERS: i32 = 520;
const REQUEST_DECK: i32 = 521;
/// "Cancel" instead of a deck. The window ignores it from the server.
pub const DONT_PLAY: i32 = 522;
const REQUEST_DUELIST: i32 = 527;
const DUELIST: i32 = 528;
const READY_STATUS: i32 = 529;
pub const MATCH_ENDED: i32 = 531;
const REQUEST_CURRENT: i32 = 532;
const CURRENT: i32 = 533;
const REQUEST_DAY: i32 = 534;
const DAY: i32 = 535;

/// The class levels of these commands: the command and its family, straight over the root.
pub(super) const LEVELS: usize = 2;

/// The boards 515 asks for: the running event's and the Top Duelists'.
pub const THIS_EVENT: i32 = 1;
pub const TOP_DUELISTS: i32 = 3;

/// 533's words over the board: "Games in Progress" and "Final Standings".
const IN_PROGRESS: i32 = 1;
const FINAL: i32 = 2;

/// What the events screen asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Ready(bool),
    Board(i32),
    Session(i32),
    TotalPlayers,
    Duelist,
    Current,
    Day([i32; 3]),
}

pub fn is_request(id: i32) -> bool {
    matches!(
        id,
        SET_READY | REQUEST_BOARD | REQUEST_SESSION | REQUEST_TOTAL_PLAYERS | DONT_PLAY | REQUEST_DUELIST
            | REQUEST_CURRENT | REQUEST_DAY
    )
}

pub fn request(body: &[u8]) -> io::Result<Request> {
    let id = crate::card_service::class_id(body)?;
    let mut reader = Reader::new(body);
    reader.levels(LEVELS, id)?;
    reader.int()?;
    Ok(match id {
        SET_READY => Request::Ready(reader.int()? != 0),
        REQUEST_BOARD => Request::Board(reader.int()?),
        REQUEST_SESSION => Request::Session(reader.int()?),
        REQUEST_TOTAL_PLAYERS => Request::TotalPlayers,
        REQUEST_DUELIST => Request::Duelist,
        REQUEST_CURRENT => Request::Current,
        REQUEST_DAY => Request::Day([reader.int()?, reader.int()?, reader.int()?]),
        _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "not a request of the events screen")),
    })
}

pub(crate) fn event_command(id: i32, version: i32, values: impl IntoIterator<Item = i32>) -> Vec<u8> {
    let mut body = Vec::new();
    put_levels(&mut body, LEVELS, id, version);
    for value in values {
        put_int(&mut body, value);
    }
    body
}

fn number(value: impl TryInto<i32>) -> i32 {
    value.try_into().unwrap_or(i32::MAX)
}

/// One line of a board: points, games won, games played; of the Top Duelists: rating, wins, losses.
pub struct Row<'a> {
    pub name: &'a str,
    pub values: [u32; 3],
}

/// 518 v4 (reader `100cca80`, handler `10316620`): the names, and for each a table of numbers whose
/// keys the screen's columns name (`1031b890`). The handler skips the lists that stay empty here.
/// (R) The three numbers it keeps beside the rows are 0; no use of them was found.
pub fn board(account: i32, kind: i32, rows: &[Row<'_>]) -> Vec<u8> {
    let mut body = event_command(BOARD, 4, [account, kind, 0, number(rows.len())]);
    for row in rows {
        put_string(&mut body, row.name);
    }
    // A list, three numbers, three lists, two numbers, a list.
    for _ in 0..10 {
        put_int(&mut body, 0);
    }
    put_int(&mut body, number(rows.len()));
    // Position, then the values of a row.
    let keys = if kind == TOP_DUELISTS { [1, 15, 18, 20] } else { [1, 10, 4, 3] };
    for (at, row) in rows.iter().enumerate() {
        put_int(&mut body, number(keys.len()));
        for (key, value) in keys.into_iter().zip([number(at + 1)].into_iter().chain(row.values.map(number))) {
            put_int(&mut body, key);
            put_int(&mut body, value);
        }
    }
    body
}

/// 519 v2 (reader `100cd5f0`): one event of the timetable. The window shows its start as its own
/// clock plus the start minus the server's time, so the two clocks need not agree.
pub fn session(account: i32, now: i64, session: &Session) -> Vec<u8> {
    // The deck format the dialog falls back to by itself.
    const FORMAT: i32 = 2;
    // The picture: 1 or 2 (R).
    const PICTURE: i32 = 1;
    let [length, start, now] = [session.end - session.start, session.start, now].map(number);
    let running = i32::from(session.runs(i64::from(now)));
    let mut body = event_command(SESSION, 2, [account, FORMAT, length, running, start, now, 0, PICTURE]);
    put_string(&mut body, &session.kind.name());
    put_string(&mut body, &session.kind.rules());
    // (R) No reward lists; a number whose use is unknown; the event.
    for value in [0, 0, 0, session.id] {
        put_int(&mut body, value);
    }
    body
}

pub fn total_players(account: i32, players: usize) -> Vec<u8> {
    event_command(TOTAL_PLAYERS, 1, [account, number(players)])
}

/// 521 (handler `10319d30`): the player has been paired and has `seconds` for a deck.
pub fn request_deck(account: i32, seconds: i32, match_id: i32, opponent: &str) -> Vec<u8> {
    let mut body = event_command(REQUEST_DECK, 1, [account, seconds, match_id]);
    put_string(&mut body, opponent);
    body
}

/// 531 v2 (reader `100c6d40`): this match is over before it began, as `loser` did not play. Each
/// window closes its deck dialog and "Waiting For Opponent"; only `winner` reads why (`1031abe0`).
pub fn match_ended(account: i32, match_id: i32, winner: i32, loser: i32) -> Vec<u8> {
    event_command(MATCH_ENDED, 2, [account, match_id, winner, loser])
}

/// 528 v1 (handler `1031bfb0`): the second number is the screen's "Games Remaining". (R) The others
/// and the list of numbers are left empty.
pub fn duelist(account: i32, games_left: u32) -> Vec<u8> {
    event_command(DUELIST, 1, [account, 0, number(games_left), 0, 0, 0])
}

pub fn ready_status(account: i32, ready: bool) -> Vec<u8> {
    event_command(READY_STATUS, 1, [account, i32::from(ready)])
}

/// The running event, or the last one with its final standings.
pub struct State {
    pub session: i32,
    pub players: usize,
    pub games: usize,
    pub runs: bool,
}

/// 533 v0 (reader `100c8e10`).
pub fn state(account: i32, state: &State) -> Vec<u8> {
    let words = if state.runs { IN_PROGRESS } else { FINAL };
    let numbers = [account, state.session, number(state.players), number(state.games), words];
    event_command(CURRENT, 0, numbers.into_iter().chain([i32::from(state.runs)]))
}

/// 535 v0 (reader `100ce580`): the events that start on a day of the calendar.
pub fn sessions_on(account: i32, [year, month, day]: [i32; 3], ids: &[i32]) -> Vec<u8> {
    let head = [account, year, month, day, number(ids.len())];
    event_command(DAY, 0, head.into_iter().chain(ids.iter().copied()))
}
