//! Duels between two players: the question, its answer and who may ask whom. The fight itself is
//! `encounter/duel.rs`, the routes are `bin/osfr_gateway/duels.rs`.
//!
//! Client layouts (2014 client). Both packets share the encounter header: u16 family 41, u16
//! subtype, i32 word A, i32 word B.
//! * 41/104 to the challenged player (dispatcher `00aa36c0`, reader `00a9f840`, pop-up
//!   `00a88360` -> `00a0d840`, `GAQDuelInvite`): the challenger's guid, then a second u64 the
//!   client reads and never uses (R: the challenged player). The client looks the challenger up
//!   among its actors for the name and shows nothing when that player is not on its screen.
//! * 41/105, the answer (sender `00a97c10`, reader `00a9f8b0`): the challenger's guid from the
//!   question, then a byte, 1 yes and 0 no. Word B is the last battle instance this client saw
//!   (`client+0xc10`), so the header is not read. The client says no by itself when its own time
//!   is up and when the player blocks duel requests (`00917b60`). Sent to a client, a 0 shows
//!   that the player declined.
use serde::Deserialize;
use std::{collections::BTreeMap, io, path::Path};

const FAMILY: u8 = 41;
const QUESTION: u8 = 104;
const ANSWER: u8 = 105;

pub fn encode_question(challenger: u64, challenged: u64) -> Vec<u8> {
    let mut b = vec![FAMILY, 0, QUESTION, 0];
    b.extend([0; 8]);
    b.extend(challenger.to_le_bytes());
    b.extend(challenged.to_le_bytes());
    b
}

/// The answer as a client sends it, and as the challenger is told of a no.
pub fn encode_answer(challenger: u64, yes: bool) -> Vec<u8> {
    let mut b = vec![FAMILY, 0, ANSWER, 0];
    b.extend([0; 8]);
    b.extend(challenger.to_le_bytes());
    b.push(u8::from(yes));
    b
}

/// Strict 41/105 reader: the challenger the answer names, and yes or no.
pub fn decode_answer(b: &[u8]) -> Option<(u64, bool)> {
    if b.len() != 21 || b[..4] != [FAMILY, 0, ANSWER, 0] || b[20] > 1 {
        return None;
    }
    Some((crate::le::u64(b, 12)?, b[20] == 1))
}

/// Lines the client has in every language.
pub mod text {
    pub const DUEL: i32 = 385011;
    pub const NO_COMBAT_JOB: i32 = 16997;
    pub const OTHER_HAS_NO_COMBAT_JOB: i32 = 16998;
    pub const ASKED_TOO_SOON: i32 = 392160;
    pub const NO_ANSWER: i32 = 387186;

    pub fn line_green(id: i32) -> Vec<u8> {
        crate::chat::notice(id, 1)
    }

    /// One of them, as a red line.
    pub fn line(id: i32) -> Vec<u8> {
        crate::chat::notice(id, 0)
    }
}

/// `data/content/duels.json`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    schema_version: u32,
    #[allow(dead_code)]
    source: serde_json::Value,
    /// How long a question stays open on the server.
    pub question_ms: u64,
    /// After a question that did not end in a yes, the same player can't ask the same player again
    /// for this long.
    pub pause_after_no_ms: u64,
    /// Both must have loaded the arena by then, or there is no duel.
    pub load_ms: u64,
    /// From both being there to the first possible hit.
    pub countdown_ms: u64,
    /// After this long the larger share of health wins.
    pub limit_ms: u64,
    pub arena: crate::encounter::DuelArena,
}

impl Tuning {
    /// `None` when the content folder has no such file: no duels there. A file that is there and
    /// wrong is an error.
    pub fn load(directory: &Path) -> io::Result<Option<Self>> {
        let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, format!("duels.json: {why}"));
        let bytes = match std::fs::read(directory.join("duels.json")) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            read => read?,
        };
        let row: Self = serde_json::from_slice(&bytes).map_err(|error| bad(&error.to_string()))?;
        if row.schema_version != 1 || !(1_000..=600_000).contains(&row.question_ms) || row.pause_after_no_ms > 3_600_000 {
            return Err(bad("a value is out of range"));
        }
        if !(5_000..=600_000).contains(&row.load_ms) || row.countdown_ms > 60_000 || !(10_000..=3_600_000).contains(&row.limit_ms) {
            return Err(bad("a value is out of range"));
        }
        row.arena.validate()?;
        Ok(Some(row))
    }
}

/// Open questions. A player asks one player at a time and is asked by one at a time.
#[derive(Clone, Debug, Default)]
pub struct Duels {
    /// `None`: the host turned duels off, or there is no content.
    pub tuning: Option<Tuning>,
    /// Challenged player to (challenger, end of the question).
    open: BTreeMap<u64, (u64, u64)>,
    /// (challenger, challenged) to the end of the pause.
    paused: BTreeMap<(u64, u64), u64>,
}

impl Duels {
    pub fn new(tuning: Tuning) -> Self {
        Self { tuning: Some(tuning), ..Self::default() }
    }

    pub fn paused(&self, challenger: u64, challenged: u64, now_ms: u64) -> bool {
        self.paused.get(&(challenger, challenged)).is_some_and(|until| now_ms < *until)
    }

    /// Whether this player asks or is asked right now.
    pub fn busy(&self, guid: u64) -> bool {
        self.open.iter().any(|(challenged, (challenger, _))| *challenged == guid || *challenger == guid)
    }

