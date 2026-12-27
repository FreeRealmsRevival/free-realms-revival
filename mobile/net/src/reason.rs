//! Why a server lets nobody in, or ends a visit. The player reads our own words: of the server's only numbers and
//! known sentences count, so nobody can write to a player through them.
use osfr_tools::embedded::bot;
use std::{fmt, net::SocketAddr};

/// `Display` is what the player reads: what happened, then what to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The host stopped the server. Whether the character was saved, if it said.
    Closed { saved: Option<bool> },
    Removed,
    /// The minutes left; `None` is for ever.
    Banned(Option<u64>),
    /// The server ended the visit for a reason this app does not know.
    Ended,
    Full,
    Busy,
    /// It makes no more accounts.
    NoNewPlayers,
    /// Too many new accounts from this internet connection: the minutes to wait.
    Wait(u32),
    CannotSave,
}

/// (R) A ban that is longer is one for ever, as on the server.
const FOR_EVER: u64 = 5_256_000;

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Closed { saved: Some(true) } => "The host closed this world. Your progress there is saved. Ask them when it will open again.",
            Self::Closed { saved: Some(false) } => "The host closed this world, and the last things you did there couldn't be saved. Ask them when it will open again.",
            Self::Closed { saved: None } => "The host closed this world. Ask them when it will open again.",
            Self::Removed => "The host removed you from this world. If you think it was a mistake, ask them about it.",
            Self::Banned(None) => "The host banned you from this world. If you think it was a mistake, ask them about it.",
            Self::Banned(Some(minutes)) => {
                let (count, unit) = match (*minutes).max(1) {
                    minutes @ 0..120 => (minutes, "minute"),
                    minutes @ 120..2880 => (minutes.div_ceil(60), "hour"),
                    minutes => (minutes.div_ceil(1440), "day"),
                };
                let s = if count == 1 { "" } else { "s" };
                return write!(f, "The host banned you from this world. You can come back in {count} {unit}{s}.");
            }
            Self::Ended => "The server ended your visit. Wait a minute and try again, or ask the host.",
            Self::Full => "This server is full. Try again in a few minutes.",
            Self::Busy => "This server is too busy right now. Try again in a few minutes.",
            Self::NoNewPlayers => "This server isn't taking new players. Ask the host to make room for you.",
            Self::Wait(minutes) => {
                let s = if *minutes == 1 { "" } else { "s" };
                return write!(f, "Too many new players joined from your internet connection. Try again in {minutes} minute{s}.");
            }
            Self::CannotSave => "This server can't save right now, so you'd lose your progress. Tell the host, and try again later.",
        })
    }
}

impl Reason {
    /// What a server says when it ends a visit: packet 81, one string. `None` for any other message.
    pub(crate) fn farewell(message: &[u8]) -> Option<Self> {
        let said = message.strip_prefix(&[81, 0])?;
        let said = said.get(4..).unwrap_or_default();
        let said = String::from_utf8_lossy(&said[..said.len().min(200)]).to_lowercase();
        Some(if said.starts_with("the host closed") {
            let lost = ["could not be saved", "couldn't be saved"].iter().any(|words| said.contains(words));
            Self::Closed { saved: if lost { Some(false) } else { said.contains("is saved").then_some(true) } }
        } else if let Some(time) = said.strip_prefix("the host banned you") {
            Self::Banned(minutes(time))
        } else if said.starts_with("the host removed you") {
            Self::Removed
        } else {
            Self::Ended
        })
    }

    /// Why this server would not let the player in. `login` is the token of a login that went well, or the challenge of
    /// one that was refused. A server before 0.8.0 knows fewer reasons, or none.
    pub(crate) fn ask(broker: SocketAddr, login: &[u8; 32], now: u64) -> Option<Self> {
        Self::answer(&bot::auth_exchange(broker, "reason", &[b"AUTH2\x0b", &login[..]].concat()).ok()?, now)
    }

    /// `now` in Unix seconds.
    fn answer(reply: &[u8; 69], now: u64) -> Option<Self> {
        let word = u32::from_le_bytes(reply[2..6].try_into().ok()?);
        Some(match reply[1] {
            1 => {
                let until = u64::from_le_bytes(reply[2..10].try_into().ok()?);
                Self::Banned(Some(until.saturating_sub(now).div_ceil(60)).filter(|minutes| *minutes < FOR_EVER))
            }
            2 => Self::CannotSave,
            3 => Self::Wait(word.clamp(1, 1440)),
            4 => Self::Full,
            5 => Self::Busy,
            6 => Self::NoNewPlayers,
            _ => return None,
        })
    }
}

/// The minutes in " for 3 hours."; `None` for a ban without an end, or one that cannot be read.
fn minutes(time: &str) -> Option<u64> {
    let mut words = time.split_whitespace().skip_while(|word| *word != "for").skip(1);
    let count: u64 = words.next()?.parse().ok()?;
    let unit = words.next()?;
    let each = [("minute", 1), ("hour", 60), ("day", 1440)].iter().find(|(name, _)| unit.starts_with(name))?.1;
    count.checked_mul(each).filter(|minutes| *minutes < FOR_EVER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_farewell_is_understood_in_both_wordings_and_never_repeated() {
        let farewell = |said: &str| {
            Reason::farewell(&[&[81, 0][..], &(said.len() as u32).to_le_bytes(), said.as_bytes()].concat()).unwrap()
        };
        assert_eq!(farewell("The host closed this world. Your progress is saved."), Reason::Closed { saved: Some(true) });
        for lost in ["What you did last could not be saved.", "Your last few actions couldn't be saved."] {
            assert_eq!(farewell(&format!("The host closed this world. {lost}")), Reason::Closed { saved: Some(false) });
        }
        assert_eq!(farewell("The host removed you."), Reason::Removed);
        assert_eq!(farewell("The host banned you for 1 minute."), Reason::Banned(Some(1)));
        assert_eq!(farewell("The host banned you for 24 hours."), Reason::Banned(Some(1440)));
        for always in ["for good", "permanently", "for 99999999999999999999 days"] {
            assert_eq!(farewell(&format!("The host banned you {always}.")), Reason::Banned(None));
        }
        let rude = farewell(&format!("Visit example.com {}", "é".repeat(5000)));
        assert_eq!(rude, Reason::Ended);
        assert!(!rude.to_string().contains("example"));
        // Cut short.
        assert_eq!(Reason::farewell(&[81, 0, 9]), Some(Reason::Ended));
        assert_eq!(Reason::farewell(&[82, 0]), None);
    }

    #[test]
    fn a_refusal_is_read_and_one_of_an_older_server_has_no_reason() {
        let answer = |kind: u8, rest: &[u8]| {
            let mut reply = [0; 69];
            reply[1] = kind;
            reply[2..2 + rest.len()].copy_from_slice(rest);
            Reason::answer(&reply, 1_000)
        };
        assert_eq!(answer(0, &[]), None);
        assert_eq!(answer(1, &1_061u64.to_le_bytes()), Some(Reason::Banned(Some(2))));
        assert_eq!(answer(1, &u64::MAX.to_le_bytes()), Some(Reason::Banned(None)));
        assert_eq!(answer(3, &u32::MAX.to_le_bytes()), Some(Reason::Wait(1440)));
        assert_eq!(answer(4, &[8, 0, 0, 0, 8, 0, 0, 0]), Some(Reason::Full));
        assert_eq!(answer(7, &[]), None);
        assert_eq!(Reason::Banned(Some(2880)).to_string(), "The host banned you from this world. You can come back in 2 days.");
    }
}
