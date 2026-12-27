//! The High Scores of a game on somebody's server: a page over HTTP from the port of its card game. The question and the
//! answer are the original client's (`osfr_tools::leaderboards`). The server answers only where somebody plays on it.
use std::{
    io::{Read, Write},
    net::{IpAddr, SocketAddr, TcpStream},
    time::{Duration, Instant},
};

/// `CARD_PORT` of the launcher.
const PORT: u16 = 17782;
const WAIT: Duration = Duration::from_secs(5);
/// (R) Ten rows are about 1 KB.
const MOST_BYTES: usize = 64 << 10;
const ROWS: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    pub rank: u32,
    pub name: String,
    /// Points, or seconds.
    pub value: u32,
    /// It is the player's own, or that of somebody who plays over the same connection.
    pub mine: bool,
}

/// The best ten of a game. `timed`: the fastest and not those with the most points. An error when this server has no
/// such page. Blocks for some seconds.
pub fn high_scores(server: IpAddr, game: i32, timed: bool) -> Result<Vec<Score>, String> {
    let address = SocketAddr::new(server, PORT);
    let kind = if timed { 2 } else { 1 };
    let question = format!(
        "GET /leaderboard?leaderboardType={kind}&leaderboardId={game}&pageSize={ROWS}&page=1&topRank=true HTTP/1.1\r\nHost: {address}\r\n\r\n"
    );
    let answer = ask(address, &question).map_err(|error| format!("high scores: {error}"))?;
    read(&answer).ok_or_else(|| "no high scores here".into())
}

fn ask(address: SocketAddr, question: &str) -> std::io::Result<Vec<u8>> {
    let until = Instant::now() + WAIT;
    let mut stream = TcpStream::connect_timeout(&address, WAIT)?;
    stream.set_write_timeout(Some(WAIT))?;
    stream.write_all(question.as_bytes())?;
    let (mut answer, mut part) = (Vec::new(), [0; 4096]);
    while answer.len() < MOST_BYTES {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut part)? {
            0 => break,
            count => answer.extend_from_slice(&part[..count]),
        }
    }
    Ok(answer)
}

fn read(answer: &[u8]) -> Option<Vec<Score>> {
    let answer = std::str::from_utf8(answer).ok()?;
    let (head, body) = answer.split_once("\r\n\r\n")?;
    let good = head.split_whitespace().nth(1) == Some("200");
    let rows = body.strip_prefix("<result").filter(|_| good)?.split("<entry ").skip(1);
    Some(rows.take(ROWS).filter_map(row).collect())
}

fn row(text: &str) -> Option<Score> {
    let field = |name: &str| Some(text.split_once(&format!("{name}=\""))?.1.split_once('"')?.0);
    let name = field(" name")?.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&");
    Some(Score {
        rank: field("rank")?.parse().ok()?,
        name,
        value: field("score")?.parse().ok()?,
        mine: field("guid").is_some_and(|guid| guid != "0"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use osfr_tools::leaderboards::{Leaderboards, Question};

    #[test]
    fn a_page_is_read_as_the_server_writes_it() {
        let mut boards = Leaderboards::default();
        boards.record(91, 3, "Rowan \"R\" <&> Fern", Some(1200), Some(95)).unwrap();
        boards.record(91, 4, "Willow", Some(900), Some(60)).unwrap();
        let question = Question::parse(b"GET /leaderboard?leaderboardType=1&leaderboardId=91 HTTP/1.1\r\n").unwrap();
        let page = boards.page(&question, &[4], |_, name| Some(name.into()));
        let whole = |status: &str| format!("HTTP/1.1 {status}\r\nConnection: close\r\n\r\n{page}").into_bytes();
        let row = |rank, name: &str, value, mine| Score { rank, name: name.into(), value, mine };
        assert_eq!(read(&whole("200 OK")), Some(vec![row(1, "Rowan \"R\" <&> Fern", 1200, false), row(2, "Willow", 900, true)]));
        assert_eq!((read(&whole("403 Forbidden")), read(b""), read(b"\0\0\0\x08")), (None, None, None));
    }
}
