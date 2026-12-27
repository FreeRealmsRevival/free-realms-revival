//! `run`: start the game server, then the login server, watch both, and stop both cleanly.
//!
//! Each server writes to its own file in `logs/`, not to a pipe, so it can go on saving if this
//! program is killed; the readable lines shown here are made from those files. Stopping closes the
//! servers' standard input (`osfr_tools::supervised`), which also happens by itself when this
//! program dies, so no server is ever left behind.
use super::admin::{self, player_name};
use super::api::Session;
use super::config::{Access, Config};
use super::doctor::{self, Level, SERVERS};
use super::files::{Running, World, fingerprint, hold_saves, random};
use super::mods;
use super::terms;
use super::system::{self, FINISHED, STOP, clean, write_private};
use osfr_tools::older_world::{Kept, keep};
use osfr_tools::places::Report;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime};

/// (R) A computer that always needs longer could never host. One that ends by itself is noticed at once.
const START_LIMIT: Duration = Duration::from_secs(10 * 60);
/// (R) Meanwhile the host reads this often that it still goes on.
const STILL_STARTING: Duration = Duration::from_secs(2 * 60);
/// Saving takes well under a second; a disk that is slow for this long is broken.
const STOP_LIMIT: Duration = Duration::from_secs(30);
/// (R) For a server that is not ready yet: nobody has played there, so nothing waits to be saved.
const STOP_LIMIT_STARTING: Duration = Duration::from_secs(5);
/// More crashes than this within the window end the run: something is really wrong.
const CRASHES: usize = 5;
const CRASH_WINDOW: Duration = Duration::from_secs(600);
/// (R) For a start that failed: six that take all their time, and the waits between them, have to fit.
const START_WINDOW: Duration = Duration::from_secs(7 * START_LIMIT.as_secs());
/// A log moves to `<name>.log.1` once it is this large.
const LOG_LIMIT: u64 = 32 * 1024 * 1024;
/// (R) See `end_silent`.
const SILENCE: Duration = Duration::from_secs(30);
/// (R) For a world that says that it waits for another one: that one is ended long before.
const WAITING_SILENCE: Duration = Duration::from_secs(150);
const PLAYERS_EVERY: Duration = Duration::from_secs(5);
/// (R) Meanwhile nobody hears a stop request or sees a crash, so a game server that hangs gets no more than this.
const PLAYERS_LIMIT: Duration = Duration::from_secs(2);

const GAME: usize = 0;
const LOGIN: usize = 1;

struct Server {
    name: &'static str,
    log: PathBuf,
    child: Option<Child>,
    /// How far the log has been read.
    read: u64,
    ready: bool,
    crashes: Vec<Instant>,
    /// It has crashed: when `watch` starts it again.
    again: Option<Instant>,
    /// It was started again and is not ready yet: since when.
    starting: Option<Instant>,
    /// When it was started, or when the host last read that it still starts.
    told: Instant,
    /// With several worlds: since when its report of who plays is old.
    silent: Option<Instant>,
    /// Not when it cannot write the report, as on a full disk.
    silence_counts: bool,
}

struct Supervisor<'a> {
    world: &'a World,
    config: &'a Config,
    /// The game server, the login server, and the game servers of world 2, 3... if there are any.
    servers: Vec<Server>,
    admin: Option<SocketAddr>,
    started: u64,
    restarts: usize,
    /// The mod folders for the game server, and the look packs for the login server.
    mods: (Vec<PathBuf>, Option<PathBuf>),
}

/// One line for the person at the terminal or `journalctl`, with the time in UTC.
pub fn say(text: &str) {
    println!("{}  {}", stamp(admin::now()), clean(text));
}

