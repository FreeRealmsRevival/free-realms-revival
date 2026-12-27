//! Headless bot client: speaks the SOE UDP protocol to a local osfr-gateway,
//! logs in like the native client (login, 13 ready, 10 loaded) and plays a
//! scripted flow. One process is one character; run several for multiplayer.
//!
//! Script steps (one per line, `#` comments allowed, or repeated `--cmd`):
//!   chat <text>                 15/1 local chat (e.g. `chat realm goto Troll Summoner`)
//!   wait <ms>                   keep the connection serviced for <ms>
//!   move <x> <y> <z> [dx dy dz] 125 position update (direction defaults to 0 0 1)
//!   attack                      36/10 basic ability: bar 1, slot 0, target 0, guid 1
//!   ability <slot> [guid]       36/10 on bar 1 with target type 0 (guid defaults to 1)
//!   group-invite <First Last>   40/1 ask a character into the group
//!   group-join [ms]             wait for such an invitation and accept it (40/4)
//!   battle <guid>               click a battle's starter or door (26/8), press Go on its card (41/108)
//!   battle-join [ms]            wait for a battle invitation (41/102) and accept it (41/103)
//!   fight <x> <y> <z> <m> <ms> [text] [guid]  keep a post: go for the enemies that move within <m> of it and hit
//!                               them, for <ms> or until a message holds the number of that text; <guid> comes last
//!   use <guid> <x> <y> <z>      walk there and click it (after a zone change, `move` first says where it stands)
//!   load-time <ms>              how long this player looks at a loading screen (0 at the start)
//!   loaded                      a new zone is loaded: 13 ready, 10 loaded
//!   raw <hex>                   send an arbitrary tunnelled (outer 5) inner message
//!   expect <family> [sub] [ms]  wait for a server message; fails after the timeout
//!   expect-text <text>          wait for a server message whose bytes contain <text>
//!   quit                        disconnect and stop
//! `expect` looks at messages received since the latest sending step.
use ed25519_dalek::{Signer, SigningKey};
use osfr_tools::{
    account_store::AccountStore,
    chat,
    encounter_invite::{Reply, encode_reply},
    login,
    login_auth::{login_handle_hash, signing_message},
    session::decode_controls,
    soe::{
        CUMULATIVE_ACK, Codec, RELIABLE_DATA, RELIABLE_FRAGMENT, ReliableReceiver, SELECTIVE_ACK,
    },
    soe_send::{ReliableSender, SenderConfig},
};
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, UdpSocket},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const MAX_MESSAGE: usize = 16 * 1024 * 1024;
const DEFAULT_VERSION: &str = "1.910.1.530630";
const KEEPALIVE: Duration = Duration::from_secs(10);
/// A bot's walk: this far in every turn, eight metres a second.
const TURN: Duration = Duration::from_millis(200);
const WALK_M: f32 = 1.6;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Chat(String),
    Wait(u64),
    Move([f32; 3], [f32; 3]),
    Ability {
        slot: i32,
        guid: u64,
    },
    GroupInvite(String),
    GroupJoin(Option<u64>),
    Battle(u64),
    BattleJoin(Option<u64>),
    Fight { post: [f32; 3], radius: f32, ms: u64, text: Option<i32>, last: u64 },
    Use(u64, [f32; 3]),
    LoadTime(u64),
    Loaded,
    Raw(Vec<u8>),
    Expect {
        family: u16,
        sub: Option<u16>,
        timeout_ms: Option<u64>,
    },
    ExpectText(String),
    Quit,
}

pub fn parse_step(line: &str) -> Result<Option<Step>, String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let (verb, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    let args: Vec<&str> = rest.split_whitespace().collect();
    let num = |text: &str| -> Result<f64, String> {
        text.parse::<f64>()
            .map_err(|_| format!("`{line}`: `{text}` is not a number"))
    };
    let step = match verb.to_ascii_lowercase().as_str() {
        "chat" | "say" if !rest.is_empty() => Step::Chat(rest.to_owned()),
        "wait" if args.len() == 1 => Step::Wait(num(args[0])? as u64),
        "move" if args.len() == 3 || args.len() == 6 => {
            let v = args
                .iter()
                .map(|a| num(a).map(|v| v as f32))
                .collect::<Result<Vec<_>, _>>()?;
            let dir = if v.len() == 6 {
                [v[3], v[4], v[5]]
            } else {
                [0.0, 0.0, 1.0]
            };
            Step::Move([v[0], v[1], v[2]], dir)
        }
        "attack" if args.is_empty() => Step::Ability { slot: 0, guid: 1 },
        "ability" if (1..=2).contains(&args.len()) => Step::Ability {
            slot: num(args[0])? as i32,
            guid: args
                .get(1)
                .map(|g| g.parse())
                .transpose()
                .map_err(|_| format!("`{line}`: bad guid"))?
                .unwrap_or(1),
        },
        "group-invite" if args.len() == 2 => Step::GroupInvite(rest.to_owned()),
        "battle" if args.len() == 1 => {
            Step::Battle(args[0].parse().map_err(|_| format!("`{line}`: bad guid"))?)
        }
        "battle-join" if args.len() <= 1 => {
            Step::BattleJoin(args.first().map(|a| num(a).map(|v| v as u64)).transpose()?)
        }
        "fight" if (5..=7).contains(&args.len()) => Step::Fight {
            post: [num(args[0])? as f32, num(args[1])? as f32, num(args[2])? as f32],
            radius: num(args[3])? as f32,
            ms: num(args[4])? as u64,
            text: args.get(5).map(|a| num(a).map(|v| v as i32)).transpose()?,
            last: args.get(6).map_or(Ok(0), |g| g.parse().map_err(|_| format!("`{line}`: bad guid")))?,
        },
        "use" if args.len() == 4 => Step::Use(
            args[0].parse().map_err(|_| format!("`{line}`: bad guid"))?,
            [num(args[1])? as f32, num(args[2])? as f32, num(args[3])? as f32],
        ),
        "load-time" if args.len() == 1 => Step::LoadTime(num(args[0])? as u64),
        "loaded" if args.is_empty() => Step::Loaded,
        "group-join" if args.len() <= 1 => {
            Step::GroupJoin(args.first().map(|a| num(a).map(|v| v as u64)).transpose()?)
        }
        "raw" if !rest.is_empty() => {
            let hex: String = rest.chars().filter(|c| !c.is_whitespace()).collect();
            Step::Raw(
                osfr_tools::trace::parse_hex(&hex)
                    .ok_or_else(|| format!("`{line}`: bad hex (even-length ASCII hex)"))?,
            )
        }
        "expect" if (1..=3).contains(&args.len()) => Step::Expect {
            family: num(args[0])? as u16,
            sub: args.get(1).map(|a| num(a).map(|v| v as u16)).transpose()?,
            timeout_ms: args.get(2).map(|a| num(a).map(|v| v as u64)).transpose()?,
        },
        "expect-text" if !rest.is_empty() => Step::ExpectText(rest.to_owned()),
        "quit" | "exit" => Step::Quit,
        _ => return Err(format!("unrecognised script step `{line}`")),
    };
    Ok(Some(step))
}

pub fn parse_script(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if let Some(step) = parse_step(line).map_err(|e| format!("line {}: {e}", index + 1))? {
            steps.push(step);
        }
    }
    Ok(steps)
}

pub struct BotConfig {
    pub gateway: SocketAddr,
    pub name: String,
    pub connection_id: u32,
    pub guid: u64,
    pub ticket: String,
    pub version: String,
    pub expect_timeout_ms: u64,
    pub quiet: bool,
}

fn put_string(out: &mut Vec<u8>, value: &str) {
    out.extend((value.len() as u32).to_le_bytes());
    out.extend(value.as_bytes());
}

/// Gateway tunnel framing: outer opcode 5, flag 1, u32 length, inner bytes.
pub fn wrap(inner: &[u8]) -> Vec<u8> {
    let mut out = vec![5, 0, 1];
    out.extend((inner.len() as u32).to_le_bytes());
    out.extend(inner);
    out
}

pub fn login_message(guid: u64, ticket: &str, version: &str) -> Vec<u8> {
    let mut out = 1u16.to_le_bytes().to_vec();
    put_string(&mut out, ticket);
    out.extend(guid.to_le_bytes());
    put_string(&mut out, version);
    put_string(&mut out, "");
    out
}

pub fn ability_request(slot: i32, guid: u64) -> Vec<u8> {
    let mut out = vec![36, 0, 10, 0];
    out.extend(1i32.to_le_bytes()); // bar
    out.extend(slot.to_le_bytes());
    out.extend(0i32.to_le_bytes()); // target type: entity
    out.extend(guid.to_le_bytes());
    out
}

/// The actors of a battle's file: their numbers begin like this.
const FIGHT_ACTORS: u64 = 0x4647;

