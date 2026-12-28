//! One GET at a time, through the system. Nothing about the player goes out: no cookies, no
//! language, no device, one name for the program.
use crate::{Plan, plan::Chunk, release, sha256};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    time::Duration,
};

/// At most this many at once, to one host or to both.
pub const CONNECTIONS: usize = 3;
#[cfg(any(target_vendor = "apple", target_os = "android"))]
pub const AGENT: &str = "FreeRealmsRevival-phone/1";

/// The launcher's sources (`patch/r2.rs` and `release.rs` there). Both are HTTPS only.
const CLIENT: &str = "https://pub-f0b656c4b01b48439bebf20f98ac0e83.r2.dev/client/v1/chunks";
const CLIENT_HOST: &str = "pub-f0b656c4b01b48439bebf20f98ac0e83.r2.dev";
const RELEASES: &str = "https://github.com/Thomasc33/free-realms-revival/releases/download";
/// Files this project did not change stay in the upstream project's releases. Our signed list
/// vouches for them.
const UPSTREAM: &str = "https://github.com/FadedSociety/free-realms-expanded/releases/download";
/// Where a release download may lead. The client's host may not lead anywhere.
const GITHUB: [&str; 3] = ["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];
const HOPS: usize = 3;

/// Where everything comes from.
#[derive(Clone)]
pub struct Sources {
    pub plan: Plan,
    pub client: String,
    pub releases: String,
    pub upstream: String,
    pub key: [u8; 32],
    /// Pretend that this much space is free.
    pub free: Option<Arc<AtomicU64>>,
    /// Asked before each write: pretend that it finds the disk full.
    pub full: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    /// (R) After this long a download that no host answered is tried again, see `Fetcher::look`. Shorter than the
    /// 30 s after which a phone can lock itself, for the page does not keep the screen on while it waits.
    pub again: Duration,
    /// Whether a copy of a file takes no space until it is written to, as on Apple's file system.
    pub clones: bool,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            plan: Plan::own(),
            client: CLIENT.into(),
            releases: RELEASES.into(),
            upstream: UPSTREAM.into(),
            key: release::release_key(),
            free: None,
            full: None,
            again: Duration::from_secs(20),
            clones: cfg!(target_vendor = "apple"),
        }
    }
}

impl Sources {
    /// The real ones, or those of a test in the simulator or on a computer: a file `test-sources`
    /// in the download folder names a server on this machine, another plan or another free space, or says that
    /// copies cost what they cost on Android.
    /// A phone never looks for it, but for an Android build made for that, and the release key cannot be
    /// changed.
    pub fn for_folder(folder: &Path) -> Self {
        let mut sources = Self::default();
        let android = cfg!(all(target_os = "android", not(feature = "test-sources")));
        if android || cfg!(all(target_os = "ios", not(target_abi = "sim"))) {
            return sources;
        }
        for line in std::fs::read_to_string(folder.join("test-sources")).unwrap_or_default().lines() {
            match line.split_once(' ') {
                Some(("host", at)) if local(at) => {
                    sources.client = format!("{at}/chunks");
                    (sources.releases, sources.upstream) = (format!("{at}/releases"), format!("{at}/upstream"));
                }
                Some(("plan", path)) => {
                    if let Some(plan) = std::fs::read_to_string(path).ok().and_then(|text| Plan::parse(&text)) {
                        sources.plan = plan;
                    }
                }
                Some(("free", bytes)) => sources.free = bytes.parse().ok().map(|bytes: u64| Arc::new(bytes.into())),
                Some(("clones", "no")) => sources.clones = false,
                _ => log::warn!("test-sources: {line}"),
            }
        }
        sources
    }
}

/// A server on this machine, the only kind that may do without HTTPS.
fn local(url: &str) -> bool {
    url.strip_prefix("http://127.0.0.1:").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The device has no connection.
    Offline,
    /// It has one, but the player did not allow it: mobile data, a hotspot or low data mode.
    NotAllowed,
    /// The host does not answer, or not with the file.
    Host(Miss),
    /// What came is not what was asked for.
    Damaged,
    Stopped,
}