pub fn run(world: &World) -> Result<u8, String> {
    let config = world.load_config()?;
    if world.is_running() {
        return Err("This server is already running. See: freerealms-server status".into());
    }
    if !terms::may_start(world, &config)? {
        return Ok(0);
    }
    let problems: Vec<_> =
        doctor::examine(world, &config, false).into_iter().filter(|found| found.level == Level::Bad).collect();
    if !problems.is_empty() {
        let list: Vec<_> = problems.into_iter().map(|found| format!("\n  - {}", found.text)).collect();
        return Err(format!("The server cannot start yet:{}", list.concat()));
    }
    let _lock = world.lock_run()?;
    let mods = mods::prepare(world)?;
    for old in [world.stop_note(), world.session(), world.run().join("server.json")] {
        let _ = fs::remove_file(old);
    }
    world.clear_old_locks();
    keep_older_world(world)?;
    let identity = world.identity()?;
    world.secret("listing.key")?;
    world.ensure_accounts()?;
    world.renew_console()?;
    // The two servers share this secret; a new one for every run.
    write_private(&world.key("handoff.key"), &random::<32>()?)?;
    system::catch_stop();

    say(&format!("Starting {} (Free Realms Revival, unofficial fan project)", config.name));
    let mut supervisor = Supervisor {
        world,
        config: &config,
        servers: SERVERS.into_iter().chain((1..config.worlds).map(|_| SERVERS[GAME])).enumerate().map(|(which, name)| Server {
            name,
            log: world.logs().join(if which <= LOGIN { format!("{name}.log") } else { format!("{name}-{which}.log") }),
            child: None,
            read: 0,
            ready: false,
            crashes: Vec::new(),
            again: None,
            starting: None,
            told: Instant::now(),
            silent: None,
            silence_counts: true,
        }).collect(),
        admin: None,
        started: admin::now(),
        restarts: 0,
        mods,
    };
    let outcome = supervisor.serve(&identity);
    let clean_stop = supervisor.stop();
    for old in [world.stop_note(), world.session(), world.run().join("server.json"), world.key("handoff.key")] {
        let _ = fs::remove_file(old);
    }
    FINISHED.store(true, Ordering::Relaxed);
    outcome?;
    clean_stop?;
    say("Stopped. Everything is saved.");
    Ok(0)
}

/// A complete copy, as `backup` makes it, before this version changes a world of an older one. If the installer has just
/// made its backup, the two share their files.
pub fn keep_older_world(world: &World) -> Result<(), String> {
    let _saves = hold_saves(&world.data)?;
    if let Kept::In(copy) = keep(&world.state(), &world.backups(), "freerealms-from-", |to| world.copy_settings(to))? {
        say(&format!("An older version ran this world last. A copy of all of it, as it was, is kept in {}", copy.display()));
        say("To go back to that version, install it and use: freerealms-server restore with that folder. Never put single files back.");
    }
    Ok(())
}