/// What a message says of where a battle's enemies are: one moved (125), or is gone (35/3) or beaten (35/35).
fn enemy_news(message: &[u8]) -> Option<(u64, Option<[f32; 3]>)> {
    let guid = |at: usize| Some(u64::from_le_bytes(message.get(at..at + 8)?.try_into().ok()?));
    let word = |at: usize| Some(<[u8; 4]>::try_from(message.get(at..at + 4)?).ok()?);
    let news = match message {
        [125, 0, ..] => {
            let axis = |i: usize| word(10 + 4 * i).map(f32::from_le_bytes);
            (guid(2)?, Some([axis(0)?, axis(1)?, axis(2)?]))
        }
        [35, 0, 3, 0, ..] => (guid(6)?, None),
        [35, 0, 35, 0, ..] if i32::from_le_bytes(word(25)?) <= 0 => (guid(12)?, None),
        _ => return None,
    };
    (news.0 >> 48 == FIGHT_ACTORS).then_some(news)
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// The client's click on somebody or something (26/8).
fn click(guid: u64) -> Vec<u8> {
    [&[26, 0, 8, 0][..], &guid.to_le_bytes(), &[0]].concat()
}

/// The client's 40/1 from its social window: an empty inviter, the other's first and last name, six dwords.
pub fn group_invite(name: &str) -> Vec<u8> {
    let (first, last) = name.split_once(' ').unwrap_or((name, ""));
    let mut out = vec![40, 0, 1, 0];
    for (first, last) in [("", ""), (first, last)] {
        out.extend([0; 20]);
        put_string(&mut out, first);
        put_string(&mut out, last);
    }
    out.extend([0; 24]);
    out
}

/// The client's 41/108 (Go) to a delivered battle card (41/114): the card's two numbers, then zero.
fn battle_go(card: &[u8]) -> Option<Vec<u8>> {
    let numbers = card.get(4..12)?;
    Some([&[41, 0, 108, 0][..], numbers, &[0; 8]].concat())
}

/// The client's 40/4 to a delivered 40/1: the same record, then the answer before the last five dwords.
pub fn group_accept(invite: &[u8]) -> Option<Vec<u8>> {
    let tail = invite.len().checked_sub(20)?;
    if !invite.starts_with(&[40, 0, 1, 0]) {
        return None;
    }
    let mut out = invite.to_vec();
    out[2] = 4;
    out.insert(tail, 1);
    Some(out)
}

pub fn move_request(guid: u64, position: [f32; 3], direction: [f32; 3]) -> Vec<u8> {
    let mut out = 125u16.to_le_bytes().to_vec();
    out.extend(guid.to_le_bytes());
    for value in position.into_iter().chain(direction) {
        out.extend(value.to_le_bytes());
    }
    out.extend([0, 0]); // movement state, unknown
    out
}

/// (R) What one grouped message may hold. Our server groups nothing, so a real one stays far below;
/// a hostile one could otherwise end the program with 300 KB of groups inside groups.
const MAX_GROUP_DEPTH: usize = 4;
const MAX_GROUP_MESSAGES: usize = 4096;
/// (R) What the tap may hold between two [`Bot::take_messages`]: many times what entering the
/// busiest place sends (`mobile/net/README.md` has the numbers).
const MAX_TAP: (usize, usize) = (32_768, 32 * 1024 * 1024);

/// Split an application-level 0x0019 bundle, then strip the outer-5 tunnel. Every message is a
/// separate part of `message`, so together they are never longer than it.
fn logical_messages(message: &[u8], out: &mut Vec<Vec<u8>>) -> Result<(), String> {
    let most = out.len() + MAX_GROUP_MESSAGES;
    split_group(message, MAX_GROUP_DEPTH, most, out)
}

fn split_group(
    message: &[u8],
    depth: usize,
    most: usize,
    out: &mut Vec<Vec<u8>>,
) -> Result<(), String> {
    let Some(mut rest) = message.strip_prefix(&[0, 25]) else {
        if out.len() >= most {
            return Err(format!("the server grouped more than {MAX_GROUP_MESSAGES} messages"));
        }
        let tunnelled = message.len() >= 7
            && message[..3] == [5, 0, 1]
            && u32::from_le_bytes(message[3..7].try_into().unwrap()) as usize == message.len() - 7;
        out.push(if tunnelled { &message[7..] } else { message }.to_vec());
        return Ok(());
    };
    if depth == 0 {
        return Err(format!("the server nested groups more than {MAX_GROUP_DEPTH} deep"));
    }
    while !rest.is_empty() {
        let Some((size, prefix)) = osfr_tools::soe::variable_length(rest) else {
            break;
        };
        let Some(child) = rest[prefix..].get(..size) else {
            break;
        };
        split_group(child, depth - 1, most, out)?;
        rest = &rest[prefix + size..];
    }
    Ok(())
}

fn family_of(inner: &[u8]) -> (u16, Option<u16>) {
    let family = inner
        .get(..2)
        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    (
        family,
        inner.get(2..4).map(|b| u16::from_le_bytes([b[0], b[1]])),
    )
}

fn matches_family(inner: &[u8], family: u16, sub: Option<u16>) -> bool {
    let (f, s) = family_of(inner);
    f == family
        && sub
            .is_none_or(|sub| s == Some(sub) || inner.get(2).is_some_and(|&b| u16::from(b) == sub))
}

/// Acknowledgements not sent yet. Datagrams that arrive one by one, as over Wi-Fi, would each get a
/// packet of their own: 280 a second while a world loads, more than the gateway's `PACKET_BUDGET`.
#[derive(Default)]
struct Acks {
    cumulative: Option<u16>,
    selective: Vec<u16>,
    owed: usize,
    sent: Option<Instant>,
}

impl Acks {
    /// (R) Far below the 250 ms after which the gateway sends again.
    const APART: Duration = Duration::from_millis(10);
    /// (R) Half the gateway's window of 32, so that it never waits for the time above.
    const AT_ONCE: usize = 16;

    fn add(&mut self, opcode: u16, sequence: u16) {
        self.owed += 1;
        if opcode == CUMULATIVE_ACK {
            self.cumulative = Some(sequence);
        } else {
            self.selective.push(sequence);
        }
    }

    /// What to send now: nothing while the last ones are younger than `APART` and few are owed.
    fn take(&mut self, now: Instant) -> Vec<(u16, u16)> {
        let young = self
            .sent
            .is_some_and(|sent| now.duration_since(sent) < Self::APART);
        if self.owed == 0 || (young && self.owed < Self::AT_ONCE) {
            return Vec::new();
        }
        (self.owed, self.sent) = (0, Some(now));
        let cumulative = self.cumulative.take();
        let mut selective = std::mem::take(&mut self.selective);
        selective.sort_unstable();
        selective.dedup();
        selective.retain(|s| cumulative.is_none_or(|c| (s.wrapping_sub(c) as i16) > 0));
        let first = cumulative.map(|c| (CUMULATIVE_ACK, c));
        let beyond = selective.into_iter().map(|s| (SELECTIVE_ACK, s));
        first.into_iter().chain(beyond).collect()
    }
}

pub struct Bot {
    config: BotConfig,
    socket: UdpSocket,
    codec: Codec,
    sender: ReliableSender,
    receiver: ReliableReceiver,
    acks: Acks,
    started: Instant,
    last_sent: Instant,
    /// Valid datagrams of the gateway, and how many of them answered a KeepAlive. A gateway that ended
    /// the session for silence does not say so; it only stops answering.
    pub heard: u64,
    pub answers: u64,
    /// UDP payload bytes received and sent, and datagrams sent, for a load test.
    pub traffic: [u64; 3],
    inbox: VecDeque<Vec<u8>>,
    pub received: Vec<(u16, Option<u16>, usize)>,
    /// Every message the server sends, for a client that shows the world ([`Bot::take_messages`]).
    /// Set it before `login`, which already receives the zone and the player.
    /// More than `MAX_TAP` unread messages or bytes end the connection.
    pub tap: Option<Vec<Vec<u8>>>,
    tapped_bytes: usize,
    /// Print nothing.
    pub silent: bool,
    /// Set by ClientBeginZoning (31); the gateway waits for ready/loaded again.
    /// When the loading screen of a zone change is over.
    rezone: Option<Instant>,
    pub load_time: Duration,
    in_world: bool,
    at: [f32; 3],
    /// Where the enemies of the battle were last seen.
    enemies: BTreeMap<u64, [f32; 3]>,
    /// Lying on the ground, and when the window there lets this player get up.
    down: Option<Instant>,
    login_crypto: Option<(login::Rc4, login::Rc4)>,
    #[cfg(test)]
    drop_marker: Option<Vec<u8>>,
    #[cfg(test)]
    dropped_datagram: bool,
}

impl Bot {
    pub fn connect(config: BotConfig) -> Result<Self, String> {
        Self::open(config, None, false)
    }

    /// `connect` without a line of output.
    pub fn connect_silent(config: BotConfig) -> Result<Self, String> {
        Self::open(config, None, true)
    }

    fn open(config: BotConfig, key: Option<&[u8]>, silent: bool) -> Result<Self, String> {
        // L053: Windows will not send from a loopback socket to a LAN/VPN gateway, so bind the
        // unspecified address for one; a loopback gateway keeps the loopback-only bind.
        let own: IpAddr = match (config.gateway.is_ipv6(), config.gateway.ip().is_loopback()) {
            (true, true) => Ipv6Addr::LOCALHOST.into(),
            (false, true) => Ipv4Addr::LOCALHOST.into(),
            (true, false) => Ipv6Addr::UNSPECIFIED.into(),
            (false, false) => Ipv4Addr::UNSPECIFIED.into(),
        };
        let socket = osfr_tools::udp_wait::bind((own, 0).into()).map_err(|e| format!("bind: {e}"))?;
        let mut request = vec![0, 1];
        request.extend(if key.is_some() { 2u32 } else { 3 }.to_be_bytes());
        request.extend(config.connection_id.to_be_bytes());
        request.extend(512u32.to_be_bytes()); // buffer size
        request.extend(if key.is_some() {
            b"LoginUdp_6\0".as_slice()
        } else {
            b"CGAPI_527\0"
        });
        let mut response = [0u8; 64];
        let (mut handshake, mut fault) = (None, None);
        for _ in 0..10 {
            socket
                .send_to(&request, config.gateway)
                .map_err(|e| format!("send: {e}"))?;
            let deadline = Instant::now() + Duration::from_millis(500);
            while Instant::now() < deadline {
                let datagram = osfr_tools::udp_wait::receive(&socket, &mut response, true).map_err(|error| {
                    if !osfr_tools::net_policy::nothing_received(&error)
                        || error.kind() == std::io::ErrorKind::ConnectionReset
                    {
                        fault = Some(error);
                    }
                });
                if let Ok((length, peer)) = datagram {
                    // Native accept handler 010e3dd0 installs the seed only for
                    // the pending connection id. The core response is 17 bytes;
                    // the gateway also sends the optional four-byte version.
                    // Reject encryption: this bot implements no encrypted framing.
                    if peer == config.gateway
                        && matches!(length, 17 | 21)
                        && response[..2] == [0, 2]
                        && response[2..6] == config.connection_id.to_be_bytes()
                        && response[10] <= 4
                        && response[11] <= 1
                        && response[12] == 0
                    {
                        handshake = Some(length);
                        break;
                    }
                }
            }
            if handshake.is_some() {
                break;
            }
        }
        socket.set_nonblocking(true).map_err(|e| e.to_string())?;
        handshake.ok_or_else(|| {
            let fault = fault.map_or("nothing received".into(), |error| os_error(&error));
            format!("no SessionResponse from gateway (is it running? only one session without --account-store): {fault}")
        })?;
        let seed = u32::from_be_bytes(response[6..10].try_into().unwrap());
        let crc_length = response[10];
        let compression = response[11] != 0;
        let max_message = if key.is_some() {
            login::MAX_LOGIN_MESSAGE + 1
        } else {
            MAX_MESSAGE
        };
        let codec =
            Codec::new(seed, crc_length, compression, max_message).map_err(|e| e.to_string())?;
        let sender = ReliableSender::new(
            codec.clone(),
            SenderConfig {
                datagram_limit: 512,
                window: 32,
                max_message,
                max_queued_bytes: 32 * 1024 * 1024,
                retry_ms: 250,
                // A48: 30 s. A debug gateway under a whole test suite stalls about 12 s on a
                // login's large packets; 10 s (40) dropped a bot's request meanwhile.
                max_retries: 120,
            },
        )
        .map_err(|e| e.to_string())?;
        let bot = Self {
            receiver: ReliableReceiver::new(0, 1024, max_message, 2 * 1024 * 1024)
                .map_err(|e| e.to_string())?,
            acks: Acks::default(),
            config,
            socket,
            codec,
            sender,
            started: Instant::now(),
            last_sent: Instant::now(),
            heard: 0,
            answers: 0,
            traffic: [0; 3],
            inbox: VecDeque::new(),
            received: Vec::new(),
            tap: None,
            tapped_bytes: 0,
            silent,
            rezone: None,
            load_time: Duration::ZERO,
            at: [0.0; 3],
            enemies: BTreeMap::new(),
            down: None,
            in_world: false,
            login_crypto: key
                .map(|key| {
                    Ok::<_, String>((
                        login::Rc4::new(key).map_err(|_| "invalid login transport key")?,
                        login::Rc4::new(key).map_err(|_| "invalid login transport key")?,
                    ))
                })
                .transpose()?,
            #[cfg(test)]
            drop_marker: None,
            #[cfg(test)]
            dropped_datagram: false,
        };
        bot.log(&format!("connected seed={seed:08x} crc={crc_length}"));
        Ok(bot)
    }

    fn log(&self, line: &str) {
        if self.silent {
            return;
        }
        println!(
            "[{} {:>6}ms] {line}",
            self.config.name,
            self.started.elapsed().as_millis()
        );
    }

    fn count_sent(&mut self, bytes: usize) {
        self.traffic[1] += bytes as u64;
        self.traffic[2] += 1;
        self.last_sent = Instant::now();
    }

    fn send_raw(&mut self, opcode: u16, payload: &[u8]) -> Result<(), String> {
        let wire = self
            .codec
            .encode(opcode, payload)
            .map_err(|e| e.to_string())?;
        self.socket
            .send_to(&wire, self.config.gateway)
            .map_err(|e| format!("send: {e}"))?;
        self.count_sent(wire.len());
        Ok(())
    }

    fn flush(&mut self) -> Result<(), String> {
        let now = self.started.elapsed().as_millis() as u64;
        for wire in self
            .sender
            .poll(now)
            .map_err(|e| format!("reliable send: {e}"))?
        {
            #[cfg(test)]
            if self.drop_marker.as_ref().is_some_and(|marker| {
                !marker.is_empty() && wire.windows(marker.len()).any(|part| part == marker)
            }) {
                self.drop_marker = None;
                self.dropped_datagram = true;
                continue;
            }
            self.socket
                .send_to(&wire, self.config.gateway)
                .map_err(|e| format!("send: {e}"))?;
            self.count_sent(wire.len());
        }
        if self.last_sent.elapsed() > KEEPALIVE {
            self.keep_alive()?;
        }
        Ok(())
    }

    /// The gateway answers each one of a session it still has (`answers`).
    pub fn keep_alive(&mut self) -> Result<(), String> {
        self.send_raw(6, &[])
    }

    /// Queue one reliable application message; clears the expect inbox.
    pub fn send_message(&mut self, message: &[u8], what: &str) -> Result<(), String> {
        self.inbox.clear();
        self.log(&format!("-> {what} len={}", message.len()));
        let mut framed = Vec::new();
        if let Some((_, tx)) = &mut self.login_crypto {
            framed.extend_from_slice(message);
            tx.apply(&mut framed);
            framed = login::frame_ciphertext(&framed).map_err(|_| "invalid login frame")?;
        }
        self.sender
            .queue_message(if self.login_crypto.is_some() {
                &framed
            } else {
                message
            })
            .map_err(|e| format!("queue: {e}"))?;
        self.flush()
    }

    #[cfg(test)]
    pub fn drop_next_matching(&mut self, marker: &[u8]) {
        self.drop_marker = Some(marker.to_vec());
        self.dropped_datagram = false;
    }

    #[cfg(test)]
    pub fn dropped_datagram(&self) -> bool {
        self.dropped_datagram
    }

    /// Drain every waiting datagram, then send one coalesced acknowledgement
    /// (a cumulative ACK plus selective ACKs beyond it), see [`Acks`]. Acking each packet
    /// separately costs the gateway one event-loop step per ACK.
    fn service(&mut self) -> Result<(), String> {
        if !self.turn()? {
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }

    /// `service` without the pause, for one thread that serves many bots; whether anything came.
    pub fn turn(&mut self) -> Result<bool, String> {
        self.flush()?;
        let mut buffer = [0u8; 65_535];
        let mut received_any = false;
        // (R) A flooding login peer must not keep service() past the caller's
        // deadline. Leave ordinary gateway draining unchanged.
        let budget = if self.login_crypto.is_some() {
            256
        } else {
            usize::MAX
        };
        for _ in 0..budget {
            let length = match self.socket.recv_from(&mut buffer) {
                Ok((length, peer)) if peer == self.config.gateway => length,
                Ok(_) => continue,
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                // Windows reports ICMP port-unreachable as ConnectionReset on UDP.
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {
                    return Err("gateway port unreachable".into());
                }
                Err(e) => return Err(format!("recv: {e}")),
            };
            received_any = true;
            let Ok(packets) = decode_controls(&self.codec, &buffer[..length]) else {
                continue; // bad CRC or foreign datagram
            };
            self.heard += 1;
            self.traffic[0] += length as u64;
            for packet in packets {
                match packet.opcode {
                    CUMULATIVE_ACK | SELECTIVE_ACK => {
                        let _ = self.sender.acknowledge(&packet);
                    }
                    RELIABLE_DATA | RELIABLE_FRAGMENT => {
                        let outcome = self
                            .receiver
                            .receive(&packet)
                            .map_err(|e| format!("reliable receive: {e}"))?;
                        if let Some(ack) = outcome.acknowledgement.map(|ack| ack.packet()) {
                            let sequence = u16::from_be_bytes([ack.payload[0], ack.payload[1]]);
                            self.acks.add(ack.opcode, sequence);
                        }
                        let mut messages = Vec::new();
                        for message in outcome.messages {
                            if let Some((rx, _)) = &mut self.login_crypto {
                                for chunk in login::ciphertext_messages(&message)
                                    .map_err(|_| "invalid login frame")?
                                {
                                    let mut plain = chunk.to_vec();
                                    rx.apply(&mut plain);
                                    messages.push(plain);
                                }
                            } else {
                                logical_messages(&message, &mut messages)?;
                            }
                        }
                        for inner in messages {
                            if self.login_crypto.is_some() && self.inbox.len() >= 32 {
                                return Err("native login reply queue exceeds bound".into());
                            }
                            let (family, sub) = family_of(&inner);
                            if !self.config.quiet && self.login_crypto.is_none() {
                                // Some families (39, 45) carry a one-byte sub-code.
                                let label = sub.map_or(String::new(), |s| match s {
                                    0..=255 => format!("/{s}"),
                                    _ => format!("/{} ({s:#06x})", s & 0xff),
                                });
                                self.log(&format!("<- {family}{label} len={}", inner.len()));
                                if let Some(text) = chat::system_text(&inner) {
                                    self.log(&format!("server: {text}"));
                                }
                            }
                            if family == 31 && self.in_world {
                                self.rezone = Some(Instant::now() + self.load_time);
                                self.enemies.clear();
                            }
                            self.own_news(&inner);
                            match enemy_news(&inner) {
                                Some((guid, Some(at))) => { self.enemies.insert(guid, at); }
                                Some((guid, None)) => {
                                    if self.enemies.remove(&guid).is_some() {
                                        self.log(&format!("fight: {} is gone", guid & 0xff));
                                    }
                                }
                                None => {}
                            }
                            if let Some(tap) = &mut self.tap {
                                self.tapped_bytes += inner.len();
                                if tap.len() >= MAX_TAP.0 || self.tapped_bytes > MAX_TAP.1 {
                                    return Err("the server sent more than a client can take".into());
                                }
                                tap.push(inner.clone());
                            }
                            self.received.push((family, sub, inner.len()));
                            self.inbox.push_back(inner);
                        }
                    }
                    5 => return Err("gateway disconnected the session".into()),
                    6 => self.answers += 1,
                    _ => {}
                }
            }
        }
        for (opcode, sequence) in self.acks.take(Instant::now()) {
            self.send_raw(opcode, &sequence.to_be_bytes())?;
        }
        if self.rezone.take_if(|due| Instant::now() >= *due).is_some() {
            // Re-enter the world like the native client after a zone change.
            // Queued directly: send_message would clear the inbox mid-wait.
            for (opcode, what) in [(13u16, "ready (13)"), (10, "loaded (10)")] {
                self.log(&format!("-> zoning {what}"));
                self.sender
                    .queue_message(&wrap(&opcode.to_le_bytes()))
                    .map_err(|e| format!("queue: {e}"))?;
            }
            self.flush()?;
        }
        Ok(received_any)
    }

    /// What the tap holds, oldest first. The scripted flow's own lists are dropped with it, so a
    /// client that plays for hours does not keep every message.
    pub fn take_messages(&mut self) -> Vec<Vec<u8>> {
        self.inbox.clear();
        self.received.clear();
        self.tapped_bytes = 0;
        self.tap.as_mut().map(std::mem::take).unwrap_or_default()
    }

    pub fn pump(&mut self, duration: Duration) -> Result<(), String> {
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            self.service()?;
        }
        Ok(())
    }

    /// Wait for a message satisfying `predicate`; consumes it and older ones.
    pub fn wait_for(
        &mut self,
        timeout: Duration,
        predicate: impl Fn(&[u8]) -> bool,
    ) -> Result<Vec<u8>, String> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(index) = self.inbox.iter().position(|m| predicate(m)) {
                let found = self.inbox.drain(..=index).last().unwrap();
                return Ok(found);
            }
            if Instant::now() >= deadline {
                return Err(format!("timed out after {} ms", timeout.as_millis()));
            }
            self.service()?;
        }
    }

    /// Run `work` while the `bystanders` keep acknowledging and retransmitting on another
    /// thread. A bot nobody services never acknowledges, and the gateway ends a session whose
    /// reliable data stays unacknowledged for 10 s (40 retries, 250 ms apart), so a scenario
    /// must not leave one bot idle while another logs in or waits.
    #[cfg(test)]
    pub fn serviced_while<R>(
        bystanders: &mut [&mut Bot],
        work: impl FnOnce() -> R,
    ) -> Result<R, String> {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        struct Done<'a>(&'a AtomicBool);
        impl Drop for Done<'_> {
            fn drop(&mut self) {
                self.0.store(true, Relaxed);
            }
        }
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let pump = scope.spawn(|| {
                while !done.load(Relaxed) {
                    for bot in bystanders.iter_mut() {
                        bot.service()?;
                    }
                }
                Ok::<_, String>(())
            });
            let out = {
                let _done = Done(&done); // also on a panic in `work`, or the scope never ends
                work()
            };
            match pump.join() {
                Ok(serviced) => serviced.map(|()| out),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        })
    }

    /// `wait_for` with the `bystanders` serviced; a bystander's failure is the error.
    #[cfg(test)]
    pub fn wait_for_beside(
        &mut self,
        bystanders: &mut [&mut Bot],
        timeout: Duration,
        predicate: impl Fn(&[u8]) -> bool,
    ) -> Result<Vec<u8>, String> {
        Self::serviced_while(bystanders, || self.wait_for(timeout, predicate))
            .map_err(|error| format!("a bystander bot failed: {error}"))?
    }

    pub fn login(&mut self) -> Result<(), String> {
        let timeout = Duration::from_millis(self.config.expect_timeout_ms);
        let message = login_message(self.config.guid, &self.config.ticket, &self.config.version);
        self.send_message(&message, &format!("login guid={}", self.config.guid))?;
        self.wait_for(timeout, |_| true)
            .map_err(|e| format!("login: {e} (no reply: check guid/ticket/version)"))?;
        self.pump(Duration::from_millis(200))?;
        self.send_message(&wrap(&13u16.to_le_bytes()), "ready (13)")?;
        self.wait_for(timeout, |_| true)
            .map_err(|e| format!("ready: {e}"))?;
        self.pump(Duration::from_millis(200))?;
        self.send_message(&wrap(&10u16.to_le_bytes()), "loaded (10)")?;
        self.pump(Duration::from_millis(300))?;
        // Keep the messages produced by 10/loaded. A late joiner's AddPc and
        // ride actors arrive in this window and belong to the caller's scenario.
        self.in_world = true;
        self.log("in world");
        Ok(())
    }

    /// Runs one step; returns false when the script asked to quit.
    pub fn run_step(&mut self, step: &Step) -> Result<bool, String> {
        match step {
            Step::Chat(text) => {
                self.send_message(&wrap(&chat::local_request(text)), &format!("chat {text:?}"))?
            }
            Step::Wait(ms) => self.pump(Duration::from_millis(*ms))?,
            Step::Move(position, direction) => {
                self.at = *position;
                let message = wrap(&move_request(self.config.guid, *position, *direction));
                self.send_message(&message, &format!("move {position:?}"))?;
            }
            Step::Ability { slot, guid } => {
                self.send_message(
                    &wrap(&ability_request(*slot, *guid)),
                    &format!("ability 36/10 slot={slot} guid={guid}"),
                )?;
            }
            Step::GroupInvite(name) => self.send_message(
                &wrap(&group_invite(name)),
                &format!("group invite {name}"),
            )?,
            Step::GroupJoin(timeout_ms) => {
                let timeout =
                    Duration::from_millis(timeout_ms.unwrap_or(self.config.expect_timeout_ms));
                let invite = self
                    .wait_for(timeout, |m| m.starts_with(&[40, 0, 1, 0]))
                    .map_err(|e| format!("group-join: {e}"))?;
                let answer = group_accept(&invite).ok_or("group-join: a short invitation")?;
                self.send_message(&wrap(&answer), "group accept")?;
            }
            Step::Battle(guid) => {
                self.send_message(&wrap(&click(*guid)), &format!("click {guid}"))?;
                let timeout = Duration::from_millis(self.config.expect_timeout_ms);
                let card = self
                    .wait_for(timeout, |m| matches_family(m, 41, Some(114)))
                    .map_err(|e| format!("battle: no card: {e}"))?;
                let go = battle_go(&card).ok_or("battle: a short card")?;
                self.send_message(&wrap(&go), "go")?;
            }
            Step::BattleJoin(timeout_ms) => {
                let timeout =
                    Duration::from_millis(timeout_ms.unwrap_or(self.config.expect_timeout_ms));
                self.wait_for(timeout, |m| matches_family(m, 41, Some(102)))
                    .map_err(|e| format!("battle-join: {e}"))?;
                let answer = Reply { encounter: 0, run: 0, character: self.config.guid, accept: true };
                self.send_message(&wrap(&encode_reply(&answer)), "battle accept")?;
            }
            Step::Fight { post, radius, ms, text, last } => self.fight(*post, *radius, *ms, *text, *last)?,
            Step::Use(guid, at) => {
                while self.walk(*at, 1.5)? {
                    self.pump(TURN)?;
                }
                self.send_message(&wrap(&click(*guid)), &format!("click {guid}"))?;
            }
            Step::LoadTime(ms) => self.load_time = Duration::from_millis(*ms),
            Step::Loaded => {
                self.send_message(&wrap(&13u16.to_le_bytes()), "ready (13)")?;
                self.pump(Duration::from_millis(200))?;
                self.send_message(&wrap(&10u16.to_le_bytes()), "loaded (10)")?;
            }
            Step::Raw(inner) => self.send_message(&wrap(inner), "raw")?,
            Step::Expect {
                family,
                sub,
                timeout_ms,
            } => {
                let timeout =
                    Duration::from_millis(timeout_ms.unwrap_or(self.config.expect_timeout_ms));
                let label = format!("{family}{}", sub.map_or(String::new(), |s| format!("/{s}")));
                let (family, sub) = (*family, *sub);
                self.wait_for(timeout, |m| matches_family(m, family, sub))
                    .map_err(|e| format!("expect {label}: {e}"))?;
                self.log(&format!("ok expect {label}"));
            }
            Step::ExpectText(text) => {
                let timeout = Duration::from_millis(self.config.expect_timeout_ms);
                let needle = text.as_bytes();
                self.wait_for(timeout, |m| m.windows(needle.len()).any(|w| w == needle))
                    .map_err(|e| format!("expect-text {text:?}: {e}"))?;
                self.log(&format!("ok expect-text {text:?}"));
            }
            Step::Quit => return Ok(false),
        }
        Ok(true)
    }

    /// Whether this player fell or stands again, and where the server puts them.
    fn own_news(&mut self, message: &[u8]) {
        let word = |at: usize| Some(<[u8; 4]>::try_from(message.get(at..at + 4)?).ok()?);
        match message {
            [41, 0, 125, 0, ..] => {
                let ms = word(12).map_or(0, i32::from_le_bytes).max(0) as u64;
                self.down = Some(Instant::now() + Duration::from_millis(ms));
                self.log(&format!("fight: down, may get up after {ms} ms"));
            }
            [38, 0, 1, 0, ..] if self.down.is_some() && word(4).is_some_and(|hp| i32::from_le_bytes(hp) > 0) => {
                self.down = None;
                self.log("fight: on their feet again");
            }
            // What the client logs in to the card game with: a script that plays the card window reads it here.
            [39, 0, 40, ..] => {
                if let (Some(low), Some(high)) = (word(15), word(19)) {
                    let ticket = u64::from(u32::from_le_bytes(high)) << 32 | u64::from(u32::from_le_bytes(low));
                    self.log(&format!("card ticket {ticket}"));
                }
            }
            [38, 0, 12, 0, ..] if self.in_world => {
                let axis = |i: usize| word(4 + 4 * i).map(f32::from_le_bytes);
                if let (Some(x), Some(y), Some(z)) = (axis(0), axis(1), axis(2)) {
                    self.at = [x, y, z];
                    self.log(&format!("fight: put at {x:.1} {y:.1} {z:.1}"));
                }
            }
            _ => {}
        }
    }

    /// One step towards `to`, until it is `reach` away. Whether there is more to go.
    fn walk(&mut self, to: [f32; 3], reach: f32) -> Result<bool, String> {
        let left = apart(self.at, to);
        if left <= reach {
            return Ok(false);
        }
        let part = (WALK_M / left).min(1.0);
        let turn = [(to[0] - self.at[0]) / left, 0.0, (to[2] - self.at[2]) / left];
        self.at = std::array::from_fn(|i| self.at[i] + (to[i] - self.at[i]) * part);
        self.send_message(&wrap(&move_request(self.config.guid, self.at, turn)), "step")?;
        Ok(left - WALK_M > reach)
    }

    fn fight(&mut self, post: [f32; 3], radius: f32, ms: u64, text: Option<i32>, last: u64) -> Result<(), String> {
        let (end, mut turn) = (Instant::now() + Duration::from_millis(ms), 0_i32);
        let mut goal = None;
        while Instant::now() < end {
            let heard = |m: &Vec<u8>| text.is_some_and(|id| m.windows(4).any(|w| w == id.to_le_bytes()));
            if self.inbox.iter().any(heard) {
                self.log(&format!("ok fight: heard {}", text.unwrap_or_default()));
                return Ok(());
            }
            let near = self.enemies.iter().filter(|(_, at)| apart(post, **at) <= radius)
                .map(|(guid, at)| (*guid, *at))
                .min_by(|a, b| (a.0 == last).cmp(&(b.0 == last)).then(apart(self.at, a.1).total_cmp(&apart(self.at, b.1))));
            self.inbox.clear();
            if let Some(from) = self.down {
                // The window's button (41/122), once its countdown is over; asked again every other second.
                if Instant::now() >= from {
                    self.send_message(&wrap(&[&[41, 0, 122, 0][..], &[0; 9]].concat()), "get up")?;
                    self.down = Some(Instant::now() + Duration::from_secs(2));
                }
                self.pump(TURN)?;
                continue;
            }
            match near {
                Some((guid, at)) => {
                    if goal.replace(guid) != Some(guid) {
                        self.log(&format!("fight: goes for {} at {:.0} {:.0}", guid & 0xff, at[0], at[2]));
                    }
                    self.walk(at, 2.0)?;
                    if apart(self.at, at) < 3.5 && turn % 3 == 0 {
                        self.send_message(&wrap(&ability_request((turn / 3) % 4, guid)), "hit")?;
                    }
                }
                None => { self.walk(post, 0.5)?; }
            }
            turn += 1;
            self.pump(TURN)?;
        }
        self.log("fight: the time is up");
        Ok(())
    }

    pub fn disconnect(&mut self) {
        // Let pending reliable data drain before the SOE disconnect (opcode 5).
        let deadline = Instant::now() + Duration::from_millis(1000);
        while !self.sender.is_idle() && Instant::now() < deadline {
            if self.service().is_err() {
                break;
            }
        }
        self.hang_up();
    }

    /// Say goodbye without waiting for anything.
    pub fn hang_up(&mut self) {
        let mut payload = self.config.connection_id.to_be_bytes().to_vec();
        payload.extend([0, 0]);
        let _ = self.send_raw(5, &payload);
        self.log("disconnected");
    }
}

