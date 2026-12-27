//! The door of a full or overloaded server. The login server turns players away with a reason (`osfr_tools::places`);
//! this tells it who is in, keeps a place for a moment for whoever lost the line, and notices when the server can no
//! longer keep up.
use super::*;
use osfr_tools::places::{Coming, REPORT_EVERY, Report};

/// (R) Connections beyond the players' places: someone who has not said yet who they are may be a player who comes
/// back, or staff.
pub(super) const SPARE: usize = 8;
/// (R) How long a place is kept for a player whose line broke.
const KEPT: Duration = Duration::from_secs(3 * 60);
/// (R) Below this many players a slow computer turns nobody away.
const FEW: usize = 8;
/// (R) A loop that rests less than this share of its time is nearly full. At 5 % datagrams queue up already, and those
/// who came in meanwhile stay: on a slow computer 44 bots then waited two seconds for each answer.
const FULL_LOAD: f64 = 0.1;
/// (R) A login costs the loop about a tenth of a second. When this many arrive in a second, as after a restart, the
/// logins are the load and pass: only a loop without any rest closes the door then.
const WAVE: usize = 6;
const FULL_IN_WAVE: f64 = 0.02;
/// (R) A server that works steadily at 80 % answers well (130 to 160 bots on a fast Mac), so it must open again there.
const ROOM_AGAIN: f64 = 0.15;
/// (R) Seconds in a row before the door closes, and opens again.
const CLOSES_AFTER: u32 = 5;
const OPENS_AFTER: u32 = 10;

/// (R) Below this share of the memory that the service may use nobody new comes in: a player takes about 6 MB, and at the
/// limit the system ends the server for everybody.
const SHORT_OF_MEMORY: f64 = 0.1;
const MEMORY_AGAIN: f64 = 0.15;

/// The share of its memory limit that this service has left, on a Linux that sets one (systemd's `MemoryMax`, a
/// container). Files that the system keeps for later do not count as used: it gives them back when somebody needs room.
fn memory_left(groups: &Path, own: &str) -> Option<f64> {
    let own = own.lines().find_map(|line| line.strip_prefix("0::/"))?;
    let read = |folder: &Path, name: &str| fs::read_to_string(folder.join(name)).ok();
    let number = |text: String| text.trim().parse::<f64>().ok();
    let left = |folder: &Path| {
        let limit = number(read(folder, "memory.max")?).filter(|limit| *limit > 0.0)?;
        let used = number(read(folder, "memory.current")?)?;
        let stat = read(folder, "memory.stat")?;
        let files = |kind: &str| stat.lines().find_map(|line| line.strip_prefix(kind)).and_then(|n| n.trim().parse::<f64>().ok());
        Some(1.0 - (used - files("inactive_file ")? - files("active_file ")?) / limit)
    };
    // In a container the path may lead out of what can be seen; then the top is the container's own group.
    groups.join(own).ancestors().take_while(|folder| folder.starts_with(groups)).filter_map(left).reduce(f64::min)
}

#[derive(Default)]
struct Memory {
    /// How many played when it became short. Memory that players leave behind is used again for the next ones but still
    /// counts as used, so with fewer players the door is open.
    short_at: Option<usize>,
    short: bool,
    /// The host has heard that this computer is short of memory with hardly anybody in.
    told: bool,
    /// The share that the log has last.
    logged: Option<f64>,
}

impl Memory {
    /// True when the state has changed.
    fn note(&mut self, left: Option<f64>, players: usize) -> bool {
        match left {
            Some(left) if left < SHORT_OF_MEMORY => self.short_at = self.short_at.or(Some(players)),
            Some(left) if left < MEMORY_AGAIN => {}
            _ => self.short_at = None,
        }
        let short = self.short_at.is_some_and(|at| players >= at.max(FEW));
        std::mem::replace(&mut self.short, short) != short
    }

    /// The share left, when it has changed by a twentieth of the limit since the last time.
    fn news(&mut self, left: Option<f64>) -> Option<f64> {
        let left = left?;
        if self.logged.is_some_and(|before| (before - left).abs() < 0.05) {
            return None;
        }
        self.logged = Some(left);
        self.logged
    }

    /// True once each time that memory is short with fewer players than the door closes for.
    fn too_small(&mut self) -> bool {
        let small = self.short_at.is_some() && !self.short;
        !std::mem::replace(&mut self.told, self.short_at.is_some()) && small
    }
}

#[derive(Default)]
pub(super) struct Load {
    busy: bool,
    /// Seconds in a row that speak against the present state.
    against: u32,
    players: usize,
    /// The share of the last second in which the loop worked.
    pub(super) worked: f64,
}