impl Supervisor<'_> {
    fn serve(&mut self, identity: &[u8; 32]) -> Result<(), String> {
        // The first world alone brings an older world up to date; the login server comes last.
        for which in [GAME].into_iter().chain(LOGIN + 1..self.servers.len()).chain([LOGIN]) {
            self.start(which)?;
            if !self.wait_ready(which)? {
                return Ok(());
            }
        }
        self.note()?;
        let config = self.config;
        say(&match config.access {
            Access::Private => format!("Ready on this computer: {}", config.reach(1)),
            Access::Friends => format!("Ready for your network or VPN: {}", config.reach(1)),
            Access::Public => format!("Ready for the internet: {}", config.reach(1)),
        });
        say(&format!("Server fingerprint: {}", fingerprint(identity)));
        say("To invite someone: freerealms-server invite    To stop: Ctrl+C");
        self.watch()
    }

    fn watch(&mut self) -> Result<(), String> {
        let mut players = Players::default();
        let mut listed = self.whitelist_changed();
        while !self.asked_to_stop() {
            std::thread::sleep(Duration::from_millis(200));
            for which in 0..self.servers.len() {
                self.show(which);
                self.start_again(which)?;
                self.end_silent(which);
                let Some(child) = &mut self.servers[which].child else { continue };
                let Ok(Some(status)) = child.try_wait() else { continue };
                self.world.clear_locks_of(child.id());
                self.servers[which].child = None;
                self.show(which); // Its last words, before the next start passes them over.
                let how = if self.servers[which].starting.is_some() { "did not start" } else { "stopped by itself" };
                self.crashed(which, &format!("{how} ({status})"))?;
            }
            // osfr-login reads the list of invited names when it starts.
            if self.config.invited_only {
                let now = self.whitelist_changed();
                if now != listed {
                    listed = now;
                    say("The list of invited players changed.");
                    self.servers[LOGIN].ready = false; // One that hangs gets the short wait: nobody plays there.
                    if let Err(error) = self.end(LOGIN) {
                        say(&error);
                    }
                    // At the next turn, like one that has crashed, so that nobody else waits for it.
                    (self.servers[LOGIN].again, self.servers[LOGIN].starting) = (Some(Instant::now()), None);
                }
            }
            // Not one that hangs: each question would wait half a minute, and nobody would look after the other worlds.
            if let Some(address) = self.admin.filter(|_| self.servers[GAME].silent.is_none()) {
                players.look(self.world, address);
            }
        }
        say("Stopping. Saving every character ...");
        Ok(())
    }

    /// One of several worlds that hangs would keep its characters for ever: the others cannot let them in. (R) Its report
    /// is old after half a minute; after half a minute more it is ended, and started again like one that crashed. The
    /// others may only have waited for a lock that it had, so their half minute starts again.
    fn end_silent(&mut self, which: usize) {
        if self.servers.len() <= SERVERS.len() || which == LOGIN {
            return;
        }
        let report = Report::read_of(&self.world.accounts(), copy_number(which), admin::now());
        let waits = osfr_tools::playing::waits(&self.world.state(), copy_number(which));
        let limit = if waits { WAITING_SILENCE } else { SILENCE };
        let server = &mut self.servers[which];
        if report.is_some() || !server.ready || !server.silence_counts || server.child.is_none() {
            server.silent = None;
        } else if server.silent.get_or_insert_with(Instant::now).elapsed() > limit {
            say(&format!("The {} server does not answer any more and is ended.", plain(which)));
            if let Some(child) = &mut server.child {
                let _ = child.kill();
                let _ = child.wait();
            }
            // `watch` starts it again.
            server.ready = false;
            self.servers.iter_mut().for_each(|server| server.silent = None);
        }
    }

    fn asked_to_stop(&self) -> bool {
        STOP.load(Ordering::Relaxed) || self.world.stop_note().exists()
    }

    fn whitelist_changed(&self) -> Option<SystemTime> {
        fs::metadata(self.world.whitelist()).and_then(|file| file.modified()).ok()
    }

    fn note(&self) -> Result<(), String> {
        self.world.note_running(&Running {
            pid: std::process::id(),
            servers: [GAME, LOGIN].map(|which| self.servers[which].child.as_ref().map_or(0, Child::id)),
            admin: self.admin,
            started: self.started,
            restarts: self.restarts,
        })
    }

    /// Plan the next start of a crashed server, a little later each time, up to the limit. The others are looked after
    /// meanwhile, and one of them that crashes too does not wait for this one.
    fn crashed(&mut self, which: usize, how: &str) -> Result<(), String> {
        let name = plain(which);
        say(&format!("The {name} server {how}."));
        if which != LOGIN {
            // Or the login server sends players there for half a minute more.
            Report::remove(&self.world.accounts(), copy_number(which));
        }
        if which == GAME {
            // Nobody answers there now, and `status` can say why.
            self.admin = None;
            if let Err(error) = self.note() {
                say(&error);
            }
        }
        let server = &mut self.servers[which];
        let window = if server.starting.take().is_some() { START_WINDOW } else { CRASH_WINDOW };
        let count = count_crash(&mut server.crashes, Instant::now(), window);
        if count > CRASHES && which > LOGIN {
            say(&format!("It keeps stopping and stays off now. The other worlds go on. What it said last is in {}.", server.log.display()));
            return Ok(());
        }
        if count > CRASHES {
            return Err(format!(
                "The {name} server keeps stopping, so everything was stopped. What it said last is in {}. \
                 Try: freerealms-server doctor",
                server.log.display()
            ));
        }
        let wait = Duration::from_secs(1 << (count - 1));
        say(&format!("Starting it again in {} s ({count} of {CRASHES}).", wait.as_secs()));
        server.again = Some(Instant::now() + wait);
        self.restarts += 1;
        Ok(())
    }

    /// A crashed or ended server whose time has come, or one that was started again and is ready or takes too long.
    fn start_again(&mut self, which: usize) -> Result<(), String> {
        let server = &mut self.servers[which];
        if server.again.is_some_and(|at| at <= Instant::now()) {
            server.again = None;
            return match self.start(which) {
                Ok(()) => {
                    self.servers[which].starting = Some(Instant::now());
                    Ok(())
                }
                Err(error) => self.crashed(which, &format!("did not start: {error}")),
            };
        }
        let Some(since) = server.starting else { return Ok(()) };
        if server.ready {
            server.starting = None;
            return self.note();
        }
        if since.elapsed() > START_LIMIT
            && let Some(mut child) = server.child.take()
        {
            // Nobody plays there yet, and to ask it to stop could take half a minute more.
            self.kill(&mut child);
            return self.crashed(which, "took too long to start and was ended");
        }
        self.still_starting(which);
        Ok(())
    }

    fn still_starting(&mut self, which: usize) {
        let server = &mut self.servers[which];
        if server.told.elapsed() >= STILL_STARTING {
            server.told = Instant::now();
            say(&format!("The {} server is still starting. This can take a few minutes on a slow or busy computer.", plain(which)));
        }
    }

    fn start(&mut self, which: usize) -> Result<(), String> {
        let server = &mut self.servers[which];
        let failed = |error: std::io::Error| format!("Cannot start {}: {error}", server.name);
        roll(&server.log).map_err(failed)?;
        // Append mode: `roll` can empty the file while the server keeps writing to it.
        let log = File::options().create(true).append(true).open(&server.log).map_err(failed)?;
        server.read = log.metadata().map_err(failed)?.len();
        server.ready = false;
        server.told = Instant::now();
        server.silence_counts = true;
        let arguments = match which {
            LOGIN => login_arguments(self.world, self.config, &self.mods.0, self.mods.1.clone()),
            _ => gateway_arguments(self.world, self.config, &self.mods.0, copy_number(which)),
        };
        let mut command = Command::new(doctor::program(self.config, server.name)?);
        command
            .args(arguments)
            .current_dir(&self.world.data)
            .stdin(Stdio::piped())
            .stdout(log.try_clone().map_err(failed)?)
            .stderr(log);
        system::no_window(&mut command);
        server.child = Some(command.spawn().map_err(failed)?);
        if which == GAME {
            self.admin = None;
        }
        Ok(())
    }

    /// `Ok(false)`: a stop was asked for meanwhile.
    fn wait_ready(&mut self, which: usize) -> Result<bool, String> {
        let begun = Instant::now();
        loop {
            self.show(which);
            if self.servers[which].ready {
                return Ok(true);
            }
            if self.asked_to_stop() {
                return Ok(false);
            }
            // This one may be waiting for a lock that another world has and does not give back.
            (0..self.servers.len()).for_each(|other| self.end_silent(other));
            let ended = match &mut self.servers[which].child {
                Some(child) => child.try_wait().ok().flatten(),
                None => return Err(format!("The {} server is not running.", plain(which))),
            };
            if let Some(status) = ended {
                self.show(which);
                self.servers[which].child = None;
                return Err(format!(
                    "The {} server did not start ({status}). What it said is in {}.",
                    plain(which),
                    self.servers[which].log.display()
                ));
            }
            if begun.elapsed() > START_LIMIT {
                return Err(format!("The {} server took too long to start.", plain(which)));
            }
            self.still_starting(which);
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Read what a server wrote since the last time.
    fn show(&mut self, which: usize) {
        let server = &mut self.servers[which];
        let mut text = Vec::new();
        let size = File::open(&server.log).and_then(|mut log| {
            log.seek(SeekFrom::Start(server.read))?;
            log.by_ref().take(1024 * 1024).read_to_end(&mut text)?;
            Ok(log.metadata()?.len())
        });
        // Whole lines only; one longer than the limit is passed over.
        let whole = match text.iter().rposition(|b| *b == b'\n') {
            Some(end) => end + 1,
            None if text.len() >= 1024 * 1024 => text.len(),
            None => 0,
        };
        server.read += whole as u64;
        for line in String::from_utf8_lossy(&text[..whole]).lines() {
            let event: Value = serde_json::from_str(line).unwrap_or(Value::Null);
            match (which, event["event"].as_str()) {
                (GAME, Some("admin_listening")) => {
                    self.admin = event["address"]
                        .as_str()
                        .and_then(|text| text.parse::<SocketAddr>().ok())
                        .filter(|address| address.ip().is_loopback() && address.port() != 0);
                }
                (LOGIN, Some("auth_listening")) => server.ready = true,
                (LOGIN, _) => {}
                (_, Some("listening")) => server.ready = true,
                (_, Some("places_file_failed")) => server.silence_counts = false,
                _ => {}
            }
            if let Some(text) = readable(line, &event) {
                say(&format!("{}: {text}", plain(which)));
            }
        }
        if size.is_ok_and(|size| size > LOG_LIMIT && size == server.read) && roll(&server.log).is_ok() {
            server.read = 0;
        }
    }

    /// As of now, not of the last look at its log.
    fn is_ready(&mut self, which: usize) -> bool {
        self.show(which);
        self.servers[which].ready
    }

    /// The locks that it held would keep the next one out for a minute.
    fn kill(&self, child: &mut Child) {
        let _ = child.kill();
        let _ = child.wait();
        self.world.clear_locks_of(child.id());
    }

    /// Close a server's input and wait until it has saved and gone.
    fn end(&mut self, which: usize) -> Result<(), String> {
        let Some(mut child) = self.servers[which].child.take() else { return Ok(()) };
        drop(child.stdin.take());
        let begun = Instant::now();
        let result = loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break Ok(()),
                Ok(Some(status)) => {
                    break Err(format!(
                        "The {} server ended with an error ({status}). See {}.",
                        plain(which),
                        self.servers[which].log.display()
                    ));
                }
                _ if begun.elapsed() > STOP_LIMIT_STARTING && !self.is_ready(which) => {
                    self.kill(&mut child);
                    if !self.asked_to_stop() {
                        say(&format!("The {} server did not answer and was ended.", plain(which)));
                    }
                    break Ok(());
                }
                _ if begun.elapsed() > STOP_LIMIT => {
                    self.kill(&mut child);
                    break Err(format!("The {} server did not stop in time and was ended.", plain(which)));
                }
                _ => std::thread::sleep(Duration::from_millis(50)),
            }
        };
        self.show(which);
        result
    }

    /// Login first, so nobody enters while the game server saves.
    fn stop(&mut self) -> Result<(), String> {
        let mut ended = self.end(LOGIN);
        // All at once: each saves its own players.
        for server in &mut self.servers {
            drop(server.child.as_mut().and_then(|child| child.stdin.take()));
        }
        for which in [GAME].into_iter().chain(LOGIN + 1..self.servers.len()) {
            ended = self.end(which).and(ended);
        }
        ended
    }
}