/// Connect, log in, run every step and disconnect.
pub fn run(config: BotConfig, steps: &[Step]) -> Result<Bot, String> {
    let mut bot = Bot::connect(config)?;
    let result = bot.login().and_then(|_| {
        for step in steps {
            if !bot.run_step(step)? {
                break;
            }
        }
        Ok(())
    });
    bot.disconnect();
    result.map(|_| bot)
}

// (R) Trusted local/tunnel profile. Paths resolve relative to this file. The
// native RC4 key is transport configuration, never the Ed25519 private seed.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BrokerProfile {
    handle: String,
    key_file: PathBuf,
    server_id_file: PathBuf,
    broker: SocketAddr,
    login: SocketAddr,
    login_key_file: PathBuf,
}

fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|_| "cannot read profile/key file")?;
    if bytes.len() as u64 > limit {
        return Err("profile/key file exceeds bound".into());
    }
    Ok(bytes)
}

/// An error with its system code, which its text alone does not always have (a timeout has none).
fn os_error(error: &std::io::Error) -> String {
    let code = error.raw_os_error().map_or("no OS code".into(), |code| format!("OS code {code}"));
    format!("{error} ({:?}, {code})", error.kind())
}

/// One question to the broker; `what` names it in errors, with the step and the system's code.
pub fn auth_exchange(address: SocketAddr, what: &str, body: &[u8]) -> Result<[u8; 69], String> {
    let began = Instant::now();
    let failed = |step: &str, why: String| {
        format!("broker {what}: {step} failed after {} ms: {why}", began.elapsed().as_millis())
    };
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
        .map_err(|error| failed("connect", os_error(&error)))?;
    let deadline = Instant::now() + Duration::from_secs(3);
    let left = |step: &str| {
        deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| failed(step, "deadline".into()))
    };
    let mut frame = (body.len() as u32).to_le_bytes().to_vec();
    frame.extend_from_slice(body);
    let mut remaining = frame.as_slice();
    while !remaining.is_empty() {
        let n = stream
            .set_write_timeout(Some(left("send")?))
            .and_then(|()| stream.write(remaining))
            .map_err(|error| failed("send", os_error(&error)))?;
        if n == 0 {
            return Err(failed("send", "closed".into()));
        }
        remaining = &remaining[n..];
    }
    let mut reply = [0; 69];
    let mut at = 0;
    while at < reply.len() {
        let n = stream
            .set_read_timeout(Some(left("receive")?))
            .and_then(|()| stream.read(&mut reply[at..]))
            .map_err(|error| failed("receive", os_error(&error)))?;
        if n == 0 {
            return Err(failed("receive", format!("closed after {at} bytes")));
        }
        at += n;
    }
    Ok(reply)
}