impl Load {
    /// One second of the loop, `rested` of it waiting for datagrams. True when the state has changed.
    fn note(&mut self, rested: f64, players: usize) -> bool {
        self.worked = (1.0 - rested).clamp(0.0, 1.0);
        let arrived = players.saturating_sub(std::mem::replace(&mut self.players, players));
        let full = if arrived >= WAVE { FULL_IN_WAVE } else { FULL_LOAD };
        let other = if self.busy { rested >= ROOM_AGAIN || players < FEW } else { rested < full && players >= FEW };
        self.against = if other { self.against + 1 } else { 0 };
        let changes = self.against >= if self.busy { OPENS_AFTER } else { CLOSES_AFTER };
        if changes {
            (self.busy, self.against) = (!self.busy, 0);
        }
        changes
    }

    pub(super) fn busy(&self) -> bool {
        self.busy
    }
}

pub(super) struct Door {
    pub(super) load: Load,
    memory: Memory,
    looked: Instant,
    written: Option<Instant>,
    report: Report,
    unwritable: bool,
}

impl Door {
    pub(super) fn new() -> Self {
        Self { load: Load::default(), memory: Memory::default(), looked: Instant::now(), written: None, report: Report::default(), unwritable: false }
    }
}

/// Once a second.
pub(super) fn tick(server: &mut Server) {
    let (Some(door), Some(accounts)) = (&mut server.door, &server.options.account_store) else { return };
    let now = Instant::now();
    let passed = now.duration_since(door.looked);
    if passed < Duration::from_secs(1) {
        return;
    }
    door.looked = now;
    let rested = std::mem::take(&mut server.pace.rested).as_secs_f64() / passed.as_secs_f64();
    if server.world.kept_places.values().any(|until| *until <= now) {
        server.world.kept_places.retain(|_, until| *until > now);
    }
    let playing = server.sessions.values().filter(|session| session.selected_character).count();
    if door.load.note(rested, playing) {
        event(json!({"event": if door.load.busy() { "server_busy" } else { "server_busy_over" }, "players": playing}));
    }
    let left = fs::read_to_string("/proc/self/cgroup").ok().and_then(|own| memory_left(Path::new("/sys/fs/cgroup"), &own));
    if let Some(left) = door.memory.news(left) {
        event(json!({"event": "memory", "left_percent": (left * 100.0).round(), "players": playing}));
    }
    if door.memory.note(left, playing) {
        event(json!({"event": if door.memory.short { "server_short_of_memory" } else { "server_has_memory_again" }, "players": playing}));
    }
    if door.memory.too_small() {
        event(json!({"event": "server_has_little_memory", "players": playing}));
    }
    let shared = osfr_tools::playing::shared();
    let report = Report {
        at: door.report.at,
        places: server.world.places,
        busy: door.load.busy() || door.memory.short,
        here: here(&server.world, &server.sessions),
        characters: if shared { server.world.active_sessions.keys().copied().collect() } else { BTreeSet::new() },
        holds: osfr_tools::playing::kept(),
    };
    if report == door.report && door.written.is_some_and(|at| now.duration_since(at) < REPORT_EVERY) {
        return;
    }
    door.report = Report { at: osfr_tools::client_areas::unix_now_ms() / 1_000, ..report };
    door.written = Some(now);
    let failed = door.report.write(accounts, osfr_tools::playing::number()).is_err();
    if failed && !door.unwritable {
        event(json!({"event": "places_file_failed"}));
    }
    door.unwritable = failed;
}

/// The accounts that take a place: who plays, but for staff, and who lost the line a moment ago.
fn here(world: &SharedWorld, sessions: &SessionMap) -> BTreeSet<u64> {
    let playing = sessions.values().filter(|session| session.selected_character && !session.staff).map(|session| session.account_guid);
    let now = Instant::now();
    playing.chain(world.kept_places.iter().filter(|(_, until)| **until > now).map(|(id, _)| *id)).collect()
}

/// The login server has judged by the same count and the same rule before it let the player go on; this is for whoever
/// took longer than their place was kept.
pub(super) fn refuse_full(world: &SharedWorld, sessions: &SessionMap, account: u64, staff: bool) -> Result<(), &'static str> {
    let nobody = std::net::Ipv4Addr::UNSPECIFIED.into(); // The address matters only for those on the way in.
    let report = Report { places: world.places, here: here(world, sessions), ..Report::default() };
    if staff || report.refuses(Some(account), nobody, &Coming::default()).is_none() { Ok(()) } else { Err("the server is full") }
}