impl Drop for Supervisor<'_> {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

/// This one included.
fn count_crash(crashes: &mut Vec<Instant>, now: Instant, window: Duration) -> usize {
    crashes.retain(|at| now.duration_since(*at) < window);
    crashes.push(now);
    crashes.len()
}

fn plain(which: usize) -> String {
    match which {
        GAME => "game".into(),
        LOGIN => "login".into(),
        _ => format!("world {}", copy_number(which)),
    }
}

/// Which copy of the world (`osfr_tools::playing`) a game server is.
fn copy_number(which: usize) -> u32 {
    if which == GAME { 1 } else { which as u32 }
}

/// Keep one older log. The servers hold the file open in append mode, so it is emptied in place.
fn roll(log: &std::path::Path) -> std::io::Result<()> {
    if fs::metadata(log).is_ok_and(|found| found.len() > LOG_LIMIT) {
        fs::copy(log, log.with_extension("log.1"))?;
        File::options().write(true).open(log)?.set_len(0)?;
    }
    Ok(())
}

fn gateway_arguments(world: &World, config: &Config, mods: &[PathBuf], copy: u32) -> Vec<String> {
    let path = |path: PathBuf| path.display().to_string();
    let mut arguments = vec![
        config.further_ports().nth(copy.wrapping_sub(2) as usize).map_or(config.listen(0), |port| SocketAddr::new(config.bind(), port)).to_string(),
        "--state".into(),
        path(world.state().join("character.json")),
        "--identity".into(),
        path(world.state().join("identity.json")),
        "--account-store".into(),
        path(world.accounts()),
        "--content".into(),
        path(world.content()),
        "--resources".into(),
        path(world.resources()),
        "--client-locale".into(),
        path(world.locale()),
        "--handoff-key-file".into(),
        path(world.key("handoff.key")),
        "--security-log".into(),
        path(world.logs().join(if copy == 1 { "security.jsonl".into() } else { format!("security-{copy}.jsonl") })),
        "--player-reports".into(),
        path(world.reports()),
        "--max-sessions".into(),
        config.max_players.to_string(),
        "--seconds".into(),
        "0".into(),
        "--stop-with-stdin".into(),
    ];
    if copy == 1 {
        // Any free port, on 127.0.0.1 only, whoever may join the game.
        arguments.extend(["--admin-port".into(), "0".into()]);
    }
    if config.worlds > 1 {
        arguments.extend(["--copy".into(), copy.to_string()]);
    }
    for folder in mods {
        arguments.extend(["--mod".into(), path(folder.clone())]);
    }
    arguments.extend(config.rules.arguments());
    if world.terrain().is_dir() {
        arguments.extend(["--terrain".into(), path(world.terrain())]);
    }
    network(config, &mut arguments);
    arguments
}

