//! How full a listed server is and which version it runs. Only when the player presses Check on its row, the launcher
//! asks that one server itself (AUTH2 type 12, servers from 0.8.0 whose host turned the listing on), because whoever is
//! asked sees the player's internet address. Older servers refuse. Nobody checks these numbers.
use semver::Version;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const ASK: &[u8] = b"AUTH2\x0c\0\0\0\0";
/// (R) Between two questions to the same server; each counts as a login at one up to 0.7.3.
const AGAIN: Duration = Duration::from_secs(10);
/// (R) More places than this is no honest answer. `u32::MAX` says that there is no limit.
const MOST_PLACES: u32 = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numbers {
    players: u32,
    places: Option<u32>,
    /// New players are turned away although places are free.
    busy: bool,
    /// It has as many accounts as its host allows. Who has one still gets in.
    no_more: bool,
    packs: bool,
    version: Option<Version>,
}

impl Numbers {
    /// 1, flags (1 too busy, 2 has packs, 4 no more accounts), players, places, then the version with its length before it.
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
            no_more: reply[1] & 4 != 0,
            packs: reply[1] & 2 != 0,
            version: std::str::from_utf8(version).ok().and_then(|text| Version::parse(text).ok()),
        })
    }

    pub fn players(&self) -> String {
        match self.places {
            Some(places) if self.players == places => format!("Full ({places} of {places})"),
            _ if self.busy => "Too busy right now".into(),
            Some(places) => format!("{} of {places} players", self.players),
            None => format!("{} player{}", self.players, if self.players == 1 { "" } else { "s" }),
        }
    }

    /// What else a player may want to know before joining; `launcher` is this program's version.
    pub fn notes(&self, launcher: &str) -> String {
        let mut notes = Vec::new();
        if self.no_more {
            notes.push("No new players".to_owned());
        }
        if self.packs {
            notes.push("Mod packs".to_owned());
        }
        if let (Some(server), Ok(own)) = (&self.version, Version::parse(launcher)) {
            let (theirs, ours) = ((server.major, server.minor), (own.major, own.minor));
            if theirs != ours {
                let age = if theirs > ours { "Newer" } else { "Older" };
                notes.push(format!("{age} version: {}.{}.{}", server.major, server.minor, server.patch));
            }
        }
        notes.join(" \u{b7} ")
    }
}

/// What the player sees after pressing Check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Asking,
    Numbers(Numbers),
    Nothing,
}

struct Asked {
    at: Instant,
    said: Said,
    /// Until the player leaves the list.
    shown: bool,
}

/// The servers the player asked, by the address of their login.
pub struct Asker {
    asked: HashMap<String, Asked>,
    /// Pressed, while the age question may still be on the screen.
    wanted: String,
    answers: (mpsc::Sender<(String, Said)>, mpsc::Receiver<(String, Said)>),
}

impl Default for Asker {
    fn default() -> Self {
        Self { asked: HashMap::new(), wanted: String::new(), answers: mpsc::channel() }
    }
}

impl Asker {
    pub fn want(&mut self, broker: &str) {
        self.wanted = broker.to_owned();
    }

    /// Asks the server the player pressed, without waiting; `wake` is called after the answer.
    pub fn ask(&mut self, wake: impl FnOnce() + Send + 'static) {
        let broker = std::mem::take(&mut self.wanted);
        let Ok(address) = broker.parse() else { return };
        if let Some(asked) = self.asked.get_mut(&broker).filter(|asked| asked.at.elapsed() < AGAIN) {
            asked.shown = true;
            return;
        }
        self.asked.insert(broker.clone(), Asked { at: Instant::now(), said: Said::Asking, shown: true });
        let answer = self.answers.0.clone();
        std::thread::spawn(move || {
            let numbers = crate::auth::exchange(address, ASK).ok().and_then(|reply| Numbers::read(&reply));
            let _ = answer.send((broker, numbers.map_or(Said::Nothing, Said::Numbers)));
            wake();
        });
    }

    pub fn said(&mut self, broker: &str) -> Option<&Said> {
        while let Ok((from, said)) = self.answers.1.try_recv() {
            if let Some(asked) = self.asked.get_mut(&from) {
                asked.said = said;
            }
        }
        self.asked.get(broker).filter(|asked| asked.shown).map(|asked| &asked.said)
    }

    /// How old the shown numbers are.
    pub fn age(&self, broker: &str) -> String {
        aged(self.asked.get(broker).map_or(0, |asked| asked.at.elapsed().as_secs() / 60))
    }

    /// The player left the list: old numbers are not shown again.
    pub fn leave(&mut self) {
        self.asked.values_mut().for_each(|asked| asked.shown = false);
    }
}

fn aged(minutes: u64) -> String {
    match minutes {
        0 => "Checked just now".into(),
        1 => "Checked 1 minute ago".into(),
        _ => format!("Checked {minutes} minutes ago"),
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
        assert_eq!(said(3, 16, 16, "0.9.0"), row("Full (16 of 16)", "Mod packs \u{b7} Newer version: 0.9.0"));
        assert_eq!(said(1, 3, 16, "0.7.4"), row("Too busy right now", "Older version: 0.7.4"));
        assert_eq!(said(6, 0, 16, "0.8.1"), row("0 of 16 players", "No new players \u{b7} Mod packs"));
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

    #[test]
    fn old_numbers_are_not_called_new() {
        assert_eq!([0, 1, 20].map(aged), ["Checked just now", "Checked 1 minute ago", "Checked 20 minutes ago"]);
    }

    /// A new server, an older one that refuses, and one that hangs up. Each is asked once, and only after a press.
    #[test]
    fn only_the_pressed_server_is_asked_and_not_again_at_once() {
        let mut asker = Asker::default();
        for (answer, shown) in [(Some(reply(0, 3, 16, "0.8.0")), "3 of 16 players"), (Some([0; 69]), ""), (None, "")] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let broker = listener.local_addr().unwrap().to_string();
            let (woken, wait) = mpsc::channel();
            assert_eq!(asker.said(&broker), None);
            asker.want(&broker);
            assert_eq!(asker.said(&broker), None, "the age question comes first");
            asker.ask(move || woken.send(()).unwrap());
            assert_eq!(asker.said(&broker), Some(&Said::Asking));
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = [0; 14];
            stream.read_exact(&mut asked).unwrap();
            assert_eq!(&asked, b"\x0a\0\0\0AUTH2\x0c\0\0\0\0");
            if let Some(answer) = answer {
                stream.write_all(&answer).unwrap();
            }
            drop(stream);
            wait.recv_timeout(Duration::from_secs(10)).unwrap();
            let words = |said: Option<&Said>| match said {
                Some(Said::Numbers(numbers)) => numbers.players(),
                Some(Said::Nothing) => String::new(),
                other => panic!("{other:?}"),
            };
            assert_eq!(words(asker.said(&broker)), shown);
            asker.leave();
            assert_eq!(asker.said(&broker), None);
            asker.want(&broker);
            asker.ask(|| panic!("asked again at once"));
            assert_eq!(words(asker.said(&broker)), shown);
        }
        asker.want("no address");
        asker.ask(|| panic!("asked"));
        assert_eq!(asker.said("no address"), None);
    }
}