/// Why a host gave no file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Miss {
    pub why: Why,
    pub host: &'static str,
    /// Seconds to wait, if it named them.
    pub after: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Silent,
    /// Its name has no address: no internet behind the network, or something that filters names.
    Name,
    /// It cannot be reached, or the connection broke; the system's number for it.
    Connection(i64),
    /// The device has no network that this connection may use; the system's number, and what the device was on.
    /// Mostly the only one there is mobile data, and the system noticed before [`Fault::NotAllowed`] could say so.
    NoRoute(i64, &'static str),
    /// The connection is not safe: another certificate or clock than it should be.
    Unsafe(i64),
    /// It answered, but with this instead of the file.
    Status(u16),
    /// The answer ended early.
    Cut,
    /// The system would not even ask.
    System,
}

impl Miss {
    pub fn new(why: Why, url: &str) -> Self {
        let name = url.split("://").nth(1).and_then(|rest| rest.split(['/', ':', '?']).next()).unwrap_or_default();
        let host = [CLIENT_HOST].iter().chain(&GITHUB).find(|host| host.eq_ignore_ascii_case(name)).copied();
        Self { why, host: host.unwrap_or("test server"), after: None }
    }
}

/// For the log, and in small on the screen, where a player's screenshot shows it.
impl std::fmt::Display for Miss {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}: ", self.host)?;
        match self.why {
            Why::Silent => write!(f, "no response"),
            Why::Name => write!(f, "name not found"),
            Why::Connection(code) => write!(f, "connection failed ({code})"),
            Why::NoRoute(code, on) => write!(f, "no route ({code}, {on})"),
            Why::Unsafe(code) => write!(f, "secure connection failed ({code})"),
            Why::Status(status) => write!(f, "HTTP {status}"),
            Why::Cut => write!(f, "connection lost"),
            Why::System => write!(f, "request not sent"),
        }
    }
}

/// Counts the networks that the device was on. Another one makes another try worth it at once.
static NETWORKS: AtomicU32 = AtomicU32::new(0);

/// The same, with how often the app itself was in a hurry ([`Ask::hurried`]).
pub fn changes(hurried: &AtomicU32) -> u32 {
    NETWORKS.load(Ordering::Relaxed).wrapping_add(hurried.load(Ordering::Relaxed))
}

/// (R) A connection that is silent this long after such a change was probably on the network of before.
#[cfg(target_vendor = "apple")]
const STALE: Duration = Duration::from_secs(3);

pub struct Head {
    pub status: u16,
    pub length: Option<u64>,
    pub range: Option<String>,
    pub retry_after: Option<u64>,
    /// Where the host sends us instead.
    pub location: Option<String>,
}

pub struct Ask<'a> {
    pub url: &'a str,
    /// Start here; 0 for the whole file.
    pub from: u64,
    /// The file's full size: nothing else is accepted. `None` takes any size up to `limit`.
    pub size: Option<u64>,
    pub limit: u64,
    pub mobile_data: bool,
    /// A silent connection is given up sooner after this has grown.
    pub hurried: &'a AtomicU32,
    /// Either ends the transfer.
    pub stop: [&'a AtomicBool; 2],
}

/// Whether an answer may lead there: HTTPS on its usual port, to one of `hosts` by its exact name.
fn may_visit(url: &str, hosts: &[&str]) -> bool {
    let host = url.strip_prefix("https://").and_then(|rest| rest.split(['/', '?', '#']).next());
    host.is_some_and(|host| hosts.iter().any(|ours| ours.eq_ignore_ascii_case(host)))
}

