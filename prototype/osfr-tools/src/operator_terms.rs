//! `operator-terms.txt` beside `server.conf`: whoever runs a server that other people can reach accepts
//! docs/Server-operator-terms.md first. `freerealms-server run` looks at it, and the launcher's Host page
//! through the crate `savesync`, which takes in this same file: so only the standard library here.
//!
//! It is a file of its own because 0.7.4 does not start with a line in `server.conf` that it does not know.
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

/// The version of docs/Server-operator-terms.md. `scripts/servers.py` `TERMS` names the same one.
pub const VERSION: &str = "2026-12-27";
pub const ADDRESS: &str = "https://github.com/FreeRealmsRevival/free-realms-revival/blob/main/docs/Server-operator-terms.md";
pub const FILE: &str = "operator-terms.txt";
/// The terms in short, for the file, the terminal and the launcher's page.
pub const SUMMARY: [&str; 4] = [
    "This is an unofficial fan project. Daybreak Game Company has not approved it.",
    "You decide to run this server. You pay for it, and you are responsible for it and for following the law where you live. \
     The project runs no game servers and pays for none.",
    "You sell nothing. Donations may only go towards what the server really costs, and they never bring a benefit in the game.",
    "You shut the server down when a rights holder asks.",
];
const MAX: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Accepted,
    /// The file has the present version and says `accepted = false`.
    NotYet,
    /// No file, one of an older version, or a damaged one: `write` makes a new one.
    NotAsked,
}

/// What the file in this folder says. An error means that it is there and cannot be read.
pub fn answer(folder: &Path) -> io::Result<Answer> {
    let mut bytes = Vec::new();
    match File::open(folder.join(FILE)) {
        Ok(file) => file.take(MAX + 1).read_to_end(&mut bytes)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Answer::NotAsked),
        Err(error) => return Err(error),
    };
    let text = std::str::from_utf8(&bytes).ok().filter(|_| bytes.len() as u64 <= MAX);
    Ok(text.and_then(parse).unwrap_or(Answer::NotAsked))
}

pub fn accepted(folder: &Path) -> io::Result<bool> {
    Ok(answer(folder)? == Answer::Accepted)
}

/// `accepted` is what the person said; nothing may say it for them.
pub fn write(folder: &Path, accepted: bool) -> io::Result<()> {
    let new = folder.join(format!("{FILE}.new"));
    let mut file = File::create(&new)?;
    file.write_all(text(accepted).as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&new, folder.join(FILE))
}

fn text(accepted: bool) -> String {
    let mut text = String::from("# Free Realms Revival: the terms for running a server\n#\n");
    for part in SUMMARY {
        let mut line = String::from("#");
        for word in part.split_whitespace() {
            if line.len() + word.len() > 98 {
                text += &line;
                text += "\n";
                line = String::from("#");
            }
            line += " ";
            line += word;
        }
        text += &line;
        text += "\n";
    }
    text + &format!(
        "#\n# All of it: {ADDRESS}\n#\n\
         # If you accept these terms, change false to true and start the server again.\n\
         version = {VERSION}\naccepted = {accepted}\n"
    )
}

/// `None` for anything but the two lines, once each, among comments.
fn parse(text: &str) -> Option<Answer> {
    let (mut version, mut accepted) = (None, None);
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=')?;
        let place = match key.trim() {
            "version" => &mut version,
            "accepted" => &mut accepted,
            _ => return None,
        };
        if place.replace(value.trim()).is_some() {
            return None;
        }
    }
    let version = version.filter(|version| is_date(version))?;
    // Dates in this form sort as text. A later version counts: going back a version does not ask again.
    match accepted? {
        "true" if version >= VERSION => Some(Answer::Accepted),
        "false" if version >= VERSION => Some(Answer::NotYet),
        _ => None,
    }
}

fn is_date(text: &str) -> bool {
    text.len() == 10 && text.bytes().enumerate().all(|(at, byte)| if at == 4 || at == 7 { byte == b'-' } else { byte.is_ascii_digit() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_file_of_this_version_accepts() {
        assert_eq!(parse(&text(true)), Some(Answer::Accepted));
        assert_eq!(parse(&text(false)), Some(Answer::NotYet));
        let edited = text(false).replace("accepted = false", " accepted=true ").replace('\n', "\r\n");
        assert_eq!(parse(&format!("\u{feff}{edited}")), Some(Answer::Accepted));
        assert_eq!(parse(&text(true).replace(VERSION, "2099-01-01")), Some(Answer::Accepted));
        let one = text(true);
        for damaged in [
            String::new(),
            one.replace(VERSION, "2026-12-23"),
            one.replace(VERSION, "newest"),
            one.replace("accepted = true", "accepted = yes"),
            one.replace("accepted = true", ""),
            one.clone() + "accepted = true\n",
            one + "everything = true\n",
        ] {
            assert_eq!(parse(&damaged), None, "{damaged}");
        }
    }
}
