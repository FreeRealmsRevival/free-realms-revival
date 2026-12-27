//! Who has a place on a server, told by the game server to the login server in a file beside the accounts. So a player
//! hears "full" or "too busy" from the launcher, before the game opens, and not from a loading screen that never ends.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// (R) The game server writes at least this often; what is much older is from one that has stopped.
pub const REPORT_EVERY: Duration = Duration::from_secs(10);
const STALE_SECS: u64 = 30;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// Unix seconds.
    pub at: u64,
    pub places: usize,
    /// The server cannot keep up with those who are in already.
    pub busy: bool,
    /// Accounts that play, or whose line broke a moment ago.
    pub here: BTreeSet<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    Full { players: u32, places: u32 },
    Busy,
}

fn file(accounts: &Path) -> PathBuf {
    accounts.with_extension("places.json")
}

impl Report {
    /// Whole or not at all, but without a wait for the disk: after a power cut nobody is on the server.
    pub fn write(&self, accounts: &Path) -> io::Result<()> {
        let (file, new) = (file(accounts), accounts.with_extension("places.new"));
        File::create(&new)?.write_all(&serde_json::to_vec(self)?)?;
        fs::rename(new, file)
    }

    /// `None` when no game server of this version runs: then everybody may try, as before.
    pub fn read(accounts: &Path, unix_now: u64) -> Option<Self> {
        let report: Self = serde_json::from_slice(&fs::read(file(accounts)).ok()?).ok()?;
        (unix_now.abs_diff(report.at) <= STALE_SECS).then_some(report)
    }

    pub fn remove(accounts: &Path) {
        let _ = fs::remove_file(file(accounts));
    }

    /// Taken places and all places, never more taken than there are: what decides about "full", for whoever shows it.
    pub fn players(&self, coming: &Coming) -> (u32, u32) {
        let players = self.here.len() + coming.0.keys().filter(|id| !self.here.contains(id)).count();
        let wire = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        (wire(players.min(self.places)), wire(self.places))
    }

    /// Why `account` (`None`: a new one) cannot come in now. Whoever is in, or on the way in, always can.
    pub fn refuses(&self, account: Option<u64>, coming: &Coming) -> Option<Closed> {
        if account.is_some_and(|id| self.here.contains(&id) || coming.0.contains_key(&id)) {
            return None;
        }
        let (players, places) = self.players(coming);
        if players >= places {
            return Some(Closed::Full { players, places });
        }
        self.busy.then_some(Closed::Busy)
    }
}

/// (R) From the login until the game asks for its characters: the launcher may still fetch files.
const STARTING: Duration = Duration::from_secs(5 * 60);
/// (R) From the last sign of life on the character screens until the game server has the player.
const LOADING: Duration = Duration::from_secs(2 * 60);
/// (R) Making a character may take its time, but a place is not kept for ever.
const LONGEST: Duration = Duration::from_secs(20 * 60);

/// Accounts that were let in and are not on the game server yet: since when, and until when their place is kept.
#[derive(Debug, Default)]
pub struct Coming(BTreeMap<u64, (Instant, Instant)>);

impl Coming {
    pub fn let_in(&mut self, account: u64, now: Instant) {
        self.0.insert(account, (now, now + STARTING));
    }

    /// The account is on the character screens.
    pub fn choosing(&mut self, account: u64, now: Instant) {
        if let Some((since, until)) = self.0.get_mut(&account) {
            *until = (now + LOADING).min(*since + LONGEST);
        }
    }

    /// Who has arrived needs no kept place, and gets none after leaving.
    pub fn expire(&mut self, here: &BTreeSet<u64>, now: Instant) {
        self.0.retain(|account, (_, until)| *until > now && !here.contains(account));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_server_keeps_places_for_who_is_in_or_coming_but_not_for_ever() {
        let (start, minutes) = (Instant::now(), |n: u64| Duration::from_secs(60 * n));
        let mut report = Report { at: 100, places: 3, busy: false, here: [1, 2].into() };
        let mut coming = Coming::default();
        assert_eq!(report.refuses(Some(3), &coming), None);
        coming.let_in(3, start);
        let full = Some(Closed::Full { players: 3, places: 3 });
        assert_eq!(report.refuses(Some(4), &coming), full);
        assert_eq!(report.refuses(None, &coming), full, "a new player");
        for known in [1, 2, 3] {
            assert_eq!(report.refuses(Some(known), &coming), None, "{known} has a place");
        }
        // At the character screens for as long as it likes: the place goes after twenty minutes.
        for minute in 0..25 {
            coming.expire(&report.here, start + minutes(minute));
            coming.choosing(3, start + minutes(minute));
            assert_eq!(report.refuses(Some(4), &coming).is_some(), minute < 20, "minute {minute}");
        }
        // Too busy: only those who have a place.
        report.busy = true;
        assert_eq!(report.refuses(Some(4), &coming), Some(Closed::Busy));
        assert_eq!(report.refuses(Some(1), &coming), None);
        // Arrived, then left: nothing is kept.
        coming.let_in(1, start);
        coming.expire(&report.here, start);
        report.here.clear();
        report.places = 1;
        report.busy = false;
        assert_eq!(report.refuses(Some(4), &coming), None);
    }

    #[test]
    fn a_report_of_a_stopped_server_closes_nothing() {
        let accounts = std::env::temp_dir().join(format!("osfr-places-{}.json", std::process::id()));
        let report = Report { at: 1_000, places: 0, busy: true, here: [7].into() };
        report.write(&accounts).unwrap();
        assert_eq!(Report::read(&accounts, 1_030), Some(report));
        assert_eq!(Report::read(&accounts, 1_031), None);
        Report::remove(&accounts);
        assert_eq!(Report::read(&accounts, 1_000), None);
    }
}
