//! Best scores and times of this server's players, for the High Scores page of a minigame's start
//! screen. The page is no game packet: the client fetches `GameLeaderBoardUrl` with a query and
//! reads an XML answer (`00b85e80`, `00b86720`, `00b86390`). It asks for the number our
//! start message (39/16 or 41/114) names, unless that number's `MiniGameData.txt` row has a board
//! of its own (`00c468c0`). Only rows 715 to 725 have one, and nothing here starts those. So the
//! start message has to name the number the result is kept under, in a race as well.
//!
//! Only what the server measured itself gets here (`gameplay/minigame_credit.rs`). (R) A won run, or
//! any finished race, counts, the best one of each player; equal values share a rank; a board never starts over.
use crate::playing;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Write as _, fs, io, path::{Path, PathBuf}};

/// The client turns no further than 50 pages of ten.
const MAX_ROWS: usize = 500;
/// (R) A board is cut back to its best rows once it holds this many players.
const MAX_PLAYERS: usize = 2 * MAX_ROWS + 200;
const MAX_FILE_BYTES: u64 = 1 << 20;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Best {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    score: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seconds: Option<u32>,
    /// Which character the number stands for ([`Owner::Made`]). A row without it takes the next one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    made: Option<String>,
}

/// What the accounts say about the number of a row. Every world counts its characters from 1, so
/// after another world came in its place, a number can be somebody else.
pub enum Owner {
    /// Something that stays with this character and is another one in another world.
    Made(String),
    Deleted,
    /// This world never gave the number to anybody.
    Never,
}

type Board = BTreeMap<u64, Best>;

/// What a page shows; the client chooses by the game's type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Measure {
    Score,
    Time,
}

#[derive(Debug, Default)]
pub struct Leaderboards {
    /// One file per game; without a folder the boards live in memory.
    folder: Option<PathBuf>,
    boards: BTreeMap<u32, Board>,
    /// Games whose file is left alone until [`Self::settle`] is done with it: the rows of another
    /// world that couldn't be moved yet, or `None` for a file that couldn't be read or set aside
    /// yet. Nobody sees these rows, and `boards` holds only what was played since.
    stuck: BTreeMap<u32, Option<Board>>,
    /// Only with copies of a world: runs that couldn't be saved, for the next [`Self::settle`] or [`Self::follow`].
    late: Vec<Run>,
}

#[derive(Clone, Debug)]
struct Run {
    game: u32,
    guid: u64,
    name: String,
    score: Option<u32>,
    seconds: Option<u32>,
}

/// Copies of a world change the boards only with this lock (`playing::alone`), and read a board again before that.
const LOCK: &str = "leaderboards";

/// One page the client asks for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    board: u32,
    measure: Measure,
    /// From 1.
    page: usize,
    rows: usize,
    /// The page that holds the asking player, not page `page`.
    mine: bool,
}

impl Question {
    /// `GET /leaderboard?leaderboardType=1&leaderboardId=91&pageSize=10&page=1&topRank=true ...`
    pub fn parse(request: &[u8]) -> Option<Self> {
        let line = std::str::from_utf8(request.split(|byte| matches!(byte, b'\r' | b'\n')).next()?).ok()?;
        let query = line.strip_prefix("GET /leaderboard?")?.split(' ').next()?;
        let value = |key: &str| query.split('&').find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='));
        let number = |key: &str| value(key).and_then(|text| text.parse::<usize>().ok());
        Some(Self {
            board: value("leaderboardId")?.parse().ok()?,
            measure: if value("leaderboardType") == Some("2") { Measure::Time } else { Measure::Score },
            page: number("page").unwrap_or(1).clamp(1, MAX_ROWS),
            rows: number("pageSize").unwrap_or(10).clamp(1, 50),
            mine: value("topRank") == Some("false"),
        })
    }
}

impl Best {
    fn value(&self, measure: Measure) -> Option<u32> {
        match measure {
            Measure::Score => self.score,
            Measure::Time => self.seconds,
        }
    }
}