fn take<'a>(input: &mut &'a [u8], count: usize) -> Result<&'a [u8], String> {
    let bytes = input.get(..count).ok_or("malformed native login reply")?;
    *input = &input[count..];
    Ok(bytes)
}

fn word(input: &mut &[u8]) -> Result<u32, String> {
    Ok(u32::from_le_bytes(take(input, 4)?.try_into().unwrap()))
}

fn long(input: &mut &[u8]) -> Result<u64, String> {
    Ok(u64::from(word(input)?) | u64::from(word(input)?) << 32)
}

fn login_string<'a>(input: &mut &'a [u8], limit: usize) -> Result<&'a str, String> {
    let count = word(input)? as usize;
    if count > limit {
        return Err("native login string exceeds bound".into());
    }
    std::str::from_utf8(take(input, count)?).map_err(|_| "invalid native login string".into())
}

/// A realm's answer to the first AUTH2 message.
pub struct Challenge {
    pub server_id: [u8; 32],
    pub nonce: [u8; 32],
}

/// AUTH2 type 1. AUTH2 is reconstructed policy (R); provenance is in Key-pair Login Contract.md.
pub fn auth_challenge(broker: SocketAddr, handle: &str) -> Result<Challenge, String> {
    let mut request = b"AUTH2\x01".to_vec();
    put_string(&mut request, handle);
    let reply = auth_exchange(broker, "challenge", &request)?;
    if reply[0] != 1 {
        return Err("broker refused".into());
    }
    if reply[65..69] != 60u32.to_le_bytes() {
        return Err("invalid broker lifetime".into());
    }
    let mut challenge = Challenge { server_id: [0; 32], nonce: [0; 32] };
    challenge.server_id.copy_from_slice(&reply[1..33]);
    challenge.nonce.copy_from_slice(&reply[33..65]);
    Ok(challenge)
}