fn login_arguments(world: &World, config: &Config, mods: &[PathBuf], look_packs: Option<PathBuf>) -> Vec<String> {
    let path = |path: PathBuf| path.display().to_string();
    let game = match config.access {
        // Players outside get --advertise; this computer uses loopback.
        Access::Public => SocketAddr::from(([127, 0, 0, 1], config.ports[0])),
        _ => config.listen(0),
    };
    let mut arguments = vec![
        "--bind".into(),
        config.listen(1).to_string(),
        "--auth-bind".into(),
        config.listen(2).to_string(),
        "--gateway".into(),
        game.to_string(),
        "--resources".into(),
        path(world.resources()),
        "--state".into(),
        path(world.state().join("character.json")),
        "--identity".into(),
        path(world.state().join("identity.json")),
        "--account-store".into(),
        path(world.accounts()),
        "--key-file".into(),
        path(world.login_key()),
        "--handoff-key-file".into(),
        path(world.key("handoff.key")),
        "--server-id-file".into(),
        path(world.key("server.id")),
        // One more for this program's own console account.
        "--max-accounts".into(),
        (u32::from(config.max_accounts) + 1).to_string(),
        "--seconds".into(),
        "0".into(),
        "--stop-with-stdin".into(),
    ];
    for port in config.further_ports() {
        arguments.extend(["--copy-port".into(), port.to_string()]);
    }
    // An older osfr-login, in a folder of the host's own, does not know the option.
    if config.new_accounts_per_address != super::config::NEW_ACCOUNTS {
        arguments.extend(["--new-accounts-per-address".into(), config.new_accounts_per_address.to_string()]);
    }
    for folder in mods {
        arguments.extend(["--mod".into(), path(folder.clone())]);
    }
    if let Some(list) = look_packs {
        arguments.extend(["--mod-list".into(), path(list)]);
    }
    if config.invited_only {
        arguments.extend(["--enroll-handles".into(), path(world.whitelist())]);
    } else {
        arguments.push("--open-enrollment".into());
    }
    if config.access == Access::Public {
        arguments.extend([
            "--advertise".into(),
            config.reach(0).to_string(),
            "--listing-key-file".into(),
            path(world.key("listing.key")),
        ]);
        if config.listed {
            arguments.push("--listed".into());
        }
    }
    network(config, &mut arguments);
    arguments
}