/// The best rows: rank, guid, name and value. `name` gives the present name, or nothing for a
/// player who isn't shown.
fn ranked(board: &Board, measure: Measure, name: impl Fn(u64, &str) -> Option<String>) -> Vec<(usize, u64, String, u32)> {
    let mut rows: Vec<_> = (board.iter())
        .filter_map(|(guid, best)| Some((0, *guid, name(*guid, &best.name)?, best.value(measure)?)))
        .collect();
    rows.sort_by_key(|(_, _, _, value)| match measure {
        Measure::Score => u32::MAX - value,
        Measure::Time => *value,
    });
    rows.truncate(MAX_ROWS);
    for i in 0..rows.len() {
        rows[i].0 = if i > 0 && rows[i].3 == rows[i - 1].3 { rows[i - 1].0 } else { i + 1 };
    }
    rows
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// The rows in a game's file; none if there is no file, or if it is damaged and could be set aside.
/// With an error the file is still there, and has to stay as it is.
fn read(folder: &Path, game: u32) -> io::Result<Board> {
    let path = folder.join(format!("{game}.json"));
    let bytes = match fs::metadata(&path) {
        Ok(file) if file.len() > MAX_FILE_BYTES => Ok(Vec::new()),
        Ok(_) => fs::read(&path),
        Err(error) => Err(error),
    };
    let bytes = match bytes {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Board::new()),
        bytes => bytes?,
    };
    serde_json::from_slice(&bytes).or_else(|error| {
        eprintln!("leaderboard {game} starts empty, its file is damaged or too large: {error}");
        fs::rename(&path, path.with_extension("damaged")).map(|()| Board::new())
    })
}