/// Whoever leaves in the ordinary way, or was sent out, gives the place back at once. A new login that replaces a silent
/// session has not arrived yet, so the place waits for it.
pub(super) fn left(world: &mut SharedWorld, session: &Session, reason: &str) {
    let gone = ["client_disconnect", "moderation", "server_shutdown"].contains(&reason);
    if session.selected_character && !session.staff && !gone && world.places != usize::MAX {
        world.kept_places.insert(session.account_guid, Instant::now() + KEPT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review 23: an admin on a full server took the place that was kept for a player whose line broke.
    #[test]
    fn staff_on_a_full_server_take_nobodys_place() {
        use super::super::tests::test_support;
        let scratch = test_support::Scratch::new("door");
        let options = test_support::options(scratch.state());
        if !test_support::fixtures_present(&options) {
            eprintln!("door: no local gateway fixture");
            return;
        }
        let session = |id: u64, staff| {
            let peer: SocketAddr = format!("127.0.0.1:{}", 20_000 + id).parse().unwrap();
            let request = SessionRequest { id: id as u32, crc_length: 3, buffer_size: 512 };
            let mut session = Session::new(SessionId(id), peer, request, &options, CRC_SEED, None, None).unwrap();
            (session.account_guid, session.selected_character, session.staff) = (id, true, staff);
            (SessionKey { peer, connection_id: id as u32 }, session)
        };
        let (mut world, mut sessions) = (SharedWorld::new(), SessionMap::new());
        world.places = 2;
        sessions.extend([session(1, false), session(9, true)]);
        for reason in ["idle_timeout", "replaced_by_a_new_login"] {
            left(&mut world, &session(2, false).1, reason);
            assert_eq!(refuse_full(&world, &sessions, 2, false), Ok(()), "{reason}: the place is kept");
            assert!(refuse_full(&world, &sessions, 3, false).is_err(), "{reason}: for nobody else");
            world.kept_places.clear();
        }
        left(&mut world, &session(9, true).1, "idle_timeout");
        assert_eq!(here(&world, &sessions), [1].into(), "staff take no place, neither inside nor on the way back");
        assert_eq!(refuse_full(&world, &sessions, 3, false), Ok(()));
        sessions.extend([session(3, false)]);
        assert_eq!(refuse_full(&world, &sessions, 8, true), Ok(()), "staff come in on a full server");
    }

    #[test]
    fn a_service_short_of_memory_takes_nobody_new() {
        let root = std::env::temp_dir().join(format!("osfr-cgroup-{}", std::process::id()));
        let service = root.join("system.slice/realm.service");
        fs::create_dir_all(&service).unwrap();
        let used = |mb: u64, files: u64| {
            for (name, text) in [
                ("memory.max", "1000000000\n".into()),
                ("memory.current", format!("{}\n", (mb + files) * 1_000_000)),
                ("memory.stat", format!("anon 5\ninactive_file {}\nactive_file {}\n", files * 250_000, files * 750_000)),
            ] {
                fs::write(service.join(name), text).unwrap();
            }
            memory_left(&root, "0::/system.slice/realm.service\n")
        };
        assert!((used(950, 40).unwrap() - 0.05).abs() < 1e-9);
        fs::write(service.join("memory.max"), "max\n").unwrap();
        assert_eq!(memory_left(&root, "0::/system.slice/realm.service\n"), None, "no limit");
        let mut memory = Memory::default();
        let mut short = |left, players| {
            memory.note(left, players);
            memory.short
        };
        assert!(!short(None, 500) && !short(Some(0.12), 60) && short(Some(0.09), 70) && short(Some(0.12), 71));
        assert!(!short(Some(0.05), 60), "their memory is used again by the next ones");
        assert!(short(Some(0.05), 70) && !short(Some(0.2), 70));
        let mut small = Memory::default();
        assert!(!small.note(Some(0.02), 0) && small.too_small() && !small.too_small(), "one line for the host");
        assert!(!small.note(Some(0.02), FEW - 1), "a small computer turns nobody away with a few players");
        assert!(small.note(Some(0.02), FEW));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_door_closes_under_lasting_load_and_opens_when_there_is_room_again() {
        let mut load = Load::default();
        for _ in 0..60 {
            assert!(!load.note(0.0, FEW - 1), "a slow computer with few players stays open");
        }
        assert!((1..12).all(|second| !load.note(0.05, 8 * second)), "everybody comes back after a restart");
        for _ in 0..4 {
            assert!(!load.note(0.0, 100));
        }
        assert!(!load.note(0.3, 100), "one good second starts the count again");
        let closed: Vec<_> = (0..5).map(|_| load.note(0.05, 100)).collect();
        assert_eq!((closed, load.busy()), (vec![false, false, false, false, true], true));
        for _ in 0..60 {
            assert!(!load.note(0.12, 100), "a little room is not enough");
        }
        let opened: Vec<_> = (0..10).map(|_| load.note(0.2, 100)).collect();
        assert!(opened[9] && !opened[..9].contains(&true) && !load.busy());
    }
}