/// GET a file and hand its bytes to `take`, after the place where they start: the host may not know
/// how to continue and send everything again.
pub fn get<E: From<Fault>>(ask: &Ask, mut take: impl FnMut(u64, &[u8]) -> Result<(), E>) -> Result<(), E> {
    let hosts: &[&str] = if ask.url.starts_with("https://github.com/") { &GITHUB } else { &[] };
    if !ask.url.starts_with("https://") && !local(ask.url) {
        return Err(Fault::Host(Miss::new(Why::System, ask.url)).into());
    }
    let mut url = ask.url.to_owned();
    let mut hops = 0;
    let (mut answer, head) = loop {
        let mut answer = Answer::open(&url, ask)?;
        let mut head = answer.head(ask)?;
        match head.location.take().filter(|_| (300..400).contains(&head.status)) {
            Some(next) if hops < HOPS && may_visit(&next, hosts) => (url, hops) = (next, hops + 1),
            // Refused, the redirect itself is the answer, and its status is no file's.
            _ => break (answer, head),
        }
    };
    let mut at = match (head.status, ask.size) {
        (200, _) => 0,
        (206, Some(size)) if head.range == Some(format!("bytes {}-{}/{size}", ask.from, size - 1)) => ask.from,
        (206, _) => return Err(Fault::Damaged.into()),
        (status, _) => return Err(Fault::Host(Miss { after: head.retry_after, ..Miss::new(Why::Status(status), &url) }).into()),
    };
    let limit = ask.size.unwrap_or(ask.limit).min(ask.limit);
    if head.length.is_some_and(|length| length > limit - at || ask.size.is_some_and(|size| length != size - at)) {
        return Err(Fault::Damaged.into());
    }
    let end = ask.size.or(head.length.map(|length| at + length));
    let mut buffer = vec![0; 1 << 16];
    loop {
        let bytes = match answer.read(ask, &mut buffer)? {
            0 if end.is_some_and(|end| end != at) => return Err(Fault::Host(Miss::new(Why::Cut, &url)).into()),
            0 => return Ok(()),
            n => &buffer[..n],
        };
        if bytes.len() as u64 > limit - at {
            return Err(Fault::Damaged.into());
        }
        take(at, bytes)?;
        at += bytes.len() as u64;
    }
}

/// Fetch one chunk of the client into memory, checked and unpacked. `begun` is what an earlier try brought of it, and
/// after a broken connection what this one did. `seen` gets what comes, after the place where it starts.
pub fn chunk(
    sources: &Sources,
    chunk: &Chunk,
    begun: &mut Vec<u8>,
    mobile_data: bool,
    hurried: &AtomicU32,
    stop: [&AtomicBool; 2],
    mut seen: impl FnMut(u64, &[u8]),
) -> Result<Vec<u8>, Fault> {
    let url = format!("{}/{}", sources.client, chunk.key);
    let from = begun.len() as u64;
    let ask = Ask { url: &url, from, size: Some(chunk.wire), limit: chunk.wire, mobile_data, hurried, stop };
    begun.reserve_exact((chunk.wire - from) as usize);
    // Broken off after its last byte, nothing is left to ask for.
    let got = if from == chunk.wire {
        Ok(())
    } else {
        get(&ask, |place, new| {
            begun.truncate(place as usize);
            begun.extend_from_slice(new);
            seen(place, new);
            Ok(())
        })
    };
    // Nothing goes on from damaged bytes.
    let mut body = if matches!(got, Ok(()) | Err(Fault::Damaged)) { std::mem::take(begun) } else { Vec::new() };
    got?;
    if sha256(&body) != chunk.key {
        return Err(Fault::Damaged);
    }
    if chunk.zlib {
        body = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&body, chunk.size).map_err(|_| Fault::Damaged)?;
    }
    if body.len() == chunk.size && sha256(&body) == chunk.sha256 { Ok(body) } else { Err(Fault::Damaged) }
}

#[cfg(target_vendor = "apple")]
use apple::Answer;

#[cfg(target_vendor = "apple")]
pub use apple::free_space;

#[cfg(target_os = "android")]
pub use crate::android::{Answer, free_space};

/// The system's older HTTP stream. `NSURLSession` unpacks a compressed answer before anyone can
/// refuse it, and a megabyte can hold a gigabyte. This one hands over what came, when it is asked
/// for, so a host cannot fill the memory. It is deprecated, but the system has no other HTTP that
/// leaves an answer packed. TLS and its certificates are the system's here as well.
#[cfg(target_vendor = "apple")]
mod apple {
    use super::*;
    use block2::{DynBlock, RcBlock};
    use objc2_core_foundation::{
        CFBoolean, CFData, CFDictionary, CFReadStream, CFRetained, CFRunLoop, CFRunLoopRunResult, CFStreamPropertyKey,
        CFStreamStatus, CFString, CFType, CFURL, kCFBooleanFalse, kCFBooleanTrue, kCFRunLoopDefaultMode,
    };
    use objc2_foundation::{
        NSNumber, NSString, NSURL, NSURLVolumeAvailableCapacityForImportantUsageKey, NSURLVolumeAvailableCapacityKey,
    };
    use std::{
        ffi::c_void,
        ptr::NonNull,
        sync::{
            Once,
            atomic::{AtomicPtr, AtomicU8, Ordering::Relaxed},
        },
        time::Instant,
    };