/// AUTH2 type 2: prove the key and get the one-time login token.
pub fn auth_prove(
    broker: SocketAddr,
    challenge: &Challenge,
    handle: &str,
    signing: &SigningKey,
) -> Result<[u8; 32], String> {
    let mut proof = b"AUTH2\x02".to_vec();
    proof.extend_from_slice(&challenge.nonce);
    proof.extend(signing.verifying_key().to_bytes());
    proof.extend(
        signing
            .sign(
                &signing_message(&challenge.server_id, &challenge.nonce, handle)
                    .map_err(|_| "invalid signing transcript")?,
            )
            .to_bytes(),
    );
    let reply = auth_exchange(broker, "proof", &proof)?;
    if reply[0] != 1 {
        return Err("broker refused".into());
    }
    if !reply[1..33]
        .iter()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
        || reply[33..].iter().any(|b| *b != 0)
    {
        return Err("invalid broker token reply".into());
    }
    let mut token = [0; 32];
    token.copy_from_slice(&reply[1..33]);
    Ok(token)
}

/// One row of the character list.
#[derive(Clone, Debug, PartialEq)]
pub struct ListedCharacter {
    pub guid: u64,
    pub server: u32,
    /// 1 is playable.
    pub status: u32,
    /// The appearance record the character screen renders (`login.rs` `appearance_payload`).
    pub look: Vec<u8>,
}