/// Both servers refuse anything but loopback without one of these.
fn network(config: &Config, arguments: &mut Vec<String>) {
    match config.access {
        Access::Private => {}
        Access::Friends => arguments.push("--allow-lan".into()),
        Access::Public => arguments.push("--allow-public".into()),
    }
}

/// A server's log line in plain words, or `None` for the many that only matter to a developer.
fn readable(line: &str, event: &Value) -> Option<String> {
    let Some(name) = event["event"].as_str() else {
        // Not an event: an error message, or a line that a crash cut short.
        return Some(clean(line)).filter(|line| !line.is_empty() && !line.starts_with('{'));
    };
    let reason = event["reason"].as_str().map(|why| format!(" ({})", clean(why))).unwrap_or_default();
    match name {
        "account_enrolled" => Some(format!("a new account was made (number {})", event["account_id"])),
        "new_account_held" if event["listed"] == true => Some(
            "a new player has to wait: too many names that are not on your list came from their internet connection".into(),
        ),
        "new_account_held" => Some(
            "a new player has to wait: too many new accounts from their internet connection (new_accounts_per_address in server.conf)".into(),
        ),
        "server_busy" => Some(format!(
            "this computer cannot keep up with {} players: new ones are turned away until it can. Set max_players lower, or use a faster computer", event["players"]
        )),
        "server_short_of_memory" => Some(format!(
            "the memory is nearly used up with {} players: new ones are turned away until there is room. Set max_players lower, or use a computer with more memory", event["players"]
        )),
        "server_has_little_memory" => Some(format!(
            "this computer has almost no memory left with only {} players. Use one with at least 2 GB, or the system may stop the server", event["players"]
        )),
        "server_has_memory_again" => Some("there is memory for new players again".into()),
        "server_busy_over" => Some(format!("the load is ordinary again ({} players): new ones can join", event["players"])),
        "login_turned_away" if event["busy"] == true => Some("a player was turned away at the login: too much load".into()),
        "login_turned_away" if event["accounts"].is_u64() => Some(format!(
            "a new player was turned away at the login: there are {} accounts, and no more are allowed (max_accounts in server.conf)", event["accounts"]
        )),
        "login_turned_away" => Some(format!("a player was turned away at the login: all {} places are taken (max_players in server.conf)", event["places"])),
        "admission_refused" => Some(format!("turned away {} connection attempts{reason}", event["count"])),
        "card_unavailable" => Some(format!(
            "card games and High Scores are off because Windows or another program is using TCP port {}. They start by themselves once it's free",
            event["port"].as_u64().unwrap_or(17782)
        )),
        "card_listening" => Some("card games and High Scores are on".into()),
        "player_reports_numbers_unchecked" => Some(format!(
            "the account numbers in the player reports could not be checked{reason}: after an old backup, look at the characters before you ban by number"
        )),
        "claim_journal_unreadable" => Some(format!(
            "nobody can join: a gift, letter or code that was cut short cannot be finished, because its file cannot be used{reason}. \
             Stop the server, move this file to another place and start again. At worst, what was being handed out at that moment is lost"
        )),
        "trade_recovery_pending" => Some("a trade that was cut short waits to be repaired".into()),
        "trade_journal_recovered" => Some("a trade that was cut short was repaired".into()),
        "character_save_failed" => Some(format!(
            "the latest changes of {} could not be saved, so their session ended ({})",
            event["character"].as_str().map_or_else(|| format!("character {}", event["guid"]), clean),
            clean(event["cause"].as_str().unwrap_or("unknown cause"))
        )),
        "field_player_removed" => Some(format!(
            "{} was sent out, because something of theirs broke the shared area {}{reason}",
            event["character"].as_str().map_or_else(|| format!("character {}", event["guid"]), clean),
            event["instance"]
        )),
        // `character_save_failed` already told this one, with the name and the cause.
        "session_end_fault" if event["stage"] == "save" => None,
        "session_ended" | "message_refused" | "auth_refused" => None,
        name if ["fault", "fail", "unavailable"].iter().any(|word| name.contains(word)) => {
            Some(format!("{}{reason}", clean(name).replace('_', " ")))
        }
        _ => None,
    }
}

