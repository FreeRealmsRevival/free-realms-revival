//! Many `osfr-bot` players in one process, to find out how many a server holds. Use it on your own
//! server only: it refuses any gateway that is not on this computer.
//!
//! `osfr-swarm --make-store ACCOUNTS.json --count N --plan PLAN.json` writes N throwaway accounts,
//! each with one character that stands where the plan puts it. With `--saves FOLDER --content DATA`
//! each also gets a save, and those with a `target` are on a job that can fight. `--diary FILE` keeps
//! what each player was told and where it went, for `scripts/stress/kill.py`.
//! `osfr-swarm --gateway 127.0.0.1:PORT --account-store ACCOUNTS.json --handoff-key-file KEY
//! --count N --plan PLAN.json [--first 0] [--join-per-second 8] [--seconds 90]` plays them and prints one JSON
//! line with what they felt. `scripts/stress/scale.py` drives both.
//!
//! With `--broker ADDRESS --login ADDRESS --login-key FILE` (after `--make-store ... --keys yes`) each bot comes in as a
//! launcher and its game do: asks, proves its key, starts the game, picks its character and only then joins. Whoever
//! is refused tries again after five seconds, as a person would, for 15 minutes or `--give-up SECONDS`. It joins the
//! game server that the login server names. `--hurry 10`: starts the game and chooses ten times as fast. `--patience 5`: waits
//! so many seconds for an answer of the game server, not 30.
//!
//! The plan is a list of `{"at":[x,y,z],"radius":m,"target":guid or 0}`; bot n takes row n modulo
//! its length. A bot walks two thirds of the time and reports its pose ten times a second while it
//! does (R: the phone's rate), says something about once a minute, and with a `target` it hits that
//! enemy and asks for its free revive when it falls. With `"tours":[ids]` it travels by the Atlas to those places in
//! turn, and with `"battle":marker,"enemies":[guids]` it opens the battle at that marker, fights for a while and
//! leaves; a bot with both does one after the other.
#[allow(dead_code)]
#[path = "osfr-bot.rs"]
mod bot;

use bot::{Bot, BotConfig, NativeLogin, ability_request, auth_challenge, auth_prove, move_request, wrap};
use ed25519_dalek::SigningKey;
use osfr_tools::{
    account::{AccountFlags, SlotPolicy},
    account_store::AccountStore,
    character_store::{CharacterState, replace_bytes},
    chat, game_store::{self, Snapshot}, gameplay::Gameplay, login,
    places::{Closed, Coming, Report},
    player_radial::TRADE_ENTRY_ID,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    error::Error,
    path::Path,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        mpsc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const VERSION: &str = "1.910.1.530630";
const FIRST_GUID: u64 = 1001;
const POSE_EVERY: Duration = Duration::from_millis(100);
const PING_EVERY: Duration = Duration::from_secs(1);
/// A ping is sent once, so one whose datagram was dropped is given up and counted.
const PING_LOST: Duration = Duration::from_secs(10);
const HIT_EVERY: Duration = Duration::from_millis(1200);
const CHAT_EVERY: Duration = Duration::from_secs(60);
/// (R) A run of the game; the server's speed check allows far more.
const SPEED: f32 = 7.0;
/// How long an errand waits for the server.
const ANSWERS: Duration = Duration::from_secs(10);
/// Threads that log bots in, and threads that play the ones that are in.
const DOORS: usize = 24;
const PLAYERS: usize = 4;

#[derive(Clone, serde::Deserialize)]
struct Place {
    at: [f32; 3],
    radius: f32,
    #[serde(default)]
    target: u64,
    /// This many coins to begin with, and trades with the row before or after it (rows 0 and 1, 2 and 3...).
    #[serde(default)]
    coins: u32,
    /// Points of `travel.json`.
    #[serde(default)]
    tours: Vec<i32>,
    /// The marker of a battle of its own, where the bot stands at first, and whom it meets there.
    #[serde(default)]
    battle: u64,
    #[serde(default)]
    enemies: Vec<u64>,
    /// Where the first of them stands.
    #[serde(default)]
    enemy_at: [f32; 3],
}

/// What a bot with tours or a battle is doing, and until when it waits for the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Errand {
    Rest,
    Travel,
    /// Has pressed X at the marker.
    Card,
    Go,
    Fight,
    Leave,
}