/// Where the login server sends a selected character.
pub struct Handoff {
    pub gateway: SocketAddr,
    pub guid: u64,
    pub ticket: String,
}

/// The native login session: list, create and select characters. Native layouts reuse login.rs
/// and the W94 reference client. Dropping it disconnects.
pub struct NativeLogin(Box<Ask>);

/// Send one login request and give its answer.
type Ask = dyn FnMut(&[u8]) -> Result<Vec<u8>, String>;

impl NativeLogin {
    pub fn open(
        login: SocketAddr,
        transport_key: &[u8],
        mut token: [u8; 32],
        connection_id: u32,
        silent: bool,
    ) -> Result<Self, String> {
        struct Line(Bot);
        impl Drop for Line {
            fn drop(&mut self) {
                self.0.disconnect();
            }
        }
        let mut line = Line(Bot::open(
            BotConfig {
                gateway: login,
                name: "login".into(),
                connection_id,
                guid: 0,
                ticket: String::new(),
                version: String::new(),
                expect_timeout_ms: 5000,
                quiet: true,
            },
            Some(transport_key),
            silent,
        )?);
        let opened = Self::over(&token, move |body| {
            line.0.send_message(body, "native login request")?;
            line.0.wait_for(Duration::from_secs(5), |_| true)
        });
        token.fill(0);
        opened
    }

    /// Log in with `session` over any way to ask the login service.
    pub fn over(
        session: &[u8],
        mut ask: impl FnMut(&[u8]) -> Result<Vec<u8>, String> + 'static,
    ) -> Result<Self, String> {
        let mut body = vec![1];
        body.extend((session.len() as u32).to_le_bytes());
        body.extend_from_slice(session);
        body.extend(0u32.to_le_bytes()); // Fingerprint: empty, no authority.
        let accepted = ask(&body);
        body.fill(0);
        if accepted?.get(..6) != Some(&[2, 1, 1, 0, 0, 0]) {
            return Err("native login refused".into());
        }
        Ok(Self(Box::new(ask)))
    }

    pub fn characters(&mut self) -> Result<Vec<ListedCharacter>, String> {
        let list = (self.0)(&[11])?;
        let mut input = list.as_slice();
        // 2 is the list of an account without characters.
        if take(&mut input, 1)? != [12] || !matches!(word(&mut input)?, 1 | 2) {
            return Err("character list refused".into());
        }
        if take(&mut input, 1)?[0] > 1 {
            return Err("invalid character list".into());
        }
        let count = word(&mut input)?;
        if count > 32 {
            return Err("character list exceeds bound".into());
        }
        let mut characters = Vec::new();
        for _ in 0..count {
            let guid = long(&mut input)?;
            let server = word(&mut input)?;
            let status = word(&mut input)?;
            let length = word(&mut input)? as usize;
            let look = take(&mut input, length)?.to_vec();
            characters.push(ListedCharacter { guid, server, status, look });
        }
        if !input.is_empty() {
            return Err("trailing character list data".into());
        }
        Ok(characters)
    }

    /// Create a character and answer its guid.
    pub fn create(&mut self, creation: &osfr_tools::identity::NativeCreation) -> Result<u64, String> {
        match self.try_create(creation)? {
            (1, guid) if guid != 0 => Ok(guid),
            (status, _) => Err(format!("character creation refused ({status})")),
        }
    }

    /// The status (`account::CharacterCreateStatus`) and the guid of the answer.
    pub fn try_create(&mut self, creation: &osfr_tools::identity::NativeCreation) -> Result<(u32, u64), String> {
        let data = creation.encode();
        let mut body = vec![5];
        body.extend(1i32.to_le_bytes());
        body.extend((data.len() as u32).to_le_bytes());
        body.extend(data);
        let reply = (self.0)(&body)?;
        let mut input = reply.as_slice();
        if take(&mut input, 1)? != [6] {
            return Err("invalid character creation reply".into());
        }
        Ok((word(&mut input)?, long(&mut input)?))
    }

    /// The status of a name (`account::NameCheckStatus`), by the request the creator sends (16, 210).
    pub fn check_name(&mut self, first: &str, last: &str) -> Result<i32, String> {
        let mut data = 210i16.to_le_bytes().to_vec();
        for text in [first, last, "", "", ""] {
            put_string(&mut data, text);
        }
        let mut body = vec![16];
        body.extend(1i32.to_le_bytes());
        body.extend((data.len() as u32).to_le_bytes());
        body.extend(data);
        let reply = (self.0)(&body)?;
        let mut input = reply.as_slice();
        if take(&mut input, 1)? != [17] {
            return Err("invalid name reply".into());
        }
        take(&mut input, 8)?; // The server and the length.
        if take(&mut input, 2)? != 211i16.to_le_bytes() {
            return Err("invalid name reply".into());
        }
        login_string(&mut input, 128)?;
        login_string(&mut input, 128)?;
        Ok(word(&mut input)? as i32)
    }