/// Who came and went, asked from the game server every few seconds.
#[derive(Default)]
struct Players {
    session: Option<(SocketAddr, Session)>,
    online: BTreeMap<u64, String>,
    next: Option<Instant>,
}

impl Players {
    fn look(&mut self, world: &World, address: SocketAddr) {
        if self.next.is_some_and(|next| Instant::now() < next) {
            return;
        }
        self.next = Some(Instant::now() + PLAYERS_EVERY);
        let until = Some(Instant::now() + PLAYERS_LIMIT);
        if self.session.as_ref().is_none_or(|(at, _)| *at != address) {
            self.session = Session::open_until(world, address, until).ok().map(|session| (address, session));
        }
        let Some((_, session)) = &mut self.session else { return };
        session.until = until;
        let Ok(rows) = session.get("/players/online") else {
            self.session = None;
            return;
        };
        let now: BTreeMap<u64, String> = rows
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| Some((row["character_id"].as_u64()?, player_name(row))))
            .collect();
        for (_, name) in now.iter().filter(|(id, _)| !self.online.contains_key(id)) {
            say(&format!("{name} joined ({} playing)", now.len()));
        }
        for (_, name) in self.online.iter().filter(|(id, _)| !now.contains_key(id)) {
            say(&format!("{name} left ({} playing)", now.len()));
        }
        self.online = now;
    }
}

