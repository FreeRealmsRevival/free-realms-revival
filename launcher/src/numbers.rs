//! How full a listed server is and which version it runs. The launcher asks the server itself while its row is on the
//! screen (AUTH2 type 12, servers from 0.8.0 whose host turned the listing on). Older ones refuse, and then nothing is
//! shown. Nobody checks these numbers.
use semver::Version;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const ASK: &[u8] = b"AUTH2\x0c\0\0\0\0";
/// (R) How old numbers may get on the screen. Every question also counts at an older server's login for a moment, so
/// one that said nothing is left alone for longer.
const AGAIN: Duration = Duration::from_secs(60);
const SILENT: Duration = Duration::from_secs(10 * 60);
/// (R) Questions on their way at the same time.
const AT_ONCE: usize = 4;
/// (R) More places than this is no honest answer. `u32::MAX` says that there is no limit.
const MOST_PLACES: u32 = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numbers {
    players: u32,
    places: Option<u32>,
    /// New players are turned away although places are free.
    busy: bool,
    packs: bool,
    version: Option<Version>,
}

impl Numbers {
    /// 1, flags (1 too busy, 2 has packs), players, places, then the version with its length before it.
    fn read(reply: &[u8; 69]) -> Option<Self> {
        let number = |at: usize| u32::from_le_bytes([reply[at], reply[at + 1], reply[at + 2], reply[at + 3]]);
        let (players, places) = (number(2), Some(number(6)).filter(|n| *n != u32::MAX));
        if reply[0] != 1 || players > places.unwrap_or(MOST_PLACES) || places.is_some_and(|n| n == 0 || n > MOST_PLACES) {
            return None;
        }
        let version = reply.get(11..11 + usize::from(reply[10]))?;
        Some(Self {
            players,
            places,
            busy: reply[1] & 1 != 0,
            packs: reply[1] & 2 != 0,
            version: std::str::from_utf8(version).ok().and_then(|text| Version::parse(text).ok()),
        })
    }

    pub fn players(&self) -> String {
        match self.places {
            Some(places) if self.players == places => format!("Full ({places} of {places})"),
            _ if self.busy => "Too busy for new players".into(),
            Some(places) => format!("{} of {places} players", self.players),
            None => format!("{} player{}", self.players, if self.players == 1 { "" } else { "s" }),
        }
    }

    /// What else a player may want to know before joining; `launcher` is this program's version.
    pub fn notes(&self, launcher: &str) -> String {
        let mut notes = Vec::new();
        if self.packs {
            notes.push("Has mod packs".to_owned());
        }
        if let (Some(server), Ok(own)) = (&self.version, Version::parse(launcher)) {
            let (theirs, ours) = ((server.major, server.minor), (own.major, own.minor));
            if theirs != ours {
                let than = if theirs > ours { "newer" } else { "older" };
                notes.push(format!("Runs {}.{}.{}, {than} than this launcher", server.major, server.minor, server.patch));
            }
        }
        notes.join(" \u{b7} ")
    }
}

/// What the servers on the screen said, by the address of their login.
pub struct Asker {
    known: HashMap<String, (Instant, Option<Numbers>)>,
    waiting: usize,
    answers: (mpsc::Sender<(String, Option<Numbers>)>, mpsc::Receiver<(String, Option<Numbers>)>),
}

impl Default for Asker {
    fn default() -> Self {
        Self { known: HashMap::new(), waiting: 0, answers: mpsc::channel() }
    }
}