/// Letters only, as a character's name must be.
fn letters(mut n: usize) -> String {
    let mut out = String::from("Bot");
    for _ in 0..4 {
        out.push(char::from(b'a' + (n % 26) as u8));
        n /= 26;
    }
    out
}

/// (R) Any job with a basic attack would do; new characters start on one without.
const BRAWLER: i32 = 43;

/// (R) From PLAY to the character screen, and how long a player looks at the characters; up to twice as long each.
const GAME_STARTS: Duration = Duration::from_secs(8);
const CHOOSES: Duration = Duration::from_secs(10);
const TRY_AGAIN: Duration = Duration::from_secs(5);

/// Throwaway: anybody can work it out.
fn key_of(n: usize) -> SigningKey {
    SigningKey::from_bytes(&osfr_tools::login_auth::login_handle_hash(&format!("key-{n:05}")).unwrap_or_default())
}

struct FrontDoor {
    broker: std::net::SocketAddr,
    login: std::net::SocketAddr,
    transport_key: Vec<u8>,
    give_up: Duration,
    hurry: f32,
}

impl FrontDoor {
    /// The way in through the real login server. The gateway and the ticket, and why it had to try again.
    fn enter(&self, n: usize, random: &mut Random, refused: &mut BTreeMap<String, usize>) -> Result<bot::Handoff, String> {
        let handle = format!("swarm{n:05}");
        let began = Instant::now();
        loop {
            let try_once = |random: &mut Random| {
                // The launcher first asks whether a shared ID is wanted.
                bot::auth_exchange(self.broker, "question", b"AUTH2\x06\0\0\0\0")?;
                let challenge = auth_challenge(self.broker, &handle).map_err(|why| format!("challenge: {why}"))?;
                let token = auth_prove(self.broker, &challenge, &handle, &key_of(n)).map_err(|why| format!("proof: {why}"))?;
                std::thread::sleep(GAME_STARTS.mul_f32((1.0 + random.next()) / self.hurry));
                let id = 0x4000_0000 + n as u32;
                let mut game = NativeLogin::open(self.login, &self.transport_key, token, id, true)
                    .map_err(|why| format!("character screen: {why}"))?;
                let own = game.characters()?.into_iter().find(|row| row.status == 1).ok_or("no character")?;
                std::thread::sleep(CHOOSES.mul_f32((1.0 + random.next()) / self.hurry));
                game.select(own.guid, own.server)
            };
            match try_once(random) {
                Ok(handoff) => return Ok(handoff),
                Err(why) if began.elapsed() > self.give_up => return Err(why),
                Err(why) => *refused.entry(why).or_default() += 1,
            }
            std::thread::sleep(TRY_AGAIN);
        }
    }
}

/// A save for each bot, as after the first visit. Those that fight are on a job that can.
fn make_saves(folder: &Path, content: &Path, count: usize, plan: &[Place]) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(folder)?;
    let fresh = Gameplay::load(content, None)?;
    for n in 0..count {
        let place = &plan[n % plan.len()];
        let guid = FIRST_GUID + n as u64;
        let character = CharacterState { guid, zone_id: 0, position: place.at, rotation: [0.0, 0.0, 1.0] };
        let mut game = fresh.clone();
        game.initialize_world(&character, 0)?;
        let mut state = game.state();
        let jobs = state.profiles.as_mut().ok_or("the content has no jobs")?;
        if !place.tours.is_empty() {
            state.warpstones.get_or_insert_default().attuned.extend(&place.tours);
        }
        if place.target != 0 || place.battle != 0 {
            // The class change is the client's own message, so that the job's first outfit is put on.
            jobs.unlocked.extend([BRAWLER]);
            game = Gameplay::load(content, Some(state))?;
            game.initialize_world(&character, 0)?;
            game.handle(&[&[26, 0, 13, 0][..], &BRAWLER.to_le_bytes()].concat(), guid, place.at, 0)?;
            state = game.state();
        }
        state.inventory.coins += place.coins;
        let snapshot = Snapshot { character, gameplay: Some(state), pets: None };
        game_store::save(&folder.join(format!("{guid}.json")), &snapshot)?;
    }
    Ok(())
}