    /// Delete a character of this account; false when it has no such one.
    pub fn delete(&mut self, guid: u64) -> Result<bool, String> {
        let mut body = vec![9];
        body.extend(guid.to_le_bytes());
        let reply = (self.0)(&body)?;
        let mut input = reply.as_slice();
        if take(&mut input, 1)? != [10] || long(&mut input)? != guid {
            return Err("invalid deletion reply".into());
        }
        Ok(word(&mut input)? == 1)
    }

    pub fn select(&mut self, guid: u64, server: u32) -> Result<Handoff, String> {
        let mut body = vec![7];
        body.extend(guid.to_le_bytes());
        body.extend(server.to_le_bytes());
        let mut data = Vec::new();
        put_string(&mut data, "en_US");
        data.extend(8i32.to_le_bytes());
        data.extend([0, 0]);
        data.extend([0; 8]);
        body.extend((data.len() as u32).to_le_bytes());
        body.extend(data);
        let reply = (self.0)(&body)?;
        let mut input = reply.as_slice();
        if take(&mut input, 1)? != [8]
            || take(&mut input, 8)? != guid.to_le_bytes()
            || word(&mut input)? != server
            || word(&mut input)? != 1
        {
            return Err("character selection refused".into());
        }
        let length = word(&mut input)? as usize;
        if input.len() != length {
            return Err("invalid gateway handoff length".into());
        }
        let gateway: SocketAddr = login_string(&mut input, 128)?
            .parse()
            .map_err(|_| "invalid gateway address")?;
        let ticket = login_string(&mut input, 128)?.to_owned();
        let key = login_string(&mut input, 128)?;
        if !matches!(ticket.len(), 16 | 24 | 32)
            || !ticket.is_ascii()
            || key != ticket
            || take(&mut input, 8)? != guid.to_le_bytes()
        {
            return Err("invalid gateway credentials".into());
        }
        take(&mut input, 8)?;
        for _ in 0..3 {
            login_string(&mut input, 128)?;
        }
        if !input.is_empty() {
            return Err("trailing gateway handoff data".into());
        }
        Ok(Handoff { gateway, guid, ticket })
    }
}

/// (R) What a character of `--create` looks like and wears, by the numbers of the client's creator.
const BOT_LOOK: [i32; 21] = [
    1, 2, 3, 3, 3, 4, 0, 29017, 189, 76487, 0, 0, 1, 233, 253, 241, 1, 1, 44, 81, 1,
];

/// The command line's login: everything from one profile file.
fn broker_handoff(
    path: &Path,
    selected: Option<u64>,
    connection_id: u32,
    allow_lan: bool,
    create: Option<&str>,
) -> Result<(SocketAddr, u64, String), String> {
    let profile: BrokerProfile =
        serde_json::from_slice(&read_bounded(path, 4096)?).map_err(|_| "invalid broker profile")?;
    login_handle_hash(&profile.handle).map_err(|_| "invalid account handle")?;
    // L053: loopback, or with --allow-lan a private-network or VPN address: the launcher's rule
    // (net_policy::allowed), so the bot can stand in for a second PC on a LAN or tailnet.
    if !osfr_tools::net_policy::allowed(profile.broker.ip(), allow_lan)
        || !osfr_tools::net_policy::allowed(profile.login.ip(), allow_lan)
    {
        return Err("broker/native login requires loopback, or a private-network address with --allow-lan".into());
    }
    let base = path.parent().unwrap_or(Path::new("."));
    let pin = read_bounded(&base.join(profile.server_id_file), 32)?;
    if pin.len() != 32 {
        return Err("server identity must contain 32 raw bytes".into());
    }
    // (R) A harness may deliver its disposable seed through a private parent pipe.
    let mut seed = if profile.key_file == Path::new("-") {
        let mut seed = Vec::new();
        std::io::stdin()
            .take(33)
            .read_to_end(&mut seed)
            .map_err(|_| "cannot read key pipe")?;
        seed
    } else {
        read_bounded(&base.join(profile.key_file), 32)?
    };
    let raw: &mut [u8; 32] = seed
        .as_mut_slice()
        .try_into()
        .map_err(|_| "Ed25519 key must contain 32 raw bytes")?;
    let signing = SigningKey::from_bytes(raw);
    raw.fill(0);
    let transport_key = read_bounded(&base.join(profile.login_key_file), 256)?;
    login::Rc4::new(&transport_key).map_err(|_| "invalid login transport key")?;
    let challenge = auth_challenge(profile.broker, &profile.handle)?;
    if challenge.server_id[..] != pin[..] {
        return Err("server identity mismatch".into());
    }
    let token = auth_prove(profile.broker, &challenge, &profile.handle, &signing)?;
    println!("broker authenticated");
    // No native UDP socket exists until the proof and identity have passed.
    let mut client = NativeLogin::open(profile.login, &transport_key, token, connection_id, false)?;
    let mut characters = client.characters()?;
    if let (true, Some(name)) = (characters.is_empty(), create) {
        let (first, last) = name.split_once(' ').ok_or("--create needs a first and a last name")?;
        client.create(&osfr_tools::identity::NativeCreation {
            first_name: first.into(),
            last_name: last.into(),
            temporary_first_name: first.into(),
            temporary_last_name: last.into(),
            choices: BOT_LOOK,
        })?;
        characters = client.characters()?;
    }
    let choice = characters
        .into_iter()
        .find(|row| row.status == 1 && selected.is_none_or(|id| id == row.guid))
        .ok_or("selected character unavailable")?;
    let handoff = client.select(choice.guid, choice.server)?;
    if !osfr_tools::net_policy::allowed(handoff.gateway.ip(), allow_lan) {
        return Err("gateway handoff requires loopback, or a private-network address with --allow-lan".into());
    }
    println!("native login selected character {}", handoff.guid);
    Ok((handoff.gateway, handoff.guid, handoff.ticket))
}

