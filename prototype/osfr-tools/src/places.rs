//! Who has a place on a server, told by the game server to the login server in a file beside the accounts. So a player
//! hears "full" or "too busy" from the launcher, before the game opens, and not from a loading screen that never ends.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Write},
    net::IpAddr,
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
    /// No new account: there are as many as the host allows.
    Accounts(u32),
}

impl Closed {
    pub fn accounts(most: usize) -> Self {
        Self::Accounts(u32::try_from(most).unwrap_or(u32::MAX))
    }
}

fn file(accounts: &Path) -> PathBuf {
    accounts.with_extension("places.json")
}

impl Report {
    /// Whole or not at all, but without a wait for the disk: after a power cut nobody is on the server.
    pub fn write(&self, accounts: &Path) -> io::Result<()> {
        let (file, new) = (file(accounts), accounts.with_extension("places.tmp"));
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
        self.taken(coming, None)
    }

    /// As somebody at the address `from` finds it: all who come from there count.
    fn taken(&self, coming: &Coming, from: Option<IpAddr>) -> (u32, u32) {
        let counts = |(id, one): &(&u64, &One)| !self.here.contains(id) && (one.kept || Some(one.from) == from);
        let players = self.here.len() + coming.0.iter().filter(counts).count();
        let wire = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        (wire(players.min(self.places)), wire(self.places))
    }

    /// Why `account` (`None`: a new one) cannot come in now. Whoever is in, or has a place on the way in, always can.
    pub fn refuses(&self, account: Option<u64>, from: IpAddr, coming: &Coming) -> Option<Closed> {
        if account.is_some_and(|id| self.here.contains(&id) || coming.0.get(&id).is_some_and(|one| one.kept)) {
            return None;
        }
        let (players, places) = self.taken(coming, Some(from));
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

/// (R) So many places are kept for one address while its players are on the way in. More of them come in at the same
/// time as long as there is room, but the last places of a server are not kept for them. Who has arrived does not count.
const KEPT_FOR_ONE_ADDRESS: usize = 4;

/// Accounts that were let in and are not on the game server yet.
#[derive(Debug, Default)]
pub struct Coming(BTreeMap<u64, One>);

#[derive(Debug)]
struct One {
    from: IpAddr,
    /// Of its first login: another one does not keep the place for longer.
    since: Instant,
    until: Instant,
    /// Whether a place is kept for it.
    kept: bool,
}

impl Coming {
    pub fn let_in(&mut self, account: u64, from: IpAddr, now: Instant) {
        let others = self.0.iter().filter(|(id, one)| **id != account && one.from == from && one.kept).count();
        let one = self.0.entry(account).or_insert(One { from, since: now, until: now, kept: false });
        one.until = (now + STARTING).min(one.since + LONGEST);
        if !one.kept {
            (one.from, one.kept) = (from, others < KEPT_FOR_ONE_ADDRESS);
        }
    }

    /// The account is on the character screens.
    pub fn choosing(&mut self, account: u64, now: Instant) {
        if let Some(one) = self.0.get_mut(&account) {
            one.until = (now + LOADING).min(one.since + LONGEST);
        }
    }

    /// Who has arrived needs no kept place, and gets none after leaving.
    pub fn expire(&mut self, here: &BTreeSet<u64>, now: Instant) {
        self.0.retain(|account, one| one.until > now && !here.contains(account));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, 7));
    const AWAY: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, 8));

    #[test]
    fn a_full_server_keeps_places_for_who_is_in_or_coming_but_not_for_ever() {
        let (start, minutes) = (Instant::now(), |n: u64| Duration::from_secs(60 * n));
        let mut report = Report { at: 100, places: 3, busy: false, here: [1, 2].into() };
        let mut coming = Coming::default();
        assert_eq!(report.refuses(Some(3), AWAY, &coming), None);
        coming.let_in(3, HOME, start);
        let full = Some(Closed::Full { players: 3, places: 3 });
        assert_eq!(report.refuses(Some(4), AWAY, &coming), full);
        assert_eq!(report.refuses(None, AWAY, &coming), full, "a new player");
        for known in [1, 2, 3] {
            assert_eq!(report.refuses(Some(known), AWAY, &coming), None, "{known} has a place");
        }
        // At the character screens for as long as it likes: the place goes after twenty minutes.
        for minute in 0..25 {
            coming.expire(&report.here, start + minutes(minute));
            coming.choosing(3, start + minutes(minute));
            // Another login does not begin the time anew.
            if minute == 15 {
                coming.let_in(3, HOME, start + minutes(minute));
            }
            assert_eq!(report.refuses(Some(4), AWAY, &coming).is_some(), minute < 20, "minute {minute}");
        }
        // Too busy: only those who have a place.
        report.busy = true;
        assert_eq!(report.refuses(Some(4), AWAY, &coming), Some(Closed::Busy));
        assert_eq!(report.refuses(Some(1), AWAY, &coming), None);
        // Arrived, then left: nothing is kept.
        coming.let_in(1, HOME, start);
        coming.expire(&report.here, start);
        report.here.clear();
        report.places = 1;
        report.busy = false;
        assert_eq!(report.refuses(Some(4), AWAY, &coming), None);
    }

    #[test]
    fn one_address_keeps_four_places_and_more_only_while_there_is_room() {
        let start = Instant::now();
        let mut report = Report { at: 100, places: 8, busy: false, here: [1].into() };
        let mut coming = Coming::default();
        for account in 11..18 {
            assert_eq!(report.refuses(Some(account), HOME, &coming), None, "{account}: a family of seven comes in at once");
            coming.let_in(account, HOME, start);
        }
        let full = Some(Closed::Full { players: 8, places: 8 });
        assert_eq!(report.refuses(Some(18), HOME, &coming), full, "no more from there than there is room");
        for account in 21..24 {
            assert_eq!(report.refuses(Some(account), AWAY, &coming), None, "{account}: four are kept, not seven");
            coming.let_in(account, AWAY, start);
        }
        assert_eq!(report.refuses(Some(24), AWAY, &coming), full);
        assert_eq!(report.refuses(Some(11), HOME, &coming), None, "one of the four");
        assert_eq!(report.refuses(Some(17), HOME, &coming), full, "without a kept place it is as for everybody");
        // Those who play do not count: with four of the house inside, the next four are kept.
        report.places = 16;
        report.here.extend(11..15);
        coming.expire(&report.here, start);
        coming.let_in(15, HOME, start);
        assert_eq!(report.players(&coming), (9, 16));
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