/// `2026-12-21 18:20:11`, UTC (days to a date after Howard Hinnant's `civil_from_days`).
pub fn stamp(unix: u64) -> String {
    let (days, second) = (unix / 86_400 + 719_468, unix % 86_400);
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let date = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{date:02} {:02}:{:02}:{:02}", second / 3600, second / 60 % 60, second % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_server_that_hangs_at_every_start_is_given_up() {
        let (mut now, mut hangs, mut runs) = (Instant::now(), Vec::new(), Vec::new());
        for count in 1..=CRASHES + 1 {
            assert_eq!(count_crash(&mut hangs, now, START_WINDOW), count);
            assert_eq!(count_crash(&mut runs, now, CRASH_WINDOW), 1, "one that ran so long between its crashes goes on");
            now += START_LIMIT + Duration::from_secs(1 << (count - 1));
        }
    }

    #[test]
    fn dates() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00");
        assert_eq!(stamp(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(stamp(1_798_761_599), "2026-12-31 23:59:59");
        assert_eq!(stamp(1_798_761_600), "2027-01-01 00:00:00");
    }

    #[test]
    fn only_a_public_server_listens_to_everyone() {
        let world = World { data: std::env::temp_dir().join("freerealms-never-made") };
        for (text, listen, flag) in [
            ("", "127.0.0.1", None),
            ("access = friends\naddress = 10.0.0.5", "10.0.0.5", Some("--allow-lan")),
            ("access = public\naddress = 8.8.4.4", "0.0.0.0", Some("--allow-public")),
        ] {
            let config = Config::parse(text).unwrap();
            for arguments in [gateway_arguments(&world, &config, &[], 1), login_arguments(&world, &config, &[], None)] {
                assert!(arguments.iter().any(|a| a.starts_with(listen)), "{arguments:?}");
                let flags: Vec<_> = arguments.iter().filter(|a| a.starts_with("--allow")).map(String::as_str).collect();
                assert_eq!(flags, flag.into_iter().collect::<Vec<_>>());
                // The admin service never follows the game's address, and no secret is an argument.
                assert!(!arguments.iter().any(|a| a == "--admin-bind" || a == "--ticket"));
                assert_eq!(arguments.iter().any(|a| a == "0.0.0.0:20041"), flag == Some("--allow-public") && arguments[0].contains("20041"));
            }
        }
    }

    #[test]
    fn only_changed_rules_reach_the_game_server() {
        let world = World { data: std::env::temp_dir().join("freerealms-rules-none") };
        let accounts = |text: &str| login_arguments(&world, &Config::parse(text).unwrap(), &[], None).join(" ");
        assert!(!accounts("").contains("--new-accounts-per-address"));
        assert!(accounts("new_accounts_per_address = 12").contains("--new-accounts-per-address 12"));
        assert!(accounts("access = public\naddress = 8.8.4.4\nlisted = yes").contains("--listed"));
        for quiet in ["access = public\naddress = 8.8.4.4", "listed = yes"] {
            assert!(!accounts(quiet).contains("--listed"), "{quiet}");
        }
        let usual = gateway_arguments(&world, &Config::default(), &[], 1);
        assert!(!usual.iter().any(|a| osfr_tools::server_rules::FLAGS.contains(&a.as_str())));
        let config = Config::parse("cheats = on\nstarting_coins = 500\nxp_rate = 200").unwrap();
        let text = gateway_arguments(&world, &config, &[], 1).join(" ");
        assert!(text.contains("--cheats on --starting-coins 500 --xp-rate 200"), "{text}");
    }

    #[test]
    fn log_lines_become_plain_words_without_escape_codes() {
        let line = |event: Value| readable(&event.to_string(), &event);
        assert_eq!(line(json!({"event": "packet"})), None);
        let unsaved = line(json!({"event": "character_save_failed", "guid": 7, "character": "Bob Oak", "cause": "the disk is full"}));
        assert_eq!(unsaved.unwrap(), "the latest changes of Bob Oak could not be saved, so their session ended (the disk is full)");
        let removed = line(json!({"event": "field_player_removed", "guid": 7, "character": null, "instance": 0, "reason": "internal_error"}));
        assert_eq!(removed.unwrap(), "character 7 was sent out, because something of theirs broke the shared area 0 (internal_error)");
        assert_eq!(line(json!({"event": "account_enrolled", "account_id": 3, "peer": "203.0.113.9"})).unwrap(), "a new account was made (number 3)");
        let cards = line(json!({"event": "card_unavailable", "port": 17782, "reason": "in use"})).unwrap();
        assert!(cards.contains("card games and High Scores are off") && cards.contains("TCP port 17782"), "{cards}");
        let held = line(json!({"event": "new_account_held", "listed": false}));
        assert_eq!(held.unwrap(), "a new player has to wait: too many new accounts from their internet connection (new_accounts_per_address in server.conf)");
        let hostile = line(json!({"event": "arena_faulted", "reason": "\u{1b}[31mBob\n"})).unwrap();
        assert_eq!(hostile, "arena faulted ([31mBob)");
        assert_eq!(readable("osfr-gateway: \u{7}bad", &Value::Null).unwrap(), "osfr-gateway: bad");
        assert_eq!(readable("{\"event\":\"cut sho", &Value::Null), None);
    }
}