    /// Record a question. `false`, and nothing changes, while either of them has one open.
    pub fn ask(&mut self, challenger: u64, challenged: u64, now_ms: u64) -> bool {
        let Some(tuning) = &self.tuning else { return false };
        if challenger == challenged || self.busy(challenger) || self.busy(challenged) {
            return false;
        }
        self.open.insert(challenged, (challenger, now_ms.saturating_add(tuning.question_ms)));
        true
    }

    /// `challenged` answers: take the open question if it is this challenger's and still open.
    pub fn answer(&mut self, challenged: u64, challenger: u64, yes: bool, now_ms: u64) -> bool {
        let Some(&(asker, until)) = self.open.get(&challenged) else { return false };
        if asker != challenger || now_ms >= until {
            return false;
        }
        self.open.remove(&challenged);
        if !yes {
            self.pause([(challenger, challenged)], now_ms);
        }
        true
    }

    fn pause(&mut self, pairs: impl IntoIterator<Item = (u64, u64)>, now_ms: u64) {
        let Some(tuning) = &self.tuning else { return };
        let until = now_ms.saturating_add(tuning.pause_after_no_ms);
        self.paused.extend(pairs.into_iter().map(|pair| (pair, until)));
    }

    /// Drop the questions `keep` refuses, given as (challenger, challenged). They count as asked, so
    /// that nobody gets the pop-up again and again from a player who walks in and out.
    pub fn retain(&mut self, now_ms: u64, mut keep: impl FnMut(u64, u64) -> bool) {
        let mut dropped = Vec::new();
        self.open.retain(|challenged, (challenger, _)| {
            let stays = keep(*challenger, *challenged);
            if !stays {
                dropped.push((*challenger, *challenged));
            }
            stays
        });
        self.pause(dropped, now_ms);
    }

    /// Forget what is over; the questions nobody answered, as (challenger, challenged).
    pub fn expire(&mut self, now_ms: u64) -> Vec<(u64, u64)> {
        self.paused.retain(|_, until| now_ms < *until);
        let mut over = Vec::new();
        self.open.retain(|challenged, (challenger, until)| {
            let live = now_ms < *until;
            if !live {
                over.push((*challenger, *challenged));
            }
            live
        });
        self.pause(over.iter().copied(), now_ms);
        over
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Duels {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        Duels::new(Tuning { question_ms: 1_000, pause_after_no_ms: 5_000, ..Tuning::load(&dir).unwrap().unwrap() })
    }

    #[test]
    fn a_folder_without_the_file_has_no_duels_and_a_wrong_file_is_an_error() {
        let dir = std::env::temp_dir().join(format!("osfr-duel-tuning-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(Tuning::load(&dir).unwrap(), None);
        std::fs::write(dir.join("duels.json"), "{}").unwrap();
        assert!(Tuning::load(&dir).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_packets_have_the_clients_layout() {
        let question = encode_question(7, 9);
        assert_eq!((question.len(), &question[..4]), (28, &[41, 0, 104, 0][..]));
        assert_eq!((question[12..20].to_vec(), question[20..].to_vec()), (7u64.to_le_bytes().to_vec(), 9u64.to_le_bytes().to_vec()));
        let answer = encode_answer(7, true);
        assert_eq!(answer.len(), 21);
        assert_eq!(decode_answer(&answer), Some((7, true)));
        assert_eq!(decode_answer(&answer[..20]), None);
        assert_eq!(decode_answer(&[&answer[..20], &[2]].concat()), None);
    }

    #[test]
    fn one_question_each_answered_once_by_the_one_who_was_asked() {
        let mut duels = table();
        assert!(!Duels::default().ask(1, 2, 0), "duels are off");
        assert!(!duels.ask(1, 1, 0));
        assert!(duels.ask(1, 2, 0));
        for (a, b) in [(1, 3), (3, 2), (2, 1), (2, 3), (3, 1)] {
            assert!(!duels.ask(a, b, 0), "{a} asks {b}");
        }
        assert!(!duels.answer(3, 1, true, 10), "not asked");
        assert!(!duels.answer(2, 3, true, 10), "another challenger");
        assert!(duels.answer(2, 1, false, 10));
        assert!(!duels.answer(2, 1, true, 10), "answered already");
        assert!(duels.paused(1, 2, 5_009) && !duels.paused(2, 1, 10) && !duels.paused(1, 2, 5_010));
        assert!(duels.ask(2, 1, 20));
        assert!(!duels.answer(1, 2, true, 1_020), "too late");
        assert_eq!(duels.expire(1_020), [(2, 1)]);
        assert!(!duels.busy(1));
    }

    #[test]
    fn a_question_without_an_answer_starts_the_pause_too() {
        let mut duels = table();
        assert!(duels.ask(1, 2, 0));
        duels.retain(10, |_, _| true);
        assert!(duels.busy(1) && !duels.paused(1, 2, 10));
        duels.retain(10, |_, _| false);
        assert!(!duels.busy(1) && duels.paused(1, 2, 5_009) && !duels.paused(1, 2, 5_010));
        assert!(duels.ask(3, 2, 20));
        assert_eq!(duels.expire(1_020), [(3, 2)]);
        assert!(duels.paused(3, 2, 6_019) && !duels.paused(3, 2, 6_020));
    }
}