    /// (R) Silence this long is a lost connection.
    const SILENCE: Duration = Duration::from_secs(20);
    /// (R) Bounds a host that trickles; a large file goes on where it was.
    const LONGEST: Duration = Duration::from_secs(15 * 60);

    /// (R) The system collects the head of an answer, and what frames a body in pieces, before it shows any of it. More
    /// than this without a byte for us is no file. A quick network may be ahead of it for a moment.
    const UNSEEN: u64 = 1 << 20;
    const AHEAD: Duration = Duration::from_millis(200);
    /// (R) The two hosts send about thirty.
    const HEADERS: isize = 200;

    type Key = Option<&'static CFStreamPropertyKey>;

    #[link(name = "CFNetwork", kind = "framework")]
    unsafe extern "C-unwind" {
        static kCFHTTPVersion1_1: &'static CFString;
        static kCFStreamPropertyHTTPResponseHeader: Key;
        static kCFStreamPropertyHTTPProxy: Key;
        static kCFStreamPropertyNoCellular: Key;
        static kCFStreamPropertyAllowExpensiveNetworkAccess: Key;
        static kCFStreamPropertyAllowConstrainedNetworkAccess: Key;
        static kCFStreamPropertySocketNativeHandle: Key;
        fn CFNetworkCopySystemProxySettings() -> Option<NonNull<CFDictionary>>;
        fn CFHTTPMessageCreateRequest(
            allocator: *const c_void,
            method: &CFString,
            url: &CFURL,
            version: &CFString,
        ) -> Option<NonNull<CFType>>;
        fn CFHTTPMessageSetHeaderFieldValue(message: &CFType, name: &CFString, value: Option<&CFString>);
        fn CFHTTPMessageCopyHeaderFieldValue(message: &CFType, name: &CFString) -> Option<NonNull<CFString>>;
        fn CFHTTPMessageCopyAllHeaderFields(message: &CFType) -> Option<NonNull<CFDictionary>>;
        fn CFHTTPMessageGetResponseStatusCode(message: &CFType) -> isize;
        fn CFReadStreamCreateForHTTPRequest(
            allocator: *const c_void,
            request: &CFType,
        ) -> Option<NonNull<CFReadStream>>;
    }

