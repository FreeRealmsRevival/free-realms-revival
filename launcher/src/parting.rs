//! Why the server let the player go, read from the client's own log after the game has closed.
//! The client writes these lines to `Logs/NetInfo.log`, which it empties at every start: 009480f5 (the
//! server's words), 0090d480 (the line was closed) and 00904850 (the server has gone quiet). A player
//! who leaves by themselves gets none of them.
use std::fs::File;
use std::io::Read;
use std::path::Path;

const TOLD: &str = "RECEIVED=KickedFromServer: ";
const LOST: [&str; 2] = ["RECEIVED=OnDisconnect ", "BaseClient::IdleKick - "];
/// The server chooses its words, so they are shown short and as a quotation (R).
const LONGEST: usize = 160;
const MOST_LOG: u64 = 1 << 20;

/// What the launcher adds to "The game has closed.", if anything.
pub(crate) fn reason(root: &Path) -> Option<String> {
    let mut log = Vec::new();
    File::open(root.join("Logs").join("NetInfo.log")).ok()?.take(MOST_LOG).read_to_end(&mut log).ok()?;
    let log = String::from_utf8_lossy(&log);
    if let Some((_, words)) = log.lines().rev().find_map(|line| line.split_once(TOLD)) {
        let words: String = words.trim().chars().filter(|c| !c.is_control()).take(LONGEST).collect();
        return (!words.is_empty()).then(|| format!("The server said: \"{words}\""));
    }
    LOST.iter().any(|lost| log.contains(lost)).then(|| {
        "It lost the connection to the server. The host may have stopped, or the network was cut. Press Play to try again.".into()
    })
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
        assert_eq!(after(""), None, "the player left");
        assert!(after("1\tRECEIVED=OnDisconnect 1\r\n").unwrap().contains("lost the connection"));
        assert!(after("1\tBaseClient::IdleKick - You\r\n").unwrap().contains("lost the connection"));
        let told = "1\tRECEIVED=KickedFromServer: You were removed by the host.\r\n1\tRECEIVED=OnDisconnect 1\r\n";
        assert_eq!(after(told).unwrap(), "The server said: \"You were removed by the host.\"");
        let long = after(&format!("1\tRECEIVED=KickedFromServer: {}\u{7}\r\n", "a".repeat(900))).unwrap();
        assert!(long.len() < 200 && !long.contains('\u{7}'));
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(reason(&root), None);
    }
}
