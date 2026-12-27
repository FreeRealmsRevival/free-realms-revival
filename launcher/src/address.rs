//! `host:port` as a player types it: an IP address, or a name such as `friend.example.org` for a home whose address
//! changes. A name only says where to ask: the server must still have the identity that the player joined.
use crate::auth::{AuthError, broker_ip_allowed};
use std::{
    fmt,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    sync::mpsc,
    time::Duration,
};

/// (R) The system's own look-up can take half a minute without a connection.
const LOOK_UP: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Host {
    Ip(IpAddr),
    /// In lower case, with a dot.
    Name(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub host: Host,
    pub port: u16,
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.host {
            Host::Ip(ip) => SocketAddr::new(*ip, self.port).fmt(f),
            Host::Name(name) => write!(f, "{name}:{}", self.port),
        }
    }
}

impl Address {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        crate::validate_endpoint(text).ok()?;
        if let Ok(address) = text.parse::<SocketAddr>() {
            return broker_ip_allowed(address.ip()).then_some(Self { host: Host::Ip(address.ip()), port: address.port() });
        }
        let (name, port) = text.rsplit_once(':')?;
        let name = name.to_ascii_lowercase();
        // Systems read `127.1` and `0x7f.1` as this computer, and `localhost` is it.
        let last = name.rsplit_once('.')?.1;
        let plain = !last.starts_with(|c: char| c.is_ascii_digit()) && last != "localhost";
        plain.then(|| Self { host: Host::Name(name), port: port.parse().unwrap_or_default() })
    }

    pub fn is_name(&self) -> bool {
        matches!(self.host, Host::Name(_))
    }

    /// Where it is now. Waits for the network if it is a name.
    pub fn resolve(&self) -> Result<SocketAddr, AuthError> {
        self.resolve_with(LOOK_UP, |name, port| match cfg!(test) {
            true => Err(std::io::ErrorKind::NotFound.into()), // no test asks a real name server
            false => Ok((name, port).to_socket_addrs()?.collect()),
        })
    }

    fn resolve_with(&self, wait: Duration, look_up: impl FnOnce(&str, u16) -> std::io::Result<Vec<SocketAddr>> + Send + 'static) -> Result<SocketAddr, AuthError> {
        let (name, port) = match &self.host {
            Host::Ip(ip) => return Ok(SocketAddr::new(*ip, self.port)),
            Host::Name(name) => (name.clone(), self.port),
        };
        let (sender, found) = mpsc::channel();
        std::thread::spawn(move || sender.send(look_up(&name, port)));
        let found = found.recv_timeout(wait).ok().and_then(Result::ok).ok_or(AuthError::NameNotFound)?;
        // Never this computer: its own world must not stand in for a friend's. The servers listen on IPv4, so that
        // goes first.
        let fits = |address: &&SocketAddr| broker_ip_allowed(address.ip()) && !address.ip().to_canonical().is_loopback();
        found.iter().filter(fits).min_by_key(|address| address.is_ipv6()).copied().ok_or(AuthError::NameNotFound)
    }
}

/// [`Address::parse`] and [`Address::resolve`] of an account address.
pub(crate) fn find(text: &str) -> Result<SocketAddr, AuthError> {
    Address::parse(text).ok_or(AuthError::InvalidProfile)?.resolve()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_ip_addresses_are_read_and_nothing_that_could_be_this_computer() {
        for (text, same) in [
            (" Friend.Example.org:20042 ", "friend.example.org:20042"),
            ("203.0.113.7:20042", "203.0.113.7:20042"),
            ("[2606:0::1]:20042", "[2606::1]:20042"),
        ] {
            assert_eq!(Address::parse(text).unwrap().to_string(), same);
        }
        for text in [
            "friend.example.org", "friend.example.org:0", "friend:20042", "localhost:20042", "my.localhost:20042", "127.1:20042", "0x7f.1:20042",
            "300.1.1.1:20042", "https://friend.example.org:20042", "friend.example.org/x:20042", "0.0.0.0:20042", "a b.org:1", "",
        ] {
            assert_eq!(Address::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_name_leads_to_an_address_that_a_login_may_go_to() {
        let name = Address::parse("friend.example.org:20042").unwrap();
        let look = |found: &'static [&'static str]| {
            name.resolve_with(LOOK_UP, move |name, port| {
                assert_eq!((name, port), ("friend.example.org", 20042));
                Ok(found.iter().map(|ip| SocketAddr::new(ip.parse().unwrap(), port)).collect())
            })
        };
        assert_eq!(look(&["2606::1", "203.0.113.7", "203.0.113.8"]).unwrap().to_string(), "203.0.113.7:20042");
        assert_eq!(look(&["2606::1"]).unwrap().to_string(), "[2606::1]:20042");
        for nowhere in [&[][..], &["127.0.0.1", "::1", "::ffff:127.0.0.1", "0.0.0.0", "169.254.1.1"]] {
            assert_eq!(look(nowhere), Err(AuthError::NameNotFound));
        }
        assert_eq!(name.resolve_with(LOOK_UP, |_, _| Err(std::io::ErrorKind::NotFound.into())), Err(AuthError::NameNotFound));
        let slow = name.resolve_with(Duration::from_millis(20), |_, _| {
            std::thread::sleep(Duration::from_millis(500));
            Ok(Vec::new())
        });
        assert_eq!(slow, Err(AuthError::NameNotFound));
        let ip = Address::parse("127.0.0.1:20042").unwrap();
        assert_eq!(ip.resolve_with(LOOK_UP, |_, _| panic!("nothing to look up")).unwrap().to_string(), "127.0.0.1:20042");
    }
}
