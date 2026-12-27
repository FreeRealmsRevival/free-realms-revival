//! Who has a place on a server, told by the game server to the login server in a file beside the accounts. So a player
//! hears "full" or "too busy" from the launcher, before the game opens, and not from a loading screen that never ends.
use crate::{account_store::AccountStore, guilds::GuildStore, playing::MOST_COPIES, social_lists::SocialLists};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Write},
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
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
    /// Only from a copy of a world that has several (`playing`): the characters that play...
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub characters: BTreeSet<u64>,
    /// ...and those that can come back only to this copy, because something of them is not written yet.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub holds: BTreeSet<u64>,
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

/// `copy`: from 1. The first one, and a server that is alone, has the name that versions without copies know.
fn file(accounts: &Path, copy: u32) -> PathBuf {
    accounts.with_extension(if copy <= 1 { "places.json".into() } else { format!("places-{copy}.json") })
}

impl Report {
    /// Whole or not at all, but without a wait for the disk: after a power cut nobody is on the server.
    pub fn write(&self, accounts: &Path, copy: u32) -> io::Result<()> {
        let file = file(accounts, copy);
        let new = file.with_extension("tmp");
        File::create(&new)?.write_all(&serde_json::to_vec(self)?)?;
        fs::rename(new, file)
    }

    /// `None` when no game server of this version runs: then everybody may try, as before.
    pub fn read(accounts: &Path, unix_now: u64) -> Option<Self> {
        Self::read_of(accounts, 1, unix_now)
    }

    pub fn read_of(accounts: &Path, copy: u32, unix_now: u64) -> Option<Self> {
        let report: Self = serde_json::from_slice(&fs::read(file(accounts, copy)).ok()?).ok()?;
        (unix_now.abs_diff(report.at) <= STALE_SECS).then_some(report)
    }

    pub fn remove(accounts: &Path, copy: u32) {
        let _ = fs::remove_file(file(accounts, copy));
    }

    /// All copies as if they were one server, for whoever only wants to know whether there is room. `None` as in
    /// [`Self::read`].
    pub fn together(accounts: &Path, copies: u32, unix_now: u64) -> Option<Self> {
        let reports: Vec<_> = (1..=copies).filter_map(|copy| Self::read_of(accounts, copy, unix_now)).collect();
        // A busy copy has nothing free, but those who are in may come back.
        let places = |report: &Self| if report.busy { report.here.len().min(report.places) } else { report.places };
        reports.first()?;
        Some(Self {
            at: unix_now,
            places: reports.iter().map(places).sum(),
            busy: reports.iter().all(|report| report.busy),
            here: reports.iter().flat_map(|report| report.here.iter().copied()).collect(),
            ..Self::default()
        })
    }

    /// The copies that run beside `own`, with their numbers.
    pub fn others(accounts: &Path, own: u32, unix_now: u64) -> Vec<(u32, Self)> {
        let copies = (1..=MOST_COPIES).filter(|copy| *copy != own);
        copies.filter_map(|copy| Some((copy, Self::read_of(accounts, copy, unix_now)?))).collect()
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

/// The copies of a world, for the login server: it sends each player to one of them.
pub struct Copies {
    accounts: PathBuf,
    /// The configured save, beside which clubs and characters lie.
    state: PathBuf,
    /// Of the second copy, the third...; the first one has the address that every server has.
    ports: Vec<u16>,
    /// Accounts that were sent to a copy and are not in its report yet.
    sent: Mutex<BTreeMap<u64, (usize, Instant)>>,
}

/// Who comes in.
struct Guest<'a> {
    account: u64,
    character: u64,
    staff: bool,
    /// Characters of friends and of the own club.
    friends: &'a BTreeSet<u64>,
}

/// Index of the copy for `guest`; `None` when all are full or busy. `sent`: accounts on the way, and to which copy.
///
/// (R) First the copy that the character has never quite left. Then where most friends are. Then the fullest one
/// that has at least three of ten places free, so that nobody plays alone in a new world. The last tenth of a copy's
/// places is for friends of those inside, as long as there is room elsewhere.
fn pick(reports: &[Option<Report>], sent: &BTreeMap<u64, usize>, guest: &Guest) -> Option<usize> {
    let running: Vec<(usize, &Report)> = reports.iter().enumerate().filter_map(|(at, report)| Some((at, report.as_ref()?))).collect();
    if running.is_empty() {
        return Some(0); // They are just starting, or older ones: as with one server.
    }
    if let Some((at, _)) = running.iter().find(|(_, report)| report.here.contains(&guest.account) || report.holds.contains(&guest.character)) {
        return Some(*at);
    }
    let coming = |at: usize, report: &Report| {
        sent.iter().filter(|(account, to)| **to == at && **account != guest.account && !report.here.contains(account)).count()
    };
    let rows: Vec<_> = running.iter().map(|&(at, report)| (at, report, report.here.len() + coming(at, report))).collect();
    let emptiest = |rows: &[(usize, &Report, usize)]| rows.iter().min_by_key(|(at, _, taken)| (*taken, *at)).map(|(at, ..)| *at);
    let room: Vec<_> = rows.iter().copied().filter(|(_, report, taken)| !report.busy && *taken < report.places).collect();
    if room.is_empty() {
        return emptiest(&rows).filter(|_| guest.staff);
    }
    let known = |report: &Report| report.characters.intersection(guest.friends).count();
    let best = room.iter().max_by_key(|(at, report, _)| (known(report), std::cmp::Reverse(*at)));
    if let Some((at, report, _)) = best && known(report) > 0 {
        return Some(*at);
    }
    let below = |tenths: usize| room.iter().copied().filter(move |(_, report, taken)| taken * 10 < report.places * tenths).collect::<Vec<_>>();
    let lively = below(7).into_iter().max_by_key(|(at, _, taken)| (*taken, std::cmp::Reverse(*at))).map(|(at, ..)| at);
    lively.or_else(|| emptiest(&below(9))).or_else(|| emptiest(&room))
}

impl Copies {
    pub fn new(accounts: PathBuf, state: PathBuf, ports: Vec<u16>) -> Self {
        Self { accounts, state, ports, sent: Mutex::default() }
    }