fn make_store(path: &Path, count: usize, plan: &[Place], keys: bool) -> Result<(), Box<dyn Error>> {
    let mut store = AccountStore::new();
    for n in 0..count {
        let hash = osfr_tools::login_auth::login_handle_hash(&format!("swarm{n:05}"))?;
        let id = store.create_account(hash, AccountFlags::default(), SlotPolicy { max_characters: 1 })?;
        if keys {
            store.add_public_key(id, &key_of(n).verifying_key().to_bytes())?;
        }
    }
    store.save(path)?;
    // Characters are made by the login server only, so they are added to the file.
    let mut file: Value = serde_json::from_slice(&std::fs::read(path)?)?;
    for n in 0..count {
        let (guid, first) = (FIRST_GUID + n as u64, letters(n));
        let place = &plan[n % plan.len()];
        file["store"]["accounts"][(n + 1).to_string()]["character_guids"] = json!([guid]);
        file["store"]["characters"][guid.to_string()] = json!({
            "guid": guid, "owner_account_id": n + 1,
            "identity": {
                "guid": 1, "first_name": first, "last_name": "Test", "model": 1, "head": "head.adr",
                "hair": "hair.adr", "model_customization": "beard.adr", "face_paint": "none",
                "skin_tone": "skin.adr", "eye_color": 1, "hair_color": 1, "gender": 1,
                "creation": {"first_name": first, "last_name": "Test", "temporary_first_name": first,
                    "temporary_last_name": "Test", "choices": vec![0; 21]},
                "attachments": [],
            },
            "world_state": {"guid": guid, "zone_id": 0, "position": place.at, "rotation": [0.0, 0.0, 1.0]},
        });
    }
    file["store"]["next_character_guid"] = json!(FIRST_GUID + count as u64);
    replace_bytes(path, &serde_json::to_vec(&file)?)?;
    AccountStore::load(path)?;
    Ok(())
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

struct Player {
    bot: Bot,
    guid: u64,
    place: Place,
    at: [f32; 3],
    goal: [f32; 3],
    rest_until: Instant,
    pose: Instant,
    ping: Instant,
    /// The KeepAlive that is not answered yet, and `Bot::answers` before it.
    waiting: Option<(Instant, u64)>,
    hit: Instant,
    talk: Instant,
    /// Words that were said and not heard back yet.
    said: Option<(Instant, String)>,
    random: Random,
    trade: Trade,
    errand: Errand,
    errand_until: Instant,
    /// Errands begun, and the number and instance of the battle.
    errands: usize,
    run: [u8; 8],
    /// A new area loads until then.
    loads: Option<Instant>,
    /// The coins the server last told of (38/19).
    told_coins: Option<u32>,
    /// Unix milliseconds and place of the last poses sent, for `--diary`.
    path: VecDeque<(u64, [f32; 3])>,
}

/// One trade after the other with the same partner: each offers a few coins, both lock and accept.
struct Trade {
    due: Instant,
    session: u32,
    counter: u32,
    offers: u8,
    accept: Option<Instant>,
}

/// What everybody felt while it counted.
#[derive(Default)]
struct Felt {
    ping_us: Vec<u32>,
    chat_us: Vec<u32>,
    pings_lost: usize,
    /// Messages by family and first two bytes of their body.
    families: BTreeMap<[u8; 4], u64>,
    lost: BTreeMap<String, usize>,
    knockouts: usize,
    errands: BTreeMap<String, usize>,
    messages: u64,
    diaries: Vec<Value>,
}

impl Player {
    fn new(bot: Bot, n: usize, place: Place) -> Self {
        let (now, mut random) = (Instant::now(), Random(0x9E37_79B9_7F4A_7C15 ^ (n as u64 + 1)));
        for _ in 0..8 {
            random.next();
        }
        // Not all at once: each starts somewhere in its own round.
        let mut later = |every: Duration| now + every.mul_f32(random.next());
        let (ping, hit, talk) = (later(PING_EVERY), later(HIT_EVERY), later(CHAT_EVERY));
        Self {
            bot, guid: FIRST_GUID + n as u64, at: place.at, goal: place.at, place, rest_until: now,
            pose: now, ping, waiting: None, hit, talk, said: None, random,
            trade: Trade { due: now + Duration::from_secs(2), session: 0, counter: 0, offers: 0, accept: None },
            told_coins: None, path: VecDeque::new(),
            errand: Errand::Rest, errand_until: now + Duration::from_secs(3 + n as u64 % 8), errands: 0,
            run: [0; 8], loads: None,
        }
    }

    fn play(&mut self, counts: bool, felt: &mut Felt) -> Result<bool, String> {
        let mut busy = self.bot.turn()?;
        let now = Instant::now();
        for message in self.bot.take_messages() {
            felt.messages += u64::from(counts);
            if counts && let &[a, b, mut c, mut d, ..] = &message[..] {
                if a == 125 {
                    (c, d) = (0, 0); // a position has a guid here, not a kind
                }
                *felt.families.entry([a, b, c, d]).or_default() += 1;
            }
            if let Some((at, words)) = &self.said
                && message.starts_with(&[15, 0])
                && message.windows(words.len()).any(|part| part == words.as_bytes())
            {
                if counts {
                    felt.chat_us.push(at.elapsed().as_micros() as u32);
                }
                self.said = None;
            }
            // Enemies walk about: go where the target is, as a player would.
            if message.starts_with(&[125, 0])
                && let Some((guid, at)) = message.get(2..10).zip(message.get(10..22))
                && guid == self.place.target.to_le_bytes()
            {
                for axis in 0..3 {
                    self.place.at[axis] = f32::from_le_bytes([at[4 * axis], at[4 * axis + 1], at[4 * axis + 2], at[4 * axis + 3]]);
                }
                self.at[1] = self.place.at[1];
                (self.goal, self.rest_until) = (self.place.at, now);
            }
            if message.starts_with(&[38, 0, 19, 0]) && let Some(coins) = word(&message, 4) {
                self.told_coins = Some(coins);
            }
            if message.starts_with(&[41, 0, 114, 0]) && self.errand == Errand::Card && let Some(card) = message.get(4..12) {
                self.run.copy_from_slice(card);
                self.bot.send_message(&wrap(&[&[41, 0, 108, 0][..], card, &[0; 8]].concat()), "go")?;
                (self.errand, self.errand_until) = (Errand::Go, now + ANSWERS);
            }
            // The arena may have another instance than the card had.
            if message.starts_with(&[41, 0]) && self.errand == Errand::Fight && message.get(4..8) == Some(&self.run[..4]) {
                self.run[4..].copy_from_slice(message.get(8..12).ok_or("short battle message")?);
            }
            if message.starts_with(&[31, 0]) {
                let name = word(&message, 2).unwrap_or(0) as usize;
                self.arrived(message.get(10usize.saturating_add(name)..), now, felt);
                self.loads = Some(now + Duration::from_millis(1500));
                self.bot.send_message(&wrap(&13u16.to_le_bytes()), "ready")?;
            }
            // A journey by the Atlas within the overworld loads nothing.
            if message.starts_with(&[38, 0, 12, 0]) {
                self.arrived(message.get(4..), now, felt);
            }
            if message.starts_with(&[59, 0]) {
                self.traded(&message, now)?;
            }
            if message.starts_with(&[41, 0, 125, 0]) {
                felt.knockouts += usize::from(counts);
                let mut revive = vec![41, 0, 122, 0];
                revive.extend([0; 9]);
                self.bot.send_message(&wrap(&revive), "revive")?;
            }
        }
        if let Some((sent, before)) = self.waiting
            && self.bot.answers > before
        {
            if counts {
                felt.ping_us.push(sent.elapsed().as_micros() as u32);
            }
            self.waiting = None;
        }
        if self.waiting.is_some_and(|(sent, _)| sent.elapsed() > PING_LOST) {
            felt.pings_lost += usize::from(counts);
            self.waiting = None;
        }
        if self.waiting.is_none() && now >= self.ping {
            self.waiting = Some((now, self.bot.answers));
            self.ping = now + PING_EVERY;
            self.bot.keep_alive()?;
            busy = true;
        }
        if let Some(at) = self.loads {
            if now < at {
                return Ok(busy);
            }
            self.loads = None;
            self.bot.send_message(&wrap(&10u16.to_le_bytes()), "loaded")?;
        }
        if now >= self.errand_until && (self.place.battle != 0 || !self.place.tours.is_empty()) {
            self.next_errand(now, felt)?;
        }
        if now >= self.pose && now >= self.rest_until {
            self.pose = now + POSE_EVERY;
            let step = SPEED * POSE_EVERY.as_secs_f32();
            let way = [self.goal[0] - self.at[0], self.goal[2] - self.at[2]];
            let far = way[0].hypot(way[1]);
            if far <= step {
                // Walk about 6 s, rest about 3.
                self.rest_until = now + Duration::from_secs_f32(6.0 * self.random.next());
                for axis in [0, 2] {
                    self.goal[axis] = self.place.at[axis] + (self.random.next() * 2.0 - 1.0) * self.place.radius;
                }
            } else {
                let heading = [way[0] / far, 0.0, way[1] / far];
                for axis in [0, 2] {
                    self.at[axis] += heading[axis] * step;
                }
                self.bot.send_message(&wrap(&move_request(self.guid, self.at, heading)), "move")?;
                let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
                self.path.push_back((since.as_millis() as u64, self.at));
                if self.path.len() > 600 {
                    self.path.pop_front();
                }
            }
            busy = true;
        }
        if self.place.target != 0 && now >= self.hit {
            self.hit = now + HIT_EVERY;
            self.bot.send_message(&wrap(&ability_request(0, self.place.target)), "hit")?;
        }
        if self.place.coins > 0 {
            self.trade_on(now)?;
        }
        if now >= self.talk {
            self.talk = now + CHAT_EVERY;
            let words = format!("hello from {} at {}", letters(self.guid as usize), self.random.next());
            self.bot.send_message(&wrap(&chat::local_request(&words)), "chat")?;
            self.said = Some((now, words));
        }
        Ok(busy)
    }

    fn next_errand(&mut self, now: Instant, felt: &mut Felt) -> Result<(), String> {
        let mut note = |what: String| *felt.errands.entry(what).or_default() += 1;
        let request = match self.errand {
            Errand::Rest => {
                let stop = self.errands % (self.place.tours.len() + usize::from(self.place.battle != 0));
                self.errands += 1;
                if let Some(to) = self.place.tours.get(stop.wrapping_sub(usize::from(self.place.battle != 0))) {
                    self.errand = Errand::Travel;
                    [&[90, 0][..], &to.to_le_bytes()].concat()
                } else {
                    self.errand = Errand::Card;
                    [&[26, 0, 8, 0][..], &self.place.battle.to_le_bytes(), &[0]].concat()
                }
            }
            Errand::Fight => {
                self.errand = Errand::Leave;
                [&[41, 0, 109, 0, 0, 0, 0, 0][..], &self.run[4..]].concat()
            }
            stuck => {
                note(format!("no answer: {stuck:?}"));
                self.errand = Errand::Rest;
                // After a victory the results are closed.
                if stuck == Errand::Leave { vec![26, 0, 42, 0] } else { return Ok(()) }
            }
        };
        self.errand_until = now + ANSWERS;
        self.bot.send_message(&wrap(&request), "errand")
    }

    /// The server puts the bot at another place, and it goes on there.
    fn arrived(&mut self, place: Option<&[u8]>, now: Instant, felt: &mut Felt) {
        let axis = |n: usize| word(place?, 4 * n).map(f32::from_bits);
        if let (Some(x), Some(y), Some(z)) = (axis(0), axis(1), axis(2)) {
            self.at = [x, y, z];
            (self.goal, self.place.at) = (self.at, self.at);
        }
        *felt.errands.entry(format!("arrived after {:?}", self.errand)).or_default() += 1;
        let fights = self.errand == Errand::Go;
        self.place.target = if fights { self.place.enemies.first().copied().unwrap_or(0) } else { 0 };
        if fights {
            self.place.at = self.place.enemy_at;
        }
        self.errand = if fights { Errand::Fight } else { Errand::Rest };
        self.errand_until = now + Duration::from_secs(if fights { 20 } else { 8 });
        self.said = None;
    }

    fn partner(&self) -> u64 {
        FIRST_GUID + ((self.guid - FIRST_GUID) ^ 1)
    }

    /// A trade message of the server (`trade.rs` has the layouts).
    fn traded(&mut self, message: &[u8], now: Instant) -> Result<(), String> {
        let trade = &mut self.trade;
        // The invite and the start end with the session's id, the others begin with it.
        let last = message.len().saturating_sub(4);
        match message.get(2) {
            Some(2) => {
                let answer = trade_request(3, word(message, last).unwrap_or(0), &[1]);
                self.bot.send_message(&wrap(&answer), "trade")?;
            }
            Some(4) => {
                trade.session = word(message, last).unwrap_or(0);
                (trade.offers, trade.accept) = (0, None);
                let coins = 1 + (self.random.next() * 9.0) as u32;
                let offer = trade_request(10, trade.session, &coins.to_le_bytes());
                self.bot.send_message(&wrap(&offer), "trade")?;
            }
            Some(11) => {
                trade.counter = word(message, 7).unwrap_or(0);
                trade.offers += 1;
                if trade.offers == 2 {
                    let mut lock = trade.counter.to_le_bytes().to_vec();
                    lock.push(1);
                    let lock = trade_request(8, trade.session, &lock);
                    self.bot.send_message(&wrap(&lock), "trade")?;
                }
            }
            // The game waits ten seconds before it lets a player accept.
            Some(18) => trade.accept = Some(now + Duration::from_millis(10_200)),
            Some(5) => {
                trade.accept = None;
                trade.due = now + Duration::from_secs(1);
            }
            _ => {}
        }
        Ok(())
    }

    fn trade_on(&mut self, now: Instant) -> Result<(), String> {
        if self.trade.accept.is_some_and(|at| now >= at) {
            self.trade.accept = None;
            let accept = trade_request(6, self.trade.session, &self.trade.counter.to_le_bytes());
            self.bot.send_message(&wrap(&accept), "trade")?;
        }
        if self.guid < self.partner() && now >= self.trade.due {
            self.trade.due = now + Duration::from_secs(25);
            let (own, other) = (self.guid.to_le_bytes(), self.partner().to_le_bytes());
            self.bot.send_message(&wrap(&[&[26, 0, 19, 0][..], &own, &other].concat()), "trade")?;
            let choice = [&[26, 0, 10, 0][..], &other, &TRADE_ENTRY_ID.to_le_bytes()].concat();
            self.bot.send_message(&wrap(&choice), "trade")?;
        }
        Ok(())
    }

    fn diary(&self) -> Value {
        json!({"guid": self.guid, "coins": self.told_coins, "path": self.path})
    }
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn trade_request(sub: u8, session: u32, body: &[u8]) -> Vec<u8> {
    [&[59, 0, sub][..], &session.to_le_bytes(), body].concat()
}

/// Count, median, 99th percentile and longest, in milliseconds.
fn spread(mut all: Vec<u32>) -> Value {
    all.sort_unstable();
    let rank = |percent: usize| {
        let at = (all.len() * percent).div_ceil(100).max(1) - 1;
        all.get(at).map(|us| f64::from(*us) / 1000.0)
    };
    json!({"count": all.len(), "p50": rank(50), "p99": rank(99), "max": rank(100)})
}

fn run(args: &BTreeMap<String, String>) -> Result<(), Box<dyn Error>> {
    let get = |name: &str| args.get(name).ok_or(format!("{name} is missing"));
    let number = |name: &str, usual: f32| args.get(name).map_or(Ok(usual), |text| text.parse::<f32>());
    let count: usize = get("--count")?.parse()?;
    let plan: Vec<Place> = serde_json::from_slice(&std::fs::read(get("--plan")?)?)?;
    if plan.is_empty() || !(1..=1024).contains(&count) {
        return Err("a plan needs a row, and --count is 1 to 1024".into());
    }
    if let Some(path) = args.get("--make-store") {
        if let Some(folder) = args.get("--saves") {
            make_saves(Path::new(folder), Path::new(get("--content")?), count, &plan)?;
        }
        return make_store(Path::new(path), count, &plan, args.contains_key("--keys"));
    }
    let gateway: std::net::SocketAddr = get("--gateway")?.parse()?;
    if !gateway.ip().is_loopback() {
        return Err("a load test runs against this computer only".into());
    }
    let store = AccountStore::load(Path::new(get("--account-store")?))?;
    let key = std::fs::read(get("--handoff-key-file")?)?;
    // The bots before this one belong to another swarm.
    let head_start = number("--first", 0.0)? as usize;
    let patience = (number("--patience", 30.0)? * 1000.0) as u64;
    let door = args.get("--door").and(args.get("--account-store")).map(Path::new);
    let front = args.get("--broker").map(|broker| {
        Ok::<_, Box<dyn Error>>(FrontDoor {
            broker: broker.parse()?,
            login: get("--login")?.parse()?,
            transport_key: std::fs::read(get("--login-key")?)?,
            give_up: Duration::from_secs_f32(number("--give-up", 900.0)?),
            hurry: number("--hurry", 1.0)?.max(1.0),
        })
    }).transpose()?;
    let retries = Mutex::new(BTreeMap::<String, usize>::new());
    let seconds = Duration::from_secs_f32(number("--seconds", 90.0)?);
    let apart = Duration::from_secs_f32(1.0 / number("--join-per-second", 8.0)?.max(0.1));

    let (next, inside) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let (counting, over) = (AtomicBool::new(false), AtomicBool::new(false));
    let (joined_us, refused) = (Mutex::new(Vec::new()), Mutex::new(BTreeMap::<String, usize>::new()));
    let began = Instant::now();
    let (senders, receivers): (Vec<_>, Vec<_>) = (0..PLAYERS).map(|_| mpsc::channel::<Player>()).unzip();
    let report = std::thread::scope(|scope| {
        let players: Vec<_> = receivers.into_iter().map(|arrivals| {
            let (counting, over) = (&counting, &over);
            scope.spawn(move || {
                let (mut here, mut felt) = (Vec::<Player>::new(), Felt::default());
                let mut traffic: Option<Vec<[u64; 4]>> = None;
                let mut ended = [0u64; 4];
                let read = |player: &Player| {
                    let [received, sent, sent_packets] = player.bot.traffic;
                    [received, sent, player.bot.heard, sent_packets]
                };
                while !over.load(Relaxed) {
                    let counts = counting.load(Relaxed);
                    let mut busy = false;
                    for player in arrivals.try_iter() {
                        here.push(player);
                    }
                    if counts && traffic.is_none() {
                        traffic = Some(here.iter().map(read).collect());
                    }
                    let mut at = 0;
                    while at < here.len() {
                        match here[at].play(counts, &mut felt) {
                            Ok(more) => {
                                busy |= more;
                                at += 1;
                            }
                            Err(why) => {
                                felt.diaries.push(here[at].diary());
                                *felt.lost.entry(why).or_default() += 1;
                                here.remove(at);
                                if let Some(before) = &mut traffic
                                    && at < before.len()
                                {
                                    before.remove(at);
                                }
                            }
                        }
                    }
                    if !busy {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                }
                for (player, before) in here.iter().zip(traffic.iter().flatten()) {
                    for (total, (now, then)) in ended.iter_mut().zip(read(player).iter().zip(before)) {
                        *total += now - then;
                    }
                }
                // A ping still open at the end is late by at least this much.
                for player in &here {
                    if let Some((sent, _)) = player.waiting.filter(|(sent, _)| sent.elapsed() > PING_EVERY) {
                        felt.ping_us.push(sent.elapsed().as_micros() as u32);
                    }
                }
                felt.diaries.extend(here.iter().map(Player::diary));
                let still = here.len();
                here.iter_mut().for_each(|player| player.bot.hang_up());
                (felt, ended, still)
            })
        }).collect();
        for _ in 0..if front.is_some() { count } else { DOORS } {
            let (senders, store, key, plan) = (senders.clone(), &store, &key, &plan);
            let (front, retries) = (&front, &retries);
            let (next, inside, joined_us, refused) = (&next, &inside, &joined_us, &refused);
            scope.spawn(move || {
                loop {
                    let n = next.fetch_add(1, Relaxed);
                    if n >= count {
                        return;
                    }
                    std::thread::sleep((began + apart * n as u32).saturating_duration_since(Instant::now()));
                    let n = head_start + n;
                    // With `--door yes`: what the login server would have said.
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs());
                    let closed = door.and_then(|accounts| Report::read(accounts, now))
                        .and_then(|report| report.refuses(Some(n as u64 + 1), std::net::Ipv4Addr::LOCALHOST.into(), &Coming::default()));
                    if let Some(closed) = closed {
                        let why = if closed == Closed::Busy { "turned away: too much load" } else { "turned away: full" };
                        *refused.lock().unwrap_or_else(PoisonError::into_inner).entry(why.into()).or_default() += 1;
                        inside.fetch_add(1, Relaxed);
                        continue;
                    }
                    let start = Instant::now();
                    let guid = FIRST_GUID + n as u64;
                    let entered = (|| {
                        let owner = store.account(n as u64 + 1).ok_or("no such account")?;
                        let (mut gateway, mut ticket) = (gateway, String::new());
                        if let Some(front) = front {
                            let (mut why, mut random) = (BTreeMap::new(), Random(0x9E37_79B9 + n as u64));
                            (0..8).for_each(|_| { random.next(); });
                            let handoff = front.enter(n, &mut random, &mut why);
                            let mut all = retries.lock().unwrap_or_else(PoisonError::into_inner);
                            why.into_iter().for_each(|(why, times)| *all.entry(why).or_default() += times);
                            let handoff = handoff?;
                            if !handoff.gateway.ip().is_loopback() {
                                return Err("a load test runs against this computer only".into());
                            }
                            (gateway, ticket) = (handoff.gateway, handoff.ticket);
                        }
                        if ticket.is_empty() {
                            ticket = login::gateway_binding_ticket(key, owner, guid);
                        }
                        let mut bot = Bot::connect_silent(BotConfig {
                            gateway,
                            name: letters(n),
                            connection_id: 0x5000_0000 + n as u32,
                            guid,
                            ticket,
                            version: VERSION.into(),
                            expect_timeout_ms: patience,
                            quiet: true,
                        })?;
                        bot.tap = Some(Vec::new());
                        bot.login()?;
                        Ok::<_, String>(bot)
                    })();
                    match entered {
                        Ok(bot) => {
                            joined_us.lock().unwrap_or_else(PoisonError::into_inner).push(start.elapsed().as_micros() as u32);
                            let place = plan[n % plan.len()].clone();
                            let _ = senders[n % PLAYERS].send(Player::new(bot, n, place));
                        }
                        Err(why) => *refused.lock().unwrap_or_else(PoisonError::into_inner).entry(why).or_default() += 1,
                    }
                    inside.fetch_add(1, Relaxed);
                }
            });
        }
        while inside.load(Relaxed) < count {
            std::thread::sleep(Duration::from_millis(50));
        }
        // The last ones' welcome is not what a full server feels like.
        std::thread::sleep(Duration::from_secs(10));
        println!("{}", json!({"event": "all_in", "seconds": began.elapsed().as_secs_f32()}));
        counting.store(true, Relaxed);
        let measured = Instant::now();
        std::thread::sleep(seconds);
        over.store(true, Relaxed);
        let measured = measured.elapsed().as_secs_f64();
        let (mut all, mut traffic, mut still) = (Felt::default(), [0u64; 4], 0);
        for player in players {
            let (felt, ended, here) = player.join().map_err(|_| "a swarm thread broke")?;
            all.ping_us.extend(felt.ping_us);
            all.chat_us.extend(felt.chat_us);
            all.knockouts += felt.knockouts;
            all.pings_lost += felt.pings_lost;
            for (family, times) in felt.families {
                *all.families.entry(family).or_default() += times;
            }
            all.messages += felt.messages;
            for (what, times) in felt.errands {
                *all.errands.entry(what).or_default() += times;
            }
            all.diaries.extend(felt.diaries);
            for (why, times) in felt.lost {
                *all.lost.entry(why).or_default() += times;
            }
            still += here;
            for (total, one) in traffic.iter_mut().zip(ended) {
                *total += one;
            }
        }
        if let Some(path) = args.get("--diary") {
            replace_bytes(Path::new(path), &serde_json::to_vec(&all.diaries)?)?;
        }
        let mut kinds: Vec<_> = all.families.iter().map(|([a, b, c, d], times)| {
            (*times, format!("{}/{}", u16::from_le_bytes([*a, *b]), u16::from_le_bytes([*c, *d])))
        }).collect();
        kinds.sort_unstable_by(|a, b| b.cmp(a));
        kinds.truncate(25);
        let each = |total: u64| total as f64 / measured / f64::from(still.max(1) as u32);
        Ok::<_, Box<dyn Error>>(json!({
            "event": "swarm", "wanted": count, "in_at_end": still, "seconds": measured,
            "login_ms": spread(std::mem::take(&mut *joined_us.lock().unwrap_or_else(PoisonError::into_inner))),
            "refused": *refused.lock().unwrap_or_else(PoisonError::into_inner), "lost": all.lost,
            "tried_again": *retries.lock().unwrap_or_else(PoisonError::into_inner),
            "ping_ms": spread(all.ping_us), "chat_ms": spread(all.chat_us), "knockouts": all.knockouts, "errands": all.errands,
            "pings_lost": all.pings_lost, "kinds": kinds,
            // Payload; each datagram also has 28 bytes of IP and UDP.
            "player_down_bytes_s": each(traffic[0] + 28 * traffic[2]),
            "player_up_bytes_s": each(traffic[1] + 28 * traffic[3]),
            "player_down_packets_s": each(traffic[2]), "player_up_packets_s": each(traffic[3]),
            "player_messages_s": each(all.messages),
        }))
    })?;
    println!("{report}");
    Ok(())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut options = BTreeMap::new();
    while let Some(name) = args.next() {
        options.insert(name, args.next().unwrap_or_default());
    }
    if let Err(error) = run(&options) {
        eprintln!("osfr-swarm: {error}");
        std::process::exit(1);
    }
}