impl Asker {
    /// What `broker` last said. Asks again when that is old, without waiting; `wake` is called after the answer.
    pub fn of(&mut self, broker: &str, wake: impl FnOnce() + Send + 'static) -> Option<Numbers> {
        while let Ok((from, numbers)) = self.answers.1.try_recv() {
            self.waiting -= 1;
            self.known.insert(from, (Instant::now(), numbers));
        }
        let known = self.known.get(broker);
        let due = known.is_none_or(|(at, said)| at.elapsed() > if said.is_some() { AGAIN } else { SILENT });
        let said = known.and_then(|(_, said)| said.clone());
        if due && self.waiting < AT_ONCE && let Ok(address) = broker.parse() {
            self.waiting += 1;
            self.known.insert(broker.to_owned(), (Instant::now(), said.clone()));
            let (answer, broker) = (self.answers.0.clone(), broker.to_owned());
            std::thread::spawn(move || {
                let numbers = crate::auth::exchange(address, ASK).ok().and_then(|reply| Numbers::read(&reply));
                let _ = answer.send((broker, numbers));
                wake();
            });
        }
        said
    }

    /// Refresh: ask everybody again. Answers on their way still count.
    pub fn forget(&mut self) {
        self.known.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn reply(flags: u8, players: u32, places: u32, version: &str) -> [u8; 69] {
        let mut reply = [0; 69];
        (reply[0], reply[1], reply[10]) = (1, flags, version.len() as u8);
        reply[2..6].copy_from_slice(&players.to_le_bytes());
        reply[6..10].copy_from_slice(&places.to_le_bytes());
        reply[11..11 + version.len()].copy_from_slice(version.as_bytes());
        reply
    }

    #[test]
    fn the_row_says_what_matters_and_an_absurd_answer_is_none() {
        let said = |flags, players, places, version: &str| {
            Numbers::read(&reply(flags, players, places, version)).map(|n| (n.players(), n.notes("0.8.1")))
        };
        let row = |players: &str, notes: &str| Some((players.to_owned(), notes.to_owned()));
        assert_eq!(said(0, 3, 16, "0.8.0"), row("3 of 16 players", ""));
        assert_eq!(said(3, 16, 16, "0.9.0"), row("Full (16 of 16)", "Has mod packs \u{b7} Runs 0.9.0, newer than this launcher"));
        assert_eq!(said(1, 3, 16, "0.7.4"), row("Too busy for new players", "Runs 0.7.4, older than this launcher"));
        assert_eq!(said(0, 1, u32::MAX, ""), row("1 player", ""));
        assert_eq!(said(0, 1, 2, "<b>\u{7}"), row("1 of 2 players", ""), "a version is a version or nothing");
        for (players, places) in [(17, 16), (0, 0), (5, 2_000_000), (3_000_000, u32::MAX)] {
            assert_eq!(said(0, players, places, "0.8.0"), None, "{players} of {places}");
        }
        let mut long = reply(0, 1, 2, "");
        long[10] = 200;
        assert_eq!(Numbers::read(&long), None);
        assert_eq!(Numbers::read(&[0; 69]), None);
    }

    /// A new server, an older one that refuses, and one that hangs up: the page never waits, and each is asked once.
    #[test]
    fn servers_are_asked_in_the_background_and_a_refusal_shows_nothing() {
        let mut asker = Asker::default();
        for (answer, shown) in [(Some(reply(0, 3, 16, "0.8.0")), Some("3 of 16 players")), (Some([0; 69]), None), (None, None)] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let broker = listener.local_addr().unwrap().to_string();
            let (woken, wait) = mpsc::channel();
            assert_eq!(asker.of(&broker, move || woken.send(()).unwrap()), None);
            assert_eq!(asker.of(&broker, || panic!("asked twice")), None);
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = [0; 14];
            stream.read_exact(&mut asked).unwrap();
            assert_eq!(&asked, b"\x0a\0\0\0AUTH2\x0c\0\0\0\0");
            if let Some(answer) = answer {
                stream.write_all(&answer).unwrap();
            }
            drop(stream);
            wait.recv_timeout(Duration::from_secs(10)).unwrap();
            let said = asker.of(&broker, || panic!("asked again")).map(|n| n.players());
            assert_eq!(said.as_deref(), shown);
        }
        assert_eq!(asker.of("no address", || panic!("asked")), None);
        assert_eq!(asker.waiting, 0);
    }
}