    pub fn count(&self) -> u32 {
        self.ports.len() as u32 + 1
    }

    /// The number of the copy for this character, and its address, given that of the first one. `None`: no room.
    pub fn choose(&self, store: &AccountStore, account: u64, character: u64, first: &str) -> Option<(u32, String)> {
        let unix_now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs());
        let reports: Vec<_> = (1..=self.count()).map(|copy| Report::read_of(&self.accounts, copy, unix_now)).collect();
        let lists = self.state.with_file_name("characters").join(format!("{character}.social.json"));
        let mut friends: BTreeSet<u64> = SocialLists::load(&lists, account, character).map(|lists| lists.friends.into_keys().collect()).unwrap_or_default();
        if let Ok(clubs) = GuildStore::load(&self.state.with_file_name("guilds.json"))
            && let Some(club) = clubs.guild_guid_for(character).and_then(|club| clubs.guild(club))
        {
            friends.extend(club.members.keys());
        }
        let staff = store.account_role(account).is_some_and(|role| role.is_staff());
        let now = Instant::now();
        let mut sent = self.sent.lock().unwrap_or_else(PoisonError::into_inner);
        sent.retain(|_, (_, at)| now.duration_since(*at) < LOADING);
        let on_the_way = sent.iter().map(|(account, (copy, _))| (*account, *copy)).collect();
        let guest = Guest { account, character, staff, friends: &friends };
        // Who is only on the way changes where somebody goes, but refuses nobody: `Coming` does that, with its limits.
        let at = pick(&reports, &on_the_way, &guest).or_else(|| pick(&reports, &BTreeMap::new(), &guest))?;
        sent.insert(account, (at, now));
        let mut address: std::net::SocketAddr = first.parse().ok()?;
        if let Some(port) = at.checked_sub(1).and_then(|other| self.ports.get(other)) {
            address.set_port(*port);
        }
        Some((at as u32 + 1, address.to_string()))
    }
}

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
        let mut report = Report { at: 100, places: 3, busy: false, here: [1, 2].into(), ..Report::default() };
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
        let mut report = Report { at: 100, places: 8, busy: false, here: [1].into(), ..Report::default() };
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
    fn a_player_goes_where_the_character_or_the_friends_are_and_never_into_a_full_copy() {
        let copy = |accounts: std::ops::Range<u64>| Some(Report { places: 10, characters: accounts.clone().map(|n| n + 1000).collect(), here: accounts.collect(), ..Report::default() });
        let friends = [1003, 1021, 1022].into();
        let guest = |account, friends| Guest { account, character: account + 1000, staff: false, friends };
        let nobody = BTreeSet::new();
        let none = BTreeMap::new();
        let mut copies = vec![copy(1..6), copy(20..29), copy(40..40), None];
        assert_eq!(pick(&copies, &none, &guest(3, &friends)), Some(0), "a line that broke");
        assert_eq!(pick(&copies, &none, &guest(90, &friends)), Some(1), "two friends there, one in the first");
        assert_eq!(pick(&copies, &none, &guest(90, &nobody)), Some(0), "where people are, but not the last places");
        let sent = (60..65).map(|account| (account, 0)).chain([(66, 1)]).collect();
        assert_eq!(pick(&copies, &sent, &guest(90, &nobody)), Some(2), "those on the way count");
        assert_eq!(pick(&copies, &sent, &guest(90, &friends)), Some(2), "both copies with friends are full");
        assert_eq!(pick(&copies, &sent, &guest(66, &nobody)), Some(2), "who is on the way may be sent elsewhere");
        copies[1].as_mut().unwrap().holds.insert(1090);
        assert_eq!(pick(&copies, &sent, &guest(90, &nobody)), Some(1), "its last save is still to be written there");
        copies[0].as_mut().unwrap().busy = true;
        copies[2] = copy(40..50);
        assert_eq!(pick(&copies, &sent, &guest(91, &nobody)), None);
        assert_eq!(pick(&copies, &sent, &Guest { staff: true, ..guest(91, &nobody) }), Some(0), "staff come in everywhere");
        assert_eq!(pick(&copies, &sent, &guest(4, &nobody)), Some(0), "into a busy one only who was in");
        assert_eq!(pick(&[None, None], &none, &guest(4, &nobody)), Some(0));
    }

    #[test]
    fn a_report_of_a_stopped_server_closes_nothing() {
        let accounts = std::env::temp_dir().join(format!("osfr-places-{}.json", std::process::id()));
        let report = Report { at: 1_000, places: 0, busy: true, here: [7].into(), ..Report::default() };
        report.write(&accounts, 1).unwrap();
        assert_eq!(Report::read(&accounts, 1_030), Some(report));
        assert_eq!(Report::read(&accounts, 1_031), None);
        let second = Report { at: 1_010, places: 5, here: [8, 9].into(), ..Report::default() };
        second.write(&accounts, 2).unwrap();
        let both = Report::together(&accounts, 3, 1_020).unwrap();
        assert_eq!((both.places, both.busy, both.here.len()), (5, false, 3), "a busy copy adds no room");
        assert_eq!(Report::others(&accounts, 1, 1_020), [(2, second)]);
        Report::remove(&accounts, 2);
        Report::remove(&accounts, 1);
        assert_eq!(Report::read(&accounts, 1_000), None);
    }
}