const USAGE: &str = "usage: osfr-bot --gateway 127.0.0.1:PORT [--script FILE] [--cmd STEP]...
  [--guid N] [--ticket T] [--version V] [--reference DIR]
  [--account-store FILE --handoff-key-file FILE [--account N | --guid N]]
  [--broker-profile FILE] (instead of direct gateway credentials; --guid selects a listed character)
  [--create \"First Last\"] (with --broker-profile: makes a character if the account has none)
  [--allow-lan] (the broker profile and its gateway may use a private-network or VPN address)
  [--name NAME] [--connection-id N] [--expect-timeout MS] [--quiet]";

fn config_from_args() -> Result<(BotConfig, Vec<Step>), String> {
    let mut args = std::env::args().skip(1);
    let (mut gateway, mut guid, mut ticket, mut version, mut reference) =
        (None, None, None, None, None::<PathBuf>);
    let (mut account_store, mut key_file, mut account) =
        (None::<PathBuf>, None::<PathBuf>, None::<u64>);
    let (mut name, mut connection_id, mut expect_timeout_ms, mut quiet) = (None, None, 5000, false);
    let mut steps = Vec::new();
    let mut broker_profile = None::<PathBuf>;
    let mut allow_lan = false;
    let mut create = None::<String>;
    while let Some(key) = args.next() {
        if key == "--quiet" {
            quiet = true;
            continue;
        }
        if key == "--allow-lan" {
            allow_lan = true;
            continue;
        }
        if key == "--help" || key == "-h" {
            return Err(USAGE.into());
        }
        let value = args
            .next()
            .ok_or_else(|| format!("{key} needs a value\n{USAGE}"))?;
        let number = |v: &str| {
            v.parse::<u64>()
                .map_err(|_| format!("{key}: `{v}` is not a number"))
        };
        match key.as_str() {
            "--gateway" => {
                gateway = Some(
                    value
                        .parse::<SocketAddr>()
                        .map_err(|e| format!("--gateway: {e}"))?,
                )
            }
            "--create" => create = Some(value),
            "--broker-profile" => broker_profile = Some(value.into()),
            "--script" => {
                let text = fs::read_to_string(&value).map_err(|e| format!("{value}: {e}"))?;
                steps.extend(parse_script(&text).map_err(|e| format!("{value}: {e}"))?);
            }
            "--cmd" => steps.extend(parse_step(&value)?),
            "--guid" => guid = Some(number(&value)?),
            "--ticket" => ticket = Some(value),
            "--version" => version = Some(value),
            "--reference" => reference = Some(value.into()),
            "--account-store" => account_store = Some(value.into()),
            "--handoff-key-file" => key_file = Some(value.into()),
            "--account" => account = Some(number(&value)?),
            "--name" => name = Some(value),
            "--connection-id" => connection_id = Some(number(&value)? as u32),
            "--expect-timeout" => expect_timeout_ms = number(&value)?,
            _ => return Err(format!("unknown option {key}\n{USAGE}")),
        }
    }
    if let Some(profile) = broker_profile {
        if gateway.is_some()
            || ticket.is_some()
            || reference.is_some()
            || account_store.is_some()
            || key_file.is_some()
            || account.is_some()
        {
            return Err(
                "--broker-profile cannot be combined with direct gateway credentials".into(),
            );
        }
        let handoff = broker_handoff(
            &profile,
            guid,
            connection_id.unwrap_or(std::process::id()),
            allow_lan,
            create.as_deref(),
        )?;
        gateway = Some(handoff.0);
        guid = Some(handoff.1);
        ticket = Some(handoff.2);
    }
    let gateway =
        gateway.ok_or_else(|| format!("--gateway or --broker-profile is required\n{USAGE}"))?;
    if let Some(reference) = &reference {
        // Default guid/version from the gateway reference manifest (single-save mode).
        let path = reference.join("manifest.json");
        let manifest: serde_json::Value = serde_json::from_slice(
            &fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
        version = version.or_else(|| manifest["client_version"].as_str().map(str::to_owned));
        guid = guid.or_else(|| manifest["initial_state"]["guid"].as_u64());
    }
    if let Some(store_path) = &account_store {
        let key_file = key_file.ok_or("--account-store needs --handoff-key-file")?;
        let key = fs::read(&key_file).map_err(|e| format!("{}: {e}", key_file.display()))?;
        let store =
            AccountStore::load(store_path).map_err(|e| format!("{}: {e}", store_path.display()))?;
        if guid.is_none() {
            let id = account.ok_or("--account-store needs --guid or --account")?;
            let owner = store
                .account(id)
                .ok_or_else(|| format!("account {id} not in store"))?;
            guid = Some(
                *owner
                    .character_guids
                    .first()
                    .ok_or_else(|| format!("account {id} has no characters"))?,
            );
        }
        let guid = guid.unwrap();
        let record = store
            .character(guid)
            .ok_or_else(|| format!("character {guid} not in store"))?;
        let owner = store
            .account(record.owner_account_id)
            .ok_or("character owner missing")?;
        ticket = ticket.or_else(|| Some(login::gateway_binding_ticket(&key, owner, guid)));
    }
    let guid = guid.unwrap_or(1);
    let connection_id =
        connection_id.unwrap_or_else(|| std::process::id() ^ (guid as u32).rotate_left(16));
    Ok((
        BotConfig {
            gateway,
            name: name.unwrap_or_else(|| format!("bot{guid}")),
            connection_id,
            guid,
            ticket: ticket.unwrap_or_else(|| login::DEFAULT_GATEWAY_TICKET.to_owned()),
            version: version.unwrap_or_else(|| DEFAULT_VERSION.to_owned()),
            expect_timeout_ms,
            quiet,
        },
        steps,
    ))
}

fn main() {
    let (config, steps) = match config_from_args() {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let name = config.name.clone();
    match run(config, &steps) {
        Ok(bot) => println!("[{name}] PASS ({} messages received)", bot.received.len()),
        Err(error) => {
            println!("[{name}] FAIL: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod handshake_tests {
    use super::*;
    use osfr_tools::session::SessionRequest;

    /// A hostile realm's groups: 300 KB of them inside each other once overflowed the stack.
    #[test]
    fn group_battle_steps_parse_and_go_carries_the_cards_numbers() {
        assert_eq!(parse_step("group-invite Bo Tester"), Ok(Some(Step::GroupInvite("Bo Tester".into()))));
        assert_eq!(parse_step("battle 77"), Ok(Some(Step::Battle(77))));
        assert_eq!(parse_step("battle-join 500"), Ok(Some(Step::BattleJoin(Some(500)))));
        assert!(parse_step("group-invite 2").is_err() && parse_step("battle Bo").is_err());
        let fight = Step::Fight { post: [1.0, 2.0, 3.0], radius: 9.0, ms: 500, text: Some(7), last: 0 };
        assert_eq!(parse_step("fight 1 2 3 9 500 7"), Ok(Some(fight)));
        assert_eq!(parse_step("use 5 1 2 3"), Ok(Some(Step::Use(5, [1.0, 2.0, 3.0]))));
        assert!(parse_step("fight 1 2 3").is_err());
        let enemy = FIGHT_ACTORS << 48 | 3;
        let step = move_request(enemy, [1.0, 2.0, 3.0], [0.0; 3]);
        assert_eq!(enemy_news(&step), Some((enemy, Some([1.0, 2.0, 3.0]))));
        assert_eq!(enemy_news(&move_request(7, [1.0; 3], [0.0; 3])), None, "a player");
        assert!(enemy_news(&step[..12]).is_none());
        let card = [41, 0, 114, 0, 1, 2, 3, 4, 5, 6, 7, 8, 99];
        assert_eq!(battle_go(&card).unwrap(), [41, 0, 108, 0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(battle_go(&card[..9]).is_none());
    }

    #[test]
    fn groups_have_a_depth_and_a_count() {
        let group = |children: &[Vec<u8>]| {
            let mut out = vec![0, 25];
            for child in children {
                match child.len() {
                    size @ 0..=254 => out.push(size as u8),
                    size @ 255..=65_534 => {
                        out.push(255);
                        out.extend((size as u16).to_be_bytes());
                    }
                    size => {
                        out.extend([255; 3]);
                        out.extend((size as u32).to_be_bytes());
                    }
                }
                out.extend(child);
            }
            out
        };
        let split = |message: &[u8]| {
            let mut out = Vec::new();
            logical_messages(message, &mut out).map(|()| out)
        };
        // As much as one message can carry, in as many parts as allowed, still opens.
        let parts = vec![wrap(&[7; 240]); MAX_GROUP_MESSAGES];
        assert_eq!(split(&group(&parts)).unwrap(), vec![vec![7; 240]; MAX_GROUP_MESSAGES]);
        let more = vec![Vec::new(); MAX_GROUP_MESSAGES + 1];
        assert!(split(&group(&more)).unwrap_err().contains("grouped more than"));
        let mut nested = wrap(&[1, 2]);
        for _ in 0..MAX_GROUP_DEPTH {
            nested = group(&[nested]);
        }
        assert_eq!(split(&nested).unwrap(), [[1, 2]]);
        assert!(split(&group(&[nested.clone()])).unwrap_err().contains("nested groups"));
        for _ in 0..500 {
            nested = group(&[nested]);
        }
        assert!(split(&nested).is_err());
        assert_eq!(split(&[0, 25, 9, 1]).unwrap(), Vec::<Vec<u8>>::new(), "cut short");
    }

    #[test]
    fn datagrams_that_arrive_one_by_one_share_their_acknowledgements() {
        let (mut acks, start) = (Acks::default(), Instant::now());
        let mut sent = Vec::new();
        for n in 0..1000u16 {
            acks.add(CUMULATIVE_ACK, n);
            sent.extend(acks.take(start + Duration::from_millis(n.into())));
        }
        assert_eq!((sent.len(), sent[1]), (100, (CUMULATIVE_ACK, 10)));
        // The rest is still owed, a hole is told with it, and half a window goes at once.
        acks.add(SELECTIVE_ACK, 1001);
        let late = start + Duration::from_millis(1005);
        let owed = [(CUMULATIVE_ACK, 999), (SELECTIVE_ACK, 1001)];
        assert_eq!(acks.take(late), owed);
        (0..16).for_each(|n| acks.add(CUMULATIVE_ACK, 1002 + n));
        assert_eq!(acks.take(late), [(CUMULATIVE_ACK, 1017)]);
    }

    #[test]
    fn handshake_ignores_foreign_peer_and_connection_id() {
        let gateway = UdpSocket::bind("127.0.0.1:0").unwrap();
        gateway
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let address = gateway.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let mut buffer = [0; 128];
            let (length, peer) = gateway.recv_from(&mut buffer).unwrap();
            let request = SessionRequest::parse(&buffer[..length]).unwrap();
            let foreign = UdpSocket::bind("127.0.0.1:0").unwrap();
            foreign
                .send_to(&request.response_with_seed(1), peer)
                .unwrap();
            let mut wrong = request.clone();
            wrong.id ^= 1;
            gateway.send_to(&wrong.response_with_seed(2), peer).unwrap();
            gateway
                .send_to(&request.response_with_seed(3)[..10], peer)
                .unwrap();
            gateway
                .send_to(&request.response_with_seed(4), peer)
                .unwrap();
        });
        let bot = Bot::connect(BotConfig {
            gateway: address,
            name: "handshake-check".into(),
            connection_id: 123,
            guid: 1,
            ticket: String::new(),
            version: DEFAULT_VERSION.into(),
            expect_timeout_ms: 1000,
            quiet: true,
        })
        .unwrap();
        server.join().unwrap();
        assert_eq!(
            bot.codec.encode(6, &[]).unwrap(),
            Codec::new(4, 3, true, MAX_MESSAGE)
                .unwrap()
                .encode(6, &[])
                .unwrap()
        );
    }
}