impl Leaderboards {
    /// Read the boards of `folder`. No file is ever overwritten that wasn't read.
    pub fn open(folder: PathBuf) -> Self {
        let (mut boards, mut stuck) = (BTreeMap::new(), BTreeMap::new());
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let game = path.file_name().and_then(|name| name.to_str()?.strip_suffix(".json")?.parse::<u32>().ok());
            let Some(game) = game else { continue };
            match read(&folder, game) {
                Ok(board) => {
                    boards.insert(game, board);
                }
                Err(error) => {
                    eprintln!("leaderboard {game} has to wait for its file: {error}");
                    stuck.insert(game, None);
                }
            }
        }
        Self { folder: Some(folder), boards, stuck, late: Vec::new() }
    }

    /// A finished run. `Ok(true)`: it was the player's best so far, and it is saved.
    pub fn record(&mut self, game: u32, guid: u64, name: &str, score: Option<u32>, seconds: Option<u32>) -> io::Result<bool> {
        let done = playing::alone(LOCK).and_then(|_copies| {
            if playing::shared() {
                self.reread(game);
            }
            self.keep(game, guid, name, score, seconds)
        });
        if done.is_err() && playing::shared() && self.late.len() < MAX_ROWS {
            self.late.push(Run { game, guid, name: name.to_owned(), score, seconds });
        }
        done
    }

    /// What other copies of the world have added to a board. The caller holds [`LOCK`].
    fn reread(&mut self, game: u32) {
        let Some(folder) = self.folder.as_ref().filter(|_| !self.stuck.contains_key(&game)) else { return };
        match read(folder, game) {
            Ok(board) => {
                self.boards.insert(game, board);
            }
            Err(error) => {
                eprintln!("leaderboard {game} has to wait for its file: {error}");
                self.stuck.insert(game, None);
            }
        }
    }

    /// Every board again, then the runs that wait. The caller holds [`LOCK`].
    fn catch_up(&mut self) -> io::Result<()> {
        let Some(folder) = self.folder.clone() else { return Ok(()) };
        let now = Self::open(folder);
        for (game, board) in now.boards {
            if !self.stuck.contains_key(&game) {
                self.boards.insert(game, board);
            }
        }
        for game in now.stuck.into_keys() {
            self.stuck.entry(game).or_insert(None);
        }
        let mut result = Ok(());
        for run in std::mem::take(&mut self.late) {
            if let Err(error) = self.keep(run.game, run.guid, &run.name, run.score, run.seconds) {
                self.late.push(run);
                result = Err(error);
            }
        }
        result
    }

    /// What [`Self::settle`] is for every copy of a world but the first, which alone takes rows away: the boards as the
    /// others left them.
    pub fn follow(&mut self) -> io::Result<()> {
        let _copies = playing::alone(LOCK)?;
        // What was played while a file couldn't be read comes behind it.
        for game in std::mem::take(&mut self.stuck).into_keys() {
            for (guid, best) in self.boards.remove(&game).unwrap_or_default() {
                self.late.push(Run { game, guid, name: best.name, score: best.score, seconds: best.seconds });
            }
        }
        self.catch_up()
    }

    fn keep(&mut self, game: u32, guid: u64, name: &str, score: Option<u32>, seconds: Option<u32>) -> io::Result<bool> {
        // Some results carry a 0 where nothing was measured.
        let (score, seconds) = (score.filter(|score| *score > 0), seconds.filter(|seconds| *seconds > 0));
        if name.is_empty() || (score.is_none() && seconds.is_none()) {
            return Ok(false);
        }
        // A file that the start didn't find, because the folder couldn't be read then.
        if let Some(folder) = self.folder.as_ref().filter(|_| !self.boards.contains_key(&game))
            && !matches!(folder.join(format!("{game}.json")).try_exists(), Ok(false))
        {
            self.stuck.entry(game).or_insert(None);
        }
        let board = self.boards.entry(game).or_default();
        let before = board.get(&guid).cloned().unwrap_or_default();
        let best = Best {
            name: name.to_owned(),
            score: before.score.max(score),
            seconds: before.seconds.into_iter().chain(seconds).min(),
            made: before.made.clone(),
        };
        if best == before {
            return Ok(false);
        }
        board.insert(guid, best);
        if board.len() > MAX_PLAYERS {
            let kept: std::collections::BTreeSet<u64> = [Measure::Score, Measure::Time]
                .into_iter()
                .flat_map(|measure| ranked(board, measure, |_, _| Some(String::new())))
                .map(|row| row.1)
                .collect();
            board.retain(|guid, _| kept.contains(guid));
        }
        self.save(game)?;
        Ok(true)
    }

    fn save(&self, game: u32) -> io::Result<()> {
        let (Some(folder), Some(board)) = (&self.folder, self.boards.get(&game)) else { return Ok(()) };
        if self.stuck.contains_key(&game) {
            return Ok(());
        }
        fs::create_dir_all(folder)?;
        let bytes = serde_json::to_vec(board).map_err(io::Error::other)?;
        crate::character_store::replace_bytes(&folder.join(format!("{game}.json")), &bytes)
    }

    /// Take the rows of deleted characters away. A board with rows of another world is set aside
    /// first, whole, and goes on with the rows that belong here. While its file can't be moved (a
    /// program holds it open on Windows), it is empty and the next call tries again. One that can't
    /// be saved is tried again after the next start. `now`: unix seconds.
    pub fn settle(&mut self, now: u64, owner: impl Fn(u64) -> Owner) -> io::Result<()> {
        let _copies = playing::alone(LOCK)?;
        let (mut changed, mut result) = (Vec::new(), if playing::shared() { self.catch_up() } else { Ok(()) });
        // Of the games that waited: whether the file is another world's, and what was played since.
        let mut since: Vec<(u32, bool, Board)> = Vec::new();
        for (game, old) in std::mem::take(&mut self.stuck) {
            let foreign = old.is_some();
            let old = match (old, &self.folder) {
                (Some(old), _) => old,
                (None, Some(folder)) => match read(folder, game) {
                    Ok(old) => old,
                    Err(error) => {
                        self.stuck.insert(game, None);
                        result = Err(error);
                        continue;
                    }
                },
                (None, None) => Board::new(),
            };
            since.push((game, foreign, self.boards.insert(game, old).unwrap_or_default()));
        }
        for (game, board) in &mut self.boards {
            // Once another world's, always another world's.
            let (before, mut others) = (board.clone(), since.iter().any(|(stuck, foreign, _)| *foreign && stuck == game));
            board.retain(|guid, row| match owner(*guid) {
                Owner::Made(made) => {
                    let same = row.made.as_ref().is_none_or(|known| *known == made);
                    others |= !same;
                    row.made = Some(made);
                    same
                }
                Owner::Deleted => false,
                Owner::Never => {
                    others = true;
                    false
                }
            });
            if others && let Some(folder) = &self.folder {
                let aside = folder.join(format!("{game}.{now}.other-world"));
                match fs::rename(folder.join(format!("{game}.json")), aside) {
                    Err(error) if error.kind() != io::ErrorKind::NotFound => {
                        board.clear();
                        self.stuck.insert(*game, Some(before));
                        result = Err(error);
                        continue;
                    }
                    _ => {}
                }
            }
            if *board != before {
                changed.push(*game);
            }
        }
        for (game, _, rows) in since {
            let board = self.boards.entry(game).or_default();
            for (guid, mut row) in rows {
                let Owner::Made(made) = owner(guid) else { continue };
                if let Some(known) = board.get(&guid) {
                    row.score = row.score.max(known.score);
                    row.seconds = row.seconds.into_iter().chain(known.seconds).min();
                }
                row.made = Some(made);
                board.insert(guid, row);
            }
            changed.push(game);
        }
        changed.into_iter().map(|game| self.save(game)).fold(result, Result::and)
    }

    /// The answer to `question` from one of the players `asking`; `name` as in [`ranked`]. Only
    /// their own rows carry the guid. The original window marks no row with it: its script
    /// (`HighScoreItem.update` in `MinigameStartScreen.gfx`) colors a row by a variable `me` that
    /// it never sets.
    pub fn page(&self, question: &Question, asking: &[u64], name: impl Fn(u64, &str) -> Option<String>) -> String {
        let rows = self.boards.get(&question.board).map(|board| ranked(board, question.measure, name)).unwrap_or_default();
        let page = if question.mine {
            // (R) A player without a row sees the top.
            rows.iter().position(|row| asking.contains(&row.1)).map_or(0, |at| at / question.rows)
        } else {
            question.page - 1
        };
        let kind = if question.measure == Measure::Time { 2 } else { 1 };
        let mut out = format!("<result totalPages=\"{}\">", rows.len().div_ceil(question.rows));
        for (rank, guid, name, value) in rows.iter().skip(page * question.rows).take(question.rows) {
            let guid = if asking.contains(guid) { *guid } else { 0 };
            let _ = write!(
                out,
                "<entry guid=\"{guid}\" rank=\"{rank}\" id=\"{}\" score=\"{value}\" name=\"{}\" type=\"{kind}\"/>",
                question.board,
                escaped(name),
            );
        }
        out + "</result>"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(query: &str) -> Question {
        Question::parse(format!("GET /leaderboard?{query} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).unwrap()
    }

    fn stored(_: u64, name: &str) -> Option<String> {
        Some(name.to_owned())
    }

    #[test]
    fn the_best_run_counts_and_equal_ones_share_a_rank() {
        let mut boards = Leaderboards::default();
        for (guid, name, score, seconds) in
            [(1, "Ann", 400, 90), (2, "Bo <&> \"Co\"", 900, 70), (3, "Cy", 400, 70), (1, "Ann", 300, 80), (4, "Di", 100, 0)]
        {
            assert!(boards.record(91, guid, name, Some(score), Some(seconds)).unwrap());
        }
        assert!(!boards.record(91, 2, "Bo <&> \"Co\"", Some(1), Some(500)).unwrap());
        assert!(!boards.record(91, 5, "Ed", Some(0), None).unwrap(), "nothing was measured");
        let top = boards.page(&ask("login=false&leaderboardType=1&leaderboardId=91&pageSize=10&page=1&topRank=true"), &[3], stored);
        assert_eq!(
            top,
            "<result totalPages=\"1\">\
             <entry guid=\"0\" rank=\"1\" id=\"91\" score=\"900\" name=\"Bo &lt;&amp;&gt; &quot;Co&quot;\" type=\"1\"/>\
             <entry guid=\"0\" rank=\"2\" id=\"91\" score=\"400\" name=\"Ann\" type=\"1\"/>\
             <entry guid=\"3\" rank=\"2\" id=\"91\" score=\"400\" name=\"Cy\" type=\"1\"/>\
             <entry guid=\"0\" rank=\"4\" id=\"91\" score=\"100\" name=\"Di\" type=\"1\"/></result>"
        );
        let fastest = boards.page(&ask("leaderboardType=2&leaderboardId=91"), &[], stored);
        let ranks: Vec<_> = fastest.match_indices("rank=\"").map(|(at, _)| &fastest[at + 6..at + 7]).collect();
        assert_eq!(ranks, ["1", "1", "3"], "the shortest time leads: {fastest}");
        let mine = boards.page(&ask("leaderboardType=1&leaderboardId=91&pageSize=2&page=1&topRank=false&guids=9"), &[4], stored);
        assert!(mine.contains("name=\"Di\"") && !mine.contains("name=\"Ann\""), "{mine}");
        assert_eq!(boards.page(&ask("leaderboardId=7"), &[], stored), "<result totalPages=\"0\"></result>");
    }

    #[test]
    fn a_strange_question_is_no_question() {
        for bad in ["", "GET /", "GET /leaderboard?", "GET /leaderboard?leaderboardId=-1", "POST /leaderboard?leaderboardId=1"] {
            assert_eq!(Question::parse(bad.as_bytes()), None, "{bad}");
        }
        let far = ask("leaderboardId=1&page=0&pageSize=99999999");
        assert_eq!((far.page, far.rows), (1, 50));
    }

    #[test]
    fn boards_come_back_after_a_restart_and_a_damaged_file_is_kept_aside() {
        let folder = std::env::temp_dir().join(format!("osfr-leaderboards-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let mut boards = Leaderboards::open(folder.clone());
        boards.record(91, 1, "Ann", Some(400), None).unwrap();
        fs::write(folder.join("93.json"), b"{").unwrap();
        let mut again = Leaderboards::open(folder.clone());
        assert!(again.boards[&91] == boards.boards[&91] && again.boards[&93].is_empty());
        again.record(93, 1, "Ann", Some(5), None).unwrap();
        assert_eq!(fs::read(folder.join("93.damaged")).unwrap(), b"{");

        // Neither a file that can't be read now (here a folder has its name) nor a damaged one that
        // can't be set aside is overwritten. Both are looked at again.
        let good = fs::read(folder.join("91.json")).unwrap();
        fs::remove_file(folder.join("91.json")).unwrap();
        fs::remove_file(folder.join("93.damaged")).unwrap();
        fs::create_dir(folder.join("91.json")).unwrap();
        fs::create_dir(folder.join("93.damaged")).unwrap();
        fs::write(folder.join("93.json"), b"{").unwrap();
        let mut boards = Leaderboards::open(folder.clone());
        boards.record(91, 2, "Bo", Some(7), None).unwrap();
        boards.record(93, 2, "Bo", Some(7), None).unwrap();
        let here = |guid: u64| Owner::Made(guid.to_string());
        assert!(boards.settle(5, here).is_err());
        assert!(folder.join("91.json").is_dir() && fs::read(folder.join("93.json")).unwrap() == b"{");
        fs::remove_dir(folder.join("91.json")).unwrap();
        fs::remove_dir(folder.join("93.damaged")).unwrap();
        fs::write(folder.join("91.json"), good).unwrap();
        boards.settle(6, here).unwrap();
        assert_eq!(fs::read(folder.join("93.damaged")).unwrap(), b"{");
        for boards in [boards, Leaderboards::open(folder.clone())] {
            let rows = |game| boards.boards[&game].iter().map(|(guid, row)| (*guid, row.score)).collect::<Vec<_>>();
            assert_eq!((rows(91), rows(93)), (vec![(1, Some(400)), (2, Some(7))], vec![(2, Some(7))]));
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    /// Two copies of a world: neither takes the other's rows away, and a run that couldn't be saved comes later.
    #[test]
    fn copies_of_a_world_keep_one_board_together() {
        let folder = std::env::temp_dir().join(format!("osfr-leaderboards-copies-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let (mut first, mut second) = (Leaderboards::open(folder.clone()), Leaderboards::open(folder.clone()));
        first.record(91, 1, "Ann", Some(400), None).unwrap();
        second.reread(91);
        second.record(91, 2, "Bo", Some(7), None).unwrap();
        second.late.push(Run { game: 93, guid: 2, name: "Bo".into(), score: Some(5), seconds: None });
        second.follow().unwrap();
        first.follow().unwrap();
        for boards in [&first, &second] {
            let rows: Vec<_> = boards.boards.iter().map(|(game, rows)| (*game, rows.len())).collect();
            assert_eq!(rows, [(91, 2), (93, 1)]);
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    /// Number 1 is somebody else after another world came in this one's place.
    #[test]
    fn a_board_of_another_world_is_set_aside_whole() {
        let folder = std::env::temp_dir().join(format!("osfr-leaderboards-world-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let mut boards = Leaderboards::open(folder.clone());
        for guid in 1..=3 {
            boards.record(91, guid, "Ann", Some(400), None).unwrap();
        }
        let here = |guid| if guid == 2 { Owner::Deleted } else { Owner::Made(format!("here-{guid}")) };
        boards.settle(5, here).unwrap();
        boards.record(91, 1, "Ann", Some(500), None).unwrap();
        let rows = |boards: &Leaderboards| boards.boards[&91].keys().copied().collect::<Vec<_>>();
        assert_eq!((rows(&boards), fs::read_dir(&folder).unwrap().count()), (vec![1, 3], 1), "a deletion sets nothing aside");
        let old = fs::read(folder.join("91.json")).unwrap();

        // The file can't be moved at first, here because a folder has the new name.
        let mut boards = Leaderboards::open(folder.clone());
        let there = |_| Owner::Never;
        fs::create_dir(folder.join("91.6.other-world")).unwrap();
        assert!(boards.settle(6, there).is_err() && rows(&boards).is_empty());
        boards.record(91, 4, "Bob", Some(10), None).unwrap();
        assert_eq!(fs::read(folder.join("91.json")).unwrap(), old, "nothing is written over it");

        // By then this world gave those numbers out and took them back. That is no deletion.
        boards.settle(7, |guid| if guid == 4 { Owner::Made("there-4".into()) } else { Owner::Deleted }).unwrap();
        assert_eq!(fs::read(folder.join("91.7.other-world")).unwrap(), old);
        for boards in [boards, Leaderboards::open(folder.clone())] {
            assert_eq!(rows(&boards), [4]);
            assert_eq!((boards.boards[&91][&4].name.as_str(), boards.boards[&91][&4].score), ("Bob", Some(10)));
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_full_board_keeps_its_best() {
        let mut boards = Leaderboards::default();
        for guid in 1..=(MAX_PLAYERS as u64 + 1) {
            boards.record(1, guid, "Ann", Some(guid as u32), None).unwrap();
        }
        let board = &boards.boards[&1];
        assert_eq!(board.len(), MAX_ROWS);
        assert!(board.contains_key(&(MAX_PLAYERS as u64 + 1)) && !board.contains_key(&1));
    }
}
