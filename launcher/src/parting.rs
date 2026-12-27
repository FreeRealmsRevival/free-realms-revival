//! Why the server let the player go, read from the client's own log after the game has closed.
//! The client writes these lines to `Logs/NetInfo.log`, which it empties at every start: 009480f5 (the
//! server's words), 0090d480 (the line was closed) and 00904850 (the server has gone quiet).
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const TOLD: &str = "RECEIVED=KickedFromServer: ";
const LOST: [&str; 2] = ["RECEIVED=OnDisconnect ", "BaseClient::IdleKick - "];
/// The server chooses its words, so they are shown short, plain and as a quotation they cannot end (R).
const LONGEST: usize = 160;
/// Only the end of a log counts.
const MOST_LOG: u64 = 1 << 20;

/// The client also closes its line when the player leaves by themselves, and then shuts down at once. After a lost
/// line it waits for the player to read and close the box that says so (measured: 0.1 s against several seconds).
const LEFT_BY_THEMSELVES_MS: u64 = 2_000; // (R)

/// What the launcher adds to "The game has closed.", if anything.
pub(crate) fn reason(root: &Path) -> Option<String> {
    let net = read(root, "NetInfo.log")?;
    // What an earlier connection of the same game was told does not count.
    let net = net.rsplit_once("RECEIVED=OnConnect ").map_or(net.as_str(), |(_, last)| last);
    if let Some((_, words)) = net.lines().rev().find_map(|line| line.split_once(TOLD)) {
        let words = crate::directory::clean(words, LONGEST).replace('"', "'");
        return (!words.is_empty()).then(|| format!("The server said: \"{words}\""));
    }
    let lost = net.lines().rev().find(|line| LOST.iter().any(|lost| line.contains(lost)))?;
    let log = read(root, "FreeRealms.log").unwrap_or_default();
    let shut = log.lines().rev().find(|line| line.ends_with("Starting Client Shutdown."));
    if let (Some(lost), Some(shut)) = (clock(lost), shut.and_then(clock))
        && shut.saturating_sub(lost) < LEFT_BY_THEMSELVES_MS
    {
        return None;
    }
    Some("You lost the connection to the server. The host may have stopped, or there may be a network problem. Press PLAY NOW! to try again.".into())
}

fn read(root: &Path, name: &str) -> Option<String> {
    let mut file = File::open(root.join("Logs").join(name)).ok()?;
    let start = file.metadata().ok()?.len().saturating_sub(MOST_LOG);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut log = Vec::new();
    file.take(MOST_LOG).read_to_end(&mut log).ok()?;
    Some(String::from_utf8_lossy(&log).into_owned())
}

/// The client's own clock in a log line: milliseconds, before the text.
fn clock(line: &str) -> Option<u64> {
    line.rsplit('\t').nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clients_log_says_why_the_game_ended() {
        let root = std::env::temp_dir().join(format!("osfr-parting-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Logs")).unwrap();
        let after = |lines: &str| {
            let start = "2026-12-26\t22:13:23\t\t1\t2\t4\t3\tRECEIVED=OnConnect 1\r\n";
            std::fs::write(root.join("Logs/NetInfo.log"), format!("{start}{lines}")).unwrap();
            reason(&root)
        };
        let shut = |clock: u64| {
            let line = format!("2026-12-26\t23:34:28\t\t1\t864\t4\t{clock}\tStarting Client Shutdown.\r\n");
            std::fs::write(root.join("Logs/FreeRealms.log"), line).unwrap();
        };
        assert_eq!(after(""), None, "the player left");
        let lost = "2026-12-26\t23:34:28\t\t1\t861\t4\t4637337442\tRECEIVED=OnDisconnect 1\r\n";
        assert!(after(lost).unwrap().contains("lost the connection"), "no word of a shutdown");
        shut(4_637_337_535);
        assert_eq!(after(lost), None, "the player left through the menu");
        shut(4_637_349_000);
        assert!(after(lost).unwrap().contains("lost the connection"));
        assert!(after("1\tBaseClient::IdleKick - You\r\n").unwrap().contains("lost the connection"));
        let told = "1\tRECEIVED=KickedFromServer: The host removed you.\r\n1\tRECEIVED=OnDisconnect 1\r\n";
        assert_eq!(after(told).unwrap(), "The server said: \"The host removed you.\"");
        let long = after(&format!("1\tRECEIVED=KickedFromServer: {}\u{7}\r\n", "a".repeat(900))).unwrap();
        assert!(long.len() < 200 && !long.contains('\u{7}'));
        let sly = after("1\tRECEIVED=KickedFromServer: Bye.\" Your launcher is old. \u{202e}Get it at\r\n").unwrap();
        assert_eq!(sly, "The server said: \"Bye.' Your launcher is old. Get it at\"");
        assert_eq!(after(&format!("{told}1\tRECEIVED=OnConnect 2\r\n")), None, "another visit after the kick");
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(reason(&root), None);
    }
}