    #[link(name = "Network", kind = "framework")]
    unsafe extern "C" {
        fn nw_path_monitor_create() -> *mut c_void;
        fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: *mut c_void);
        fn nw_path_monitor_set_update_handler(monitor: *mut c_void, handler: &DynBlock<dyn Fn(*mut c_void)>);
        fn nw_path_monitor_start(monitor: *mut c_void);
        fn nw_path_is_equal(path: *mut c_void, other: *mut c_void) -> bool;
        fn nw_retain(object: *mut c_void) -> *mut c_void;
        fn nw_release(object: *mut c_void);
        fn nw_path_get_status(path: *mut c_void) -> u32;
        fn nw_path_is_expensive(path: *mut c_void) -> bool;
        fn nw_path_is_constrained(path: *mut c_void) -> bool;
        fn nw_path_uses_interface_type(path: *mut c_void, kind: u32) -> bool;
        fn dispatch_get_global_queue(kind: isize, flags: usize) -> *mut c_void;
    }

    /// The network as the system last described it: not yet, none, any, or one that may cost money.
    static NETWORK: AtomicU8 = AtomicU8::new(0);
    /// What it goes over, a place in [`KINDS`].
    static KIND: AtomicU8 = AtomicU8::new(0);
    /// With the system's numbers. A VPN also names what is below it, so it comes first.
    const KINDS: [(&str, u32); 5] = [("none", u32::MAX), ("VPN", 0), ("cellular", 2), ("Wi-Fi", 1), ("cable", 3)];
    static PATH: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

    /// Whether the network is there and allowed.
    fn network(mobile_data: bool) -> Result<(), Fault> {
        static MONITOR: Once = Once::new();
        MONITOR.call_once(|| {
            let told = RcBlock::new(|path: *mut c_void| {
                // SAFETY: the system hands over a path that lives as long as this call.
                let (status, dear) =
                    unsafe { (nw_path_get_status(path), nw_path_is_expensive(path) || nw_path_is_constrained(path)) };
                // SAFETY: as above.
                let over = |&(_, kind): &(&str, u32)| unsafe { nw_path_uses_interface_type(path, kind) };
                KIND.store(KINDS[1..].iter().position(over).map_or(0, |at| at as u8 + 1), Relaxed);
                const UNSATISFIED: u32 = 2;
                NETWORK.store(if status == UNSATISFIED { 1 } else { 2 + u8::from(dear) }, Relaxed);
                // The system tells the same path more than once. The first one is no change.
                // SAFETY: a path that is kept here is retained for it, and released when another takes its place.
                unsafe {
                    let before = PATH.swap(nw_retain(path), Relaxed);
                    if !before.is_null() {
                        if !nw_path_is_equal(before, path) {
                            log::info!("download: the network is another one");
                            NETWORKS.fetch_add(1, Relaxed);
                        }
                        nw_release(before);
                    }
                }
            });
            // SAFETY: the monitor is never freed, and it keeps the block.
            unsafe {
                let monitor = nw_path_monitor_create();
                nw_path_monitor_set_queue(monitor, dispatch_get_global_queue(0, 0));
                nw_path_monitor_set_update_handler(monitor, &told);
                nw_path_monitor_start(monitor);
            }
        });
        let since = Instant::now();
        loop {
            match NETWORK.load(Relaxed) {
                0 if since.elapsed() < Duration::from_secs(2) => std::thread::sleep(Duration::from_millis(5)),
                1 => return Err(Fault::Offline),
                3 if !mobile_data => return Err(Fault::NotAllowed),
                _ => return Ok(()),
            }
        }
    }

    /// An answer that is still arriving, on the thread that asked. Dropping it ends the transfer.
    pub struct Answer {
        stream: CFRetained<CFReadStream>,
        since: Instant,
        /// [`changes`] when it began.
        changes: u32,
        url: String,
        /// Whether the system may be collecting something that it does not show: the head, or the frame of a body
        /// that has no length.
        hides: bool,
    }

    impl Drop for Answer {
        fn drop(&mut self) {
            self.stream.close();
        }
    }

    impl Answer {
        pub fn open(url: &str, ask: &Ask) -> Result<Self, Fault> {
            // The system may go on saying that there is no network when there is one again. Only trying tells; the
            // stream itself stays off mobile data, and a failure then has the right name.
            if !local(url) && network(ask.mobile_data) == Err(Fault::NotAllowed) {
                return Err(Fault::NotAllowed);
            }
            let (address, none) = (url, Fault::Host(Miss::new(Why::System, url)));
            let url = CFURL::from_string(None, &CFString::from_str(url), None).ok_or(none)?;
            // SAFETY: all arguments are what the functions name, and what they create is ours.
            let request = unsafe {
                CFHTTPMessageCreateRequest(std::ptr::null(), &CFString::from_str("GET"), &url, kCFHTTPVersion1_1)
                    .map(|request| CFRetained::from_raw(request))
            }
            .ok_or(none)?;
            let set = |name: &str, value: &str| {
                // SAFETY: as above.
                unsafe {
                    CFHTTPMessageSetHeaderFieldValue(
                        &request,
                        &CFString::from_str(name),
                        Some(&CFString::from_str(value)),
                    );
                }
            };
            set("User-Agent", AGENT);
            set("Accept-Encoding", "identity");
            if ask.from > 0 {
                set("Range", &format!("bytes={}-", ask.from));
            }
            // SAFETY: as above.
            let stream = unsafe {
                CFReadStreamCreateForHTTPRequest(std::ptr::null(), &request).map(|stream| CFRetained::from_raw(stream))
            }
            .ok_or(none)?;
            // The path may change after the look above, so the stream itself is bound as well.
            // SAFETY: constants of the system, each with a value of the type it asks for.
            let bound = unsafe {
                let yes = |on: bool| if on { kCFBooleanTrue } else { kCFBooleanFalse }.map(|b: &CFBoolean| b.as_ref());
                if let Some(proxies) = CFNetworkCopySystemProxySettings() {
                    let proxies = CFRetained::from_raw(proxies);
                    stream.set_property(kCFStreamPropertyHTTPProxy, Some(proxies.as_ref()));
                }
                ask.mobile_data
                    || stream.set_property(kCFStreamPropertyNoCellular, yes(true))
                        && stream.set_property(kCFStreamPropertyAllowExpensiveNetworkAccess, yes(false))
                        && stream.set_property(kCFStreamPropertyAllowConstrainedNetworkAccess, yes(false))
            };
            if !bound {
                log::error!("download: the system does not keep the transfer off mobile data");
                return Err(none);
            }
            // SAFETY: a constant of the system.
            stream.schedule_with_run_loop(CFRunLoop::current().as_deref(), unsafe { kCFRunLoopDefaultMode });
            stream.open();
            Ok(Self { stream, since: Instant::now(), changes: changes(ask.hurried), url: address.into(), hides: true })
        }

        /// How much has arrived on this connection, once there is one.
        fn received(&self) -> Option<u64> {
            // SAFETY: a constant of the system, whose value is data that holds the socket.
            let handle = self.stream.property(unsafe { kCFStreamPropertySocketNativeHandle })?;
            let socket = handle.downcast::<CFData>().ok()?.to_vec().try_into().ok().map(i32::from_ne_bytes)?;
            // `struct tcp_connection_info` of <netinet/tcp.h>: 112 bytes, `tcpi_rxbytes` at 88. The one in `libc`
            // takes its fifteen flags of one bit for whole numbers, so its later fields are in the wrong place.
            let mut info = [0u64; 14];
            let mut size = size_of_val(&info) as libc::socklen_t;
            // SAFETY: the stream keeps the socket open, and the system writes at most `size` bytes.
            let done = unsafe {
                let to = (&raw mut info).cast();
                libc::getsockopt(socket, libc::IPPROTO_TCP, libc::TCP_CONNECTION_INFO, to, &mut size)
            };
            (done == 0 && size as usize == size_of_val(&info)).then_some(info[88 / 8])
        }

        /// Wait until there are bytes to read, or the answer is over.
        fn wait(&self, ask: &Ask) -> Result<bool, Fault> {
            let quiet = Instant::now();
            let (mut before, mut ahead) = (None, None);
            loop {
                if ask.stop.iter().any(|flag| flag.load(Relaxed)) {
                    return Err(Fault::Stopped);
                }
                if self.stream.has_bytes_available() {
                    return Ok(true);
                }
                match self.stream.status() {
                    CFStreamStatus::AtEnd | CFStreamStatus::Closed => return Ok(false),
                    CFStreamStatus::Error => return Err(self.fault(ask)),
                    _ => {}
                }
                let silence = if self.changes == changes(ask.hurried) { SILENCE } else { STALE };
                if quiet.elapsed() > silence || self.since.elapsed() > LONGEST {
                    return Err(network(ask.mobile_data).err().unwrap_or(self.miss(Why::Silent)));
                }
                if let Some(now) = self.received().filter(|_| self.hides) {
                    if now.saturating_sub(*before.get_or_insert(now)) <= UNSEEN {
                        ahead = None;
                    } else if ahead.get_or_insert_with(Instant::now).elapsed() > AHEAD && !self.stream.has_bytes_available() {
                        // The last look is for a busy phone, where much may come between two looks. The system reads
                        // the head while we ask, so that of a good answer is found by then.
                        log::warn!("download: the host sends headers without end");
                        return Err(Fault::Damaged);
                    }
                }
                // SAFETY: a constant of the system.
                let ran = CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, 0.1, true);
                if ran == CFRunLoopRunResult::Finished {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        }

        fn fault(&self, ask: &Ask) -> Fault {
            let mut why = Why::Cut;
            if let Some(error) = self.stream.copy_error() {
                let domain = error.domain().map(|domain| domain.to_string()).unwrap_or_default();
                let code = error.code() as i64;
                log::warn!("download: error {code} of {domain}");
                // The numbers of <CFNetwork/CFNetworkErrors.h> and <Security/SecureTransport.h>. The first one says
                // that a name was not found; streams tell it with either domain.
                why = match (domain.as_str(), code) {
                    ("kCFErrorDomainCFNetwork", 1 | 2 | -1003 | -1006) | ("kCFStreamErrorDomainNetDB", _) => Why::Name,
                    ("kCFErrorDomainCFNetwork", -1206..=-1200) | ("NSOSStatusErrorDomain", -9899..=-9800) => Why::Unsafe(code),
                    // ENETDOWN and ENETUNREACH; not connected, and no mobile data for this app.
                    ("NSPOSIXErrorDomain", 50 | 51) | ("kCFErrorDomainCFNetwork", -1009 | -1020) => {
                        Why::NoRoute(code, KINDS[usize::from(KIND.load(Relaxed))].0)
                    }
                    _ => Why::Connection(code),
                };
            }
            // The connection may have gone with the network.
            network(ask.mobile_data).err().unwrap_or(self.miss(why))
        }

        fn miss(&self, why: Why) -> Fault {
            Fault::Host(Miss::new(why, &self.url))
        }

        pub fn head(&mut self, ask: &Ask) -> Result<Head, Fault> {
            self.wait(ask)?;
            // SAFETY: a constant of the system.
            let Some(head) = self.stream.property(unsafe { kCFStreamPropertyHTTPResponseHeader }) else {
                // A failed connection also counts as something to read; only reading it brings the error out.
                let mut none = [0];
                // SAFETY: the buffer is ours and has one byte.
                unsafe { self.stream.read(none.as_mut_ptr(), 1) };
                return Err(self.fault(ask));
            };
            let header = |name: &str| {
                // SAFETY: the property is a message, and the value is ours.
                let value = unsafe { CFHTTPMessageCopyHeaderFieldValue(&head, &CFString::from_str(name)) }?;
                Some(unsafe { CFRetained::from_raw(value) }.to_string())
            };
            // SAFETY: the property is a message, and the fields are ours.
            let fields = unsafe { CFHTTPMessageCopyAllHeaderFields(&head).map(|fields| CFRetained::from_raw(fields)) };
            if fields.is_some_and(|fields| fields.count() > HEADERS) {
                return Err(Fault::Damaged);
            }
            self.hides = header("Transfer-Encoding").is_some();
            Ok(Head {
                // SAFETY: as above.
                status: unsafe { CFHTTPMessageGetResponseStatusCode(&head) }.try_into().unwrap_or(0),
                length: header("Content-Length").and_then(|n| n.parse().ok()),
                range: header("Content-Range"),
                retry_after: header("Retry-After").and_then(|n| n.parse().ok()),
                location: header("Location"),
            })
        }

        /// The next bytes; 0 at the end.
        pub fn read(&mut self, ask: &Ask, buffer: &mut [u8]) -> Result<usize, Fault> {
            if !self.wait(ask)? {
                return Ok(0);
            }
            // SAFETY: the buffer is ours and has that many bytes.
            let read = unsafe { self.stream.read(buffer.as_mut_ptr(), buffer.len() as isize) };
            usize::try_from(read).map_err(|_| self.fault(ask))
        }
    }

    /// What the system would make room for, if this app asked for it for the player.
    pub fn free_space(folder: &Path) -> Option<u64> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(folder.to_str()?));
        // SAFETY: constants of Foundation, whose values are numbers; the type is checked.
        let keys =
            unsafe { [NSURLVolumeAvailableCapacityForImportantUsageKey, NSURLVolumeAvailableCapacityKey] };
        keys.into_iter().find_map(|key| {
            let mut value = None;
            // SAFETY: as above.
            unsafe { url.getResourceValue_forKey_error(&mut value, key) }.ok()?;
            let bytes = value?.downcast::<NSNumber>().ok()?.unsignedLongLongValue();
            (bytes > 0).then_some(bytes)
        })
    }
}

#[cfg(not(any(target_vendor = "apple", target_os = "android")))]
enum Answer {}

#[cfg(not(any(target_vendor = "apple", target_os = "android")))]
impl Answer {
    fn open(url: &str, _: &Ask) -> Result<Self, Fault> {
        log::error!("no downloads on this system yet");
        Err(Fault::Host(Miss::new(Why::System, url)))
    }
    fn head(&mut self, _: &Ask) -> Result<Head, Fault> {
        match *self {}
    }
    fn read(&mut self, _: &Ask, _: &mut [u8]) -> Result<usize, Fault> {
        match *self {}
    }
}

#[cfg(not(any(target_vendor = "apple", target_os = "android")))]
pub fn free_space(_: &Path) -> Option<u64> {
    None
}
